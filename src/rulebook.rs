//! The window for the rules of a Space: what it holds, where each control is, and how it looks. The
//! window around it is in `win`.
use crate::access::{self, About, Node};
use crate::layout::{Area, Layout};
use crate::origin;
use crate::panel::{draw_button, draw_close, draw_cross, draw_tick, step, Align, Button, DrawText, Text};
use crate::theme::Theme;
use crate::raster::Canvas;
use crate::rules::{self, Condition, Facts, Fate, Field, Rules, MOST_CONDITIONS, MOST_FOLDERS};

pub const WIDTH: f64 = 780.0;
pub const HEIGHT: f64 = 544.0;
/// The part at the top that the window can be dragged by.
pub const TITLE: f64 = 48.0;
const LEFT: f64 = 20.0;
const INNER: f64 = 440.0;
/// The list of what fits.
const LIST: Area = Area { x: 490.0, y: 86.0, w: 272.0, h: ROWS as f64 * ROW };
const ROW: f64 = 40.0;
const ROWS: usize = 9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Close,
    On,
    /// Whether all conditions have to fit.
    Match,
    Add,
    Field(usize),
    Not(usize),
    Value(usize),
    Remove(usize),
    Desktop,
    AddFolder,
    RemoveFolder(usize),
    Rank,
    /// An item in the list, by its place there.
    Item(usize),
    Cancel,
    Save,
}

pub const MATCHES: [(bool, &str); 2] = [(false, "Items that fit all of these"), (true, "Items that fit any of these")];
pub const RANKS: [(i32, &str); 3] = [(1, "This one goes first"), (0, "Same as others"), (-1, "This one goes last")];

pub struct Book {
    pub id: String,
    name: String,
    pub rules: Rules,
    /// Items that the user took out before, and that can go in again.
    pub freed: Vec<String>,
    /// What fits, and what happens to it. None while the items are read.
    list: Option<Vec<(Facts, Fate)>>,
    top: usize,
    pub hot: Option<Control>,
    pub focus: Option<Control>,
    pub dark: bool,
}

