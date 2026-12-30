//! Desktop items in the grids of Spaces. They stay ordinary icons that Explorer draws. This only
//! remembers their cells and puts them there, while a Space moves and when an item is dropped.
use super::app::{cursor, with, App, View, TIMER_ITEMS};
use super::desktop::Desktop;
use super::drop::DropArea;
use super::icons::{Arrangement, Icons, Item};
use super::log;
use deskspace_core::grid::{self, Cell, Grid, Plan, Target};
use deskspace_core::layout::{Area, GridItem};
use deskspace_core::raster::{with_alpha, Canvas, ACCENT};
use deskspace_core::rect::Rect;
use std::collections::HashSet;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// How often to look where a dragged item is, in milliseconds.
const FOLLOW: u32 = 15;
/// How many times to look after a drop. Explorer puts the item where it was dropped first, which
/// can take a moment.
const SETTLE: u32 = 20;
/// Lights up a cell where the Space is so light that the usual color would hardly show.
const DEEP: u32 = 0xFF1D6FD8;

/// Items by their place in a list, and where they go in screen pixels.
type Places = Vec<(usize, (i32, i32))>;

#[derive(Default)]
pub struct Items {
    icons: Option<Icons>,
    arrangement: Option<Arrangement>,
    hook: Option<Hook>,
    /// The items of the Space that is being moved or resized, and their cells.
    pub held: Vec<(Item, Cell)>,
    carry: Option<Carry>,
    /// Takes drops over a grid.
    area: Option<DropArea>,
}

/// Tells when the mouse is pressed on the desktop.
struct Hook(HWINEVENTHOOK);

impl Drop for Hook {
    fn drop(&mut self) {
        unsafe { _ = UnhookWinEvent(self.0) };
    }
}

/// Icons that the user is dragging.
struct Carry {
    /// All items on the desktop, where they were before.
    all: Vec<Item>,
    /// The ones being dragged, as places in `all`, in the order they get cells.
    dragged: Vec<usize>,
    /// The Space under the pointer, and what a drop would do there.
    target: Option<(isize, Target)>,
    /// The item that was under the pointer last, and whether Windows takes drops on it.
    opens: Option<(usize, bool)>,
    /// How often it was looked at since the drop, and where items have to go.
    dropped: Option<(u32, Places)>,
}

impl Carry {
    fn is_dragged(&self, name: &str) -> bool {
        self.dragged.iter().any(|&i| self.all[i].name == name)
    }
    fn find(&self, name: &str) -> Option<usize> {
        self.all.iter().position(|i| i.name == name)
    }
}

impl Items {
    /// Starts to listen for the mouse on the desktop.
    pub fn listen(&mut self, desktop: &Desktop) {
        unsafe extern "system" fn started(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
            with(App::watch_items);
        }
        let Some(list) = desktop.icon_list() else { return };
        unsafe {
            let mut process = 0;
            let thread = GetWindowThreadProcessId(list, Some(&mut process));
            let capture = EVENT_SYSTEM_CAPTURESTART;
            let hook = SetWinEventHook(capture, capture, None, Some(started), process, thread, WINEVENT_OUTOFCONTEXT);
            self.hook = (!hook.is_invalid()).then_some(Hook(hook));
        }
    }
}

fn left_button_down() -> bool {
    let key = if unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0 { VK_RBUTTON } else { VK_LBUTTON };
    unsafe { GetAsyncKeyState(key.0 as i32) < 0 }
}

impl App {
    fn has_grids(&self) -> bool {
        !self.layout.spaces.is_empty()
    }

    /// Runs `f` on the desktop icons, and connects to them first if needed. After an error, the next
    /// call connects again.
    fn icons<R>(&mut self, f: impl FnOnce(&Icons) -> windows::core::Result<R>) -> Option<R> {
        if self.items.icons.is_none() {
            let icons = Icons::open(self.desktop?.icon_list()?).and_then(|i| Ok((i.arrangement()?, i)));
            match icons {
                Ok((arrangement, icons)) => {
                    self.items.arrangement = Some(arrangement);
                    self.items.icons = Some(icons);
                }
                Err(e) => {
                    log::add(&format!("Desktop icons: {e}"));
                    return None;
                }
            }
        }
        match f(self.items.icons.as_ref()?) {
            Ok(r) => Some(r),
            Err(e) => {
                log::add(&format!("Desktop icons: {e}"));
                self.items.icons = None;
                None
            }
        }
    }

