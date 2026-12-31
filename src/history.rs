//! What can be undone: where items and Spaces are, and the names, looks and sorting of Spaces. Windows undoes what
//! happened to files. Both are kept in one order here.
use crate::layout::{Layout, LooseItem, Space};
use std::collections::HashSet;

/// How many steps are kept.
const LIMIT: usize = 100;

/// The part of a layout that can be undone.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct State(Layout);

impl State {
    pub fn of(l: &Layout) -> Self {
        Self(Layout { spaces: l.spaces.clone(), loose: l.loose.clone(), ..Default::default() })
    }

    fn is_same(&self, other: &State) -> bool {
        let (a, b) = (&self.0, &other.0);
        let same = |a: &Space, b: &Space| a.id == b.id && a.name == b.name && a.items == b.items && place(a) == place(b) && a.appearance == b.appearance && a.sort == b.sort && a.shows == b.shows && a.also == b.also && a.tabs == b.tabs;
        a.spaces.len() == b.spaces.len() && a.spaces.iter().zip(&b.spaces).all(|(a, b)| same(a, b))
            && a.loose.len() == b.loose.len() && a.loose.iter().all(|i| b.loose.contains(i))
    }
}

fn place(s: &Space) -> (crate::layout::Area, &String) {
    (s.bounds, &s.monitor_id)
}

#[derive(Clone, Debug, PartialEq)]
enum Step {
    /// The state before and after.
    Ours(Box<[State; 2]>),
    /// Windows did something with files.
    Files,
}

/// What an undo or redo comes down to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Turn {
    /// The layout was changed.
    Ours,
    /// It is up to Windows. Also if there is nothing of ours.
    Files,
}

#[derive(Default)]
pub struct History {
    past: Vec<Step>,
    future: Vec<Step>,
}

impl History {
    fn add(&mut self, step: Step) {
        self.future.clear();
        self.past.push(step);
        if self.past.len() > LIMIT {
            self.past.remove(0);
        }
    }

    /// Notes what the user did, if it changed something. Returns whether it did.
    pub fn note(&mut self, before: State, now: &Layout) -> bool {
        let after = State::of(now);
        let changed = !before.is_same(&after);
        if changed {
            self.add(Step::Ours(Box::new([before, after])));
        }
        changed
    }

    /// Adds a change to the step before, such as the name of a Space that was just drawn.
    pub fn extend(&mut self, now: &Layout) {
        if let Some(Step::Ours(s)) = self.past.last_mut() {
            s[1] = State::of(now);
        }
    }

    /// Notes that files were changed through Windows.
    pub fn note_files(&mut self) {
        self.add(Step::Files);
    }

    /// Follows a file with a new name.
    pub fn refer(&mut self, from: &str, to: &str) {
        for step in self.past.iter_mut().chain(&mut self.future) {
            if let Step::Ours(s) = step {
                s.iter_mut().for_each(|s| _ = s.0.refer(from, to));
            }
        }
    }

    pub fn undo(&mut self, now: &mut Layout) -> Turn {
        let Some(step) = self.past.pop() else { return Turn::Files };
        let turn = turn(&step, now, true);
        self.future.push(step);
        turn
    }

    pub fn redo(&mut self, now: &mut Layout) -> Turn {
        let Some(step) = self.future.pop() else { return Turn::Files };
        let turn = turn(&step, now, false);
        self.past.push(step);
        turn
    }
}

fn turn(step: &Step, now: &mut Layout, back: bool) -> Turn {
    let Step::Ours(s) = step else { return Turn::Files };
    let [before, after] = &**s;
    let (from, to) = if back { (&after.0, &before.0) } else { (&before.0, &after.0) };
    change(now, from, to);
    Turn::Ours
}

