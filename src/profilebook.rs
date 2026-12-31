//! The window for profiles: what it holds, where each control is, and how it looks. The window around it
//! is in `win`. Nothing changes until it is saved.
use crate::access::{self, About, Node};
use crate::layout::{Area, Layout, Space};
use crate::panel::{draw_button, draw_close, draw_cross, draw_tick, step, Align, Button, DrawText, Text};
use crate::theme::Theme;
use crate::profiles::{new_profile, Profile, MOST};
use crate::raster::Canvas;

pub const WIDTH: f64 = 640.0;
pub const HEIGHT: f64 = 520.0;
/// The part at the top that the window can be dragged by.
pub const TITLE: f64 = 48.0;
const LEFT: f64 = 20.0;
/// Where the part about one profile starts.
const X: f64 = 236.0;
const INNER: f64 = WIDTH - X - LEFT;
const ROWS: usize = 6;
const ROW: f64 = 28.0;
const LIST: Area = Area { x: X, y: 138.0, w: INNER, h: ROWS as f64 * ROW };
pub const MOST_APPS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Close,
    Pick(usize),
    Add,
    Name,
    /// The items outside of Spaces come first, then the Spaces.
    Show(usize),
    AddApp,
    RemoveApp(usize),
    Delete,
    First,
    Cancel,
    Save,
}

pub struct Book {
    pub all: Vec<Profile>,
    /// The one that is changed now.
    pub at: usize,
    spaces: Vec<Space>,
    /// The ID of the profile to start with. Empty for the last one.
    pub first: String,
    top: usize,
    pub hot: Option<Control>,
    pub focus: Option<Control>,
    pub dark: bool,
}

impl Book {
    pub fn new(l: &Layout, dark: bool) -> Self {
        let all = l.all_profiles();
        let at = all.iter().position(|p| p.id == l.profile_id()).unwrap_or(0);
        Self { all, at, spaces: l.spaces.clone(), first: l.first_profile.clone(), top: 0, hot: None, focus: None, dark }
    }

    pub fn now(&self) -> &Profile {
        &self.all[self.at]
    }

    fn is_fixed(&self) -> bool {
        self.now().is_everything()
    }

    pub fn pick(&mut self, n: usize) {
        if n < self.all.len() {
            (self.at, self.top) = (n, 0);
        }
    }

    /// Adds a profile that starts like the current one, or without any icons.
    pub fn add(&mut self, clean: bool) {
        if self.all.len() >= MOST {
            return;
        }
        let base = if clean { "Clean" } else { "New profile" };
        let names = (1..).map(|n| if n == 1 { base.to_string() } else { format!("{base} {n}") });
        let name = names.into_iter().find(|n| self.all.iter().all(|p| p.name != *n)).unwrap_or_default();
        let from = self.now().clone();
        let mut new = Profile { spaces: from.spaces, loose: from.loose, no_loose: from.no_loose || clean, ..new_profile(&name) };
        for s in self.spaces.iter().filter(|_| clean) {
            new.show(s, false);
        }
        self.all.push(new);
        self.pick(self.all.len() - 1);
    }

    pub fn delete(&mut self) {
        if !self.is_fixed() {
            let gone = self.all.remove(self.at);
            if self.first == gone.id {
                self.first.clear();
            }
            self.pick(self.at.saturating_sub(1));
        }
    }

    pub fn rename(&mut self, name: &str) {
        if !self.is_fixed() && !name.trim().is_empty() {
            self.all[self.at].name = name.trim().into();
        }
    }

    pub fn add_app(&mut self, path: String) {
        let p = &mut self.all[self.at];
        if p.apps.len() < MOST_APPS && !p.apps.iter().any(|a| a.eq_ignore_ascii_case(&path)) {
            p.apps.push(path);
        }
    }

    /// Shows a Space or the items outside, or not.
    pub fn turn(&mut self, n: usize) {
        if self.is_fixed() {
            return;
        }
        let p = &mut self.all[self.at];
        match n.checked_sub(1) {
            None => p.no_loose = !p.no_loose,
            Some(i) => {
                if let Some(s) = self.spaces.get(i) {
                    let on = !p.shows(&s.id);
                    p.show(s, on);
                }
            }
        }
    }

