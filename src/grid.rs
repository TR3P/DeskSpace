//! The item grid of a Space: which cell the pointer is over, and how items make room for each other.
//! All in pixels, relative to the Space. Explorer uses the same icon size on every display, so the
//! cells don't follow the scale of the display that a Space is on.
use crate::geometry::{EDGE, HEADER_HEIGHT, MIN_HEIGHT, MIN_WIDTH};
use crate::layout::GridItem;
use crate::rect::Rect;

/// Between the cells and the edges of the Space, in device-independent pixels.
const PADDING: f64 = EDGE + 1.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Cell {
    pub col: i32,
    pub row: i32,
}

impl GridItem {
    pub fn cell(&self) -> Cell {
        Cell { col: self.col, row: self.row }
    }
}

/// Where the user points with the items they are dragging.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// An empty cell.
    Put(Cell),
    /// In front of the item at this place, counted in reading order. The others make room.
    Insert(i32),
}

/// What a drop would do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    /// The cells of the items that are already there, in the order they were given.
    pub others: Vec<Cell>,
    /// The cells of the dropped items.
    pub dropped: Vec<Cell>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    left: i32,
    top: i32,
    /// The size of a cell.
    size: (i32, i32),
    pub cols: i32,
    pub rows: i32,
}

impl Grid {
    /// The whole cells that fit into a Space of this size.
    pub fn new(w: i32, h: i32, scale: f64, size: (i32, i32)) -> Self {
        let px = |v: f64| (v * scale).ceil() as i32;
        let (left, top) = (px(PADDING), px(HEADER_HEIGHT));
        let size = (size.0.max(1), size.1.max(1));
        let fit = |space: i32, cell: i32| (space / cell).max(0);
        Grid { left, top, size, cols: fit(w - 2 * left, size.0), rows: fit(h - top - left, size.1) }
    }

    pub fn rect(&self, c: Cell) -> Rect {
        Rect::new(self.left + c.col * self.size.0, self.top + c.row * self.size.1, self.size.0, self.size.1)
    }

    /// Where the picture of an item goes, centered at the top of its cell like Explorer does it.
    pub fn icon(&self, c: Cell, icon: i32) -> (i32, i32) {
        let r = self.rect(c);
        (r.x + (r.w - icon) / 2, r.y + 2)
    }

    pub fn has(&self, c: Cell) -> bool {
        (0..self.cols).contains(&c.col) && (0..self.rows).contains(&c.row)
    }

    fn index(&self, c: Cell) -> i32 {
        c.row * self.cols + c.col
    }

    fn cell(&self, index: i32) -> Cell {
        Cell { col: index % self.cols, row: index / self.cols }
    }

    fn at(&self, x: i32, y: i32) -> Option<Cell> {
        let c = Cell { col: (x - self.left).div_euclid(self.size.0), row: (y - self.top).div_euclid(self.size.1) };
        self.has(c).then_some(c)
    }

    /// Where a drop of `count` items at a point would go. None means that this point takes no items,
    /// such as the middle of an occupied cell, or a grid without enough room.
    ///
    /// `taken` are the cells of the other items before any of them made room, and `last` is the
    /// target up to now.
    pub fn target(&self, taken: &[Cell], x: i32, y: i32, count: usize, last: Option<Target>) -> Option<Target> {
        let here = self.at(x, y)?;
        if taken.len() + count > (self.cols * self.rows) as usize {
            return None;
        }
        // The items have moved aside, so these cells look empty now. The first one stays the target,
        // and the others do too unless the pointer is between two other items.
        let freed = match last {
            Some(Target::Insert(_)) => self.plan(taken, last, count).dropped,
            _ => Vec::new(),
        };
        let kept = last.filter(|_| freed.contains(&here));
        if freed.first() == Some(&here) {
            return last;
        }
        let is_taken = |c: Cell| taken.contains(&c);
        if !is_taken(here) {
            return Some(Target::Put(here));
        }
        let r = self.rect(here);
        let side = self.size.0 / 5;
        let beside = |by: i32| Cell { col: here.col + by, ..here };
        if x < r.x + side && (here.col == 0 || is_taken(beside(-1))) {
            Some(Target::Insert(self.index(here)))
        // Next to the picture only, because the text below it is wider.
        } else if x >= r.right() - side && y < r.y + r.h / 2 && self.has(beside(1)) && is_taken(beside(1)) {
            Some(Target::Insert(self.index(here) + 1))
        } else {
            kept
        }
    }

