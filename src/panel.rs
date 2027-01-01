//! The Customize panel: what it holds, where each control is, and how it looks. The window
//! around it, and the text drawing, are in `win`.
use crate::color::{to_hex, Hsv};
use crate::geometry::Header;
use crate::access::{self, About, Node};
use crate::glass::{self, Backdrop, Picture, COLORS};
use crate::layout::{Area, IconSize, Look, Style};
use crate::raster::{from_rgb, with_alpha, Canvas};
use crate::rect::Rect;
use crate::symbol::Symbol;
use crate::theme::{self, Theme};

pub const WIDTH: f64 = 344.0;
const LEFT: f64 = 20.0;
const INNER: f64 = WIDTH - 2.0 * LEFT;
/// Where the switch between one Space and all of them is, and where what it shows starts.
const TABS: f64 = 48.0;
const TOP: f64 = 106.0;
/// Between controls beside each other.
const GAP: f64 = 6.0;
/// How high the panel is, and how much the color picker adds.
const HEIGHT: f64 = 464.0;
const PICKER: f64 = 182.0;
/// The most that it can need.
pub const MOST_HEIGHT: f64 = HEIGHT + PICKER;
/// The width of the card of a style.
const STYLE: f64 = (INNER - 12.0) / 2.0;
/// How large the circle of a color is, and how far down.
const SWATCH: f64 = 24.0;
const SWATCHES: f64 = TOP + 158.0;

pub const SLIDERS: [(Control, &str); 3] = [
    (Control::Blur, "Blur strength"),
    (Control::Tint, "Tint strength"),
    (Control::Border, "Border brightness"),
];
/// What the colors are called.
const NAMES: [&str; COLORS.len()] = ["Red", "Orange", "Yellow", "Green", "Teal", "Blue", "Purple", "Pink"];
/// The sizes of the icons, and what they are called.
const SIZES: [(Option<IconSize>, &str); 4] =
    [(None, "Desktop"), (Some(IconSize::Small), "Small"), (Some(IconSize::Medium), "Medium"), (Some(IconSize::Large), "Large")];

/// What the panel is about.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Space,
    All,
}

const TITLES: [(Tab, &str); 2] = [(Tab::Space, "This Space"), (Tab::All, "All Spaces")];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Close,
    /// What the panel is about.
    Tab(Tab),
    Style(Style),
    /// A color by its place in the grid. 0 is no color.
    Color(usize),
    /// The color that was last picked or typed, if it isn't in the grid.
    CustomColor,
    /// The square with every saturation and brightness of a hue.
    Shade,
    Hue,
    Hex,
    Blur,
    Tint,
    Border,
    ResetSpace,
    ResetAll,
    /// None is the size of the icons on the desktop.
    Size(Option<IconSize>),
    /// The icon before the name.
    Symbol(Symbol),
}

impl Control {
    pub fn is_slider(self) -> bool {
        SLIDERS.iter().any(|s| s.0 == self)
    }

    /// Whether it follows the pointer while the button is down, and the arrow keys.
    pub fn is_dragged(self) -> bool {
        self.is_slider() || matches!(self, Control::Shade | Control::Hue)
    }
}

/// The control that Tab goes to from another one, or from none.
pub fn step<T: Copy + PartialEq>(all: &[T], from: Option<T>, by: isize) -> T {
    let next = match from.and_then(|f| all.iter().position(|c| *c == f)) {
        Some(i) => (i as isize + by).rem_euclid(all.len() as isize) as usize,
        None if by < 0 => all.len() - 1,
        None => 0,
    };
    all[next]
}

/// How a button looks.
#[derive(Clone, Copy, Default)]
pub struct Button {
    /// It opens a menu.
    pub opens: bool,
    /// The one that is used most.
    pub main: bool,
    pub hot: bool,
}

pub fn draw_button(c: &mut Canvas, ink: &mut dyn DrawText, t: &Theme, a: Area, title: &str, b: Button) {
    c.fill_round(if b.main { t.accent } else { t.control }, a, 6.0);
    if b.hot {
        c.fill_round(if b.main { with_alpha(t.back, 0x28) } else { t.hover }, a, 6.0);
    }
    c.border(t.line, a, 6.0, 1.0, None);
    let text = Text { size: 14.0, bold: false, color: if b.main { t.back } else { t.text }, align: if b.opens { Align::Left } else { Align::Center } };
    if b.opens {
        ink.text(c, title, Area::new(a.x + 10.0, a.y, a.w - 28.0, a.h), text);
        let (x, y) = (a.right() - 13.0, a.y + a.h / 2.0);
        c.line(t.muted, 1.4, (x - 4.0, y - 2.0), (x, y + 2.0));
        c.line(t.muted, 1.4, (x, y + 2.0), (x + 4.0, y - 2.0));
    } else {
        ink.text(c, title, a, text);
    }
}

