//! The Settings window and the Controls window: what they hold, where each control is, and how they look.
//! The window around them is in `win`.
use crate::access::{self, About, Node};
use crate::layout::Area;
use crate::panel::{draw_close, step, Align, DrawText, Text};
use crate::shortcut::{Action, Shortcut, Shortcuts};
use crate::theme::{Choice, Theme};
use crate::raster::{with_alpha, Canvas};

const LEFT: f64 = 20.0;
/// The part at the top that the window can be dragged by.
pub const TITLE: f64 = 48.0;
const ROW: f64 = 50.0;
const HEADING: f64 = 32.0;
/// A row that only tells something.
const LINE: f64 = 26.0;
/// The buttons with a shortcut, and those that do the same.
const KEYS_WIDTH: f64 = 184.0;
const DO_WIDTH: f64 = 84.0;
const UNDO: char = '\u{E7A7}';
/// Where the keys start in such a row.
const KEYS: f64 = 236.0;

const RESTORE: &str = "Restore default shortcuts";

/// Which of the two windows it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Page {
    #[default]
    Settings,
    /// What can be done with keys and the mouse.
    Controls,
}

impl Page {
    pub fn title(self) -> &'static str {
        match self {
            Page::Settings => "Settings",
            Page::Controls => "Controls",
        }
    }

    pub fn width(self) -> f64 {
        match self {
            Page::Settings => 560.0,
            Page::Controls => 580.0,
        }
    }
}

const DESKTOP: [(&str, &str); 6] = [
    ("Undo or redo", "Ctrl + Z or Ctrl + Y"),
    ("Rename an item", "F2"),
    ("Select several items", "Ctrl + click, Shift + click, or draw a box"),
    ("Select all", "Ctrl + A"),
    ("Go to another item", "Arrow keys, then Enter to open it"),
    ("Take out of a Space or delete", "Drag it out, or press Delete"),
];
const SPACES: [(&str, &str); 7] = [
    ("Move a Space", "Drag its name"),
    ("Change its size", "Drag an edge or a corner"),
    ("Rename a Space", "Double-click its name"),
    ("Sort, rules, list view and more", "Click its three dots"),
    ("Change the order of items", "Drag an item inside the Space"),
    ("Show an item in two Spaces", "Hold Ctrl while you drop it on the other one"),
    ("Copy or move a file from a folder", "Hold Ctrl or Shift while you drop it"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Close,
    Create,
    /// Searches all items.
    Find,
    /// Hides or shows all Spaces.
    Hide,
    /// Changes a shortcut.
    Keys(Action),
    /// Goes back to the usual one.
    Usual(Action),
    /// The same for all of them.
    AllUsual,
    DeleteAll,
    Startup,
    /// Adds entries to the menu of the empty desktop.
    DeskMenu,
    /// Moves an old startup entry to Task Scheduler.
    Migrate,
    Folder,
    /// Saves the layout to a file.
    SaveLayout,
    /// Loads one from a file.
    LoadLayout,
    /// None follows Windows.
    Theme(Option<Choice>),
}

/// What the window shows. The app keeps it up to date.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct State {
    pub page: Page,
    pub any_spaces: bool,
    pub spaces_shown: bool,
    pub shortcuts: Shortcuts,
    /// Those that another app has, so they do nothing here.
    pub taken: Vec<Action>,
    /// Whether it starts with Windows. None while that isn't known.
    pub startup: Option<bool>,
    pub checking_startup: bool,
    pub old_startup: bool,
    /// It is in the menu of the empty desktop.
    pub desk_menu: bool,
    pub theme: Option<Choice>,
    pub dark: bool,
}

/// New keys for a shortcut, while they are pressed.
#[derive(Clone, Debug, PartialEq)]
struct Change {
    action: Action,
    held: Shortcut,
    problem: Option<String>,
}

/// What to do after a key.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pressed {
    /// More keys are needed.
    Waits,
    /// Nothing changes.
    Ends,
    /// These are the new keys, or none.
    Takes(Action, Option<Shortcut>),
}