    fn grid(&self, v: &View) -> Option<Grid> {
        Some(Grid::new(v.rect.w, v.rect.h, v.scale, self.items.arrangement?.spacing))
    }

    /// Where the icon of a cell goes, in screen pixels.
    fn spot(&self, v: &View, grid: &Grid, cell: Cell) -> (i32, i32) {
        let (x, y) = grid.icon(cell, self.items.arrangement.map_or(48, |a| a.icon));
        (v.rect.x + x, v.rect.y + y)
    }

    /// Puts every item back on its cell, if something else moved it.
    pub fn align_items(&mut self) {
        if !self.has_grids() || self.drag.is_some() || self.items.carry.is_some() || left_button_down() {
            return;
        }
        let read = self.icons(|i| {
            let mut a = i.arrangement()?;
            if a.auto || a.snap {
                i.arrange_freely()?;
                a = i.arrangement()?;
                log::add(&format!("Turned off automatic icon arrangement: {a:?}"));
            }
            Ok((a, i.items()?))
        });
        let Some((arrangement, all)) = read else { return };
        self.items.arrangement = Some(arrangement);
        let gathered = self.gather(&all);
        let known = self.known();
        let (mut moves, mut renamed) = (Vec::new(), Vec::new());
        for v in &self.views {
            let Some(grid) = self.grid(v) else { continue };
            for item in self.layout.space(&v.id).into_iter().flat_map(|s| &s.grid) {
                if !grid.has(item.cell()) {
                    continue;
                }
                let to = self.spot(v, &grid, item.cell());
                match all.iter().find(|i| i.name == item.name) {
                    Some(i) if i.at != to => moves.push((i, to)),
                    Some(_) => {}
                    // A new item right on the cell of a missing one is the same item with a new name.
                    None => {
                        if let Some(i) = all.iter().find(|i| i.at == to && !known.contains(&i.name)) {
                            renamed.push((item.name.clone(), i.name.clone()));
                        }
                    }
                }
            }
        }
        self.icons(|i| i.place(&moves));
        if gathered || !renamed.is_empty() {
            for item in self.layout.spaces.iter_mut().flat_map(|s| &mut s.grid) {
                if let Some((_, new)) = renamed.iter().find(|(old, _)| *old == item.name) {
                    item.name = new.clone();
                }
            }
            self.save();
        }
    }

    /// The names of all items in grids.
    fn known(&self) -> HashSet<String> {
        self.layout.spaces.iter().flat_map(|s| &s.grid).map(|i| i.name.clone()).collect()
    }

    /// Gives cells to the icons that were inside a Space before it had a grid. Returns whether it
    /// did that for any Space.
    fn gather(&mut self, all: &[Item]) -> bool {
        // Explorer is still loading them.
        if all.is_empty() {
            return false;
        }
        let known = self.known();
        let size = self.items.arrangement.map_or(48, |a| a.icon);
        let mut found = Vec::new();
        for v in &self.views {
            let Some(space) = self.layout.space(&v.id).filter(|s| !s.gathered) else { continue };
            let Some(grid) = self.grid(v) else { continue };
            let taken: Vec<_> = space.grid.iter().map(GridItem::cell).collect();
            let inside = |i: &&Item| !known.contains(&i.name) && v.rect.contains(i.at.0 + size / 2, i.at.1 + size / 2);
            let icons: Vec<_> = all.iter().filter(inside).collect();
            let points: Vec<_> = icons.iter().map(|i| (i.at.0 - v.rect.x, i.at.1 - v.rect.y)).collect();
            let cells = grid.gather(&taken, &points, size);
            let items = icons.iter().zip(cells).filter_map(|(i, c)| Some(GridItem { name: i.name.clone(), col: c?.col, row: c?.row }));
            found.push((v.id.clone(), items.collect::<Vec<_>>()));
        }
        let any = !found.is_empty();
        for (id, items) in found {
            if let Some(s) = self.layout.space_mut(&id) {
                s.grid.extend(items);
                s.gathered = true;
            }
        }
        any
    }

