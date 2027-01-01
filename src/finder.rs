//! The box that searches all items: what it finds, where each row is, and how it looks. The window
//! around it is in `win`.
use crate::access::{self, About, Kind, Node};
use crate::layout::Area;
use crate::panel::{Align, DrawText, Text};
use crate::theme::Theme;
use crate::raster::Canvas;

pub const WIDTH: f64 = 560.0;
pub const HEIGHT: f64 = TOP + ROWS as f64 * ROW + 42.0;
/// Where the text is typed.
pub const TYPED: Area = Area { x: 50.0, y: 20.0, w: WIDTH - 70.0, h: 22.0 };
/// The size of the picture in a row.
pub const PICTURE: f64 = 28.0;
const TOP: f64 = 62.0;
const ROW: f64 = 46.0;
/// How many rows show at once.
const ROWS: usize = 8;

/// An item that can be found.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hit {
    /// Its path or ID.
    pub name: String,
    /// The name that is shown.
    pub label: String,
    /// Where it is, in words.
    pub place: String,
}

pub struct Finder {
    /// Everything there is to find, by name.
    all: Vec<Hit>,
    /// What fits the text, the best first.
    found: Vec<usize>,
    pub selected: usize,
    /// The first row that shows.
    top: usize,
    pub dark: bool,
}

/// How well an item fits the words that were typed. Lower is better, and None means not at all.
fn rank(hit: &Hit, typed: &str) -> Option<u32> {
    let label = hit.label.to_lowercase();
    // Windows can hide the extension, which is still worth a search.
    let file = hit.name.rsplit('\\').next().filter(|_| !hit.name.starts_with("::") && !hit.name.starts_with('|')).unwrap_or_default().to_lowercase();
    if !typed.split_whitespace().all(|w| label.contains(w) || file.contains(w)) {
        return None;
    }
    let starts_word = |w: &str| label.match_indices(w).any(|(i, _)| !label[..i].chars().next_back().is_some_and(char::is_alphanumeric));
    Some(match typed {
        t if label == t || file == t => 0,
        t if label.starts_with(t) => 1,
        t if t.split_whitespace().all(starts_word) => 2,
        _ => 3,
    })
}

impl Finder {
    pub fn new(mut all: Vec<Hit>, dark: bool) -> Self {
        all.sort_by_cached_key(|h| (h.label.to_lowercase(), h.name.to_lowercase()));
        let found = (0..all.len()).collect();
        Self { all, found, selected: 0, top: 0, dark }
    }

    pub fn search(&mut self, typed: &str) {
        let typed = typed.trim().to_lowercase();
        let mut found: Vec<_> = self.all.iter().enumerate().filter_map(|(i, h)| Some((rank(h, &typed)?, i))).collect();
        found.sort();
        self.found = found.into_iter().map(|f| f.1).collect();
        (self.selected, self.top) = (0, 0);
    }

    pub fn chosen(&self) -> Option<&Hit> {
        self.found.get(self.selected).map(|&i| &self.all[i])
    }

    /// The rows that show, each with its place in the list.
    pub fn rows(&self) -> impl Iterator<Item = (usize, &Hit)> {
        self.found.iter().enumerate().skip(self.top).take(ROWS).map(|(n, &i)| (n, &self.all[i]))
    }

    /// Selects another row, and scrolls to it.
    pub fn step(&mut self, by: isize) {
        let last = self.found.len().saturating_sub(1);
        self.selected = self.selected.saturating_add_signed(by).min(last);
        self.top = self.top.clamp((self.selected + 1).saturating_sub(ROWS), self.selected);
    }

    pub fn page(&self) -> isize {
        ROWS as isize - 1
    }

    /// Scrolls without selecting something else.
    pub fn scroll(&mut self, by: isize) {
        self.top = self.top.saturating_add_signed(by).min(self.found.len().saturating_sub(ROWS));
    }

    fn row(&self, n: usize) -> Area {
        Area::new(8.0, TOP + (n - self.top) as f64 * ROW, WIDTH - 16.0, ROW)
    }

    /// The row at a point.
    pub fn hit(&self, x: f64, y: f64) -> Option<usize> {
        self.rows().map(|(n, _)| n).find(|&n| self.row(n).contains(x, y))
    }

    /// Where the picture of a row goes.
    pub fn picture(&self, n: usize) -> (f64, f64) {
        let r = self.row(n);
        (r.x + 12.0, r.y + (ROW - PICTURE) / 2.0)
    }

    /// What a screen reader learns about the window. The box to type in tells about itself.
    pub fn nodes(&self) -> Vec<Node> {
        let rows = self.rows().map(|r| r.0).collect();
        let about = |n: usize| Some(About { kind: Some(Kind::Item), on: n == self.selected, ..About::default() });
        access::nodes((WIDTH, HEIGHT), rows, None, |n| self.row(n), about, |c, ink| self.draw(c, ink))
    }

    /// What to say about the selected row, which the keyboard moves while it stays in the box.
    pub fn spoken(&self) -> String {
        match self.chosen() {
            Some(h) => format!("{}, {}, {} of {}", h.label, h.place, self.selected + 1, self.found.len()),
            None => "Nothing found".into(),
        }
    }

