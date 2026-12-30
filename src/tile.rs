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

    /// Adds white text with a soft shadow. `cover` is how much the text fills each pixel of an area.
    pub fn add_text(&mut self, cover: &[u8], area: Rect) {
        let get = |x: i32, y: i32| {
            let inside = (0..area.w).contains(&x) && (0..area.h).contains(&y);
            if inside { cover[(y * area.w + x) as usize] as u32 } else { 0 }
        };
        for y in -2..area.h + 3 {
            for x in -2..area.w + 3 {
                let Some(i) = self.at(area.x + x, area.y + y) else { continue };
                // One pixel lower than the text.
                let near: u32 = (-1..=1).flat_map(|b| (-1..=1).map(move |a| (a, b))).map(|(a, b)| get(x + a, y - 1 + b)).sum();
                over(&mut self.px[i..i + 4], [0, 0, 0, (near * 200 / 255 / 3).min(200) as u8]);
                over(&mut self.px[i..i + 4], [get(x, y) as u8; 4]);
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
    fn text_is_white_with_a_dark_shadow() {
        let mut t = Tile::new(9, 9);
        t.add_text(&[255], Rect::new(4, 4, 1, 1));
        let at = |x: usize, y: usize| &t.px[(y * 9 + x) * 4..][..4];
        assert_eq!(at(4, 4), [255; 4]);
        assert!(at(4, 5)[0] == 0 && at(4, 5)[3] > 40);
        assert_eq!(at(0, 0), [0; 4]);
    }
}
