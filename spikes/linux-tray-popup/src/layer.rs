//! The popup as a wlr-layer-shell surface: pinned to the top-left corner of the monitor holding
//! the click, with margins that put it next to the click. KDE Plasma, wlroots compositors (Sway,
//! Hyprland, ...), COSMIC and niri have layer-shell; GNOME does not.

use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState},
    dispatch2::Dispatch2,
    output::{OutputHandler, OutputState},
    reexports::{
        calloop::EventLoop,
        calloop_wayland_source::WaylandSource,
        client::{
            Connection, QueueHandle, WEnum,
            globals::registry_queue_init,
            protocol::{wl_keyboard, wl_output, wl_pointer, wl_seat, wl_shm, wl_surface},
        },
    },
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{Capability, SeatHandler, SeatState},
    shell::{
        WaylandSurface,
        wlr_layer::{
            Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
            LayerSurfaceConfigure,
        },
    },
    shm::{Shm, ShmHandler, slot::SlotPool},
};

use crate::place::{Rect, place};
use crate::sni::TrayEvent;
use crate::ui::{Done, Key, Ui, size};
use crate::{Config, log};

pub struct WaylandInfo {
    pub layer_shell: bool,
}

/// Logs the compositor's globals of interest and its outputs. None without a Wayland session.
pub fn probe() -> Option<WaylandInfo> {
    let conn = match Connection::connect_to_env() {
        Ok(conn) => conn,
        Err(e) => {
            log!("wayland: no connection ({e})");
            return None;
        }
    };
    let (globals, mut queue) = registry_queue_init::<App>(&conn).ok()?;
    let interesting = [
        "zwlr_layer_shell_v1",
        "xdg_activation_v1",
        "wp_fractional_scale_manager_v1",
        "zxdg_output_manager_v1",
        "org_kde_plasma_shell",
        "org_kde_kwin_server_decoration_manager",
        "xdg_wm_dialog_v1",
        "zwp_xwayland_keyboard_grab_manager_v1",
    ];
    let list = globals.contents().clone_list();
    for name in interesting {
        let version = list.iter().find(|g| g.interface == name).map(|g| g.version);
        log!(
            "wayland: {name}: {}",
            version.map_or("absent".into(), |v| format!("v{v}"))
        );
    }
    let qh = queue.handle();
    let mut app = App::new(&globals, &qh).ok()?;
    let _ = queue.roundtrip(&mut app);
    let _ = queue.roundtrip(&mut app);
    for (_, rect, scale, name) in app.monitors() {
        log!("wayland: output {name}: logical {rect:?}, integer scale {scale}");
    }
    Some(WaylandInfo {
        layer_shell: list.iter().any(|g| g.interface == "zwlr_layer_shell_v1"),
    })
}

/// Opens the popup at `point` and runs it until it closes.
pub fn show(point: (i32, i32), rx: &Receiver<TrayEvent>, config: &Config) -> Result<Done, String> {
    let started = Instant::now();
    let conn = Connection::connect_to_env().map_err(|e| e.to_string())?;
    let (globals, mut queue) = registry_queue_init::<App>(&conn).map_err(|e| e.to_string())?;
    let qh = queue.handle();
    let mut app = App::new(&globals, &qh)?;
    let layer_shell = LayerShell::bind(&globals, &qh).map_err(|e| format!("layer-shell: {e}"))?;
    queue.roundtrip(&mut app).map_err(|e| e.to_string())?;
    queue.roundtrip(&mut app).map_err(|e| e.to_string())?;

    let monitors = app.monitors();
    let rects: Vec<Rect> = monitors.iter().map(|m| m.1).collect();
    let (w, h) = size();
    let (index, x, y) =
        place(point, (w as i32, h as i32), &rects).ok_or("the compositor reported no outputs")?;
    let (output, rect, scale, name) = &monitors[index];
    app.scale = (*scale).max(1) as u32;
    log!(
        "layer: click ({}, {}) is on output {name} {rect:?}; popup at ({x}, {y}) = margins left {} top {}",
        point.0,
        point.1,
        x - rect.x,
        y - rect.y
    );

    let surface = app.compositor.create_surface(&qh);
    let layer = layer_shell.create_layer_surface(
        &qh,
        surface,
        Layer::Overlay,
        Some("questkeep-tray-popup"),
        Some(output),
    );
    layer.set_anchor(Anchor::TOP | Anchor::LEFT);
    layer.set_margin(y - rect.y, 0, 0, x - rect.x);
    layer.set_size(w, h);
    layer.set_exclusive_zone(-1);
    layer.set_keyboard_interactivity(if config.exclusive_keyboard {
        KeyboardInteractivity::Exclusive
    } else {
        KeyboardInteractivity::OnDemand
    });
    layer.wl_surface().set_buffer_scale(app.scale as i32);
    layer.commit();
    app.layer = Some(layer);
    app.started = started;

    let mut event_loop: EventLoop<App> = EventLoop::try_new().map_err(|e| e.to_string())?;
    WaylandSource::new(conn, queue)
        .insert(event_loop.handle())
        .map_err(|e| e.error.to_string())?;
    loop {
        event_loop
            .dispatch(Duration::from_millis(30), &mut app)
            .map_err(|e| e.to_string())?;
        if let Some(done) = app.done.take() {
            return Ok(done);
        }
        if rx.try_recv().is_ok() {
            return Ok(Done::Toggled);
        }
    }
}

