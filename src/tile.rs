//! The picture of a desktop item: its icon with the name below it, on a transparent background.
//! Pixels are premultiplied BGRA.
use crate::rect::Rect;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Tile {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u8>,
}

fn over(dst: &mut [u8], src: [u8; 4]) {
    let keep = 255 - src[3] as u32;
    for (d, s) in dst.iter_mut().zip(src) {
        *d = (s as u32 + (*d as u32 * keep + 127) / 255).min(255) as u8;
    }
}

impl Tile {
    pub fn new(w: i32, h: i32) -> Self {
        Self { w, h, px: vec![0; (w.max(0) * h.max(0) * 4) as usize] }
    }

    fn at(&self, x: i32, y: i32) -> Option<usize> {
        ((0..self.w).contains(&x) && (0..self.h).contains(&y)).then(|| ((y * self.w + x) * 4) as usize)
    }

    /// Puts another picture on top.
    pub fn add(&mut self, other: &Tile, x: i32, y: i32) {
        other.draw(&mut self.px, self.w, self.h, x, y);
    }

    /// Adds white text the way Windows shows it on the desktop. `text` is how it looks on black, in BGR,
    /// for each pixel of an area.
    pub fn add_text(&mut self, text: &[[u8; 3]], area: Rect, shadow: bool) {
        let get = |x: i32, y: i32| {
            let inside = (0..area.w).contains(&x) && (0..area.h).contains(&y);
            if inside { text[(y * area.w + x) as usize] } else { [0; 3] }
        };
        for y in -1..area.h + 3 {
            for x in -1..area.w + 2 {
                let Some(i) = self.at(area.x + x, area.y + y) else { continue };
                let (c, px) = (get(x, y), &mut self.px[i..i + 4]);
                if !shadow {
                    // Windows draws text a little lighter on black than on a wallpaper.
                    let c = c.map(|v| (255.0 * (v as f64 / 255.0).powf(1.15)).round() as u8);
                    // A picture has one transparency for the three colors, so colored edges would come out
                    // too strong.
                    let mean = c.iter().map(|&v| v as u32).sum::<u32>().div_ceil(3);
                    over(px, [mean as u8; 4]);
                } else if c != [0; 3] {
                    px.copy_from_slice(&[c[0], c[1], c[2], 255]);
                } else {
                    // Measured from Explorer: each pixel of text darkens a block of 4 by 5 by a sixteenth.
                    let near = (-3..=1).flat_map(|b| (-2..=1).map(move |a| (a, b))).filter(|(a, b)| get(x + a, y + b) != [0; 3]);
                    over(px, [0, 0, 0, (near.count() * 16).min(255) as u8]);
                }
            }
        }
    }

    /// Adds text on a plain background, for the contrast themes of Windows. `used` is the part of the area with text.
    pub fn add_plate(&mut self, text: &[[u8; 3]], area: Rect, used: Rect, (back, ink): (u32, u32)) {
        let color = |argb: u32| [argb as u8, (argb >> 8) as u8, (argb >> 16) as u8];
        let (back, ink) = (color(back), color(ink));
        for y in used.y..used.bottom() {
            for x in used.x - 2..used.right() + 2 {
                let Some(i) = self.at(area.x + x, area.y + y) else { continue };
                let inside = (0..area.w).contains(&x) && (0..area.h).contains(&y);
                let cover = if inside { text[(y * area.w + x) as usize] } else { [0; 3] };
                for k in 0..3 {
                    let (from, to, by) = (back[k] as u32, ink[k] as u32, cover[k] as u32);
                    self.px[i + k] = ((from * (255 - by) + to * by + 127) / 255) as u8;
                }
                self.px[i + 3] = 255;
            }
        }
    }

    /// Makes an area take clicks. Windows lets them through where a picture is fully transparent.
    pub fn catch_clicks(&mut self, area: Rect) {
        for y in area.y..area.bottom() {
            for x in area.x..area.right() {
                if let Some(i) = self.at(x, y) {
                    self.px[i + 3] = self.px[i + 3].max(1);
                }
            }
        }
    }

    /// Makes it paler, for something that isn't there.
    pub fn dim(&mut self) {
        self.px.iter_mut().filter(|v| **v > 1).for_each(|v| *v = (*v as u32 * 2 / 5).max(1) as u8);
    }

