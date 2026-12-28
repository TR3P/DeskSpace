//! Draws a Space. Glass is a heavily blurred copy of the wallpaper, smoked, with lit edges. Matte
//! is almost solid color. Outline is a line over a sharp copy of the wallpaper.
//!
//! All are opaque pictures that include the wallpaper, because Windows doesn't reliably show
//! see-through windows behind the desktop icons.
use crate::geometry::{button_area, title_area, HEADER_HEIGHT};
use crate::layout::{Area, Look, Style};
use crate::raster::{from_rgb, Canvas};
use crate::rect::Rect;

/// How far to blur the wallpaper, as a sigma in pixels, and how many times smaller to make it
/// first. A strong blur removes the detail anyway.
pub fn blur(strength: f64, scale: f64) -> (f32, i32) {
    let sigma = (44.0 * strength * scale) as f32;
    (sigma, if sigma < 8.0 { 2 } else { 4 })
}

/// How a wallpaper picture is fitted to a display. Matches the choices in Windows Settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    Center,
    Tile,
    Stretch,
    Fit,
    Fill,
    Span,
}

/// Where a picture lands, relative to the display's top-left corner.
pub fn place(iw: i32, ih: i32, fit: Fit, mon: Rect, desktop: Rect) -> Rect {
    let scaled = |area: Rect, cover: bool| {
        let (sx, sy) = (area.w as f32 / iw as f32, area.h as f32 / ih as f32);
        let s = if cover { sx.max(sy) } else { sx.min(sy) };
        let (w, h) = ((iw as f32 * s).round() as i32, (ih as f32 * s).round() as i32);
        Rect::new(area.x - mon.x + (area.w - w) / 2, area.y - mon.y + (area.h - h) / 2, w, h)
    };
    match fit {
        Fit::Center => Rect::new((mon.w - iw) / 2, (mon.h - ih) / 2, iw, ih),
        Fit::Tile => Rect::new(0, 0, iw, ih),
        Fit::Stretch => Rect::new(0, 0, mon.w, mon.h),
        Fit::Fit => scaled(mon, false),
        Fit::Fill => scaled(mon, true),
        Fit::Span => scaled(desktop, true),
    }
}

/// A small RGB picture with channels from 0 to 1.
#[derive(Clone)]
pub struct Picture {
    pub w: usize,
    pub h: usize,
    pub px: Vec<[f32; 3]>,
}

impl Picture {
    /// Three box blurs in each direction, which look the same as a Gaussian blur.
    pub fn blur(&mut self, sigma: f32) {
        if sigma < 0.3 {
            return;
        }
        let r = ((sigma * sigma * 4.0 + 1.0).sqrt() / 2.0 - 0.5).round().max(1.0) as usize;
        let mut line = Vec::new();
        for _ in 0..3 {
            for y in 0..self.h {
                box_line(&mut self.px, y * self.w, 1, self.w, r, &mut line);
            }
            for x in 0..self.w {
                box_line(&mut self.px, x, self.w, self.h, r, &mut line);
            }
        }
    }

    fn sample(&self, x: f32, y: f32) -> [f32; 3] {
        let x = x.clamp(0.0, (self.w - 1) as f32);
        let y = y.clamp(0.0, (self.h - 1) as f32);
        let (x0, y0) = (x as usize, y as usize);
        let (x1, y1) = ((x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1));
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let (a, b) = (self.px[y0 * self.w + x0], self.px[y0 * self.w + x1]);
        let (c, d) = (self.px[y1 * self.w + x0], self.px[y1 * self.w + x1]);
        std::array::from_fn(|i| {
            let top = a[i] + (b[i] - a[i]) * fx;
            let bottom = c[i] + (d[i] - c[i]) * fx;
            top + (bottom - top) * fy
        })
    }
}

