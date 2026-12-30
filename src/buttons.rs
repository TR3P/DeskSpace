//! The buttons on the header of a Space, which show while the pointer is on it, or anywhere in a
//! Space that holds items.
use crate::geometry::{self, Button};
use crate::panel::Theme;
use crate::raster::Canvas;

/// Draws the buttons on a header. `hot` is the one under the pointer, and `outline` is for a header
/// that is bare wallpaper.
pub fn draw(c: &mut Canvas, hot: Option<Button>, dark_ink: bool, outline: bool) {
    let Some(areas) = geometry::button_areas(c.w as f64 / c.scale, c.h as f64 / c.scale) else { return };
    for (button, a) in areas {
        let (ink, chip) = match (dark_ink, outline) {
            (true, false) => (0xE026282C, 0xD8FFFFFF),
            (true, true) => (0xE026282C, 0xFFFFFFFF),
            (false, false) => (0xF0FFFFFF, 0x4DFFFFFF),
            (false, true) => (0xF0FFFFFF, 0xFF55565C),
        };
        let ink = if button == Button::Delete { Theme::of(!dark_ink).danger } else { ink };
        if hot == Some(button) {
            c.fill_round(chip, a, 7.0);
        }
        // Icons are drawn on a grid of 16, in the middle of a button of 24.
        let s = a.w / 24.0;
        let at = |p: (f64, f64)| (a.x + (p.0 + 4.0) * s, a.y + (p.1 + 4.0) * s);
        let mut path = |points: &[(f64, f64)]| {
            for p in points.windows(2) {
                c.line(ink, 1.4 * s, at(p[0]), at(p[1]));
            }
        };
        match button {
            Button::Edit => {
                // A pencil that points down to the left.
                path(&[(2.6, 13.4), (3.5, 9.9), (10.9, 2.5), (13.5, 5.1), (6.1, 12.5), (2.6, 13.4)]);
                path(&[(9.1, 4.3), (11.7, 6.9)]);
            }
            Button::Delete => {
                path(&[(2.5, 4.2), (13.5, 4.2)]);
                path(&[(6.0, 4.0), (6.0, 2.4), (10.0, 2.4), (10.0, 4.0)]);
                path(&[(4.0, 4.4), (4.6, 13.4), (11.4, 13.4), (12.0, 4.4)]);
                path(&[(6.7, 7.0), (6.7, 11.0)]);
                path(&[(9.3, 7.0), (9.3, 11.0)]);
            }
        }
    }
}
