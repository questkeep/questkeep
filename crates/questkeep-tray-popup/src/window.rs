//! The popup's Win32 window: one per opening, on its own thread with its own message loop, so the
//! Tauri event loop is never blocked and nothing stays alive after it closes. It closes on Escape,
//! when it loses activation (a click elsewhere), or after an item was chosen; the chosen action is
//! run once the window is gone.

#![allow(unsafe_code)]

use std::cell::RefCell;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{
    COLORREF, D2DERR_RECREATE_TARGET, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_SIZE_U, D2D1_ALPHA_MODE_UNKNOWN, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_FEATURE_LEVEL_DEFAULT, D2D1_HWND_RENDER_TARGET_PROPERTIES, D2D1_PRESENT_OPTIONS_NONE,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_RENDER_TARGET_USAGE_NONE,
    ID2D1HwndRenderTarget,
};
use windows::Win32::Graphics::Dwm::{
    DWM_WINDOW_CORNER_PREFERENCE, DWMWA_BORDER_COLOR, DWMWA_CLOAK, DWMWA_USE_IMMERSIVE_DARK_MODE,
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmFlush, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_UNKNOWN;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, ClientToScreen, CreateDIBSection, DIB_RGB_COLORS,
    DeleteObject, GetMonitorInfoW, HBITMAP, InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITORINFO,
    MonitorFromPoint, ScreenToClient, UpdateWindow, ValidateRect,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME,
    VK_LEFT, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow, DispatchMessageW,
    GetCursorPos, GetMessageW, IDC_ARROW, InsertMenuItemW, LoadCursorW, MENU_ITEM_STATE,
    MENUITEMINFOW, MFS_DEFAULT, MFS_DISABLED, MFT_SEPARATOR, MFT_STRING, MIIM_BITMAP, MIIM_FTYPE,
    MIIM_ID, MIIM_STATE, MIIM_STRING, MSG, PostMessageW, PostQuitMessage, RegisterClassExW,
    SW_SHOW, SetForegroundWindow, ShowWindow, TPM_LEFTALIGN, TPM_NONOTIFY, TPM_RETURNCMD,
    TPM_TOPALIGN, TrackPopupMenu, TranslateMessage, WA_INACTIVE, WM_ACTIVATE, WM_APP, WM_CLOSE,
    WM_CONTEXTMENU, WM_DESTROY, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_ERASEBKGND, WM_GETOBJECT,
    WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_PAINT, WNDCLASSEXW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{HSTRING, Result, w};

use accesskit::{
    Action as A11yAction, ActionHandler, ActionRequest, ActivationHandler, TreeUpdate,
};
use accesskit_windows::Adapter;

use super::a11y;
use super::layout::{self, Action, Layout, Nav, Press, Response, ScreenRect, navigate};
use super::menu::{self, MenuEntry};
use super::native::{Com, Library, no_unwind, windows_build};
use super::render::{Bitmaps, Frame, Renderer, ViewState, border_colorref};
use super::{Pixels, PopupData, PopupHost, PopupProfile, Prepared, prepare};
use questkeep_imaging::{load_icon_rgba, scale_icon};
use uuid::Uuid;

/// Asks the app for a game's launch profiles (see [`PopupHost::profiles`]).
type ProfileSource = std::rc::Rc<dyn Fn(Uuid) -> Vec<PopupProfile>>;

/// `WM_MOUSELEAVE` (declared in a `windows` feature this crate does not otherwise need).
const WM_MOUSELEAVE: u32 = 0x02A3;
const CLASS_NAME: windows::core::PCWSTR = w!("QuestkeepTrayPopup");
/// Distance from the taskbar and the screen edges, in logical pixels.
const SCREEN_GAP: f32 = 12.0;
/// A tray click right after the popup closed is the click that closed it (it deactivated the
/// popup on mouse down); it must not reopen it.
const REOPEN_GUARD: Duration = Duration::from_millis(300);

/// The popup's state across threads: whether one is opening or open (with its window handle).
static OPEN: Mutex<Slot> = Mutex::new(Slot::Closed);
static LAST_CLOSED: Mutex<Option<Instant>> = Mutex::new(None);
static CLASS_REGISTERED: AtomicBool = AtomicBool::new(false);

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

struct State {
    renderer: Renderer,
    target: Option<ID2D1HwndRenderTarget>,
    bitmaps: Bitmaps,
    data: PopupData,
    layout: Layout,
    images: Prepared,
    scale: f32,
    scroll: f32,
    view: ViewState,
    tracking_leave: bool,
    action: Option<Action>,
    /// Screen-reader support (UI Automation), created right after the window.
    adapter: Option<Adapter>,
    profiles: ProfileSource,
}

impl State {
    fn relayout(&mut self) {
        self.layout = layout::layout(&self.data.content(), self.scroll, |t| {
            self.renderer.measure(t)
        });
        self.scroll = self.scroll.clamp(0.0, self.layout.max_scroll);
    }
}

/// Opens the popup next to the tray icon at `anchor` (physical pixels), or closes it when it is
/// already open. `host` answers the popup's questions and runs the chosen action, on the popup
/// thread.
pub fn show(anchor: ScreenRect, data: PopupData, host: impl PopupHost) {
    let recently = LAST_CLOSED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .is_some_and(|t| t.elapsed() < REOPEN_GUARD);
    // Claimed under the lock before the thread starts, so a second click right after this one
    // sees the popup opening instead of starting another.
    let claim = claim(
        &mut OPEN
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
        recently,
    );
    match claim {
        Claim::Open => {}
        Claim::Ignore => return,
        Claim::Close(hwnd) => {
            // SAFETY: posting to a window handle is safe even if it is already gone.
            let _ =
                unsafe { PostMessageW(Some(HWND(hwnd as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
            return;
        }
    }
    let spawned = std::thread::Builder::new()
        .name("tray-popup".into())
        .spawn(move || {
            let host = std::rc::Rc::new(host);
            let source = std::rc::Rc::clone(&host);
            let profiles: ProfileSource = std::rc::Rc::new(move |game| source.profiles(game));
            let action = match run_with(anchor, data, profiles, true, |_| {}) {
                Ok(action) => action,
                Err(err) => {
                    tracing::error!(%err, "tray popup failed");
                    None
                }
            };
            *OPEN
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = Slot::Closed;
            *LAST_CLOSED
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Instant::now());
            if let Some(action) = action {
                host.run(action);
            }
        });
    if let Err(err) = spawned {
        tracing::warn!(%err, "could not open the tray popup");
        *OPEN
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Slot::Closed;
    }
}

/// Whether a popup is on screen (see [`OPEN`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slot {
    Closed,
    /// Its thread is starting or building the window.
    Opening,
    /// Its window handle.
    Open(isize),
}

/// What a tray click does.
#[derive(Debug, PartialEq, Eq)]
enum Claim {
    /// Open a popup (the slot is now [`Slot::Opening`]).
    Open,
    /// Close the open popup with this window handle.
    Close(isize),
    /// Nothing: a popup is still opening, or this click closed the last one.
    Ignore,
}

/// Decides what a tray click does and marks the popup as opening when it opens one.
/// `recently_closed`: a popup closed a moment ago (see [`REOPEN_GUARD`]).
fn claim(slot: &mut Slot, recently_closed: bool) -> Claim {
    match *slot {
        Slot::Open(hwnd) => Claim::Close(hwnd),
        Slot::Opening => Claim::Ignore,
        Slot::Closed if recently_closed => Claim::Ignore,
        Slot::Closed => {
            *slot = Slot::Opening;
            Claim::Open
        }
    }
}

fn register_class() -> Result<()> {
    if CLASS_REGISTERED.swap(true, Ordering::SeqCst) {
        return Ok(());
    }
    // SAFETY: the handle of this executable; no name pointer.
    let instance = unsafe { GetModuleHandleW(None) }?;
    // SAFETY: a system cursor, no module.
    let cursor = unsafe { LoadCursorW(None, IDC_ARROW) }?;
    let class = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(wndproc),
        hInstance: instance.into(),
        hCursor: cursor,
        lpszClassName: CLASS_NAME,
        ..Default::default()
    };
    // SAFETY: registering a window class with a static name and a valid window procedure.
    if unsafe { RegisterClassExW(&class) } == 0 {
        CLASS_REGISTERED.store(false, Ordering::SeqCst);
        return Err(windows::core::Error::from_thread());
    }
    Ok(())
}

/// Monitor work area and scale factor for the tray icon's monitor.
fn monitor_for(anchor: ScreenRect) -> (ScreenRect, f32) {
    let point = POINT {
        x: anchor.x + anchor.w / 2,
        y: anchor.y + anchor.h / 2,
    };
    // SAFETY: a point by value; the nearest monitor always exists.
    let monitor = unsafe { MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: querying monitor information into an owned, sized struct.
    let found = unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool();
    let work = if found {
        let r = info.rcWork;
        ScreenRect {
            x: r.left,
            y: r.top,
            w: r.right - r.left,
            h: r.bottom - r.top,
        }
    } else {
        ScreenRect {
            x: 0,
            y: 0,
            w: 1280,
            h: 720,
        }
    };
    let (mut dpi_x, mut dpi_y) = (96u32, 96u32);
    // SAFETY: the monitor from above and two owned out values.
    if unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) }.is_err() {
        dpi_x = 96;
    }
    (work, dpi_x as f32 / 96.0)
}

/// Creates the popup and runs its message loop until it closes; `on_created` gets the window
/// before the loop starts. Returns the chosen action. COM is set up for the popup's thread
/// while it runs (the overflow menu draws its icons with WIC), in the multithreaded apartment:
/// UI Automation then calls the screen-reader adapter directly instead of through the window's
/// message loop (in a single-threaded apartment its first calls could fail).
fn run_with(
    anchor: ScreenRect,
    data: PopupData,
    profiles: ProfileSource,
    visible: bool,
    on_created: impl FnOnce(HWND),
) -> Result<Option<Action>> {
    let com = Com::multithreaded();
    let result = run_window(anchor, data, profiles, visible, on_created);
    // The popup's COM objects (renderer, render target, screen-reader adapter) are released
    // while COM is still set up, also when the window could not be created.
    let state = STATE.with(|s| s.borrow_mut().take());
    let action = state.and_then(|state| state.action);
    drop(com);
    result.map(|()| action)
}

/// [`run_with`] without the COM setup and the state cleanup.
fn run_window(
    anchor: ScreenRect,
    data: PopupData,
    profiles: ProfileSource,
    visible: bool,
    on_created: impl FnOnce(HWND),
) -> Result<()> {
    let started = Instant::now();
    // Milliseconds since the previous call, for the timing log.
    let mut mark = started;
    let mut lap = move || {
        let ms = mark.elapsed().as_secs_f32() * 1000.0;
        mark = Instant::now();
        ms
    };
    register_class()?;
    let (work, scale) = monitor_for(anchor);
    let mut data = data;
    data.bar_bottom = layout::bar_at_bottom(anchor, work);
    let light = data.light;
    let _ = lap();
    let renderer = Renderer::new()?;
    let renderer_ms = lap();
    let layout = layout::layout(&data.content(), 0.0, |t| renderer.measure(t));
    let layout_ms = lap();
    let images = prepare(&data, &layout, scale);
    let images_ms = lap();
    let layout_empty = layout.items.is_empty();
    let (w, h) = (
        (layout.width * scale).round() as i32,
        (layout.height * scale).round() as i32,
    );
    let (x, y) = layout::place(anchor, work, w, h, (SCREEN_GAP * scale).round() as i32);

    STATE.with(|s| {
        *s.borrow_mut() = Some(State {
            renderer,
            target: None,
            bitmaps: Bitmaps::default(),
            data,
            layout,
            images,
            scale,
            scroll: 0.0,
            // Screen readers start on the first item; the ring only shows after keyboard use.
            view: ViewState {
                focus: (!layout_empty).then_some(0),
                ..ViewState::default()
            },
            tracking_leave: false,
            action: None,
            adapter: None,
            profiles,
        });
    });

    // SAFETY: the handle of this executable; no name pointer.
    let instance = unsafe { GetModuleHandleW(None) }?;
    // SAFETY: creating a window of the registered class, owned by this thread; the strings are
    // static. The message loop below runs until it is destroyed.
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            CLASS_NAME,
            w!("Questkeep"),
            WS_POPUP,
            x,
            y,
            w,
            h,
            None,
            None,
            Some(instance.into()),
            None,
        )
    }?;
    style_window(hwnd, light);
    // Must exist before the first WM_GETOBJECT (screen readers ask as soon as it shows).
    STATE.with(|s| {
        if let Some(state) = s.borrow_mut().as_mut() {
            state.adapter = Some(Adapter::new(
                // AccessKit still builds on an older `windows`: same layout, other crate.
                accesskit_windows::HWND(hwnd.0),
                visible,
                ActionForwarder(hwnd.0 as isize),
            ));
        }
    });
    *OPEN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Slot::Open(hwnd.0 as isize);
    let window_ms = lap();
    if visible {
        // The first frame takes a moment; shown right away the popup would flash as an empty
        // frame. So it is shown cloaked (DWM composes it but nothing appears), painted, and
        // uncloaked once DWM has that frame.
        set_cloaked(hwnd, true);
        // SAFETY: our own window, on its thread.
        let _ = unsafe { ShowWindow(hwnd, SW_SHOW) };
        // SAFETY: as above; paints it right away.
        let _ = unsafe { UpdateWindow(hwnd) };
        let paint_ms = lap();
        // SAFETY: no arguments; waits for DWM's next frame.
        let _ = unsafe { DwmFlush() };
        let flush_ms = lap();
        set_cloaked(hwnd, false);
        // The shell lets the tray icon's process take the foreground after a click on its
        // icon; without activation the popup could not notice clicks elsewhere.
        // SAFETY: our own window.
        let _ = unsafe { SetForegroundWindow(hwnd) };
        tracing::debug!(
            renderer_ms,
            layout_ms,
            images_ms,
            window_ms,
            paint_ms,
            flush_ms,
            total_ms = started.elapsed().as_millis() as u64,
            "tray popup: opened"
        );
    }
    on_created(hwnd);

    let mut msg = MSG::default();
    // SAFETY: an owned message struct, for any window of this thread.
    while unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
        // SAFETY: the message just received.
        let _ = unsafe { TranslateMessage(&msg) };
        // SAFETY: as above; calls the window procedure.
        unsafe { DispatchMessageW(&msg) };
    }
    Ok(())
}