    /// Gets the items of a Space ready to move along with it.
    pub fn hold_items(&mut self, id: &str) {
        self.items.held.clear();
        let Some(cells) = self.layout.space(id).map(|s| s.grid.clone()).filter(|g| !g.is_empty()) else { return };
        let Some(all) = self.icons(|i| i.items()) else { return };
        let cell = |item: &Item| cells.iter().find(|c| c.name == item.name).map(GridItem::cell);
        self.items.held = all.into_iter().filter_map(|i| cell(&i).map(|c| (i, c))).collect();
    }

    /// Moves the held items to where their Space is now.
    pub fn carry_along(&mut self, key: isize) {
        if self.items.held.is_empty() {
            return;
        }
        let Some(v) = self.views.iter().find(|v| v.key == key) else { return };
        let Some(grid) = self.grid(v) else { return };
        let held = std::mem::take(&mut self.items.held);
        let moves: Vec<_> = held.iter().filter(|h| grid.has(h.1)).map(|h| (&h.0, self.spot(v, &grid, h.1))).collect();
        self.icons(|i| i.place(&moves));
        drop(moves);
        self.items.held = held;
    }

    /// The smallest size of the moving Space that keeps its items, in device-independent pixels.
    pub fn min_size(&self, scale: f64) -> (f64, f64) {
        let size = self.items.arrangement.map_or((1, 1), |a| a.spacing);
        grid::min_size(self.items.held.iter().map(|h| h.1), size, scale)
    }

    /// Looks closer while the mouse button is down on the desktop, since icons may get dragged.
    pub fn watch_items(&mut self) {
        let (x, y) = cursor();
        if self.items.carry.is_none() && self.has_grids() && left_button_down() && self.desktop.is_some_and(|d| d.is_exposed(x, y)) {
            unsafe { SetTimer(Some(self.controller), TIMER_ITEMS, FOLLOW, None) };
        }
    }

    /// Notes which icons are being dragged, once they are.
    fn start_carry(&mut self) {
        let (x, y) = cursor();
        if !self.desktop.is_some_and(|d| d.is_dragging_icons() && d.is_exposed(x, y)) {
            return;
        }
        let read = self.icons(|i| {
            let all = i.items()?;
            let dragged: Vec<_> = (0..all.len()).filter(|&n| i.is_selected(&all[n])).collect();
            Ok((all, dragged))
        });
        if let Some((all, mut dragged)) = read.filter(|r| !r.1.is_empty()) {
            // Along the rows in a grid, and down the columns on the desktop, like Explorer does it.
            let known = self.known();
            let rows = dragged.iter().all(|&i| known.contains(&all[i].name));
            dragged.sort_by_key(|&i| if rows { (all[i].at.1, all[i].at.0) } else { all[i].at });
            log::add(&format!("DBG carry {:?}", dragged.iter().map(|&i| all[i].at).collect::<Vec<_>>()));
            self.items.carry = Some(Carry { all, dragged, target: None, opens: None, dropped: None });
        }
    }

    /// Shows where dragged icons would go, and puts them there after the drop.
    pub fn follow_items(&mut self) {
        if self.items.carry.is_none() && left_button_down() {
            self.start_carry();
            if self.items.carry.is_none() {
                return;
            }
        }
        let Some(mut c) = self.items.carry.take() else {
            unsafe { _ = KillTimer(Some(self.controller), TIMER_ITEMS) };
            return;
        };
        let done = if let Some((count, places)) = &mut c.dropped {
            *count += 1;
            // Explorer moves the item by as much as the pointer moved, so it gets to go first.
            if *count > 2 {
                let all = &c.all;
                self.icons(|i| {
                    let off = |p: &&(usize, (i32, i32))| i.position(&all[p.0]).is_some_and(|at| at != p.1);
                    i.place(&places.iter().filter(off).map(|p| (&all[p.0], p.1)).collect::<Vec<_>>())
                });
            }
            *count > SETTLE
        } else if self.desktop.is_some_and(|d| d.is_dragging_icons()) {
            self.aim(&mut c);
            false
        } else {
            log::add(&format!("DBG ended, target {:?}", c.target));
            self.cover(None, false);
            let cancelled = left_button_down() || unsafe { GetAsyncKeyState(VK_ESCAPE.0 as i32) } < 0;
            let places = if cancelled {
                self.set_target(&mut c, None);
                Vec::new()
            } else {
                self.drop_items(&mut c)
            };
            c.dropped = Some((0, places));
            cancelled
        };
        if done {
            unsafe { _ = KillTimer(Some(self.controller), TIMER_ITEMS) };
        } else {
            self.items.carry = Some(c);
        }
    }

