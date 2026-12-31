//! The buttons on the header of a Space, which show while the pointer is on it, or anywhere in a
//! Space that holds items.
use crate::geometry::{self, Button, Header};
use crate::panel::Theme;
use crate::raster::Canvas;

/// How the buttons show.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Buttons {
    /// The one under the pointer.
    pub hot: Option<Button>,
    /// The Space shows a list, so the button for that goes back to icons.
    pub list: bool,
    /// Only the header shows, so the button for that opens the Space.
    pub collapsed: bool,
    /// Only what was searched for shows.
    pub searching: bool,
}

/// Draws the buttons on a header.
pub fn draw(c: &mut Canvas, header: &Header, b: Buttons, dark_ink: bool) {
    for (button, a) in geometry::button_areas(header, c.w as f64 / c.scale, c.h as f64 / c.scale) {
        let (ink, chip) = if dark_ink { (0xE026282C, 0xD8FFFFFF) } else { (0xF0FFFFFF, 0x4DFFFFFF) };
        let ink = if button == Button::Delete { Theme::of(!dark_ink).danger } else { ink };
        if b.hot == Some(button) || b.searching && button == Button::Search {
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
            Button::Collapse if b.collapsed => path(&[(3.0, 5.6), (8.0, 10.6), (13.0, 5.6)]),
            Button::Collapse => path(&[(3.0, 10.4), (8.0, 5.4), (13.0, 10.4)]),
            Button::Search => {
                let round: Vec<_> = (0..=20).map(|i| (i as f64 * std::f64::consts::TAU / 20.0).sin_cos()).collect();
                path(&round.iter().map(|(y, x)| (6.8 + 4.4 * x, 6.8 + 4.4 * y)).collect::<Vec<_>>());
                path(&[(10.0, 10.0), (13.8, 13.8)]);
            }
            Button::View if b.list => {
                for (x, y) in [(2.8, 2.8), (9.4, 2.8), (2.8, 9.4), (9.4, 9.4)] {
                    path(&[(x, y), (x + 3.8, y), (x + 3.8, y + 3.8), (x, y + 3.8), (x, y)]);
                }
            }
            Button::View => {
                for y in [3.6, 8.0, 12.4] {
                    path(&[(2.4, y), (3.4, y)]);
                    path(&[(6.0, y), (13.6, y)]);
                }
            }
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