fn box_line(px: &mut [[f32; 3]], start: usize, step: usize, len: usize, r: usize, line: &mut Vec<[f32; 3]>) {
    line.clear();
    line.extend((0..len).map(|i| px[start + i * step]));
    let at = |i: i64| line[i.clamp(0, len as i64 - 1) as usize];
    let r = r as i64;
    let mut sum = [0f64; 3];
    for i in -r..=r {
        let v = at(i);
        for c in 0..3 {
            sum[c] += v[c] as f64;
        }
    }
    let n = (2 * r + 1) as f64;
    for i in 0..len as i64 {
        px[start + i as usize * step] = std::array::from_fn(|c| (sum[c] / n) as f32);
        let (add, sub) = (at(i + r + 1), at(i - r));
        for c in 0..3 {
            sum[c] += (add[c] - sub[c]) as f64;
        }
    }
}

/// The wallpaper of one display.
pub struct Backdrop {
    pub monitor: Rect,
    /// Blurred, and `shrink` times smaller.
    pub picture: Picture,
    pub shrink: i32,
    /// The wallpaper at full size, as red, green and blue. Only loaded when a Space needs it.
    pub sharp: Option<Vec<[u8; 3]>>,
}

fn luminance(c: [f32; 3]) -> f32 {
    c[0] * 0.30 + c[1] * 0.59 + c[2] * 0.11
}