    /// Puts items into their cells right when they are dropped there.
    pub fn take_drop(&mut self) {
        let Some(mut c) = self.items.carry.take() else { return };
        log::add("DBG take_drop");
        if c.dropped.is_none() && c.target.is_some() {
            let places = self.drop_items(&mut c);
            self.icons(|i| i.place(&places.iter().map(|p| (&c.all[p.0], p.1)).collect::<Vec<_>>()));
            c.dropped = Some((2, places));
        }
        self.items.carry = Some(c);
    }

    /// Takes the drops over a Space, instead of Explorer.
    fn cover(&mut self, space: Option<Rect>, accept: bool) {
        if self.items.area.is_none() && space.is_some() {
            let area = self.desktop.map(|d| DropArea::new(d.grip_parent));
            self.items.area = area.and_then(|a| a.map_err(|e| log::add(&format!("Drops: {e}"))).ok());
        }
        if let Some(a) = &mut self.items.area {
            a.cover(space, accept);
        }
    }

    /// The Space with a grid that shows at a point.
    fn grid_view(&self, (x, y): (i32, i32)) -> Option<&View> {
        self.desktop.filter(|d| d.is_exposed(x, y))?;
        self.views.iter().find(|v| v.rect.contains(x, y) && self.grid(v).is_some())
    }

    /// The items in a grid that are on the desktop and not being dragged, and their cells.
    fn others(&self, c: &Carry, v: &View, grid: &Grid) -> Vec<(usize, Cell)> {
        let items = self.layout.space(&v.id).into_iter().flat_map(|s| &s.grid);
        let items = items.filter(|i| grid.has(i.cell()) && !c.is_dragged(&i.name));
        items.filter_map(|i| Some((c.find(&i.name)?, i.cell()))).collect()
    }

    /// Finds the cell under the pointer.
    fn aim(&mut self, c: &mut Carry) {
        let (x, y) = cursor();
        // With one of these, Explorer copies the items or makes shortcuts.
        let held = [VK_CONTROL, VK_SHIFT, VK_MENU].iter().any(|k| unsafe { GetAsyncKeyState(k.0 as i32) } < 0);
        let (mut area, mut under) = (None, None);
        let target = self.grid_view((x, y)).filter(|_| !held).and_then(|v| {
            let grid = self.grid(v)?;
            let others = self.others(c, v, &grid);
            let taken: Vec<_> = others.iter().map(|o| o.1).collect();
            let last = c.target.filter(|t| t.0 == v.key).map(|t| t.1);
            let (x, y) = (x - v.rect.x, y - v.rect.y);
            let target = grid.target(&taken, x, y, c.dragged.len(), last);
            area = Some(v.rect);
            under = grid.item_at(&taken, x, y).map(|i| others[i].0).filter(|_| target.is_none());
            Some((v.key, target?))
        });
        // Windows handles a drop on a folder or an app. Nothing happens on other items.
        if let Some(i) = under {
            if c.opens.is_none_or(|o| o.0 != i) {
                c.opens = Some((i, self.items.icons.as_ref().is_some_and(|icons| icons.takes_drops(&c.all[i]))));
            }
            area = area.filter(|_| c.opens != Some((i, true)));
        }
        self.set_target(c, target);
        self.cover(area, target.is_some());
    }

