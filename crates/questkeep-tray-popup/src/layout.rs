//! Layout, hit testing and keyboard navigation of the tray popup, in logical pixels. Pure, so it
//! is unit tested here; the Windows renderer only draws what this computes.
//!
//! ```text
//! [Open Questkeep]                  [Update] [Exit]   the bar (below the body when the taskbar
//! ─────────────────────────────────────────────────   is at the top of the screen)
//! Favorites      Quick launch
//! (icon) Name    [logo] [icon] [logo] [...]            tiles, four per row; the last tile opens
//! (icon) Name                                          a menu with the rest when they do not fit
//! (icon) Name    Recently started
//! (icon) Name    [tile] [tile] [tile] [tile]           cover tiles, 2:3, up to two rows
//!                [tile] [tile] ...
//! ```
//! The favorites column (rows, scrollable) is bottom aligned and left out when there are none.

use uuid::Uuid;

pub const WIDTH: f32 = 408.0;
pub const PADDING: f32 = 14.0;
pub const LABEL_HEIGHT: f32 = 30.0;
pub const COLUMNS: usize = 4;
pub const TILE_GAP: f32 = 10.0;
/// Most recent games shown as tiles (two rows).
pub const MAX_TILES: usize = 8;
pub const ROW_HEIGHT: f32 = 40.0;
pub const ICON_SIZE: f32 = 28.0;
/// Favorites rows visible at once; more scroll.
pub const MAX_VISIBLE_ROWS: usize = 6;
/// Most quick-launch rows the user can choose.
pub const MAX_LAUNCHER_ROWS: usize = 3;
pub const LAUNCHER_HEIGHT: f32 = 64.0;
pub const LAUNCHER_ICON_SIZE: f32 = 24.0;
pub const BUTTON_GAP: f32 = 8.0;
/// The bar with the Open, Update and Exit buttons (above the body, or below it when the taskbar
/// is at the top of the screen).
pub const BAR_HEIGHT: f32 = 52.0;
/// Width of the favorites column, shown to the left of the rest.
pub const FAVORITES_WIDTH: f32 = 176.0;
pub const COLUMN_GAP: f32 = 14.0;
pub const BUTTON_HEIGHT: f32 = 34.0;
pub const BUTTON_PADDING: f32 = 16.0;
pub const EMPTY_HEIGHT: f32 = 36.0;
pub const SECTION_GAP: f32 = 6.0;

/// Every text the popup shows or reads out, in the app's language (English by default).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PopupTexts {
    pub recent: String,
    pub favorites: String,
    pub launchers: String,
    pub empty_recent: String,
    pub open: String,
    pub exit: String,
    /// The exit button for screen readers.
    pub exit_app: String,
    /// The update button; `{version}` is replaced.
    pub update: String,
    /// A launcher tile for screen readers; `{name}` is replaced.
    pub open_launcher: String,
    /// What activating a game does, for screen readers.
    pub play: String,
    /// The tile that opens the menu with the quick-launch entries that did not fit.
    pub more: String,
    /// The game menu's entry that opens the game's page in the window.
    pub open_game: String,
    /// The hint next to it: the mouse shortcut that does the same.
    pub middle_click: String,
    /// A launch profile in the game menu; `{name}` is replaced.
    pub play_with: String,
    /// The hint next to the profile Play starts.
    pub default_profile: String,
}

impl Default for PopupTexts {
    fn default() -> Self {
        Self {
            recent: "Recently started".into(),
            favorites: "Favorites".into(),
            launchers: "Quick launch".into(),
            empty_recent: "No recently started games yet".into(),
            open: "Open Questkeep".into(),
            exit: "Exit".into(),
            exit_app: "Exit Questkeep".into(),
            update: "Update to {version}".into(),
            open_launcher: "Open {name}".into(),
            play: "Play".into(),
            more: "More".into(),
            open_game: "Open game page".into(),
            middle_click: "Middle click".into(),
            play_with: "Play with {name}".into(),
            default_profile: "Default".into(),
        }
    }
}

impl PopupTexts {
    /// Label of the update button.
    pub fn update_label(&self, version: &str) -> String {
        self.update.replace("{version}", version)
    }

    /// Screen-reader label of a launcher tile.
    pub fn open_launcher_label(&self, name: &str) -> String {
        self.open_launcher.replace("{name}", name)
    }

    /// A launch profile's entry in the game menu.
    pub fn play_with_label(&self, name: &str) -> String {
        self.play_with.replace("{name}", name)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
    fn center(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
    fn offset_y(self, dy: f32) -> Self {
        Self {
            y: self.y + dy,
            ..self
        }
    }
}

/// What activating an item does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Plays a game with its default launch profile.
    Launch(Uuid),
    /// Plays a game with one of its launch profiles.
    LaunchProfile {
        game: Uuid,
        profile: Uuid,
    },
    /// Shows the game's page in the window.
    OpenGame(Uuid),
    /// Opens a store's launcher (provider id).
    OpenLauncher(String),
    /// Opens the menu with the quick-launch entries that did not fit. Handled by the popup
    /// itself; never handed to the app.
    More,
    OpenWindow,
    /// Opens the window with its update dialog.
    ShowUpdate,
    Exit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    /// Recent game `n` as a cover tile.
    Tile(usize),
    /// Favorite `n` as a row.
    Row(usize),
    /// Quick-launch entry `n` (store launcher or app) as a tile.
    Launcher(usize),
    /// The "..." tile after the last shown quick-launch entry.
    More,
    OpenButton,
    /// Shown when an app update is available.
    UpdateButton,
    ExitButton,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub kind: ItemKind,
    pub action: Action,
    /// Where the item is drawn, with the favorites scroll applied.
    pub rect: Rect,
}

/// How an item was pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    /// Left click, Enter or Space.
    Primary,
    Middle,
    /// Right click, Shift+click, the context-menu key or Shift+F10.
    Context,
}

