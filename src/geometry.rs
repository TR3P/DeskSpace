//! Moving, resizing, snapping and placing Spaces, in device-independent pixels.
use crate::layout::{Area, Layout, MonitorReturn};

pub const EDGE: f64 = 7.0;
pub const CORNER: f64 = 13.0;
pub const MIN_WIDTH: f64 = 48.0;
pub const MIN_HEIGHT: f64 = 40.0;
/// How close an edge must come before it snaps.
pub const SNAP_DISTANCE: f64 = 8.0;
/// Only Spaces this close supply something to snap to. Overlap checks use all of them.
pub const SNAP_REACH: f64 = 128.0;

/// A button on the header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Search,
    /// Changes between icons and a list.
    View,
    Edit,
    Delete,
}

/// The part of a Space with its name and buttons.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Header {
    pub height: f64,
    /// The size of the name.
    pub text: f64,
    /// The size of a button.
    pub button: f64,
    pub buttons: &'static [Button],
}

impl Header {
    pub const OVERLAY: Header = Header { height: 34.0, text: 14.0, button: 24.0, buttons: &[Button::Edit, Button::Delete] };
    pub const CONTAINERS: Header =
        Header { height: 42.0, text: 16.0, button: 30.0, buttons: &[Button::Search, Button::View, Button::Edit, Button::Delete] };
}

/// Which part of a Space a point is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    /// The interior, which belongs to the desktop.
    Inside,
    Header,
    Button(Button),
    /// An edge or corner. -1 is left or top, 1 is right or bottom.
    Resize(i32, i32),
}

/// The clickable parts of a Space. Later ones win where they overlap.
pub fn zones(header: &Header, width: f64, height: f64) -> Vec<(Area, Zone)> {
    let (w, h) = (width.max(0.0), height.max(0.0));
    let (ew, eh) = (EDGE.min(w / 2.0), EDGE.min(h / 2.0));
    let (cw, ch) = (CORNER.min(w / 2.0), CORNER.min(h / 2.0));
    let mut out = vec![
        (Area::new(0.0, 0.0, w, header.height.min(h)), Zone::Header),
        (Area::new(0.0, 0.0, w, eh), Zone::Resize(0, -1)),
        (Area::new(0.0, h - eh, w, eh), Zone::Resize(0, 1)),
        (Area::new(0.0, 0.0, ew, h), Zone::Resize(-1, 0)),
        (Area::new(w - ew, 0.0, ew, h), Zone::Resize(1, 0)),
    ];
    for sx in [-1, 1] {
        for sy in [-1, 1] {
            let (x, y) = (if sx < 0 { 0.0 } else { w - cw }, if sy < 0 { 0.0 } else { h - ch });
            out.push((Area::new(x, y, cw, ch), Zone::Resize(sx, sy)));
        }
    }
    out.extend(button_areas(header, w, h).into_iter().map(|(b, a)| (a, Zone::Button(b))));
    out
}

/// Where the buttons go. They are the only way to edit or delete a Space, so every Space that can be
/// made has room for them. On a narrow one they are smaller, and take the place of the name.
pub fn button_areas(header: &Header, width: f64, height: f64) -> Vec<(Button, Area)> {
    const GAP: f64 = 4.0;
    if width < MIN_WIDTH || height < MIN_HEIGHT.min(header.height) {
        return Vec::new();
    }
    let count = header.buttons.len() as f64;
    let gap = if width < 100.0 && count > 2.0 { 1.0 } else { GAP };
    let size = ((width - (count - 1.0) * gap - 6.0) / count).min(header.button);
    let all = count * size + (count - 1.0) * gap;
    let (x, y) = (width - ((width - all) / 2.0).min(9.0) - all, (header.height - size) / 2.0);
    let areas = (0..).map(|i| Area::new(x + i as f64 * (size + gap), y, size, size));
    header.buttons.iter().copied().zip(areas).collect()
}

pub fn zone_at(header: &Header, width: f64, height: f64, x: f64, y: f64) -> Zone {
    zones(header, width, height).iter().rev().find(|(a, _)| a.contains(x, y)).map_or(Zone::Inside, |z| z.1)
}

/// Where the name goes, relative to the Space.
pub fn title_area(header: &Header, width: f64, height: f64) -> Area {
    let inset = 12f64.min(width / 5.0);
    Area::new(inset, 0.0, (width - 2.0 * inset).max(0.0), header.height.min(height))
}

/// Sums of fractions are not exact, so a Space right next to an item can be a hair inside it.
const HAIR: f64 = 0.01;

fn beside(a: &Area, b: &Area) -> bool {
    a.y < b.bottom() - HAIR && a.bottom() > b.y + HAIR
}

fn above(a: &Area, b: &Area) -> bool {
    a.x < b.right() - HAIR && a.right() > b.x + HAIR
}

fn covers(a: &Area, b: &Area) -> bool {
    beside(a, b) && above(a, b)
}

/// How far a Space gets on its way to another place, when these areas stop it. It slides along them, so
/// it can be steered around.
pub fn stop_at(from: Area, to: Area, obstacles: &[Area]) -> Area {
    // One that is already in the way can't stop it.
    let obstacles: Vec<_> = obstacles.iter().filter(|o| !covers(&from, o)).collect();
    let across = |at: Area| {
        let mut x = to.x;
        for o in obstacles.iter().filter(|o| beside(&at, o)) {
            if o.x >= at.right() - HAIR {
                x = x.min(o.x - at.w);
            } else if o.right() <= at.x + HAIR {
                x = x.max(o.right());
            }
        }
        Area { x, ..at }
    };
    let down = |at: Area| {
        let mut y = to.y;
        for o in obstacles.iter().filter(|o| above(&at, o)) {
            if o.y >= at.bottom() - HAIR {
                y = y.min(o.y - at.h);
            } else if o.bottom() <= at.y + HAIR {
                y = y.max(o.bottom());
            }
        }
        Area { y, ..at }
    };
    let far = |a: &Area| (a.x - to.x).abs() + (a.y - to.y).abs();
    let (a, b) = (down(across(from)), across(down(from)));
    // Into the open corner behind an obstacle, once more in the first direction.
    let (a, b) = (across(a), down(b));
    if far(&a) <= far(&b) { a } else { b }
}