fn title_of<T: PartialEq + Copy>(all: &[(T, &'static str)], value: T) -> &'static str {
    all.iter().find(|c| c.0 == value).map_or("", |c| c.1)
}

impl Book {
    pub fn new(id: String, name: String, rules: Option<Rules>, dark: bool) -> Self {
        let rules = rules.unwrap_or_else(Rules::first);
        Self { id, name, rules, freed: Vec::new(), list: None, top: 0, hot: None, focus: None, dark }
    }

    /// Finds out what fits now.
    pub fn read(&mut self, layout: &Layout, facts: &[Facts], desktops: &[String], now: u64) {
        let mut layout = layout.clone();
        layout.stays.retain(|n| !self.freed.contains(n));
        self.list = Some(rules::preview(&layout, &self.id, &self.rules, facts, desktops, now));
        self.scroll(0);
    }

    pub fn list(&self) -> &[(Facts, Fate)] {
        self.list.as_deref().unwrap_or_default()
    }

    /// Lets an item in, or leaves it out. Returns whether that is possible.
    pub fn turn_item(&mut self, n: usize) -> bool {
        let Some((f, fate)) = self.list().get(n).cloned() else { return false };
        match fate {
            Fate::GoesIn if self.freed.contains(&f.name) => self.freed.retain(|x| *x != f.name),
            Fate::GoesIn => self.rules.left_out.push(f.name),
            Fate::LeftOut => self.rules.left_out.retain(|x| *x != f.name),
            Fate::Stays => self.freed.push(f.name),
            Fate::Other(_) | Fate::Full => return false,
        }
        true
    }

    pub fn add(&mut self) {
        if self.rules.conditions.len() < MOST_CONDITIONS {
            self.rules.conditions.push(Condition::new(Field::Name));
        }
    }

    /// Adds a folder to take files from.
    pub fn add_folder(&mut self, path: String) {
        let known = self.rules.folders.iter().any(|f| f.eq_ignore_ascii_case(&path));
        if !known && self.rules.folders.len() < MOST_FOLDERS {
            self.rules.folders.push(path);
        }
    }

    pub fn scroll(&mut self, by: isize) {
        self.top = self.top.saturating_add_signed(by).min(self.list().len().saturating_sub(ROWS));
    }

    /// All controls that can be used now, in keyboard order.
    pub fn controls(&self) -> Vec<Control> {
        let mut out = vec![Control::On, Control::Match];
        for i in 0..self.rules.conditions.len() {
            out.extend([Control::Field(i), Control::Not(i), Control::Value(i), Control::Remove(i)]);
        }
        if self.rules.conditions.len() < MOST_CONDITIONS {
            out.push(Control::Add);
        }
        out.push(Control::Desktop);
        out.extend((0..self.rules.folders.len()).map(Control::RemoveFolder));
        if self.rules.folders.len() < MOST_FOLDERS {
            out.push(Control::AddFolder);
        }
        out.push(Control::Rank);
        out.extend((self.top..self.list().len().min(self.top + ROWS)).map(Control::Item));
        out.extend([Control::Cancel, Control::Save, Control::Close]);
        out
    }

    pub fn area(&self, c: Control) -> Area {
        let row = |i: usize| 150.0 + 38.0 * i as f64;
        match c {
            Control::Close => Area::new(WIDTH - 42.0, 10.0, 30.0, 30.0),
            Control::On => Area::new(LEFT + INNER - 42.0, 62.0, 42.0, 22.0),
            Control::Match => Area::new(LEFT, 108.0, 230.0, 32.0),
            Control::Add => Area::new(LEFT + INNER - 130.0, 108.0, 130.0, 32.0),
            Control::Field(i) => Area::new(LEFT, row(i), 126.0, 32.0),
            Control::Not(i) => Area::new(LEFT + 132.0, row(i), 62.0, 32.0),
            Control::Value(i) => Area::new(LEFT + 200.0, row(i), 206.0, 32.0),
            Control::Remove(i) => Area::new(LEFT + INNER - 30.0, row(i) + 1.0, 30.0, 30.0),
            Control::Desktop => Area::new(LEFT, 376.0, 200.0, 26.0),
            Control::AddFolder => Area::new(LEFT + INNER - 130.0, 354.0, 130.0, 32.0),
            Control::RemoveFolder(i) => Area::new(LEFT + INNER - 30.0, 402.0 + 28.0 * i as f64, 30.0, 26.0),
            Control::Rank => Area::new(LEFT + INNER - 170.0, 496.0, 170.0, 32.0),
            Control::Item(n) => Area::new(LIST.x, LIST.y + (n as f64 - self.top as f64) * ROW, LIST.w, ROW),
            Control::Cancel => Area::new(LIST.right() - 206.0, 496.0, 98.0, 32.0),
            Control::Save => Area::new(LIST.right() - 98.0, 496.0, 98.0, 32.0),
        }
    }

    /// Where the text box of a condition goes, inside its frame. None if its value is chosen.
    pub fn text_area(&self, i: usize) -> Option<Area> {
        self.rules.conditions.get(i).filter(|c| c.field.is_text())?;
        let a = self.area(Control::Value(i));
        Some(Area::new(a.x + 10.0, a.y + 7.0, a.w - 20.0, 19.0))
    }

    pub fn hit(&self, x: f64, y: f64) -> Option<Control> {
        self.controls().into_iter().find(|&c| self.area(c).contains(x, y))
    }

    pub fn step_focus(&mut self, by: isize) {
        self.focus = Some(step(&self.controls(), self.focus, by));
    }

    /// What a screen reader learns about the window.
    pub fn nodes(&self) -> Vec<Node> {
        let number = |i: usize| format!("Condition {}", i + 1);
        let about = |c: Control| Some(match c {
            Control::Close => About::named("Close"),
            Control::On => About::named("Add items by itself").tick(self.rules.on),
            Control::Match | Control::Add | Control::AddFolder | Control::Cancel | Control::Save => About::button(),
            Control::Field(i) => About::named(format!("{}: {}", number(i), self.rules.conditions[i].field.title())),
            Control::Not(i) => {
                let condition = &self.rules.conditions[i];
                About::named(format!("{}, how: {}", number(i), condition.field.words()[condition.not as usize]))
            }
            Control::Value(i) => {
                let condition = &self.rules.conditions[i];
                if condition.field.is_text() {
                    return None;
                }
                About::named(format!("{}, what: {}", number(i), title_of(condition.field.choices(), condition.value.as_str())))
            }
            Control::Remove(i) => About::named(format!("Remove condition {}", i + 1)),
            Control::Desktop => About::named("Takes items from the desktop").tick(!self.rules.skip_desktop),
            Control::RemoveFolder(i) => About::named(format!("Remove the folder {}", self.rules.folders[i])),
            Control::Rank => About::named(format!("If another Space wants an item too: {}", title_of(&RANKS, self.rules.rank.signum()))),
            Control::Item(n) => About::button().tick(self.list()[n].1 == Fate::GoesIn),
        });
        access::nodes((WIDTH, HEIGHT), self.controls(), self.focus, |c| self.area(c), about, |c, ink| self.draw(c, ink))
    }

    pub fn draw(&self, c: &mut Canvas, ink: &mut dyn DrawText) {
        let t = &Theme::of(self.dark);
        let text = Text { size: 14.0, bold: false, color: t.text, align: Align::Left };
        let note = Text { size: 12.0, color: t.muted, ..text };
        c.fill_round(t.back, Area::new(-2.0, -2.0, WIDTH + 4.0, HEIGHT + 4.0), 0.0);
        ink.text(c, &format!("Rules for {}", self.name), Area::new(LEFT, 11.0, WIDTH - 90.0, 28.0), Text { size: 17.0, bold: true, ..text });
        draw_close(c, t, self.area(Control::Close), self.hot == Some(Control::Close));
        c.fill_round(t.line, Area::new(LEFT, TITLE, WIDTH - 2.0 * LEFT, 1.0), 0.0);

        ink.text(c, "Add items by itself", Area::new(LEFT, 56.0, INNER - 60.0, 20.0), text);
        ink.text(c, "What you place or take out by hand stays that way", Area::new(LEFT, 76.0, INNER - 60.0, 18.0), note);
        self.draw_switch(c, t);

        self.button(c, ink, t, Control::Match, title_of(&MATCHES, self.rules.any), true);
        if self.rules.conditions.len() < MOST_CONDITIONS {
            self.button(c, ink, t, Control::Add, "Add a condition", false);
        }
        for (i, condition) in self.rules.conditions.iter().enumerate() {
            self.button(c, ink, t, Control::Field(i), condition.field.title(), true);
            self.button(c, ink, t, Control::Not(i), condition.field.words()[condition.not as usize], true);
            if condition.field.is_text() {
                let a = self.area(Control::Value(i));
                c.fill_round(t.control, a, 6.0);
                c.border(t.track, a, 6.0, 1.0, None);
            } else {
                self.button(c, ink, t, Control::Value(i), title_of(condition.field.choices(), condition.value.as_str()), true);
            }
            self.cross(c, t, Control::Remove(i));
        }

        ink.text(c, "Takes items from", Area::new(LEFT, 356.0, 200.0, 20.0), Text { bold: true, ..text });
        let desktop = self.area(Control::Desktop);
        self.tick(c, t, (desktop.x, desktop.y + 5.0), !self.rules.skip_desktop, true);
        ink.text(c, "The desktop", Area::new(LEFT + 26.0, desktop.y + 3.0, 160.0, 20.0), text);
        if self.rules.folders.len() < MOST_FOLDERS {
            self.button(c, ink, t, Control::AddFolder, "Add a folder", false);
        }
        for (i, folder) in self.rules.folders.iter().enumerate() {
            let a = self.area(Control::RemoveFolder(i));
            ink.text(c, folder, Area::new(LEFT + 26.0, a.y + 3.0, INNER - 66.0, 20.0), text);
            self.cross(c, t, Control::RemoveFolder(i));
        }
        ink.text(c, "If another Space wants an item too", Area::new(LEFT, 502.0, INNER - 180.0, 20.0), text);
        self.button(c, ink, t, Control::Rank, title_of(&RANKS, self.rules.rank.signum()), true);

        self.draw_list(c, ink, t);
        self.button(c, ink, t, Control::Cancel, "Cancel", false);
        self.button(c, ink, t, Control::Save, "Save", false);

        if let Some(a) = self.focus.map(|f| self.area(f)) {
            c.border(t.text, Area::new(a.x - 3.0, a.y - 3.0, a.w + 6.0, a.h + 6.0), 9.0, 1.5, None);
        }
    }

    fn draw_list(&self, c: &mut Canvas, ink: &mut dyn DrawText, t: &Theme) {
        let text = Text { size: 14.0, bold: false, color: t.text, align: Align::Left };
        let note = Text { size: 12.0, color: t.muted, ..text };
        let going = self.list().iter().filter(|i| i.1 == Fate::GoesIn).count();
        let title = if self.rules.on { format!("Goes in when you save: {going}") } else { format!("Would go in: {going}") };
        ink.text(c, &title, Area::new(LIST.x, 58.0, LIST.w, 20.0), Text { bold: true, ..text });
        c.fill_round(t.control, Area::new(LIST.x - 8.0, LIST.y - 4.0, LIST.w + 14.0, LIST.h + 8.0), 8.0);
        c.border(t.line, Area::new(LIST.x - 8.0, LIST.y - 4.0, LIST.w + 14.0, LIST.h + 8.0), 8.0, 1.0, None);
        for (n, (item, fate)) in self.list().iter().enumerate().skip(self.top).take(ROWS) {
            let a = self.area(Control::Item(n));
            let fixed = matches!(fate, Fate::Other(_) | Fate::Full);
            if self.hot == Some(Control::Item(n)) && !fixed {
                c.fill_round(t.hover, Area::new(a.x - 4.0, a.y + 1.0, a.w + 2.0, a.h - 2.0), 6.0);
            }
            self.tick(c, t, (a.x + 4.0, a.y + 12.0), *fate == Fate::GoesIn, !fixed);
            let below = match fate {
                Fate::GoesIn => origin::folder(&item.name).unwrap_or_default().to_string(),
                Fate::LeftOut => "You left it out".into(),
                Fate::Stays => "You took it out of a Space".into(),
                Fate::Other(space) => format!("Goes to {space}"),
                Fate::Full => format!("Only {} items fit in one Space", rules::MOST),
            };
            ink.text(c, &item.label, Area::new(a.x + 30.0, a.y + 3.0, a.w - 40.0, 18.0), if fixed { Text { color: t.muted, ..text } } else { text });
            ink.text(c, &below, Area::new(a.x + 30.0, a.y + 20.0, a.w - 40.0, 16.0), note);
        }
        let empty = match &self.list {
            None => "Looking...",
            Some(l) if l.is_empty() => "Nothing fits right now",
            _ => "",
        };
        ink.text(c, empty, Area::new(LIST.x, LIST.y + 10.0, LIST.w, 24.0), Text { align: Align::Center, color: t.muted, ..text });
        if self.list().len() > ROWS {
            let all = self.list().len() as f64;
            let h = (LIST.h * ROWS as f64 / all).max(24.0);
            let y = LIST.y + (LIST.h - h) * self.top as f64 / (all - ROWS as f64);
            c.fill_round(t.track, Area::new(LIST.right() + 1.0, y, 3.0, h), 1.5);
        }
        if !self.list().is_empty() {
            ink.text(c, "Untick what you don't want in this Space", Area::new(LIST.x, LIST.bottom() + 10.0, LIST.w, 18.0), note);
        }
    }

    fn button(&self, c: &mut Canvas, ink: &mut dyn DrawText, t: &Theme, control: Control, title: &str, opens: bool) {
        draw_button(c, ink, t, self.area(control), title, Button { opens, main: control == Control::Save, hot: self.hot == Some(control) });
    }

    fn cross(&self, c: &mut Canvas, t: &Theme, control: Control) {
        draw_cross(c, t, self.area(control), self.hot == Some(control));
    }

    fn tick(&self, c: &mut Canvas, t: &Theme, at: (f64, f64), on: bool, usable: bool) {
        draw_tick(c, t, at, on, usable);
    }

    fn draw_switch(&self, c: &mut Canvas, t: &Theme) {
        let a = self.area(Control::On);
        if self.rules.on {
            c.fill_round(t.accent, a, 11.0);
        } else {
            c.fill_round(t.control, a, 11.0);
            c.border(t.track, a, 11.0, 1.5, None);
        }
        let r = if self.hot == Some(Control::On) { 7.5 } else { 6.5 };
        let (x, y) = (if self.rules.on { a.right() - 11.0 } else { a.x + 11.0 }, a.y + 11.0);
        c.fill_round(if self.rules.on { t.back } else { t.track }, Area::new(x - r, y - r, 2.0 * r, 2.0 * r), r);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::Space;

    struct NoText;
    impl DrawText for NoText {
        fn text(&mut self, _: &mut Canvas, _: &str, _: Area, _: Text) {}
    }

    fn full() -> (Book, Layout, Vec<Facts>) {
        let layout = Layout { spaces: vec![Space { id: "a".into(), ..Default::default() }], ..Default::default() };
        let mut b = Book::new("a".into(), "Work".into(), None, false);
        b.rules.conditions[0].value = "Any".into();
        let files: Vec<_> = (0..30).map(|i| Facts { name: format!(r"C:\Desk\{i}.txt"), label: i.to_string(), ..Default::default() }).collect();
        b.read(&layout, &files, &[r"C:\Desk".into()], 0);
        (b, layout, files)
    }

    #[test]
    fn every_control_can_be_clicked_and_drawn() {
        let (mut b, ..) = full();
        (0..9).for_each(|_| b.add());
        (0..9).for_each(|i| b.add_folder(format!(r"D:\{i}")));
        let all = b.controls();
        assert_eq!(all.len(), 2 + 5 * 4 + 1 + 3 + 1 + 9 + 3);
        for (i, &c) in all.iter().enumerate() {
            let a = b.area(c);
            assert_eq!(b.hit(a.x + a.w / 2.0, a.y + a.h / 2.0), Some(c));
            assert!(a.x >= 0.0 && a.right() <= WIDTH && a.y >= 0.0 && a.bottom() <= HEIGHT);
            assert!(all[i + 1..].iter().all(|&o| !b.area(o).intersects(&a)), "{c:?}");
        }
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
    fn items_can_be_left_out_and_let_in() {
        let (mut b, mut layout, files) = full();
        let desk = [r"C:\Desk".to_string()];
        layout.stays = vec![files[1].name.clone()];
        b.read(&layout, &files, &desk, 0);
        assert_eq!((&b.list()[0].1, &b.list()[1].1), (&Fate::GoesIn, &Fate::Stays));
        assert!(b.turn_item(0) && b.turn_item(1));
        b.read(&layout, &files, &desk, 0);
        assert_eq!((&b.list()[0].1, &b.list()[1].1), (&Fate::LeftOut, &Fate::GoesIn));
        assert!(b.turn_item(0) && b.turn_item(1) && !b.turn_item(99));
        assert!(b.freed.is_empty() && b.rules.left_out.is_empty());
    }
}
