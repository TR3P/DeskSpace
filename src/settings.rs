//! The Settings window: what it holds, where each control is, and how it looks. The window around it
//! is in `win`.
use crate::layout::Area;
use crate::panel::{Align, DrawText, Text, Theme};
use crate::raster::{with_alpha, Canvas};

pub const WIDTH: f64 = 560.0;
const LEFT: f64 = 20.0;
const INNER: f64 = WIDTH - 2.0 * LEFT;
/// The part at the top that the window can be dragged by.
pub const TITLE: f64 = 48.0;
const CARDS: f64 = 82.0;
const CARD_HEIGHT: f64 = 158.0;
const ROW: f64 = 50.0;
const HEADING: f64 = 32.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Close,
    Overlay,
    Containers,
    /// Starts Containers over from the places in Overlay.
    Match,
    Create,
    /// Hides or shows all Spaces.
    Hide,
    DeleteAll,
    Startup,
    /// Moves an old startup entry to Task Scheduler.
    Migrate,
    Folder,
}

/// What the window shows. The app keeps it up to date.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct State {
    pub containers: bool,
    pub any_spaces: bool,
    pub spaces_shown: bool,
    /// Whether the shortcuts to create a Space and to hide them all work.
    pub hotkeys: [bool; 2],
    /// Whether it starts with Windows. None while that isn't known.
    pub startup: Option<bool>,
    pub checking_startup: bool,
    pub old_startup: bool,
    pub dark: bool,
}

pub struct Settings {
    pub state: State,
    pub hot: Option<Control>,
    /// The control that the keyboard acts on. Shown once the keyboard is used.
    pub focus: Option<Control>,
}

struct Row {
    control: Control,
    top: f64,
    title: &'static str,
    note: &'static str,
    button: &'static str,
}

impl Settings {
    pub fn new(state: State) -> Self {
        Self { state, hot: None, focus: None }
    }

