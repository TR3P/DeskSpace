//! The line below the header of a Space, and the button on it that opens the menu.
use crate::geometry::{self, Header};
use crate::layout::Area;
use crate::raster::Canvas;
use crate::theme;

/// Draws them. `hot` is whether the pointer is on the button.
pub fn draw(c: &mut Canvas, header: &Header, hot: bool, dark_ink: bool) {
    let (w, h) = (c.w as f64 / c.scale, c.h as f64 / c.scale);
    let line = c.scale.round().max(1.0) / c.scale;
    let bottom = (header.height * c.scale).round() / c.scale;
    let color = theme::now().contrast.map_or(if dark_ink { 0x30000000 } else { 0x38FFFFFF }, |c| c.text);
    c.fill_round(color, Area::new(0.0, bottom - line, w, line), 0.0);
    let Some(a) = geometry::menu_area(header, w, h) else { return };
    let (ink, chip) = if dark_ink { (0xE026282C, 0x90FFFFFF) } else { (0xF0FFFFFF, 0x33FFFFFF) };
    if hot {
        c.fill_round(chip, a, 5.0);
    }
    const DOT: f64 = 2.4;
    for i in [-1.0, 0.0, 1.0] {
        let (x, y) = (a.x + a.w / 2.0 + i * 5.0, a.y + a.h / 2.0);
        c.fill_round(ink, Area::new(x - DOT / 2.0, y - DOT / 2.0, DOT, DOT), DOT / 2.0);
    }
}
