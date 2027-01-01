//! Items that show in more than one Space: one Space has the item, and others only show it too.
use crate::layout::{Layout, Space};
use std::collections::HashSet;

impl Layout {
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
    use crate::history::{History, State};
    use crate::layout::Area;

    fn start() -> Layout {
        let space = |id: &str, x: f64, items: &[&str]| Space {
            id: id.into(), bounds: Area::new(x, 0.0, 200.0, 200.0), monitor_id: "m".into(), items: items.iter().map(|i| i.to_string()).collect(), ..Default::default()
        };
        Layout { spaces: vec![space("a", 0.0, &["1"]), space("b", 300.0, &["2"]), space("c", 600.0, &[])], ..Default::default() }
    }

    fn step(h: &mut History, l: &mut Layout, act: impl Fn(&mut Layout)) {
        let (before, spaces) = (State::of(l), l.spaces.clone());
        act(l);
        l.by_hand(&spaces);
        h.note(before, l);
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