/// What pressing an item does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Response {
    /// Runs the item's own action.
    Activate,
    /// Runs another action.
    Run(Action),
    /// Opens the menu of a game: its page and its launch profiles.
    GameMenu(Uuid),
    Ignore,
}

impl Item {
    /// The game the item plays (recent tiles, favorites, games in the quick-launch strip).
    pub fn game(&self) -> Option<Uuid> {
        match self.action {
            Action::Launch(id) => Some(id),
            _ => None,
        }
    }

    /// What pressing the item does: games open their page on a middle click and their menu on
    /// a context press; the "..." tile opens its menu either way; other items only react to
    /// the primary press.
    pub fn response(&self, press: Press) -> Response {
        match (press, self.game()) {
            (Press::Primary, _) => Response::Activate,
            (Press::Middle, Some(game)) => Response::Run(Action::OpenGame(game)),
            (Press::Context, Some(game)) => Response::GameMenu(game),
            (Press::Context, None) if self.action == Action::More => Response::Activate,
            _ => Response::Ignore,
        }
    }
}

/// What the popup lists.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Content {
    pub recent: Vec<Uuid>,
    pub favorites: Vec<Uuid>,
    /// What each quick-launch tile does (open a store launcher, start an app).
    pub launchers: Vec<Action>,
    /// Rows of quick-launch tiles (1 to [`MAX_LAUNCHER_ROWS`]); more entries go into the menu.
    pub launcher_rows: usize,
    /// Version of an available app update.
    pub update: Option<String>,
    /// The bar goes below the body instead of above it (the taskbar is at the top of the screen).
    pub bar_bottom: bool,
    pub texts: PopupTexts,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub width: f32,
    pub height: f32,
    pub items: Vec<Item>,
    /// Section labels and the empty-state text: (text, rect).
    pub labels: Vec<(String, Rect)>,
    pub empty_recent: Option<Rect>,
    /// Horizontal line above the footer.
    pub separator_y: f32,
    /// Visible part of the favorites list; rows outside it are clipped and not clickable.
    pub favorites_clip: Option<Rect>,
    /// Largest valid favorites scroll offset.
    pub max_scroll: f32,
    /// Index of the first quick-launch entry that is in the "..." menu instead of a tile.
    pub overflow_from: Option<usize>,
}

