//! A bare StatusNotifierItem on D-Bus without a native menu (`Menu` is `/NO_DBUSMENU`), so the
//! panel has to call `ContextMenu(x, y)` (or nothing) on a right click. Every call and the first read of every
//! property is logged: which methods a panel uses, and with which coordinates, is what this test
//! is for.

use std::collections::HashSet;
use std::sync::Mutex;
use std::sync::mpsc::Sender;

use zbus::interface;

use crate::log;

pub enum TrayEvent {
    Activate(i32, i32),
    #[allow(dead_code)]
    SecondaryActivate(i32, i32),
    ContextMenu(i32, i32),
}

type Pixmap = Vec<(i32, i32, Vec<u8>)>;

struct Item {
    tx: Sender<TrayEvent>,
    read: Mutex<HashSet<&'static str>>,
}

impl Item {
    fn read(&self, property: &'static str) {
        if let Ok(mut read) = self.read.lock()
            && read.insert(property)
        {
            log!("host read property {property}");
        }
    }

    fn send(&self, event: TrayEvent) {
        let _ = self.tx.send(event);
    }
}

#[interface(name = "org.kde.StatusNotifierItem")]
impl Item {
    fn activate(&self, x: i32, y: i32) {
        log!("host called Activate({x}, {y})  [left click]");
        self.send(TrayEvent::Activate(x, y));
    }

    fn secondary_activate(&self, x: i32, y: i32) {
        log!("host called SecondaryActivate({x}, {y})  [middle click]");
        self.send(TrayEvent::SecondaryActivate(x, y));
    }

    fn context_menu(&self, x: i32, y: i32) {
        log!("host called ContextMenu({x}, {y})  [right click]");
        self.send(TrayEvent::ContextMenu(x, y));
    }

    fn scroll(&self, delta: i32, orientation: String) {
        log!("host called Scroll({delta}, {orientation})");
    }

    fn provide_xdg_activation_token(&self, token: String) {
        log!("host called ProvideXdgActivationToken({token})");
    }

    #[zbus(property)]
    fn category(&self) -> String {
        self.read("Category");
        "ApplicationStatus".into()
    }

    #[zbus(property)]
    fn id(&self) -> String {
        self.read("Id");
        "questkeep-tray-spike".into()
    }

    #[zbus(property)]
    fn title(&self) -> String {
        self.read("Title");
        "Questkeep tray test".into()
    }

    #[zbus(property)]
    fn status(&self) -> String {
        self.read("Status");
        "Active".into()
    }

    #[zbus(property)]
    fn window_id(&self) -> i32 {
        self.read("WindowId");
        0
    }

    #[zbus(property)]
    fn icon_name(&self) -> String {
        self.read("IconName");
        String::new()
    }

    #[zbus(property)]
    fn icon_pixmap(&self) -> Pixmap {
        self.read("IconPixmap");
        vec![icon(22), icon(32), icon(64)]
    }

    #[zbus(property)]
    fn overlay_icon_name(&self) -> String {
        self.read("OverlayIconName");
        String::new()
    }

    #[zbus(property)]
    fn attention_icon_name(&self) -> String {
        self.read("AttentionIconName");
        String::new()
    }

    #[zbus(property)]
    fn tool_tip(&self) -> (String, Pixmap, String, String) {
        self.read("ToolTip");
        (
            String::new(),
            Vec::new(),
            "Questkeep tray test".into(),
            "Right click: popup".into(),
        )
    }

    #[zbus(property)]
    fn item_is_menu(&self) -> bool {
        self.read("ItemIsMenu");
        false
    }

    /// GNOME's AppIndicator extension drops items without a `Menu`; `/NO_DBUSMENU` is the
    /// Ayatana convention for "no menu" that it (and Plasma) understand.
    #[zbus(property)]
    fn menu(&self) -> zbus::zvariant::OwnedObjectPath {
        self.read("Menu");
        zbus::zvariant::ObjectPath::from_static_str_unchecked("/NO_DBUSMENU").into()
    }
}

/// A ring on an accent square, ARGB32 in network byte order as the spec wants.
fn icon(size: i32) -> (i32, i32, Vec<u8>) {
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    let c = (size as f32 - 1.0) / 2.0;
    for y in 0..size {
        for x in 0..size {
            let d = ((x as f32 - c).powi(2) + (y as f32 - c).powi(2)).sqrt() / c;
            let ring = (0.45..0.75).contains(&d);
            let argb: [u8; 4] = if ring {
                [255, 255, 255, 255]
            } else {
                [255, 0x6c, 0x8c, 0xff]
            };
            data.extend_from_slice(&argb);
        }
    }
    (size, size, data)
}

/// Puts the item on the session bus and registers it with the StatusNotifierWatcher. The
/// connection must be kept alive for the icon to stay.
pub fn start(tx: Sender<TrayEvent>) -> zbus::Result<zbus::blocking::Connection> {
    let name = format!("org.kde.StatusNotifierItem-{}-1", std::process::id());
    let item = Item {
        tx,
        read: Mutex::new(HashSet::new()),
    };
    let conn = zbus::blocking::connection::Builder::session()?
        .name(name.as_str())?
        .serve_at("/StatusNotifierItem", item)?
        .build()?;
    log!("D-Bus name {name}");

    match watcher_property(&conn, "IsStatusNotifierHostRegistered") {
        Ok(v) => log!("watcher: IsStatusNotifierHostRegistered = {v}"),
        Err(e) => log!("watcher: no StatusNotifierWatcher on the bus? ({e})"),
    }
    match watcher_property(&conn, "ProtocolVersion") {
        Ok(v) => log!("watcher: ProtocolVersion = {v}"),
        Err(e) => log!("watcher: ProtocolVersion unreadable ({e})"),
    }
    match owner_of(&conn, "org.kde.StatusNotifierWatcher") {
        Ok(owner) => log!("watcher is served by {owner}"),
        Err(e) => log!("watcher owner unknown ({e})"),
    }

    conn.call_method(
        Some("org.kde.StatusNotifierWatcher"),
        "/StatusNotifierWatcher",
        Some("org.kde.StatusNotifierWatcher"),
        "RegisterStatusNotifierItem",
        &(name.as_str(),),
    )?;
    log!("registered with the StatusNotifierWatcher");
    Ok(conn)
}

fn watcher_property(conn: &zbus::blocking::Connection, property: &str) -> zbus::Result<String> {
    let reply = conn.call_method(
        Some("org.kde.StatusNotifierWatcher"),
        "/StatusNotifierWatcher",
        Some("org.freedesktop.DBus.Properties"),
        "Get",
        &("org.kde.StatusNotifierWatcher", property),
    )?;
    let value: zbus::zvariant::OwnedValue = reply.body().deserialize()?;
    Ok(format!("{value:?}"))
}

/// The process behind a bus name (plasmashell, gnome-shell, waybar, ...), from /proc.
fn owner_of(conn: &zbus::blocking::Connection, name: &str) -> zbus::Result<String> {
    let reply = conn.call_method(
        Some("org.freedesktop.DBus"),
        "/org/freedesktop/DBus",
        Some("org.freedesktop.DBus"),
        "GetConnectionUnixProcessID",
        &(name,),
    )?;
    let pid: u32 = reply.body().deserialize()?;
    let exe = std::fs::read_to_string(format!("/proc/{pid}/comm")).unwrap_or_default();
    Ok(format!("pid {pid} ({})", exe.trim()))
}
