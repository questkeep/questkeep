//! Linux tray popup test: a tray icon without a native menu, and on a right click a custom popup
//! placed next to the click through wlr-layer-shell (KDE, wlroots, COSMIC) or an X11 window
//! (X11 sessions, XWayland on GNOME). Logs everything it learns. See README.md.

#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

mod place;
mod ui;

#[cfg(target_os = "linux")]
mod layer;
#[cfg(target_os = "linux")]
mod sni;
#[cfg(target_os = "linux")]
mod x11;

use std::sync::OnceLock;
use std::time::Instant;

static START: OnceLock<Instant> = OnceLock::new();

/// Milliseconds since start, for the log.
pub fn elapsed_ms() -> u128 {
    START.get_or_init(Instant::now).elapsed().as_millis()
}

#[macro_export]
macro_rules! log {
    ($($arg:tt)*) => {
        println!("[{:>7} ms] {}", $crate::elapsed_ms(), format_args!($($arg)*))
    };
}

/// Settings from environment variables (see README.md).
pub struct Config {
    pub backend: Backend,
    pub open_on: OpenOn,
    pub exclusive_keyboard: bool,
    pub x11_override: bool,
    pub x11_type: String,
    pub x11_scale: f64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Backend {
    Auto,
    Layer,
    X11,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OpenOn {
    Context,
    Activate,
    Any,
}

impl Config {
    fn from_env() -> Config {
        let var = |name: &str| std::env::var(name).unwrap_or_default().to_lowercase();
        Config {
            backend: match var("SPIKE_BACKEND").as_str() {
                "layer" => Backend::Layer,
                "x11" => Backend::X11,
                _ => Backend::Auto,
            },
            open_on: match var("SPIKE_OPEN_ON").as_str() {
                "activate" => OpenOn::Activate,
                "any" => OpenOn::Any,
                _ => OpenOn::Context,
            },
            exclusive_keyboard: var("SPIKE_KEYBOARD") == "exclusive",
            x11_override: var("SPIKE_X11") == "override",
            x11_type: match var("SPIKE_X11_TYPE").as_str() {
                "" => "utility".into(),
                other => other.into(),
            },
            x11_scale: var("SPIKE_X11_SCALE").parse().unwrap_or(1.0),
        }
    }
}

#[cfg(target_os = "linux")]
fn main() {
    use std::sync::mpsc;

    use sni::TrayEvent;

    elapsed_ms();
    let config = Config::from_env();
    log!("linux-tray-popup-spike");
    for name in [
        "XDG_CURRENT_DESKTOP",
        "XDG_SESSION_DESKTOP",
        "XDG_SESSION_TYPE",
        "DESKTOP_SESSION",
        "WAYLAND_DISPLAY",
        "DISPLAY",
        "GDK_SCALE",
        "QT_SCALE_FACTOR",
    ] {
        log!("env {name} = {:?}", std::env::var(name).ok());
    }
    log!(
        "config: backend {:?}, open on {:?}, keyboard {}, x11 {} type {} scale {}",
        config.backend,
        config.open_on,
        if config.exclusive_keyboard {
            "exclusive"
        } else {
            "on-demand"
        },
        if config.x11_override {
            "override-redirect"
        } else {
            "managed"
        },
        config.x11_type,
        config.x11_scale
    );

    let wayland = layer::probe();
    let x11 = x11::probe();
    let backend = match config.backend {
        Backend::Auto if wayland.as_ref().is_some_and(|w| w.layer_shell) => Backend::Layer,
        Backend::Auto if x11 => Backend::X11,
        Backend::Auto => {
            log!("no layer-shell and no X11 display: nothing can show the popup");
            return;
        }
        chosen => chosen,
    };
    log!("popup backend: {backend:?}");

    let (tx, rx) = mpsc::channel();
    let _conn = match sni::start(tx) {
        Ok(conn) => conn,
        Err(e) => {
            log!("could not put the tray icon on D-Bus: {e}");
            return;
        }
    };
    log!("ready: right click the tray icon (Ctrl+C quits)");

    while let Ok(event) = rx.recv() {
        let point = match (event, config.open_on) {
            (TrayEvent::ContextMenu(x, y), OpenOn::Context | OpenOn::Any) => (x, y),
            (TrayEvent::Activate(x, y), OpenOn::Activate | OpenOn::Any) => (x, y),
            (TrayEvent::Activate(..), _) => {
                log!("(left click: Questkeep would show its main window here)");
                continue;
            }
            _ => continue,
        };
        let opened = elapsed_ms();
        let result = match backend {
            Backend::Layer => layer::show(point, &rx, &config),
            _ => x11::show(point, &rx, &config),
        };
        match result {
            Ok(done) => log!(
                "popup closed after {} ms: {}",
                elapsed_ms() - opened,
                done.describe()
            ),
            Err(e) => log!("popup failed: {e}"),
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {
    let _ = Config::from_env();
    eprintln!("This test program only runs on Linux.");
}
