//! Profiles: other places for the same Spaces and items, and which of them show. What is in a Space is
//! the same in all of them. The profile in use is the layout itself, and the others are kept beside it.
use crate::geometry::{nearest_free, reconcile, Screen};
use crate::layout::{new_id, Area, Layout, LooseItem, Place, Space};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// The ID of the first profile. It always shows everything, so there is a way back from all others.
pub const EVERYTHING: &str = "all";
/// Each has a digit in the menu.
pub const MOST: usize = 9;

/// How a profile shows a Space.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct Kept {
    pub id: String,
    pub place: Place,
    pub collapsed: bool,
    pub list: bool,
    pub hidden: bool,
}

impl Kept {
    fn of(s: &Space) -> Self {
        Self { id: s.id.clone(), place: s.place(), collapsed: s.collapsed, list: s.list, hidden: s.hidden }
    }
}

#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub spaces: Vec<Kept>,
    pub loose: Vec<LooseItem>,
    /// Items outside of Spaces don't show.
    pub no_loose: bool,
    /// The paths of apps. It is used while one of them is open.
    pub apps: Vec<String>,
}

impl Profile {
    pub fn is_everything(&self) -> bool {
        self.id == EVERYTHING
    }

    pub fn shows(&self, space: &str) -> bool {
        // A Space that was made since is only in the profile it was made in.
        self.is_everything() || self.spaces.iter().any(|k| k.id == space && !k.hidden)
    }

    /// Shows a Space or not. One without a place here starts from the one in `layout`.
    pub fn show(&mut self, space: &Space, on: bool) {
        match self.spaces.iter_mut().find(|k| k.id == space.id) {
            Some(k) => k.hidden = !on,
            None => self.spaces.push(Kept { hidden: !on, ..Kept::of(space) }),
        }
    }
}

/// The file name of an app, to compare it.
pub fn app_name(path: &str) -> String {
    path.rsplit('\\').next().unwrap_or(path).to_lowercase()
}

impl Layout {
    /// The Spaces that show in this profile.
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

    /// The ID of the profile in use.
    pub fn profile_id(&self) -> &str {
        if self.profiles.iter().any(|p| p.id == self.profile) { &self.profile } else { EVERYTHING }
    }

    fn snapshot(&self, p: &Profile) -> Profile {
        Profile { spaces: self.spaces.iter().map(Kept::of).collect(), loose: self.loose.clone(), no_loose: self.no_loose, ..p.clone() }
    }

    /// All profiles as they are now. There is always at least the one with everything.
    pub fn all_profiles(&self) -> Vec<Profile> {
        let mut all = self.profiles.clone();
        if !all.iter().any(Profile::is_everything) {
            all.insert(0, Profile { id: EVERYTHING.into(), name: "Everything".into(), ..Default::default() });
        }
        let now = self.profile_id().to_string();
        for p in all.iter_mut().filter(|p| p.id == now) {
            *p = self.snapshot(p);
        }
        all
    }

    /// Changes to a profile. `all` are the profiles as they should be, with the current one up to date.
    /// `cell` is the size of an item on a display, so a Space that is new here keeps off those outside.
    pub fn use_profile(&mut self, all: Vec<Profile>, id: &str, screens: &[Screen], cell: &dyn Fn(&str) -> (f64, f64)) {
        let Some(p) = all.iter().find(|p| p.id == id).or(all.iter().find(|p| p.is_everything())).cloned() else { return };
        // Alone, it is just the layout.
        self.profiles = if all.len() > 1 { all } else { Vec::new() };
        self.profile = if self.profiles.is_empty() { String::new() } else { p.id.clone() };
        let everything = p.is_everything();
        let mut new = Vec::new();
        for s in &mut self.spaces {
            match p.spaces.iter().find(|k| k.id == s.id) {
                Some(k) => {
                    s.set_place(k.place.clone());
                    (s.collapsed, s.list) = (k.collapsed, k.list);
                    s.hidden = k.hidden && !everything;
                }
                None => {
                    s.hidden = !everything;
                    new.push(s.id.clone());
                }
            }
        }
        self.no_loose = p.no_loose && !everything;
        let inside: HashSet<_> = self.shown_spaces().flat_map(|s| s.items.iter().chain(&s.also).cloned()).collect();
        self.loose = p.loose.into_iter().filter(|l| !inside.contains(&l.name)).collect();
        self.follow_tabs();
        reconcile(self, screens);
        self.part(screens, &new, cell);
    }

