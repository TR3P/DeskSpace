//! Spaces that share one place, with a tab for each. Only one of them is in front. Also items that show in
//! more than one Space: one Space has the item, and others only show it too.
use crate::layout::{new_id, Layout, Space};
use std::collections::HashSet;

impl Layout {
    /// The Spaces that show together with this one, in order. Empty if it has its place alone.
    pub fn tabs(&self, id: &str) -> Vec<&Space> {
        let Some(s) = self.space(id).filter(|s| !s.tabs.is_empty()) else { return Vec::new() };
        let all: Vec<_> = self.shown_spaces().filter(|o| o.tabs == s.tabs).collect();
        if all.len() > 1 { all } else { Vec::new() }
    }

    /// Whether a Space that this profile shows is the one in front.
    pub fn is_front(&self, s: &Space) -> bool {
        let all = || self.shown_spaces().filter(|o| o.tabs == s.tabs);
        s.tabs.is_empty() || all().find(|o| o.front).or_else(|| all().next()).is_some_and(|o| o.id == s.id)
    }

    /// The Spaces that show now, without those behind another tab.
    pub fn front_spaces(&self) -> impl Iterator<Item = &Space> {
        self.shown_spaces().filter(|s| self.is_front(s))
    }

    /// Shows a Space in front of the others with the same place.
    pub fn bring(&mut self, id: &str) {
        self.follow_tabs();
        let Some(tabs) = self.space(id).map(|s| s.tabs.clone()).filter(|t| !t.is_empty()) else { return };
        self.spaces.iter_mut().filter(|s| s.tabs == tabs).for_each(|s| s.front = s.id == id);
    }

    /// Puts a Space at the place of another one, in front.
    pub fn join(&mut self, id: &str, to: &str) {
        if id == to || self.space(id).is_none() {
            return;
        }
        let Some(other) = self.space_mut(to) else { return };
        if other.tabs.is_empty() {
            (other.tabs, other.front) = (new_id(), true);
        }
        let tabs = other.tabs.clone();
        let from = self.spaces.iter().position(|s| s.id == id).unwrap_or_default();
        let mut s = self.spaces.remove(from);
        (s.tabs, s.front) = (tabs.clone(), false);
        // Its tab comes last.
        let at = self.spaces.iter().rposition(|o| o.tabs == tabs).map_or(self.spaces.len(), |i| i + 1);
        self.spaces.insert(at, s);
        self.bring(id);
    }

    /// Gives a Space a place of its own again. It still has to be moved there.
    pub fn split(&mut self, id: &str) {
        self.follow_tabs();
        if let Some(s) = self.space_mut(id) {
            (s.tabs, s.front) = (String::new(), false);
        }
        self.follow_tabs();
    }

    /// Those behind have the same place as the one in front. One that is left alone has no tabs.
    pub fn follow_tabs(&mut self) {
        let all: HashSet<_> = self.spaces.iter().map(|s| s.tabs.clone()).filter(|t| !t.is_empty()).collect();
        for tabs in all {
            let front = self.front_spaces().find(|s| s.tabs == tabs).map(|s| (s.place(), s.collapsed, s.locked));
            let alone = self.spaces.iter().filter(|s| s.tabs == tabs).count() < 2;
            for s in self.spaces.iter_mut().filter(|s| s.tabs == tabs) {
                if alone {
                    (s.tabs, s.front) = (String::new(), false);
                } else if let Some((place, collapsed, locked)) = &front {
                    s.set_place(place.clone());
                    (s.collapsed, s.locked) = (*collapsed, *locked);
                }
            }
        }
    }

    /// Shows an item in one more Space. If no Space has it yet, this one does then.
    pub fn show_also(&mut self, id: &str, name: &str) {
        if let Some(s) = self.space_mut(id).filter(|s| !s.has(name)) {
            s.also.push(name.into());
        }
        self.settle_also();
    }

    /// One Space has each item that shows in several. When it was taken out of that one, the next one has it.
    pub fn settle_also(&mut self) {
        if self.spaces.iter().all(|s| s.also.is_empty()) {
            return;
        }
        let mut had: HashSet<String> = self.members().cloned().collect();
        for s in &mut self.spaces {
            for name in std::mem::take(&mut s.also) {
                if name.is_empty() || s.has(&name) {
                    continue;
                }
                if had.insert(name.clone()) {
                    self.loose.retain(|l| l.name != name);
                    s.items.push(name);
                } else {
                    s.also.push(name);
                }
            }
        }
    }
}

