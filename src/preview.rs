//! The window that shows a saved layout before it is used: a picture of it on the displays that are here, and
//! which items are not. The window around it is in `win`.
use crate::access::{self, About, Node};
use crate::backup::Backup;
use crate::geometry::{self, Screen};
use crate::layout::{Area, Layout};
use crate::origin;
use crate::panel::{draw_button, draw_close, step, Align, Button, DrawText, Text};
use crate::profiles::Profile;
use crate::raster::Canvas;
use crate::theme::Theme;

pub const WIDTH: f64 = 640.0;
pub const HEIGHT: f64 = 508.0;
/// The part at the top that the window can be dragged by.
pub const TITLE: f64 = 48.0;
const LEFT: f64 = 20.0;
const INNER: f64 = WIDTH - 2.0 * LEFT;
const MAP: Area = Area { x: LEFT, y: 86.0, w: INNER, h: 224.0 };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Close,
    Cancel,
    Load,
}

/// A display that is here.
#[derive(Clone, Debug)]
pub struct Display {
    pub screen: Screen,
    /// The part without the taskbar, in pixels.
    pub area: Area,
}

pub struct Preview {
    /// Fitted to the displays that are here.
    pub layout: Layout,
    made: String,
    displays: Vec<Display>,
    /// Items that aren't on this computer. None while that isn't known.
    pub missing: Option<Vec<String>>,
    pub hot: Option<Control>,
    pub focus: Option<Control>,
    pub dark: bool,
}

/// Puts a layout from a file on the displays that are here, like one that is opened at the start.
pub fn fit(l: &mut Layout, screens: &[Screen], cell: &dyn Fn(&str) -> (f64, f64)) {
    l.part_tabs(screens, cell);
    if l.containers {
        geometry::reconcile(l, screens);
    } else {
        geometry::leave_overlay(l, screens);
    }
}

fn count(n: usize, one: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {one}s") }
}

impl Preview {
    pub fn new(b: Backup, displays: Vec<Display>, cell: &dyn Fn(&str) -> (f64, f64), dark: bool) -> Self {
        let mut layout = b.layout;
        fit(&mut layout, &displays.iter().map(|d| d.screen.clone()).collect::<Vec<_>>(), cell);
        let made = match (b.date.as_str(), b.app.as_str()) {
            ("", _) => "From the layout folder of Desk Space".to_string(),
            (date, "") => format!("Saved on {date}"),
            (date, app) => format!("Saved on {date} with Desk Space {app}"),
        };
        Self { layout, made, displays, missing: None, hot: None, focus: None, dark }
    }

    /// The files in Spaces, to look which of them are here.
    pub fn files(&self) -> Vec<String> {
        let mut all: Vec<_> = self.layout.members().filter(|n| origin::is_file(n)).cloned().collect();
        all.sort();
        all.dedup();
        all
    }

    pub fn controls(&self) -> Vec<Control> {
        vec![Control::Cancel, Control::Load, Control::Close]
    }

    pub fn area(&self, c: Control) -> Area {
        let foot = HEIGHT - 48.0;
        match c {
            Control::Close => Area::new(WIDTH - 42.0, 10.0, 30.0, 30.0),
            Control::Cancel => Area::new(WIDTH - LEFT - 240.0, foot, 92.0, 32.0),
            Control::Load => Area::new(WIDTH - LEFT - 140.0, foot, 140.0, 32.0),
        }
    }

    pub fn hit(&self, x: f64, y: f64) -> Option<Control> {
        self.controls().into_iter().find(|&c| self.area(c).contains(x, y))
    }

    pub fn step_focus(&mut self, by: isize) {
        self.focus = Some(step(&self.controls(), self.focus, by));
    }

    pub fn nodes(&self) -> Vec<Node> {
        let about = |c: Control| Some(if c == Control::Close { About::named("Close") } else { About::button() });
        access::nodes((WIDTH, HEIGHT), self.controls(), self.focus, |c| self.area(c), about, |c, ink| self.draw(c, ink))
    }

