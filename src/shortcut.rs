//! The shortcuts that the user can change, and which keys they can have.
use serde::{Deserialize, Serialize};

/// What a shortcut does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Create,
    Find,
    /// Hides or shows all Spaces.
    Hide,
    /// Makes a Space of the selected items. It only works on the desktop, the others everywhere.
    Group,
}

impl Action {
    pub const ALL: [Action; 4] = [Action::Create, Action::Find, Action::Hide, Action::Group];

    pub fn title(self) -> &'static str {
        match self {
            Action::Create => "Create a Space",
            Action::Find => "Search all items",
            Action::Hide => "Hide or show all Spaces",
            Action::Group => "Make a Space of selected items",
        }
    }

    pub fn is_global(self) -> bool {
        self != Action::Group
    }

    pub fn default_keys(self) -> Shortcut {
        let key = match self {
            Action::Create => b'N',
            Action::Find => b'F',
            Action::Hide => b'H',
            Action::Group => b'G',
        };
        Shortcut { ctrl: true, alt: self.is_global(), shift: false, key: key as u16 }
    }
}

/// Keys that have a name of their own here, with their codes in Windows.
const NAMED: [(u16, &str); 10] = [
    (0x20, "Space"), (0x21, "PgUp"), (0x22, "PgDn"), (0x23, "End"), (0x24, "Home"),
    (0x25, "Left"), (0x26, "Up"), (0x27, "Right"), (0x28, "Down"), (0x2D, "Ins"),
];

fn key_name(key: u16) -> Option<String> {
    match key {
        0x30..=0x39 | 0x41..=0x5A => Some((key as u8 as char).to_string()),
        0x70..=0x7B => Some(format!("F{}", key - 0x6F)),
        _ => NAMED.iter().find(|n| n.0 == key).map(|n| n.1.into()),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Shortcut {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// The code of the key in Windows. 0 while only the others are held.
    pub key: u16,
}

impl Shortcut {
    /// The name of each key.
    pub fn keys(&self) -> Vec<String> {
        let held = [(self.ctrl, "Ctrl"), (self.alt, "Alt"), (self.shift, "Shift")];
        held.into_iter().filter(|h| h.0).map(|h| h.1.to_string()).chain(key_name(self.key)).collect()
    }

    pub fn text(&self) -> String {
        self.keys().join(" + ")
    }

    fn parse(text: &str) -> Option<Self> {
        let mut s = Shortcut::default();
        for part in text.split('+').map(str::trim) {
            match part {
                "Ctrl" => s.ctrl = true,
                "Alt" => s.alt = true,
                "Shift" => s.shift = true,
                _ if s.key != 0 => return None,
                _ => s.key = (1..0x80).find(|k| key_name(*k).is_some_and(|n| n == part))?,
            }
        }
        (s.key != 0).then_some(s)
    }

    /// Why an action can't have these keys, apart from other shortcuts.
    fn problem(&self, action: Action) -> Option<&'static str> {
        if key_name(self.key).is_none() {
            return Some("Use a letter, a number or F1 to F12");
        }
        if action.is_global() {
            return (self.ctrl as u8 + self.alt as u8 + (self.shift as u8) < 2).then_some("Hold two of Ctrl, Alt and Shift");
        }
        if !self.ctrl && !self.alt {
            return Some("Hold Ctrl or Alt with another key");
        }
        let (only_ctrl, ctrl_shift) = (self.ctrl && !self.alt && !self.shift, self.ctrl && !self.alt && self.shift);
        let letter = self.key as u8;
        let windows = NAMED.iter().any(|n| n.0 == self.key)
            || only_ctrl && b"ACDVXYZ".contains(&letter)
            || ctrl_shift && letter == b'N'
            // F4 closes and F5 reads the desktop again.
            || matches!(self.key, 0x73 | 0x74) && !(self.ctrl && self.alt);
        windows.then_some("Windows already uses this on the desktop")
    }
}

/// The shortcuts that differ from the usual ones. An empty text is none at all.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct Shortcuts {
    #[serde(skip_serializing_if = "Option::is_none")]
    create: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    find: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    hide: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    group: Option<String>,
}