    /// Gives every item its cell for a drop of `count` items. The grid must have room for them.
    pub fn plan(&self, taken: &[Cell], target: Option<Target>, count: usize) -> Plan {
        let mut plan = Plan { others: taken.to_vec(), dropped: Vec::new() };
        let Some(target) = target else { return plan };
        // Which item is in each cell. Dropped items are counted from the end of `taken`.
        let mut slots: Vec<Option<usize>> = vec![None; (self.cols * self.rows).max(0) as usize];
        for (i, &c) in taken.iter().enumerate().filter(|(_, c)| self.has(**c)) {
            slots[self.index(c) as usize] = Some(i);
        }
        let mut next = match target {
            Target::Put(c) => self.index(c),
            Target::Insert(before) => before,
        } as usize;
        for item in taken.len()..taken.len() + count {
            // The next empty cell, or else the closest one before it.
            let Some(empty) = (next..slots.len()).chain((0..next.min(slots.len())).rev()).find(|&i| slots[i].is_none()) else { break };
            let at = match target {
                Target::Put(_) => empty,
                Target::Insert(_) if empty >= next => {
                    slots[next..=empty].rotate_right(1);
                    next
                }
                Target::Insert(_) => {
                    slots[empty..next].rotate_left(1);
                    next - 1
                }
            };
            slots[at] = Some(item);
            next = at + 1;
        }
        plan.dropped = vec![Cell { col: 0, row: 0 }; count];
        for (i, item) in slots.into_iter().enumerate().filter_map(|(i, s)| Some((i, s?))) {
            let c = self.cell(i as i32);
            match item.checked_sub(taken.len()) {
                Some(n) => plan.dropped[n] = c,
                None => plan.others[item] = c,
            }
        }
        plan
    }

    /// Gives each icon an empty cell close to where it is. The points are the corners of the
    /// pictures. Icons that find no room get none.
    pub fn gather(&self, taken: &[Cell], icons: &[(i32, i32)], size: i32) -> Vec<Option<Cell>> {
        let mut pairs = Vec::new();
        for c in (0..self.cols * self.rows).map(|i| self.cell(i)).filter(|c| !taken.contains(c)) {
            let (x, y) = self.icon(c, size);
            pairs.extend(icons.iter().enumerate().map(|(i, p)| ((p.0 - x).pow(2) + (p.1 - y).pow(2), i, c)));
        }
        pairs.sort_by_key(|p| p.0);
        let mut out = vec![None; icons.len()];
        for (_, i, c) in pairs {
            if out[i].is_none() && !out.contains(&Some(c)) {
                out[i] = Some(c);
            }
        }
        out
    }
}

/// Where an item goes outside of Spaces: at `want` if there is room, or else in the closest place in
/// rows and columns from the corner of the work area. Without any room, it goes to `want` anyway.
pub fn free_spot(work: Rect, size: (i32, i32), taken: &[Rect], want: (i32, i32)) -> (i32, i32) {
    let rect = |p: (i32, i32)| Rect::new(p.0, p.1, size.0, size.1);
    let is_free = |p: (i32, i32)| {
        let r = rect(p);
        work.overlap_area(&r) == size.0 as i64 * size.1 as i64 && taken.iter().all(|t| t.overlap_area(&r) == 0)
    };
    if is_free(want) {
        return want;
    }
    let places = (0..work.w / size.0.max(1)).flat_map(|c| (0..work.h / size.1.max(1)).map(move |r| (c, r)));
    let places = places.map(|(c, r)| (work.x + c * size.0, work.y + r * size.1)).filter(|p| is_free(*p));
    places.min_by_key(|p| (p.0 - want.0).pow(2) + (p.1 - want.1).pow(2)).unwrap_or(want)
}