pub struct Settings {
    change: Option<Change>,
    pub state: State,
    pub hot: Option<Control>,
    /// The control that the keyboard acts on. Shown once the keyboard is used.
    pub focus: Option<Control>,
}

fn is_switch(c: Control) -> bool {
    matches!(c, Control::Startup | Control::DeskMenu)
}

struct Row {
    top: f64,
    title: &'static str,
    note: String,
    /// More than one are a choice.
    buttons: Vec<(Control, &'static str)>,
}

/// All that a window shows, with how far down each part is.
#[derive(Default)]
struct Content {
    rows: Vec<Row>,
    /// What only tells which keys do something.
    lines: Vec<(f64, (&'static str, &'static str))>,
    headings: Vec<(f64, &'static str)>,
    end: f64,
}

impl Content {
    fn heading(&mut self, text: &'static str) {
        self.headings.push((self.end + 8.0, text));
        self.end += 8.0 + HEADING;
    }

    fn row(&mut self, control: Control, title: &'static str, note: impl Into<String>, button: &'static str) {
        self.choice(title, note, &[(control, button)]);
    }

    fn choice(&mut self, title: &'static str, note: impl Into<String>, buttons: &[(Control, &'static str)]) {
        self.rows.push(Row { top: self.end, title, note: note.into(), buttons: buttons.to_vec() });
        self.end += ROW;
    }

    fn lines(&mut self, lines: &[(&'static str, &'static str)]) {
        for line in lines {
            self.lines.push((self.end, *line));
            self.end += LINE;
        }
    }
}

impl Settings {
    pub fn new(state: State) -> Self {
        Self { change: None, state, hot: None, focus: None }
    }

    fn content(&self) -> Content {
        let s = &self.state;
        let mut c = Content { end: TITLE - 4.0, ..Default::default() };
        match s.page {
            Page::Settings => {
                c.heading("Spaces");
                c.choice("Layout in a file", "To go back to it, or for another computer", &[(Control::LoadLayout, "Load..."), (Control::SaveLayout, "Save...")]);
                c.row(Control::DeleteAll, "Delete all Spaces", "Your icons and files stay where they are", "Delete all");
                c.heading("Appearance");
                let themes = [(None, "Automatic"), (Some(Choice::Light), "Light"), (Some(Choice::Dark), "Dark")];
                c.choice("Theme", "Automatic follows Windows", &themes.map(|t| (Control::Theme(t.0), t.1)));
                c.heading("General");
                let startup = match s.startup {
                    Some(_) => "Opens Desk Space when you sign in",
                    None if s.checking_startup => "Checking...",
                    None => "Windows did not tell whether this is on",
                };
                c.row(Control::Startup, "Start with Windows", startup, "");
                if s.old_startup {
                    c.row(Control::Migrate, "Update the startup entry", "An older version set it up without Task Scheduler", "Update");
                }
                c.row(Control::DeskMenu, "Show in the desktop's menu", "Right-click the desktop, then Show more options", "");
                c.row(Control::Folder, "Layout folder", "Your saved Spaces and the diagnostics log", "Open");
            }
            Page::Controls => {
                c.heading("Shortcuts you can change");
                for action in Action::ALL {
                    let (title, note, button) = match action {
                        Action::Create => ("Create a Space", "Then drag on the desktop", Some((Control::Create, "Create"))),
                        Action::Find => ("Search all items", "", Some((Control::Find, "Search"))),
                        Action::Hide if s.spaces_shown => ("Hide all Spaces", "", Some((Control::Hide, "Hide"))),
                        Action::Hide => ("Show all Spaces", "", Some((Control::Hide, "Show"))),
                        Action::Group => ("Make a Space of selected items", "Select them on the desktop first", None),
                    };
                    let note = match &self.change {
                        Some(ch) if ch.action == action => ch.problem.as_deref().unwrap_or("Esc cancels, Backspace clears it"),
                        _ if s.taken.contains(&action) => "Another app uses these keys",
                        _ => note,
                    };
                    let mut buttons = Vec::new();
                    if self.change.as_ref().is_none_or(|c| c.action != action) && s.shortcuts.get(action) != Some(action.default_keys()) {
                        buttons.push((Control::Usual(action), ""));
                    }
                    buttons.push((Control::Keys(action), ""));
                    buttons.extend(button);
                    c.choice(title, note, &buttons);
                }
                c.end += 4.0;
                c.heading("On the desktop");
                c.lines(&DESKTOP);
                c.heading("In Spaces");
                c.lines(&SPACES);
            }
        }
        c
    }

