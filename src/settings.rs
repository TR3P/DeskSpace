//! The Settings window and the Controls window: what they hold, where each control is, and how they look.
//! The window around them is in `win`.
use crate::access::{self, About, Node};
use crate::layout::Area;
use crate::panel::{draw_close, step, Align, DrawText, Text};
use crate::theme::{Choice, TextSize, Theme};
use crate::raster::{with_alpha, Canvas};

pub const WIDTH: f64 = 560.0;
const LEFT: f64 = 20.0;
const INNER: f64 = WIDTH - 2.0 * LEFT;
/// The part at the top that the window can be dragged by.
pub const TITLE: f64 = 48.0;
const ROW: f64 = 50.0;
const HEADING: f64 = 32.0;
/// A row that only tells something.
const LINE: f64 = 28.0;
/// Where the keys start in such a row.
const KEYS: f64 = 236.0;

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
}

const DESKTOP: [(&str, &str); 7] = [
    ("Make a Space of selected items", "Ctrl + G"),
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
    /// Shows the profiles to choose from, and the way to change them.
    Profiles,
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
    Text(Option<TextSize>),
}

/// What the window shows. The app keeps it up to date.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct State {
    pub page: Page,
    /// The name of the profile in use.
    pub profile: String,
    pub any_spaces: bool,
    pub spaces_shown: bool,
    /// Whether the shortcuts to create a Space, to hide them all, to search and for profiles work.
    pub hotkeys: [bool; 4],
    /// Whether it starts with Windows. None while that isn't known.
    pub startup: Option<bool>,
    pub checking_startup: bool,
    pub old_startup: bool,
    /// It is in the menu of the empty desktop.
    pub desk_menu: bool,
    pub theme: Option<Choice>,
    pub text_size: Option<TextSize>,
    pub dark: bool,
}