/// How light the glass is: 0 is smoked glass for dark wallpapers, 1 is milky glass for light ones.
fn lightness(r: Rect, backdrops: &[Backdrop]) -> f32 {
    // The points stay in place on the wallpaper, so the glass doesn't flicker while it is resized.
    const STEP: i32 = 16;
    let along = |from: i32, size: i32| (from.div_euclid(STEP)..=(from + size - 1).div_euclid(STEP)).map(|i| i * STEP + STEP / 2);
    let (mut sum, mut count) = (0.0, 0.0);
    for y in along(r.y, r.h) {
        for x in along(r.x, r.w) {
            // A cell at the edge counts for the part that is inside.
            let part = |at: i32, from: i32, size: i32| {
                let start = at - STEP / 2;
                ((start + STEP).min(from + size) - start.max(from)) as f32
            };
            let weight = part(x, r.x, r.w) * part(y, r.y, r.h);
            let (x, y) = (x.clamp(r.x, r.right() - 1), y.clamp(r.y, r.bottom() - 1));
            sum += luminance(backdrop_at(backdrops, x, y)) * weight;
            count += weight;
        }
    }
    let mean = sum / f32::max(count, 1.0);
    let t = ((mean - 0.50) / 0.22).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The colors offered for a Space.
pub const COLORS: [[u8; 3]; 8] = [
    [0xe5, 0x48, 0x4d],
    [0xf0, 0x7a, 0x24],
    [0xf0, 0xc4, 0x20],
    [0x30, 0xa4, 0x6c],
    [0x12, 0xa5, 0xa0],
    [0x2f, 0x7b, 0xf0],
    [0x8e, 0x4e, 0xc6],
    [0xe5, 0x46, 0x90],
];

/// How a glass Space looks, apart from its wallpaper.
#[derive(Clone, Copy, Debug)]
struct Glass {
    scale: f32,
    /// Brightness of the lit edge, from 0 to 1.
    border: f32,
    tint: Option<[u8; 3]>,
    /// How much the tint colors the glass, from 0 to 1.
    tint_strength: f32,
}

/// A drawn Space, without its name.
pub struct Panel {
    /// Opaque BGRA rows, top to bottom.
    pub px: Vec<u8>,
    /// The first and last column (exclusive) of each row that belongs to the Space.
    pub rows: Vec<(i32, i32)>,
    /// Whether the name should be dark.
    pub dark_title: bool,
}

/// Draws a Space at `r`, in desktop pixels. `name` is the width of its name in device-independent
/// pixels.
pub fn draw(r: Rect, backdrops: &[Backdrop], look: &Look, color: Option<[u8; 3]>, name: f64, scale: f64) -> Panel {
    let strength = look.tint_strength as f32;
    let (px, rows) = match look.style {
        Style::Glass => {
            let glass = Glass { scale: scale as f32, border: look.border_brightness as f32, tint: color, tint_strength: strength };
            let mut px = render(r, backdrops, &glass);
            let rows = flatten(r, backdrops, &mut px);
            (px, rows)
        }
        Style::Matte => draw_matte(r, backdrops, color, strength, scale),
        Style::Outline => draw_outline(r, backdrops, color, name, scale),
    };
    let header = ((HEADER_HEIGHT * scale).round() as i32).min(r.h);
    let dark_title = needs_dark_title(&px[..(r.w * header * 4) as usize]);
    Panel { px, rows, dark_title }
}

const RADIUS: f64 = 12.0;
/// The top line of an outline runs through the middle of the name.
const OUTLINE_TOP: f64 = HEADER_HEIGHT / 2.0 - 1.0;

/// Where the visible edge of a Space is.
pub fn edge_area(style: Style, w: f64, h: f64) -> Area {
    let top = if style == Style::Outline { OUTLINE_TOP } else { 0.0 };
    Area::new(0.0, top, w, h - top)
}

/// Where the name of a Space goes. It makes room for the menu button while that shows.
pub fn name_area(style: Style, w: f64, h: f64, button: bool) -> Area {
    let mut a = title_area(w, h);
    if let Some(b) = button_area(w, h).filter(|_| button) {
        a.w = b.x - 4.0 - a.x;
        // Not even an ellipsis fits.
        if a.w < 16.0 {
            a.w = 0.0;
        }
    }
    // Past the round corner of the line, with room for the gap.
    let inset = if style == Style::Outline { 10f64.min(a.w / 5.0) } else { 0.0 };
    Area::new(a.x + inset, a.y, a.w - 2.0 * inset, a.h)
}

fn mix(from: [f32; 3], to: [f32; 3], by: f32) -> [f32; 3] {
    std::array::from_fn(|i| from[i] + (to[i] - from[i]) * by)
}

fn draw_matte(r: Rect, backdrops: &[Backdrop], color: Option<[u8; 3]>, strength: f32, scale: f64) -> (Vec<u8>, Vec<(i32, i32)>) {
    let light = lightness(r, backdrops);
    let mut fill = mix([0.133, 0.137, 0.153], [0.769, 0.776, 0.796], light);
    if let Some(color) = color {
        // Deeper on a dark wallpaper, so it stays calm there.
        let color = color.map(|v| v as f32 / 255.0 * (0.6 + 0.4 * light));
        fill = mix(fill, color, strength * 0.75);
    }
    let area = Area::new(0.0, 0.0, r.w as f64 / scale, r.h as f64 / scale);
    let mut px = vec![0; (r.w * r.h * 4) as usize];
    let mut c = Canvas { px: &mut px, w: r.w, h: r.h, scale };
    c.fill_round(0xFF000000, area, RADIUS);
    for (i, p) in px.chunks_exact_mut(4).enumerate().filter(|(_, p)| p[3] != 0) {
        let (x, y) = (r.x + i as i32 % r.w, r.y + i as i32 / r.w);
        // A trace of the wallpaper, and fine grain against banding.
        let c = mix(backdrop_at(backdrops, x, y), fill, 0.90);
        let grain = (hash(x as u32, y as u32) - 0.5) * 0.008;
        for (k, v) in c.into_iter().enumerate() {
            p[2 - k] = ((v + grain).clamp(0.0, 1.0) * p[3] as f32 + 0.5) as u8;
        }
    }
    let rows = flatten(r, backdrops, &mut px);
    (px, rows)
}

fn draw_outline(r: Rect, backdrops: &[Backdrop], color: Option<[u8; 3]>, name: f64, scale: f64) -> (Vec<u8>, Vec<(i32, i32)>) {
    let mut px = vec![255; (r.w * r.h * 4) as usize];
    for (iy, line) in px.chunks_exact_mut(r.w as usize * 4).enumerate() {
        for (ix, p) in line.chunks_exact_mut(4).enumerate() {
            let [red, green, blue] = wallpaper_at(backdrops, r.x + ix as i32, r.y + iy as i32);
            p[..3].copy_from_slice(&[blue, green, red]);
        }
    }
    // Darker than the color on a light wallpaper, and lighter on a dark one.
    let light = lightness(r, backdrops);
    let line = match color {
        Some(c) => {
            let c = c.map(|v| v as f32 / 255.0);
            mix(mix(c, [1.0; 3], 0.25), c.map(|v| v * 0.85), light)
        }
        None => mix([0.85; 3], [0.36, 0.37, 0.40], light),
    };
    let line = from_rgb(line.map(|v| (v * 255.0 + 0.5) as u8));
    let (w, h) = (r.w as f64 / scale, r.h as f64 / scale);
    let area = edge_area(Style::Outline, w, h);
    let names = name_area(Style::Outline, w, h, false);
    let gap = if name > 0.0 { (names.x - 7.0, names.x + name.min(names.w) + 7.0) } else { (w, w) };
    let mut c = Canvas { px: &mut px, w: r.w, h: r.h, scale };
    let below = HEADER_HEIGHT.min(h);
    for part in [
        Area::new(0.0, 0.0, gap.0, below),
        Area::new(gap.1, 0.0, (w - gap.1).max(0.0), below),
        Area::new(0.0, below, w, h - below),
    ] {
        c.border(line, area, RADIUS, 2.0, Some(part));
    }
    (px, vec![(0, r.w); r.h as usize])
}

/// Whether a dark title stands out more than a white one. `px` holds the header's rows.
fn needs_dark_title(px: &[u8]) -> bool {
    let lin = |v: u8| (v as f32 / 255.0).powf(2.2);
    let sum: f32 = px.chunks_exact(4).map(|p| 0.0722 * lin(p[0]) + 0.7152 * lin(p[1]) + 0.2126 * lin(p[2])).sum();
    let lum = sum / (px.len() / 4).max(1) as f32;
    // Dark ink has a luminance of about 0.01. White gets the benefit of the doubt.
    (lum + 0.05) / 0.06 > 1.25 * 1.05 / (lum + 0.05)
}

/// Renders glass as premultiplied BGRA rows, top to bottom. `r` is in desktop coordinates.
fn render(r: Rect, backdrops: &[Backdrop], style: &Glass) -> Vec<u8> {
    let (w, h) = (r.w.max(1) as usize, r.h.max(1) as usize);
    let mut out = vec![0u8; w * h * 4];
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8);
    let light = lightness(r, backdrops);
    let rows = h.div_ceil(threads);
    std::thread::scope(|s| {
        for (i, chunk) in out.chunks_mut(rows * w * 4).enumerate() {
            s.spawn(move || render_rows(r, backdrops, style, light, i * rows, chunk));
        }
    });
    out
}