    pub fn height(&self) -> f64 {
        // Controls has a line below.
        self.content().end + if self.state.page == Page::Settings { 16.0 } else { 70.0 }
    }

    /// All controls that can be used now, in keyboard order.
    pub fn controls(&self) -> Vec<Control> {
        let below = (self.state.page == Page::Controls).then_some(Control::AllUsual);
        let rows = self.content().rows.into_iter().flat_map(|r| r.buttons).map(|b| b.0);
        rows.chain(below).filter(|&c| self.enabled(c)).chain([Control::Close]).collect()
    }

    fn enabled(&self, c: Control) -> bool {
        match c {
            Control::Hide | Control::DeleteAll => self.state.any_spaces,
            Control::AllUsual => !self.state.shortcuts.is_default(),
            Control::Startup | Control::Migrate => self.state.startup.is_some(),
            _ => true,
        }
    }

    /// Whether it is the one in use, of a choice.
    fn is_chosen(&self, c: Control) -> bool {
        match c {
            Control::Theme(t) => t == self.state.theme,
            _ => false,
        }
    }

    pub fn width(&self) -> f64 {
        self.state.page.width()
    }

    pub fn area(&self, c: Control) -> Area {
        let right = self.width() - LEFT;
        let content = self.content();
        let row = content.rows.iter().find_map(|r| Some((r.top, r.buttons.iter().rev().position(|b| b.0 == c)?)));
        let (top, from_end) = row.unwrap_or((-ROW, 0));
        match c {
            Control::Close => Area::new(self.width() - 42.0, 10.0, 30.0, 30.0),
            Control::AllUsual => Area::new(right - 196.0, self.height() - 48.0, 196.0, 32.0),
            // In columns, also in a row without all of them.
            Control::Create | Control::Find | Control::Hide => Area::new(right - DO_WIDTH, top + 7.0, DO_WIDTH, 36.0),
            Control::Keys(_) => Area::new(right - DO_WIDTH - 8.0 - KEYS_WIDTH, top + 7.0, KEYS_WIDTH, 36.0),
            Control::Usual(_) => Area::new(right - DO_WIDTH - 16.0 - KEYS_WIDTH - 30.0, top + 10.0, 30.0, 30.0),
            _ if is_switch(c) => Area::new(right - 42.0, top + 14.0, 42.0, 22.0),
            _ => Area::new(right - 92.0 - 96.0 * from_end as f64, top + 9.0, 92.0, 32.0),
        }
    }

    pub fn hit(&self, x: f64, y: f64) -> Option<Control> {
        self.controls().into_iter().find(|&c| self.area(c).contains(x, y))
    }

    /// Moves the keyboard to the next or previous control.
    pub fn step_focus(&mut self, by: isize) {
        self.focus = Some(step(&self.controls(), self.focus, by));
    }

    /// Waits for new keys for a shortcut.
    pub fn start_change(&mut self, action: Action) {
        self.change = Some(Change { action, held: Shortcut::default(), problem: None });
    }

    /// Returns whether it was waiting for keys.
    pub fn end_change(&mut self) -> bool {
        self.change.take().is_some()
    }

    pub fn changing(&self) -> Option<Action> {
        self.change.as_ref().map(|c| c.action)
    }

    /// Says why the keys that were pressed can't be used, and waits for others.
    pub fn refuse(&mut self, problem: &str) {
        if let Some(c) = &mut self.change {
            (c.held, c.problem) = (Shortcut::default(), Some(problem.into()));
        }
    }

