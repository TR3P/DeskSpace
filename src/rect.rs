//! Rectangles in physical pixels.
use crate::layout::Area;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }
    pub fn right(&self) -> i32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> i32 {
        self.y + self.h
    }
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
    pub fn overlap_area(&self, o: &Rect) -> i64 {
        let w = self.right().min(o.right()) - self.x.max(o.x);
        let h = self.bottom().min(o.bottom()) - self.y.max(o.y);
        if w > 0 && h > 0 { w as i64 * h as i64 } else { 0 }
    }
    pub fn area(&self) -> Area {
        Area::new(self.x.into(), self.y.into(), self.w.into(), self.h.into())
    }
    pub fn rounded(a: Area) -> Self {
        let px = |v: f64| v.round() as i32;
        Self::new(px(a.x), px(a.y), px(a.w).max(1), px(a.h).max(1))
    }
}