    /// Draws it up to a column, and fades it out before that if it is wider.
    pub fn draw_faded(&self, px: &mut [u8], w: i32, h: i32, x: i32, y: i32, end: i32) {
        const FADE: i32 = 24;
        if x + self.w <= end {
            return self.draw(px, w, h, x, y);
        }
        let mut cut = Tile::new((end - x).max(0), self.h);
        self.draw(&mut cut.px, cut.w, cut.h, 0, 0);
        for (i, p) in cut.px.chunks_exact_mut(4).enumerate() {
            let left = cut.w - i as i32 % cut.w;
            if left < FADE {
                p.iter_mut().for_each(|v| *v = (*v as i32 * left / FADE) as u8);
            }
        }
        cut.draw(px, w, h, x, y);
    }

    /// Draws it on pixels of this size.
    pub fn draw(&self, px: &mut [u8], w: i32, h: i32, x: i32, y: i32) {
        let (from, to) = ((-x).max(0), self.w.min(w - x));
        if from >= to {
            return;
        }
        for row in (-y).max(0)..self.h.min(h - y) {
            let source = &self.px[((row * self.w + from) * 4) as usize..((row * self.w + to) * 4) as usize];
            let target = &mut px[(((row + y) * w + from + x) * 4) as usize..];
            for (d, s) in target.chunks_exact_mut(4).zip(source.chunks_exact(4)).filter(|(_, s)| s[3] > 0) {
                over(d, [s[0], s[1], s[2], s[3]]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wide_tile_fades_out() {
        let tile = Tile { w: 60, h: 1, px: vec![255; 240] };
        let mut px = vec![0; 400];
        tile.draw_faded(&mut px, 100, 1, 10, 0, 50);
        assert_eq!([9, 10, 26, 49, 50].map(|x| px[x * 4]), [0, 255, 255, 10, 0]);
        tile.draw_faded(&mut px, 100, 1, 30, 0, 90);
        assert_eq!(px[89 * 4], 255);
    }

    #[test]
    fn a_tile_is_blended_and_cut_off_at_the_edges() {
        let mut t = Tile::new(2, 2);
        t.px[0..4].copy_from_slice(&[100, 0, 0, 128]);
        t.px[12..16].copy_from_slice(&[9, 9, 9, 255]);
        let mut px = [200, 200, 200, 255].repeat(9);
        t.draw(&mut px, 3, 3, 0, 0);
        assert_eq!(px[0..4], [200, 100, 100, 255]);
        assert_eq!(px[4..8], [200, 200, 200, 255]);
        assert_eq!(px[16..20], [9, 9, 9, 255]);
        for (x, y) in [(-1, -1), (2, 2), (-5, 0), (0, 7), (3, 0)] {
            t.draw(&mut px, 3, 3, x, y);
        }
        assert_eq!(px[0..4], [9, 9, 9, 255]);
    }

    #[test]
    fn text_is_white_with_or_without_a_shadow() {
        let mut t = Tile::new(9, 9);
        t.add_text(&[[255; 3]], Rect::new(4, 4, 1, 1), true);
        let at = |t: &Tile, x: usize, y: usize| t.px[(y * 9 + x) * 4..][..4].to_vec();
        assert_eq!(at(&t, 4, 4), [255; 4]);
        assert_eq!((at(&t, 4, 7), at(&t, 6, 3), at(&t, 4, 2)), (vec![0, 0, 0, 16], vec![0, 0, 0, 16], vec![0; 4]));
        let mut t = Tile::new(9, 9);
        t.add_text(&[[255; 3], [0, 90, 200]], Rect::new(4, 4, 2, 1), false);
        assert_eq!((at(&t, 4, 4), at(&t, 4, 5)), (vec![255; 4], vec![0; 4]));
        assert!((60..120).contains(&at(&t, 5, 4)[3]));
    }

    #[test]
    fn a_plate_has_its_own_colors() {
        let mut t = Tile::new(8, 4);
        t.add_plate(&[[255; 3], [0; 3]], Rect::new(3, 1, 2, 1), Rect::new(0, 0, 2, 1), (0xFF102030, 0xFFF0E0D0));
        let at = |x: usize, y: usize| t.px[(y * 8 + x) * 4..][..4].to_vec();
        assert_eq!((at(3, 1), at(4, 1), at(6, 1)), (vec![0xD0, 0xE0, 0xF0, 255], vec![0x30, 0x20, 0x10, 255], vec![0x30, 0x20, 0x10, 255]));
        assert_eq!((at(0, 1), at(3, 2)), (vec![0; 4], vec![0; 4]));
    }
}