/// A loose item that a Space can push while it is resized.
#[derive(Clone, Debug, PartialEq)]
pub struct Loose {
    /// Where it was before.
    pub from: Area,
    pub at: Area,
    /// Which way it is pushed, so that it doesn't change sides on the way.
    way: Option<(i32, i32)>,
}

impl Loose {
    pub fn new(from: Area) -> Self {
        Self { from, at: from, way: None }
    }
}

/// Resizes a Space and pushes the loose items in its way along with its edges. `sx` and `sy` say which
/// edges move. Items start from where they were before the drag, so they come back with the edge. The
/// edge stops when an item has no room left before another item, a wall or the end of `within`.
/// Returns None, and changes nothing, if two items would end up on top of each other.
pub fn push(from: Area, to: Area, (sx, sy): (i32, i32), items: &mut [Loose], walls: &[Area], within: Area) -> Option<Area> {
    // Rounding can leave a Space a little over the edge of an item.
    const NEAR: f64 = 6.0;
    // How far an item has to go, and how far it can.
    let need = |to: &Area, o: &Area, way: (i32, i32)| match way {
        (1, _) => to.right() - o.x,
        (-1, _) => o.right() - to.x,
        (_, 1) => to.bottom() - o.y,
        _ => o.bottom() - to.y,
    };
    let room = |i: usize, way: (i32, i32)| {
        let o = &items[i].from;
        let others = items.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, l)| &l.from).chain(walls);
        let gap = |w: &Area| match way {
            (1, _) => w.x - o.right(),
            (-1, _) => o.x - w.right(),
            (_, 1) => w.y - o.bottom(),
            _ => o.y - w.bottom(),
        };
        let edge = match way {
            (1, _) => within.right() - o.right(),
            (-1, _) => o.x - within.x,
            (_, 1) => within.bottom() - o.bottom(),
            _ => o.y - within.y,
        };
        let in_line = |w: &&Area| if way.0 != 0 { beside(o, w) } else { above(o, w) };
        others.filter(in_line).map(gap).filter(|g| *g > -NEAR).fold(edge, f64::min).max(0.0)
    };
    let mut ways = vec![None; items.len()];
    let (mut left, mut top, mut right, mut bottom) = (to.x, to.y, to.right(), to.bottom());
    for (i, l) in items.iter().enumerate().filter(|(_, l)| covers(&to, &l.from)) {
        let o = &l.from;
        let open = [
            ((1, 0), sx > 0 && o.x >= from.right() - NEAR),
            ((-1, 0), sx < 0 && o.right() <= from.x + NEAR),
            ((0, 1), sy > 0 && o.y >= from.bottom() - NEAR),
            ((0, -1), sy < 0 && o.bottom() <= from.y + NEAR),
        ];
        let open = open.into_iter().filter(|w| w.1).map(|w| (w.0, need(&to, o, w.0), room(i, w.0)));
        // The way it already goes, or else the shortest one with room.
        let cost = |w: &((i32, i32), f64, f64)| (l.way != Some(w.0), w.1 > w.2, w.1);
        let Some((way, _, room)) = open.min_by(|a, b| cost(a).partial_cmp(&cost(b)).unwrap()) else { continue };
        ways[i] = Some(way);
        match way {
            (1, _) => right = right.min((o.x + room).max(from.right())),
            (-1, _) => left = left.max((o.right() - room).min(from.x)),
            (_, 1) => bottom = bottom.min((o.y + room).max(from.bottom())),
            _ => top = top.max((o.bottom() - room).min(from.y)),
        }
    }
    let to = Area::new(left, top, right - left, bottom - top);
    let mut next = Vec::with_capacity(items.len());
    for (l, way) in items.iter().zip(ways) {
        let way = way.filter(|_| covers(&to, &l.from));
        let by = way.map_or(0.0, |w| need(&to, &l.from, w));
        let (x, y) = way.unwrap_or_default();
        let at = Area { x: l.from.x + x as f64 * by, y: l.from.y + y as f64 * by, ..l.from };
        next.push(Loose { from: l.from, at, way });
    }
    let clash = |(i, a): (usize, &Loose)| a.way.is_some() && next.iter().enumerate().any(|(j, b)| i != j && covers(&a.at, &b.at) && !covers(&a.from, &b.from));
    if next.iter().enumerate().any(clash) {
        return None;
    }
    items.clone_from_slice(&next);
    Some(to)
}

/// A line that shows what a Space is aligned with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guide {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Placement {
    pub bounds: Area,
    pub guides: Vec<Guide>,
}

/// Places a newly drawn Space. `sx` and `sy` say which way it was drawn, so the corner where the
/// drag started stays put.
pub fn create(desired: Area, sx: i32, sy: i32, width: f64, height: f64, peers: &[Area]) -> Placement {
    let b = desired.clamp(width, height);
    let (w, h) = (width.min(b.w.max(MIN_WIDTH)), height.min(b.h.max(MIN_HEIGHT)));
    let x = if sx < 0 { b.right() - w } else { b.x };
    let y = if sy < 0 { b.bottom() - h } else { b.y };
    align(Area::new(x, y, w, h).clamp(width, height), width, height, peers, sx, sy, false)
}

pub fn move_to(desired: Area, width: f64, height: f64, peers: &[Area]) -> Placement {
    align(desired.clamp(width, height), width, height, peers, 0, 0, true)
}

