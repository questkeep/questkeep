//! The popup as an X11 window placed at absolute root coordinates: in an X11 session, and through
//! XWayland in a Wayland session (the route for GNOME, which has no layer-shell). Two modes: a
//! managed window with hints that ask the window manager to keep its position, or an
//! override-redirect window with pointer and keyboard grabs (like X11 menus).

use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use x11rb::connection::Connection;
use x11rb::properties::{WmSizeHints, WmSizeHintsSpecification};
use x11rb::protocol::Event;
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::xproto::*;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;
use x11rb::{COPY_DEPTH_FROM_PARENT, COPY_FROM_PARENT, CURRENT_TIME};

use crate::place::{Rect, place};
use crate::sni::TrayEvent;
use crate::ui::{Done, Key, Ui, size};
use crate::{Config, log};

/// Logs the X server's screen and monitors. False without an X11 display.
pub fn probe() -> bool {
    let (conn, screen_num) = match x11rb::connect(None) {
        Ok(c) => c,
        Err(e) => {
            log!("x11: no display ({e})");
            return false;
        }
    };
    let screen = &conn.setup().roots[screen_num];
    log!(
        "x11: vendor {:?}, root {}x{} px, depth {}",
        String::from_utf8_lossy(&conn.setup().vendor),
        screen.width_in_pixels,
        screen.height_in_pixels,
        screen.root_depth
    );
    for m in monitors(&conn, screen.root) {
        log!("x11: monitor {m:?}");
    }
    if let Ok(reply) = conn
        .query_pointer(screen.root)
        .map_err(|e| e.to_string())
        .and_then(|c| c.reply().map_err(|e| e.to_string()))
    {
        log!("x11: pointer now at ({}, {})", reply.root_x, reply.root_y);
    }
    true
}