fn render_rows(r: Rect, backdrops: &[Backdrop], style: &Glass, light: f32, first: usize, out: &mut [u8]) {
    let scale = style.scale;
    let tint = style.tint.map(|t| t.map(|v| v as f32 / 255.0));
    let (w, h) = (r.w as f32, r.h as f32);
    let radius = (16.0 * scale).min(w / 2.0).min(h / 2.0);
    for (row, line) in out.chunks_mut(r.w as usize * 4).enumerate() {
        let iy = (first + row) as i32;
        let y = iy as f32 + 0.5;
        for (ix, px) in line.chunks_exact_mut(4).enumerate() {
            let x = ix as f32 + 0.5;
            // Signed distance to the rounded outline, positive inside, and the outward direction.
            let (qx, qy) = ((x - w / 2.0).abs() - w / 2.0 + radius, (y - h / 2.0).abs() - h / 2.0 + radius);
            let (ox, oy) = (qx.max(0.0), qy.max(0.0));
            let corner = (ox * ox + oy * oy).sqrt();
            let inside = radius - corner - qx.max(qy).min(0.0);
            let alpha = (inside + 0.5).clamp(0.0, 1.0);
            if alpha == 0.0 {
                continue;
            }

            let (gx, gy) = (r.x + ix as i32, r.y + iy);
            let base = backdrop_at(backdrops, gx, gy);

            // Smoke: bright spots are darkened more, so white titles stay readable. Milky glass
            // has a dark title, and keeps the brightness of the wallpaper.
            let lum = luminance(base);
            let smoke = (0.95 - 0.45 * lum) * (1.0 - light) + 0.86 * light;
            // A soft sheen that falls from the top-left corner.
            let sheen = (0.17 + 0.45 * light) * (1.0 - (x / w * 0.55 + y / h * 0.75)).max(0.0) + 0.035;
            let white = 0.85 + 0.13 * light;
            let mut c: [f32; 3] = std::array::from_fn(|i| base[i] * smoke * (1.0 - sheen) + sheen * white);
            if let Some(tint) = tint {
                // Colored glass still shows the light and dark parts of the wallpaper.
                let shade = 0.30 + 0.80 * luminance(c);
                for i in 0..3 {
                    c[i] += (tint[i] * shade - c[i]) * style.tint_strength;
                }
            }
            // A fine dark outline, since a bright edge alone would vanish on a light wallpaper.
            let line = 1.0 - 0.38 * light * (0.4 + 0.6 * style.border) * (-(inside - 0.5 * scale).max(0.0) / (0.5 * scale)).exp();
            c = c.map(|v| v * line);

            let glow = (-inside / (9.0 * scale)).exp() * 0.06;
            let depth = inside - light * 1.6 * scale;
            let rim = if depth < 0.0 { (1.0 + depth / scale).max(0.0) } else { (-(depth - 0.8 * scale).max(0.0) / (0.75 * scale)).exp() };
            if rim > 0.004 || glow > 0.002 {
                let (nx, ny) = if corner > 0.0 {
                    (ox / corner * (x - w / 2.0).signum(), oy / corner * (y - h / 2.0).signum())
                } else if qx > qy {
                    ((x - w / 2.0).signum(), 0.0)
                } else {
                    (0.0, (y - h / 2.0).signum())
                };
                let lit = -(nx * 0.55 + ny * 0.83);
                let strength = 0.24 + 0.42 * lit.max(0.0) + 0.16 * (-lit).max(0.0) + 0.5 * lum;
                for i in 0..3 {
                    let light = 0.55 + 0.45 * (base[i] / (lum + 0.08)).min(1.6);
                    c[i] += (rim * strength.min(0.85) + glow) * light * style.border;
                }
            }

            let grain = (hash(gx as u32, gy as u32) - 0.5) * 0.012;
            for i in 0..3 {
                px[2 - i] = ((c[i] + grain).clamp(0.0, 1.0) * alpha * 255.0 + 0.5) as u8;
            }
            px[3] = (alpha * 255.0 + 0.5) as u8;
        }
    }
}