    /// The rows, and the headings above some of them.
    fn rows(&self) -> (Vec<Row>, Vec<(f64, &'static str)>) {
        let s = &self.state;
        let mut top = CARDS + CARD_HEIGHT + 6.0;
        let (mut rows, mut headings) = (Vec::new(), Vec::new());
        let mut add = |control, title, note, button| {
            rows.push(Row { control, top, title, note, button });
            top += ROW;
            top
        };
        let taken = "Its shortcut is used by another app";
        let end = add(
            Control::Match,
            "Match my desktop",
            if s.containers { "Arrange Containers like your icons and Spaces in Overlay" } else { "Turn on Containers to use this" },
            "Match",
        );
        headings.push((end + 8.0, "Spaces"));
        top = end + 8.0 + HEADING;
        let mut add = |control, title, note, button| {
            rows.push(Row { control, top, title, note, button });
            top += ROW;
            top
        };
        add(Control::Create, "Create a Space", if s.hotkeys[0] { "Ctrl + Alt + N" } else { taken }, "Create");
        let (hide, button) = if s.spaces_shown { ("Hide all Spaces", "Hide") } else { ("Show all Spaces", "Show") };
        add(Control::Hide, hide, if s.hotkeys[1] { "Ctrl + Alt + H" } else { taken }, button);
        let end = add(Control::DeleteAll, "Delete all Spaces", "Your icons and files stay where they are", "Delete all");
        headings.push((end + 8.0, "General"));
        top = end + 8.0 + HEADING;
        let mut add = |control, title, note, button| {
            rows.push(Row { control, top, title, note, button });
            top += ROW;
        };
        let note = match s.startup {
            Some(_) => "Opens Desk Space when you sign in",
            None if s.checking_startup => "Checking...",
            None => "Windows did not tell whether this is on",
        };
        add(Control::Startup, "Start with Windows", note, "");
        if s.old_startup {
            add(Control::Migrate, "Update the startup entry", "An older version set it up without Task Scheduler", "Update");
        }
        add(Control::Folder, "Layout folder", "Your saved Spaces and the diagnostics log", "Open");
        (rows, headings)
    }

    pub fn height(&self) -> f64 {
        self.rows().0.last().map_or(0.0, |r| r.top) + ROW + 38.0
    }

    /// All controls that can be used now, in keyboard order.
    pub fn controls(&self) -> Vec<Control> {
        let rows = self.rows().0.into_iter().map(|r| r.control).filter(|&c| self.enabled(c));
        [Control::Overlay, Control::Containers].into_iter().chain(rows).chain([Control::Close]).collect()
    }

    fn enabled(&self, c: Control) -> bool {
        match c {
            Control::Match => self.state.containers,
            Control::DeleteAll | Control::Hide => self.state.any_spaces,
            Control::Startup | Control::Migrate => self.state.startup.is_some(),
            _ => true,
        }
    }

    pub fn area(&self, c: Control) -> Area {
        let card = (INNER - 12.0) / 2.0;
        match c {
            Control::Close => Area::new(WIDTH - 42.0, 10.0, 30.0, 30.0),
            Control::Overlay => Area::new(LEFT, CARDS, card, CARD_HEIGHT),
            Control::Containers => Area::new(LEFT + card + 12.0, CARDS, card, CARD_HEIGHT),
            _ => {
                let top = self.rows().0.iter().find(|r| r.control == c).map_or(-ROW, |r| r.top);
                if c == Control::Startup {
                    Area::new(WIDTH - LEFT - 42.0, top + 14.0, 42.0, 22.0)
                } else {
                    Area::new(WIDTH - LEFT - 92.0, top + 9.0, 92.0, 32.0)
                }
            }
        }
    }

    pub fn hit(&self, x: f64, y: f64) -> Option<Control> {
        self.controls().into_iter().find(|&c| self.area(c).contains(x, y))
    }

    /// Moves the keyboard to the next or previous control.
    pub fn step_focus(&mut self, by: isize) {
        let all = self.controls();
        let next = match self.focus.and_then(|f| all.iter().position(|c| *c == f)) {
            Some(i) => (i as isize + by).rem_euclid(all.len() as isize) as usize,
            None if by < 0 => all.len() - 1,
            None => 0,
        };
        self.focus = Some(all[next]);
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

    pub fn draw(&self, c: &mut Canvas, ink: &mut dyn DrawText) {
        let t = Theme::of(self.state.dark);
        let label = Text { size: 14.0, bold: false, color: t.text, align: Align::Left };
        let note = Text { size: 12.0, color: t.muted, ..label };
        let height = self.height();
        c.fill_round(t.back, Area::new(-2.0, -2.0, WIDTH + 4.0, height + 4.0), 0.0);
        ink.text(c, "Settings", Area::new(LEFT, 11.0, 300.0, 28.0), Text { size: 17.0, bold: true, ..label });
        let close = self.area(Control::Close);
        if self.hot == Some(Control::Close) {
            c.fill_round(t.line, close, 6.0);
        }
        let (x, y) = (close.x + 15.0, close.y + 15.0);
        c.line(t.muted, 1.4, (x - 4.0, y - 4.0), (x + 4.0, y + 4.0));
        c.line(t.muted, 1.4, (x - 4.0, y + 4.0), (x + 4.0, y - 4.0));

        ink.text(c, "How Spaces work", Area::new(LEFT, 52.0, INNER, 22.0), Text { bold: true, ..label });
        self.draw_card(c, ink, t, Control::Overlay, "Overlay", ["Spaces sit behind your Windows", "icons, which stay as they are."], label);
        self.draw_card(c, ink, t, Control::Containers, "Containers", ["Spaces hold desktop items on a", "grid, and move them along."], label);

        let (rows, headings) = self.rows();
        for (top, text) in headings {
            c.fill_round(t.line, Area::new(LEFT, top - 4.0, INNER, 1.0), 0.0);
            ink.text(c, text, Area::new(LEFT, top + 6.0, INNER, 22.0), Text { bold: true, ..label });
        }
        for r in rows {
            let on = self.enabled(r.control);
            let dim = |argb: u32| if on { argb } else { with_alpha(argb, 110) };
            ink.text(c, r.title, Area::new(LEFT, r.top + 5.0, INNER - 110.0, 20.0), Text { color: dim(t.text), ..label });
            ink.text(c, r.note, Area::new(LEFT, r.top + 25.0, INNER - 110.0, 18.0), note);
            let a = self.area(r.control);
            if r.control == Control::Startup {
                self.draw_switch(c, t, a, on);
                continue;
            }
            c.fill_round(dim(t.control), a, 6.0);
            if self.hot == Some(r.control) {
                c.fill_round(t.line, a, 6.0);
            }
            c.border(t.line, a, 6.0, 1.0, None);
            let color = if r.control == Control::DeleteAll { t.danger } else { t.text };
            ink.text(c, r.button, a, Text { color: dim(color), align: Align::Center, ..label });
        }
        let version = concat!("Desk Space ", env!("CARGO_PKG_VERSION"));
        ink.text(c, version, Area::new(LEFT, height - 32.0, INNER, 20.0), note);

        if let Some(f) = self.focus {
            let a = self.area(f);
            let radius = match f {
                Control::Overlay | Control::Containers => 13.0,
                Control::Startup => 14.0,
                _ => 9.0,
            };
            c.border(t.text, Area::new(a.x - 3.0, a.y - 3.0, a.w + 6.0, a.h + 6.0), radius, 1.5, None);
        }
    }

    fn draw_switch(&self, c: &mut Canvas, t: &Theme, a: Area, known: bool) {
        let on = self.state.startup == Some(true);
        let dim = |argb: u32| if known { argb } else { with_alpha(argb, 90) };
        if on {
            c.fill_round(t.accent, a, 11.0);
        } else {
            c.fill_round(dim(t.control), a, 11.0);
            c.border(dim(t.track), a, 11.0, 1.5, None);
        }
        let r = if self.hot == Some(Control::Startup) { 7.5 } else { 6.5 };
        let (x, y) = (if on { a.right() - 11.0 } else { a.x + 11.0 }, a.y + 11.0);
        c.fill_round(if on { t.back } else { dim(t.track) }, Area::new(x - r, y - r, 2.0 * r, 2.0 * r), r);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_card(&self, c: &mut Canvas, ink: &mut dyn DrawText, t: &Theme, control: Control, name: &str, about: [&str; 2], label: Text) {
        let a = self.area(control);
        let containers = control == Control::Containers;
        if self.state.containers == containers {
            c.fill_round(with_alpha(t.accent, if self.state.dark { 41 } else { 26 }), a, 10.0);
            c.border(t.accent, a, 10.0, 2.0, None);
        } else {
            c.border(if self.hot == Some(control) { t.track } else { t.line }, a, 10.0, 1.0, None);
        }
        self.draw_sample(c, Area::new(a.x + 10.0, a.y + 10.0, a.w - 20.0, 74.0), t, containers);
        ink.text(c, name, Area::new(a.x + 12.0, a.y + 91.0, 100.0, 22.0), Text { bold: true, ..label });
        if containers {
            let tag = Area::new(a.right() - 98.0, a.y + 93.0, 86.0, 19.0);
            c.border(t.track, tag, 9.5, 1.0, None);
            ink.text(c, "Experimental", tag, Text { size: 11.0, color: t.muted, align: Align::Center, ..label });
        }
        for (i, line) in about.into_iter().enumerate() {
            let row = Area::new(a.x + 12.0, a.y + 114.0 + 17.0 * i as f64, a.w - 20.0, 18.0);
            ink.text(c, line, row, Text { size: 12.0, color: t.muted, ..label });
        }
    }

    /// A small desktop: a Space with icons that only happen to be there, or that it holds on a grid.
    fn draw_sample(&self, c: &mut Canvas, a: Area, t: &Theme, containers: bool) {
        let dark = self.state.dark;
        c.fill_round(if dark { 0xFF1B2433 } else { 0xFFCFDDEE }, a, 6.0);
        let space = Area::new(a.x + a.w * 0.30, a.y + 9.0, a.w * 0.60, a.h - 18.0);
        c.fill_round(if dark { 0x38FFFFFF } else { 0x9EFFFFFF }, space, 7.0);
        c.border(if dark { 0x50FFFFFF } else { 0xD0FFFFFF }, space, 7.0, 1.0, None);
        c.fill_round(with_alpha(t.text, 150), Area::new(space.x + 8.0, space.y + 6.0, 34.0, 4.0), 2.0);
        let mut icon = |x: f64, y: f64, color: u32| {
            c.fill_round(color, Area::new(x, y, 13.0, 13.0), 3.0);
            c.fill_round(with_alpha(t.text, 110), Area::new(x - 1.0, y + 15.0, 15.0, 2.0), 1.0);
        };
        let colors = [0xFF4C9AFF, 0xFFF2B33D, 0xFF3FB88A, 0xFFE5697A];
        for (i, y) in [10.0, 39.0].into_iter().enumerate() {
            icon(a.x + 16.0, a.y + y, colors[(i + 2) % 4]);
        }
        let top = space.y + 21.0;
        if containers {
            for (i, &color) in colors.iter().enumerate() {
                let x = space.x + 10.0 + 27.0 * i as f64;
                c.border(with_alpha(t.accent, 130), Area::new(x - 4.0, top - 4.0, 21.0, 25.0), 4.0, 1.0, None);
                c.fill_round(color, Area::new(x, top, 13.0, 13.0), 3.0);
                c.fill_round(with_alpha(t.text, 110), Area::new(x - 1.0, top + 15.0, 15.0, 2.0), 1.0);
            }
        } else {
            for (x, y, color) in [(14.0, 0.0, colors[0]), (52.0, 5.0, colors[1]), (88.0, -4.0, colors[3])] {
                icon(space.x + x, top + y, color);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct NoText;
    impl DrawText for NoText {
        fn text(&mut self, _: &mut Canvas, _: &str, _: Area, _: Text) {}
    }

    fn all_on() -> State {
        State { containers: true, any_spaces: true, spaces_shown: true, hotkeys: [true; 2], startup: Some(true), checking_startup: false, old_startup: true, dark: false }
    }

    #[test]
    fn every_control_can_be_clicked_and_drawn() {
        let mut s = Settings::new(all_on());
        assert_eq!(s.controls().len(), 10);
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

    #[test]
    fn controls_without_a_use_are_off() {
        let mut s = Settings::new(all_on());
        s.focus = Some(Control::Match);
        assert!(s.update(State { hotkeys: [true; 2], ..Default::default() }));
        assert_eq!(s.controls(), [Control::Overlay, Control::Containers, Control::Create, Control::Folder, Control::Close]);
        assert_eq!(s.focus, None);
        assert!(!s.update(s.state.clone()));
        s.step_focus(-1);
        assert_eq!(s.focus, Some(Control::Close));
    }
}