    pub fn draw(&self, c: &mut Canvas, ink: &mut dyn DrawText) {
        let t = &Theme::of(self.dark);
        let label = Text { size: 14.0, bold: false, color: t.text, align: Align::Left };
        let note = Text { size: 12.0, color: t.muted, ..label };
        c.fill_round(t.back, Area::new(-2.0, -2.0, WIDTH + 4.0, HEIGHT + 4.0), 0.0);
        c.border(t.track, Area::new(0.0, 0.0, WIDTH, HEIGHT), 8.0, 1.0, None);
        let field = Area::new(12.0, 12.0, WIDTH - 24.0, 38.0);
        c.fill_round(t.control, field, 8.0);
        c.border(t.track, field, 8.0, 1.0, None);
        // The magnifying glass.
        c.border(t.muted, Area::new(24.0, 23.0, 12.0, 12.0), 6.0, 1.6, None);
        c.line(t.muted, 1.8, (34.5, 33.5), (38.5, 37.5));

        for (n, hit) in self.rows() {
            let r = self.row(n);
            if n == self.selected {
                c.fill_round(t.hover, Area::new(r.x, r.y + 1.0, r.w, r.h - 2.0), 7.0);
                c.fill_round(t.accent, Area::new(r.x, r.y + 14.0, 3.0, r.h - 28.0), 1.5);
            }
            let (x, w) = (r.x + 52.0, r.w - 66.0);
            ink.text(c, &hit.label, Area::new(x, r.y + 5.0, w, 20.0), label);
            ink.text(c, &hit.place, Area::new(x, r.y + 24.0, w, 17.0), note);
        }
        if self.found.is_empty() {
            let text = if self.all.is_empty() { "There are no items yet" } else { "Nothing with this name" };
            ink.text(c, text, Area::new(12.0, TOP + 16.0, WIDTH - 24.0, 24.0), Text { align: Align::Center, color: t.muted, ..label });
        }
        if self.found.len() > ROWS {
            let (all, high) = (self.found.len() as f64, ROWS as f64 * ROW);
            let h = (high * ROWS as f64 / all).max(24.0);
            let y = TOP + (high - h) * self.top as f64 / (all - ROWS as f64);
            c.fill_round(t.track, Area::new(WIDTH - 6.0, y, 3.0, h), 1.5);
        }
        c.fill_round(t.line, Area::new(0.0, HEIGHT - 34.0, WIDTH, 1.0), 0.0);
        let keys = "Enter opens it   ·   Ctrl + Enter shows where it is   ·   Shift + Enter shows it in File Explorer";
        ink.text(c, keys, Area::new(12.0, HEIGHT - 30.0, WIDTH - 24.0, 26.0), Text { align: Align::Center, ..note });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finder(labels: &[&str]) -> Finder {
        let hit = |l: &&str| Hit { name: format!(r"C:\Desktop\{l}.txt"), label: l.to_string(), place: String::new() };
        Finder::new(labels.iter().map(hit).collect(), false)
    }

    fn labels(f: &Finder) -> Vec<&str> {
        f.found.iter().map(|&i| f.all[i].label.as_str()).collect()
    }

    #[test]
    fn the_best_fit_comes_first() {
        let mut f = finder(&["Unreport", "My report", "Reports 2026", "report", "Other"]);
        f.search(" REPORT ");
        assert_eq!(labels(&f), ["report", "Reports 2026", "My report", "Unreport"]);
        f.search("2026 rep");
        assert_eq!(labels(&f), ["Reports 2026"]);
        f.search(".txt");
        assert_eq!(labels(&f).len(), 5);
        f.search("nothing");
        assert_eq!(f.chosen(), None);
        f.search("");
        assert_eq!(labels(&f), ["My report", "Other", "report", "Reports 2026", "Unreport"]);
    }

    #[test]
    fn special_items_are_not_found_by_their_id() {
        let mut f = Finder::new(vec![Hit { name: "::{645FF040}".into(), label: "Recycle Bin".into(), ..Default::default() }], false);
        f.search("645");
        assert_eq!(f.chosen(), None);
        f.search("bin");
        assert!(f.chosen().is_some());
    }

    #[test]
    fn the_selected_row_stays_in_view() {
        let names: Vec<_> = (0..30).map(|i| format!("Item {i:02}")).collect();
        let mut f = finder(&names.iter().map(String::as_str).collect::<Vec<_>>());
        let shows = |f: &Finder| f.rows().any(|(n, _)| n == f.selected);
        for by in [1, f.page(), f.page(), 100, -1, -f.page(), -100, -1] {
            f.step(by);
            assert!(shows(&f), "{} {}", f.selected, f.top);
        }
        assert_eq!((f.selected, f.top), (0, 0));
        f.scroll(100);
        assert_eq!(f.top, 22);
        let (x, y) = f.picture(25);
        assert_eq!(f.hit(x, y), Some(25));
        assert_eq!(f.hit(x, 10.0), None);
        f.search("nothing");
        f.step(1);
        f.scroll(-1);
        assert_eq!((f.selected, f.top), (0, 0));
    }
}
