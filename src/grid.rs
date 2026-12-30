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

/// What a drop would do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// Fills an empty cell.
    Put(Cell),
    /// Goes in front of the item at the place `before`, counted in reading order. The others make
    /// room, and it lands in `cell`.
    Insert { before: i32, cell: Cell },
}

impl Target {
    /// The cell that the dropped item gets.
    pub fn cell(self) -> Cell {
        match self {
            Target::Put(cell) | Target::Insert { cell, .. } => cell,
        }
    }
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

    /// Where a drop at a point would go. None means that this point takes no item, such as the
    /// middle of an occupied cell, which Windows handles, or a grid without an empty cell.
    ///
    /// `taken` are the cells of the other items before any of them made room, and `last` is the
    /// target up to now.
    pub fn target(&self, taken: &[Cell], x: i32, y: i32, last: Option<Target>) -> Option<Target> {
        let here = self.at(x, y)?;
        // The items have moved aside, so this cell looks empty now and stays the target.
        if let Some(Target::Insert { cell, .. }) = last {
            if cell == here {
                return last;
            }
        }
        let is_taken = |c: Cell| taken.contains(&c);
        if !is_taken(here) {
            return Some(Target::Put(here));
        }
        let r = self.rect(here);
        let side = self.size.0 / 5;
        let beside = |by: i32| Cell { col: here.col + by, ..here };
        let before = if x < r.x + side && (here.col == 0 || is_taken(beside(-1))) {
            self.index(here)
        // Next to the picture only. The text below it is wider, and Windows would take the drop.
        } else if x >= r.right() - side && y < r.y + r.h / 2 && self.has(beside(1)) && is_taken(beside(1)) {
            self.index(here) + 1
        } else {
            return None;
        };
        let cell = self.room(taken, before)?.0;
        Some(Target::Insert { before, cell: self.cell(cell) })
    }

    /// Finds the empty cell closest after a place, or else before it. Returns the place that gets
    /// free, and the empty cell that is used up for it.
    fn room(&self, taken: &[Cell], before: i32) -> Option<(i32, i32)> {
        let empty = |&i: &i32| !taken.contains(&self.cell(i));
        let after = (before..self.cols * self.rows).find(empty).map(|e| (before, e));
        after.or_else(|| (0..before).rev().find(empty).map(|e| (before - 1, e)))
    }

    /// Where an item goes while others make room for a drop.
    pub fn shifted(&self, taken: &[Cell], target: Option<Target>, item: Cell) -> Cell {
        let Some(Target::Insert { before, .. }) = target else { return item };
        let Some((free, empty)) = self.room(taken, before) else { return item };
        let i = self.index(item);
        if i >= free && i < empty {
            self.cell(i + 1)
        } else if i <= free && i > empty {
            self.cell(i - 1)
        } else {
            item
        }
    }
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
        g.target(taken, x, y, None)
    }

    #[test]
    fn fits_whole_cells() {
        let g = grid();
        assert_eq!((g.cols, g.rows), (3, 2));
        let less = Grid::new(8 + 3 * 76 + 7, 34 + 2 * 100 + 7, 1.0, SIZE);
        assert_eq!((less.cols, less.rows), (2, 1));
        let tiny = Grid::new(48, 40, 1.0, SIZE);
        assert_eq!((tiny.cols, tiny.rows, tiny.target(&[], 20, 38, None)), (0, 0, None));
        assert_eq!(g.icon(c(1, 0), 48), (8 + 76 + 14, 36));
        assert_eq!((g.target(&[], 100, 20, None), g.target(&[], 3, 100, None)), (None, None));
    }

    #[test]
    fn any_empty_cell_can_be_picked() {
        let g = grid();
        let taken = [c(0, 0)];
        for cell in [c(1, 0), c(2, 0), c(0, 1), c(2, 1)] {
            for x in [0.0, 0.5, 0.99] {
                assert_eq!(target(&g, &taken, cell, x), Some(Target::Put(cell)));
            }
        }
        // Windows handles a drop on an item.
        assert_eq!(target(&g, &taken, c(0, 0), 0.5), None);
    }

    #[test]
    fn items_make_room_up_to_the_next_gap() {
        let g = grid();
        // A B C / _ E _
        let taken = [c(0, 0), c(1, 0), c(2, 0), c(1, 1)];
        let t = target(&g, &taken, c(1, 0), 0.05);
        assert_eq!(t, Some(Target::Insert { before: 1, cell: c(1, 0) }));
        assert_eq!(target(&g, &taken, c(0, 0), 0.95), t);
        let after = taken.map(|i| g.shifted(&taken, t, i));
        assert_eq!(after, [c(0, 0), c(2, 0), c(0, 1), c(1, 1)]);
        // Right of the last item in a row there is nothing to go in front of.
        assert_eq!(target(&g, &taken, c(2, 0), 0.95), None);
        // Next to an empty cell, that cell is the place to drop.
        assert_eq!(target(&g, &taken, c(1, 1), 0.05), None);
        assert_eq!(target(&g, &taken, c(0, 0), 0.05).unwrap().cell(), c(0, 0));
    }

    #[test]
    fn items_move_back_when_there_is_no_gap_after_them() {
        let g = grid();
        // The first item was picked up from a full grid.
        let taken = [c(1, 0), c(2, 0), c(0, 1), c(1, 1), c(2, 1)];
        let t = target(&g, &taken, c(1, 1), 0.05);
        assert_eq!(t, Some(Target::Insert { before: 4, cell: c(0, 1) }));
        let after = taken.map(|i| g.shifted(&taken, t, i));
        assert_eq!(after, [c(0, 0), c(1, 0), c(2, 0), c(1, 1), c(2, 1)]);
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
    fn every_insertion_leaves_the_target_free_and_nothing_doubled() {
        let g = grid();
        for mask in 0..63 {
            let taken: Vec<_> = (0..6).filter(|i| mask >> i & 1 == 1).map(|i| g.cell(i)).collect();
            for (i, x) in (0..6).flat_map(|i| [0.02, 0.5, 0.98].map(|x| (i, x))) {
                let t = target(&g, &taken, g.cell(i), x);
                let mut all: Vec<_> = taken.iter().map(|&c| g.shifted(&taken, t, c)).collect();
                all.extend(t.map(Target::cell));
                assert!(all.iter().all(|&c| g.has(c)));
                let unique: std::collections::HashSet<_> = all.iter().collect();
                assert_eq!(unique.len(), all.len(), "{mask} {i} {x} {t:?}");
            }
        }
    }

    #[test]
    fn the_target_holds_while_the_pointer_is_in_the_freed_cell() {
        let g = grid();
        let taken = [c(0, 0), c(1, 0)];
        let t = target(&g, &taken, c(1, 0), 0.05);
        let (x, y) = point(&g, c(1, 0), 0.5, 0.5);
        assert_eq!(g.target(&taken, x, y, t), t);
        assert_eq!(g.target(&taken, x, y, None), None);
        let (x, y) = point(&g, c(2, 0), 0.5, 0.5);
        assert_eq!(g.target(&taken, x, y, t), Some(Target::Put(c(2, 0))));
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