    /// Shows which of Ctrl, Alt and Shift are down. The key in `held` is 0.
    /// What was wrong before shows until one more goes down.
    pub fn hold(&mut self, held: Shortcut, more: bool) {
        if let Some(c) = &mut self.change {
            if more {
                c.problem = None;
            } else if held == Shortcut::default() && c.held != held && c.problem.is_none() {
                // Windows gives keys that another app has only to that app.
                c.problem = Some("No key arrived. Another app may use it.".into());
            }
            c.held = held;
        }
    }

    /// Keys were pressed for a new shortcut. The one in `keys` is no Ctrl, Alt or Shift.
    pub fn press(&mut self, keys: Shortcut) -> Pressed {
        const BACK: u16 = 0x08;
        const ESCAPE: u16 = 0x1B;
        let Some(action) = self.changing() else { return Pressed::Ends };
        let alone = keys == Shortcut { key: keys.key, ..Default::default() };
        match keys.key {
            ESCAPE => return Pressed::Ends,
            BACK if alone => return Pressed::Takes(action, None),
            _ => {}
        }
        match self.state.shortcuts.check(action, keys) {
            Some(problem) => {
                self.refuse(&problem);
                Pressed::Waits
            }
            None => Pressed::Takes(action, Some(keys)),
        }
    }

    /// Takes over what changed in the app. Returns whether anything did.
    pub fn update(&mut self, state: State) -> bool {
        let changed = self.state != state;
        self.state = state;
        let usable = self.controls();
        self.hot = self.hot.filter(|c| usable.contains(c));
        self.focus = self.focus.filter(|c| usable.contains(c));
        changed
    }

    /// What a screen reader learns about the window.
    pub fn nodes(&self) -> Vec<Node> {
        let content = self.content();
        let about = |c: Control| {
            let Some((row, title)) = content.rows.iter().find_map(|r| Some((r, r.buttons.iter().find(|b| b.0 == c)?.1))) else {
                return Some(About::named(if c == Control::AllUsual { RESTORE } else { "Close" }));
            };
            let about = match c {
                Control::Keys(a) => {
                    let now = self.state.shortcuts.text(a).unwrap_or("none".into());
                    About::named(format!("Change the shortcut, {}", row.title)).value(if self.changing() == Some(a) { "Press the new keys".into() } else { now })
                }
                Control::Usual(a) => About::named(format!("Back to {}, {}", a.default_keys().text(), row.title)),
                Control::Startup => About::named(row.title).tick(self.state.startup == Some(true)),
                Control::DeskMenu => About::named(row.title).tick(self.state.desk_menu),
                Control::Theme(_) => About::named(format!("{}: {title}", row.title)).choice(self.is_chosen(c)),
                _ if row.title.starts_with(title) => About::named(row.title),
                _ => About::named(format!("{title}, {}", row.title)),
            };
            Some(about.note(&row.note))
        };
        access::nodes((self.width(), self.height()), self.controls(), self.focus, |c| self.area(c), about, |c, ink| self.draw(c, ink))
    }

