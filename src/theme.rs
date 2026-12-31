//! What the look of everything depends on, besides that of the Spaces: a light or dark theme, larger text, and
//! the contrast themes of Windows.
use crate::raster::with_alpha;
use serde::{Deserialize, Serialize};
use std::cell::Cell;

/// A theme that was chosen, instead of following Windows and the wallpaper.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Choice {
    Light,
    Dark,
}

/// Text that is larger than usual.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextSize {
    Large,
    Largest,
}

impl TextSize {
    pub fn factor(size: Option<Self>) -> f64 {
        match size {
            None => 1.0,
            Some(TextSize::Large) => 1.25,
            Some(TextSize::Largest) => 1.5,
        }
    }
}

/// The colors of a contrast theme of Windows, as 0xAARRGGBB.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Contrast {
    pub back: u32,
    pub text: u32,
    /// Behind what is selected.
    pub accent: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Now {
    pub choice: Option<Choice>,
    pub contrast: Option<Contrast>,
    /// How much larger the names of items in Spaces are.
    pub text: f64,
    /// How much larger Windows makes text. The names of items follow that already.
    pub windows_text: f64,
}

impl Now {
    const USUAL: Now = Now { choice: None, contrast: None, text: 1.0, windows_text: 1.0 };

    /// How much larger our own windows are, and the names of Spaces.
    pub fn larger(&self) -> f64 {
        self.text * self.windows_text
    }

    /// The size of a text on the header of a Space, which has no room for more.
    pub fn header_text(&self, size: f64) -> f64 {
        (size * self.larger()).min(size.max(26.0))
    }
}

thread_local! {
    static NOW: Cell<Now> = const { Cell::new(Now::USUAL) };
}

pub fn now() -> Now {
    NOW.get()
}

/// Returns whether something changed.
pub fn set(new: Now) -> bool {
    NOW.replace(new) != new
}

/// The colors of our windows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub back: u32,
    pub text: u32,
    pub muted: u32,
    /// Between parts, and around buttons.
    pub line: u32,
    /// Over what the pointer is on.
    pub hover: u32,
    pub control: u32,
    pub track: u32,
    pub accent: u32,
    pub danger: u32,
}

impl Theme {
    pub fn of(dark: bool) -> Theme {
        match now().contrast {
            Some(c) => Theme {
                back: c.back,
                text: c.text,
                muted: c.text,
                line: c.text,
                hover: with_alpha(c.accent, 0x60),
                control: c.back,
                track: c.text,
                accent: c.accent,
                danger: c.text,
            },
            None if dark => DARK,
            None => LIGHT,
        }
    }
}

const LIGHT: Theme = Theme {
    back: 0xFFF9F9FA,
    text: 0xFF1B1B1D,
    muted: 0xFF62646B,
    line: 0x1A000000,
    hover: 0x1A000000,
    control: 0xFFFFFFFF,
    track: 0xFFC4C6CB,
    accent: 0xFF0F63C7,
    danger: 0xFFC42B31,
};
const DARK: Theme = Theme {
    back: 0xFF26262A,
    text: 0xFFF4F4F6,
    muted: 0xFFB0B2BA,
    line: 0x21FFFFFF,
    hover: 0x21FFFFFF,
    control: 0xFF48494F,
    track: 0xFF696B73,
    accent: 0xFF6CB2FF,
    danger: 0xFFFF8087,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_contrast_theme_uses_only_its_own_colors() {
        assert_ne!(Theme::of(true), Theme::of(false));
        let c = Contrast { back: 0xFF000000, text: 0xFFFFFFFF, accent: 0xFF1AEBFF };
        assert!(set(Now { contrast: Some(c), ..now() }));
        let t = Theme::of(false);
        assert_eq!(t, Theme::of(true));
        for color in [t.back, t.text, t.muted, t.line, t.control, t.track, t.accent, t.danger] {
            assert!([c.back, c.text, c.accent].contains(&color));
        }
        set(Now::USUAL);
    }

    #[test]
    fn the_name_of_a_space_stays_on_its_header() {
        let n = Now { text: 1.5, windows_text: 2.25, ..Now::USUAL };
        assert_eq!((n.header_text(16.0), n.larger()), (26.0, 3.375));
        assert_eq!(Now { text: 1.25, ..Now::USUAL }.header_text(16.0), 20.0);
    }
}
