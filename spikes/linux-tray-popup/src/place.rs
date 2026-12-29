//! Where the popup goes for a click point: platform independent, so it is tested on any OS.

/// A rectangle in global (desktop) coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }

    fn distance(&self, x: i32, y: i32) -> i64 {
        let dx = (self.x - x).max(x - (self.x + self.w - 1)).max(0) as i64;
        let dy = (self.y - y).max(y - (self.y + self.h - 1)).max(0) as i64;
        dx * dx + dy * dy
    }
}

/// Space kept between the click point and the popup, and between the popup and the monitor edge.
const GAP: i32 = 8;

/// The monitor that holds the point (or the nearest one) and the popup's top-left corner on it:
/// above the point when it is in the lower half (panel at the bottom), below it otherwise,
/// centered on it horizontally, always kept inside the monitor.
pub fn place(point: (i32, i32), size: (i32, i32), monitors: &[Rect]) -> Option<(usize, i32, i32)> {
    let (px, py) = point;
    let (w, h) = size;
    let index = monitors
        .iter()
        .position(|m| m.contains(px, py))
        .or_else(|| (0..monitors.len()).min_by_key(|&i| monitors[i].distance(px, py)))?;
    let m = monitors[index];
    let y = if py >= m.y + m.h / 2 {
        py - h - GAP
    } else {
        py + GAP
    };
    let x = px - w / 2;
    let clamp = |v: i32, lo: i32, hi: i32| if hi < lo { lo } else { v.clamp(lo, hi) };
    let x = clamp(x, m.x + GAP, m.x + m.w - w - GAP);
    let y = clamp(y, m.y + GAP, m.y + m.h - h - GAP);
    Some((index, x, y))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEFT: Rect = Rect {
        x: 0,
        y: 0,
        w: 1920,
        h: 1080,
    };
    const RIGHT: Rect = Rect {
        x: 1920,
        y: 0,
        w: 2560,
        h: 1440,
    };

    #[test]
    fn bottom_right_panel_opens_above_and_stays_inside() {
        assert_eq!(
            place((1900, 1070), (360, 320), &[LEFT]),
            Some((0, 1552, 742))
        );
    }

    #[test]
    fn top_panel_opens_below() {
        assert_eq!(place((1000, 10), (360, 320), &[LEFT]), Some((0, 820, 18)));
    }

    #[test]
    fn picks_the_monitor_with_the_point() {
        let (index, x, _) = place((3000, 1430), (360, 320), &[LEFT, RIGHT]).unwrap();
        assert_eq!((index, x), (1, 2820));
    }

    #[test]
    fn point_outside_every_monitor_uses_the_nearest() {
        let (index, _, y) = place((5000, 2000), (360, 320), &[LEFT, RIGHT]).unwrap();
        assert_eq!((index, y), (1, 1112));
    }

    #[test]
    fn no_monitors_no_place() {
        assert_eq!(place((0, 0), (10, 10), &[]), None);
    }
}