    pub fn draw(&self, c: &mut Canvas, ink: &mut dyn DrawText) {
        let t = &Theme::of(self.state.dark);
        let label = Text { size: 14.0, bold: false, color: t.text, align: Align::Left };
        let note = Text { size: 12.0, color: t.muted, ..label };
        let (width, height) = (self.width(), self.height());
        let inner = width - 2.0 * LEFT;
        c.fill_round(t.back, Area::new(-2.0, -2.0, width + 4.0, height + 4.0), 0.0);
        let line = |y: f64, h: f64| Area::new(LEFT, y, 300.0, h);
        let big = Text { size: 17.0, bold: true, ..label };
        match self.state.page {
            Page::Settings => {
                ink.text(c, "Settings", line(5.0, 24.0), big);
                ink.text(c, concat!("Desk Space ", env!("CARGO_PKG_VERSION")), line(28.0, 16.0), note);
            }
            Page::Controls => {
                ink.text(c, "Controls", line(11.0, 28.0), big);
                c.fill_round(t.line, Area::new(LEFT, height - 62.0, inner, 1.0), 0.0);
                ink.text(c, "Click a shortcut to change it.", line(height - 48.0, 32.0), note);
                let (a, on) = (self.area(Control::AllUsual), self.enabled(Control::AllUsual));
                self.draw_box(c, t, Control::AllUsual, on);
                ink.text(c, RESTORE, a, Text { color: if on { t.text } else { with_alpha(t.text, 110) }, align: Align::Center, ..label });
            }
        }
        let close = self.area(Control::Close);
        draw_close(c, t, close, self.hot == Some(Control::Close));

        let content = self.content();
        for (top, text) in content.headings {
            c.fill_round(t.line, Area::new(LEFT, top - 4.0, inner, 1.0), 0.0);
            ink.text(c, text, Area::new(LEFT, top + 6.0, inner, 22.0), Text { bold: true, ..label });
        }
        for (top, (what, keys)) in content.lines {
            ink.text(c, what, Area::new(LEFT, top, KEYS - 8.0, LINE - 4.0), Text { size: 13.0, ..label });
            ink.text(c, keys, Area::new(LEFT + KEYS, top, inner - KEYS, LINE - 4.0), Text { size: 13.0, color: t.muted, ..label });
        }
        for r in content.rows {
            let on = r.buttons.iter().any(|b| self.enabled(b.0));
            let dim = |argb: u32| if on { argb } else { with_alpha(argb, 110) };
            let left = r.buttons.iter().map(|b| self.area(b.0).x).fold(width, f64::min);
            let room = left - LEFT - 8.0;
            let wrong = match r.buttons.iter().find_map(|b| if let Control::Keys(a) = b.0 { Some(a) } else { None }) {
                Some(a) if self.changing() == Some(a) => self.change.as_ref().is_some_and(|c| c.problem.is_some()),
                Some(a) => self.state.taken.contains(&a),
                None => false,
            };
            let note = Text { color: if wrong { t.danger } else { note.color }, ..note };
            let title_at = if r.note.is_empty() { r.top + 15.0 } else { r.top + 5.0 };
            ink.text(c, r.title, Area::new(LEFT, title_at, room, 20.0), Text { color: dim(t.text), ..label });
            ink.text(c, &r.note, Area::new(LEFT, r.top + 25.0, room, 18.0), note);
            for (control, title) in r.buttons {
                let a = self.area(control);
                if is_switch(control) {
                    self.draw_switch(c, t, control, on);
                    continue;
                }
                match control {
                    Control::Keys(action) => {
                        self.draw_keys(c, ink, t, action, wrong);
                        continue;
                    }
                    Control::Usual(_) => {
                        if self.hot == Some(control) {
                            c.fill_round(t.hover, a, 6.0);
                        }
                        ink.symbol(c, UNDO, Area::new(a.x + 7.0, a.y + 7.0, 16.0, 16.0), t.muted);
                        continue;
                    }
                    _ => {}
                }
                let chosen = self.is_chosen(control);
                c.fill_round(dim(t.control), a, 6.0);
                if chosen {
                    c.fill_round(with_alpha(t.accent, 0x20), a, 6.0);
                } else if self.hot == Some(control) {
                    c.fill_round(t.hover, a, 6.0);
                }
                let (line, width) = if chosen { (t.accent, 2.0) } else { (t.line, 1.0) };
                c.border(line, a, 6.0, width, None);
                let color = if control == Control::DeleteAll { t.danger } else { t.text };
                ink.text(c, title, a, Text { color: dim(color), align: Align::Center, bold: chosen, ..label });
            }
        }

        if let Some(f) = self.focus {
            let a = self.area(f);
            let radius = match f {
                f if is_switch(f) => 14.0,
                _ => 9.0,
            };
            c.border(t.text, Area::new(a.x - 3.0, a.y - 3.0, a.w + 6.0, a.h + 6.0), radius, 1.5, None);
        }
    }