    /// Moves Spaces that cover others to the closest free place. Those in `last` make room for the others.
    /// One that fits nowhere is not shown, so its items don't disappear with it.
    fn part(&mut self, screens: &[Screen], last: &[String], cell: &dyn Fn(&str) -> (f64, f64)) {
        let mut order: Vec<_> = (0..self.spaces.len()).filter(|&i| !self.spaces[i].hidden && self.is_front(&self.spaces[i])).collect();
        order.sort_by_key(|&i| last.contains(&self.spaces[i].id));
        for (n, &i) in order.iter().enumerate() {
            let Some(t) = screens.iter().find(|t| t.id == self.spaces[i].monitor_id) else { continue };
            let others = order[..n].iter().map(|&k| &self.spaces[k]).filter(|o| !o.hidden && o.monitor_id == t.id);
            let taken: Vec<Area> = others.map(|o| o.bounds.clamp(t.width, t.height)).collect();
            let own = self.spaces[i].bounds.clamp(t.width, t.height);
            let mut kept = taken.clone();
            if last.contains(&self.spaces[i].id) && !self.no_loose {
                let (w, h) = cell(&t.id);
                let loose = self.loose.iter().filter(|l| l.monitor_id == t.id && w > 0.0);
                kept.extend(loose.map(|l| Area::new(l.x, l.y, w, h)));
            }
            if !kept.iter().any(|o| o.intersects(&own)) {
                continue;
            }
            // Without room for that, it only keeps off the other Spaces.
            match nearest_free(own, t.width, t.height, &kept).or_else(|| nearest_free(own, t.width, t.height, &taken)) {
                Some(b) => self.spaces[i].bounds = b,
                None => self.spaces[i].hidden = true,
            }
        }
        self.follow_tabs();
    }
}

/// Changes the profile for apps that open and close.
#[derive(Default)]
pub struct Trigger {
    /// The profiles whose apps were open at the last look.
    open: Vec<String>,
    /// What to go back to, and from which one.
    back: Option<(String, String)>,
}

impl Trigger {
    /// The user picked a profile, so nothing changes that until another app opens.
    pub fn picked(&mut self) {
        self.back = None;
    }

    /// Returns the profile to change to. `running` are the file names of all apps, in lower case.
    pub fn look(&mut self, l: &Layout, running: &HashSet<String>) -> Option<String> {
        let is_open = |id: &str| l.profiles.iter().any(|p| p.id == id && p.apps.iter().any(|a| running.contains(&app_name(a))));
        let open: Vec<_> = l.profiles.iter().filter(|p| is_open(&p.id)).map(|p| p.id.clone()).collect();
        let new = open.iter().find(|p| !self.open.contains(p)).cloned();
        self.open = open;
        let now = l.profile_id().to_string();
        if let Some(to) = new {
            if to == now {
                return None;
            }
            // Through several, it goes back to the one that the user picked.
            let first = self.back.take().filter(|b| b.1 == now).map_or(now, |b| b.0);
            self.back = Some((first, to.clone()));
            return Some(to);
        }
        let (before, during) = self.back.clone()?;
        if during != now {
            self.back = None;
            return None;
        }
        if is_open(&during) {
            return None;
        }
        self.back = None;
        l.profiles.iter().any(|p| p.id == before).then_some(before)
    }
}