/// Lays the popup out. `measure` returns the width of a label in logical pixels (the Open button's
/// width depends on it); `scroll` is the favorites scroll offset, clamped to the valid range.
pub fn layout(content: &Content, scroll: f32, measure: impl Fn(&str) -> f32) -> Layout {
    let texts = &content.texts;
    let has_favorites = !content.favorites.is_empty();
    let main_x = if has_favorites {
        PADDING + FAVORITES_WIDTH + COLUMN_GAP
    } else {
        PADDING
    };
    let inner = WIDTH - 2.0 * PADDING;
    let width = main_x + inner + PADDING;
    let mut items = Vec::new();
    let mut labels = Vec::new();

    // The bar (Open, Update, Exit) is laid out at y = 0 first and moved to the bottom afterwards
    // when the taskbar is at the top of the screen.
    let bar = |y: f32| -> Vec<Item> {
        let mut bar = Vec::new();
        let button_y = y + (BAR_HEIGHT - BUTTON_HEIGHT) / 2.0;
        let open_w = (measure(&texts.open) + 2.0 * BUTTON_PADDING).ceil();
        bar.push(Item {
            kind: ItemKind::OpenButton,
            action: Action::OpenWindow,
            rect: Rect::new(PADDING, button_y, open_w, BUTTON_HEIGHT),
        });
        let mut right = width - PADDING;
        right -= BUTTON_HEIGHT;
        let exit = Rect::new(right, button_y, BUTTON_HEIGHT, BUTTON_HEIGHT);
        if content.update.is_some() {
            bar.push(Item {
                kind: ItemKind::UpdateButton,
                action: Action::ShowUpdate,
                rect: Rect::new(
                    right - BUTTON_GAP - BUTTON_HEIGHT,
                    button_y,
                    BUTTON_HEIGHT,
                    BUTTON_HEIGHT,
                ),
            });
        }
        bar.push(Item {
            kind: ItemKind::ExitButton,
            action: Action::Exit,
            rect: exit,
        });
        bar
    };

    let body_top = if content.bar_bottom { 0.0 } else { BAR_HEIGHT };
    if !content.bar_bottom {
        items.extend(bar(0.0));
    }

    // Main column: quick launch above the recently started games.
    let mut y = body_top + PADDING / 2.0;
    let mut overflow_from = None;
    let tile_w = (inner - TILE_GAP * (COLUMNS as f32 - 1.0)) / COLUMNS as f32;
    if !content.launchers.is_empty() {
        labels.push((
            texts.launchers.clone(),
            Rect::new(main_x, y, inner, LABEL_HEIGHT),
        ));
        y += LABEL_HEIGHT;
        let capacity = content.launcher_rows.clamp(1, MAX_LAUNCHER_ROWS) * COLUMNS;
        let more = content.launchers.len() > capacity;
        // With a menu the last slot is its tile.
        let shown = if more {
            capacity - 1
        } else {
            content.launchers.len()
        };
        let top = y;
        let tile = |i: usize| {
            let (row, col) = (i / COLUMNS, i % COLUMNS);
            Rect::new(
                main_x + col as f32 * (tile_w + TILE_GAP),
                top + row as f32 * (LAUNCHER_HEIGHT + TILE_GAP),
                tile_w,
                LAUNCHER_HEIGHT,
            )
        };
        for (i, action) in content.launchers.iter().take(shown).enumerate() {
            items.push(Item {
                kind: ItemKind::Launcher(i),
                action: action.clone(),
                rect: tile(i),
            });
        }
        if more {
            overflow_from = Some(shown);
            items.push(Item {
                kind: ItemKind::More,
                action: Action::More,
                rect: tile(shown),
            });
        }
        let rows = (shown + usize::from(more)).div_ceil(COLUMNS);
        y += rows as f32 * LAUNCHER_HEIGHT + (rows as f32 - 1.0) * TILE_GAP;
        y += SECTION_GAP;
    }

    labels.push((
        texts.recent.clone(),
        Rect::new(main_x, y, inner, LABEL_HEIGHT),
    ));
    y += LABEL_HEIGHT;
    let mut empty_recent = None;
    let tiles = content.recent.len().min(MAX_TILES);
    if tiles == 0 {
        empty_recent = Some(Rect::new(main_x, y, inner, EMPTY_HEIGHT));
        y += EMPTY_HEIGHT;
    } else {
        let tile_h = (tile_w * 1.5).round();
        for (i, id) in content.recent.iter().take(MAX_TILES).enumerate() {
            let (row, col) = (i / COLUMNS, i % COLUMNS);
            items.push(Item {
                kind: ItemKind::Tile(i),
                action: Action::Launch(*id),
                rect: Rect::new(
                    main_x + col as f32 * (tile_w + TILE_GAP),
                    y + row as f32 * (tile_h + TILE_GAP),
                    tile_w,
                    tile_h,
                ),
            });
        }
        let rows = tiles.div_ceil(COLUMNS);
        y += rows as f32 * tile_h + (rows as f32 - 1.0) * TILE_GAP;
    }
    let main_bottom = y;

    // Favorites: a column on the left, bottom aligned with the main column.
    let mut favorites_clip = None;
    let mut max_scroll = 0.0;
    let mut body_bottom = main_bottom;
    if has_favorites {
        let visible = content.favorites.len().min(MAX_VISIBLE_ROWS);
        let block = LABEL_HEIGHT + visible as f32 * ROW_HEIGHT;
        body_bottom = body_bottom.max(body_top + PADDING / 2.0 + block);
        let block_top = body_bottom - block;
        labels.push((
            texts.favorites.clone(),
            Rect::new(PADDING, block_top, FAVORITES_WIDTH, LABEL_HEIGHT),
        ));
        let list_top = block_top + LABEL_HEIGHT;
        let clip = Rect::new(
            PADDING,
            list_top,
            FAVORITES_WIDTH,
            visible as f32 * ROW_HEIGHT,
        );
        max_scroll = (content.favorites.len() - visible) as f32 * ROW_HEIGHT;
        let scroll = scroll.clamp(0.0, max_scroll);
        let mut rows = Vec::new();
        for (i, id) in content.favorites.iter().enumerate() {
            let rect = Rect::new(
                PADDING,
                list_top + i as f32 * ROW_HEIGHT,
                FAVORITES_WIDTH,
                ROW_HEIGHT,
            );
            rows.push(Item {
                kind: ItemKind::Row(i),
                action: Action::Launch(*id),
                rect: rect.offset_y(-scroll),
            });
        }
        favorites_clip = Some(clip);
        // Reading order: the favorites column comes before the main column.
        let first_main = items
            .iter()
            .position(|i| {
                !matches!(
                    i.kind,
                    ItemKind::OpenButton | ItemKind::UpdateButton | ItemKind::ExitButton
                )
            })
            .unwrap_or(items.len());
        items.splice(first_main..first_main, rows);
    }

    let body_bottom = body_bottom + PADDING;
    let (height, separator_y) = if content.bar_bottom {
        items.extend(bar(body_bottom));
        (body_bottom + BAR_HEIGHT, body_bottom)
    } else {
        (body_bottom, BAR_HEIGHT)
    };

    Layout {
        width,
        height: height.ceil(),
        items,
        labels,
        empty_recent,
        separator_y,
        favorites_clip,
        max_scroll,
        overflow_from,
    }
}