pub struct Settings {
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
        Self { state, hot: None, focus: None }
    }

    fn content(&self) -> Content {
        let s = &self.state;
        let mut c = Content { end: TITLE - 4.0, ..Default::default() };
        match s.page {
            Page::Settings => {
                c.heading("Spaces");
                c.row(Control::Profiles, "Profiles", format!("In use: {}", s.profile), "Choose");
                c.choice("Layout in a file", "To go back to it, or for another computer", &[(Control::LoadLayout, "Load..."), (Control::SaveLayout, "Save...")]);
                c.row(Control::DeleteAll, "Delete all Spaces", "Your icons and files stay where they are", "Delete all");
                c.heading("Appearance");
                let themes = [(None, "Automatic"), (Some(Choice::Light), "Light"), (Some(Choice::Dark), "Dark")];
                c.choice("Theme", "Automatic follows Windows", &themes.map(|t| (Control::Theme(t.0), t.1)));
                let sizes = [(None, "Normal"), (Some(TextSize::Large), "Large"), (Some(TextSize::Largest), "Largest")];
                c.choice("Text size", "In Spaces and in these windows", &sizes.map(|t| (Control::Text(t.0), t.1)));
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
                let keys = |i: usize, keys: &'static str| if s.hotkeys[i] { keys } else { "Its shortcut is used by another app" };
                let (hide, button) = if s.spaces_shown { ("Hide all Spaces", "Hide") } else { ("Show all Spaces", "Show") };
                c.heading("Anywhere");
                c.row(Control::Create, "Create a Space", keys(0, "Ctrl + Alt + N, then drag on the desktop"), "Create");
                c.row(Control::Find, "Search all items", keys(2, "Ctrl + Alt + F"), "Search");
                c.row(Control::Hide, hide, keys(1, "Ctrl + Alt + H"), button);
                c.row(Control::Profiles, "Change the profile", keys(3, "Ctrl + Alt + P"), "Choose");
                c.heading("On the desktop");
                c.lines(&DESKTOP);
                c.heading("In Spaces");
                c.lines(&SPACES);
            }
        }
        c
    }

    pub fn height(&self) -> f64 {
        self.content().end + 38.0
    }

    /// All controls that can be used now, in keyboard order.
    pub fn controls(&self) -> Vec<Control> {
        let rows = self.content().rows.into_iter().flat_map(|r| r.buttons).map(|b| b.0).filter(|&c| self.enabled(c));
        rows.chain([Control::Close]).collect()
    }

    fn enabled(&self, c: Control) -> bool {
        match c {
            Control::Hide | Control::DeleteAll => self.state.any_spaces,
            Control::Startup | Control::Migrate => self.state.startup.is_some(),
            _ => true,
        }
    }

    /// Whether it is the one in use, of a choice.
    fn is_chosen(&self, c: Control) -> bool {
        match c {
            Control::Theme(t) => t == self.state.theme,
            Control::Text(t) => t == self.state.text_size,
            _ => false,
        }
    }

    pub fn area(&self, c: Control) -> Area {
        match c {
            Control::Close => Area::new(WIDTH - 42.0, 10.0, 30.0, 30.0),
            _ => {
                let content = self.content();
                let row = content.rows.iter().find_map(|r| Some((r.top, r.buttons.iter().rev().position(|b| b.0 == c)?)));
                let (top, from_end) = row.unwrap_or((-ROW, 0));
                if is_switch(c) {
                    Area::new(WIDTH - LEFT - 42.0, top + 14.0, 42.0, 22.0)
                } else {
                    Area::new(WIDTH - LEFT - 92.0 - 96.0 * from_end as f64, top + 9.0, 92.0, 32.0)
                }
            }
        }
    }

    pub fn hit(&self, x: f64, y: f64) -> Option<Control> {
        self.controls().into_iter().find(|&c| self.area(c).contains(x, y))
    }

    /// Moves the keyboard to the next or previous control.
    pub fn step_focus(&mut self, by: isize) {
        self.focus = Some(step(&self.controls(), self.focus, by));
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
                return Some(About::named("Close"));
            };
            let about = match c {
                Control::Startup => About::named(row.title).tick(self.state.startup == Some(true)),
                Control::DeskMenu => About::named(row.title).tick(self.state.desk_menu),
                Control::Theme(_) | Control::Text(_) => About::named(format!("{}: {title}", row.title)).choice(self.is_chosen(c)),
                _ if row.title.starts_with(title) => About::named(row.title),
                _ => About::named(format!("{title}, {}", row.title)),
            };
            Some(about.note(&row.note))
        };
        access::nodes((WIDTH, self.height()), self.controls(), self.focus, |c| self.area(c), about, |c, ink| self.draw(c, ink))
    }

    pub fn draw(&self, c: &mut Canvas, ink: &mut dyn DrawText) {
        let t = &Theme::of(self.state.dark);
        let label = Text { size: 14.0, bold: false, color: t.text, align: Align::Left };
        let note = Text { size: 12.0, color: t.muted, ..label };
        let height = self.height();
        c.fill_round(t.back, Area::new(-2.0, -2.0, WIDTH + 4.0, height + 4.0), 0.0);
        ink.text(c, self.state.page.title(), Area::new(LEFT, 11.0, 300.0, 28.0), Text { size: 17.0, bold: true, ..label });
        let close = self.area(Control::Close);
        draw_close(c, t, close, self.hot == Some(Control::Close));

        let content = self.content();
        for (top, text) in content.headings {
            c.fill_round(t.line, Area::new(LEFT, top - 4.0, INNER, 1.0), 0.0);
            ink.text(c, text, Area::new(LEFT, top + 6.0, INNER, 22.0), Text { bold: true, ..label });
        }
        for (top, (what, keys)) in content.lines {
            ink.text(c, what, Area::new(LEFT, top, KEYS - 8.0, LINE - 4.0), Text { size: 13.0, ..label });
            ink.text(c, keys, Area::new(LEFT + KEYS, top, INNER - KEYS, LINE - 4.0), Text { size: 13.0, color: t.muted, ..label });
        }
        for r in content.rows {
            let on = r.buttons.iter().any(|b| self.enabled(b.0));
            let dim = |argb: u32| if on { argb } else { with_alpha(argb, 110) };
            let room = INNER - 14.0 - 96.0 * r.buttons.len() as f64;
            ink.text(c, r.title, Area::new(LEFT, r.top + 5.0, room, 20.0), Text { color: dim(t.text), ..label });
            ink.text(c, &r.note, Area::new(LEFT, r.top + 25.0, room, 18.0), note);
            for (control, title) in r.buttons {
                let a = self.area(control);
                if is_switch(control) {
                    self.draw_switch(c, t, control, on);
                    continue;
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
        let version = concat!("Desk Space ", env!("CARGO_PKG_VERSION"));
        ink.text(c, version, Area::new(LEFT, height - 32.0, INNER, 20.0), note);

        if let Some(f) = self.focus {
            let a = self.area(f);
            let radius = match f {
                f if is_switch(f) => 14.0,
                _ => 9.0,
            };
            c.border(t.text, Area::new(a.x - 3.0, a.y - 3.0, a.w + 6.0, a.h + 6.0), radius, 1.5, None);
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
        State { page, theme: None, text_size: None, profile: "Work".into(), any_spaces: true, spaces_shown: true, hotkeys: [true; 4], startup: Some(true), checking_startup: false, old_startup: true, desk_menu: true, dark: false }
    }

    #[test]
    fn every_control_can_be_clicked_and_drawn() {
        for (page, count) in [(Page::Settings, 15), (Page::Controls, 5)] {
            let mut s = Settings::new(all_on(page));
            assert_eq!(s.controls().len(), count);
            access::check(&s.nodes());
            for c in s.controls() {
                let a = s.area(c);
                assert_eq!(s.hit(a.x + a.w / 2.0, a.y + a.h / 2.0), Some(c));
                assert!(a.x >= 0.0 && a.right() <= WIDTH && a.y >= 0.0 && a.bottom() <= s.height());
            }
            for scale in [1.0, 1.25, 1.5, 2.0] {
                let (w, h) = ((WIDTH * scale) as i32, (s.height() * scale) as i32);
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
        assert!(s.update(State { hotkeys: [true; 4], ..Default::default() }));
        assert_eq!(s.controls(), [
            Control::Profiles,
            Control::LoadLayout,
            Control::SaveLayout,
            Control::Theme(None),
            Control::Theme(Some(Choice::Light)),
            Control::Theme(Some(Choice::Dark)),
            Control::Text(None),
            Control::Text(Some(TextSize::Large)),
            Control::Text(Some(TextSize::Largest)),
            Control::DeskMenu,
            Control::Folder,
            Control::Close,
        ]);
        assert_eq!(s.focus, None);
        assert!(!s.update(s.state.clone()));
        s.step_focus(-1);
        assert_eq!(s.focus, Some(Control::Close));
        s.update(State { page: Page::Controls, ..Default::default() });
        assert_eq!(s.controls(), [Control::Create, Control::Find, Control::Profiles, Control::Close]);
    }
}