/// The button that takes something out of a list.
pub fn draw_cross(c: &mut Canvas, t: &Theme, a: Area, hot: bool) {
    if hot {
        c.fill_round(t.hover, a, 6.0);
    }
    let (x, y) = (a.x + a.w / 2.0, a.y + a.h / 2.0);
    c.line(t.muted, 1.4, (x - 4.0, y - 4.0), (x + 4.0, y + 4.0));
    c.line(t.muted, 1.4, (x - 4.0, y + 4.0), (x + 4.0, y - 4.0));
}

pub fn draw_tick(c: &mut Canvas, t: &Theme, (x, y): (f64, f64), on: bool, usable: bool) {
    let a = Area::new(x, y, 16.0, 16.0);
    if on {
        c.fill_round(if usable { t.accent } else { t.track }, a, 4.0);
        c.line(t.back, 1.8, (x + 4.0, y + 8.0), (x + 7.0, y + 11.0));
        c.line(t.back, 1.8, (x + 7.0, y + 11.0), (x + 12.0, y + 5.0));
    } else {
        c.border(if usable { t.track } else { t.line }, a, 4.0, 1.5, None);
    }
}

/// The X that closes a window.
pub fn draw_close(c: &mut Canvas, t: &Theme, a: Area, hot: bool) {
    if hot {
        c.fill_round(t.hover, a, 6.0);
    }
    let (x, y) = (a.x + 15.0, a.y + 15.0);
    c.line(t.muted, 1.4, (x - 4.0, y - 4.0), (x + 4.0, y + 4.0));
    c.line(t.muted, 1.4, (x - 4.0, y + 4.0), (x + 4.0, y - 4.0));
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// How to draw a line of text.
#[derive(Clone, Copy)]
pub struct Text {
    pub size: f64,
    pub bold: bool,
    pub color: u32,
    pub align: Align,
}

pub trait DrawText {
    /// Draws one line, centered vertically in `area` and cut off with an ellipsis.
    fn text(&mut self, canvas: &mut Canvas, text: &str, area: Area, style: Text);
    /// Draws an icon that is as large as `area`.
    fn symbol(&mut self, _canvas: &mut Canvas, _symbol: char, _area: Area, _color: u32) {}
}

pub struct Panel {
    pub tab: Tab,
    /// Whether the picker for a color of one's own shows.
    picker: bool,
    color: Option<[u8; 3]>,
    /// Where the color picker is. Kept apart from the color, because gray has no hue.
    hsv: Hsv,
    /// The last color that isn't in the grid.
    custom: Option<[u8; 3]>,
    pub icon_size: Option<IconSize>,
    pub symbol: Symbol,
    /// The look of all Spaces.
    pub look: Look,
    pub dark: bool,
    pub hot: Option<Control>,
    /// The control that the keyboard acts on. Shown once the keyboard is used.
    pub focus: Option<Control>,
    /// Whether a text box covers the hex code.
    pub typing: bool,
}

impl Panel {
    pub fn new(color: Option<[u8; 3]>, look: Look, dark: bool) -> Self {
        let mut hsv = Hsv { h: 0.0, s: 0.0, v: 0.0 };
        // Where the picker starts when the Space has no color.
        hsv.set_rgb(COLORS[5]);
        let mut p = Panel { tab: Tab::Space, picker: false, color: None, hsv, custom: None, icon_size: None, symbol: Symbol::default(), look, dark, hot: None, focus: None, typing: false };
        p.set_color(color);
        p.picker = p.selected_color() == Control::CustomColor;
        p
    }

    /// All controls that can be used now, in keyboard order.
    pub fn controls(&self) -> Vec<Control> {
        let mut out: Vec<_> = TITLES.map(|t| Control::Tab(t.0)).to_vec();
        match self.tab {
            Tab::Space => {
                out.extend(Symbol::ALL.map(Control::Symbol));
                out.extend((0..=COLORS.len()).map(Control::Color));
                out.push(Control::CustomColor);
                if self.picker {
                    out.extend([Control::Shade, Control::Hue, Control::Hex]);
                }
                out.extend(SIZES.map(|s| Control::Size(s.0)));
                out.push(Control::ResetSpace);
            }
            Tab::All => {
                out.extend(Style::ALL.map(Control::Style));
                out.extend(SLIDERS.map(|s| s.0).into_iter().filter(|c| self.enabled(*c)));
                out.push(Control::ResetAll);
            }
        }
        out.push(Control::Close);
        out
    }

    /// How high the panel is now.
    pub fn height(&self) -> f64 {
        HEIGHT + if self.tab == Tab::Space && self.picker { PICKER } else { 0.0 }
    }

    /// Goes to the other part.
    pub fn turn_to(&mut self, tab: Tab) {
        self.tab = tab;
        self.hot = None;
    }

    /// Only glass has a lit edge.
    fn enabled(&self, c: Control) -> bool {
        c != Control::Border || self.look.style == Style::Glass
    }

    fn swatch(i: usize) -> Area {
        let step = (INNER - 6.0 - SWATCH) / (COLORS.len() + 1) as f64;
        Area::new(LEFT + 3.0 + step * i as f64, SWATCHES, SWATCH, SWATCH)
    }

    /// One of several buttons next to each other.
    fn part(i: usize, of: usize, y: f64, h: f64) -> Area {
        let w = (INNER + GAP) / of as f64;
        Area::new(LEFT + w * i as f64, y, w - GAP, h)
    }

    pub fn area(&self, c: Control) -> Area {
        let more = if self.picker { PICKER } else { 0.0 };
        let slider = |i: f64| Area::new(LEFT, TOP + 158.0 + 52.0 * i, INNER, 20.0);
        match c {
            Control::Close => Area::new(WIDTH - 40.0, 10.0, 30.0, 30.0),
            Control::Tab(tab) => {
                let w = (INNER - 9.0) / 2.0;
                Area::new(LEFT + 3.0 + (w + 3.0) * tab as usize as f64, TABS + 3.0, w, 32.0)
            }
            Control::Symbol(symbol) => {
                let i = Symbol::ALL.iter().position(|s| *s == symbol).unwrap_or(0);
                Self::part(i % 7, 7, TOP + 28.0 + 42.0 * (i / 7) as f64, 36.0)
            }
            Control::Color(i) => Self::swatch(i),
            Control::CustomColor => Self::swatch(COLORS.len() + 1),
            Control::Shade => Area::new(LEFT, SWATCHES + 44.0, INNER, 100.0),
            Control::Hue => Area::new(LEFT, SWATCHES + 156.0, INNER, 14.0),
            Control::Hex => Area::new(LEFT + 38.0, SWATCHES + 182.0, INNER - 38.0, 32.0),
            Control::Size(size) => {
                let i = SIZES.iter().position(|s| s.0 == size).unwrap_or(0);
                Self::part(i, 4, SWATCHES + 76.0 + more, 32.0)
            }
            Control::Style(s) => Area::new(LEFT + (STYLE + 12.0) * s as usize as f64, TOP + 28.0, STYLE, 90.0),
            Control::Blur => slider(0.0),
            Control::Tint => slider(1.0),
            Control::Border => slider(2.0),
            Control::ResetSpace | Control::ResetAll => Area::new(WIDTH - LEFT - 132.0, self.height() - 52.0, 132.0, 32.0),
        }
    }

    /// Where the text box of the hex code goes, inside its frame.
    pub fn hex_text(&self) -> Area {
        let a = self.area(Control::Hex);
        Area::new(a.x + 10.0, a.y + 6.0, a.w - 20.0, 19.0)
    }

    pub fn hit(&self, x: f64, y: f64) -> Option<Control> {
        self.controls().into_iter().find(|&c| {
            let a = self.area(c);
            // Room around the small controls, so they are easy to hit.
            let slack = if c.is_dragged() || matches!(c, Control::Color(_) | Control::CustomColor) { 3.0 } else { 0.0 };
            Area::new(a.x - slack, a.y - slack, a.w + 2.0 * slack, a.h + 2.0 * slack).contains(x, y)
        })
    }

    fn value(&self, c: Control) -> f64 {
        match c {
            Control::Blur => self.look.blur_strength,
            Control::Tint => self.look.tint_strength,
            _ => self.look.border_brightness,
        }
    }

    /// Sets a slider, in whole percents. Returns whether it changed.
    fn set_value(&mut self, c: Control, v: f64) -> bool {
        let v = (v.clamp(0.0, 1.0) * 100.0).round() / 100.0;
        let slot = match c {
            Control::Blur => &mut self.look.blur_strength,
            Control::Tint => &mut self.look.tint_strength,
            _ => &mut self.look.border_brightness,
        };
        std::mem::replace(slot, v) != v
    }

    pub fn color(&self) -> Option<[u8; 3]> {
        self.color
    }

    pub fn set_color(&mut self, color: Option<[u8; 3]>) {
        self.color = color;
        if let Some(rgb) = color {
            self.hsv.set_rgb(rgb);
            self.keep_custom();
        }
    }

    fn keep_custom(&mut self) {
        if self.selected_color() == Control::CustomColor {
            self.custom = self.color;
        }
    }

    /// Moves the color picker. Returns whether anything changed.
    fn set_hsv(&mut self, hsv: Hsv) -> bool {
        let hsv = Hsv { h: hsv.h.clamp(0.0, 1.0), s: hsv.s.clamp(0.0, 1.0), v: hsv.v.clamp(0.0, 1.0) };
        let color = Some(hsv.to_rgb());
        let changed = (hsv, color) != (self.hsv, self.color);
        (self.hsv, self.color) = (hsv, color);
        self.keep_custom();
        changed
    }

    /// Moves a control to the pointer. Returns whether anything changed.
    pub fn drag(&mut self, c: Control, x: f64, y: f64) -> bool {
        let a = self.area(c);
        let (x, y) = ((x - a.x) / a.w, (y - a.y) / a.h);
        match c {
            Control::Shade => self.set_hsv(Hsv { s: x, v: 1.0 - y, ..self.hsv }),
            Control::Hue => self.set_hsv(Hsv { h: x, ..self.hsv }),
            _ => self.set_value(c, x),
        }
    }

    /// Moves a control by one step of the arrow keys, right and up. Returns whether anything changed.
    pub fn nudge(&mut self, c: Control, right: f64, up: f64) -> bool {
        let Hsv { h, s, v } = self.hsv;
        match c {
            Control::Shade => self.set_hsv(Hsv { h, s: s + right * 0.05, v: v + up * 0.05 }),
            Control::Hue => self.set_hsv(Hsv { h: h + (right + up) / 72.0, s, v }),
            _ => self.set_value(c, self.value(c) + (right + up) * 0.05),
        }
    }

    pub fn pick_color(&mut self, i: usize) {
        self.picker = false;
        self.set_color(i.checked_sub(1).and_then(|i| COLORS.get(i)).copied());
    }

    /// Goes back to the last color that isn't in the row, or starts one from the current hue.
    pub fn pick_custom(&mut self) {
        self.picker = true;
        let start = Hsv { s: 1.0, v: 1.0, ..self.hsv }.to_rgb();
        self.set_color(Some(self.custom.unwrap_or(start)));
    }

    /// Puts back all that is about this Space.
    pub fn reset_space(&mut self) {
        (self.color, self.icon_size, self.symbol, self.picker) = (None, None, Symbol::default(), false);
    }

    /// Puts the sliders back, which are about all Spaces. Keeps the style.
    pub fn reset_all(&mut self) {
        self.look = Look { style: self.look.style, ..Default::default() };
    }

    fn selected_color(&self) -> Control {
        let Some(color) = self.color else { return Control::Color(0) };
        COLORS.iter().position(|c| *c == color).map_or(Control::CustomColor, |i| Control::Color(i + 1))
    }

    /// Moves the keyboard to the next or previous control.
    pub fn step_focus(&mut self, by: isize) {
        self.focus = Some(step(&self.controls(), self.focus, by));
    }

    /// What a screen reader learns about the window.
    pub fn nodes(&self) -> Vec<Node> {
        let selected = self.selected_color();
        let color = || self.color.map_or("No color".into(), to_hex);
        let about = |c: Control| Some(match c {
            Control::Close => About::named("Close"),
            Control::Color(0) => About::named("No color").choice(selected == c),
            Control::Color(i) => About::named(NAMES[i - 1]).choice(selected == c),
            Control::CustomColor => About::named("Color of your own").choice(selected == c),
            Control::Shade => About::named("Lightness and strength of the color").slider(color()),
            Control::Hue => About::named("Hue").slider(format!("{:.0} degrees", self.hsv.h * 360.0)),
            // Its box tells about itself.
            Control::Hex if self.typing => return None,
            Control::Hex => About::named("Code of the color").value(color()),
            Control::Tab(tab) => About::button().choice(self.tab == tab),
            Control::ResetSpace | Control::ResetAll => About::button(),
            Control::Style(s) => About::button().choice(self.look.style == s),
            Control::Size(s) => {
                let name = SIZES.iter().find(|n| n.0 == s).map_or("", |n| n.1);
                About::named(if s.is_none() { "Icon size as on the desktop".into() } else { format!("{name} icons") }).choice(self.icon_size == s)
            }
            Control::Symbol(Symbol::Nothing) => About::named("No icon by the name").choice(self.symbol == Symbol::Nothing),
            Control::Symbol(s) => About::named(format!("{s:?} icon by the name")).choice(self.symbol == s),
            Control::Blur | Control::Tint | Control::Border => {
                let name = SLIDERS.iter().find(|s| s.0 == c).map_or("", |s| s.1);
                About::named(name).slider(format!("{:.0}%", self.value(c) * 100.0))
            }
        });
        access::nodes((WIDTH, self.height()), self.controls(), self.focus, |c| self.area(c), about, |c, ink| self.draw(c, ink))
    }

    pub fn draw(&self, c: &mut Canvas, ink: &mut dyn DrawText) {
        let t = &Theme::of(self.dark);
        let label = Text { size: 14.0, bold: false, color: t.text, align: Align::Left };
        c.fill_round(t.back, Area::new(-2.0, -2.0, WIDTH + 4.0, self.height() + 4.0), 0.0);
        ink.text(c, "Customize", Area::new(LEFT, 10.0, 200.0, 26.0), Text { size: 17.0, bold: true, ..label });
        draw_close(c, t, self.area(Control::Close), self.hot == Some(Control::Close));

        c.fill_round(t.line, Area::new(LEFT, TABS, INNER, 38.0), 8.0);
        for (tab, name) in TITLES {
            let (a, on) = (self.area(Control::Tab(tab)), self.tab == tab);
            if on {
                c.fill_round(t.control, a, 6.0);
                if self.dark {
                    c.border(t.track, a, 6.0, 1.0, None);
                }
                if theme::now().contrast.is_some() {
                    c.border(t.accent, a, 6.0, 2.0, None);
                }
            } else if self.hot == Some(Control::Tab(tab)) {
                c.fill_round(t.hover, a, 6.0);
            }
            ink.text(c, name, a, Text { bold: on, align: Align::Center, ..label });
        }
        match self.tab {
            Tab::Space => self.draw_space(c, ink, t, label),
            Tab::All => self.draw_all(c, ink, t, label),
        }

        if let Some(f) = self.focus {
            let a = self.area(f);
            let (by, radius) = match f {
                Control::Color(_) | Control::CustomColor => (8.0, 20.0),
                Control::Style(_) => (3.0, 12.0),
                Control::Tab(_) => (0.0, 6.0),
                _ => (3.0, 8.0),
            };
            c.border(t.text, Area::new(a.x - by, a.y - by, a.w + 2.0 * by, a.h + 2.0 * by), radius, 1.5, None);
        }
    }

    /// What is only about one Space.
    fn draw_space(&self, c: &mut Canvas, ink: &mut dyn DrawText, t: &Theme, label: Text) {
        let heading = |y: f64| Area::new(LEFT, y, INNER, 20.0);
        let bold = Text { bold: true, ..label };
        ink.text(c, "Icon by the name", heading(TOP), bold);
        for symbol in Symbol::ALL {
            let (control, on) = (Control::Symbol(symbol), self.symbol == symbol);
            self.draw_button(c, ink, t, (control, ""), on, label);
            let a = self.area(control);
            let middle = Area::new(a.x + a.w / 2.0 - 8.0, a.y + a.h / 2.0 - 8.0, 16.0, 16.0);
            match symbol.character() {
                Some(s) => ink.symbol(c, s, middle, if on { t.accent } else { t.text }),
                None => no_color(c, t, middle),
            }
        }

        ink.text(c, "Color", heading(SWATCHES - 32.0), bold);
        let selected = self.selected_color();
        for i in 0..=COLORS.len() + 1 {
            let (a, round) = (Self::swatch(i), SWATCH / 2.0);
            let control = if i > COLORS.len() { Control::CustomColor } else { Control::Color(i) };
            match control {
                Control::CustomColor => {
                    c.paint(a, round, hue);
                    if let Some(color) = self.color.filter(|_| selected == control) {
                        c.fill_round(from_rgb(color), Area::new(a.x + 6.0, a.y + 6.0, 12.0, 12.0), 6.0);
                    }
                }
                Control::Color(0) => no_color(c, t, a),
                _ => c.fill_round(from_rgb(COLORS[i - 1]), a, round),
            }
            c.border(t.line, a, round, 1.0, None);
            let ring = |by: f64| Area::new(a.x - by, a.y - by, a.w + 2.0 * by, a.h + 2.0 * by);
            if selected == control {
                c.border(t.accent, ring(5.0), round + 5.0, 2.0, None);
            } else if self.hot == Some(control) {
                c.border(t.track, ring(4.0), round + 4.0, 1.5, None);
            }
        }
        if self.picker {
            self.draw_picker(c, ink, t, label);
        }

        ink.text(c, "Icon size", heading(self.area(Control::Size(None)).y - 28.0), bold);
        for (size, name) in SIZES {
            self.draw_button(c, ink, t, (Control::Size(size), name), self.icon_size == size, Text { size: 13.0, ..label });
        }
        self.draw_button(c, ink, t, (Control::ResetSpace, "Reset this Space"), false, label);
    }

    /// What all Spaces share.
    fn draw_all(&self, c: &mut Canvas, ink: &mut dyn DrawText, t: &Theme, label: Text) {
        ink.text(c, "Style", Area::new(LEFT, TOP, INNER, 20.0), Text { bold: true, ..label });
        for style in Style::ALL {
            self.draw_style(c, ink, t, style, label);
        }
        for (control, name) in SLIDERS {
            self.draw_slider(c, ink, t, control, name, label);
        }
        self.draw_button(c, ink, t, (Control::ResetAll, "Reset all Spaces"), false, label);
    }

    /// The square, the hue bar and the hex code. They always show the color of the Space.
    fn draw_picker(&self, c: &mut Canvas, ink: &mut dyn DrawText, t: &Theme, label: Text) {
        let (shade, bar, hex) = (self.area(Control::Shade), self.area(Control::Hue), self.area(Control::Hex));
        let Hsv { h, s, v } = self.hsv;
        let pure = |h: f64| Hsv { h, s: 1.0, v: 1.0 }.to_rgb();
        let full = pure(h).map(|c| c as f64);
        c.paint(shade, 8.0, |x, y| from_rgb(full.map(|c| ((255.0 + (c - 255.0) * x) * (1.0 - y)).round() as u8)));
        c.border(t.line, shade, 8.0, 1.0, None);
        c.paint(bar, 7.0, |x, _| from_rgb(pure(x)));
        c.border(t.line, bar, 7.0, 1.0, None);

        if let Some(color) = self.color {
            marker(c, bar.x + bar.w * h, bar.y + bar.h / 2.0, pure(h));
            marker(c, shade.x + shade.w * s, shade.y + shade.h * (1.0 - v), color);
        }

        ink.text(c, "Hex", Area::new(LEFT, hex.y, 36.0, hex.h), label);
        c.fill_round(t.control, hex, 6.0);
        let (line, width) = if self.typing { (t.accent, 2.0) } else { (t.track, 1.0) };
        c.border(line, hex, 6.0, width, None);
        if !self.typing {
            let color = if self.color.is_some() { t.text } else { t.muted };
            let text = self.color.map_or("No color".into(), to_hex);
            ink.text(c, &text, self.hex_text(), Text { color, ..label });
        }
    }

    fn draw_button(&self, c: &mut Canvas, ink: &mut dyn DrawText, t: &Theme, (control, name): (Control, &str), on: bool, label: Text) {
        let a = self.area(control);
        c.fill_round(t.control, a, 6.0);
        if on {
            c.fill_round(with_alpha(t.accent, if self.dark { 41 } else { 26 }), a, 6.0);
        } else if self.hot == Some(control) {
            c.fill_round(t.hover, a, 6.0);
        }
        let (line, width) = if on { (t.accent, 2.0) } else { (t.line, 1.0) };
        c.border(line, a, 6.0, width, None);
        ink.text(c, name, a, Text { align: Align::Center, bold: on, ..label });
    }

    fn draw_style(&self, c: &mut Canvas, ink: &mut dyn DrawText, t: &Theme, style: Style, label: Text) {
        let a = self.area(Control::Style(style));
        let on = self.look.style == style;
        if on {
            c.fill_round(with_alpha(t.accent, if self.dark { 41 } else { 26 }), a, 9.0);
            c.border(t.accent, a, 9.0, 2.0, None);
        } else {
            let hot = self.hot == Some(Control::Style(style));
            c.border(if hot { t.track } else { t.line }, a, 9.0, 1.0, None);
        }
        self.draw_sample(c, Area::new(a.x + 7.0, a.y + 7.0, a.w - 14.0, 52.0), style);
        ink.text(c, style.name(), Area::new(a.x, a.y + 63.0, a.w, 22.0), Text { bold: on, align: Align::Center, ..label });
    }

    /// A small Space in this style, drawn by the same code as the real ones.
    fn draw_sample(&self, c: &mut Canvas, area: Area, style: Style) {
        let wall = Rect::new(0, 0, (area.w * c.scale).ceil() as i32, (area.h * c.scale).ceil() as i32);
        let dark = self.dark;
        // A bright stripe across a dark wallpaper, or soft light on a pale one.
        let color = |x: f64, y: f64| -> [f32; 3] {
            let at = x * 0.8 + (1.0 - y) * 0.2;
            let stripe = (1.0 - (at - 0.5).abs() / 0.16).clamp(0.0, 1.0) as f32;
            let (from, to) = if dark { ([0.04; 3], [0.85, 0.64, 0.25]) } else { ([0.74; 3], [0.88, 0.89, 0.91]) };
            std::array::from_fn(|i| from[i] + (to[i] - from[i]) * stripe)
        };
        let shrink = 2;
        let (w, h) = (wall.w / shrink + 1, wall.h / shrink + 1);
        let sample = (0..w * h).map(|i| color((i % w) as f64 / w as f64, (i / w) as f64 / h as f64));
        let mut picture = Picture { w: w as usize, h: h as usize, px: sample.collect() };
        picture.blur((6.0 * self.look.blur_strength * c.scale) as f32);
        let backdrops = [Backdrop { monitor: wall, picture, shrink }];
        c.paint(area, 6.0, |x, y| from_rgb(color(x, y).map(|v| (v * 255.0) as u8)));

        let px = |v: f64| (v * c.scale).round() as i32;
        let r = Rect::new(px(10.0), px(8.0), wall.w - 2 * px(10.0), wall.h - 2 * px(8.0));
        let look = Look { style, ..self.look.clone() };
        // Smaller than life.
        let p = glass::draw(&Header::SMALL, r, &backdrops, &look, self.color, c.scale * 0.36);
        let (left, top) = (px(area.x) + r.x, px(area.y) + r.y);
        for (y, &(first, last)) in p.rows.iter().enumerate() {
            let from = (y as i32 * r.w + first) as usize * 4;
            let to = ((top + y as i32) * c.w + left + first) as usize * 4;
            let len = (last - first) as usize * 4;
            c.px[to..to + len].copy_from_slice(&p.px[from..from + len]);
        }
    }

    fn draw_slider(&self, c: &mut Canvas, ink: &mut dyn DrawText, t: &Theme, control: Control, name: &str, label: Text) {
        let a = self.area(control);
        let on = self.enabled(control);
        let dim = |argb: u32| if on { argb } else { with_alpha(argb, 90) };
        let v = self.value(control);
        let row = Area::new(a.x, a.y - 24.0, INNER, 22.0);
        ink.text(c, name, row, Text { color: dim(t.text), ..label });
        let percent = format!("{:.0}%", v * 100.0);
        ink.text(c, &percent, row, Text { color: dim(t.muted), align: Align::Right, ..label });
        let (y, x) = (a.y + 10.0, a.x + INNER * v);
        c.fill_round(dim(t.track), Area::new(a.x, y - 2.0, INNER, 4.0), 2.0);
        if !on {
            return;
        }
        c.fill_round(t.accent, Area::new(a.x, y - 2.0, INNER * v, 4.0), 2.0);
        let dot = |r: f64| Area::new(x - r, y - r, 2.0 * r, 2.0 * r);
        c.fill_round(t.track, dot(10.0), 10.0);
        c.fill_round(t.control, dot(9.0), 9.0);
        let r = if self.hot == Some(control) { 6.0 } else { 5.0 };
        c.fill_round(t.accent, dot(r), r);
    }
}

/// A white circle with a line through it.
fn no_color(c: &mut Canvas, t: &Theme, a: Area) {
    c.fill_round(t.control, a, a.w / 2.0);
    c.line(0xFFDD3333, 2.0, (a.x + 5.5, a.bottom() - 5.5), (a.right() - 5.5, a.y + 5.5));
}

/// Shows where the color is, in a white ring that stands out on any color.
fn marker(c: &mut Canvas, x: f64, y: f64, color: [u8; 3]) {
    for (r, argb) in [(11.0, 0x59000000), (10.0, 0xFFFFFFFF), (7.0, from_rgb(color))] {
        c.fill_round(argb, Area::new(x - r, y - r, 2.0 * r, 2.0 * r), r);
    }
}

/// The color wheel of the custom swatch.
fn hue(x: f64, y: f64) -> u32 {
    let h = ((x - 0.5).atan2(0.5 - y) / std::f64::consts::TAU).rem_euclid(1.0) * 6.0;
    from_rgb([0.0, 4.0, 2.0].map(|shift| {
        let d = ((h + shift).rem_euclid(6.0) - 3.0).abs() - 1.0;
        (d.clamp(0.0, 1.0) * 215.0) as u8 + 30
    }))
}

/// The scale to draw the panel at. It is smaller than that of the display where the whole panel would
/// not fit.
pub fn fit(work: Rect, scale: f64) -> f64 {
    scale.min(work.h as f64 / MOST_HEIGHT).min(work.w as f64 / WIDTH)
}

/// Where to open a panel of this height: right of the Space, or else left of it, below it or above it. If
/// it fits nowhere, it covers the Space from the side with the most room. All in screen pixels, inside
/// the work area of the display.
pub fn place(space: Rect, work: Rect, scale: f64, height: f64) -> Rect {
    let px = |v: f64| (v * scale).round() as i32;
    let (w, h, gap) = (px(WIDTH), px(height), px(12.0));
    let inside_x = |x: i32| x.min(work.right() - w - gap).max(work.x);
    let inside_y = |y: i32| y.min(work.bottom() - h - gap).max(work.y);
    let (left, right) = (space.x - gap - w, space.right() + gap);
    let (above, below) = (space.y - gap - h, space.bottom() + gap);
    let (x, y) = if right + w <= work.right() {
        (right, inside_y(space.y))
    } else if left >= work.x {
        (left, inside_y(space.y))
    } else if below + h <= work.bottom() {
        (inside_x(space.x), below)
    } else if above >= work.y {
        (inside_x(space.x), above)
    } else if work.right() - space.right() >= space.x - work.x {
        (inside_x(right), inside_y(space.y))
    } else {
        (inside_x(left), inside_y(space.y))
    };
    Rect::new(x, y, w, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn panel(style: Style) -> Panel {
        let look = Look { style, ..Default::default() };
        Panel::new(None, look, false)
    }

    struct NoText;
    impl DrawText for NoText {
        fn text(&mut self, _: &mut Canvas, _: &str, _: Area, _: Text) {}
    }

    #[test]
    fn every_control_can_be_clicked_and_drawn() {
        for (style, tab, custom) in [(Style::Glass, Tab::Space, false), (Style::Matte, Tab::Space, true), (Style::Glass, Tab::All, true), (Style::Matte, Tab::All, false)] {
            let mut p = panel(style);
            if custom { p.pick_custom() } else { p.pick_color(2) }
            p.turn_to(tab);
            let all = p.controls();
            for (i, &c) in all.iter().enumerate() {
                let a = p.area(c);
                assert_eq!(p.hit(a.x + a.w / 2.0, a.y + a.h / 2.0), Some(c));
                assert!(a.x >= 0.0 && a.right() <= WIDTH && a.bottom() <= p.height() && p.height() <= MOST_HEIGHT);
                assert!(all[i + 1..].iter().all(|&o| !p.area(o).intersects(&a)), "{c:?}");
            }
            for scale in [1.0, 1.25, 1.5, 1.75, 2.0] {
                let (w, h) = ((WIDTH * scale) as i32, (p.height() * scale) as i32);
                let mut px = vec![0; (w * h * 4) as usize];
                p.dark = scale > 1.3;
                p.step_focus(1);
                crate::access::check(&p.nodes());
                p.draw(&mut Canvas { px: &mut px, w, h, scale }, &mut NoText);
                assert!(px.chunks(4).all(|p| p[3] >= 254));
            }
        }
    }

    #[test]
    fn picks_colors() {
        let mut p = panel(Style::Matte);
        assert_eq!(p.selected_color(), Control::Color(0));
        p.pick_color(6);
        assert_eq!((p.color, p.selected_color()), (Some([0x2f, 0x7b, 0xf0]), Control::Color(6)));
        p.set_color(Some([1, 2, 3]));
        assert_eq!(p.selected_color(), Control::CustomColor);
        p.pick_color(0);
        assert_eq!(p.color, None);
        // The rainbow brings back the last color of one's own, and shows the picker.
        assert!(!p.controls().contains(&Control::Hex));
        p.pick_custom();
        assert!(p.color == Some([1, 2, 3]) && p.controls().contains(&Control::Hex));
        // One that was picked before shows it right away.
        assert!(Panel::new(Some([1, 2, 3]), Look::default(), false).picker);
    }

    #[test]
    fn the_picker_follows_the_presets_and_the_pointer() {
        let mut p = panel(Style::Glass);
        let (shade, bar) = (p.area(Control::Shade), p.area(Control::Hue));
        // With no color, the first touch gives one.
        assert!(p.drag(Control::Hue, bar.x + bar.w / 3.0, bar.y));
        assert_eq!(p.selected_color(), Control::CustomColor);
        assert!(p.drag(Control::Shade, shade.right() + 50.0, shade.y - 50.0));
        assert_eq!(p.color, Some([0, 255, 0]));
        assert!(!p.drag(Control::Shade, shade.right(), shade.y));
        // The hue stays while the color is black or gray.
        p.drag(Control::Shade, shade.x, shade.bottom());
        assert_eq!(p.color, Some([0, 0, 0]));
        assert!(p.drag(Control::Hue, bar.right(), bar.y));
        p.drag(Control::Shade, shade.right(), shade.y);
        assert_eq!(p.color, Some([255, 0, 0]));

        for (i, color) in COLORS.into_iter().enumerate() {
            p.pick_color(i + 1);
            assert_eq!((p.hsv.to_rgb(), p.selected_color()), (color, Control::Color(i + 1)));
        }
        let before = p.hsv;
        assert!(p.nudge(Control::Shade, 0.0, -1.0) && p.hsv.v < before.v && p.hsv.s == before.s);
        assert!(p.nudge(Control::Hue, 1.0, 0.0) && p.hsv.h > before.h);
    }

    #[test]
    fn sliders_only_work_where_they_do_something() {
        let sliders = |mut p: Panel| {
            p.turn_to(Tab::All);
            p.controls().into_iter().filter(|c| c.is_slider()).count()
        };
        assert_eq!(Style::ALL.map(|s| sliders(panel(s))), [3, 2]);
        let mut p = panel(Style::Matte);
        assert!(p.drag(Control::Blur, LEFT + INNER * 0.704, 0.0));
        assert_eq!(p.look, Look { style: Style::Matte, blur_strength: 0.70, ..Default::default() });
        assert!(!p.set_value(Control::Blur, 0.7));
        p.pick_color(1);
        p.icon_size = Some(IconSize::Large);
        p.reset_space();
        assert_eq!((p.color, p.icon_size, p.look.blur_strength), (None, None, 0.7));
        p.pick_color(1);
        p.reset_all();
        assert_eq!((p.look, p.color), (Look { style: Style::Matte, ..Default::default() }, Some(COLORS[0])));
    }

    #[test]
    fn opens_beside_the_space_on_its_display() {
        let work = Rect::new(0, 0, 1920, 1040);
        let at = |x, y, w, h| {
            let r = place(Rect::new(x, y, w, h), work, 1.0, HEIGHT);
            assert_eq!((r.w, r.h), (344, 464));
            (r.x, r.y)
        };
        assert_eq!(at(100, 60, 400, 300), (512, 60));
        assert_eq!(at(1500, 900, 400, 100), (1144, 564));
        // Too wide for either side, so below or above it.
        assert_eq!(at(300, 60, 1400, 300), (300, 372));
        assert_eq!(at(300, 700, 1400, 300), (300, 224));
        // Too big for that too.
        assert_eq!(at(100, 60, 1700, 900), (1564, 60));
        assert_eq!(at(340, 60, 1500, 900), (0, 60));
        assert_eq!(fit(work, 1.5), 1.5);
        // 1366 x 768 at 175%, less the taskbar.
        let short = Rect::new(0, 0, 1366, 720);
        let r = place(Rect::new(60, 60, 400, 300), short, fit(short, 1.75), MOST_HEIGHT);
        assert!(r.y >= 0 && r.bottom() <= 720 && r.right() <= 1366, "{r:?}");
    }
}