/// The items from one to another one, for a click with Shift. Each has the Space it is in, if any, and
/// its place on the screen. In the same Space they go in reading order, and else it is the rectangle
/// around both, like on the desktop of Windows.
pub fn between(items: &[(Option<isize>, Rect)], a: usize, b: usize) -> Vec<usize> {
    let ((space, first), (other, last)) = (items[a], items[b]);
    let middle = |r: &Rect| (r.x + r.w / 2, r.y + r.h / 2);
    let order = |r: &Rect| (r.y, r.x);
    let is_between = |(s, r): &(Option<isize>, Rect)| {
        if space.is_some() && space == other {
            let (from, to) = (order(&first).min(order(&last)), order(&first).max(order(&last)));
            return *s == space && (from..=to).contains(&order(r));
        }
        let ((x, y), p, q) = (middle(r), middle(&first), middle(&last));
        let inside = |v: i32, p: i32, q: i32, size: i32| (p.min(q) - size / 2..=p.max(q) + size / 2).contains(&v);
        inside(x, p.0, q.0, first.w) && inside(y, p.1, q.1, first.h)
    };
    (0..items.len()).filter(|&i| is_between(&items[i])).collect()
}

/// The closest place in rows and columns from the corner of the work area.
pub fn snap(work: Rect, size: (i32, i32), (x, y): (i32, i32)) -> (i32, i32) {
    let near = |v: i32, from: i32, room: i32, size: i32| {
        let last = (room / size.max(1) - 1).max(0);
        from + ((v - from) as f64 / size.max(1) as f64).round().clamp(0.0, last as f64) as i32 * size
    };
    (near(x, work.x, work.w, size.0), near(y, work.y, work.h, size.1))
}

