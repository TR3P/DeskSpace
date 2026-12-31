//! Where the items of a Space go: one after the other in rows as wide as the Space, or in a list with
//! one below the other. What doesn't fit is reached by scrolling. All in pixels, relative to the
//! Space. Explorer uses the same icon size on every display, so the icons don't follow the scale of
//! the display that a Space is on.
use crate::geometry::{Header, EDGE};
use crate::layout::IconSize;
use crate::rect::Rect;

/// Between the items and the edges of the Space, in device-independent pixels.
const PADDING: f64 = EDGE + 1.0;
/// Between the header and the items.
const TOP: f64 = 4.0;
/// The width of the scrollbar with the space around it, and of its thumb.
const BAR: f64 = 10.0;
const THUMB: f64 = 5.0;

/// The size of an icon in a list, in pixels.
pub fn small_icon(size: Option<IconSize>, scale: f64) -> i32 {
    let dip = match size {
        Some(IconSize::Small) => 16.0,
        None => 20.0,
        Some(IconSize::Medium) => 32.0,
        Some(IconSize::Large) => 48.0,
    };
    (dip * scale).round() as i32
}

/// The height of a row in a list, in pixels.
pub fn list_row(size: Option<IconSize>, scale: f64) -> i32 {
    small_icon(size, scale) + (10.0 * scale).round() as i32
}

/// Where dragged items go in a Space.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// After all others.
    End,
    /// In front of the item at this place, or at the end. The others make room.
    At(usize),
}