    /// A button without its text.
    fn draw_box(&self, c: &mut Canvas, t: &Theme, control: Control, on: bool) {
        let a = self.area(control);
        let dim = |argb: u32| if on { argb } else { with_alpha(argb, 110) };
        c.fill_round(dim(t.control), a, 6.0);
        if on && self.hot == Some(control) {
            c.fill_round(t.hover, a, 6.0);
        }
        c.border(t.line, a, 6.0, 1.0, None);
    }

    /// The button with a shortcut, each of its keys in a box.
    fn draw_keys(&self, c: &mut Canvas, ink: &mut dyn DrawText, t: &Theme, action: Action, wrong: bool) {
        let control = Control::Keys(action);
        let a = self.area(control);
        let change = self.change.as_ref().filter(|c| c.action == action);
        self.draw_box(c, t, control, true);
        if wrong || change.is_some() {
            c.border(if wrong { t.danger } else { t.accent }, a, 6.0, 2.0, None);
        }
        let keys = change.map_or_else(|| self.state.shortcuts.get(action).unwrap_or_default(), |c| c.held).keys();
        let hint = match change {
            Some(_) if keys.is_empty() => "Press the new keys",
            Some(_) => "+ ...",
            None if keys.is_empty() => "None",
            None => "",
        };
        // About as wide as the text, and narrower where not all of them fit.
        let widths: Vec<f64> = keys.iter().map(|k| (k.chars().count() as f64 * 6.5 + 14.0).max(26.0)).collect();
        let (gap, room) = (5.0, a.w - 16.0);
        let all: f64 = widths.iter().sum();
        let less = ((room - gap * widths.len().saturating_sub(1) as f64) / all.max(1.0)).min(1.0);
        let mut x = a.x + 8.0;
        let text = Text { size: 13.0, bold: false, color: if wrong && change.is_none() { t.danger } else { t.text }, align: Align::Center };
        for (key, w) in keys.iter().zip(widths) {
            let key_area = Area::new(x, a.y + 6.0, w * less, 24.0);
            c.fill_round(t.back, key_area, 4.0);
            c.border(t.line, key_area, 4.0, 1.0, None);
            ink.text(c, key, key_area, text);
            x += w * less + gap;
        }
        let rest = a.right() - 8.0 - x;
        if !hint.is_empty() && rest > 10.0 {
            ink.text(c, hint, Area::new(x, a.y, rest, a.h), Text { color: t.muted, align: Align::Left, ..text });
        }
    }

    fn draw_switch(&self, c: &mut Canvas, t: &Theme, control: Control, known: bool) {
        let a = self.area(control);
        let on = match control {
            Control::DeskMenu => self.state.desk_menu,
            _ => self.state.startup == Some(true),
        };
        let dim = |argb: u32| if known { argb } else { with_alpha(argb, 90) };
        if on {
            c.fill_round(t.accent, a, 11.0);
        } else {
            c.fill_round(dim(t.control), a, 11.0);
            c.border(dim(t.track), a, 11.0, 1.5, None);
        }
        let r = if self.hot == Some(control) { 7.5 } else { 6.5 };
        let (x, y) = (if on { a.right() - 11.0 } else { a.x + 11.0 }, a.y + 11.0);
        c.fill_round(if on { t.back } else { dim(t.track) }, Area::new(x - r, y - r, 2.0 * r, 2.0 * r), r);
    }

}

#[cfg(test)]
mod tests {
    use super::*;

    struct NoText;
    impl DrawText for NoText {
        fn text(&mut self, _: &mut Canvas, _: &str, _: Area, _: Text) {}
    }

    fn all_on(page: Page) -> State {
        State { page, theme: None, any_spaces: true, spaces_shown: true, shortcuts: Shortcuts::default(), taken: Vec::new(), startup: Some(true), checking_startup: false, old_startup: true, desk_menu: true, dark: false }
    }