fn backdrop_at(backdrops: &[Backdrop], x: i32, y: i32) -> [f32; 3] {
    let b = backdrops.iter().find(|b| b.monitor.contains(x, y)).or(backdrops.first());
    b.map_or([0.12; 3], |b| {
        let at = |v: i32| (v as f32 + 0.5) / b.shrink as f32 - 0.5;
        b.picture.sample(at(x - b.monitor.x), at(y - b.monitor.y))
    })
}

/// Makes rendered glass opaque by filling its soft edge with the wallpaper behind it.
/// Returns the first and last column (exclusive) of each row that belongs to the Space.
fn flatten(r: Rect, backdrops: &[Backdrop], px: &mut [u8]) -> Vec<(i32, i32)> {
    let mut rows = Vec::with_capacity(r.h as usize);
    for (iy, line) in px.chunks_exact_mut(r.w as usize * 4).enumerate() {
        let inside = |p: &[u8]| p[3] != 0;
        let first = line.chunks_exact(4).position(inside).unwrap_or(0);
        let last = line.chunks_exact(4).rposition(inside).map_or(0, |i| i + 1);
        rows.push((first as i32, last as i32));
        for (ix, p) in line.chunks_exact_mut(4).enumerate().filter(|(_, p)| p[3] != 255) {
            let back = backdrop_at(backdrops, r.x + ix as i32, r.y + iy as i32);
            for i in 0..3 {
                p[2 - i] = p[2 - i].saturating_add((back[i] * (255 - p[3]) as f32) as u8);
            }
            p[3] = 255;
        }
    }
    rows
}