impl Shortcuts {
    fn slot(&mut self, action: Action) -> &mut Option<String> {
        match action {
            Action::Create => &mut self.create,
            Action::Find => &mut self.find,
            Action::Hide => &mut self.hide,
            Action::Group => &mut self.group,
        }
    }

    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub fn get(&self, action: Action) -> Option<Shortcut> {
        let own = self.clone().slot(action).take();
        match own.as_deref() {
            None => Some(action.default_keys()),
            Some("") => None,
            // One that can't be read, or that was written by hand and can't work, is the usual one.
            Some(text) => Some(Shortcut::parse(text).filter(|s| s.problem(action).is_none()).unwrap_or(action.default_keys())),
        }
    }

    pub fn set(&mut self, action: Action, to: Option<Shortcut>) {
        let own = (to != Some(action.default_keys())).then(|| to.map_or(String::new(), |s| s.text()));
        *self.slot(action) = own;
    }

    /// The text of a shortcut, if there is one.
    pub fn text(&self, action: Action) -> Option<String> {
        self.get(action).map(|s| s.text())
    }

    /// Why an action can't have these keys.
    pub fn check(&self, action: Action, new: Shortcut) -> Option<String> {
        let other = Action::ALL.into_iter().find(|a| *a != action && self.get(*a) == Some(new));
        match other {
            Some(o) => Some(format!("Already used for “{}”", o.title())),
            None => new.problem(action).map(String::from),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(text: &str) -> Shortcut {
        Shortcut::parse(text).unwrap()
    }

    #[test]
    fn keys_are_read_back() {
        for text in ["Ctrl + Alt + N", "Ctrl + Alt + Shift + PgDn", "Alt + Shift + F12", "Ctrl + 0"] {
            assert_eq!(keys(text).text(), text);
        }
        for bad in ["", "Ctrl", "Ctrl + ?", "Ctrl + A + B", "Ctrl + é"] {
            assert_eq!(Shortcut::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn only_changes_are_saved() {
        let mut s = Shortcuts::default();
        assert_eq!(s.text(Action::Create).unwrap(), "Ctrl + Alt + N");
        s.set(Action::Find, Some(keys("Ctrl + Shift + F9")));
        s.set(Action::Hide, None);
        let saved = serde_json::to_string(&s).unwrap();
        assert_eq!(saved, r#"{"Find":"Ctrl + Shift + F9","Hide":""}"#);
        let back: Shortcuts = serde_json::from_str(&saved).unwrap();
        assert_eq!((back.text(Action::Find).as_deref(), back.get(Action::Hide)), (Some("Ctrl + Shift + F9"), None));
        s.set(Action::Find, Some(Action::Find.default_keys()));
        s.set(Action::Hide, Some(Action::Hide.default_keys()));
        assert!(s.is_default());
        // By hand, in the file.
        let odd: Shortcuts = serde_json::from_str(r#"{"Create":"N","Find":"what"}"#).unwrap();
        assert_eq!(odd.get(Action::Create), Some(Action::Create.default_keys()));
        assert_eq!(odd.get(Action::Find), Some(Action::Find.default_keys()));
    }

    #[test]
    fn keys_that_are_taken_are_refused() {
        let s = Shortcuts::default();
        let check = |a, t: &str| s.check(a, keys(t)).unwrap_or_default();
        assert!(check(Action::Create, "Ctrl + Alt + H").contains("Hide or show"));
        assert!(check(Action::Group, "Ctrl + Alt + N").contains("Create"));
        assert!(check(Action::Create, "Ctrl + N").starts_with("Hold two"));
        assert!(check(Action::Group, "Shift + B").starts_with("Hold Ctrl"));
        for fixed in ["Ctrl + Z", "Ctrl + A", "Alt + F4", "Ctrl + Left", "Ctrl + Shift + N"] {
            assert!(check(Action::Group, fixed).starts_with("Windows"), "{fixed}");
        }
        assert!(s.check(Action::Create, Shortcut { ctrl: true, alt: true, shift: false, key: 0xBA }).is_some());
        for (a, fine) in [(Action::Create, "Ctrl + Alt + N"), (Action::Hide, "Ctrl + Shift + Space"), (Action::Group, "Ctrl + B"), (Action::Group, "Alt + G")] {
            assert_eq!(check(a, fine), "", "{fine}");
        }
    }
}
