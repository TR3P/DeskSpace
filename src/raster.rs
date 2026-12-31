//! Draws smooth rounded shapes into premultiplied BGRA pixels. Colors are 0xAARRGGBB.
use crate::layout::Area;

pub const TEXT: u32 = 0xFFF1F5F9;
pub const BASE: u32 = 0xFF202730;
pub const ACCENT: u32 = 0xFF93C5FD;

/// Pixels to draw on. Positions are in device-independent pixels, times `scale`.
pub struct Canvas<'a> {
    pub px: &'a mut [u8],
    pub w: i32,
    pub h: i32,
    pub scale: f64,
}

/// Blends a color over one pixel. `cover` is how much of the pixel it fills, from 0 to 1.
pub fn blend(px: &mut [u8], argb: u32, cover: f32) {
    let a = (argb >> 24) as f32 / 255.0 * cover;
    let keep = 1.0 - a;
    for (p, shift) in px[..3].iter_mut().zip([0, 8, 16]) {
        *p = (((argb >> shift) & 255) as f32 * a + *p as f32 * keep + 0.5) as u8;
    }
    px[3] = (255.0 * a + px[3] as f32 * keep + 0.5) as u8;
}

pub fn with_alpha(argb: u32, a: u8) -> u32 {
    (argb & 0xFFFFFF) | (a as u32) << 24
}

pub fn from_rgb([r, g, b]: [u8; 3]) -> u32 {
    0xFF000000 | (r as u32) << 16 | (g as u32) << 8 | b as u32
}

/// The pixels of a rectangle in one color with a border of one pixel. Faster than drawing shapes, because
/// it can be as large as the desktop.
pub fn framed(w: i32, h: i32, fill: u32, border: u32) -> Vec<u8> {
    let pixel = |argb| {
        let mut px = [0; 4];
        blend(&mut px, argb, 1.0);
        px
    };
    let (fill, border, w, h) = (pixel(fill), pixel(border), w.max(1) as usize, h.max(1) as usize);
    let edge = border.repeat(w);
    let mut row = fill.repeat(w);
    row[..4].copy_from_slice(&border);
    row[4 * (w - 1)..].copy_from_slice(&border);
    let mut out = Vec::with_capacity(4 * w * h);
    (0..h).for_each(|y| out.extend_from_slice(if y == 0 || y == h - 1 { &edge } else { &row }));
    out
}

/// How far a point is inside a rounded rectangle. Radii are top-left, top-right, bottom-right
/// and bottom-left.
fn inside(b: &Area, radii: &[f64; 4], x: f64, y: f64) -> f64 {
    let (dx, dy) = (x - b.x - b.w / 2.0, y - b.y - b.h / 2.0);
    let r = match (dx < 0.0, dy < 0.0) {
        (true, true) => radii[0],
        (false, true) => radii[1],
        (false, false) => radii[2],
        (true, false) => radii[3],
    };
    let (qx, qy) = (dx.abs() - b.w / 2.0 + r, dy.abs() - b.h / 2.0 + r);
    r - qx.max(0.0).hypot(qy.max(0.0)) - qx.max(qy).min(0.0)
}

/// The first and last column (exclusive) of each row of a rounded rectangle.
pub fn outline(w: i32, h: i32, radius: f64) -> Vec<(i32, i32)> {
    let area = Area::new(0.0, 0.0, w as f64, h as f64);
    let covers = |x: i32, y: i32| inside(&area, &[radius; 4], x as f64 + 0.5, y as f64 + 0.5) > -0.5;
    (0..h).map(|y| (0..=w / 2).find(|&x| covers(x, y)).map_or((0, 0), |x| (x, w - x))).collect()
}