    pub fn scroll(&mut self, by: isize) {
        self.top = self.top.saturating_add_signed(by).min((self.spaces.len() + 1).saturating_sub(ROWS));
    }

    /// All controls that can be used now, in keyboard order.
    pub fn controls(&self) -> Vec<Control> {
        let mut out: Vec<_> = (0..self.all.len()).map(Control::Pick).collect();
        if self.all.len() < MOST {
            out.push(Control::Add);
        }
        if !self.is_fixed() {
            out.push(Control::Name);
            out.extend((self.top..(self.spaces.len() + 1).min(self.top + ROWS)).map(Control::Show));
            out.extend((0..self.now().apps.len()).map(Control::RemoveApp));
            if self.now().apps.len() < MOST_APPS {
                out.push(Control::AddApp);
            }
            out.push(Control::Delete);
        }
        if self.all.len() > 1 {
            out.push(Control::First);
        }
        out.extend([Control::Cancel, Control::Save, Control::Close]);
        out
    }

    pub fn area(&self, c: Control) -> Area {
        let foot = HEIGHT - 48.0;
        match c {
            Control::Close => Area::new(WIDTH - 42.0, 10.0, 30.0, 30.0),
            Control::Pick(n) => Area::new(LEFT, 62.0 + 34.0 * n as f64, 196.0, 32.0),
            Control::Add => Area::new(LEFT, 66.0 + 34.0 * self.all.len() as f64, 196.0, 32.0),
            Control::Name => Area::new(X, 62.0, INNER - 100.0, 32.0),
            Control::Delete => Area::new(X + INNER - 88.0, 62.0, 88.0, 32.0),
            Control::Show(n) => Area::new(LIST.x, LIST.y + (n as f64 - self.top as f64) * ROW, LIST.w, ROW),
            Control::RemoveApp(n) => Area::new(X + INNER - 30.0, 356.0 + 28.0 * n as f64, 30.0, 26.0),
            Control::AddApp => Area::new(X + INNER - 120.0, 318.0, 120.0, 32.0),
            Control::First => Area::new(X - 74.0, foot, 176.0, 32.0),
            Control::Cancel => Area::new(WIDTH - LEFT - 192.0, foot, 92.0, 32.0),
            Control::Save => Area::new(WIDTH - LEFT - 92.0, foot, 92.0, 32.0),
        }
    }

    /// Where the text box for the name goes, inside its frame.
    pub fn text_area(&self) -> Option<Area> {
        let a = self.area(Control::Name);
        (!self.is_fixed()).then(|| Area::new(a.x + 10.0, a.y + 7.0, a.w - 20.0, 19.0))
    }

    /// The choices for the start, with their IDs.
    pub fn firsts(&self) -> Vec<(String, String)> {
        let all = self.all.iter().map(|p| (p.id.clone(), p.name.clone()));
        [(String::new(), "The last one".to_string())].into_iter().chain(all).collect()
    }

    pub fn hit(&self, x: f64, y: f64) -> Option<Control> {
        self.controls().into_iter().find(|&c| self.area(c).contains(x, y))
    }

    pub fn step_focus(&mut self, by: isize) {
        self.focus = Some(step(&self.controls(), self.focus, by));
    }

    /// What a screen reader learns about the window.
    pub fn nodes(&self) -> Vec<Node> {
        let p = self.now();
        let about = |c: Control| Some(match c {
            Control::Close => About::named("Close"),
            Control::Pick(n) => About::named(format!("Profile {}", self.all[n].name)).choice(n == self.at),
            Control::Name => return None,
            Control::Show(0) => About::button().tick(!p.no_loose),
            Control::Show(n) => About::named(format!("Shows {}", self.spaces[n - 1].name)).tick(p.shows(&self.spaces[n - 1].id)),
            Control::RemoveApp(n) => About::named(format!("Remove the app {}", p.apps[n])),
            Control::Delete => About::named("Delete this profile"),
            Control::First => {
                let firsts = self.firsts();
                About::named(format!("When Desk Space starts: {}", firsts.iter().find(|f| f.0 == self.first).map_or("The last one", |f| &f.1)))
            }
            Control::Add | Control::AddApp | Control::Cancel | Control::Save => About::button(),
        });
        access::nodes((WIDTH, HEIGHT), self.controls(), self.focus, |c| self.area(c), about, |c, ink| self.draw(c, ink))
    }

