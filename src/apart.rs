//! Finds places for Spaces that cover others, such as those of test builds with tabs or profiles.
use crate::geometry::{nearest_free, Screen, MIN_HEIGHT, MIN_WIDTH};
use crate::layout::{Area, Layout, Space};

impl Layout {
    /// The Spaces that show. One without any room doesn't.
    pub fn shown_spaces(&self) -> impl Iterator<Item = &Space> {
        self.spaces.iter().filter(|s| !s.hidden)
    }

    /// Takes items out of the Spaces that show. They stay in others, where the user doesn't see them.
    pub fn leave(&mut self, is_taken: impl Fn(&str) -> bool) {
        for s in self.spaces.iter_mut().filter(|s| !s.hidden) {
            s.items.retain(|i| !is_taken(i));
            s.also.retain(|i| !is_taken(i));
        }
        self.settle_also();
    }

    /// Gives Spaces that were tabs or didn't show places of their own. Returns whether there were any.
    pub fn part_tabs(&mut self, screens: &[Screen], cell: &dyn Fn(&str) -> (f64, f64)) -> bool {
        let new: Vec<_> = self.spaces.iter_mut().filter_map(|s| std::mem::take(&mut s.parted).then(|| s.id.clone())).collect();
        if new.is_empty() {
            return false;
        }
        // A Space without a display goes to the main one, as in `reconcile`.
        if let Some(first) = screens.iter().find(|s| s.primary).or(screens.first()) {
            for s in self.spaces.iter_mut().filter(|s| s.monitor_id.trim().is_empty()) {
                s.monitor_id = first.id.clone();
            }
        }
        self.part(screens, &new, cell);
        // Smaller, if there is no room for all of it. Its items have a scrollbar then.
        for size in [0.75, 2.0 / 3.0] {
            let left: Vec<_> = self.spaces.iter_mut().filter(|s| s.hidden && new.contains(&s.id)).map(|s| {
                (s.bounds.w, s.bounds.h) = ((s.bounds.w * size).max(MIN_WIDTH), (s.bounds.h * size).max(MIN_HEIGHT));
                s.hidden = false;
                s.id.clone()
            }).collect();
            if !left.is_empty() {
                self.part(screens, &left, cell);
            }
        }
        true
    }