/// Hides (or shows again) a window from the screen while DWM keeps composing it.
fn set_cloaked(hwnd: HWND, cloaked: bool) {
    let value = i32::from(cloaked);
    // SAFETY: the attribute gets a pointer to a 4-byte BOOL, as documented.
    unsafe {
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_CLOAK, (&value as *const i32).cast(), 4);
    }
}

/// Windows 11 look: rounded corners, dark frame, a border in the theme's border color. Older
/// systems ignore the attributes.
fn style_window(hwnd: HWND, light: bool) {
    let corner = DWMWCP_ROUND;
    let dark = i32::from(!light);
    let border = COLORREF(border_colorref(light));
    // SAFETY: each attribute gets a pointer to a value of the documented type and size.
    let _ = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&corner as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
            std::mem::size_of_val(&corner) as u32,
        )
    };
    // SAFETY: as above.
    let _ = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&dark as *const i32).cast(),
            4,
        )
    };
    // SAFETY: as above.
    let _ = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            (&border as *const COLORREF).cast(),
            4,
        )
    };
}

/// What a message handler wants done after the state borrow is released (destroying the window
/// re-enters the window procedure).
enum Effect {
    None,
    Redraw,
    Close,
    /// Opens the menu of the quick-launch entries behind the "..." tile (layout item index).
    Menu(usize),
    /// Opens the context menu of an item (layout index) once the current message is handled:
    /// the context-menu message arrives nested in the default handling of a mouse or key
    /// message, and the menu's own loop, and closing the popup after it, must not run in there.
    /// `keyboard`: shown below the item with its first entry selected, else at the cursor.
    ContextMenu {
        index: usize,
        keyboard: bool,
    },
}

