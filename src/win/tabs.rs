//! Spaces that share one place, with a row of tabs.
use super::app::{App, View};
use super::{log, wide};
use deskspace_core::geometry::{self, Zone};
use deskspace_core::layout::Layout;
use deskspace_core::rect::Rect;
use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::UI::WindowsAndMessaging::*;

/// How long dragged items stay over a tab until it opens.
const DWELL: Duration = Duration::from_millis(450);

impl App {
    /// The Space of a tab, by its place in the row.
    pub fn tab(&self, key: isize, n: usize) -> Option<String> {
        let v = self.view(key)?;
        self.layout.tabs(&v.id).get(n).map(|s| s.id.clone())
    }

    /// The tab at a point on the screen, if it isn't in front.
    fn tab_at(&self, (x, y): (i32, i32)) -> Option<String> {
        let v = self.views.iter().find(|v| v.rect.contains(x, y))?;
        let dip = |d: i32| d as f64 / v.scale;
        match geometry::zone_at(&self.header(v), dip(v.rect.w), dip(v.rect.h), dip(x - v.rect.x), dip(y - v.rect.y)) {
            Zone::Tab(n) => self.tab(v.key, n).filter(|id| *id != v.id),
            _ => None,
        }
    }

    /// Something is dragged at this point. A tab opens after a moment, or right away with a drop on it.
    /// Returns whether one did.
    pub fn over_tab(&mut self, now: (i32, i32), dropped: bool) -> bool {
        let Some(id) = self.tab_at(now) else {
            self.dwell = None;
            return false;
        };
        let since = self.dwell.take().filter(|d| d.0 == id).map_or_else(Instant::now, |d| d.1);
        if !dropped && since.elapsed() < DWELL {
            self.dwell = Some((id, since));
            return false;
        }
        self.bring(&id);
        true
    }

    /// Shows a Space in front of the others at its place. The windows stay, so a drag goes on.
    pub fn bring(&mut self, id: &str) {
        let Some(s) = self.layout.space(id).filter(|s| !s.hidden && !self.layout.is_front(s)) else { return };
        let tabs = s.tabs.clone();
        self.end_rename(true);
        self.close_customize();
        let is_shown = |v: &View| self.layout.space(&v.id).is_some_and(|s| s.tabs == tabs);
        let shown = self.views.iter().position(is_shown);
        self.layout.bring(id);
        if let Some(v) = shown.map(|i| &mut self.views[i]) {
            (v.id, v.scroll, v.filter) = (id.into(), 0, None);
            let key = v.key;
            self.load_own();
            self.cut_grip(key);
            self.redraw(key);
        }
        if !self.items.is_carrying() {
            self.place_items();
        }
        self.save();
    }

    /// Puts a Space at the place of another one, as a tab.
    fn join(&mut self, id: &str, to: &str) {
        self.step(|a| a.layout.join(id, to));
        self.arrange_tabs();
    }

    /// Gives a Space a place of its own again, as close as there is room.
    fn split(&mut self, id: &str) {
        let Some((space, m)) = self.layout.space(id).and_then(|s| Some((s.clone(), self.monitor(&s.monitor_id)?.clone()))) else { return };
        let mut taken: Vec<_> = self.layout.front_spaces().filter(|s| s.monitor_id == m.id).map(|s| s.bounds.clamp(m.width(), m.height())).collect();
        taken.extend(self.obstacles(&m));
        let Some(to) = geometry::nearest_free(space.bounds, m.width(), m.height(), &taken) else {
            return self.tell("There is no room for this Space on its own. Make the tabs smaller first, or move something away.");
        };
        self.step(|a| {
            a.layout.split(id);
            if let Some(s) = a.layout.space_mut(id) {
                (s.bounds, s.return_to) = (to, None);
            }
        });
        self.arrange_tabs();
    }

    fn arrange_tabs(&mut self) {
        self.save();
        self.sync(true);
        self.views.iter().for_each(|v| self.cut_grip(v.key));
        self.place_items();
        self.come_to_front();
    }

    /// Where items of a Space that goes away can't go, because other tabs stay there.
    pub fn stays_behind(&self, v: &View, gone: &[String]) -> Option<Rect> {
        self.layout.tabs(&v.id).iter().any(|s| !gone.contains(&s.id)).then_some(v.full)
    }
}

const SPLIT: usize = 300;
const JOIN: usize = 301;

fn others<'a>(l: &'a Layout, id: &str) -> Vec<&'a deskspace_core::layout::Space> {
    let tabs = l.space(id).map(|s| s.tabs.as_str()).unwrap_or_default();
    l.front_spaces().filter(|s| s.id != id && (tabs.is_empty() || s.tabs != tabs)).collect()
}

/// The menu to put a Space together with others. None if there is nothing to choose.
pub unsafe fn menu(l: &Layout, id: &str) -> Option<HMENU> {
    let (others, grouped) = (others(l, id), !l.tabs(id).is_empty());
    if others.is_empty() && !grouped {
        return None;
    }
    let menu = CreatePopupMenu().inspect_err(|e| log::add(&format!("Menu of tabs: {e}"))).ok()?;
    if grouped {
        _ = AppendMenuW(menu, MF_STRING, SPLIT, windows::core::w!("Take out of the tabs"));
        if !others.is_empty() {
            _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        }
    }
    for (i, s) in others.iter().enumerate() {
        let text = wide(&format!("Put together with \u{201C}{}\u{201D}", s.name.replace('&', "&&")));
        _ = AppendMenuW(menu, MF_STRING, JOIN + i, PCWSTR(text.as_ptr()));
    }
    Some(menu)
}

/// Does what was chosen in that menu. Returns false if it was not from there.
pub fn chosen(a: &mut App, id: &str, command: usize) -> bool {
    if command == SPLIT {
        a.split(id);
        return true;
    }
    let to = command.checked_sub(JOIN).and_then(|n| others(&a.layout, id).get(n).map(|s| s.id.clone()));
    to.inspect(|to| a.join(id, to)).is_some()
}