pub fn new_profile(name: &str) -> Profile {
    Profile { id: new_id(), name: name.into(), ..Default::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn space(id: &str, x: f64, items: &[&str]) -> Space {
        Space { id: id.into(), bounds: Area::new(x, 0.0, 100.0, 100.0), monitor_id: "m".into(), items: items.iter().map(|i| i.to_string()).collect(), ..Default::default() }
    }

    fn screen() -> Vec<Screen> {
        vec![Screen { id: "m".into(), width: 1000.0, height: 600.0, primary: true }]
    }

    fn start() -> Layout {
        let loose = LooseItem { name: "3".into(), monitor_id: "m".into(), x: 500.0, y: 0.0 };
        Layout { spaces: vec![space("a", 0.0, &["1"]), space("b", 200.0, &["2"])], loose: vec![loose], ..Default::default() }
    }

    /// Adds a profile that shows only one Space, and goes there.
    fn work(l: &mut Layout) -> String {
        let mut all = l.all_profiles();
        let mut p = Profile { spaces: all[0].spaces.clone(), loose: all[0].loose.clone(), ..new_profile("Work") };
        p.show(&l.spaces[1], false);
        let id = p.id.clone();
        all.push(p);
        l.use_profile(all, &id, &screen(), &|_| (75.0, 90.0));
        id
    }

    #[test]
    fn each_profile_keeps_its_places() {
        let mut l = start();
        let id = work(&mut l);
        assert_eq!((l.profile_id(), l.spaces[0].hidden, l.spaces[1].hidden), (id.as_str(), false, true));
        l.spaces[0].bounds.x = 700.0;
        l.spaces[0].items.push("3".into());
        l.loose = vec![LooseItem { name: "2".into(), monitor_id: "m".into(), x: 5.0, y: 5.0 }];
        l.use_profile(l.all_profiles(), EVERYTHING, &screen(), &|_| (75.0, 90.0));
        assert_eq!((l.spaces[0].bounds.x, l.spaces[1].hidden), (0.0, false));
        assert!(l.loose.is_empty(), "it went into a Space meanwhile");
        l.use_profile(l.all_profiles(), &id, &screen(), &|_| (75.0, 90.0));
        assert_eq!((l.spaces[0].bounds.x, l.loose[0].name.as_str()), (700.0, "2"));
        let mut copy: Layout = serde_json::from_str(&serde_json::to_string(&l).unwrap()).unwrap();
        copy.normalize();
        assert_eq!((copy.loose, copy.profiles, copy.spaces[1].hidden), (l.loose.clone(), l.profiles.clone(), true));
    }

    #[test]
    fn items_of_hidden_spaces_stay_in_them() {
        let mut l = start();
        work(&mut l);
        l.leave(|i| i == "2" || i == "1");
        assert_eq!((l.spaces[0].items.len(), l.spaces[1].items.len()), (0, 1));
    }

    #[test]
    fn a_new_space_shows_in_everything() {
        let mut l = start();
        let id = work(&mut l);
        // Where one is that doesn't show here.
        l.spaces.push(space("d", 480.0, &[]));
        l.spaces.push(space("c", 210.0, &["4"]));
        l.use_profile(l.all_profiles(), EVERYTHING, &screen(), &|_| (75.0, 90.0));
        assert!(!l.spaces[3].hidden && !l.spaces[3].bounds.intersects(&l.spaces[1].bounds) && l.spaces[1].bounds.x == 200.0);
        assert!(!l.spaces[2].bounds.intersects(&Area::new(500.0, 0.0, 75.0, 90.0)), "an item is there");
        let all = l.all_profiles();
        assert!(all[1].shows("c") && !all[1].shows("b"));
        l.spaces.push(space("e", 400.0, &[]));
        l.use_profile(l.all_profiles(), &id, &screen(), &|_| (75.0, 90.0));
        assert!(l.spaces[4].hidden);
        // No room at all.
        l.spaces[1].bounds = Area::new(0.0, 0.0, 1000.0, 600.0);
        l.spaces[1].hidden = false;
        l.use_profile(l.all_profiles(), &id, &screen(), &|_| (75.0, 90.0));
        assert_eq!(l.spaces.iter().map(|s| s.hidden).collect::<Vec<_>>(), [false, true, false, false, true]);
    }

    #[test]
    fn without_others_nothing_is_saved() {
        let mut l = start();
        work(&mut l);
        let mut all = l.all_profiles();
        all.pop();
        l.use_profile(all, "gone", &screen(), &|_| (75.0, 90.0));
        assert!(l.profiles.is_empty() && l.profile.is_empty() && !l.spaces[1].hidden);
        let text = serde_json::to_string(&start()).unwrap();
        assert!(!text.contains("rofile") && !text.contains("Hidden") && !text.contains("NoLoose"));
    }

    #[test]
    fn two_displays_and_one_that_goes_away() {
        let main = Screen { id: "main".into(), width: 2560.0, height: 1392.0, primary: true };
        let left = Screen { id: "left".into(), width: 1920.0, height: 1032.0, primary: false };
        let both = [main.clone(), left.clone()];
        let cell = |_: &str| (76.0, 100.0);
        let mut l = start();
        l.spaces.push(space("c", 2200.0, &[]));
        l.spaces.iter_mut().for_each(|s| s.monitor_id = "main".into());
        l.loose[0].monitor_id = "left".into();
        let everything = l.clone();
        let id = {
            let mut all = l.all_profiles();
            let p = Profile { spaces: all[0].spaces.clone(), loose: all[0].loose.clone(), ..new_profile("Work") };
            all.push(p.clone());
            l.use_profile(all, &p.id, &both, &cell);
            p.id
        };
        // Work has one Space on the left display.
        (l.spaces[2].monitor_id, l.spaces[2].bounds) = ("left".into(), Area::new(1700.0, 800.0, 200.0, 200.0));
        l.loose[0].monitor_id = "main".into();
        let work = l.clone();
        let places = |l: &Layout| (l.spaces.iter().map(|s| s.place()).collect::<Vec<_>>(), l.loose.clone());
        for _ in 0..2 {
            l.use_profile(l.all_profiles(), EVERYTHING, &both, &cell);
            assert_eq!(places(&l), places(&everything));
            l.use_profile(l.all_profiles(), &id, &both, &cell);
            assert_eq!(places(&l), places(&work));
        }
        // The left one is unplugged, once in each profile, and both are used meanwhile.
        for first in [EVERYTHING, &id] {
            l.use_profile(l.all_profiles(), first, &both, &cell);
            reconcile(&mut l, std::slice::from_ref(&main));
            for p in [&id, EVERYTHING, &id] {
                l.use_profile(l.all_profiles(), p, std::slice::from_ref(&main), &cell);
                assert!(l.spaces.iter().all(|s| s.monitor_id == "main" && !s.hidden));
                assert!(!l.spaces[2].bounds.intersects(&l.spaces[0].bounds) && !l.spaces[2].bounds.intersects(&l.spaces[1].bounds));
            }
            reconcile(&mut l, &both);
            for (p, was) in [(EVERYTHING, &everything), (&id, &work)] {
                l.use_profile(l.all_profiles(), p, &both, &cell);
                assert_eq!(places(&l), places(was), "{first} {p}");
            }
        }
        // A tab goes along to the other display, and back after it was away.
        l.join("a", "c");
        l.use_profile(l.all_profiles(), &id, std::slice::from_ref(&main), &cell);
        assert!(l.spaces.iter().all(|s| s.monitor_id == "main"));
        reconcile(&mut l, &both);
        let at = |id: &str| l.space(id).unwrap().place();
        assert_eq!((at("a"), at("c").bounds), (at("c"), Area::new(1700.0, 800.0, 200.0, 200.0)));
        assert_eq!(at("a").monitor_id, "left");
    }

    #[test]
    fn apps_change_the_profile_and_back() {
        let mut l = start();
        let id = work(&mut l);
        l.profiles[1].apps = vec![r"C:\Games\Run.exe".into()];
        l.use_profile(l.all_profiles(), EVERYTHING, &screen(), &|_| (75.0, 90.0));
        let (none, open) = (HashSet::new(), HashSet::from(["run.exe".to_string()]));
        let mut t = Trigger::default();
        assert_eq!(t.look(&l, &none), None);
        assert_eq!(t.look(&l, &open).as_deref(), Some(id.as_str()));
        l.use_profile(l.all_profiles(), &id, &screen(), &|_| (75.0, 90.0));
        assert_eq!(t.look(&l, &open), None);
        assert_eq!(t.look(&l, &none).as_deref(), Some(EVERYTHING));
        // The user picked another one while it was open.
        l.use_profile(l.all_profiles(), EVERYTHING, &screen(), &|_| (75.0, 90.0));
        assert_eq!(t.look(&l, &open).as_deref(), Some(id.as_str()));
        l.use_profile(l.all_profiles(), &id, &screen(), &|_| (75.0, 90.0));
        t.picked();
        l.use_profile(l.all_profiles(), EVERYTHING, &screen(), &|_| (75.0, 90.0));
        assert_eq!((t.look(&l, &open), t.look(&l, &none)), (None, None));
    }
}
