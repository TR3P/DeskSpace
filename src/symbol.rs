//! The small icon before the name of a Space. It is a character of the font that Windows has for its own icons.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Symbol {
    #[default]
    Monitor,
    Folder,
    Document,
    Work,
    Home,
    Star,
    Game,
    Picture,
    Music,
    Video,
    Download,
    Code,
    Web,
    /// Only the name.
    Nothing,
}

impl Symbol {
    pub const ALL: [Symbol; 14] = [
        Symbol::Monitor, Symbol::Folder, Symbol::Document, Symbol::Work, Symbol::Home, Symbol::Star, Symbol::Game,
        Symbol::Picture, Symbol::Music, Symbol::Video, Symbol::Download, Symbol::Code, Symbol::Web, Symbol::Nothing,
    ];

    pub fn character(self) -> Option<char> {
        Some(match self {
            Symbol::Monitor => '\u{E7F4}',
            Symbol::Folder => '\u{E8B7}',
            Symbol::Document => '\u{E8A5}',
            Symbol::Work => '\u{E821}',
            Symbol::Home => '\u{E80F}',
            Symbol::Star => '\u{E734}',
            Symbol::Game => '\u{E7FC}',
            Symbol::Picture => '\u{E91B}',
            Symbol::Music => '\u{E8D6}',
            Symbol::Video => '\u{E714}',
            Symbol::Download => '\u{E896}',
            Symbol::Code => '\u{E943}',
            Symbol::Web => '\u{E774}',
            Symbol::Nothing => return None,
        })
    }

    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}