    /// What is in it, in words.
    fn summary(&self) -> [String; 2] {
        let l = &self.layout;
        let first = format!("{} with {}", count(l.spaces.len(), "Space"), count(l.members().count(), "item"));
        let own: Vec<&Profile> = l.profiles.iter().filter(|p| !p.is_everything()).collect();
        let names = own.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", ");
        [first, if own.is_empty() { String::new() } else { format!("Profiles: {names}") }]
    }

    fn about_missing(&self) -> [String; 2] {
        match self.missing.as_deref() {
            None => ["Looking for the items...".into(), String::new()],
            Some([]) => ["All of these items are on this computer".into(), String::new()],
            Some(all) => {
                let names = all.iter().map(|n| n.rsplit('\\').find(|p| !p.is_empty()).unwrap_or(n)).collect::<Vec<_>>().join(", ");
                let verb = if all.len() == 1 { "isn't" } else { "aren't" };
                [format!("{} {verb} on this computer, and will show again when back", count(all.len(), "item")), names]
            }
        }
    }

    /// Where the displays are in the picture, with how much smaller they are.
    fn map(&self) -> Vec<(&Display, Area, f64)> {
        let all = self.displays.iter().map(|d| d.area);
        let Some(whole) = all.reduce(|a, b| {
            let (x, y) = (a.x.min(b.x), a.y.min(b.y));
            Area::new(x, y, a.right().max(b.right()) - x, a.bottom().max(b.bottom()) - y)
        }) else { return Vec::new() };
        let k = (MAP.w / whole.w.max(1.0)).min(MAP.h / whole.h.max(1.0));
        let (x, y) = (MAP.x + (MAP.w - whole.w * k) / 2.0, MAP.y + (MAP.h - whole.h * k) / 2.0);
        self.displays.iter().map(|d| {
            let a = Area::new(x + (d.area.x - whole.x) * k, y + (d.area.y - whole.y) * k, d.area.w * k, d.area.h * k);
            (d, a, a.w / d.screen.width.max(1.0))
        }).collect()
    }

    pub fn draw(&self, c: &mut Canvas, ink: &mut dyn DrawText) {
        let t = &Theme::of(self.dark);
        let text = Text { size: 14.0, bold: false, color: t.text, align: Align::Left };
        let note = Text { size: 12.0, color: t.muted, ..text };
        let hot = |control| self.hot == Some(control);
        c.fill_round(t.back, Area::new(-2.0, -2.0, WIDTH + 4.0, HEIGHT + 4.0), 0.0);
        ink.text(c, "Load this layout?", Area::new(LEFT, 11.0, WIDTH - 90.0, 28.0), Text { size: 17.0, bold: true, ..text });
        draw_close(c, t, self.area(Control::Close), hot(Control::Close));
        c.fill_round(t.line, Area::new(LEFT, TITLE, INNER, 1.0), 0.0);
        ink.text(c, &self.made, Area::new(LEFT, 58.0, INNER, 18.0), note);
        for (d, a, k) in self.map() {
            c.fill_round(t.control, Area::new(a.x + 1.0, a.y + 1.0, a.w - 2.0, a.h - 2.0), 4.0);
            for l in self.layout.loose.iter().filter(|l| l.monitor_id == d.screen.id && !self.layout.no_loose) {
                let dot = Area::new(a.x + (l.x + 22.0) * k, a.y + (l.y + 8.0) * k, 36.0 * k, 36.0 * k);
                if dot.right() < a.right() && dot.bottom() < a.bottom() {
                    c.fill_round(t.track, dot, 1.0);
                }
            }
            for s in self.layout.spaces.iter().filter(|s| !s.hidden && s.monitor_id == d.screen.id) {
                let b = s.bounds.clamp(d.screen.width, d.screen.height);
                let b = Area::new(a.x + b.x * k, a.y + b.y * k, b.w * k, b.h * k);
                c.fill_round(t.back, b, 3.0);
                c.border(t.accent, b, 3.0, 1.0, None);
                if b.w > 30.0 && b.h > 14.0 {
                    ink.text(c, &s.name, Area::new(b.x + 5.0, b.y + 1.0, b.w - 8.0, 14.0), Text { size: 10.0, ..text });
                }
            }
        }
        let [first, profiles] = self.summary();
        let [items, names] = self.about_missing();
        let lines = [(first, Text { bold: true, ..text }), (profiles, note), (items, text), (names, note)];
        let mut y = MAP.bottom() + 14.0;
        for (line, how) in lines.into_iter().filter(|l| !l.0.is_empty()) {
            ink.text(c, &line, Area::new(LEFT, y, INNER, 20.0), how);
            y += 22.0;
        }
        c.fill_round(t.line, Area::new(LEFT, HEIGHT - 60.0, INNER, 1.0), 0.0);
        ink.text(c, "Your files stay where they are.", Area::new(LEFT, HEIGHT - 50.0, 330.0, 18.0), note);
        ink.text(c, "The layout you have now is saved first.", Area::new(LEFT, HEIGHT - 34.0, 330.0, 18.0), note);
        draw_button(c, ink, t, self.area(Control::Cancel), "Cancel", Button { hot: hot(Control::Cancel), ..Default::default() });
        draw_button(c, ink, t, self.area(Control::Load), "Load this layout", Button { main: true, hot: hot(Control::Load), ..Default::default() });
        if let Some(a) = self.focus.map(|f| self.area(f)) {
            c.border(t.text, Area::new(a.x - 3.0, a.y - 3.0, a.w + 6.0, a.h + 6.0), 9.0, 1.5, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::Space;

    struct Texts(Vec<String>);
    impl DrawText for Texts {
        fn text(&mut self, _: &mut Canvas, text: &str, a: Area, _: Text) {
            assert!(a.x >= 0.0 && a.right() <= WIDTH && a.y >= 0.0 && a.bottom() <= HEIGHT, "{text}");
            self.0.push(text.into());
        }
    }

    fn preview() -> Preview {
        let display = |id: &str, x, w, h, primary| Display { screen: Screen { id: id.into(), width: w, height: h, primary }, area: Area::new(x, 0.0, w, h) };
        let space = |id: &str, monitor: &str| Space {
            id: id.into(), name: id.into(), monitor_id: monitor.into(), bounds: Area::new(100.0, 100.0, 300.0, 200.0),
            items: vec![format!(r"C:\{id}.txt"), format!("::{id}")], gathered: true, ..Default::default()
        };
        let layout = Layout { containers: true, spaces: vec![space("a", "main"), space("b", "gone"), space("c", "left")], ..Default::default() };
        let displays = vec![display("main", 0.0, 2560.0, 1400.0, true), display("left", -1920.0, 1920.0, 1040.0, false)];
        Preview::new(Backup { app: "1.0".into(), date: "today".into(), layout }, displays, &|_| (76.0, 100.0), false)
    }

    #[test]
    fn it_shows_where_everything_goes() {
        let mut p = preview();
        // The one of a display that is gone gets a free place on another.
        let s = &p.layout.spaces;
        assert!(s[1].monitor_id == "main" && !s[1].bounds.intersects(&s[0].bounds) && s[2].monitor_id == "left");
        assert!(p.map().iter().all(|m| m.1.x >= MAP.x - 0.1 && m.1.right() <= MAP.right() + 0.1 && m.1.bottom() <= MAP.bottom() + 0.1));
        assert_eq!(p.files(), [r"C:\a.txt", r"C:\b.txt", r"C:\c.txt"]);
        for missing in [None, Some(vec![]), Some(vec![r"C:\a.txt".into()]), Some(p.files())] {
            p.missing = missing;
            p.dark = !p.dark;
            p.step_focus(1);
            access::check(&p.nodes());
            let (w, h) = (WIDTH as i32, HEIGHT as i32);
            let (mut px, mut ink) = (vec![0; (w * h * 4) as usize], Texts(Vec::new()));
            p.draw(&mut Canvas { px: &mut px, w, h, scale: 1.0 }, &mut ink);
            assert!(px.chunks(4).all(|p| p[3] >= 254));
            assert!(ink.0.contains(&"3 Spaces with 6 items".to_string()));
        }
        let all = p.controls();
        for (i, &c) in all.iter().enumerate() {
            let a = p.area(c);
            assert_eq!(p.hit(a.x + a.w / 2.0, a.y + a.h / 2.0), Some(c));
            assert!(all[i + 1..].iter().all(|&o| !p.area(o).intersects(&a)));
        }
    }
}