fn with_state(f: impl FnOnce(&mut State) -> Effect) -> Effect {
    STATE.with(|s| match s.try_borrow_mut() {
        Ok(mut guard) => guard.as_mut().map_or(Effect::None, f),
        Err(_) => Effect::None,
    })
}

fn client_point(lparam: LPARAM, scale: f32) -> (f32, f32) {
    let x = (lparam.0 & 0xffff) as u16 as i16;
    let y = ((lparam.0 >> 16) & 0xffff) as u16 as i16;
    (f32::from(x) / scale, f32::from(y) / scale)
}

fn update_hover(state: &mut State, x: f32, y: f32) -> Effect {
    let hover = state.layout.hit(x, y);
    if hover == state.view.hover {
        return Effect::None;
    }
    state.view.hover = hover;
    Effect::Redraw
}

/// Hover under the current cursor position (after scrolling moved the items).
fn hover_at_cursor(hwnd: HWND, state: &mut State) -> Effect {
    let mut p = POINT::default();
    // SAFETY: reading the cursor position into an owned struct.
    if unsafe { GetCursorPos(&mut p) }.is_err() {
        return Effect::None;
    }
    // SAFETY: converting an owned point for our own window.
    if !unsafe { ScreenToClient(hwnd, &mut p) }.as_bool() {
        return Effect::None;
    }
    update_hover(state, p.x as f32 / state.scale, p.y as f32 / state.scale)
}

fn paint(hwnd: HWND, state: &mut State) -> Result<()> {
    let created_at = state.target.is_none().then(Instant::now);
    if state.target.is_none() {
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            // The CPU rasterizer: the default creates a GPU device for every popup window, which
            // took about 115 ms. The popup is small and static, so software drawing is plenty
            // and needs no GPU device or driver memory.
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_UNKNOWN,
                alphaMode: D2D1_ALPHA_MODE_UNKNOWN,
            },
            dpiX: 96.0 * state.scale,
            dpiY: 96.0 * state.scale,
            usage: D2D1_RENDER_TARGET_USAGE_NONE,
            minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
        };
        let mut rect = RECT::default();
        // SAFETY: valid window handle and owned output struct.
        unsafe { windows::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut rect)? };
        let hwnd_props = D2D1_HWND_RENDER_TARGET_PROPERTIES {
            hwnd,
            pixelSize: D2D_SIZE_U {
                width: (rect.right - rect.left).max(1) as u32,
                height: (rect.bottom - rect.top).max(1) as u32,
            },
            presentOptions: D2D1_PRESENT_OPTIONS_NONE,
        };
        // SAFETY: creating a render target for this thread's window.
        let target = unsafe {
            state
                .renderer
                .factory()
                .CreateHwndRenderTarget(&props, &hwnd_props)?
        };
        state.target = Some(target);
        state.bitmaps.clear();
    }
    let Some(target) = state.target.clone() else {
        return Ok(());
    };
    let target_ms = created_at.map(|t| t.elapsed().as_secs_f32() * 1000.0);
    let draw_started = Instant::now();
    // SAFETY: starts drawing on this thread's target; EndDraw follows below.
    unsafe { target.BeginDraw() };
    let result = {
        let frame = Frame {
            layout: &state.layout,
            data: &state.data,
            images: &state.images,
            state: &state.view,
            scale: state.scale,
        };
        let drawn = state.renderer.draw(&target, &frame, &mut state.bitmaps);
        let draw_ms = draw_started.elapsed().as_secs_f32() * 1000.0;
        // SAFETY: ends the drawing begun above.
        let ended = unsafe { target.EndDraw(None, None) };
        if let Some(target_ms) = target_ms {
            tracing::debug!(
                target_ms,
                draw_ms,
                end_draw_ms = draw_started.elapsed().as_secs_f32() * 1000.0 - draw_ms,
                "tray popup: first paint"
            );
        }
        drawn.and(ended)
    };
    if let Err(err) = result {
        if err.code() == D2DERR_RECREATE_TARGET {
            // The GPU device was lost: draw again with a new target.
            state.target = None;
            state.bitmaps.clear();
            // SAFETY: requesting a repaint of our own window.
            unsafe {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
        } else {
            return Err(err);
        }
    }
    Ok(())
}