impl Space {
    /// Whether an item is in it, or shows in it too.
    pub fn has(&self, name: &str) -> bool {
        self.items.iter().chain(&self.also).any(|i| i == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{reconcile, visible, Screen};
    use crate::history::{History, State};
    use crate::layout::Area;
    use crate::profiles::{Profile, EVERYTHING};

    fn start() -> Layout {
        let space = |id: &str, x: f64, items: &[&str]| Space {
            id: id.into(), bounds: Area::new(x, 0.0, 200.0, 200.0), monitor_id: "m".into(), items: items.iter().map(|i| i.to_string()).collect(), ..Default::default()
        };
        Layout { spaces: vec![space("a", 0.0, &["1"]), space("b", 300.0, &["2"]), space("c", 600.0, &[])], ..Default::default() }
    }

    fn screen() -> Vec<Screen> {
        vec![Screen { id: "m".into(), width: 1000.0, height: 600.0, primary: true }]
    }

    fn seen(l: &Layout) -> Vec<String> {
        visible(l, &screen()[0]).into_iter().map(|v| v.0).collect()
    }

    fn step(h: &mut History, l: &mut Layout, act: impl Fn(&mut Layout)) {
        let (before, spaces) = (State::of(l), l.spaces.clone());
        act(l);
        l.by_hand(&spaces);
        h.note(before, l);
    }

    #[test]
    fn tabs_share_a_place() {
        let (mut l, mut h) = (start(), History::default());
        step(&mut h, &mut l, |l| l.join("c", "a"));
        assert_eq!((seen(&l), l.tabs("a").iter().map(|s| s.id.as_str()).collect::<Vec<_>>()), (vec!["c".to_string(), "b".into()], vec!["a", "c"]));
        assert!(!reconcile(&mut l, &screen()));
        step(&mut h, &mut l, |l| l.space_mut("c").unwrap().bounds.y = 300.0);
        l.bring("a");
        assert_eq!((l.space("a").unwrap().bounds.y, seen(&l)), (300.0, vec!["a".to_string(), "b".into()]));
        // Back, whichever is in front now.
        h.undo(&mut l);
        assert_eq!((l.space("a").unwrap().bounds.y, l.space("c").unwrap().bounds.y), (0.0, 0.0));
        h.undo(&mut l);
        assert_eq!((l.space("c").unwrap().bounds.x, seen(&l).len(), l.tabs("a").len()), (600.0, 3, 0));
        h.redo(&mut l);
        assert_eq!((l.space("c").unwrap().bounds.x, l.tabs("a").len()), (0.0, 2));
        l.spaces.retain(|s| s.id != "c");
        l.follow_tabs();
        assert!(l.space("a").unwrap().tabs.is_empty() && seen(&l) == ["a", "b"]);
    }

    #[test]
    fn a_smaller_display_moves_them_together() {
        let mut l = start();
        l.join("c", "a");
        l.space_mut("c").unwrap().bounds.y = 400.0;
        l.follow_tabs();
        let small = [Screen { id: "m".into(), width: 1000.0, height: 500.0, primary: true }];
        assert!(reconcile(&mut l, &small));
        assert_eq!((l.space("a").unwrap().bounds, l.space("a").unwrap().bounds.y), (l.space("c").unwrap().bounds, 300.0));
    }

    #[test]
    fn a_profile_can_hide_the_tab_in_front() {
        let mut l = start();
        l.join("c", "a");
        let mut all = l.all_profiles();
        let mut p = Profile { id: "p".into(), spaces: all[0].spaces.clone(), ..Default::default() };
        p.show(l.space("c").unwrap(), false);
        all.push(p);
        l.use_profile(all, "p", &screen(), &|_| (0.0, 0.0));
        assert_eq!((seen(&l), l.tabs("a").len()), (vec!["a".to_string(), "b".into()], 0));
        l.use_profile(l.all_profiles(), EVERYTHING, &screen(), &|_| (0.0, 0.0));
        assert_eq!((seen(&l)[0].as_str(), l.tabs("a").len()), ("c", 2));
    }

    #[test]
    fn an_item_can_be_in_several() {
        let (mut l, mut h) = (start(), History::default());
        step(&mut h, &mut l, |l| l.show_also("b", "1"));
        l.show_also("a", "1");
        assert_eq!((l.space("a").unwrap().also.len(), &l.space("b").unwrap().also[..]), (0, &["1".to_string()][..]));
        let mut copy: Layout = serde_json::from_str(&serde_json::to_string(&l).unwrap()).unwrap();
        copy.normalize();
        assert_eq!(copy.spaces, l.spaces);
        // Without the first Space, the second one has it.
        step(&mut h, &mut l, |l| l.take_out(|n| n == "1"));
        assert_eq!((l.space("b").unwrap().items.len(), l.space("b").unwrap().also.len()), (2, 0));
        h.undo(&mut l);
        assert_eq!((&l.space("a").unwrap().items[..], &l.space("b").unwrap().also[..]), (&["1".to_string()][..], &["1".to_string()][..]));
        l.refer("1", "x");
        assert_eq!((l.space("a").unwrap().items[0].as_str(), l.space("b").unwrap().also[0].as_str()), ("x", "x"));
        h.refer("1", "x");
        h.undo(&mut l);
        assert!(l.space("b").unwrap().also.is_empty() && l.space("a").unwrap().has("x"));
        l.show_also("b", "x");
        l.leave(|n| n == "x");
        assert!(!l.spaces.iter().any(|s| s.has("x")));
    }
}