#[allow(clippy::too_many_arguments)]
pub fn resize(original: Area, sx: i32, sy: i32, dx: f64, dy: f64, width: f64, height: f64, peers: &[Area]) -> Placement {
    let b = original.clamp(width, height);
    if (sx == 0 || dx == 0.0) && (sy == 0 || dy == 0.0) {
        return Placement { bounds: b, guides: Vec::new() };
    }
    let size = |length: f64, delta: f64, side: i32, available: f64, minimum: f64| match side {
        0 => length,
        _ => (length + side as f64 * delta).clamp(length.min(minimum), length.max(available)),
    };
    let w = size(b.w, dx, sx, if sx < 0 { b.right() } else { width - b.x }, MIN_WIDTH);
    let h = size(b.h, dy, sy, if sy < 0 { b.bottom() } else { height - b.y }, MIN_HEIGHT);
    let x = if sx < 0 { b.right() - w } else { b.x };
    let y = if sy < 0 { b.bottom() - h } else { b.y };
    align(Area::new(x, y, w, h), width, height, peers, sx, sy, false)
}

#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Kind {
    Edge,
    Center,
    Size,
    Gap,
}

#[derive(Clone, Copy)]
struct Snap {
    delta: f64,
    kind: Kind,
    target: f64,
    /// The Spaces that it aligns with. None is the edge of the display.
    peer: Option<Area>,
    other: Option<Area>,
}

/// One direction of the plane, so that each rule is written once for both.
#[derive(Clone, Copy)]
struct Axis {
    horizontal: bool,
}

impl Axis {
    fn start(self, b: &Area) -> f64 {
        if self.horizontal { b.x } else { b.y }
    }
    fn length(self, b: &Area) -> f64 {
        if self.horizontal { b.w } else { b.h }
    }
    fn end(self, b: &Area) -> f64 {
        self.start(b) + self.length(b)
    }
    fn center(self, b: &Area) -> f64 {
        (self.start(b) + self.end(b)) / 2.0
    }
    fn other(self) -> Axis {
        Axis { horizontal: !self.horizontal }
    }

    /// Everything within reach on this axis, nearest first, and then "don't snap".
    fn candidates(self, raw: &Area, nearby: &[Area], side: i32, limit: f64, moving: bool) -> Vec<Option<Snap>> {
        if !moving && side == 0 {
            return vec![None];
        }
        let mut found: Vec<Snap> = Vec::new();
        let mut add = |delta: f64, kind, target, peer, other| {
            if delta.abs() <= SNAP_DISTANCE {
                found.push(Snap { delta, kind, target, peer, other });
            }
        };
        let (start, end, length) = (self.start(raw), self.end(raw), self.length(raw));
        if moving || side < 0 {
            add(-start, Kind::Edge, 0.0, None, None);
        }
        if moving || side > 0 {
            add(limit - end, Kind::Edge, limit, None, None);
        }
        for peer in nearby {
            for edge in [self.start(peer), self.end(peer)] {
                if moving || side < 0 {
                    add(edge - start, Kind::Edge, edge, Some(*peer), None);
                }
                if moving || side > 0 {
                    add(edge - end, Kind::Edge, edge, Some(*peer), None);
                }
            }
            if moving {
                add(self.center(peer) - self.center(raw), Kind::Center, self.center(peer), Some(*peer), None);
            } else {
                add(side as f64 * (self.length(peer) - length), Kind::Size, 0.0, Some(*peer), None);
            }
        }
        if moving {
            // Equal gaps between the nearest neighbors on the same row or column.
            let o = self.other();
            let beside = |p: &&Area| o.start(raw) < o.end(p) && o.end(raw) > o.start(p);
            let before = nearby.iter().filter(beside).filter(|p| self.end(p) <= start + SNAP_DISTANCE);
            let after = nearby.iter().filter(beside).filter(|p| self.start(p) >= end - SNAP_DISTANCE);
            let before = before.max_by(|a, b| self.end(a).total_cmp(&self.end(b)));
            let after = after.min_by(|a, b| self.start(a).total_cmp(&self.start(b)));
            if let (Some(a), Some(b)) = (before, after) {
                if self.start(b) - self.end(a) >= length {
                    let target = (self.end(a) + self.start(b) - length) / 2.0;
                    add(target - start, Kind::Gap, target, Some(*a), Some(*b));
                }
            }
        }
        // Ties prefer edges, then centers, sizes and gaps.
        found.sort_by(|a, b| {
            let kinds = a.kind.partial_cmp(&b.kind).unwrap_or(std::cmp::Ordering::Equal);
            a.delta.abs().total_cmp(&b.delta.abs()).then(kinds)
        });
        let mut out: Vec<Option<Snap>> = Vec::new();
        for s in found {
            if !out.iter().flatten().any(|o| o.delta == s.delta) {
                out.push(Some(s));
            }
        }
        out.push(None);
        out
    }