    #[test]
    fn every_control_can_be_clicked_and_drawn() {
        for (page, count) in [(Page::Settings, 11), (Page::Controls, 8)] {
            let mut s = Settings::new(all_on(page));
            assert_eq!(s.controls().len(), count);
            access::check(&s.nodes());
            for c in s.controls() {
                let a = s.area(c);
                assert_eq!(s.hit(a.x + a.w / 2.0, a.y + a.h / 2.0), Some(c));
                assert!(a.x >= 0.0 && a.right() <= s.width() && a.y >= 0.0 && a.bottom() <= s.height());
            }
            for scale in [1.0, 1.25, 1.5, 2.0] {
                let (w, h) = ((s.width() * scale) as i32, (s.height() * scale) as i32);
                let mut px = vec![0; (w * h * 4) as usize];
                s.state.dark = scale > 1.3;
                s.step_focus(1);
                s.draw(&mut Canvas { px: &mut px, w, h, scale }, &mut NoText);
                assert!(px.chunks(4).all(|p| p[3] >= 254));
            }
        }
    }

    #[test]
    fn controls_without_a_use_are_off() {
        let mut s = Settings::new(all_on(Page::Settings));
        s.focus = Some(Control::DeleteAll);
        assert!(s.update(State::default()));
        assert_eq!(s.controls(), [
            Control::LoadLayout,
            Control::SaveLayout,
            Control::Theme(None),
            Control::Theme(Some(Choice::Light)),
            Control::Theme(Some(Choice::Dark)),
            Control::DeskMenu,
            Control::Folder,
            Control::Close,
        ]);
        assert_eq!(s.focus, None);
        assert!(!s.update(s.state.clone()));
        s.step_focus(-1);
        assert_eq!(s.focus, Some(Control::Close));
        s.update(State { page: Page::Controls, ..Default::default() });
        assert_eq!(s.controls(), [Control::Keys(Action::Create), Control::Create, Control::Keys(Action::Find), Control::Find, Control::Keys(Action::Hide), Control::Keys(Action::Group), Control::Close]);
    }

    #[test]
    fn a_shortcut_gets_new_keys() {
        let mut s = Settings::new(all_on(Page::Controls));
        let keys = |ctrl, alt, shift, key: u8| Shortcut { ctrl, alt, shift, key: key as u16 };
        assert_eq!(s.press(keys(true, true, false, b'K')), Pressed::Ends);
        s.start_change(Action::Create);
        s.hold(keys(true, false, false, 0), true);
        let texts = |s: &Settings| s.nodes().into_iter().find(|n| n.name.contains("Create a Space") && n.name.contains("shortcut")).unwrap();
        access::check(&s.nodes());
        assert_eq!(texts(&s).value.as_deref(), Some("Press the new keys"));
        assert_eq!(s.press(keys(true, false, false, b'K')), Pressed::Waits);
        let wrong = |s: &Settings| s.change.as_ref().unwrap().problem.is_some();
        assert!(wrong(&s));
        s.hold(keys(true, false, false, 0), false);
        assert!(wrong(&s));
        s.hold(keys(true, true, false, 0), true);
        assert!(!wrong(&s));
        s.hold(Shortcut::default(), false);
        assert!(wrong(&s));
        assert_eq!(s.press(keys(true, true, false, b'F')), Pressed::Waits);
        assert_eq!(s.press(keys(true, true, false, b'K')), Pressed::Takes(Action::Create, Some(keys(true, true, false, b'K'))));
        assert_eq!(s.press(keys(false, false, false, 0x08)), Pressed::Takes(Action::Create, None));
        assert_eq!(s.press(keys(false, false, false, 0x1B)), Pressed::Ends);
        assert!(s.end_change() && !s.end_change());
        // With another one, there are ways back.
        assert!(!s.controls().contains(&Control::AllUsual));
        s.state.shortcuts.set(Action::Group, None);
        let all = s.controls();
        assert!(all.contains(&Control::AllUsual) && all.contains(&Control::Usual(Action::Group)));
        for (i, &c) in all.iter().enumerate() {
            assert!(all[i + 1..].iter().all(|&o| !s.area(o).intersects(&s.area(c))), "{c:?}");
        }
        access::check(&s.nodes());
    }
}