/// Makes the change between two layouts again on the current one. What else changed since stays, such as
/// new files, and Spaces that moved to another display.
fn change(now: &mut Layout, from: &Layout, to: &Layout) {
    now.spaces.retain(|s| from.space(&s.id).is_none() || to.space(&s.id).is_some());
    for (at, s) in to.spaces.iter().enumerate() {
        if from.space(&s.id).is_none() && now.space(&s.id).is_none() {
            now.spaces.insert(at.min(now.spaces.len()), Space { items: Vec::new(), ..s.clone() });
        }
    }
    let empty = Space { items: Vec::new(), ..Default::default() };
    for new in &to.spaces {
        let old = from.space(&new.id);
        if let Some(old) = old.filter(|o| place(o) != place(new)) {
            let blocked = now.spaces.iter().any(|s| {
                // Those that this step moves too are out of the way.
                let stays = from.space(&s.id).map(place) == to.space(&s.id).map(place);
                // So are other tabs at that place.
                let shares = !new.tabs.is_empty() && to.space(&s.id).is_some_and(|o| o.tabs == new.tabs);
                stays && !shares && s.id != old.id && s.monitor_id == new.monitor_id && s.bounds.intersects(&new.bounds)
            });
            if let Some(s) = now.space_mut(&new.id).filter(|_| !blocked) {
                s.set_place(new.place());
            }
        }
        let Some(s) = now.space_mut(&new.id) else { continue };
        let old = old.unwrap_or(&empty);
        if old.name != new.name {
            s.name.clone_from(&new.name);
        }
        if old.appearance != new.appearance {
            s.appearance = new.appearance.clone();
        }
        if old.tabs != new.tabs {
            (s.tabs, s.front) = (new.tabs.clone(), new.front);
        }
        if old.sort != new.sort {
            s.sort = new.sort;
        }
        if old.shows != new.shows {
            s.shows = new.shows.clone();
        }
    }
    let in_spaces = |l: &Layout| l.members().cloned().collect::<HashSet<_>>();
    let (before, after) = (in_spaces(from), in_spaces(to));
    for new in &to.spaces {
        let old = from.space(&new.id).unwrap_or(&empty);
        if old.items == new.items {
            continue;
        }
        now.take_out(|i| new.items.iter().any(|n| n == i));
        let Some(s) = now.space_mut(&new.id) else { continue };
        let later = std::mem::take(&mut s.items).into_iter().filter(|i| !before.contains(i) && !after.contains(i));
        s.items = new.items.iter().cloned().chain(later).collect();
    }
    let place_in = |l: &Layout, name: &str| l.loose.iter().find(|i| i.name == name).cloned();
    let moved: Vec<LooseItem> = to.loose.iter().filter(|i| place_in(from, &i.name).as_ref() != Some(i)).cloned().collect();
    now.loose.retain(|i| !moved.iter().any(|m| m.name == i.name) && !(after.contains(&i.name) && !before.contains(&i.name)));
    now.leave(|n| moved.iter().any(|m| m.name == n));
    now.loose.extend(moved);
    for new in &to.spaces {
        let old = from.space(&new.id).unwrap_or(&empty);
        let Some(s) = now.space_mut(&new.id).filter(|_| old.also != new.also) else { continue };
        s.also.retain(|i| !old.also.contains(i));
        s.also.extend(new.also.iter().cloned());
    }
    now.settle_also();
    now.follow_tabs();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::Area;

    fn space(id: &str, x: f64, items: &[&str]) -> Space {
        Space { id: id.into(), name: id.into(), bounds: Area::new(x, 0.0, 100.0, 100.0), monitor_id: "m".into(), items: items.iter().map(|i| i.to_string()).collect(), ..Default::default() }
    }

    fn loose(name: &str, x: f64) -> LooseItem {
        LooseItem { name: name.into(), monitor_id: "m".into(), x, y: 0.0 }
    }

    fn start() -> Layout {
        Layout { spaces: vec![space("a", 0.0, &["1", "2", "3"]), space("b", 200.0, &["4"])], loose: vec![loose("5", 400.0)], ..Default::default() }
    }

    fn items(l: &Layout) -> Vec<String> {
        l.spaces.iter().map(|s| s.items.concat()).collect()
    }

    /// Does something, and checks that undo and redo lead back and forth.
    fn check(act: impl Fn(&mut Layout)) {
        let (mut l, mut h) = (start(), History::default());
        let before = State::of(&l);
        act(&mut l);
        let after = State::of(&l);
        assert!(h.note(before.clone(), &l));
        for _ in 0..2 {
            assert_eq!(h.undo(&mut l), Turn::Ours);
            assert!(State::of(&l).is_same(&before), "{l:?}");
            assert_eq!(h.redo(&mut l), Turn::Ours);
            assert!(State::of(&l).is_same(&after), "{l:?}");
        }
    }

    #[test]
    fn each_step_goes_back_and_forth() {
        check(|l| l.spaces[0].items = vec!["3".into(), "1".into(), "2".into()]);
        check(|l| l.spaces[0].bounds.w = 150.0);
        check(|l| l.spaces[1].name = "c".into());
        check(|l| l.spaces[1].appearance.color = "#FF0000".into());
        check(|l| l.spaces[1].appearance.icon_size = Some(crate::layout::IconSize::Large));
        check(|l| {
            l.spaces[0].items.reverse();
            l.spaces[0].sort = Some(crate::layout::Sort::Name);
        });
        check(|l| l.spaces[1].items.push(l.loose.remove(0).name));
        check(|l| l.loose[0].x = 500.0);
        check(|l| l.spaces.push(space("c", 600.0, &[])));
        // Several items between Spaces.
        check(|l| {
            let moved: Vec<_> = l.spaces[0].items.drain(..2).collect();
            l.spaces[1].items.splice(0..0, moved);
        });
        check(|l| {
            let gone = l.spaces.remove(0);
            l.loose.extend(gone.items.iter().map(|i| loose(i, 700.0)));
        });
        // A file elsewhere, which has no other place.
        check(|l| l.spaces[0].items.push(r"C:\x".into()));
        check(|l| l.take_out(|i| i == "2"));
    }

    #[test]
    fn what_changed_since_stays() {
        let (mut l, mut h) = (start(), History::default());
        let before = State::of(&l);
        l.spaces[0].items = vec!["3".into(), "1".into()];
        l.spaces[1].items = vec!["4".into(), "2".into()];
        h.note(before, &l);
        // New files, one with another name, and another display.
        l.spaces[1].items.push("new".into());
        l.loose.push(loose("other", 900.0));
        l.refer("3", "three");
        h.refer("3", "three");
        l.spaces[0].monitor_id = "n".into();
        assert_eq!(h.undo(&mut l), Turn::Ours);
        assert_eq!(items(&l), ["12three", "4new"]);
        assert_eq!((l.loose.len(), l.spaces[0].monitor_id.as_str()), (2, "n"));
    }

    #[test]
    fn spaces_never_overlap_after_an_undo() {
        let (mut l, mut h) = (start(), History::default());
        let before = State::of(&l);
        l.spaces[0].bounds.x = 500.0;
        h.note(before, &l);
        l.spaces[1].bounds.x = 50.0;
        h.undo(&mut l);
        assert_eq!(l.spaces[0].bounds.x, 500.0);
        // Two that changed places in one step.
        let (mut l, mut h) = (start(), History::default());
        let before = State::of(&l);
        (l.spaces[0].bounds.x, l.spaces[1].bounds.x) = (200.0, 0.0);
        h.note(before, &l);
        h.undo(&mut l);
        assert_eq!((l.spaces[0].bounds.x, l.spaces[1].bounds.x), (0.0, 200.0));
    }

    #[test]
    fn files_are_up_to_windows() {
        let (mut l, mut h) = (start(), History::default());
        assert_eq!((h.undo(&mut l), h.redo(&mut l)), (Turn::Files, Turn::Files));
        let before = State::of(&l);
        assert!(!h.note(before.clone(), &l));
        l.spaces[0].name = "x".into();
        h.note(before.clone(), &l);
        l.spaces[0].name = "y".into();
        h.extend(&l);
        h.note_files();
        assert_eq!((h.undo(&mut l), h.undo(&mut l), l.spaces[0].name.as_str()), (Turn::Files, Turn::Ours, "a"));
        assert_eq!((h.redo(&mut l), h.redo(&mut l), l.spaces[0].name.as_str()), (Turn::Ours, Turn::Files, "y"));
        // Something new ends what could be done again.
        h.undo(&mut l);
        h.note_files();
        h.undo(&mut l);
        assert_eq!(h.redo(&mut l), Turn::Files);
        assert!(h.future.is_empty());
    }
}