    fn guides(self, snap: Option<Snap>, b: &Area, out: &mut Vec<Guide>) {
        let Some(snap) = snap else { return };
        let o = self.other();
        let mut add = |g: Guide| {
            if !out.contains(&g) {
                out.push(g);
            }
        };
        let line = |a: f64, z: f64, at: f64, along: bool| {
            if self.horizontal == along {
                Guide { x1: a, y1: at, x2: z, y2: at }
            } else {
                Guide { x1: at, y1: a, x2: at, y2: z }
            }
        };
        match (snap.kind, snap.peer, snap.other) {
            (Kind::Size, Some(peer), _) => {
                add(line(self.start(b), self.end(b), o.center(b), true));
                add(line(self.start(&peer), self.end(&peer), o.center(&peer), true));
            }
            (Kind::Gap, Some(before), Some(after)) => {
                let middle = |n: &Area| (o.start(b).max(o.start(n)) + o.end(b).min(o.end(n))) / 2.0;
                add(line(self.end(&before), self.start(b), middle(&before), true));
                add(line(self.end(b), self.start(&after), middle(&after), true));
            }
            (_, peer, _) => {
                let (mut from, mut to) = (o.start(b), o.end(b));
                if let Some(p) = peer {
                    from = from.min(o.start(&p));
                    to = to.max(o.end(&p));
                }
                add(line(from, to, snap.target, false));
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn align(raw: Area, width: f64, height: f64, peers: &[Area], sx: i32, sy: i32, moving: bool) -> Placement {
    let near = |p: &&Area| {
        let dx = (raw.x - p.right()).max(p.x - raw.right()).max(0.0);
        let dy = (raw.y - p.bottom()).max(p.y - raw.bottom()).max(0.0);
        dx * dx + dy * dy <= SNAP_REACH * SNAP_REACH
    };
    let nearby: Vec<Area> = peers.iter().filter(near).copied().collect();
    let (h, v) = (Axis { horizontal: true }, Axis { horizontal: false });
    let xs = h.candidates(&raw, &nearby, sx, width, moving);
    let ys = v.candidates(&raw, &nearby, sy, height, moving);
    let apply = |x: Option<Snap>, y: Option<Snap>| {
        let (dx, dy) = (x.map_or(0.0, |s| s.delta), y.map_or(0.0, |s| s.delta));
        if moving {
            return Area { x: raw.x + dx, y: raw.y + dy, ..raw };
        }
        Area::new(
            raw.x + if sx < 0 { dx } else { 0.0 },
            raw.y + if sy < 0 { dy } else { 0.0 },
            raw.w + sx as f64 * dx,
            raw.h + sy as f64 * dy,
        )
    };
    let fits = |b: &Area| {
        b.x >= 0.0
            && b.y >= 0.0
            && b.right() <= width
            && b.bottom() <= height
            && b.w >= raw.w.min(MIN_WIDTH)
            && b.h >= raw.h.min(MIN_HEIGHT)
            && !peers.iter().any(|p| b.intersects(p))
    };
    // Snapping on both axes is best, then on one, then none. A snap may never cause an overlap.
    let mut pairs: Vec<_> = xs.iter().flat_map(|&x| ys.iter().map(move |&y| (x, y))).collect();
    let rank = |(x, y): &(Option<Snap>, Option<Snap>)| {
        let free = x.is_none() as u8 + y.is_none() as u8;
        (free, x.map_or(0.0, |s| s.delta.abs()) + y.map_or(0.0, |s| s.delta.abs()))
    };
    pairs.sort_by(|a, b| {
        let (a, b) = (rank(a), rank(b));
        a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
    });
    for (x, y) in pairs {
        let bounds = apply(x, y);
        if fits(&bounds) {
            let mut guides = Vec::new();
            h.guides(x, &bounds, &mut guides);
            v.guides(y, &bounds, &mut guides);
            return Placement { bounds, guides };
        }
    }
    // The caller refuses this one if it overlaps another Space.
    Placement { bounds: raw, guides: Vec::new() }
}

/// A dragged Space in screen pixels. The pointer keeps its place on the Space, even when the
/// Space crosses to a display with another scale.
pub fn drag(original: Area, work: Area, from_scale: f64, to_scale: f64, start: (f64, f64), now: (f64, f64)) -> Area {
    let grab = ((start.0 - work.x) / from_scale - original.x, (start.1 - work.y) / from_scale - original.y);
    Area::new(now.0 - grab.0 * to_scale, now.1 - grab.1 * to_scale, original.w * to_scale, original.h * to_scale)
}

/// The rectangle drawn between two points, or None when it is too small to be meant.
pub fn selection(work: Area, scale: f64, start: (f64, f64), end: (f64, f64)) -> Option<Area> {
    let x = |v: f64| v.clamp(work.x, work.right());
    let y = |v: f64| v.clamp(work.y, work.bottom());
    let (x1, x2, y1, y2) = (x(start.0), x(end.0), y(start.1), y(end.1));
    let (w, h) = ((x2 - x1).abs(), (y2 - y1).abs());
    (w >= 8.0 * scale && h >= 8.0 * scale).then(|| Area::new(x1.min(x2), y1.min(y2), w, h))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    pub id: String,
    pub width: f64,
    pub height: f64,
    pub primary: bool,
}

/// The free spot closest to `desired`.
pub fn nearest_free(desired: Area, width: f64, height: f64, occupied: &[Area]) -> Option<Area> {
    if desired.w > width || desired.h > height {
        return None;
    }
    let t = desired.clamp(width, height);
    let mut xs = vec![t.x, 0.0, width - t.w];
    let mut ys = vec![t.y, 0.0, height - t.h];
    for o in occupied {
        xs.extend([o.x - t.w, o.right()]);
        ys.extend([o.y - t.h, o.bottom()]);
    }
    xs.retain(|&x| x >= 0.0 && x + t.w <= width);
    ys.retain(|&y| y >= 0.0 && y + t.h <= height);
    let distance = |b: &Area| (b.x - t.x).powi(2) + (b.y - t.y).powi(2);
    xs.iter()
        .flat_map(|&x| ys.iter().map(move |&y| Area { x, y, ..t }))
        .filter(|b| !occupied.iter().any(|o| b.intersects(o)))
        .min_by(|a, b| distance(a).total_cmp(&distance(b)))
}

/// Moves Spaces off displays that are gone, and back when they return. A Space that fits nowhere
/// keeps its saved place. Returns whether anything changed.
pub fn reconcile(layout: &mut Layout, screens: &[Screen]) -> bool {
    let Some(first) = screens.iter().find(|s| s.primary).or(screens.first()) else { return false };
    let mut changed = false;
    for s in layout.spaces.iter_mut().filter(|s| s.monitor_id.trim().is_empty()) {
        s.monitor_id = first.id.clone();
        changed = true;
    }
    let find = |id: &str| screens.iter().find(|s| s.id == id);
    let obstacles = |layout: &Layout, target: &Screen, except: usize| -> Vec<Area> {
        let others = layout.spaces.iter().enumerate().filter(|(i, s)| *i != except && s.monitor_id == target.id);
        others.map(|(_, s)| s.bounds.clamp(target.width, target.height)).collect()
    };
    let mut by_preference: Vec<&Screen> = screens.iter().collect();
    by_preference.sort_by_key(|s| !s.primary);

    for i in 0..layout.spaces.len() {
        let space = &layout.spaces[i];
        let home = space.return_to.as_ref().and_then(|r| find(&r.monitor_id));
        if find(&space.monitor_id).is_some() && home.is_none() {
            continue;
        }
        let origin = space
            .return_to
            .clone()
            .unwrap_or_else(|| MonitorReturn { monitor_id: space.monitor_id.clone(), bounds: space.bounds });
        let mut targets = home.map_or_else(|| by_preference.clone(), |h| vec![h]);
        targets.sort_by_key(|t| origin.bounds.w > t.width || origin.bounds.h > t.height);
        for t in targets {
            let desired = origin.bounds.clamp(t.width, t.height);
            if let Some(b) = nearest_free(desired, t.width, t.height, &obstacles(layout, t, i)) {
                let space = &mut layout.spaces[i];
                space.monitor_id = t.id.clone();
                space.bounds = b;
                space.return_to = home.is_none().then_some(origin);
                changed = true;
                break;
            }
        }
    }
    // A work area may have shrunk, for example for a larger taskbar.
    for i in 0..layout.spaces.len() {
        let space = &layout.spaces[i];
        let Some(t) = find(&space.monitor_id) else { continue };
        let desired = space.bounds.clamp(t.width, t.height);
        if desired == space.bounds {
            continue;
        }
        if let Some(b) = nearest_free(desired, t.width, t.height, &obstacles(layout, t, i)) {
            layout.spaces[i].bounds = b;
            changed = true;
        }
    }
    changed
}

/// Changes between Overlay and Containers. Every Space goes to its place in the other mode.
pub fn switch_mode(layout: &mut Layout, screens: &[Screen]) {
    let mut new = Vec::new();
    for (i, s) in layout.spaces.iter_mut().enumerate() {
        match s.other_place.replace(s.place()) {
            Some(p) => s.set_place(p),
            None => new.push(i),
        }
    }
    layout.containers = !layout.containers;
    make_room(layout, screens, &new);
    reconcile(layout, screens);
}

/// Makes the Containers mode start over from Overlay: the Spaces go where they are there, and the
/// items get their places from the icons of Windows again.
pub fn match_overlay(layout: &mut Layout, screens: &[Screen]) {
    let mut new = Vec::new();
    for (i, s) in layout.spaces.iter_mut().enumerate() {
        match s.other_place.clone() {
            Some(p) => s.set_place(p),
            None => new.push(i),
        }
        s.items.clear();
        s.gathered = false;
    }
    layout.loose.clear();
    make_room(layout, screens, &new);
    reconcile(layout, screens);
}

/// Moves Spaces that have no place in this mode yet off the others.
fn make_room(layout: &mut Layout, screens: &[Screen], new: &[usize]) {
    for (n, &i) in new.iter().enumerate() {
        let s = &layout.spaces[i];
        let Some(t) = screens.iter().find(|t| t.id == s.monitor_id) else { continue };
        // The ones after it make room for it in turn.
        let others = layout.spaces.iter().enumerate().filter(|(k, o)| !new[n..].contains(k) && o.monitor_id == t.id);
        let taken: Vec<Area> = others.map(|(_, o)| o.bounds.clamp(t.width, t.height)).collect();
        if let Some(b) = nearest_free(s.bounds, t.width, t.height, &taken) {
            layout.spaces[i].bounds = b;
        }
    }
}

/// The Spaces to show on a display, as IDs and bounds. One that would cover another stays hidden,
/// and its saved place is kept.
pub fn visible(layout: &Layout, screen: &Screen) -> Vec<(String, Area)> {
    let mut out: Vec<(String, Area)> = Vec::new();
    for s in layout.spaces.iter().filter(|s| s.monitor_id == screen.id) {
        let b = s.bounds.clamp(screen.width, screen.height);
        if !out.iter().any(|(_, o)| b.intersects(o)) {
            out.push((s.id.clone(), b));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::Space;

    const W: f64 = 1200.0;
    const H: f64 = 800.0;

    fn a(x: i32, y: i32, w: i32, h: i32) -> Area {
        Area::new(x.into(), y.into(), w.into(), h.into())
    }
    fn vertical(p: &Placement, x: f64) -> bool {
        p.guides.iter().any(|g| g.x1 == x && g.x2 == x)
    }
    fn horizontal(p: &Placement, y: f64) -> bool {
        p.guides.iter().any(|g| g.y1 == y && g.y2 == y)
    }

    #[test]
    fn zones_of_a_space() {
        let at = |x, y| zone_at(&Header::OVERLAY, 280.0, 140.0, x, y);
        for x in [20.0, 140.0, 210.0] {
            assert_eq!(at(x, 20.0), Zone::Header);
        }
        assert_eq!((at(231.0, 20.0), at(260.0, 20.0)), (Zone::Button(Button::Edit), Zone::Button(Button::Delete)));
        assert_eq!((at(277.0, 3.0), at(277.0, 17.0)), (Zone::Resize(1, -1), Zone::Resize(1, 0)));
        assert_eq!(at(140.0, 100.0), Zone::Inside);
        assert_eq!(at(140.0, 3.0), Zone::Resize(0, -1));
        assert_eq!(at(3.0, 3.0), Zone::Resize(-1, -1));
        assert_eq!(at(3.0, 137.0), Zone::Resize(-1, 1));
        assert_eq!(zone_at(&Header::OVERLAY, 40.0, 60.0, 20.0, 20.0), Zone::Header);
        assert_eq!(zone_at(&Header::OVERLAY, MIN_WIDTH, MIN_HEIGHT, 12.0, 17.0), Zone::Button(Button::Edit));
        assert_eq!(zone_at(&Header::OVERLAY, MIN_WIDTH, MIN_HEIGHT, 36.0, 17.0), Zone::Button(Button::Delete));
        let small = zones(&Header::OVERLAY, 40.0, 60.0);
        assert!(small.iter().all(|(b, _)| b.x >= 0.0 && b.y >= 0.0 && b.right() <= 40.0 && b.bottom() <= 60.0));
        assert_eq!(title_area(&Header::OVERLAY, 100.0, 150.0).w, 76.0);
    }

    #[test]
    fn every_button_has_a_place() {
        for w in [48.0, 80.0, 99.0, 100.0, 140.0, 400.0] {
            for header in [Header::OVERLAY, Header::CONTAINERS] {
                let areas = button_areas(&header, w, MIN_HEIGHT);
                assert_eq!(areas.len(), header.buttons.len());
                assert!(areas[0].1.x >= 2.9 && areas.last().unwrap().1.right() <= w - 2.9, "{w} {areas:?}");
                assert!(areas.windows(2).all(|a| a[0].1.right() <= a[1].1.x));
                assert!(areas.iter().all(|(b, a)| zone_at(&header, w, 200.0, a.x + a.w / 2.0, a.y + a.h / 2.0) == Zone::Button(*b)));
            }
        }
    }

    #[test]
    fn loose_items_stop_a_space() {
        let item = [a(300, 100, 76, 100)];
        let from = a(100, 100, 150, 100);
        let go = |x, y| stop_at(from, Area { x, y, ..from }, &item);
        // Straight into it, also when the pointer is already past it.
        assert_eq!([go(200.0, 100.0), go(500.0, 100.0)].map(|b| (b.x, b.y)), [(150.0, 100.0); 2]);
        // It slides along, and gets past above it.
        assert_eq!((go(200.0, 60.0).x, go(200.0, 60.0).y), (150.0, 60.0));
        assert_eq!((go(500.0, 0.0).x, go(500.0, 0.0).y), (500.0, 0.0));
        assert_eq!((go(20.0, 300.0).x, go(20.0, 300.0).y), (20.0, 300.0));
        // One that is in the way already doesn't hold it.
        assert_eq!(stop_at(a(290, 90, 50, 50), a(500, 90, 50, 50), &item), a(500, 90, 50, 50));
        // No place in between is ever on top of an item.
        for x in 0..60 {
            for y in 0..40 {
                let b = go(x as f64 * 10.0, y as f64 * 10.0);
                assert!(!b.intersects(&item[0]), "{b:?}");
            }
        }
    }

    #[test]
    fn steps_never_end_up_on_a_loose_item() {
        use crate::rect::Rect;
        let mut seed = 7u32;
        let mut any = |n: i32| {
            seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
            ((seed >> 16) as i32) % n
        };
        let mut touched = 0;
        for scale in [1.0, 1.25, 1.5, 1.75] {
            for _ in 0..4000 {
                // Whole pixels for items. A Space can have any place, such as from another scale. What
                // counts as covered is a little smaller than what stops a Space, like in the app.
                let item = Rect::new(500 + any(300), 300 + any(200), 72, 96);
                let local = |v: i32| v as f64 / scale;
                let o = Area::new(local(item.x), local(item.y), local(item.w), local(item.h));
                let covered = Rect::new(item.x + 2, item.y + 2, item.w - 4, item.h - 4);
                let part = any(4) as f64 / 3.0;
                let start = Area::new(200.0 + any(500) as f64 + part, 100.0 + any(400) as f64 + part, 120.0 + any(200) as f64 + part, 90.0 + any(150) as f64 + part);
                let px = |b: Area| Rect::rounded(Area::new(b.x * scale, b.y * scale, b.w * scale, b.h * scale));
                if start.intersects(&o) || px(start).overlap_area(&item) > 0 {
                    continue;
                }
                let (sx, sy) = (any(3) - 1, any(3) - 1);
                let mut at = start;
                let mut items = [Loose::new(o)];
                let (mut dx, mut dy) = (0.0, 0.0);
                for _ in 0..12 {
                    dx += (any(121) - 60) as f64 / scale;
                    dy += (any(121) - 60) as f64 / scale;
                    let covered = if (sx, sy) == (0, 0) {
                        at = stop_at(at, move_to(Area { x: start.x + dx, y: start.y + dy, ..start }, W, H, &[]).bounds, &[o]);
                        covered
                    } else {
                        at = push(start, resize(start, sx, sy, dx, dy, W, H, &[]).bounds, (sx, sy), &mut items, &[], Area::new(0.0, 0.0, W, H)).unwrap();
                        let by = |to: f64, from: f64| ((to - from) * scale).round() as i32;
                        Rect::new(covered.x + by(items[0].at.x, o.x), covered.y + by(items[0].at.y, o.y), covered.w, covered.h)
                    };
                    touched += (px(at).overlap_area(&covered) > 0) as i32;
                }
            }
        }
        assert_eq!(touched, 0);
    }

    #[test]
    fn resizing_pushes_loose_items() {
        let from = a(100, 100, 200, 100);
        let to = |w, h| a(100, 100, w, h);
        let size = |items: &mut [Loose], w, h, walls: &[Area]| {
            let (sx, sy) = ((w != 200) as i32, (h != 100) as i32);
            let b = push(from, to(w, h), (sx, sy), items, walls, a(0, 0, W as i32, H as i32));
            (b.map(|b| (b.w, b.h)), items.iter().map(|l| (l.at.x, l.at.y)).collect::<Vec<_>>())
        };
        // One that is only partly below goes down with the edge, and comes back with it.
        let mut one = [Loose::new(a(290, 250, 76, 100))];
        assert_eq!(size(&mut one, 200, 140, &[]), (Some((200.0, 140.0)), vec![(290.0, 250.0)]));
        assert_eq!(size(&mut one, 200, 300, &[]), (Some((200.0, 300.0)), vec![(290.0, 400.0)]));
        assert_eq!(size(&mut one, 200, 170, &[]), (Some((200.0, 170.0)), vec![(290.0, 270.0)]));
        assert_eq!(size(&mut one, 200, 120, &[]), (Some((200.0, 120.0)), vec![(290.0, 250.0)]));
        // The end of the display and another Space stop it.
        assert_eq!(size(&mut one, 200, 690, &[]), (Some((200.0, H - 200.0)), vec![(290.0, H - 100.0)]));
        assert_eq!(size(&mut one, 200, 400, &[a(300, 400, 90, 90)]), (Some((200.0, 200.0)), vec![(290.0, 300.0)]));
        // So does another item.
        let mut two = [Loose::new(a(150, 250, 76, 100)), Loose::new(a(150, 360, 76, 100))];
        assert_eq!(size(&mut two, 200, 400, &[]), (Some((200.0, 160.0)), vec![(150.0, 260.0), (150.0, 360.0)]));
        // From a corner it goes the shorter way, and stays on that side.
        let mut corner = [Loose::new(a(320, 220, 76, 100))];
        assert_eq!(size(&mut corner, 230, 200, &[]), (Some((230.0, 200.0)), vec![(330.0, 220.0)]));
        assert_eq!(size(&mut corner, 330, 140, &[]), (Some((330.0, 140.0)), vec![(430.0, 220.0)]));
        // To the left and up.
        let mut left = [Loose::new(a(20, 120, 60, 50))];
        assert_eq!(push(from, a(50, 100, 250, 100), (-1, 0), &mut left, &[], a(0, 0, W as i32, H as i32)), Some(a(60, 100, 240, 100)));
        assert_eq!((left[0].at.x, left[0].at.y), (0.0, 120.0));
    }

    #[test]
    fn creating() {
        let p = create(a(107, 101, 215, 148), 1, 1, W, H, &[]);
        assert_eq!((p.bounds, p.guides.len()), (a(107, 101, 215, 148), 0));
        // Drawn up and to the left, so the bottom right corner stays.
        assert_eq!(create(a(200, 200, 20, 20), -1, -1, W, H, &[]).bounds, a(172, 180, 48, 40));
        let near = create(a(100, 100, 120, 97), 1, 1, W, H, &[a(300, 220, 130, 100)]);
        assert!(near.bounds.h == 100.0 && !near.guides.is_empty());
        let far = create(a(100, 100, 120, 97), 1, 1, W, H, &[a(600, 100, 130, 100)]);
        assert_eq!((far.bounds, far.guides.len()), (a(100, 100, 120, 97), 0));
    }

    #[test]
    fn moving() {
        let free = move_to(a(112, 80, 215, 148), W, H, &[]);
        assert_eq!((free.bounds, free.guides.len()), (a(112, 80, 215, 148), 0));
        assert_eq!(move_to(a(1120, 750, 215, 148), W, H, &[]).bounds, a(985, 652, 215, 148));
        let edge = move_to(a(4, 702, 100, 95), W, H, &[]);
        assert_eq!((edge.bounds, edge.guides.len()), (a(0, 705, 100, 95), 2));

        let peer = [a(400, 100, 100, 90)];
        let p = move_to(a(295, 104, 100, 90), W, H, &peer);
        assert!(p.bounds == a(300, 100, 100, 90) && vertical(&p, 400.0));
        let p = move_to(a(280, 120, 100, 90), W, H, &peer);
        assert_eq!((p.bounds, p.guides.len()), (a(280, 120, 100, 90), 0));
        let p = move_to(a(200, 111, 100, 60), W, H, &[a(400, 100, 120, 80)]);
        assert!(p.bounds.y == 110.0 && horizontal(&p, 140.0));
        let p = move_to(a(100, 104, 100, 90), W, H, &[a(600, 100, 100, 90)]);
        assert_eq!((p.bounds, p.guides.len()), (a(100, 104, 100, 90), 0));
    }

    #[test]
    fn equal_gaps() {
        let p = move_to(a(248, 100, 100, 100), W, H, &[a(100, 100, 100, 100), a(400, 100, 100, 100)]);
        assert_eq!(p.bounds.x, 250.0);
        assert!(p.guides.iter().any(|g| g.x1 == 200.0 && g.x2 == 250.0));
        assert!(p.guides.iter().any(|g| g.x1 == 350.0 && g.x2 == 400.0));
        let p = move_to(a(448, 100, 100, 100), W, H, &[a(100, 100, 100, 100), a(800, 100, 100, 100)]);
        assert_eq!((p.bounds.x, p.guides.len()), (448.0, 0));
    }

    #[test]
    fn snapping_never_overlaps() {
        let peers = [a(184, 100, 100, 100), a(182, 160, 2, 10)];
        let p = move_to(a(100, 100, 80, 80), W, H, &peers);
        assert!(!peers.iter().any(|o| p.bounds.intersects(o)));
        let p = resize(a(100, 200, 120, 80), 1, 0, 75.0, 0.0, W, H, &[a(300, 230, 150, 90)]);
        assert_eq!(p.bounds.right(), 300.0);
    }

    #[test]
    fn resizing() {
        let old = a(90, 80, 215, 149);
        assert_eq!(resize(old, -1, 0, -31.0, 0.0, W, H, &[]).bounds, a(59, 80, 246, 149));
        assert_eq!(resize(old, 1, 0, 0.0, 0.0, W, H, &[a(400, 100, 100, 90)]).bounds, old);
        assert_eq!(resize(old, 1, 1, -500.0, -500.0, W, H, &[]).bounds.w, 48.0);
        let same = resize(a(100, 200, 120, 80), 1, 0, 12.0, 0.0, W, H, &[a(320, 200, 135, 85)]);
        assert_eq!((same.bounds, same.guides.len()), (a(100, 200, 135, 80), 2));
        let edge = resize(a(100, 200, 120, 80), 1, 0, 75.0, 0.0, W, H, &[a(300, 100, 150, 90)]);
        assert_eq!((edge.bounds.x, edge.bounds.right()), (100.0, 300.0));
        let far = resize(a(100, 200, 120, 80), 1, 0, 12.0, 0.0, W, H, &[a(600, 200, 135, 85)]);
        assert_eq!((far.bounds, far.guides.len()), (a(100, 200, 132, 80), 0));
    }

    #[test]
    fn mixed_scales_and_negative_coordinates() {
        let s = selection(a(-1920, 40, 1920, 1040), 1.5, (-500.0, 400.0), (-900.0, 200.0));
        assert_eq!(s, Some(a(-900, 200, 400, 200)));
        assert_eq!(selection(a(0, 0, 800, 600), 1.0, (5.0, 5.0), (300.0, 9.0)), None);
        let d = drag(a(1500, 100, 300, 220), a(0, 0, 1920, 1040), 1.0, 1.5, (1520.0, 112.0), (2200.0, 250.0));
        assert_eq!(d, a(2170, 232, 450, 330));
    }

    #[test]
    fn finds_a_free_spot() {
        let avoid = [a(100, 100, 200, 200)];
        let b = nearest_free(a(120, 120, 226, 156), 1000.0, 700.0, &avoid).unwrap();
        assert!(!b.intersects(&avoid[0]) && b.right() <= 1000.0 && b.bottom() <= 700.0);
        assert_eq!(nearest_free(a(0, 0, 226, 156), 226.0, 156.0, &[a(0, 0, 226, 156)]), None);
    }

    #[test]
    fn each_mode_keeps_its_own_places() {
        let screens = [Screen { id: "m".into(), width: W, height: H, primary: true }];
        let space = |id: &str, bounds| Space { id: id.into(), monitor_id: "m".into(), bounds, ..Default::default() };
        let mut l = Layout { spaces: vec![space("a", a(0, 0, 300, 200)), space("b", a(400, 0, 300, 200))], ..Default::default() };
        // The first time, Containers starts from Overlay.
        switch_mode(&mut l, &screens);
        assert!(l.containers);
        assert_eq!((l.spaces[0].bounds, l.spaces[1].bounds), (a(0, 0, 300, 200), a(400, 0, 300, 200)));
        l.spaces[0].bounds = a(600, 400, 250, 250);
        // One that is new here gets a place there that is free.
        l.spaces.push(space("c", a(100, 0, 200, 100)));
        let containers = l.clone();
        switch_mode(&mut l, &screens);
        assert_eq!((l.spaces[0].bounds, l.spaces[1].bounds, l.containers), (a(0, 0, 300, 200), a(400, 0, 300, 200), false));
        assert!(!l.spaces[2].bounds.intersects(&l.spaces[0].bounds) && !l.spaces[2].bounds.intersects(&l.spaces[1].bounds));
        let overlay = l.clone();
        for _ in 0..50 {
            switch_mode(&mut l, &screens);
            assert_eq!(l.spaces.iter().map(Space::place).collect::<Vec<_>>(), containers.spaces.iter().map(Space::place).collect::<Vec<_>>());
            switch_mode(&mut l, &screens);
            assert_eq!(l, overlay);
        }
    }

    #[test]
    fn containers_can_start_over_from_overlay() {
        use crate::layout::LooseItem;
        let screens = [Screen { id: "m".into(), width: W, height: H, primary: true }];
        let space = Space { id: "a".into(), monitor_id: "m".into(), bounds: a(10, 10, 300, 200), ..Default::default() };
        let mut l = Layout { spaces: vec![space], ..Default::default() };
        switch_mode(&mut l, &screens);
        l.spaces[0].bounds = a(500, 300, 400, 300);
        l.spaces[0].items = vec!["x".into()];
        l.spaces[0].gathered = true;
        l.loose = vec![LooseItem { name: "y".into(), ..Default::default() }];
        match_overlay(&mut l, &screens);
        let s = &l.spaces[0];
        assert_eq!((s.bounds, s.items.len(), s.gathered, l.loose.len(), l.containers), (a(10, 10, 300, 200), 0, false, 0, true));
        assert_eq!(s.other_place.as_ref().unwrap().bounds, a(10, 10, 300, 200));
    }

    #[test]
    fn displays_come_and_go() {
        let screen = |id: &str, width, primary| Screen { id: id.into(), width, height: 800.0, primary };
        let (first, second) = (screen("first", 1000.0, true), screen("second", 1100.0, false));
        let space = |id: &str, b| Space { monitor_id: id.into(), bounds: b, ..Default::default() };
        let mut l = Layout { spaces: vec![space("second", a(13, 27, 215, 149))], ..Default::default() };
        let original = l.clone();
        let both = [first.clone(), second.clone()];
        assert!(!reconcile(&mut l, &both));
        assert_eq!(l, original);
        assert!(reconcile(&mut l, &both[..1]));
        assert_eq!(l.spaces[0].monitor_id, "first");
        assert_eq!(l.spaces[0].return_to.as_ref().unwrap().monitor_id, "second");
        assert!(reconcile(&mut l, &both));
        assert_eq!(l, original);

        // With no room left, the Space keeps its place on the missing display and is not drawn.
        let crowded = vec![space("first", a(0, 0, 1000, 800)), space("second", a(5, 5, 200, 200))];
        let mut l = Layout { spaces: crowded, ..Default::default() };
        assert!(!reconcile(&mut l, &both[..1]));
        assert_eq!(l.spaces[1].monitor_id, "second");
        assert_eq!(visible(&l, &first).len(), 1);
    }
}