    /// Lights up the cells of a target, and moves the other items out of the way.
    fn set_target(&mut self, c: &mut Carry, target: Option<(isize, Target)>) {
        if c.target != target { log::add(&format!("DBG target {target:?} at {:?}", cursor())); }
        if c.target == target {
            return;
        }
        let before = std::mem::replace(&mut c.target, target);
        let of = |t: Option<(isize, Target)>, key: isize| t.filter(|t| t.0 == key).map(|t| t.1);
        let (mut moves, mut lit) = (Vec::new(), Vec::new());
        for v in self.views.iter().filter(|v| of(before, v.key) != of(target, v.key)) {
            let Some(grid) = self.grid(v) else { continue };
            let others = self.others(c, v, &grid);
            let taken: Vec<_> = others.iter().map(|o| o.1).collect();
            let plan = |t| grid.plan(&taken, of(t, v.key), c.dragged.len());
            let (old, new) = (plan(before), plan(target));
            for ((i, _), (old, new)) in others.iter().zip(old.others.into_iter().zip(new.others)) {
                if old != new {
                    moves.push((&c.all[*i], self.spot(v, &grid, new)));
                }
            }
            lit.push((v.key, new.dropped));
        }
        self.icons(|i| i.place(&moves));
        for (key, cells) in lit {
            self.light_up(key, cells);
        }
    }

    fn light_up(&mut self, key: isize, cells: Vec<Cell>) {
        if let Some(v) = self.views.iter_mut().find(|v| v.key == key) {
            v.cells = cells;
        }
        self.redraw(key);
    }

    /// Saves what a drop changed. Returns where Explorer should have put the items.
    fn drop_items(&mut self, c: &mut Carry) -> Places {
        let mut places = Vec::new();
        let names: Vec<_> = c.dragged.iter().map(|&i| c.all[i].name.clone()).collect();
        let target = c.target.and_then(|(key, t)| Some((self.views.iter().find(|v| v.key == key)?, t)));
        let Some((v, target)) = target else {
            if self.grid_view(cursor()).is_some() {
                // This grid didn't take them. They go back, unless they were dropped into a folder.
                return c.dragged.iter().map(|&i| (i, c.all[i].at)).collect();
            }
            // Out on the desktop, they don't belong to a Space anymore.
            let mut changed = false;
            for s in &mut self.layout.spaces {
                let count = s.grid.len();
                s.grid.retain(|i| !names.contains(&i.name));
                changed |= s.grid.len() != count;
            }
            if changed {
                self.save();
            }
            return places;
        };
        let Some(grid) = self.grid(v) else { return places };
        let (key, id) = (v.key, v.id.clone());
        let others = self.others(c, v, &grid);
        let taken: Vec<_> = others.iter().map(|o| o.1).collect();
        let Plan { others: moved, dropped } = grid.plan(&taken, Some(target), c.dragged.len());
        let cells = others.iter().map(|o| o.0).zip(moved).chain(c.dragged.iter().copied().zip(dropped));
        let cells: Vec<_> = cells.collect();
        places.extend(cells.iter().map(|&(i, cell)| (i, self.spot(v, &grid, cell))));
        for s in &mut self.layout.spaces {
            s.grid.retain(|i| !names.contains(&i.name));
        }
        if let Some(s) = self.layout.space_mut(&id) {
            // Missing items lose their cell to the ones that are here.
            s.grid.retain(|i| !cells.iter().any(|(n, cell)| c.all[*n].name == i.name || *cell == i.cell()));
            s.grid.extend(cells.iter().map(|&(n, cell)| GridItem { name: c.all[n].name.clone(), col: cell.col, row: cell.row }));
        }
        c.target = None;
        self.light_up(key, Vec::new());
        self.save();
        places
    }

    /// Lights up the cells where dragged items would go.
    pub fn draw_cells(&self, c: &mut Canvas, v: &View, light: bool) {
        let Some(grid) = self.grid(v) else { return };
        for &cell in &v.cells {
            let r = grid.rect(cell);
            let dip = |v: i32| v as f64 / c.scale;
            let area = Area::new(dip(r.x) + 1.0, dip(r.y) + 1.0, dip(r.w) - 2.0, dip(r.h) - 2.0);
            let color = if light { DEEP } else { ACCENT };
            c.fill_round(with_alpha(color, 0x50), area, 8.0);
            c.border(color, area, 8.0, 2.0, None);
        }
    }
}
