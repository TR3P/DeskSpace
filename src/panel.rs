//! The Customize panel: what it holds, where each control is, and how it looks. The window
//! around it, and the text drawing, are in `win`.
use crate::glass::{self, Backdrop, Picture, CLASSIC_COLORS, GLASS_COLORS, SHRINK};
use crate::layout::{Appearance, Area, Style};
use crate::raster::{from_rgb, with_alpha, Canvas};
use crate::rect::Rect;

pub const WIDTH: f64 = 312.0;
pub const HEIGHT: f64 = 500.0;
const LEFT: f64 = 18.0;
const INNER: f64 = WIDTH - 2.0 * LEFT;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Close,
    Style(Style),
    /// A color by its place in the row. 0 is the default color.
    Color(usize),
    CustomColor,
    Tint,
    Border,
    AllSpaces,
    Reset,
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
}

struct Theme {
    back: u32,
    text: u32,
    muted: u32,
    line: u32,
    control: u32,
    track: u32,
    accent: u32,
}

const LIGHT: Theme = Theme {
    back: 0xFFF9F9FA,
    text: 0xFF1B1B1D,
    muted: 0xFF62646B,
    line: 0x1A000000,
    control: 0xFFFFFFFF,
    track: 0xFFC4C6CB,
    accent: 0xFF0F63C7,
};
const DARK: Theme = Theme {
    back: 0xFF26262A,
    text: 0xFFF4F4F6,
    muted: 0xFFB0B2BA,
    line: 0x21FFFFFF,
    control: 0xFF48494F,
    track: 0xFF696B73,
    accent: 0xFF6CB2FF,
};

pub struct Panel {
    pub name: String,
    pub look: Appearance,
    pub all_spaces: bool,
    pub dark: bool,
    pub hot: Option<Control>,
    /// The control that the keyboard acts on. Shown once the keyboard is used.
    pub focus: Option<Control>,
}