/// Posted by [`ActionForwarder`]: `wparam` is the action (`A11Y_*`), `lparam` the item index.
const WM_A11Y_ACTION: u32 = WM_APP + 1;
const A11Y_CLICK: usize = 0;
const A11Y_FOCUS: usize = 1;
const A11Y_SCROLL: usize = 2;

/// Receives screen-reader actions (possibly on another thread) and forwards them to the window
/// thread, which owns the state.
struct ActionForwarder(isize);

impl ActionHandler for ActionForwarder {
    fn do_action(&mut self, request: ActionRequest) {
        let Some(index) = a11y::item_index(request.target_node) else {
            return;
        };
        let action = match request.action {
            A11yAction::Click => A11Y_CLICK,
            A11yAction::Focus => A11Y_FOCUS,
            A11yAction::ScrollIntoView => A11Y_SCROLL,
            _ => return,
        };
        // SAFETY: posting to our window; a stale handle just fails.
        let _ = unsafe {
            PostMessageW(
                Some(HWND(self.0 as *mut _)),
                WM_A11Y_ACTION,
                WPARAM(action),
                LPARAM(index as isize),
            )
        };
    }
}

/// Serves the initial tree on the first `WM_GETOBJECT`.
struct InitialTree(Option<TreeUpdate>);

impl ActivationHandler for InitialTree {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        self.0.take()
    }
}

fn on_a11y_action(state: &mut State, action: usize, index: usize) -> Effect {
    if index >= state.layout.items.len() {
        return Effect::None;
    }
    match action {
        A11Y_CLICK => activate(state, index),
        A11Y_FOCUS | A11Y_SCROLL => {
            if action == A11Y_FOCUS {
                state.view.focus = Some(index);
                state.view.show_focus = true;
            }
            state.scroll = state.layout.reveal(index, state.scroll);
            state.relayout();
            Effect::Redraw
        }
        _ => Effect::None,
    }
}

/// Sends the current tree to the screen reader (if one is listening) and raises the resulting
/// events, outside the state borrow because raising may re-enter the window procedure.
fn sync_a11y() {
    let events = STATE.with(|s| {
        let mut guard = s.try_borrow_mut().ok()?;
        let state = guard.as_mut()?;
        let tree = a11y::tree(&state.layout, &state.data, state.view.focus, state.scale);
        state.adapter.as_mut()?.update_if_active(|| tree)
    });
    if let Some(events) = events {
        events.raise();
    }
}

/// Posted for [`Effect::ContextMenu`]: `wparam` is the item index, `lparam` 1 when it was opened
/// from the keyboard.
const WM_OPEN_CONTEXT_MENU: u32 = WM_APP + 2;
/// `MK_SHIFT` in the `wparam` of mouse messages.
const MK_SHIFT: usize = 0x0004;

/// Runs what pressing item `index` does (see [`layout::Item::response`]).
fn press(state: &mut State, index: usize, press: Press, keyboard: bool) -> Effect {
    let Some(item) = state.layout.items.get(index) else {
        return Effect::Redraw;
    };
    match (press, item.response(press)) {
        (Press::Context, Response::Activate | Response::GameMenu(_)) => {
            Effect::ContextMenu { index, keyboard }
        }
        (_, Response::Activate) => activate(state, index),
        (_, Response::Run(action)) => {
            state.action = Some(action);
            Effect::Close
        }
        (_, Response::GameMenu(_) | Response::Ignore) => Effect::Redraw,
    }
}

/// The item a context-menu message is about: under the mouse, or for the keyboard the focused
/// one (the hovered one before the keyboard was used).
fn context_target(hwnd: HWND, state: &mut State, lparam: LPARAM) -> Option<(usize, bool)> {
    let x = (lparam.0 & 0xffff) as u16 as i16;
    let y = ((lparam.0 >> 16) & 0xffff) as u16 as i16;
    if x == -1 && y == -1 {
        let index = if state.view.show_focus {
            state.view.focus
        } else {
            state.view.hover.or(state.view.focus)
        }?;
        state.view.focus = Some(index);
        state.view.show_focus = true;
        return Some((index, true));
    }
    let mut p = POINT {
        x: i32::from(x),
        y: i32::from(y),
    };
    // SAFETY: converting a point for our own window.
    if !unsafe { ScreenToClient(hwnd, &mut p) }.as_bool() {
        return None;
    }
    let index = state
        .layout
        .hit(p.x as f32 / state.scale, p.y as f32 / state.scale)?;
    Some((index, false))
}

fn activate(state: &mut State, index: usize) -> Effect {
    match state.layout.items.get(index) {
        Some(item) if item.action == Action::More => Effect::Menu(index),
        Some(item) => {
            state.action = Some(item.action.clone());
            Effect::Close
        }
        None => Effect::None,
    }
}

fn on_key(state: &mut State, key: u16) -> Effect {
    let nav = match key {
        k if k == VK_ESCAPE.0 => return Effect::Close,
        k if k == VK_RETURN.0 || k == VK_SPACE.0 => {
            return match state.view.focus {
                Some(i) => activate(state, i),
                None => Effect::None,
            };
        }
        k if k == VK_UP.0 => Nav::Up,
        k if k == VK_DOWN.0 => Nav::Down,
        k if k == VK_LEFT.0 => Nav::Left,
        k if k == VK_RIGHT.0 => Nav::Right,
        k if k == VK_HOME.0 => Nav::First,
        k if k == VK_END.0 => Nav::Last,
        k if k == VK_TAB.0 => {
            // SAFETY: reading the keyboard state of this thread.
            let shift = unsafe { GetKeyState(i32::from(VK_SHIFT.0)) } < 0;
            if shift { Nav::Previous } else { Nav::Next }
        }
        _ => return Effect::None,
    };
    // The first key press starts at the hovered item, if any.
    let from = if state.view.show_focus {
        state.view.focus
    } else {
        state.view.hover
    };
    let focus = if !state.view.show_focus && from.is_none() {
        navigate(&state.layout, None, nav)
    } else {
        navigate(&state.layout, from, nav)
    };
    state.view.show_focus = true;
    state.view.focus = focus;
    if let Some(i) = focus {
        state.scroll = state.layout.reveal(i, state.scroll);
        state.relayout();
    }
    Effect::Redraw
}