    /// Moves Spaces that cover others to the closest free place. Those in `last` make room for the others.
    /// One that fits nowhere is not shown, so its items don't disappear with it.
    fn part(&mut self, screens: &[Screen], last: &[String], cell: &dyn Fn(&str) -> (f64, f64)) {
        let mut order: Vec<_> = (0..self.spaces.len()).filter(|&i| !self.spaces[i].hidden).collect();
        order.sort_by_key(|&i| last.contains(&self.spaces[i].id));
        for (n, &i) in order.iter().enumerate() {
            let Some(t) = screens.iter().find(|t| t.id == self.spaces[i].monitor_id) else { continue };
            let others = order[..n].iter().map(|&k| &self.spaces[k]).filter(|o| !o.hidden && o.monitor_id == t.id);
            let taken: Vec<Area> = others.map(|o| o.bounds.clamp(t.width, t.height)).collect();
            let own = self.spaces[i].bounds.clamp(t.width, t.height);
            let mut kept = taken.clone();
            let (w, h) = cell(&t.id);
            let loose = self.loose.iter().filter(|l| l.monitor_id == t.id && w > 0.0);
            kept.extend(loose.map(|l| Area::new(l.x, l.y, w, h)));
            let in_way = if last.contains(&self.spaces[i].id) { &kept } else { &taken };
            if !in_way.iter().any(|o| o.intersects(&own)) {
                continue;
            }
            // Without room for that, it only keeps off the other Spaces.
            match nearest_free(own, t.width, t.height, &kept).or_else(|| nearest_free(own, t.width, t.height, &taken)) {
                Some(b) => self.spaces[i].bounds = b,
                None => self.spaces[i].hidden = true,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn space(id: &str, x: f64, items: &[&str]) -> Space {
        Space { id: id.into(), bounds: Area::new(x, 0.0, 100.0, 100.0), monitor_id: "m".into(), items: items.iter().map(|i| i.to_string()).collect(), ..Default::default() }
    }

    #[test]
    fn tabs_of_test_builds_come_apart() {
        let space = |id: &str, more: &str| format!(r#"{{"Id":"{id}","Name":"{id}","Bounds":{{"X":100,"Y":0,"W":200,"H":200}},"MonitorId":"m","Items":["{id}1"],"Gathered":true{more}}}"#);
        let spaces = [space("a", r#","Tabs":"t","Locked":true"#), space("b", r#","Tabs":"t","Front":true,"Locked":true"#), space("c", r#","Tabs":"t""#)];
        let text = format!(r#"{{"Containers":true,"Obstacles":true,"Spaces":[{}],"Loose":[{{"Name":"x","MonitorId":"m","X":300,"Y":0}}]}}"#, spaces.join(","));
        let mut l: Layout = serde_json::from_str(&text).unwrap();
        l.normalize();
        assert!(l.spaces.iter().map(|s| s.parted).eq([true, false, true]));
        let big = [Screen { id: "m".into(), width: 1000.0, height: 600.0, primary: true }];
        let small = [Screen { id: "m".into(), width: 420.0, height: 300.0, primary: true }];
        let shown = |l: &Layout| l.spaces.iter().filter(|s| !s.hidden).map(|s| s.bounds).collect::<Vec<_>>();
        for (screen, size, id) in [(&big, 200.0, "m"), (&small, 99.0, "m"), (&big, 200.0, "")] {
            let mut l = l.clone();
            l.spaces.iter_mut().for_each(|s| s.monitor_id = id.into());
            assert!(l.part_tabs(screen, &|_| (76.0, 100.0)));
            assert_eq!(l.space("b").unwrap().bounds, Area::new(100.0, 0.0, 200.0, 200.0));
            let all = shown(&l);
            assert!(all.len() == 3 && all.iter().all(|a| a.w >= size && !a.intersects(&Area::new(300.0, 0.0, 76.0, 100.0))), "{all:?}");
            assert!(all.iter().enumerate().all(|(i, a)| all[..i].iter().all(|b| !a.intersects(b))), "{all:?}");
            assert!(l.spaces.iter().all(|s| s.items.len() == 1));
            let saved = serde_json::to_string(&l).unwrap();
            assert!(!["Tabs", "Front", "Locked", "Parted"].iter().any(|f| saved.contains(f)));
            assert!(!l.part_tabs(screen, &|_| (76.0, 100.0)));
        }
    }

    #[test]
    fn only_web_links_made_here_go() {
        let mut l = Layout { spaces: vec![space("a", 0.0, &[r"C:\App\links\x.url", r"C:\App\Links2\y.url", r"C:\Desktop\Game.url"])], ..Default::default() };
        l.drop_links(r"C:\App\Links");
        assert_eq!(l.spaces[0].items, [r"C:\App\Links2\y.url", r"C:\Desktop\Game.url"]);
    }

    #[test]
    fn a_layout_with_profiles_shows_everything() {
        let spaces = [("a", 0, false), ("b", 50, true), ("c", 500, true)].map(|(id, x, hidden)| format!(
            r#"{{"Id":"{id}","Name":"{id}","Bounds":{{"X":{x},"Y":0,"W":200,"H":200}},"MonitorId":"m","Items":["{id}1"],"Gathered":true,"Hidden":{hidden}}}"#));
        let text = format!(r#"{{"Containers":true,"Obstacles":true,"TextSize":"Large","Spaces":[{}],"NoLoose":true,"Profile":"w","FirstProfile":"w","Profiles":[{{"Id":"all"}},{{"Id":"w"}}],
            "Loose":[{{"Name":"b1","MonitorId":"m","X":300,"Y":0}},{{"Name":"x","MonitorId":"m","X":800,"Y":0}}]}}"#, spaces.join(","));
        let mut l: Layout = serde_json::from_str(&text).unwrap();
        l.normalize();
        assert!(l.part_tabs(&[Screen { id: "m".into(), width: 1000.0, height: 600.0, primary: true }], &|_| (76.0, 100.0)));
        assert_eq!(l.shown_spaces().count(), 3);
        // What showed stays where it was, and so does what is in no other Space's way.
        assert_eq!((l.spaces[0].bounds, l.spaces[2].bounds.x), (Area::new(0.0, 0.0, 200.0, 200.0), 500.0));
        assert!(!l.spaces[1].bounds.intersects(&l.spaces[0].bounds) && !l.spaces[1].bounds.intersects(&l.spaces[2].bounds));
        assert!(l.loose.len() == 1 && l.loose[0].name == "x" && l.loose[0].x == 800.0);
        let saved = serde_json::to_string(&l).unwrap();
        assert!(!["Profile", "NoLoose", "Hidden", "TextSize"].iter().any(|f| saved.contains(f)));
    }

    #[test]
    fn items_of_hidden_spaces_stay_in_them() {
        let mut l = Layout { spaces: vec![space("a", 0.0, &["1"]), Space { hidden: true, ..space("b", 200.0, &["2"]) }], ..Default::default() };
        l.leave(|i| i == "2" || i == "1");
        assert_eq!((l.spaces[0].items.len(), l.spaces[1].items.len()), (0, 1));
    }
}