impl Panel {
    /// The colors after the default one.
    fn colors(&self) -> &'static [[u8; 3]] {
        match self.look.style {
            Style::Classic => &CLASSIC_COLORS,
            Style::Glass => &GLASS_COLORS,
        }
    }

    /// All controls that can be used now, in keyboard order.
    pub fn controls(&self) -> Vec<Control> {
        let mut out = vec![Control::Style(Style::Classic), Control::Style(Style::Glass)];
        out.extend((0..=self.colors().len()).map(Control::Color));
        out.push(Control::CustomColor);
        out.extend([Control::Tint, Control::Border].into_iter().filter(|c| self.enabled(*c)));
        out.extend([Control::AllSpaces, Control::Reset, Control::Close]);
        out
    }

    /// Classic has a fixed strength and border, and glass without a color has nothing to tint.
    fn enabled(&self, c: Control) -> bool {
        match c {
            Control::Border => self.look.style == Style::Glass,
            Control::Tint => self.look.style == Style::Glass && !self.look.is_default_color(),
            _ => true,
        }
    }

    fn swatch(i: usize) -> Area {
        let step = INNER / 5.0;
        Area::new(LEFT + step * (i % 5) as f64 + (step - 30.0) / 2.0, 217.0 + 40.0 * (i / 5) as f64, 30.0, 30.0)
    }

    fn area(&self, c: Control) -> Area {
        match c {
            Control::Close => Area::new(WIDTH - 42.0, 12.0, 30.0, 30.0),
            Control::Style(Style::Classic) => Area::new(LEFT, 82.0, 133.0, 91.0),
            Control::Style(Style::Glass) => Area::new(LEFT + 143.0, 82.0, 133.0, 91.0),
            Control::Color(i) => Self::swatch(i),
            Control::CustomColor => Self::swatch(self.colors().len() + 1),
            Control::Tint => Area::new(LEFT, 332.0, INNER, 20.0),
            Control::Border => Area::new(LEFT, 397.0, INNER, 20.0),
            Control::AllSpaces => Area::new(LEFT, 454.0, 160.0, 25.0),
            Control::Reset => Area::new(WIDTH - LEFT - 67.0, 450.0, 67.0, 33.0),
        }
    }

    pub fn hit(&self, x: f64, y: f64) -> Option<Control> {
        self.controls().into_iter().find(|&c| {
            let a = self.area(c);
            // Room around the small controls, so they are easy to hit.
            let slack = if matches!(c, Control::Tint | Control::Border | Control::Color(_) | Control::CustomColor) { 5.0 } else { 0.0 };
            Area::new(a.x - slack, a.y - slack, a.w + 2.0 * slack, a.h + 2.0 * slack).contains(x, y)
        })
    }

    pub fn value(&self, c: Control) -> f64 {
        if c == Control::Tint { self.look.tint_strength } else { self.look.border_brightness }
    }

    /// Sets a slider, in whole percents. Returns whether it changed.
    pub fn set_value(&mut self, c: Control, v: f64) -> bool {
        let v = (v.clamp(0.0, 1.0) * 100.0).round() / 100.0;
        let slot = if c == Control::Tint { &mut self.look.tint_strength } else { &mut self.look.border_brightness };
        std::mem::replace(slot, v) != v
    }

    /// The slider value under a pointer.
    pub fn value_at(x: f64) -> f64 {
        (x - LEFT) / INNER
    }

    pub fn pick_color(&mut self, i: usize) {
        match i.checked_sub(1).and_then(|i| self.colors().get(i)) {
            Some(c) => self.look.set_rgb(*c),
            None => self.look.color = Appearance::default().color,
        }
    }

    /// Puts back the default color, tint and border, and keeps the style.
    pub fn reset(&mut self) {
        let style = self.look.style;
        self.look.copy_look(&Appearance { style, ..Default::default() });
    }

    fn selected_color(&self) -> Control {
        if self.look.is_default_color() {
            return Control::Color(0);
        }
        let i = self.colors().iter().position(|c| *c == self.look.rgb());
        i.map_or(Control::CustomColor, |i| Control::Color(i + 1))
    }

    /// Moves the keyboard to the next or previous control.
    pub fn step_focus(&mut self, by: isize) {
        let all = self.controls();
        let at = self.focus.and_then(|f| all.iter().position(|c| *c == f));
        let next = match at {
            Some(i) => (i as isize + by).rem_euclid(all.len() as isize) as usize,
            None if by < 0 => all.len() - 1,
            None => 0,
        };
        self.focus = Some(all[next]);
    }

    pub fn draw(&self, c: &mut Canvas, ink: &mut dyn DrawText) {
        let t = if self.dark { &DARK } else { &LIGHT };
        let label = Text { size: 14.0, bold: false, color: t.text, align: Align::Left };
        c.fill_round(t.back, Area::new(-2.0, -2.0, WIDTH + 4.0, HEIGHT + 4.0), 0.0);

        ink.text(c, &format!("Customize {}", self.name), Area::new(LEFT, 14.0, INNER - 30.0, 26.0), Text { size: 15.0, bold: true, ..label });
        let close = self.area(Control::Close);
        if self.hot == Some(Control::Close) {
            c.fill_round(t.line, close, 6.0);
        }
        let (x, y) = (close.x + 15.0, close.y + 15.0);
        c.line(t.muted, 1.4, (x - 4.0, y - 4.0), (x + 4.0, y + 4.0));
        c.line(t.muted, 1.4, (x - 4.0, y + 4.0), (x + 4.0, y - 4.0));

        ink.text(c, "Style", Area::new(LEFT, 53.0, INNER, 22.0), label);
        for style in [Style::Classic, Style::Glass] {
            self.draw_style(c, ink, t, style, label);
        }

        ink.text(c, "Color", Area::new(LEFT, 188.0, INNER, 22.0), label);
        let selected = self.selected_color();
        for i in 0..=self.colors().len() + 1 {
            let a = Self::swatch(i);
            let control = if i > self.colors().len() { Control::CustomColor } else { Control::Color(i) };
            match control {
                Control::CustomColor => {
                    c.paint(a, 15.0, hue);
                    if selected == control {
                        let inner = Area::new(a.x + 7.0, a.y + 7.0, 16.0, 16.0);
                        c.fill_round(from_rgb(self.look.rgb()), inner, 8.0);
                    }
                }
                Control::Color(0) if self.look.style == Style::Glass => {
                    c.fill_round(t.control, a, 15.0);
                    c.line(0xFFDD3333, 2.0, (a.x + 5.5, a.y + 24.5), (a.x + 24.5, a.y + 5.5));
                }
                Control::Color(0) => c.fill_round(from_rgb(Appearance::default().rgb()), a, 15.0),
                _ => c.fill_round(from_rgb(self.colors()[i - 1]), a, 15.0),
            }
            c.border(t.line, a, 15.0, 1.0, None);
            let ring = |by: f64| Area::new(a.x - by, a.y - by, 30.0 + 2.0 * by, 30.0 + 2.0 * by);
            if selected == control {
                c.border(t.accent, ring(5.0), 20.0, 2.0, None);
            } else if self.hot == Some(control) {
                c.border(t.track, ring(4.0), 19.0, 1.5, None);
            }
        }

        for (control, name) in [(Control::Tint, "Tint strength"), (Control::Border, "Border brightness")] {
            self.draw_slider(c, ink, t, control, name, label);
        }

        c.fill_round(t.line, Area::new(LEFT, 435.0, INNER, 1.0), 0.0);
        let row = self.area(Control::AllSpaces);
        let check = Area::new(LEFT, row.y + 4.0, 17.0, 17.0);
        if self.all_spaces {
            c.fill_round(t.accent, check, 4.0);
            c.line(t.back, 1.8, (check.x + 4.2, check.y + 8.8), (check.x + 7.2, check.y + 11.8));
            c.line(t.back, 1.8, (check.x + 7.2, check.y + 11.8), (check.x + 12.8, check.y + 5.4));
        } else {
            let hot = self.hot == Some(Control::AllSpaces);
            c.border(if hot { t.accent } else { t.muted }, check, 4.0, 1.5, None);
        }
        ink.text(c, "Use for all Spaces", Area::new(LEFT + 25.0, row.y, row.w - 25.0, row.h), label);
        let reset = self.area(Control::Reset);
        c.fill_round(t.control, reset, 6.0);
        if self.hot == Some(Control::Reset) {
            c.fill_round(t.line, reset, 6.0);
        }
        c.border(t.line, reset, 6.0, 1.0, None);
        ink.text(c, "Reset", reset, Text { align: Align::Center, ..label });

        if let Some(f) = self.focus {
            let a = self.area(f);
            let (by, radius) = match f {
                Control::Color(_) | Control::CustomColor => (8.0, 23.0),
                Control::Style(_) => (3.0, 12.0),
                _ => (3.0, 8.0),
            };
            c.border(t.text, Area::new(a.x - by, a.y - by, a.w + 2.0 * by, a.h + 2.0 * by), radius, 1.5, None);
        }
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
        self.draw_sample(c, Area::new(a.x + 8.0, a.y + 8.0, a.w - 16.0, 50.0), style);
        let name = if style == Style::Classic { "Classic" } else { "Glass" };
        ink.text(c, name, Area::new(a.x, a.y + 61.0, a.w, 24.0), Text { bold: on, align: Align::Center, ..label });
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
        let sample = |w: i32, h: i32| -> Vec<[f32; 3]> {
            (0..w * h).map(|i| color((i % w) as f64 / w as f64, (i / w) as f64 / h as f64)).collect()
        };
        let (w, h) = (wall.w / SHRINK + 1, wall.h / SHRINK + 1);
        let mut picture = Picture { w: w as usize, h: h as usize, px: sample(w, h) };
        picture.blur(1.5 * c.scale as f32);
        let sharp = sample(wall.w, wall.h).into_iter().map(|p| p.map(|v| (v * 255.0) as u8)).collect();
        let backdrops = [Backdrop { monitor: wall, picture, sharp: Some(sharp) }];
        c.paint(area, 6.0, |x, y| from_rgb(color(x, y).map(|v| (v * 255.0) as u8)));

        let px = |v: f64| (v * c.scale).round() as i32;
        let r = Rect::new(px(16.0), px(9.0), wall.w - 2 * px(16.0), wall.h - 2 * px(9.0));
        let look = Appearance { style, ..self.look.clone() };
        let p = glass::draw(r, &backdrops, &look, c.scale * 0.36);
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
        let row = Area::new(LEFT, a.y - 29.0, INNER, 22.0);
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

/// The color wheel of the custom swatch.
fn hue(x: f64, y: f64) -> u32 {
    let h = ((x - 0.5).atan2(0.5 - y) / std::f64::consts::TAU).rem_euclid(1.0) * 6.0;
    from_rgb([0.0, 4.0, 2.0].map(|shift| {
        let d = ((h + shift).rem_euclid(6.0) - 3.0).abs() - 1.0;
        (d.clamp(0.0, 1.0) * 215.0) as u8 + 30
    }))
}

/// Where to open the panel: right of the Space, or else left of it, or else over it. All in
/// screen pixels, inside the work area of the display.
pub fn place(space: Rect, work: Rect, scale: f64) -> Rect {
    let px = |v: f64| (v * scale).round() as i32;
    let (w, h, gap) = (px(WIDTH), px(HEIGHT), px(12.0));
    let x = if space.right() + gap + w <= work.right() {
        space.right() + gap
    } else if space.x - gap - w >= work.x {
        space.x - gap - w
    } else {
        work.right() - w - gap
    };
    let y = space.y.min(work.bottom() - h - gap).max(work.y);
    Rect::new(x.max(work.x), y, w, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn panel(style: Style) -> Panel {
        let look = Appearance { style, ..Default::default() };
        Panel { name: "Work".into(), look, all_spaces: false, dark: false, hot: None, focus: None }
    }

    struct NoText;
    impl DrawText for NoText {
        fn text(&mut self, _: &mut Canvas, _: &str, _: Area, _: Text) {}
    }

    #[test]
    fn every_control_can_be_clicked_and_drawn() {
        for style in [Style::Classic, Style::Glass] {
            let mut p = panel(style);
            p.pick_color(2);
            for c in p.controls() {
                let a = p.area(c);
                assert_eq!(p.hit(a.x + a.w / 2.0, a.y + a.h / 2.0), Some(c));
                assert!(a.x >= 0.0 && a.right() <= WIDTH && a.bottom() <= HEIGHT);
            }
            for scale in [1.0, 1.25, 1.5, 1.75, 2.0] {
                let (w, h) = ((WIDTH * scale) as i32, (HEIGHT * scale) as i32);
                let mut px = vec![0; (w * h * 4) as usize];
                p.dark = scale > 1.3;
                p.step_focus(1);
                p.draw(&mut Canvas { px: &mut px, w, h, scale }, &mut NoText);
                assert!(px.chunks(4).all(|p| p[3] >= 254));
            }
        }
    }

    #[test]
    fn colors_follow_the_style() {
        let mut p = panel(Style::Classic);
        assert_eq!(p.selected_color(), Control::Color(0));
        p.pick_color(2);
        assert_eq!((p.look.color.as_str(), p.selected_color()), ("#2563EB", Control::Color(2)));
        p.look.style = Style::Glass;
        assert_eq!(p.selected_color(), Control::CustomColor);
        p.pick_color(0);
        assert!(p.look.is_default_color());
    }

    #[test]
    fn sliders_only_work_where_they_do_something() {
        let mut p = panel(Style::Classic);
        assert!(!p.controls().contains(&Control::Border));
        p.look.style = Style::Glass;
        assert!(p.controls().contains(&Control::Border) && !p.controls().contains(&Control::Tint));
        p.pick_color(1);
        assert!(p.controls().contains(&Control::Tint));
        assert!(p.set_value(Control::Tint, Panel::value_at(LEFT + INNER * 0.704)));
        assert_eq!(p.look.tint_strength, 0.70);
        assert!(!p.set_value(Control::Tint, 0.7));
        p.reset();
        assert_eq!(p.look, Appearance { style: Style::Glass, ..Default::default() });
    }

    #[test]
    fn opens_beside_the_space_on_its_display() {
        let work = Rect::new(0, 0, 1920, 1040);
        assert_eq!(place(Rect::new(100, 60, 400, 300), work, 1.0), Rect::new(512, 60, 312, 500));
        assert_eq!(place(Rect::new(1500, 900, 400, 100), work, 1.0), Rect::new(1176, 528, 312, 500));
        let wide = place(Rect::new(100, 60, 1700, 300), work, 1.0);
        assert!(wide.x >= 0 && wide.right() <= 1920);
    }
}