struct App {
    registry_state: RegistryState,
    seat_state: SeatState,
    output_state: OutputState,
    compositor: CompositorState,
    shm: Shm,
    pool: SlotPool,
    layer: Option<LayerSurface>,
    scale: u32,
    ui: Ui,
    done: Option<Done>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    pointer: Option<wl_pointer::WlPointer>,
    focused: bool,
    shown: bool,
    started: Instant,
}

impl App {
    fn new(
        globals: &smithay_client_toolkit::reexports::client::globals::GlobalList,
        qh: &QueueHandle<App>,
    ) -> Result<App, String> {
        let shm = Shm::bind(globals, qh).map_err(|e| format!("wl_shm: {e}"))?;
        let (w, h) = size();
        Ok(App {
            registry_state: RegistryState::new(globals),
            seat_state: SeatState::new(globals, qh),
            output_state: OutputState::new(globals, qh),
            compositor: CompositorState::bind(globals, qh)
                .map_err(|e| format!("wl_compositor: {e}"))?,
            pool: SlotPool::new((w * h * 4 * 4) as usize, &shm).map_err(|e| e.to_string())?,
            shm,
            layer: None,
            scale: 1,
            ui: Ui::default(),
            done: None,
            keyboard: None,
            pointer: None,
            focused: false,
            shown: false,
            started: Instant::now(),
        })
    }

    /// Outputs with their logical rectangle, integer scale and name.
    fn monitors(&self) -> Vec<(wl_output::WlOutput, Rect, i32, String)> {
        self.output_state
            .outputs()
            .filter_map(|o| {
                let info = self.output_state.info(&o)?;
                let (x, y) = info.logical_position.unwrap_or(info.location);
                let (w, h) = info
                    .logical_size
                    .or_else(|| info.modes.iter().find(|m| m.current).map(|m| m.dimensions))?;
                let name = info.name.clone().unwrap_or_else(|| info.model.clone());
                Some((o, Rect { x, y, w, h }, info.scale_factor, name))
            })
            .collect()
    }

    fn draw(&mut self) {
        let Some(layer) = &self.layer else { return };
        let (w, h) = size();
        let (bw, bh) = (w * self.scale, h * self.scale);
        let mut pixels = vec![0u32; (bw * bh) as usize];
        self.ui.render(&mut pixels, self.scale);
        let Ok((buffer, canvas)) = self.pool.create_buffer(
            bw as i32,
            bh as i32,
            bw as i32 * 4,
            wl_shm::Format::Argb8888,
        ) else {
            log!("layer: no shm buffer");
            return;
        };
        for (chunk, px) in canvas.chunks_exact_mut(4).zip(&pixels) {
            chunk.copy_from_slice(&px.to_le_bytes());
        }
        layer.wl_surface().damage_buffer(0, 0, bw as i32, bh as i32);
        if buffer.attach_to(layer.wl_surface()).is_ok() {
            layer.commit();
        }
        if !self.shown {
            self.shown = true;
            log!(
                "layer: first frame after {} ms (buffer scale {})",
                self.started.elapsed().as_millis(),
                self.scale
            );
        }
    }