impl Layout {
    /// Whether an item can be seen (favorites rows scrolled out of view cannot).
    pub fn visible(&self, item: &Item) -> bool {
        match (item.kind, self.favorites_clip) {
            (ItemKind::Row(_), Some(clip)) => {
                item.rect.bottom() > clip.y + 0.5 && item.rect.y < clip.bottom() - 0.5
            }
            _ => true,
        }
    }

    /// The item under a point.
    pub fn hit(&self, x: f32, y: f32) -> Option<usize> {
        self.items.iter().position(|item| {
            item.rect.contains(x, y)
                && match (item.kind, self.favorites_clip) {
                    (ItemKind::Row(_), Some(clip)) => clip.contains(x, y),
                    _ => true,
                }
        })
    }

    /// The scroll offset that brings item `index` fully into view, starting from `scroll`.
    pub fn reveal(&self, index: usize, scroll: f32) -> f32 {
        let (Some(item), Some(clip)) = (self.items.get(index), self.favorites_clip) else {
            return scroll;
        };
        if !matches!(item.kind, ItemKind::Row(_)) {
            return scroll;
        }
        let new = if item.rect.y < clip.y {
            scroll - (clip.y - item.rect.y)
        } else if item.rect.bottom() > clip.bottom() {
            scroll + (item.rect.bottom() - clip.bottom())
        } else {
            scroll
        };
        new.clamp(0.0, self.max_scroll)
    }
}

/// A navigation key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nav {
    Up,
    Down,
    Left,
    Right,
    Next,
    Previous,
    First,
    Last,
}

/// The item focused after pressing `nav` with `current` focused (`None`: nothing focused yet, so
/// any key focuses the first item). Arrows move spatially to the nearest item in that direction
/// (favorites rows are compared at their unscrolled position, so the whole list is reachable);
/// Tab order wraps around.
pub fn navigate(layout: &Layout, current: Option<usize>, nav: Nav) -> Option<usize> {
    let count = layout.items.len();
    if count == 0 {
        return None;
    }
    let Some(current) = current.filter(|&c| c < count) else {
        return Some(if nav == Nav::Last || nav == Nav::Previous {
            count - 1
        } else {
            0
        });
    };
    match nav {
        Nav::Next => Some((current + 1) % count),
        Nav::Previous => Some((current + count - 1) % count),
        Nav::First => Some(0),
        Nav::Last => Some(count - 1),
        Nav::Up | Nav::Down | Nav::Left | Nav::Right => {
            Some(spatial(layout, current, nav).unwrap_or(current))
        }
    }
}

fn spatial(layout: &Layout, current: usize, nav: Nav) -> Option<usize> {
    let row_count = layout
        .items
        .iter()
        .filter(|i| matches!(i.kind, ItemKind::Row(_)))
        .count();
    let mut from = layout.items[current].rect;
    if let ItemKind::Row(n) = layout.items[current].kind {
        // Inside the favorites list Up/Down step through it (scrolling as needed); leaving it,
        // the whole list counts as one block.
        let step = match nav {
            Nav::Up if n > 0 => Some(current - 1),
            Nav::Down if n + 1 < row_count => Some(current + 1),
            _ => None,
        };
        if step.is_some() {
            return step;
        }
        from = layout.favorites_clip.unwrap_or(from);
    }
    let (fx, fy) = from.center();
    // (edge gap, center offset, index) of every item in that direction. Rows scrolled out of view
    // are skipped, so entering the list lands on its first or last visible row.
    let candidates: Vec<(f32, f32, usize)> = layout
        .items
        .iter()
        .enumerate()
        .filter(|(i, item)| {
            *i != current
                && layout.visible(item)
                && !(matches!(layout.items[current].kind, ItemKind::Row(_))
                    && matches!(item.kind, ItemKind::Row(_)))
        })
        .filter_map(|(i, item)| {
            let to = item.rect;
            let (tx, ty) = to.center();
            match nav {
                Nav::Up if to.bottom() <= from.y + 0.5 => {
                    Some((from.y - to.bottom(), (tx - fx).abs(), i))
                }
                Nav::Down if to.y >= from.bottom() - 0.5 => {
                    Some((to.y - from.bottom(), (tx - fx).abs(), i))
                }
                Nav::Left if to.right() <= from.x + 0.5 && overlaps_y(&from, &to) => {
                    Some((from.x - to.right(), (ty - fy).abs(), i))
                }
                Nav::Right if to.x >= from.right() - 0.5 && overlaps_y(&from, &to) => {
                    Some((to.x - from.right(), (ty - fy).abs(), i))
                }
                _ => None,
            }
        })
        .collect();
    // The nearest band (row or column) first, then the item closest to the current one in it.
    let nearest = candidates.iter().map(|c| c.0).fold(f32::INFINITY, f32::min);
    candidates
        .into_iter()
        .filter(|c| c.0 <= nearest + 1.0)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|c| c.2)
}

fn overlaps_y(a: &Rect, b: &Rect) -> bool {
    a.y < b.bottom() && b.y < a.bottom()
}

/// Whether the taskbar is at the top of the screen, so the popup opens below the icon and its bar
/// belongs at the bottom, away from the taskbar. Read from where the icon is: above the work area
/// (a top taskbar), or inside it in the upper half (an auto-hidden taskbar).
pub fn bar_at_bottom(anchor: ScreenRect, work: ScreenRect) -> bool {
    let (cx, cy) = (anchor.x + anchor.w / 2, anchor.y + anchor.h / 2);
    let inside_x = cx >= work.x && cx < work.x + work.w;
    cy < work.y || (inside_x && cy >= work.y && cy < work.y + work.h / 2)
}

