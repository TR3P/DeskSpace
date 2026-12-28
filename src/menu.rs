//! The menu of a Space, and the button on its header that opens it. The window around the menu is
//! in `win`.
use crate::geometry;
use crate::layout::Area;
use crate::panel::{Align, DrawText, Text, Theme};
use crate::raster::{with_alpha, Canvas};
use crate::rect::Rect;

pub const WIDTH: f64 = 150.0;
pub const HEIGHT: f64 = 76.0;
const EDGE: f64 = 5.0;
const ROW: f64 = 33.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Customize,
    Delete,
}

impl Item {
    pub const ALL: [Item; 2] = [Item::Customize, Item::Delete];

    fn area(self) -> Area {
        Area::new(EDGE, EDGE + ROW * self as usize as f64, WIDTH - 2.0 * EDGE, ROW)
    }

    pub fn at(x: f64, y: f64) -> Option<Item> {
        Self::ALL.into_iter().find(|i| i.area().contains(x, y))
    }

    /// The next item for the arrow keys, starting at either end.
    pub fn step(from: Option<Item>, by: isize) -> Item {
        let n = Self::ALL.len() as isize;
        let next = from.map_or(if by < 0 { n - 1 } else { 0 }, |i| (i as isize + by).rem_euclid(n));
        Self::ALL[next as usize]
    }
}

pub fn draw(c: &mut Canvas, ink: &mut dyn DrawText, dark: bool, hot: Option<Item>) {
    let t = Theme::of(dark);
    c.fill_round(t.back, Area::new(-2.0, -2.0, WIDTH + 4.0, HEIGHT + 4.0), 0.0);
    for item in Item::ALL {
        let a = item.area();
        let color = if item == Item::Delete { t.danger } else { t.text };
        if hot == Some(item) {
            let back = if item == Item::Delete { t.danger } else { t.accent };
            c.fill_round(with_alpha(back, if dark { 41 } else { 26 }), a, 6.0);
        }
        // Icons are drawn on a grid of 16.
        let (x, y) = (a.x + 9.0, a.y + (ROW - 16.0) / 2.0);
        let mut path = |points: &[(f64, f64)]| {
            for p in points.windows(2) {
                c.line(color, 1.5, (x + p[0].0, y + p[0].1), (x + p[1].0, y + p[1].1));
            }
        };
        let name = match item {
            Item::Customize => {
                path(&[(2.0, 5.0), (7.6, 5.0)]);
                path(&[(12.4, 5.0), (14.0, 5.0)]);
                path(&[(2.0, 11.0), (3.6, 11.0)]);
                path(&[(8.4, 11.0), (14.0, 11.0)]);
                for (cx, cy) in [(10.0, 5.0), (6.0, 11.0)] {
                    c.border(color, Area::new(x + cx - 2.6, y + cy - 2.6, 5.2, 5.2), 2.6, 1.5, None);
                }
                "Customize"
            }
            Item::Delete => {
                path(&[(2.5, 4.2), (13.5, 4.2)]);
                path(&[(6.0, 4.0), (6.0, 2.4), (10.0, 2.4), (10.0, 4.0)]);
                path(&[(4.0, 4.4), (4.6, 13.4), (11.4, 13.4), (12.0, 4.4)]);
                path(&[(6.7, 7.0), (6.7, 11.0)]);
                path(&[(9.3, 7.0), (9.3, 11.0)]);
                "Delete"
            }
        };
        let text = Area::new(x + 26.0, a.y, a.right() - x - 30.0, a.h);
        ink.text(c, name, text, Text { size: 14.0, bold: false, color, align: Align::Left });
    }
}

/// Where to open the menu, in screen pixels: with a corner at the pointer, or below the button
/// and in line with its right side. Stays inside the work area of the display.
pub fn place(at: (i32, i32), button: Option<Rect>, work: Rect, scale: f64) -> Rect {
    let px = |v: f64| (v * scale).round() as i32;
    let (w, h) = (px(WIDTH), px(HEIGHT));
    let (x, below, above) = match button {
        Some(b) => (b.right() - w, b.bottom() + px(4.0), b.y - px(4.0)),
        None => (if at.0 + w <= work.right() { at.0 } else { at.0 - w }, at.1, at.1),
    };
    let y = if below + h <= work.bottom() { below } else { above - h };
    Rect::new(x.min(work.right() - w).max(work.x), y.min(work.bottom() - h).max(work.y), w, h)
}

/// Draws the button on a header. `outline` is for a header that is bare wallpaper.
pub fn draw_button(c: &mut Canvas, hot: bool, dark_ink: bool, outline: bool) {
    let Some(a) = geometry::button_area(c.w as f64 / c.scale, c.h as f64 / c.scale) else { return };
    let (ink, chip) = match (dark_ink, outline) {
        (true, false) => (0xE026282C, if hot { 0xD8FFFFFF } else { 0x59FFFFFF }),
        (true, true) => (0xE026282C, if hot { 0xFFFFFFFF } else { 0xE6F4F4F6 }),
        (false, false) => (0xF0FFFFFF, if hot { 0x4DFFFFFF } else { 0x26FFFFFF }),
        (false, true) => (0xF0FFFFFF, if hot { 0xFF55565C } else { 0xE62A2A2E }),
    };
    c.fill_round(chip, a, 7.0);
    let (x, y) = (a.x + a.w / 2.0, a.y + a.h / 2.0);
    for by in [-5.0, 0.0, 5.0] {
        c.fill_round(ink, Area::new(x + by - 1.4, y - 1.4, 2.8, 2.8), 1.4);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_items() {
        assert_eq!(Item::at(20.0, 20.0), Some(Item::Customize));
        assert_eq!(Item::at(140.0, 60.0), Some(Item::Delete));
        assert_eq!((Item::at(2.0, 20.0), Item::at(20.0, 74.0)), (None, None));
        assert_eq!((Item::step(None, 1), Item::step(None, -1)), (Item::Customize, Item::Delete));
        assert_eq!(Item::step(Some(Item::Delete), 1), Item::Customize);
    }

    #[test]
    fn stays_on_its_display() {
        let work = Rect::new(0, 0, 1000, 700);
        assert_eq!(place((100, 50), None, work, 1.0), Rect::new(100, 50, 150, 76));
        assert_eq!(place((990, 690), None, work, 1.0), Rect::new(840, 614, 150, 76));
        let button = Rect::new(300, 100, 48, 48);
        assert_eq!(place((0, 0), Some(button), work, 2.0), Rect::new(48, 156, 300, 152));
        assert_eq!(place((0, 0), Some(Rect::new(300, 660, 24, 24)), work, 1.0), Rect::new(174, 580, 150, 76));
        assert_eq!(place((0, 0), Some(Rect::new(20, 100, 24, 24)), work, 1.0).x, 0);
    }
}