impl Canvas<'_> {
    fn scaled(&self, a: Area) -> Area {
        let s = self.scale;
        Area::new(a.x * s, a.y * s, a.w * s, a.h * s)
    }

    /// Runs `cover` for every pixel in an area, and blends the color by what it returns.
    fn shade(&mut self, area: Area, argb: u32, cover: impl Fn(f64, f64) -> f64) {
        let clip = |v: f64, max: i32| (v as i32).clamp(0, max);
        let (x0, x1) = (clip(area.x.floor(), self.w), clip(area.right().ceil(), self.w));
        let (y0, y1) = (clip(area.y.floor(), self.h), clip(area.bottom().ceil(), self.h));
        for y in y0..y1 {
            let row = &mut self.px[(y * self.w * 4) as usize..][..(self.w * 4) as usize];
            for x in x0..x1 {
                let c = cover(x as f64 + 0.5, y as f64 + 0.5);
                if c > 0.0 {
                    blend(&mut row[x as usize * 4..][..4], argb, c.min(1.0) as f32);
                }
            }
        }
    }

    pub fn fill(&mut self, argb: u32, area: Area, radii: [f64; 4]) {
        let (b, r) = (self.scaled(area), radii.map(|r| r * self.scale));
        // Away from the corners and edges there is nothing to work out.
        let big = r.iter().fold(0.0, |a: f64, b| a.max(*b)) + 1.0;
        let (x1, x2, y1, y2) = (b.x + 1.0, b.right() - 1.0, b.y + big, b.bottom() - big);
        self.shade(b, argb, |x, y| if x > x1 && x < x2 && y > y1 && y < y2 { 1.0 } else { inside(&b, &r, x, y) + 0.5 });
    }

    pub fn fill_round(&mut self, argb: u32, area: Area, radius: f64) {
        self.fill(argb, area, [radius; 4]);
    }

    /// Fills a rounded rectangle with a color that depends on the place in it, from 0 to 1.
    pub fn paint(&mut self, area: Area, radius: f64, color: impl Fn(f64, f64) -> u32) {
        let (b, r) = (self.scaled(area), [radius * self.scale; 4]);
        for y in (b.y.floor() as i32).max(0)..(b.bottom().ceil() as i32).min(self.h) {
            for x in (b.x.floor() as i32).max(0)..(b.right().ceil() as i32).min(self.w) {
                let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                let cover = (inside(&b, &r, px, py) + 0.5).clamp(0.0, 1.0) as f32;
                if cover > 0.0 {
                    let argb = color((px - b.x) / b.w, (py - b.y) / b.h);
                    blend(&mut self.px[((y * self.w + x) * 4) as usize..][..4], argb, cover);
                }
            }
        }
    }

    /// A border whose outer edge is the rounded rectangle. Only the part within `clip` is drawn.
    pub fn border(&mut self, argb: u32, area: Area, radius: f64, thickness: f64, clip: Option<Area>) {
        let (b, r, t) = (self.scaled(area), [radius * self.scale; 4], thickness * self.scale);
        let clip = clip.map_or(b, |c| self.scaled(c));
        let deep = r[0] + t + 1.0;
        self.shade(clip, argb, |x, y| {
            if x - b.x > deep && b.right() - x > deep && y - b.y > deep && b.bottom() - y > deep {
                return 0.0;
            }
            let d = inside(&b, &r, x, y);
            (d + 0.5).min(t - d + 0.5)
        });
    }

    /// A line with round ends.
    pub fn line(&mut self, argb: u32, width: f64, from: (f64, f64), to: (f64, f64)) {
        let s = self.scale;
        let (x1, y1, x2, y2, r) = (from.0 * s, from.1 * s, to.0 * s, to.1 * s, width * s / 2.0);
        let (dx, dy) = (x2 - x1, y2 - y1);
        let area = Area::new(x1.min(x2) - r - 1.0, y1.min(y2) - r - 1.0, dx.abs() + 2.0 * r + 2.0, dy.abs() + 2.0 * r + 2.0);
        self.shade(area, argb, |x, y| {
            let t = (((x - x1) * dx + (y - y1) * dy) / (dx * dx + dy * dy).max(1e-9)).clamp(0.0, 1.0);
            r - (x - x1 - t * dx).hypot(y - y1 - t * dy) + 0.5
        });
    }

    /// Lights up the edge or corner of a Space that a drag would resize.
    pub fn resize_highlight(&mut self, sx: i32, sy: i32) {
        let (w, h) = (self.w as f64 / self.scale, self.h as f64 / self.scale);
        if w < 24.0 || h < 24.0 || (sx, sy) == (0, 0) {
            return;
        }
        let near = |side: i32, size: f64| if side < 0 { 1.0 } else { size - 1.0 };
        if sx == 0 {
            self.line(ACCENT, 2.0, (12.0, near(sy, h)), (w - 12.0, near(sy, h)));
        } else if sy == 0 {
            self.line(ACCENT, 2.0, (near(sx, w), 12.0), (near(sx, w), h - 12.0));
        } else {
            let corner = |side: i32, size: f64| if side < 0 { 0.0 } else { size - 19.0 };
            let clip = Area::new(corner(sx, w), corner(sy, h), 19.0, 19.0);
            self.border(ACCENT, Area::new(0.0, 0.0, w, h), 12.0, 2.0, Some(clip));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(px: &[u8], w: usize, x: usize, y: usize) -> [u8; 4] {
        px[(y * w + x) * 4..][..4].try_into().unwrap()
    }

    #[test]
    fn shapes_are_premultiplied_and_scaled() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let w = (100.0 * scale) as usize;
            let mut px = vec![0; w * w * 4];
            let mut c = Canvas { px: &mut px, w: w as i32, h: w as i32, scale };
            c.fill_round(0x80FF4020, Area::new(10.0, 10.0, 80.0, 80.0), 12.0);
            c.border(ACCENT, Area::new(10.0, 10.0, 80.0, 80.0), 12.0, 1.0, None);
            assert!(px.chunks(4).all(|p| p[..3].iter().all(|v| *v <= p[3])));
            assert_eq!(at(&px, w, w / 2, w / 2), [0x10, 0x20, 0x80, 0x80]);
            // The corner is cut off, and the edge has the border's color.
            assert_eq!(at(&px, w, (10.5 * scale) as usize, (10.5 * scale) as usize)[3], 0);
            assert!(at(&px, w, (10.5 * scale) as usize, w / 2)[0] > 0x80);
        }
    }

    #[test]
    fn a_frame_has_one_pixel_on_each_side() {
        let px = framed(5, 4, 0x80FF0000, 0xFF00FF00);
        assert_eq!(px.len(), 5 * 4 * 4);
        assert_eq!([(0, 1), (4, 1), (2, 0), (2, 3)].map(|(x, y)| at(&px, 5, x, y)), [[0, 255, 0, 255]; 4]);
        assert_eq!(at(&px, 5, 1, 1), [0, 0, 0x80, 0x80]);
        assert_eq!(framed(1, 1, 0, ACCENT).len(), 4);
    }

    #[test]
    fn highlight_follows_the_side() {
        for (side, on) in [((0, -1), (50, 0)), ((1, 0), (99, 50)), ((-1, 1), (0, 85)), ((1, 1), (85, 99))] {
            let mut px = vec![0; 40000];
            Canvas { px: &mut px, w: 100, h: 100, scale: 1.0 }.resize_highlight(side.0, side.1);
            assert!(at(&px, 100, on.0, on.1)[3] > 200, "{side:?}");
            assert_eq!(at(&px, 100, 50, 50)[3], 0);
        }
    }
}