impl Target {
    /// How many of `count` items come before.
    pub fn before(self, count: usize) -> usize {
        match self {
            Target::End => count,
            Target::At(i) => i.min(count),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flow {
    /// The part of the Space where items show.
    pub area: Rect,
    /// The size of one item.
    cell: (i32, i32),
    cols: usize,
    count: usize,
    pub list: bool,
    pub scroll: i32,
    /// The width of the scrollbar, or 0 without one.
    bar: i32,
    thumb: i32,
}

impl Flow {
    /// Lays out `count` items in a Space of this size. `cell` is the size of an icon with its name, or of a
    /// row in a list, which is always as wide as the Space.
    pub fn new(size: (i32, i32), scale: f64, cell: (i32, i32), list: bool, count: usize, scroll: i32) -> Self {
        Self::below(&Header::SPACE, size, scale, cell, list, count, scroll)
    }

    /// The same below another header.
    pub fn below(header: &Header, (w, h): (i32, i32), scale: f64, cell: (i32, i32), list: bool, count: usize, scroll: i32) -> Self {
        let px = |v: f64| (v * scale).ceil() as i32;
        let (left, top) = (px(PADDING), px(header.height + TOP));
        let area = Rect::new(left, top, (w - 2 * left).max(1), (h - top - left).max(1));
        let with = |bar: i32| {
            let area = Rect { w: (area.w - bar).max(1), ..area };
            let cell = if list { (area.w, cell.1.max(1)) } else { (cell.0.max(1), cell.1.max(1)) };
            let cols = if list { 1 } else { (area.w / cell.0).max(1) as usize };
            Flow { area, cell, cols, count, list, scroll: 0, bar, thumb: px(THUMB) }
        };
        let mut flow = with(0);
        if flow.height() > area.h {
            flow = with(px(BAR));
        }
        flow.scroll = scroll.clamp(0, flow.max_scroll());
        flow
    }

    /// The size of a Space that shows this many items without scrolling, and is a little wider than high.
    pub fn size_for(count: usize, scale: f64, cell: (i32, i32)) -> (i32, i32) {
        let px = |v: f64| (v * scale).ceil() as i32;
        let cols = (1..).find(|c| c * c >= count).unwrap_or(1).max(3);
        let rows = count.div_ceil(cols).max(1);
        (cols as i32 * cell.0 + 2 * px(PADDING) + 2, rows as i32 * cell.1 + px(Header::SPACE.height + TOP) + px(PADDING) + 2)
    }

    /// The height of all rows.
    fn height(&self) -> i32 {
        self.count.div_ceil(self.cols) as i32 * self.cell.1
    }

    pub fn max_scroll(&self) -> i32 {
        (self.height() - self.area.h).max(0)
    }

    /// Where an item is, also if it is scrolled away.
    pub fn rect(&self, i: usize) -> Rect {
        let (col, row) = ((i % self.cols) as i32, (i / self.cols) as i32);
        Rect::new(self.area.x + col * self.cell.0, self.area.y + row * self.cell.1 - self.scroll, self.cell.0, self.cell.1)
    }

    /// The part of an item that shows.
    pub fn shown(&self, i: usize) -> Option<Rect> {
        let (r, a) = (self.rect(i), self.area);
        let (x, y) = (r.x.max(a.x), r.y.max(a.y));
        let out = Rect::new(x, y, r.right().min(a.right()) - x, r.bottom().min(a.bottom()) - y);
        (out.w > 0 && out.h > 0).then_some(out)
    }

    /// The item at a point.
    pub fn at(&self, x: i32, y: i32) -> Option<usize> {
        let i = self.place(x, y).filter(|_| self.area.contains(x, y))?;
        (i < self.count).then_some(i)
    }

    /// The place at a point, which can be after the last item. None beside the columns.
    fn place(&self, x: i32, y: i32) -> Option<usize> {
        let col = usize::try_from((x - self.area.x).div_euclid(self.cell.0)).ok().filter(|c| *c < self.cols)?;
        let row = usize::try_from((y - self.area.y + self.scroll).div_euclid(self.cell.1)).ok()?;
        Some(row * self.cols + col)
    }

    /// How far to scroll so that all of an item shows.
    pub fn reveal(&self, i: usize) -> i32 {
        let (r, a) = (self.rect(i), self.area);
        let to = if r.y < a.y || r.h > a.h { r.y - a.y } else { (r.bottom() - a.bottom()).max(0) };
        (self.scroll + to).clamp(0, self.max_scroll())
    }

    /// Where `dragged` of the items go that come from this Space, with the pointer at a point. `last` is
    /// the target up to now, and `on_side` tells that the item there is only passed at its sides, because
    /// something can be dropped into it. The layout has room for all items. None if the pointer is on such an item.
    pub fn reorder(&self, x: i32, y: i32, dragged: usize, last: Target, on_side: impl Fn(usize) -> bool) -> Option<Target> {
        let others = self.count - dragged.min(self.count);
        let gap = last.before(others);
        let y = y.clamp(self.area.y, self.area.bottom() - 1);
        let x = x.clamp(self.area.x, self.area.x + self.cols as i32 * self.cell.0 - 1);
        let Some(place) = self.place(x, y) else { return Some(last) };
        if (gap..gap + dragged).contains(&place) {
            return Some(last);
        }
        if place >= self.count {
            return Some(Target::At(others));
        }
        let other = if place < gap { place } else { place - dragged };
        if on_side(other) {
            let r = self.rect(place);
            let (at, size) = if self.list { (y - r.y, r.h) } else { (x - r.x, r.w) };
            return if at < size / 5 {
                Some(Target::At(other))
            } else if at >= size - size / 5 {
                Some(Target::At(other + 1))
            } else {
                None
            };
        }
        Some(Target::At(if place < gap { other } else { other + 1 }))
    }

    /// The place of each of the other items while `dragged` ones have a gap.
    pub fn with_gap(i: usize, gap: usize, dragged: usize) -> usize {
        if i < gap { i } else { i + dragged }
    }

    /// The scrollbar: all of it, and its thumb.
    pub fn bar(&self) -> Option<(Rect, Rect)> {
        let all = Rect::new(self.area.right(), self.area.y, self.bar, self.area.h);
        let room = self.max_scroll();
        if self.bar == 0 || room == 0 {
            return None;
        }
        let h = (all.h as i64 * all.h as i64 / self.height() as i64).max(4 * self.thumb as i64).min(all.h as i64) as i32;
        let y = all.y + ((all.h - h) as i64 * self.scroll as i64 / room as i64) as i32;
        Some((all, Rect::new(all.right() - self.thumb, y, self.thumb, h)))
    }

    /// How far to scroll for a thumb that was dragged this far down.
    pub fn drag_bar(&self, from: i32, by: i32) -> i32 {
        let Some((all, thumb)) = self.bar() else { return 0 };
        let way = (all.h - thumb.h).max(1) as i64;
        (from as i64 + by as i64 * self.max_scroll() as i64 / way).clamp(0, self.max_scroll() as i64) as i32
    }

    /// How far one notch of the wheel goes.
    pub fn notch(&self) -> i32 {
        let step = if self.list { 3 * self.cell.1 } else { self.cell.1 };
        step.min(self.area.h).max(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CELL: (i32, i32) = (76, 100);

    /// Room for three columns and two rows.
    fn flow(count: usize) -> Flow {
        Flow::new((8 + 3 * 76 + 20, 36 + 200 + 8), 1.0, CELL, false, count, 0)
    }

    #[test]
    fn a_new_space_shows_all_of_its_items() {
        for count in 1..40 {
            for scale in [1.0, 1.25, 1.5, 2.0] {
                let flow = Flow::new(Flow::size_for(count, scale, (78, 98)), scale, (78, 98), false, count, 0);
                assert!(flow.bar().is_none() && flow.shown(count - 1) == Some(flow.rect(count - 1)));
            }
        }
    }

    #[test]
    fn items_wrap_to_the_width() {
        let f = flow(6);
        assert_eq!((f.rect(0), f.rect(4)), (Rect::new(8, 36, 76, 100), Rect::new(84, 136, 76, 100)));
        assert_eq!((f.bar(), f.max_scroll()), (None, 0));
        assert_eq!([(20, 50), (100, 150), (240, 50), (20, 10)].map(|(x, y)| f.at(x, y)), [Some(0), Some(4), None, None]);
        assert_eq!(flow(4).at(100, 150), None);
        // Narrower than one item still has a column.
        let narrow = Flow::new((48, 40), 1.0, CELL, false, 3, 0);
        assert_eq!((narrow.rect(1).y, narrow.rect(0).x), (136, 8));
    }

    #[test]
    fn what_does_not_fit_is_scrolled_to() {
        let mut f = flow(10);
        assert_eq!(f.max_scroll(), 200);
        let (all, thumb) = f.bar().unwrap();
        assert_eq!((all, thumb), (Rect::new(238, 36, 10, 200), Rect::new(243, 36, 5, 100)));
        assert_eq!((f.shown(6), f.shown(5).is_some()), (None, true));
        assert_eq!((f.reveal(9), f.reveal(6), f.reveal(0)), (200, 100, 0));
        assert_eq!((f.drag_bar(0, 50), f.drag_bar(0, 500), f.drag_bar(40, -50)), (100, 200, 0));
        f.scroll = 150;
        assert_eq!((f.shown(3), f.at(20, 50)), (Some(Rect::new(8, 36, 76, 50)), Some(3)));
        assert_eq!((f.reveal(3), f.reveal(9), f.notch()), (100, 200, 100));
        // Never further than the end, such as after an item left.
        assert_eq!(Flow::new((300, 244), 1.0, CELL, false, 7, 900).scroll, 100);
    }

    #[test]
    fn a_list_has_one_item_in_each_row() {
        let f = Flow::new((300, 191), 1.5, (0, list_row(None, 1.5)), true, 4, 0);
        assert_eq!((f.rect(1), f.max_scroll()), (Rect::new(12, 54 + 45, 261, 45), 55));
        assert_eq!((f.at(200, 54 + 50), small_icon(None, 1.5)), (Some(1), 30));
        let rows = [Some(IconSize::Small), None, Some(IconSize::Medium), Some(IconSize::Large)].map(|s| list_row(s, 1.0));
        assert_eq!(rows, [26, 30, 42, 58]);
    }

    #[test]
    fn dragging_changes_the_order() {
        // Six items, of which the second is dragged. The others are 0 to 4.
        let f = flow(6);
        let go = |place: usize, last| {
            let r = f.rect(place);
            f.reorder(r.x + 38, r.y + 50, 1, last, |_| false)
        };
        let at = |i| Some(Target::At(i));
        assert_eq!(go(1, Target::At(1)), at(1));
        for (place, last) in (0..6).flat_map(|p| (0..6).map(move |l| (p, l))) {
            // The gap is where the pointer is, whatever came before.
            assert_eq!(go(place, Target::At(last)), at(place));
        }
        // After the last one, and beside the columns.
        assert_eq!(flow(4).reorder(200, 200, 1, Target::At(0), |_| false), at(3));
        assert_eq!(f.reorder(0, 60, 1, Target::At(3), |_| false), at(0));
        // Two items stay together.
        assert_eq!(f.reorder(f.rect(5).x + 9, f.rect(5).y + 9, 2, Target::At(0), |_| false), at(4));
        assert_eq!((Flow::with_gap(1, 2, 2), Flow::with_gap(2, 2, 2)), (1, 4));
    }

    #[test]
    fn a_folder_can_be_dropped_on_and_passed() {
        let f = flow(3);
        let r = f.rect(1);
        let go = |x: i32| f.reorder(r.x + x, r.y + 50, 1, Target::At(0), |_| true);
        assert_eq!([go(5), go(38), go(72)], [Some(Target::At(0)), None, Some(Target::At(1))]);
    }
}