/// Sent by tests: the window procedure panics.
#[cfg(test)]
const WM_TEST_PANIC: u32 = WM_APP + 99;

/// The popup's window procedure. A panic in a handler must not unwind into Windows (that aborts
/// the app): it is logged and the popup closes.
unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    no_unwind(
        "tray popup window procedure",
        || {
            // SAFETY: destroying our own window on its thread; its message loop ends below.
            let _ = unsafe { DestroyWindow(hwnd) };
            // SAFETY: ends this thread's message loop (also when the window was already gone).
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        },
        // SAFETY: called by Windows with the message of a window of this class, on its thread.
        || unsafe { handle_message(hwnd, msg, wparam, lparam) },
    )
}

/// Handles one message of the popup window.
///
/// # Safety
/// Only for the window procedure: `hwnd` is a popup window of this thread and the other
/// arguments are the message Windows sent it.
unsafe fn handle_message(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let effect = match msg {
        #[cfg(test)]
        WM_TEST_PANIC => panic!("test panic in the window procedure"),
        WM_GETOBJECT => {
            let result = STATE.with(|s| {
                let mut guard = s.try_borrow_mut().ok()?;
                let state = guard.as_mut()?;
                let mut initial = InitialTree(Some(a11y::tree(
                    &state.layout,
                    &state.data,
                    state.view.focus,
                    state.scale,
                )));
                state.adapter.as_mut()?.handle_wm_getobject(
                    accesskit_windows::WPARAM(wparam.0),
                    accesskit_windows::LPARAM(lparam.0),
                    &mut initial,
                )
            });
            // Converting calls into UIA, which may send a nested WM_GETOBJECT: no borrow held.
            return match result {
                Some(result) => LRESULT(result.into().0),
                // SAFETY: default handling for object ids AccessKit does not serve.
                None => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
            };
        }
        WM_A11Y_ACTION => with_state(|state| on_a11y_action(state, wparam.0, lparam.0 as usize)),
        WM_PAINT => {
            let _ = with_state(|state| {
                if let Err(err) = paint(hwnd, state) {
                    tracing::warn!(%err, "could not draw the tray popup");
                }
                Effect::None
            });
            // SAFETY: marks the window as painted.
            unsafe {
                let _ = ValidateRect(Some(hwnd), None);
            }
            return LRESULT(0);
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_MOUSEMOVE => with_state(|state| {
            if !state.tracking_leave {
                let mut track = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                // SAFETY: asks for WM_MOUSELEAVE on our own window.
                state.tracking_leave = unsafe { TrackMouseEvent(&mut track) }.is_ok();
            }
            let (x, y) = client_point(lparam, state.scale);
            update_hover(state, x, y)
        }),
        WM_MOUSELEAVE => with_state(|state| {
            state.tracking_leave = false;
            state.view.hover = None;
            state.view.pressed = None;
            Effect::Redraw
        }),
        WM_LBUTTONDOWN | WM_MBUTTONDOWN => with_state(|state| {
            let (x, y) = client_point(lparam, state.scale);
            state.view.pressed = state.layout.hit(x, y);
            Effect::Redraw
        }),
        WM_LBUTTONUP | WM_MBUTTONUP => with_state(|state| {
            let (x, y) = client_point(lparam, state.scale);
            let hit = state.layout.hit(x, y);
            let pressed = state.view.pressed.take();
            let kind = if msg == WM_MBUTTONUP {
                Press::Middle
            } else if wparam.0 & MK_SHIFT != 0 {
                Press::Context
            } else {
                Press::Primary
            };
            match hit {
                Some(i) if pressed == Some(i) => {
                    // Shift+click on an item without a menu is a plain click.
                    let has_menu =
                        state.layout.items[i].response(Press::Context) != Response::Ignore;
                    let kind = if kind == Press::Context && !has_menu {
                        Press::Primary
                    } else {
                        kind
                    };
                    press(state, i, kind, false)
                }
                _ => Effect::Redraw,
            }
        }),
        // Sent by the default handling of a right click, the context-menu key and Shift+F10.
        WM_CONTEXTMENU => with_state(|state| match context_target(hwnd, state, lparam) {
            Some((index, keyboard)) => press(state, index, Press::Context, keyboard),
            None => Effect::None,
        }),
        WM_OPEN_CONTEXT_MENU => {
            let (index, keyboard) = (wparam.0, lparam.0 == 1);
            let is_more = STATE.with(|s| {
                s.try_borrow().ok().and_then(|guard| {
                    guard
                        .as_ref()
                        .and_then(|state| state.layout.items.get(index))
                        .map(|item| item.action == Action::More)
                })
            });
            let chosen = match is_more {
                Some(true) => open_more_menu(hwnd, index),
                Some(false) => open_game_menu(hwnd, index, keyboard),
                None => false,
            };
            if chosen {
                Effect::Close
            } else {
                Effect::Redraw
            }
        }
        WM_MOUSEWHEEL => with_state(|state| {
            let delta = f32::from(((wparam.0 >> 16) & 0xffff) as u16 as i16);
            let before = state.scroll;
            state.scroll = (state.scroll - delta / 120.0 * layout::ROW_HEIGHT)
                .clamp(0.0, state.layout.max_scroll);
            if (state.scroll - before).abs() < f32::EPSILON {
                return Effect::None;
            }
            state.relayout();
            let _ = hover_at_cursor(hwnd, state);
            Effect::Redraw
        }),
        WM_KEYDOWN => with_state(|state| on_key(state, wparam.0 as u16)),
        WM_ACTIVATE if (wparam.0 & 0xffff) as u32 == WA_INACTIVE => Effect::Close,
        WM_ACTIVATE => {
            let events = STATE.with(|s| {
                let mut guard = s.try_borrow_mut().ok()?;
                guard
                    .as_mut()?
                    .adapter
                    .as_mut()?
                    .update_window_focus_state(true)
            });
            if let Some(events) = events {
                events.raise();
            }
            // SAFETY: default activation handling.
            return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
        }
        WM_CLOSE | WM_DISPLAYCHANGE | WM_DPICHANGED => Effect::Close,
        WM_DESTROY => {
            // SAFETY: ends this thread's message loop.
            unsafe { PostQuitMessage(0) };
            return LRESULT(0);
        }
        // SAFETY: default handling for everything else.
        _ => return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    };
    match effect {
        Effect::None => {}
        Effect::Redraw => {
            // SAFETY: requesting a repaint of our own window.
            unsafe {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            sync_a11y();
        }
        // SAFETY: destroying our own window on its thread (no state borrow is held here).
        Effect::Close => unsafe {
            let _ = DestroyWindow(hwnd);
        },
        Effect::Menu(index) => {
            if open_more_menu(hwnd, index) {
                // SAFETY: as above; the menu loop has ended and no borrow is held.
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
            }
        }
        Effect::ContextMenu { index, keyboard } => {
            // SAFETY: repainting our own window: the focus ring may have moved.
            let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
            // SAFETY: posting to our own window.
            let _ = unsafe {
                PostMessageW(
                    Some(hwnd),
                    WM_OPEN_CONTEXT_MENU,
                    WPARAM(index),
                    LPARAM(isize::from(keyboard)),
                )
            };
            sync_a11y();
        }
    }
    LRESULT(0)
}

/// One entry of a native menu.
struct NativeItem {
    text: String,
    bitmap: Option<HBITMAP>,
    enabled: bool,
    /// Drawn bold.
    default: bool,
}

/// Shows a native menu owned by the popup with its top-left corner at `at` (screen pixels;
/// Windows flips it when there is no room), in the popup's light or dark look, and waits for the
/// choice. `None` entries are separators. `keyboard`: the first entry is selected right away, as
/// menus opened from the keyboard do. Returns the index of the chosen entry.
fn track_menu(
    hwnd: HWND,
    entries: &[Option<NativeItem>],
    at: POINT,
    light: bool,
    keyboard: bool,
) -> Option<usize> {
    // SAFETY: no arguments; the menu is destroyed below.
    let menu = unsafe { CreatePopupMenu() }.ok()?;
    // The menu would follow the system theme; show it in the popup's.
    let previous_mode = set_menu_mode(light);
    for (n, entry) in entries.iter().enumerate() {
        let mut info = MENUITEMINFOW {
            cbSize: std::mem::size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_ID | MIIM_FTYPE,
            fType: MFT_SEPARATOR,
            wID: n as u32 + 1,
            ..Default::default()
        };
        let text;
        if let Some(item) = entry {
            text = HSTRING::from(item.text.as_str());
            info.fMask |= MIIM_STRING | MIIM_STATE;
            info.fType = MFT_STRING;
            info.dwTypeData = windows::core::PWSTR(text.as_ptr().cast_mut());
            let mut state = MENU_ITEM_STATE(0);
            if !item.enabled {
                state |= MFS_DISABLED;
            }
            if item.default {
                state |= MFS_DEFAULT;
            }
            info.fState = state;
            if let Some(bitmap) = item.bitmap {
                info.fMask |= MIIM_BITMAP;
                info.hbmpItem = bitmap;
            }
        }
        // SAFETY: the menu from above; `info` and the string it points to live until the call
        // returns (the menu copies the string).
        let _ = unsafe { InsertMenuItemW(menu, n as u32, true, &info) };
    }
    if keyboard {
        // The menu's loop takes this key press from the queue and selects the first entry.
        // SAFETY: posting to our own window.
        let _ = unsafe {
            PostMessageW(
                Some(hwnd),
                WM_KEYDOWN,
                WPARAM(usize::from(VK_DOWN.0)),
                LPARAM(0),
            )
        };
    }
    // SAFETY: shows the menu from above for our own window and waits for the choice.
    let command = unsafe {
        TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_LEFTALIGN | TPM_TOPALIGN,
            at.x,
            at.y,
            None,
            hwnd,
            None,
        )
    }
    .0;
    // SAFETY: the menu from above, no longer shown.
    let _ = unsafe { DestroyMenu(menu) };
    restore_menu_mode(previous_mode);
    usize::try_from(command).ok().and_then(|c| c.checked_sub(1))
}

/// The bottom-left corner of a layout rectangle in screen pixels.
fn below(hwnd: HWND, rect: layout::Rect, scale: f32) -> Option<POINT> {
    let mut at = POINT {
        x: (rect.x * scale).round() as i32,
        y: (rect.bottom() * scale).round() as i32,
    };
    // SAFETY: converting a point for our own window.
    unsafe { ClientToScreen(hwnd, &mut at) }
        .as_bool()
        .then_some(at)
}

/// Stores the chosen action, so the popup closes and runs it.
fn choose(action: Action) {
    STATE.with(|s| {
        if let Ok(mut guard) = s.try_borrow_mut()
            && let Some(state) = guard.as_mut()
        {
            state.action = Some(action);
        }
    });
}

/// Shows the menu of the game behind item `index` (see [`menu::game_menu`]): below the item
/// when opened from the keyboard, else at the cursor. The game's launch profiles are asked for
/// now. Returns whether an entry was chosen (its action is stored, so the popup closes).
fn open_game_menu(hwnd: HWND, index: usize, keyboard: bool) -> bool {
    let Some((game, rect, scale, light, texts, profiles)) = STATE.with(|s| {
        let guard = s.try_borrow().ok()?;
        let state = guard.as_ref()?;
        let item = state.layout.items.get(index)?;
        Some((
            item.game()?,
            item.rect,
            state.scale,
            state.data.light,
            state.data.texts.clone(),
            std::rc::Rc::clone(&state.profiles),
        ))
    }) else {
        return false;
    };
    // Outside the state borrow: the app reads its database here.
    let entries = menu::game_menu(game, &profiles(game), &texts);
    let at = if keyboard {
        below(hwnd, rect, scale)
    } else {
        let mut p = POINT::default();
        // SAFETY: reading the cursor position into an owned struct.
        unsafe { GetCursorPos(&mut p) }.is_ok().then_some(p)
    };
    let Some(at) = at else {
        return false;
    };
    let native: Vec<Option<NativeItem>> = entries
        .iter()
        .map(|entry| match entry {
            MenuEntry::Item {
                text,
                hint,
                enabled,
                default,
                ..
            } => Some(NativeItem {
                text: menu::native_text(text, hint.as_deref()),
                bitmap: None,
                enabled: *enabled,
                default: *default,
            }),
            MenuEntry::Separator => None,
        })
        .collect();
    let chosen = track_menu(hwnd, &native, at, light, keyboard).and_then(|n| entries.get(n));
    let Some(MenuEntry::Item { action, .. }) = chosen else {
        return false;
    };
    choose(action.clone());
    true
}

/// Shows the native menu of the quick-launch entries that did not fit, below the "..." tile
/// (Windows flips it up when there is no room). Returns whether an entry was chosen (its
/// action is stored, so the popup closes).
fn open_more_menu(hwnd: HWND, item: usize) -> bool {
    let Some((rect, scale, entries, icons, light)) = STATE.with(|s| {
        let guard = s.try_borrow().ok()?;
        let state = guard.as_ref()?;
        let rect = state.layout.items.get(item)?.rect;
        let from = state.layout.overflow_from?;
        let entries: Vec<(String, Action)> = state
            .data
            .launchers
            .iter()
            .skip(from)
            .map(|l| (l.name.replace('&', "&&"), l.action()))
            .collect();
        // A small icon per entry: the app's own icon, else the store's logo.
        let side = (16.0 * state.scale).round().max(16.0) as u32;
        let light = state.data.light;
        let icons: Vec<Option<Vec<u8>>> = state
            .data
            .launchers
            .iter()
            .skip(from)
            .map(|l| {
                let image = l
                    .image
                    .as_deref()
                    .and_then(|p| load_icon_rgba(p).and_then(|icon| scale_icon(&icon, side)));
                match image {
                    Some(icon) => Some(Pixels::from_rgba(&icon).bgra),
                    None if !l.icon.is_empty() => state.renderer.menu_icon(&l.icon, side, light),
                    None => None,
                }
            })
            .collect();
        Some((rect, state.scale, entries, icons, state.data.light))
    }) else {
        return false;
    };
    let Some(at) = below(hwnd, rect, scale) else {
        return false;
    };
    let side = (16.0 * scale).round().max(16.0) as i32;
    let native: Vec<Option<NativeItem>> = entries
        .iter()
        .enumerate()
        .map(|(n, (name, _))| {
            Some(NativeItem {
                text: name.clone(),
                bitmap: icons
                    .get(n)
                    .and_then(|pixels| pixels.as_deref())
                    .and_then(|pixels| menu_bitmap(pixels, side)),
                enabled: true,
                default: false,
            })
        })
        .collect();
    let chosen = track_menu(hwnd, &native, at, light, false);
    for bitmap in native.iter().flatten().filter_map(|item| item.bitmap) {
        // SAFETY: the menu that showed the bitmap is destroyed.
        unsafe {
            let _ = DeleteObject(bitmap.into());
        }
    }
    let Some(action) = chosen
        .and_then(|c| entries.into_iter().nth(c))
        .map(|(_, a)| a)
    else {
        return false;
    };
    choose(action);
    true
}

/// `uxtheme.dll` ordinals that set how the process's menus are themed (undocumented, but used by
/// many apps and stable since Windows 10 1903; before that, 135 had another signature).
const SET_PREFERRED_APP_MODE: u16 = 135;
const FLUSH_MENU_THEMES: u16 = 136;
/// Windows 10 1903, the first build with the signatures above.
const MENU_THEME_MIN_BUILD: u32 = 18362;
/// `PreferredAppMode` values: 2 forces dark menus, 3 forces light ones.
const FORCE_DARK: i32 = 2;
const FORCE_LIGHT: i32 = 3;

/// The two uxtheme functions that theme menus, looked up once per process.
struct MenuTheme {
    /// `int SetPreferredAppMode(int)`
    set_mode: unsafe extern "system" fn(i32) -> i32,
    /// `void FlushMenuThemes()`
    flush: unsafe extern "system" fn(),
    /// Keeps uxtheme loaded while the pointers above are used (for the process's lifetime).
    _library: Library,
}

/// The menu theme functions, or `None` before Windows 10 1903 or when uxtheme lacks them.
fn menu_theme() -> Option<&'static MenuTheme> {
    static THEME: std::sync::OnceLock<Option<MenuTheme>> = std::sync::OnceLock::new();
    THEME
        .get_or_init(|| {
            if windows_build() < MENU_THEME_MIN_BUILD {
                return None;
            }
            let library = Library::system(w!("uxtheme.dll"))?;
            let set_mode = library.ordinal(SET_PREFERRED_APP_MODE)?;
            let flush = library.ordinal(FLUSH_MENU_THEMES)?;
            Some(MenuTheme {
                // SAFETY: from 1903 on (checked above), ordinal 135 is
                // `int SetPreferredAppMode(int)`; both are plain function pointers.
                set_mode: unsafe {
                    std::mem::transmute::<
                        unsafe extern "system" fn() -> isize,
                        unsafe extern "system" fn(i32) -> i32,
                    >(set_mode)
                },
                // SAFETY: as above, ordinal 136 is `void FlushMenuThemes()`.
                flush: unsafe {
                    std::mem::transmute::<
                        unsafe extern "system" fn() -> isize,
                        unsafe extern "system" fn(),
                    >(flush)
                },
                _library: library,
            })
        })
        .as_ref()
}

