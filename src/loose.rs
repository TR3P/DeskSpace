//! Places of desktop items outside of Spaces, and which items a range or an arrow key reaches.
use crate::rect::Rect;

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

/// The place for something of this size that is closest to `want`, next to what is there already. None if
/// there is no room.
pub fn free_place(work: Rect, (w, h): (i32, i32), taken: &[Rect], want: (i32, i32)) -> Option<(i32, i32)> {
    const GAP: i32 = 8;
    let xs = taken.iter().flat_map(|t| [t.right() + GAP, t.x - w - GAP]).chain([want.0, work.x, work.right() - w]);
    let ys = taken.iter().flat_map(|t| [t.bottom() + GAP, t.y - h - GAP]).chain([want.1, work.y, work.bottom() - h]);
    let sorted = |all: Vec<i32>, from: i32, to: i32| {
        let mut all: Vec<_> = all.into_iter().filter(|v| (from..=to).contains(v)).collect();
        all.sort();
        all.dedup();
        all
    };
    let (xs, ys) = (sorted(xs.collect(), work.x, work.right() - w), sorted(ys.collect(), work.y, work.bottom() - h));
    let places = xs.iter().flat_map(|x| ys.iter().map(move |y| (*x, *y)));
    let free = places.filter(|p| taken.iter().all(|t| t.overlap_area(&Rect::new(p.0, p.1, w, h)) == 0));
    free.min_by_key(|p| (p.0 - want.0).pow(2) + (p.1 - want.1).pow(2))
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

/// The next item in a direction, for the arrow keys. One straight ahead comes before one to the side.
pub fn beside(items: &[Rect], from: usize, x: i32, y: i32) -> Option<usize> {
    let at = items[from];
    let way = |i: &usize| {
        let (dx, dy) = ((items[*i].x - at.x) as i64, (items[*i].y - at.y) as i64);
        let (ahead, aside) = (dx * x as i64 + dy * y as i64, dx * y as i64 + dy * x as i64);
        (ahead, aside.abs())
    };
    let ahead = (0..items.len()).filter(|i| way(i).0 > 0 && way(i).1 <= 2 * way(i).0);
    ahead.min_by_key(|i| way(i).0 + 3 * way(i).1)
}

/// The closest place in rows and columns from the corner of the work area.
pub fn snap(work: Rect, size: (i32, i32), (x, y): (i32, i32)) -> (i32, i32) {
    let near = |v: i32, from: i32, room: i32, size: i32| {
        let last = (room / size.max(1) - 1).max(0);
        from + ((v - from) as f64 / size.max(1) as f64).round().clamp(0.0, last as f64) as i32 * size
    };
    (near(x, work.x, work.w, size.0), near(y, work.y, work.h, size.1))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (i32, i32) = (76, 100);

    #[test]
    fn finds_a_place_next_to_others() {
        let work = Rect::new(0, 0, 1000, 700);
        let place = |taken: &[Rect], want| free_place(work, (300, 200), taken, want);
        assert_eq!(place(&[], (50, 60)), Some((50, 60)));
        // Not beside the display.
        assert_eq!(place(&[], (900, 650)), Some((700, 500)));
        assert_eq!(place(&[Rect::new(0, 0, 100, 700)], (50, 60)), Some((108, 60)));
        assert_eq!(place(&[Rect::new(0, 0, 720, 700)], (50, 60)), None);
        assert_eq!(free_place(work, (1200, 200), &[], (0, 0)), None);
    }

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

    #[test]
    fn arrow_keys_go_to_the_next_item() {
        // A B _ / C _ D, and E a little lower than D.
        let at = |x, y| Rect::new(x, y, 76, 100);
        let items = [at(0, 0), at(76, 0), at(0, 100), at(152, 100), at(400, 130)];
        let go = |i, x, y| beside(&items, i, x, y);
        assert_eq!([go(0, 1, 0), go(0, 0, 1), go(0, -1, 0), go(0, 0, -1)], [Some(1), Some(2), None, None]);
        assert_eq!([go(1, 1, 0), go(2, 1, 0), go(3, 1, 0), go(4, -1, 0)], [Some(3), Some(3), Some(4), Some(3)]);
        assert_eq!([go(3, 0, -1), go(3, -1, 0), go(2, 0, 1)], [Some(1), Some(2), None]);
    }
}
