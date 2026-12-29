//! The popup's stand-in content: a grid of colored "cover" tiles, one selected. Software drawn
//! into an XRGB pixel buffer, so both backends show exactly the same thing.

pub const COLS: usize = 3;
pub const ROWS: usize = 2;
const TILE_W: u32 = 88;
const TILE_H: u32 = 120;
const GAP: u32 = 12;
const PAD: u32 = 16;
const HEADER: u32 = 28;

const BG: u32 = 0x1e1f24;
const HEADER_BG: u32 = 0x2b2d35;
const ACCENT: u32 = 0x6c8cff;
const FOCUS: u32 = 0xffffff;
const TILES: [u32; COLS * ROWS] = [0x8a4fff, 0xff6b6b, 0x2ec4b6, 0xffb703, 0x3a86ff, 0x8ac926];

/// Size of the popup in logical pixels.
pub fn size() -> (u32, u32) {
    let w = PAD * 2 + COLS as u32 * TILE_W + (COLS as u32 - 1) * GAP;
    let h = PAD * 2 + HEADER + ROWS as u32 * TILE_H + (ROWS as u32 - 1) * GAP;
    (w, h)
}

pub enum Key {
    Left,
    Right,
    Up,
    Down,
    Enter,
    Escape,
    Tab,
}

pub enum Done {
    /// A tile was chosen (keyboard or click).
    Chose(usize),
    Escape,
    FocusLost,
    ClickedOutside,
    /// The tray icon was clicked again while the popup was open.
    Toggled,
    /// The compositor or window manager closed it.
    Closed,
}

impl Done {
    pub fn describe(&self) -> String {
        match self {
            Done::Chose(i) => format!("tile {i} chosen"),
            Done::Escape => "Escape pressed".into(),
            Done::FocusLost => "keyboard focus lost".into(),
            Done::ClickedOutside => "click outside the popup".into(),
            Done::Toggled => "tray icon clicked again".into(),
            Done::Closed => "closed by the compositor/window manager".into(),
        }
    }
}

#[derive(Default)]
pub struct Ui {
    pub selected: usize,
    pub hover: Option<usize>,
}

impl Ui {
    /// Handles a key: Some(done) when it closes the popup.
    pub fn key(&mut self, key: Key) -> Option<Done> {
        let (col, row) = (self.selected % COLS, self.selected / COLS);
        match key {
            Key::Left => self.selected = row * COLS + (col + COLS - 1) % COLS,
            Key::Right => self.selected = row * COLS + (col + 1) % COLS,
            Key::Up => self.selected = ((row + ROWS - 1) % ROWS) * COLS + col,
            Key::Down => self.selected = ((row + 1) % ROWS) * COLS + col,
            Key::Tab => self.selected = (self.selected + 1) % (COLS * ROWS),
            Key::Enter => return Some(Done::Chose(self.selected)),
            Key::Escape => return Some(Done::Escape),
        }
        None
    }

    /// The tile under a point in logical popup coordinates.
    pub fn tile_at(&self, x: f64, y: f64) -> Option<usize> {
        (0..COLS * ROWS).find(|&i| {
            let (tx, ty) = tile_origin(i);
            x >= tx as f64 && x < (tx + TILE_W) as f64 && y >= ty as f64 && y < (ty + TILE_H) as f64
        })
    }

    /// Draws into `buf` (row-major XRGB, `size() * scale` pixels).
    pub fn render(&self, buf: &mut [u32], scale: u32) {
        let (w, _) = size();
        let stride = (w * scale) as usize;
        let mut fill = |x: u32, y: u32, rw: u32, rh: u32, color: u32| {
            for row in y * scale..(y + rh) * scale {
                let start = row as usize * stride + (x * scale) as usize;
                buf[start..start + (rw * scale) as usize].fill(0xff00_0000 | color);
            }
        };
        let (w, h) = size();
        fill(0, 0, w, h, BG);
        fill(0, 0, w, HEADER, HEADER_BG);
        fill(PAD, HEADER / 2 - 2, 64, 4, ACCENT);
        for (i, &color) in TILES.iter().enumerate() {
            let (x, y) = tile_origin(i);
            if i == self.selected {
                fill(x - 3, y - 3, TILE_W + 6, TILE_H + 6, FOCUS);
            }
            let color = if self.hover == Some(i) {
                lighten(color)
            } else {
                color
            };
            fill(x, y, TILE_W, TILE_H, color);
        }
    }
}

fn tile_origin(i: usize) -> (u32, u32) {
    let (col, row) = ((i % COLS) as u32, (i / COLS) as u32);
    (
        PAD + col * (TILE_W + GAP),
        PAD + HEADER + row * (TILE_H + GAP),
    )
}

fn lighten(color: u32) -> u32 {
    let ch = |shift: u32| {
        let c = (color >> shift) & 0xff;
        (c + (255 - c) / 3) << shift
    };
    ch(16) | ch(8) | ch(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrow_keys_wrap_around_the_grid() {
        let mut ui = Ui::default();
        ui.key(Key::Left);
        assert_eq!(ui.selected, 2);
        ui.key(Key::Up);
        assert_eq!(ui.selected, 5);
        assert!(matches!(ui.key(Key::Enter), Some(Done::Chose(5))));
    }

    #[test]
    fn tile_hit_test() {
        let ui = Ui::default();
        let (x, y) = tile_origin(4);
        assert_eq!(ui.tile_at(x as f64 + 1.0, y as f64 + 1.0), Some(4));
        assert_eq!(ui.tile_at(1.0, 1.0), None);
    }

    #[test]
    fn renders_at_scale_two_without_panicking() {
        let (w, h) = size();
        let mut buf = vec![0; (w * h * 4) as usize];
        Ui::default().render(&mut buf, 2);
        assert_eq!(buf[0], 0xff00_0000 | HEADER_BG);
    }
}