fn wallpaper_at(backdrops: &[Backdrop], x: i32, y: i32) -> [u8; 3] {
    let sharp = backdrops.iter().find(|b| b.monitor.contains(x, y)).and_then(|b| {
        let i = (y - b.monitor.y) as usize * b.monitor.w as usize + (x - b.monitor.x) as usize;
        b.sharp.as_ref()?.get(i).copied()
    });
    sharp.unwrap_or_else(|| backdrop_at(backdrops, x, y).map(|v| (v * 255.0 + 0.5) as u8))
}

fn hash(x: u32, y: u32) -> f32 {
    let mut n = x.wrapping_mul(374_761_393).wrapping_add(y.wrapping_mul(668_265_263));
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    ((n ^ (n >> 16)) & 0xffff) as f32 / 65535.0
}

#[cfg(test)]
mod tests {
    use super::*;

    const MON: Rect = Rect::new(0, 0, 1920, 1080);
    const PLAIN: Glass = Glass { scale: 1.0, border: 1.0, tint: None, tint_strength: 0.4 };

    fn solid(w: usize, h: usize, color: [f32; 3]) -> Picture {
        Picture { w, h, px: vec![color; w * h] }
    }
    fn wall(color: [f32; 3]) -> [Backdrop; 1] {
        [Backdrop { monitor: MON, picture: solid(480, 270, color), shrink: 4, sharp: None }]
    }
    fn pixel(p: &Panel, w: i32, x: i32, y: i32) -> [u8; 3] {
        p.px[((y * w + x) * 4) as usize..][..3].try_into().unwrap()
    }
    fn luminance_of(p: &[u8]) -> f32 {
        let lin = |v: u8| (v as f32 / 255.0).powf(2.2);
        0.0722 * lin(p[0]) + 0.7152 * lin(p[1]) + 0.2126 * lin(p[2])
    }

    #[test]
    fn wallpaper_placement() {
        assert_eq!(place(1000, 1000, Fit::Fill, MON, MON), Rect::new(0, -420, 1920, 1920));
        assert_eq!(place(1000, 1000, Fit::Fit, MON, MON), Rect::new(420, 0, 1080, 1080));
        let right = Rect::new(1920, 0, 1920, 1080);
        let desktop = Rect::new(0, 0, 3840, 1080);
        assert_eq!(place(3840, 1080, Fit::Span, right, desktop), Rect::new(-1920, 0, 3840, 1080));
    }

    #[test]
    fn blur_keeps_flat_color_and_spreads_detail() {
        let mut p = solid(60, 40, [0.5, 0.25, 0.75]);
        p.blur(6.0);
        assert!(p.px.iter().all(|c| (c[0] - 0.5).abs() < 1e-4 && (c[2] - 0.75).abs() < 1e-4));
        let mut p = solid(61, 61, [0.0; 3]);
        p.px[30 * 61 + 30] = [1.0; 3];
        p.blur(4.0);
        // The spread along one axis should be close to the requested sigma of 4.
        let var: f32 = (0..61 * 61).map(|i| p.px[i][0] * ((i % 61) as f32 - 30.0).powi(2)).sum();
        assert!((var.sqrt() - 4.0).abs() < 0.6, "{}", var.sqrt());
    }

    #[test]
    fn the_name_makes_room_for_the_button() {
        for style in [Style::Glass, Style::Outline] {
            assert_eq!(name_area(style, 48.0, 100.0, true).w, 0.0);
            assert!(name_area(style, 48.0, 100.0, false).w > 0.0);
            let wide = name_area(style, 200.0, 100.0, true);
            assert!(wide.w > 100.0 && wide.right() < 167.0);
        }
    }