    pub fn draw(&self, c: &mut Canvas, ink: &mut dyn DrawText) {
        let t = &Theme::of(self.dark);
        let text = Text { size: 14.0, bold: false, color: t.text, align: Align::Left };
        let note = Text { size: 12.0, color: t.muted, ..text };
        let hot = |control| self.hot == Some(control);
        let button = |c: &mut Canvas, ink: &mut dyn DrawText, control, title: &str, opens| {
            draw_button(c, ink, t, self.area(control), title, Button { opens, main: control == Control::Save, hot: hot(control) });
        };
        c.fill_round(t.back, Area::new(-2.0, -2.0, WIDTH + 4.0, HEIGHT + 4.0), 0.0);
        ink.text(c, "Profiles", Area::new(LEFT, 11.0, WIDTH - 90.0, 28.0), Text { size: 17.0, bold: true, ..text });
        draw_close(c, t, self.area(Control::Close), hot(Control::Close));
        c.fill_round(t.line, Area::new(LEFT, TITLE, WIDTH - 2.0 * LEFT, 1.0), 0.0);
        for (n, p) in self.all.iter().enumerate() {
            let a = self.area(Control::Pick(n));
            if n == self.at || hot(Control::Pick(n)) {
                c.fill_round(if n == self.at { t.control } else { t.hover }, a, 6.0);
            }
            if n == self.at {
                c.fill_round(t.accent, Area::new(a.x, a.y + 8.0, 3.0, a.h - 16.0), 1.5);
            }
            ink.text(c, &p.name, Area::new(a.x + 12.0, a.y, a.w - 20.0, a.h), text);
        }
        if self.all.len() < MOST {
            button(c, ink, Control::Add, "Add a profile", true);
        }
        let p = self.now();
        if self.is_fixed() {
            ink.text(c, &p.name, Area::new(X, 62.0, INNER, 32.0), Text { bold: true, ..text });
            ink.text(c, "All Spaces and items, so you can always get back to them", Area::new(X, 86.0, INNER, 18.0), note);
        } else {
            let a = self.area(Control::Name);
            c.fill_round(t.control, a, 6.0);
            c.border(t.track, a, 6.0, 1.0, None);
            button(c, ink, Control::Delete, "Delete", false);
        }
        ink.text(c, "Shows", Area::new(X, 112.0, INNER, 20.0), Text { bold: true, ..text });
        let names = std::iter::once("Items outside of Spaces").chain(self.spaces.iter().map(|s| s.name.as_str()));
        for (n, name) in names.enumerate().skip(self.top).take(ROWS) {
            let a = self.area(Control::Show(n));
            if hot(Control::Show(n)) {
                c.fill_round(t.hover, Area::new(a.x - 6.0, a.y + 1.0, a.w + 6.0, a.h - 2.0), 6.0);
            }
            let on = n.checked_sub(1).map_or(!p.no_loose, |i| p.shows(&self.spaces[i].id));
            draw_tick(c, t, (a.x + 2.0, a.y + 6.0), on, !self.is_fixed());
            ink.text(c, name, Area::new(a.x + 28.0, a.y, a.w - 40.0, a.h), text);
        }
        let all = self.spaces.len() + 1;
        if all > ROWS {
            let h = (LIST.h * ROWS as f64 / all as f64).max(24.0);
            let y = LIST.y + (LIST.h - h) * self.top as f64 / (all - ROWS) as f64;
            c.fill_round(t.track, Area::new(LIST.right() + 4.0, y, 3.0, h), 1.5);
        }
        if !self.is_fixed() {
            ink.text(c, "Use it while an app is open", Area::new(X, 318.0, INNER - 130.0, 18.0), Text { bold: true, ..text });
            ink.text(c, "Then goes back to the one before", Area::new(X, 336.0, INNER - 130.0, 16.0), note);
            if p.apps.len() < MOST_APPS {
                button(c, ink, Control::AddApp, "Add an app", true);
            }
            for (n, app) in p.apps.iter().enumerate() {
                let a = self.area(Control::RemoveApp(n));
                ink.text(c, app.rsplit('\\').next().unwrap_or(app), Area::new(X, a.y + 3.0, INNER - 40.0, 20.0), text);
                draw_cross(c, t, a, hot(Control::RemoveApp(n)));
            }
        }
        c.fill_round(t.line, Area::new(LEFT, HEIGHT - 60.0, WIDTH - 2.0 * LEFT, 1.0), 0.0);
        if self.all.len() > 1 {
            let a = self.area(Control::First);
            ink.text(c, "When Desk Space starts", Area::new(LEFT, a.y, a.x - LEFT, a.h), Text { size: 12.0, ..text });
            let firsts = self.firsts();
            button(c, ink, Control::First, firsts.iter().find(|f| f.0 == self.first).map_or("The last one", |f| &f.1), true);
        }
        button(c, ink, Control::Cancel, "Cancel", false);
        button(c, ink, Control::Save, "Save", false);
        if let Some(a) = self.focus.map(|f| self.area(f)) {
            c.border(t.text, Area::new(a.x - 3.0, a.y - 3.0, a.w + 6.0, a.h + 6.0), 9.0, 1.5, None);
        }
    }