/// Makes menus light or dark regardless of the system theme. Returns the mode that was set before
/// (for [`restore_menu_mode`]), or `None` when the system does not offer this.
fn set_menu_mode(light: bool) -> Option<i32> {
    let theme = menu_theme()?;
    // SAFETY: the function has this signature (see `menu_theme`) and takes a plain value.
    let previous = unsafe { (theme.set_mode)(if light { FORCE_LIGHT } else { FORCE_DARK }) };
    // SAFETY: as above; no arguments.
    unsafe { (theme.flush)() };
    Some(previous)
}

/// Puts the menu theming back the way `set_menu_mode` found it.
fn restore_menu_mode(previous: Option<i32>) {
    let (Some(previous), Some(theme)) = (previous, menu_theme()) else {
        return;
    };
    // SAFETY: as in `set_menu_mode`.
    unsafe { (theme.set_mode)(previous) };
    // SAFETY: as in `set_menu_mode`.
    unsafe { (theme.flush)() };
}

/// A top-down 32-bit bitmap for a menu item from premultiplied BGRA pixels (`side` x `side`).
fn menu_bitmap(pixels: &[u8], side: i32) -> Option<HBITMAP> {
    let len = usize::try_from(side).ok()?.pow(2) * 4;
    if pixels.len() != len {
        return None;
    }
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: side,
            biHeight: -side,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = std::ptr::null_mut();
    // SAFETY: an owned header describing `side` x `side` 32-bit pixels; `bits` is an out pointer.
    let bitmap =
        unsafe { CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0) }.ok()?;
    if bits.is_null() {
        // SAFETY: the bitmap created above, used nowhere else.
        let _ = unsafe { DeleteObject(bitmap.into()) };
        return None;
    }
    // SAFETY: the DIB section owns `len` bytes at `bits` (checked above to match the source);
    // the pointer is only written through right here.
    unsafe { std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits.cast::<u8>(), len) };
    Some(bitmap)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{PopupGame, PopupGames, PopupTexts};
    use uuid::Uuid;
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
    use windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationInvokePattern, TreeScope_Descendants,
        UIA_ButtonControlTypeId, UIA_InvokePatternId,
    };

    fn no_profiles() -> ProfileSource {
        std::rc::Rc::new(|_| Vec::new())
    }

    const ANCHOR: ScreenRect = ScreenRect {
        x: 100,
        y: 100,
        w: 24,
        h: 24,
    };

    /// Sends a mouse button's down and up messages at a logical point of a popup that is never
    /// shown, and returns what the popup chose.
    fn click(down: u32, up: u32, modifiers: usize, x: f32, y: f32) -> Option<Action> {
        let data = PopupData {
            games: PopupGames {
                recent: vec![PopupGame {
                    id: Uuid::from_u128(1),
                    name: "Hades".into(),
                    icon: None,
                    cover: None,
                }],
                favorites: vec![],
            },
            ..PopupData::default()
        };
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        let window = std::thread::spawn(move || {
            run_with(ANCHOR, data, no_profiles(), false, |hwnd| {
                tx.send(hwnd.0 as isize).unwrap();
            })
            .unwrap()
        });
        let hwnd = HWND(rx.recv().unwrap() as *mut _);
        let scale = monitor_for(ANCHOR).1;
        let (px, py) = ((x * scale) as isize, (y * scale) as isize);
        let at = LPARAM((py << 16) | px);
        // SAFETY: posting to a window of the test's other thread.
        unsafe { PostMessageW(Some(hwnd), down, WPARAM(modifiers), at) }.unwrap();
        // SAFETY: as above.
        unsafe { PostMessageW(Some(hwnd), up, WPARAM(modifiers), at) }.unwrap();
        // When nothing was chosen the popup is still open: closed like Escape does. (When
        // something was, the window may already be gone and this fails.)
        // SAFETY: as above.
        let _ = unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        window.join().unwrap()
    }

    /// The middle of the first recent tile, in logical pixels.
    const TILE: (f32, f32) = (
        layout::PADDING + 20.0,
        layout::PADDING + layout::LABEL_HEIGHT + 40.0,
    );

    #[test]
    fn left_click_plays_and_middle_click_opens_the_game_page() {
        let id = Uuid::from_u128(1);
        assert_eq!(
            click(WM_LBUTTONDOWN, WM_LBUTTONUP, 0, TILE.0, TILE.1),
            Some(Action::Launch(id))
        );
        assert_eq!(
            click(WM_MBUTTONDOWN, WM_MBUTTONUP, 0, TILE.0, TILE.1),
            Some(Action::OpenGame(id))
        );
        // Outside any item nothing happens.
        assert_eq!(click(WM_MBUTTONDOWN, WM_MBUTTONUP, 0, 2.0, 2.0), None);
    }

    #[test]
    fn a_second_click_while_opening_does_not_open_another_popup() {
        let mut slot = Slot::Closed;
        assert_eq!(claim(&mut slot, false), Claim::Open);
        assert_eq!(slot, Slot::Opening, "marked before the thread starts");
        // The second click of a quick double click: the window does not exist yet.
        assert_eq!(claim(&mut slot, false), Claim::Ignore);
        assert_eq!(slot, Slot::Opening);
        // Once the window is there, a click closes it.
        slot = Slot::Open(42);
        assert_eq!(claim(&mut slot, false), Claim::Close(42));
        // The click that closed it (it deactivated the popup) does not reopen it.
        slot = Slot::Closed;
        assert_eq!(claim(&mut slot, true), Claim::Ignore);
        assert_eq!(slot, Slot::Closed);
    }

    #[test]
    fn a_panic_in_the_window_procedure_closes_the_popup_instead_of_aborting() {
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        let window = std::thread::spawn(move || {
            run_with(ANCHOR, PopupData::default(), no_profiles(), false, |hwnd| {
                tx.send(hwnd.0 as isize).unwrap();
            })
            .unwrap()
        });
        let hwnd = HWND(rx.recv().unwrap() as *mut _);
        // SAFETY: posting to a window of the test's other thread.
        unsafe { PostMessageW(Some(hwnd), WM_TEST_PANIC, WPARAM(0), LPARAM(0)).unwrap() };
        // The message loop ended without a choice, and this process is still alive.
        assert_eq!(window.join().unwrap(), None);
    }

    /// The popup as a screen reader sees it, through the real UI Automation client API, on a
    /// window that is never shown: every item is a named button, and invoking one runs it.
    #[test]
    #[expect(
        clippy::multiple_unsafe_ops_per_block,
        reason = "UI Automation client calls on owned COM objects, all under one invariant"
    )]
    fn screen_readers_see_and_invoke_the_items() {
        let data = PopupData {
            light: false,
            bar_bottom: false,
            games: PopupGames {
                recent: vec![PopupGame {
                    id: Uuid::from_u128(1),
                    name: "Hades".into(),
                    icon: None,
                    cover: None,
                }],
                favorites: vec![],
            },
            launchers: vec![crate::PopupLauncher::store(
                "steam",
                "Steam",
                crate::test_icons::STEAM,
            )],
            launcher_rows: 3,
            update: None,
            texts: PopupTexts::default(),
        };
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        let window = std::thread::spawn(move || {
            run_with(ANCHOR, data, no_profiles(), false, |hwnd| {
                tx.send(hwnd.0 as isize).unwrap();
            })
            .unwrap()
        });
        let hwnd = HWND(rx.recv().unwrap() as *mut _);

        let _com = Com::multithreaded();
        // SAFETY: COM client calls on owned interfaces; the window lives on its own thread.
        let buttons = unsafe {
            let uia: IUIAutomation =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).unwrap();
            let root = uia.ElementFromHandle(hwnd).unwrap();
            let all = root
                .FindAll(TreeScope_Descendants, &uia.CreateTrueCondition().unwrap())
                .unwrap();
            let mut buttons = Vec::new();
            for i in 0..all.Length().unwrap() {
                let element = all.GetElement(i).unwrap();
                if element.CurrentControlType().unwrap() == UIA_ButtonControlTypeId {
                    let name = element.CurrentName().unwrap().display().to_string();
                    buttons.push((name, element));
                }
            }
            let names: Vec<&str> = buttons.iter().map(|(n, _)| n.as_str()).collect();
            assert_eq!(
                names,
                ["Open Steam", "Hades", "Open Questkeep", "Exit Questkeep"]
            );
            buttons
        };
        // SAFETY: as above.
        unsafe {
            let invoke: IUIAutomationInvokePattern = buttons[2]
                .1
                .GetCurrentPatternAs(UIA_InvokePatternId)
                .unwrap();
            invoke.Invoke().unwrap();
        }
        assert_eq!(window.join().unwrap(), Some(Action::OpenWindow));
    }
}
