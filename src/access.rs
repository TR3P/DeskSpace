//! What a screen reader learns about a window: its texts and controls, with their names. `win` passes it on.
use crate::layout::Area;
use crate::panel::{DrawText, Text};
use crate::raster::Canvas;
use std::fmt::Debug;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Button,
    /// Something that is on or off.
    Tick,
    /// One of several, of which one is in use.
    Choice,
    Slider,
    Text,
    /// An item in a list.
    Item,
    /// A Space, which holds items.
    Group,
}

/// A part of a window.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    /// Stays the same for as long as it is there. Never 0.
    pub id: i32,
    /// The ID of what it is in, or 0 for the window.
    pub parent: i32,
    pub kind: Kind,
    pub name: String,
    /// More about it.
    pub note: String,
    pub value: Option<String>,
    /// Whether it is ticked, in use or selected.
    pub on: bool,
    pub focused: bool,
    pub area: Area,
}

/// What a control is. Its name is the text on it, unless it has another one.
#[derive(Default)]
pub struct About {
    pub kind: Option<Kind>,
    pub name: Option<String>,
    pub note: String,
    pub value: Option<String>,
    pub on: bool,
}

impl About {
    /// A button with the text on it.
    pub fn button() -> Self {
        Self::default()
    }

    pub fn named(name: impl Into<String>) -> Self {
        Self { name: Some(name.into()), ..Self::default() }
    }

    pub fn tick(self, on: bool) -> Self {
        Self { kind: Some(Kind::Tick), on, ..self }
    }

    pub fn choice(self, on: bool) -> Self {
        Self { kind: Some(Kind::Choice), on, ..self }
    }

    pub fn slider(self, value: String) -> Self {
        Self { kind: Some(Kind::Slider), value: Some(value), ..self }
    }

    pub fn value(self, value: impl Into<String>) -> Self {
        Self { value: Some(value.into()), ..self }
    }

    pub fn note(self, note: impl Into<String>) -> Self {
        Self { note: note.into(), ..self }
    }
}

/// An ID for something with a name of its own.
pub fn id(of: &str) -> i32 {
    let hash = of.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193));
    (hash & 0x7fff_ffff).max(1) as i32
}

/// Notes the texts instead of drawing them.
struct Texts(Vec<(String, Area)>);

impl DrawText for Texts {
    fn text(&mut self, _: &mut Canvas, text: &str, area: Area, _: Text) {
        if !text.is_empty() {
            self.0.push((text.into(), area));
        }
    }
}

/// Everything in a window. The texts come from how it is drawn, so they are always what shows. `about`
/// gives None for a box to type in, which Windows tells about itself.
pub fn nodes<C: Copy + Debug + PartialEq>(
    (w, h): (f64, f64),
    controls: Vec<C>,
    focus: Option<C>,
    area: impl Fn(C) -> Area,
    about: impl Fn(C) -> Option<About>,
    draw: impl FnOnce(&mut Canvas, &mut dyn DrawText),
) -> Vec<Node> {
    // Only the texts matter, so the picture is small.
    let scale = 0.25;
    let (pw, ph) = ((w * scale).ceil() as i32, (h * scale).ceil() as i32);
    let (mut px, mut texts) = (vec![0; (pw * ph * 4) as usize], Texts(Vec::new()));
    draw(&mut Canvas { px: &mut px, w: pw, h: ph, scale }, &mut texts);

    let mut out = Vec::new();
    for c in controls {
        let a = area(c);
        let on_it = |t: &Area| a.contains(t.x + t.w.min(a.w) / 2.0, t.y + t.h / 2.0) && t.x >= a.x - 1.0;
        let (own, rest): (Vec<_>, Vec<_>) = texts.0.into_iter().partition(|t| on_it(&t.1));
        texts.0 = rest;
        let Some(about) = about(c) else { continue };
        let mut own = own.into_iter().map(|t| t.0);
        let name = about.name.or_else(|| own.next()).unwrap_or_default();
        let note = if about.note.is_empty() { own.collect::<Vec<_>>().join(", ") } else { about.note };
        let kind = about.kind.unwrap_or(Kind::Button);
        out.push(Node { id: id(&format!("{c:?}")), parent: 0, kind, name, note, value: about.value, on: about.on, focused: focus == Some(c), area: a });
    }
    for (n, (name, area)) in texts.0.into_iter().enumerate() {
        let id = id(&format!("text {n}"));
        out.push(Node { id, parent: 0, kind: Kind::Text, name, note: String::new(), value: None, on: false, focused: false, area });
    }
    // In reading order.
    out.sort_by(|a, b| (a.area.y + a.area.h / 2.0).total_cmp(&(b.area.y + b.area.h / 2.0)).then(a.area.x.total_cmp(&b.area.x)));
    out
}

/// Everything has a name and an ID of its own.
#[cfg(test)]
pub fn check(nodes: &[Node]) {
    let mut ids: Vec<_> = nodes.iter().map(|n| n.id).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), nodes.len());
    assert!(nodes.iter().all(|n| !n.name.trim().is_empty()), "{nodes:?}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_stay_the_same() {
        assert_eq!(id("Close"), id("Close"));
        assert_ne!(id("Item(1)"), id("Item(2)"));
        assert!(id("") > 0);
    }
}