    /// The profile to use after saving: a new one that is open here, to arrange it, or the one before.
    pub fn chosen<'a>(&'a self, before: &'a Layout) -> &'a str {
        let known = |id: &str| before.profiles.iter().any(|p| p.id == id);
        if self.is_fixed() || known(&self.now().id) { before.profile_id() } else { &self.now().id }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiles::EVERYTHING;

    struct NoText;
    impl DrawText for NoText {
        fn text(&mut self, _: &mut Canvas, _: &str, _: Area, _: Text) {}
    }

    fn book() -> Book {
        let spaces = (0..9).map(|i| Space { id: i.to_string(), ..Default::default() }).collect();
        Book::new(&Layout { spaces, ..Default::default() }, false)
    }

    #[test]
    fn every_control_can_be_clicked_and_drawn() {
        let mut b = book();
        assert_eq!(b.controls().len(), 1 + 1 + 3);
        for full in [false, true] {
            b.add(false);
            for i in 0..if full { 9 } else { 1 } {
                b.add_app(format!(r"C:\{i}.exe"));
                if full {
                    b.add(i % 2 == 0);
                }
            }
            b.pick(1);
            let all = b.controls();
            for (i, &c) in all.iter().enumerate() {
                let a = b.area(c);
                assert_eq!(b.hit(a.x + a.w / 2.0, a.y + a.h / 2.0), Some(c));
                assert!(a.x >= 0.0 && a.right() <= WIDTH && a.y >= 0.0 && a.bottom() <= HEIGHT);
                assert!(all[i + 1..].iter().all(|&o| !b.area(o).intersects(&a)), "{c:?}");
            }
        }
        assert_eq!(b.all.len(), MOST);
        for scale in [1.0, 1.5] {
            let (w, h) = ((WIDTH * scale) as i32, (HEIGHT * scale) as i32);
            let mut px = vec![0; (w * h * 4) as usize];
            b.dark = scale > 1.0;
            b.step_focus(1);
            crate::access::check(&b.nodes());
            b.draw(&mut Canvas { px: &mut px, w, h, scale }, &mut NoText);
            assert!(px.chunks(4).all(|p| p[3] >= 254));
        }
    }

    #[test]
    fn profiles_are_made_and_changed() {
        let mut b = book();
        b.turn(0);
        assert!(!b.now().no_loose, "everything stays as it is");
        b.add(true);
        assert!(b.now().no_loose && !b.now().shows("3") && b.now().name == "Clean");
        b.turn(4);
        assert!(b.now().shows("3"));
        b.add(false);
        b.rename(" Games ");
        b.rename(" ");
        assert_eq!((b.now().name.as_str(), b.chosen(&Layout::default())), ("Games", b.now().id.as_str()));
        b.first = b.now().id.clone();
        b.delete();
        assert!(b.first.is_empty() && b.now().name == "Clean");
        b.delete();
        b.delete();
        assert_eq!((b.all.len(), b.chosen(&Layout::default())), (1, EVERYTHING));
        b.scroll(50);
        assert_eq!(b.top, 4);
    }
}