    fn is_ours(&self, surface: &wl_surface::WlSurface) -> bool {
        self.layer
            .as_ref()
            .is_some_and(|l| l.wl_surface() == surface)
    }
}

impl CompositorHandler for App {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        factor: i32,
    ) {
        log!("layer: surface scale factor is {factor}");
        if factor as u32 != self.scale && factor > 0 {
            self.scale = factor as u32;
            if let Some(layer) = &self.layer {
                layer.wl_surface().set_buffer_scale(factor);
            }
            self.draw();
        }
    }
    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: wl_output::Transform,
    ) {
    }
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {}
    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        output: &wl_output::WlOutput,
    ) {
        let name = self
            .output_state
            .info(output)
            .and_then(|i| i.name)
            .unwrap_or_default();
        log!("layer: surface entered output {name}");
    }
    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
}

impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl LayerShellHandler for App {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface) {
        self.done = Some(Done::Closed);
    }

    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &LayerSurface,
        configure: LayerSurfaceConfigure,
        _: u32,
    ) {
        log!("layer: configure, size {:?}", configure.new_size);
        self.draw();
    }
}

impl SeatHandler for App {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
    fn new_capability(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Keyboard && self.keyboard.is_none() {
            self.keyboard = Some(seat.get_keyboard(qh, Keyboard));
        }
        if capability == Capability::Pointer && self.pointer.is_none() {
            self.pointer = Some(seat.get_pointer(qh, Pointer));
        }
    }
    fn remove_capability(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: wl_seat::WlSeat,
        _: Capability,
    ) {
    }
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl ShmHandler for App {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

/// Raw keyboard (evdev key codes), so no libxkbcommon is needed for this test.
struct Keyboard;

impl Dispatch2<wl_keyboard::WlKeyboard, App> for Keyboard {
    fn event(
        &self,
        app: &mut App,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        match event {
            wl_keyboard::Event::Enter { surface, .. } if app.is_ours(&surface) => {
                app.focused = true;
                log!(
                    "layer: keyboard focus gained after {} ms",
                    app.started.elapsed().as_millis()
                );
            }
            wl_keyboard::Event::Leave { surface, .. } if app.is_ours(&surface) => {
                log!("layer: keyboard focus lost");
                if app.focused {
                    app.done = Some(Done::FocusLost);
                }
                app.focused = false;
            }
            wl_keyboard::Event::Key {
                key,
                state: WEnum::Value(wl_keyboard::KeyState::Pressed),
                ..
            } => {
                let key = match key {
                    1 => Key::Escape,
                    28 | 96 => Key::Enter,
                    103 => Key::Up,
                    105 => Key::Left,
                    106 => Key::Right,
                    108 => Key::Down,
                    15 => Key::Tab,
                    other => {
                        log!("layer: key {other}");
                        return;
                    }
                };
                if let Some(done) = app.ui.key(key) {
                    app.done = Some(done);
                } else {
                    app.draw();
                }
            }
            _ => {}
        }
    }
}

struct Pointer;

impl Dispatch2<wl_pointer::WlPointer, App> for Pointer {
    fn event(
        &self,
        app: &mut App,
        _: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        match event {
            wl_pointer::Event::Enter {
                surface,
                surface_x,
                surface_y,
                ..
            } if app.is_ours(&surface) => {
                app.ui.hover = app.ui.tile_at(surface_x, surface_y);
                app.draw();
            }
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => {
                let hover = app.ui.tile_at(surface_x, surface_y);
                if hover != app.ui.hover {
                    app.ui.hover = hover;
                    app.draw();
                }
            }
            wl_pointer::Event::Leave { .. } => {
                app.ui.hover = None;
                app.draw();
            }
            wl_pointer::Event::Button {
                button: 0x110,
                state: WEnum::Value(wl_pointer::ButtonState::Pressed),
                ..
            } => {
                if let Some(tile) = app.ui.hover {
                    app.done = Some(Done::Chose(tile));
                }
            }
            _ => {}
        }
    }
}

impl ProvidesRegistryState for App {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    registry_handlers![OutputState, SeatState];
}

smithay_client_toolkit::delegate_registry!(App);
smithay_client_toolkit::delegate_dispatch2!(App);