    #[test]
    fn brightness_stays_steady_while_resizing() {
        let mut b = wall([0.0; 3]);
        // Stripes of 60 pixels.
        let shades = [0.45, 0.62, 0.80, 0.70];
        b[0].picture.px.iter_mut().enumerate().for_each(|(i, c)| *c = [shades[i % 480 / 15 % 4]; 3]);
        let at = |left: i32| lightness(Rect::new(left, 200, 900 - left, 300), &b);
        for left in 150..500 {
            let step = (at(left + 1) - at(left)).abs();
            assert!(step < 0.004, "{step} at {left}");
        }
    }

    #[test]
    fn names_stay_readable() {
        let colors = [None, Some([0x28, 0x5A, 0xFF]), Some([0xFF, 0xD2, 0x28]), Some([0; 3])];
        for (style, tint_strength) in [(Style::Glass, 0.7), (Style::Matte, 0.7), (Style::Matte, 1.0), (Style::Outline, 0.0)] {
            for (level, color) in [0.0, 0.05, 0.5, 0.85, 1.0].into_iter().flat_map(|l| colors.map(|c| (l, c))) {
                let look = Look { style, tint_strength, ..Default::default() };
                let p = draw(Rect::new(100, 100, 300, 200), &wall([level; 3]), &look, color, 60.0, 1.0);
                assert!(p.px.chunks(4).all(|p| p[3] == 255));
                let lum = luminance_of(&pixel(&p, 300, 60, 8)) + 0.05;
                let contrast = if p.dark_title { lum / 0.06 } else { 1.05 / lum };
                assert!(contrast > 3.0, "{style:?} {level} {color:?} {contrast}");
                if color == colors[1] && style != Style::Outline {
                    let mid = pixel(&p, 300, 150, 100);
                    assert!(mid[0] > mid[2] + 8, "{level} {mid:?}");
                }
            }
        }
    }

    #[test]
    fn glass_is_premultiplied_and_rounded() {
        for color in [[0.0; 3], [1.0; 3], [0.75, 0.52, 0.1]] {
            let out = render(Rect::new(100, 100, 301, 203), &wall(color), &PLAIN);
            assert!(out.chunks(4).all(|p| p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3]));
            assert_eq!((out[3], out[(100 * 301 + 150) * 4 + 3]), (0, 255));
        }
    }

    #[test]
    fn panels_keep_a_symmetric_outline() {
        for style in [Style::Matte, Style::Glass] {
            let look = Look { style, ..Default::default() };
            let p = draw(Rect::new(100, 100, 300, 200), &wall([0.8; 3]), &look, None, 60.0, 1.0);
            assert!(p.rows[0].0 > 5 && p.rows[0].0 == 300 - p.rows[0].1, "{:?}", p.rows[0]);
            assert_eq!((p.rows[100], p.rows[199]), ((0, 300), p.rows[0]));
        }
    }

    #[test]
    fn an_outline_leaves_the_wallpaper_alone() {
        let mut b = wall([0.0; 3]);
        // Every pixel is different, to see that the wallpaper lines up.
        b[0].sharp = Some((0..1920 * 1080).map(|i| [(i % 1920 / 8) as u8, (i / 1920 / 5) as u8, 200]).collect());
        let look = Look { style: Style::Outline, ..Default::default() };
        let p = draw(Rect::new(400, 300, 300, 200), &b, &look, Some([255, 0, 0]), 40.0, 1.0);
        // The middle, the corner outside the line, and the gap for the name.
        for (x, y) in [(150, 100), (0, 0), (40, 16)] {
            assert_eq!(pixel(&p, 300, x, y), [200, ((300 + y) / 5) as u8, ((400 + x) / 8) as u8]);
        }
        for (x, y) in [(0, 100), (299, 100), (150, 199), (200, 16), (15, 199)] {
            assert_eq!(pixel(&p, 300, x, y), [64, 64, 255], "{x} {y}");
        }
    }

    #[test]
    fn blur_follows_its_setting() {
        assert_eq!(blur(0.5, 1.0), (22.0, 4));
        assert_eq!(blur(0.0, 2.0), (0.0, 2));
    }
}