/// The smallest size of a Space that keeps all these cells, in device-independent pixels.
pub fn min_size(cells: impl Iterator<Item = Cell>, size: (i32, i32), scale: f64) -> (f64, f64) {
    let (mut cols, mut rows) = (0, 0);
    for c in cells {
        (cols, rows) = (cols.max(c.col + 1), rows.max(c.row + 1));
    }
    let px = |v: f64| (v * scale).ceil() as i32;
    // One more pixel, because the bounds are rounded to whole pixels.
    let w = (2 * px(PADDING) + cols * size.0 + 1) as f64 / scale;
    let h = (px(HEADER_HEIGHT) + px(PADDING) + rows * size.1 + 1) as f64 / scale;
    (if cols > 0 { w.max(MIN_WIDTH) } else { MIN_WIDTH }, if rows > 0 { h.max(MIN_HEIGHT) } else { MIN_HEIGHT })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (i32, i32) = (76, 100);

    #[test]
    fn loose_items_find_a_free_place() {
        let work = Rect::new(-1000, 0, 1000, 500);
        let taken = [Rect::new(-1000, 0, 76, 100), Rect::new(-1000, 100, 76, 100)];
        assert_eq!(free_spot(work, SIZE, &taken, (-500, 33)), (-500, 33));
        assert_eq!(free_spot(work, SIZE, &taken, (-1000, 0)), (-924, 0));
        assert_eq!(free_spot(work, SIZE, &taken, (400, 90)), (-1000 + 12 * 76, 100));
        assert_eq!(free_spot(work, SIZE, &[work], (-900, 9)), (-900, 9));
        assert_eq!(snap(work, SIZE, (-930, 160)), (-924, 200));
        assert_eq!(snap(work, SIZE, (90, -60)), (-1000 + 12 * 76, 0));
    }

    #[test]
    fn a_range_goes_from_one_item_to_the_other() {
        let at = |space: Option<isize>, col: i32, row: i32| (space, Rect::new(col * 76, row * 100, 76, 100));
        // Two columns on the desktop, and a Space with three columns to the right of them.
        let mut items: Vec<_> = (0..2).flat_map(|c| (0..3).map(move |r| at(None, c, r))).collect();
        items.extend((0..2).flat_map(|r| (4..7).map(move |c| at(Some(1), c, r))));
        assert_eq!(between(&items, 1, 1), [1]);
        assert_eq!(between(&items, 0, 2), [0, 1, 2]);
        assert_eq!(between(&items, 4, 0), [0, 1, 3, 4]);
        // In reading order within the Space.
        assert_eq!(between(&items, 8, 9), [8, 9]);
        assert_eq!(between(&items, 10, 7), [7, 8, 9, 10]);
        // From the desktop into the Space.
        assert_eq!(between(&items, 4, 7), [3, 4, 6, 7, 9, 10]);
    }

    /// Three columns and two rows.
    fn grid() -> Grid {
        Grid::new(8 + 3 * 76 + 8, 34 + 2 * 100 + 8, 1.0, SIZE)
    }
    fn c(col: i32, row: i32) -> Cell {
        Cell { col, row }
    }
    /// A point in a cell, from 0 to 1 in both directions.
    fn point(g: &Grid, cell: Cell, x: f64, y: f64) -> (i32, i32) {
        let r = g.rect(cell);
        (r.x + (r.w as f64 * x) as i32, r.y + (r.h as f64 * y) as i32)
    }
    fn target(g: &Grid, taken: &[Cell], cell: Cell, x: f64) -> Option<Target> {
        let (x, y) = point(g, cell, x, 0.3);
        g.target(taken, x, y, 1, None)
    }

    #[test]
    fn fits_whole_cells() {
        let g = grid();
        assert_eq!((g.cols, g.rows), (3, 2));
        let less = Grid::new(8 + 3 * 76 + 7, 34 + 2 * 100 + 7, 1.0, SIZE);
        assert_eq!((less.cols, less.rows), (2, 1));
        let tiny = Grid::new(48, 40, 1.0, SIZE);
        assert_eq!((tiny.cols, tiny.rows, tiny.target(&[], 20, 38, 1, None)), (0, 0, None));
        assert_eq!(g.icon(c(1, 0), 48), (8 + 76 + 14, 36));
        assert_eq!((g.target(&[], 100, 20, 1, None), g.target(&[], 3, 100, 1, None)), (None, None));
    }

    #[test]
    fn any_empty_cell_can_be_picked() {
        let g = grid();
        let taken = [c(0, 0)];
        for cell in [c(1, 0), c(2, 0), c(0, 1), c(2, 1)] {
            for x in [0.0, 0.5, 0.99] {
                assert_eq!(target(&g, &taken, cell, x), Some(Target::Put(cell)));
            }
            assert_eq!(g.plan(&taken, Some(Target::Put(cell)), 1), Plan { others: taken.to_vec(), dropped: vec![cell] });
        }
        assert_eq!(target(&g, &taken, c(0, 0), 0.5), None);
    }

    #[test]
    fn several_items_fill_the_empty_cells_from_the_one_picked() {
        let g = grid();
        // A _ C / _ _ _
        let taken = [c(0, 0), c(2, 0)];
        let plan = g.plan(&taken, Some(Target::Put(c(1, 0))), 3);
        assert_eq!(plan, Plan { others: taken.to_vec(), dropped: vec![c(1, 0), c(0, 1), c(1, 1)] });
        // Past the end, the closest cells before it are used.
        assert_eq!(g.plan(&taken, Some(Target::Put(c(2, 1))), 3).dropped, [c(2, 1), c(1, 1), c(0, 1)]);
        let (x, y) = point(&g, c(1, 0), 0.5, 0.5);
        assert_eq!(g.target(&taken, x, y, 4, None), Some(Target::Put(c(1, 0))));
        assert_eq!(g.target(&taken, x, y, 5, None), None);
    }

    #[test]
    fn items_make_room_up_to_the_next_gap() {
        let g = grid();
        // A B C / _ E _
        let taken = [c(0, 0), c(1, 0), c(2, 0), c(1, 1)];
        let t = target(&g, &taken, c(1, 0), 0.05);
        assert_eq!(t, Some(Target::Insert(1)));
        assert_eq!(target(&g, &taken, c(0, 0), 0.95), t);
        assert_eq!(g.plan(&taken, t, 1), Plan { others: vec![c(0, 0), c(2, 0), c(0, 1), c(1, 1)], dropped: vec![c(1, 0)] });
        // Two items stay together, and use up both gaps.
        assert_eq!(g.plan(&taken, t, 2), Plan { others: vec![c(0, 0), c(0, 1), c(1, 1), c(2, 1)], dropped: vec![c(1, 0), c(2, 0)] });
        // Right of the last item in a row there is nothing to go in front of.
        assert_eq!(target(&g, &taken, c(2, 0), 0.95), None);
        // Next to an empty cell, that cell is the place to drop.
        assert_eq!(target(&g, &taken, c(1, 1), 0.05), None);
        assert_eq!(target(&g, &taken, c(0, 0), 0.05), Some(Target::Insert(0)));
    }

    #[test]
    fn items_move_back_when_there_is_no_gap_after_them() {
        let g = grid();
        // The first item was picked up from a full grid.
        let taken = [c(1, 0), c(2, 0), c(0, 1), c(1, 1), c(2, 1)];
        let t = target(&g, &taken, c(1, 1), 0.05);
        assert_eq!(t, Some(Target::Insert(4)));
        assert_eq!(g.plan(&taken, t, 1), Plan { others: vec![c(0, 0), c(1, 0), c(2, 0), c(1, 1), c(2, 1)], dropped: vec![c(0, 1)] });
    }

    #[test]
    fn a_full_grid_takes_nothing() {
        let g = grid();
        let all: Vec<_> = (0..6).map(|i| g.cell(i)).collect();
        for x in [0.02, 0.5, 0.98] {
            assert!(all.iter().all(|&cell| target(&g, &all, cell, x).is_none()));
        }
    }

    #[test]
    fn every_drop_gives_each_item_a_cell_of_its_own() {
        let g = grid();
        for (mask, count) in (0..64).flat_map(|m| (1..=6).map(move |n| (m, n))) {
            let taken: Vec<_> = (0..6).filter(|i| mask >> i & 1 == 1).map(|i| g.cell(i)).collect();
            for (i, x) in (0..6).flat_map(|i| [0.02, 0.5, 0.98].map(|x| (i, x))) {
                let (x, y) = point(&g, g.cell(i), x, 0.3);
                let t = g.target(&taken, x, y, count, None);
                let plan = g.plan(&taken, t, count);
                let all: Vec<_> = plan.others.iter().chain(&plan.dropped).collect();
                assert!(all.iter().all(|&&c| g.has(c)));
                assert_eq!(plan.dropped.len(), if t.is_some() { count } else { 0 });
                let unique: std::collections::HashSet<_> = all.iter().collect();
                assert_eq!(unique.len(), all.len(), "{mask} {count} {i} {t:?}");
                if let Some(Target::Insert(_)) = t {
                    // Dropped items stay together, and the others keep their order.
                    let at: Vec<_> = plan.dropped.iter().map(|&c| g.index(c)).collect();
                    assert!(at.windows(2).all(|w| w[1] == w[0] + 1));
                    assert!(plan.others.windows(2).all(|w| g.index(w[0]) < g.index(w[1])));
                }
            }
        }
    }

    #[test]
    fn the_target_holds_while_the_pointer_is_in_the_freed_cell() {
        let g = grid();
        let taken = [c(0, 0), c(1, 0)];
        let t = target(&g, &taken, c(1, 0), 0.05);
        let (x, y) = point(&g, c(1, 0), 0.5, 0.5);
        assert_eq!(g.target(&taken, x, y, 1, t), t);
        assert_eq!(g.target(&taken, x, y, 1, None), None);
        let (x, y) = point(&g, c(2, 0), 0.5, 0.5);
        assert_eq!(g.target(&taken, x, y, 1, t), Some(Target::Put(c(2, 0))));

        // Two items in front of both. The second cell holds too, but not between the others.
        let first = Some(Target::Insert(0));
        let (x, y) = point(&g, c(1, 0), 0.5, 0.5);
        assert_eq!(g.target(&taken, x, y, 2, first), first);
        let (x, y) = point(&g, c(1, 0), 0.05, 0.5);
        assert_eq!(g.target(&taken, x, y, 2, first), Some(Target::Insert(1)));
    }

    #[test]
    fn icons_inside_take_the_closest_cells() {
        let g = grid();
        let near = |cell: Cell, dx: i32, dy: i32| {
            let (x, y) = g.icon(cell, 48);
            (x + dx, y + dy)
        };
        // Two icons are closest to the same cell, and the nearer one gets it.
        let icons = [near(c(1, 0), 20, 0), near(c(1, 0), 5, -3), near(c(0, 1), -4, 30)];
        assert_eq!(g.gather(&[], &icons, 48), [Some(c(2, 0)), Some(c(1, 0)), Some(c(0, 1))]);
        assert_eq!(g.gather(&[c(1, 0)], &icons[1..2], 48), [Some(c(2, 0))]);
        let many = [near(c(1, 0), 0, 0); 8];
        assert_eq!(g.gather(&[], &many, 48).iter().flatten().count(), 6);
    }

    #[test]
    fn the_smallest_size_keeps_every_item() {
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0] {
            let (w, h) = min_size([c(2, 0), c(0, 1)].into_iter(), SIZE, scale);
            let g = Grid::new((w * scale).round() as i32, (h * scale).round() as i32, scale, SIZE);
            assert_eq!((g.cols, g.rows), (3, 2), "{scale}");
        }
        assert_eq!(min_size([].into_iter(), SIZE, 1.0), (MIN_WIDTH, MIN_HEIGHT));
    }
}