/// A rectangle in physical screen pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// Where a popup of `w` x `h` physical pixels goes for a tray icon at `anchor` on a monitor
/// whose work area (the screen without the taskbar) is `work`: next to the taskbar, centered on
/// the icon, `gap` pixels from the edges, and always inside the work area.
pub fn place(anchor: ScreenRect, work: ScreenRect, w: i32, h: i32, gap: i32) -> (i32, i32) {
    let (cx, cy) = (anchor.x + anchor.w / 2, anchor.y + anchor.h / 2);
    let clamp = |v: i32, lo: i32, hi: i32| v.min(hi).max(lo);
    // When the popup is larger than the work area, its top-left corner stays visible.
    let x_range = (work.x + gap, (work.x + work.w - w - gap).max(work.x + gap));
    let y_range = (work.y + gap, (work.y + work.h - h - gap).max(work.y + gap));
    let centered_x = clamp(cx - w / 2, x_range.0, x_range.1);
    let centered_y = clamp(cy - h / 2, y_range.0, y_range.1);
    if cy >= work.y + work.h {
        (centered_x, y_range.1) // taskbar at the bottom
    } else if cy < work.y {
        (centered_x, y_range.0) // top
    } else if cx >= work.x + work.w {
        (x_range.1, centered_y) // right
    } else if cx < work.x {
        (x_range.0, centered_y) // left
    } else {
        // Icon inside the work area (overflow flyout, auto-hide taskbar): near the icon, bottom right.
        (centered_x, clamp(cy - h - gap, y_range.0, y_range.1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(n: usize) -> Vec<Uuid> {
        (0..n).map(|i| Uuid::from_u128(i as u128 + 1)).collect()
    }

    fn content(recent: usize, favorites: usize, launchers: usize) -> Content {
        Content {
            recent: ids(recent),
            favorites: ids(favorites),
            launchers: (0..launchers)
                .map(|i| Action::OpenLauncher(format!("store{i}")))
                .collect(),
            launcher_rows: MAX_LAUNCHER_ROWS,
            update: None,
            bar_bottom: false,
            texts: PopupTexts::default(),
        }
    }

    /// 7 px per character, like a 12-14 px UI font.
    fn measure(text: &str) -> f32 {
        text.chars().count() as f32 * 7.0
    }

    fn kinds(layout: &Layout) -> Vec<ItemKind> {
        layout.items.iter().map(|i| i.kind).collect()
    }

    fn at(layout: &Layout, kind: ItemKind) -> usize {
        layout.items.iter().position(|i| i.kind == kind).unwrap()
    }

    #[test]
    fn full_popup_has_bar_favorites_launchers_and_tiles_in_tab_order() {
        let l = layout(&content(10, 2, 2), 0.0, measure);
        let k = kinds(&l);
        assert_eq!(
            k.len(),
            2 + 2 + 2 + 8,
            "recent is capped at two rows of tiles"
        );
        assert_eq!(k[0], ItemKind::OpenButton);
        assert_eq!(k[1], ItemKind::ExitButton);
        assert_eq!(k[2], ItemKind::Row(0));
        assert_eq!(k[4], ItemKind::Launcher(0));
        assert_eq!(l.items[4].action, Action::OpenLauncher("store0".into()));
        assert_eq!(k[6], ItemKind::Tile(0));
        assert_eq!(
            l.labels.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>(),
            vec!["Quick launch", "Recently started", "Favorites"]
        );
        // Everything inside the popup, and the bar above the body.
        for item in &l.items {
            assert!(item.rect.x >= PADDING - 0.01 && item.rect.right() <= l.width - PADDING + 0.01);
            assert!(item.rect.bottom() <= l.height);
        }
        assert!(l.items[0].rect.bottom() <= l.separator_y);
        assert!(l.items[6].rect.y > l.separator_y);
    }

    #[test]
    fn launchers_come_above_the_recent_tiles_and_favorites_are_bottom_aligned_on_the_left() {
        let l = layout(&content(8, 2, 4), 0.0, measure);
        let launcher = l.items[at(&l, ItemKind::Launcher(0))].rect;
        let tile = l.items[at(&l, ItemKind::Tile(0))].rect;
        let first = l.items[at(&l, ItemKind::Row(0))].rect;
        let last = l.items[at(&l, ItemKind::Row(1))].rect;
        assert!(launcher.bottom() < tile.y);
        assert!(
            last.right() < launcher.x && last.right() < tile.x,
            "favorites on the left"
        );
        let last_tile = l.items[at(&l, ItemKind::Tile(7))].rect;
        assert!(
            (last.bottom() - last_tile.bottom()).abs() < 0.01,
            "bottom aligned"
        );
        assert!(first.y > l.separator_y);
    }

    #[test]
    fn without_favorites_the_popup_is_narrower() {
        let with = layout(&content(4, 1, 0), 0.0, measure);
        let without = layout(&content(4, 0, 0), 0.0, measure);
        assert_eq!(without.width, WIDTH);
        assert_eq!(with.width, WIDTH + FAVORITES_WIDTH + COLUMN_GAP);
    }

    #[test]
    fn the_bar_moves_below_the_body_when_the_taskbar_is_at_the_top() {
        let mut c = content(4, 1, 2);
        c.update = Some("0.9.0".into());
        let top = layout(&c, 0.0, measure);
        c.bar_bottom = true;
        let bottom = layout(&c, 0.0, measure);
        assert_eq!(top.height, bottom.height);
        let open_top = top.items[at(&top, ItemKind::OpenButton)].rect;
        let open_bottom = bottom.items[at(&bottom, ItemKind::OpenButton)].rect;
        assert!(open_top.y < top.separator_y);
        assert!(open_bottom.y > bottom.separator_y);
        assert!(
            (bottom.height - open_bottom.bottom() - (BAR_HEIGHT - BUTTON_HEIGHT) / 2.0).abs()
                < 0.01
        );
        // The body starts at the top, and the tab order ends with the bar.
        assert_eq!(bottom.items[0].kind, ItemKind::Row(0));
        assert_eq!(
            bottom.items.last().map(|i| i.kind),
            Some(ItemKind::ExitButton)
        );
    }

    #[test]
    fn the_bar_follows_the_taskbar_edge() {
        let icon = |x, y| ScreenRect { x, y, w: 24, h: 40 };
        let rect = |x, y, w, h| ScreenRect { x, y, w, h };
        let top = rect(0, 48, 1920, 1032);
        assert!(bar_at_bottom(icon(1800, 4), top), "top taskbar");
        let bottom = rect(0, 0, 1920, 1032);
        assert!(!bar_at_bottom(icon(1800, 1032), bottom), "bottom taskbar");
        let right = rect(0, 0, 1872, 1080);
        assert!(!bar_at_bottom(icon(1880, 500), right), "right taskbar");
        let left = rect(48, 0, 1872, 1080);
        assert!(!bar_at_bottom(icon(4, 500), left), "left taskbar");
        let full = rect(0, 0, 1920, 1080);
        assert!(bar_at_bottom(icon(1800, 10), full), "auto-hidden, top");
        assert!(
            !bar_at_bottom(icon(1800, 1060), full),
            "auto-hidden, bottom"
        );
    }

    #[test]
    fn tiles_are_portrait_and_in_four_columns() {
        let l = layout(&content(5, 0, 0), 0.0, measure);
        let rect = |n| l.items[at(&l, ItemKind::Tile(n))].rect;
        let (a, b, e) = (rect(0), rect(1), rect(4));
        assert!((a.h / a.w - 1.5).abs() < 0.02);
        assert!((b.x - a.right() - TILE_GAP).abs() < 0.01);
        assert_eq!(e.x, a.x, "fifth tile starts the second row");
        assert!((e.y - a.bottom() - TILE_GAP).abs() < 0.01);
    }

    #[test]
    fn update_button_sits_between_open_and_exit() {
        let c = Content {
            update: Some("0.3.0".into()),
            ..Content::default()
        };
        let l = layout(&c, 0.0, measure);
        assert_eq!(
            kinds(&l),
            vec![
                ItemKind::OpenButton,
                ItemKind::UpdateButton,
                ItemKind::ExitButton
            ]
        );
        let (open, update, exit) = (l.items[0].rect, l.items[1].rect, l.items[2].rect);
        assert_eq!(l.items[1].action, Action::ShowUpdate);
        assert_eq!(update.y, open.y);
        assert!(update.x >= open.right() && update.right() <= exit.x);
        assert_eq!(navigate(&l, Some(0), Nav::Right), Some(1));
        assert_eq!(navigate(&l, Some(1), Nav::Right), Some(2));
    }

    #[test]
    fn empty_sections() {
        let l = layout(&Content::default(), 0.0, measure);
        assert!(l.empty_recent.is_some());
        assert_eq!(kinds(&l), vec![ItemKind::OpenButton, ItemKind::ExitButton]);
        assert_eq!(
            l.labels.len(),
            1,
            "no favorites or launchers label without entries"
        );
        assert!(l.favorites_clip.is_none());
    }

    #[test]
    fn many_favorites_scroll_and_are_clipped() {
        let c = content(0, 10, 0);
        let l = layout(&c, 0.0, measure);
        let clip = l.favorites_clip.unwrap();
        assert_eq!(clip.h, MAX_VISIBLE_ROWS as f32 * ROW_HEIGHT);
        assert_eq!(l.max_scroll, 4.0 * ROW_HEIGHT);
        let row = |l: &Layout, n| at(l, ItemKind::Row(n));
        assert!(l.visible(&l.items[row(&l, 0)]));
        assert!(!l.visible(&l.items[row(&l, 7)]));
        // Row 7 sits below the clip: clicking where it would be does not hit it.
        let r = l.items[row(&l, 7)].rect;
        assert_ne!(l.hit(r.x + 5.0, r.y + 5.0), Some(row(&l, 7)));

        // Scrolled to the end: row 9 is visible, row 0 is not; scroll is clamped.
        let l = layout(&c, 10_000.0, measure);
        assert!(l.visible(&l.items[row(&l, 9)]));
        assert!(!l.visible(&l.items[row(&l, 0)]));
        let r = l.items[row(&l, 9)].rect;
        assert_eq!(l.hit(r.x + 5.0, r.y + 5.0), Some(row(&l, 9)));
    }

    #[test]
    fn reveal_scrolls_just_enough() {
        let c = content(0, 10, 0);
        let l = layout(&c, 0.0, measure);
        let row = |l: &Layout, n| at(l, ItemKind::Row(n));
        assert_eq!(l.reveal(row(&l, 2), 0.0), 0.0);
        assert_eq!(l.reveal(row(&l, 7), 0.0), 2.0 * ROW_HEIGHT);
        let l = layout(&c, 4.0 * ROW_HEIGHT, measure);
        assert_eq!(l.reveal(row(&l, 0), 4.0 * ROW_HEIGHT), 0.0);
        // Non-row items never scroll.
        assert_eq!(l.reveal(0, 40.0), 40.0);
    }

    #[test]
    fn launchers_are_tiles_four_per_row() {
        let l = layout(&content(0, 0, 6), 0.0, measure);
        let tiles: Vec<Rect> = l
            .items
            .iter()
            .filter(|i| matches!(i.kind, ItemKind::Launcher(_)))
            .map(|i| i.rect)
            .collect();
        assert_eq!(tiles.len(), 6);
        assert_eq!(tiles[0].h, LAUNCHER_HEIGHT);
        assert_eq!(tiles[3].y, tiles[0].y);
        assert_eq!(
            tiles[4].x, tiles[0].x,
            "fifth launcher starts the second row"
        );
        assert!((tiles[4].y - tiles[0].bottom() - TILE_GAP).abs() < 0.01);
        assert!(tiles.iter().all(|t| t.right() <= l.width - PADDING + 0.01));
        assert!(tiles[0].y > l.separator_y);
        assert!(tiles[5].bottom() < l.height);
    }

    #[test]
    fn launchers_beyond_the_rows_go_into_a_menu_behind_the_last_tile() {
        let launcher_tiles = |l: &Layout| {
            l.items
                .iter()
                .filter(|i| matches!(i.kind, ItemKind::Launcher(_)))
                .count()
        };
        // 12 fit in three rows without a menu.
        let l = layout(&content(0, 0, 12), 0.0, measure);
        assert_eq!(launcher_tiles(&l), 12);
        assert_eq!(l.overflow_from, None);

        // 13 do not: 11 tiles and the "..." tile, which takes the twelfth slot.
        let l = layout(&content(0, 0, 13), 0.0, measure);
        assert_eq!(launcher_tiles(&l), 11);
        assert_eq!(l.overflow_from, Some(11));
        let more = l.items.iter().find(|i| i.kind == ItemKind::More).unwrap();
        assert_eq!(more.action, Action::More);
        let first = l
            .items
            .iter()
            .find(|i| i.kind == ItemKind::Launcher(0))
            .unwrap();
        assert!((more.rect.y - first.rect.y - 2.0 * (LAUNCHER_HEIGHT + TILE_GAP)).abs() < 0.01);

        // One row: three tiles and the menu tile.
        let mut c = content(0, 0, 5);
        c.launcher_rows = 1;
        let l = layout(&c, 0.0, measure);
        assert_eq!(launcher_tiles(&l), 3);
        assert_eq!(l.overflow_from, Some(3));
        // Out-of-range settings are clamped.
        c.launcher_rows = 0;
        assert_eq!(layout(&c, 0.0, measure).overflow_from, Some(3));
        c.launcher_rows = 9;
        assert_eq!(layout(&c, 0.0, measure).overflow_from, None);
    }

    #[test]
    fn games_open_their_page_on_middle_click_and_their_menu_on_context_press() {
        let mut c = content(1, 1, 0);
        c.launchers = vec![
            Action::Launch(Uuid::from_u128(9)),
            Action::OpenLauncher("steam".into()),
        ];
        let l = layout(&c, 0.0, measure);
        let item = |kind| l.items.iter().find(|i| i.kind == kind).unwrap();
        let tile = item(ItemKind::Tile(0));
        let game = Uuid::from_u128(1);
        assert_eq!(tile.response(Press::Primary), Response::Activate);
        assert_eq!(
            tile.response(Press::Middle),
            Response::Run(Action::OpenGame(game))
        );
        assert_eq!(tile.response(Press::Context), Response::GameMenu(game));
        assert_eq!(
            item(ItemKind::Row(0)).response(Press::Context),
            Response::GameMenu(game)
        );
        // A game in the quick-launch strip is a game too; a store launcher is not.
        assert_eq!(
            item(ItemKind::Launcher(0)).response(Press::Middle),
            Response::Run(Action::OpenGame(Uuid::from_u128(9)))
        );
        let store = item(ItemKind::Launcher(1));
        assert_eq!(store.game(), None);
        assert_eq!(store.response(Press::Primary), Response::Activate);
        assert_eq!(store.response(Press::Middle), Response::Ignore);
        assert_eq!(store.response(Press::Context), Response::Ignore);
        let exit = item(ItemKind::ExitButton);
        assert_eq!(exit.response(Press::Middle), Response::Ignore);
        assert_eq!(exit.response(Press::Context), Response::Ignore);
    }

    #[test]
    fn the_more_tile_opens_its_menu_on_a_context_press() {
        let l = layout(&content(0, 0, 13), 0.0, measure);
        let more = l.items.iter().find(|i| i.kind == ItemKind::More).unwrap();
        assert_eq!(more.response(Press::Context), Response::Activate);
        assert_eq!(more.response(Press::Middle), Response::Ignore);
    }

    #[test]
    fn hit_testing() {
        let l = layout(&content(3, 1, 1), 0.0, measure);
        let one = at(&l, ItemKind::Tile(1));
        let t = l.items[one].rect;
        assert_eq!(l.hit(t.x + 1.0, t.y + 1.0), Some(one));
        assert_eq!(
            l.hit(t.x - TILE_GAP / 2.0, t.y + 1.0),
            None,
            "gap between tiles"
        );
        assert_eq!(l.hit(-1.0, -1.0), None);
    }

    #[test]
    fn arrow_keys_move_through_the_grid_and_sections() {
        let l = layout(&content(6, 2, 1), 0.0, measure);
        let nav = |from: ItemKind, n| navigate(&l, Some(at(&l, from)), n).map(|i| l.items[i].kind);
        assert_eq!(navigate(&l, None, Nav::Down), Some(0));
        assert_eq!(nav(ItemKind::Tile(0), Nav::Right), Some(ItemKind::Tile(1)));
        assert_eq!(
            nav(ItemKind::Tile(1), Nav::Down),
            Some(ItemKind::Tile(5)),
            "tile below"
        );
        assert_eq!(
            nav(ItemKind::Tile(3), Nav::Down),
            Some(ItemKind::Tile(5)),
            "no tile below: nearest in the next row"
        );
        assert_eq!(
            nav(ItemKind::Tile(1), Nav::Up),
            Some(ItemKind::Launcher(0)),
            "launchers sit above the tiles"
        );
        assert_eq!(
            nav(ItemKind::Launcher(0), Nav::Up),
            Some(ItemKind::OpenButton)
        );
        assert_eq!(
            nav(ItemKind::OpenButton, Nav::Right),
            Some(ItemKind::ExitButton)
        );
        assert_eq!(
            nav(ItemKind::Row(0), Nav::Right),
            Some(ItemKind::Tile(4)),
            "from the favorites into the tiles beside them"
        );
        assert_eq!(nav(ItemKind::Tile(4), Nav::Left), Some(ItemKind::Row(0)));
        assert_eq!(nav(ItemKind::Row(0), Nav::Down), Some(ItemKind::Row(1)));
    }

    #[test]
    fn arrows_reach_scrolled_out_rows() {
        let l = layout(&content(0, 10, 0), 0.0, measure);
        let mut current = Some(at(&l, ItemKind::Row(0)));
        for _ in 0..9 {
            current = navigate(&l, current, Nav::Down);
        }
        assert_eq!(current, Some(at(&l, ItemKind::Row(9))));
        assert_eq!(
            navigate(&l, current, Nav::Down),
            current,
            "the end of the list"
        );
        assert_eq!(
            navigate(&l, Some(at(&l, ItemKind::Row(0))), Nav::Up),
            Some(at(&l, ItemKind::OpenButton)),
            "up to the bar"
        );
    }

    #[test]
    fn tab_order_wraps() {
        let l = layout(&content(1, 0, 0), 0.0, measure);
        assert_eq!(navigate(&l, Some(2), Nav::Next), Some(0));
        assert_eq!(navigate(&l, Some(0), Nav::Previous), Some(2));
        assert_eq!(navigate(&l, None, Nav::Previous), Some(2));
        assert_eq!(navigate(&l, Some(1), Nav::First), Some(0));
        assert_eq!(navigate(&l, Some(0), Nav::Last), Some(2));
    }

    #[test]
    fn popup_sits_next_to_the_taskbar() {
        let work = ScreenRect {
            x: 0,
            y: 0,
            w: 1920,
            h: 1032,
        };
        let icon = |x, y| ScreenRect { x, y, w: 24, h: 48 };
        // Bottom taskbar, icon near the right: above it, pushed inside the screen.
        assert_eq!(place(icon(1800, 1032), work, 400, 600, 12), (1508, 420));
        // Icon in the middle of a bottom taskbar: centered on it.
        assert_eq!(place(icon(900, 1032), work, 400, 600, 12), (712, 420));
        // Top taskbar.
        let top = ScreenRect {
            x: 0,
            y: 48,
            w: 1920,
            h: 1032,
        };
        assert_eq!(place(icon(900, 0), top, 400, 600, 12).1, 60);
        // Right taskbar.
        let right = ScreenRect {
            x: 0,
            y: 0,
            w: 1872,
            h: 1080,
        };
        let p = place(
            ScreenRect {
                x: 1880,
                y: 900,
                w: 48,
                h: 24,
            },
            right,
            400,
            600,
            12,
        );
        assert_eq!(p, (1460, 468));
        // Second monitor left of the primary (negative coordinates).
        let left = ScreenRect {
            x: -2560,
            y: 0,
            w: 2560,
            h: 1392,
        };
        let p = place(icon(-300, 1392), left, 400, 600, 12);
        assert_eq!(p, (-488, 780));
        // Taller than the screen: top edge stays visible.
        assert_eq!(place(icon(900, 1032), work, 400, 2000, 12).1, 12);
    }
}