fn monitors(conn: &RustConnection, root: Window) -> Vec<Rect> {
    let Ok(reply) = conn.randr_get_monitors(root, true).map(|c| c.reply()) else {
        return Vec::new();
    };
    reply
        .map(|r| {
            r.monitors
                .iter()
                .map(|m| Rect {
                    x: m.x as i32,
                    y: m.y as i32,
                    w: m.width as i32,
                    h: m.height as i32,
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn show(point: (i32, i32), rx: &Receiver<TrayEvent>, config: &Config) -> Result<Done, String> {
    run(point, rx, config).map_err(|e| e.to_string())
}

fn run(
    point: (i32, i32),
    rx: &Receiver<TrayEvent>,
    config: &Config,
) -> Result<Done, Box<dyn std::error::Error>> {
    let started = Instant::now();
    let (conn, screen_num) = x11rb::connect(None)?;
    let screen = conn.setup().roots[screen_num].clone();
    let root = screen.root;

    let pointer = conn.query_pointer(root)?.reply()?;
    log!(
        "x11: pointer at ({}, {}) when the popup opens",
        pointer.root_x,
        pointer.root_y
    );

    let scaled = (
        (point.0 as f64 * config.x11_scale) as i32,
        (point.1 as f64 * config.x11_scale) as i32,
    );
    let mut rects = monitors(&conn, root);
    if rects.is_empty() {
        rects.push(Rect {
            x: 0,
            y: 0,
            w: screen.width_in_pixels as i32,
            h: screen.height_in_pixels as i32,
        });
    }
    let (w, h) = size();
    let (_, x, y) = place(scaled, (w as i32, h as i32), &rects).ok_or("no monitors")?;
    log!(
        "x11: click ({}, {}) x scale {} = ({}, {}); popup requested at ({x}, {y})",
        point.0,
        point.1,
        config.x11_scale,
        scaled.0,
        scaled.1
    );

    let win = conn.generate_id()?;
    let events = EventMask::EXPOSURE
        | EventMask::KEY_PRESS
        | EventMask::BUTTON_PRESS
        | EventMask::POINTER_MOTION
        | EventMask::LEAVE_WINDOW
        | EventMask::FOCUS_CHANGE
        | EventMask::STRUCTURE_NOTIFY;
    conn.create_window(
        COPY_DEPTH_FROM_PARENT,
        win,
        root,
        x as i16,
        y as i16,
        w as u16,
        h as u16,
        0,
        WindowClass::INPUT_OUTPUT,
        COPY_FROM_PARENT,
        &CreateWindowAux::new()
            .background_pixel(0x1e1f24)
            .override_redirect(u32::from(config.x11_override))
            .event_mask(events),
    )?;
    let atom = |name: &str| -> Result<Atom, Box<dyn std::error::Error>> {
        Ok(conn.intern_atom(false, name.as_bytes())?.reply()?.atom)
    };
    conn.change_property8(
        PropMode::REPLACE,
        win,
        AtomEnum::WM_NAME,
        AtomEnum::STRING,
        b"Questkeep tray test",
    )?;
    conn.change_property8(
        PropMode::REPLACE,
        win,
        AtomEnum::WM_CLASS,
        AtomEnum::STRING,
        b"questkeep-tray-popup\0Questkeep\0",
    )?;
    let wm_delete = atom("WM_DELETE_WINDOW")?;
    conn.change_property32(
        PropMode::REPLACE,
        win,
        atom("WM_PROTOCOLS")?,
        AtomEnum::ATOM,
        &[wm_delete],
    )?;

    let type_atom = format!("_NET_WM_WINDOW_TYPE_{}", config.x11_type.to_uppercase());
    conn.change_property32(
        PropMode::REPLACE,
        win,
        atom("_NET_WM_WINDOW_TYPE")?,
        AtomEnum::ATOM,
        &[atom(&type_atom)?],
    )?;
    if !config.x11_override {
        let states = [
            atom("_NET_WM_STATE_ABOVE")?,
            atom("_NET_WM_STATE_SKIP_TASKBAR")?,
            atom("_NET_WM_STATE_SKIP_PAGER")?,
        ];
        conn.change_property32(
            PropMode::REPLACE,
            win,
            atom("_NET_WM_STATE")?,
            AtomEnum::ATOM,
            &states,
        )?;
        // _MOTIF_WM_HINTS: flags = decorations, decorations = none.
        let motif = atom("_MOTIF_WM_HINTS")?;
        conn.change_property32(PropMode::REPLACE, win, motif, motif, &[2, 0, 0, 0, 0])?;
        let mut hints = WmSizeHints::new();
        hints.position = Some((WmSizeHintsSpecification::UserSpecified, x, y));
        hints.size = Some((WmSizeHintsSpecification::UserSpecified, w as i32, h as i32));
        hints.min_size = Some((w as i32, h as i32));
        hints.max_size = Some((w as i32, h as i32));
        hints.set_normal_hints(&conn, win)?;
    }
    conn.map_window(win)?;
    conn.flush()?;

    let gc = conn.generate_id()?;
    conn.create_gc(gc, win, &CreateGCAux::new())?;

    let mut ui = Ui::default();
    let mut shown = false;
    let mut focused = false;
    loop {
        while let Some(event) = conn.poll_for_event()? {
            match event {
                Event::MapNotify(_) => {
                    let pos = conn.translate_coordinates(win, root, 0, 0)?.reply()?;
                    log!(
                        "x11: mapped after {} ms at ({}, {}) (requested ({x}, {y}){})",
                        started.elapsed().as_millis(),
                        pos.dst_x,
                        pos.dst_y,
                        if (pos.dst_x as i32, pos.dst_y as i32) == (x, y) {
                            ", exact"
                        } else {
                            ", MOVED"
                        }
                    );
                    if config.x11_override {
                        let p = conn
                            .grab_pointer(
                                true,
                                win,
                                EventMask::BUTTON_PRESS | EventMask::POINTER_MOTION,
                                GrabMode::ASYNC,
                                GrabMode::ASYNC,
                                x11rb::NONE,
                                x11rb::NONE,
                                CURRENT_TIME,
                            )?
                            .reply()?;
                        let k = conn
                            .grab_keyboard(
                                true,
                                win,
                                CURRENT_TIME,
                                GrabMode::ASYNC,
                                GrabMode::ASYNC,
                            )?
                            .reply()?;
                        log!(
                            "x11: pointer grab {:?}, keyboard grab {:?}",
                            p.status,
                            k.status
                        );
                    } else {
                        conn.set_input_focus(InputFocus::PARENT, win, CURRENT_TIME)?;
                        let active = atom("_NET_ACTIVE_WINDOW")?;
                        let msg = ClientMessageEvent::new(32, win, active, [1u32, 0, 0, 0, 0]);
                        conn.send_event(
                            false,
                            root,
                            EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                            msg,
                        )?;
                        log!("x11: asked for focus (SetInputFocus + _NET_ACTIVE_WINDOW)");
                    }
                    conn.flush()?;
                }
                Event::ConfigureNotify(e) => {
                    log!("x11: configure ({}, {}) {}x{}", e.x, e.y, e.width, e.height);
                }
                Event::Expose(e) if e.count == 0 => {
                    draw(&conn, win, gc, &ui, screen.root_depth)?;
                    if !shown {
                        shown = true;
                        log!(
                            "x11: first frame after {} ms",
                            started.elapsed().as_millis()
                        );
                    }
                }
                Event::FocusIn(e) => {
                    if e.mode == NotifyMode::NORMAL || e.mode == NotifyMode::WHILE_GRABBED {
                        focused = true;
                        log!(
                            "x11: focus in ({:?}) after {} ms",
                            e.mode,
                            started.elapsed().as_millis()
                        );
                    }
                }
                Event::FocusOut(e) => {
                    log!("x11: focus out ({:?}, {:?})", e.mode, e.detail);
                    if focused && e.mode == NotifyMode::NORMAL && !config.x11_override {
                        return Ok(Done::FocusLost);
                    }
                }
                Event::KeyPress(e) => {
                    let key = match e.detail {
                        9 => Key::Escape,
                        36 | 104 => Key::Enter,
                        111 => Key::Up,
                        113 => Key::Left,
                        114 => Key::Right,
                        116 => Key::Down,
                        23 => Key::Tab,
                        other => {
                            log!("x11: key code {other}");
                            continue;
                        }
                    };
                    if let Some(done) = ui.key(key) {
                        return Ok(done);
                    }
                    draw(&conn, win, gc, &ui, screen.root_depth)?;
                }
                Event::MotionNotify(e) => {
                    let hover = if e.event == win {
                        ui.tile_at(e.event_x as f64, e.event_y as f64)
                    } else {
                        None
                    };
                    if hover != ui.hover {
                        ui.hover = hover;
                        draw(&conn, win, gc, &ui, screen.root_depth)?;
                    }
                }
                Event::LeaveNotify(_) => {
                    if ui.hover.take().is_some() {
                        draw(&conn, win, gc, &ui, screen.root_depth)?;
                    }
                }
                Event::ButtonPress(e) => {
                    let inside = e.event == win
                        && e.event_x >= 0
                        && e.event_y >= 0
                        && (e.event_x as u32) < w
                        && (e.event_y as u32) < h;
                    if !inside {
                        return Ok(Done::ClickedOutside);
                    }
                    if e.detail == 1
                        && let Some(tile) = ui.tile_at(e.event_x as f64, e.event_y as f64)
                    {
                        return Ok(Done::Chose(tile));
                    }
                }
                Event::ClientMessage(e) if e.data.as_data32()[0] == wm_delete => {
                    return Ok(Done::Closed);
                }
                Event::UnmapNotify(_) | Event::DestroyNotify(_) => return Ok(Done::Closed),
                _ => {}
            }
        }
        if rx.try_recv().is_ok() {
            return Ok(Done::Toggled);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Puts the rendered popup into the window in strips (stays under the core request size limit).
fn draw(
    conn: &RustConnection,
    win: Window,
    gc: Gcontext,
    ui: &Ui,
    depth: u8,
) -> Result<(), Box<dyn std::error::Error>> {
    let (w, h) = size();
    let mut pixels = vec![0u32; (w * h) as usize];
    ui.render(&mut pixels, 1);
    const STRIP: u32 = 32;
    for top in (0..h).step_by(STRIP as usize) {
        let rows = STRIP.min(h - top);
        let data: Vec<u8> = pixels[(top * w) as usize..((top + rows) * w) as usize]
            .iter()
            .flat_map(|p| p.to_le_bytes())
            .collect();
        conn.put_image(
            ImageFormat::Z_PIXMAP,
            win,
            gc,
            w as u16,
            rows as u16,
            0,
            top as i16,
            0,
            depth,
            &data,
        )?;
    }
    conn.flush()?;
    Ok(())
}
