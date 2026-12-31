//! Shows the card that suggests a Space for loose items. It never takes the keyboard, and stays away while
//! something fills the screen.
use super::app::{self, with, App, CARD, TIMER_CARD};
use super::customize::dark_mode;
use super::paint;
use deskspace_core::raster::Canvas;
use deskspace_core::rules::Facts;
use deskspace_core::suggest::{self, Control, Idea, HEIGHT, WIDTH};
use std::collections::HashSet;
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Shell::{SHQueryUserNotificationState, QUNS_BUSY, QUNS_NOT_PRESENT, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN};
use windows::Win32::UI::WindowsAndMessaging::*;

/// How long a card stays that nobody asked for.
const STAYS: u32 = 25_000;

#[derive(Default)]
pub struct Ideas {
    /// The items that were there before, so only later ones are new. None until they were read once.
    pub seen: Option<HashSet<String>>,
    /// The user asked for ideas about all loose items.
    pub review: bool,
    next: Vec<Idea>,
    card: Option<Card>,
}

struct Card {
    hwnd: HWND,
    idea: Idea,
    hot: Option<Control>,
    scale: f64,
    dark: bool,
}

impl Card {
    fn redraw(&self) {
        let (w, h) = ((WIDTH * self.scale).round() as i32, (HEIGHT * self.scale).round() as i32);
        let mut px = vec![0; (w * h * 4) as usize];
        suggest::draw(&self.idea, self.hot, self.dark, &mut Canvas { px: &mut px, w, h, scale: self.scale }, &mut paint::Ink);
        _ = paint::show(self.hwnd, w, h, &px);
    }
}

fn is_busy() -> bool {
    let state = unsafe { SHQueryUserNotificationState() };
    state.is_ok_and(|s| [QUNS_BUSY, QUNS_NOT_PRESENT, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN].contains(&s))
}

impl App {
    /// Suggests Spaces for all loose items, because the user asked.
    pub fn review_items(&mut self) {
        self.ideas.review = true;
        self.read_facts();
    }

    pub fn turn_suggestions(&mut self, on: bool) {
        self.layout.suggest = on;
        // Only what comes from now on is new.
        self.ideas.seen = None;
        if on {
            self.rules_soon();
        } else {
            self.drop_ideas();
        }
        self.save();
    }

    pub fn drop_ideas(&mut self) {
        self.ideas.next.clear();
        self.close_card();
    }

    /// Looks for ideas about new items, or about all of them if the user asked.
    pub fn consider(&mut self, facts: &[Facts]) {
        let loose: Vec<_> = self.loose_files().into_iter().map(|f| f.0).collect();
        let review = std::mem::take(&mut self.ideas.review);
        let new: Vec<_> = match &self.ideas.seen {
            _ if review => loose,
            Some(seen) if self.layout.suggest => loose.into_iter().filter(|n| !seen.contains(n)).collect(),
            _ => Vec::new(),
        };
        self.ideas.seen.get_or_insert_default().extend(facts.iter().map(|f| f.name.clone()));
        let found = suggest::ideas(&self.layout, facts, &new);
        if review {
            self.drop_ideas();
            if found.is_empty() {
                self.tell("There is nothing to suggest. Ideas come from what is in your Spaces already, and from their names.");
            }
        }
        self.ideas.next.extend(found);
        self.show_idea(review);
    }

    /// Shows the next card, unless it would disturb.
    pub fn show_idea(&mut self, asked: bool) {
        if self.ideas.card.is_some() || self.ideas.next.is_empty() || !asked && is_busy() {
            return;
        }
        let mut idea = self.ideas.next.remove(0);
        // Some can be elsewhere by now.
        let loose = self.loose_files();
        idea.items.retain(|f| loose.iter().any(|l| l.0 == f.name));
        if idea.items.is_empty() || self.layout.space(&idea.space).is_none() {
            return self.show_idea(asked);
        }
        let Some(m) = self.monitors.first() else { return };
        let (work, scale) = (m.work, m.scale);
        let (w, h, gap) = ((WIDTH * scale).round() as i32, (HEIGHT * scale).round() as i32, (12.0 * scale) as i32);
        unsafe {
            let created = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, CARD, w!("Desk Space suggestion"), WS_POPUP,
                work.right() - w - gap, work.bottom() - h - gap, w, h, None, None, Some(app::instance()), None,
            );
            let Ok(hwnd) = created else { return };
            _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &DWMWCP_ROUND as *const _ as _, 4);
            let card = Card { hwnd, idea, hot: None, scale, dark: dark_mode() };
            card.redraw();
            self.ideas.card = Some(card);
            _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        if asked {
            self.stop_timer(TIMER_CARD);
        } else {
            self.start_timer(TIMER_CARD, STAYS);
        }
    }

    /// Nobody used the card.
    pub fn card_timed_out(&mut self) {
        self.stop_timer(TIMER_CARD);
        if self.ideas.card.as_ref().is_some_and(|c| c.hot.is_some()) {
            return self.start_timer(TIMER_CARD, STAYS);
        }
        self.close_card();
        self.show_idea(false);
    }

    fn close_card(&mut self) -> Option<Idea> {
        let card = self.ideas.card.take()?;
        app::destroy(card.hwnd);
        self.trim_later();
        Some(card.idea)
    }

    fn use_card(&mut self, control: Control) {
        let Some(idea) = self.close_card() else { return };
        let names: Vec<_> = idea.items.iter().map(|f| f.name.clone()).collect();
        match control {
            Control::Put => {
                let loose: Vec<_> = self.loose_files().into_iter().map(|l| l.0).filter(|n| names.contains(n)).collect();
                self.step(|a| {
                    if let Some(s) = a.layout.space_mut(&idea.space) {
                        s.items.extend(loose.iter().cloned());
                        a.layout.loose.retain(|l| !loose.contains(&l.name));
                    }
                });
                self.save();
                self.place_items();
            }
            Control::Leave => {
                self.layout.stays.extend(names);
                self.save();
            }
            Control::Rule => return self.open_rules(&idea.space, idea.conditions()),
            Control::Close => {}
        }
        self.show_idea(true);
    }
}

pub unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let point = |c: &Card| Control::hit((lp.0 as i16) as f64 / c.scale, ((lp.0 >> 16) as i16) as f64 / c.scale);
    match msg {
        WM_PAINT => paint::paint_window(hwnd),
        WM_ERASEBKGND => return LRESULT(1),
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE | WM_MOUSELEAVE => {
            if msg == WM_MOUSEMOVE {
                app::track_leave(hwnd);
            }
            with(|a| {
                if let Some(c) = &mut a.ideas.card {
                    let hot = if msg == WM_MOUSEMOVE { point(c) } else { None };
                    if std::mem::replace(&mut c.hot, hot) != hot {
                        c.redraw();
                    }
                }
            });
        }
        WM_LBUTTONUP => _ = with(|a| {
            if let Some(control) = a.ideas.card.as_ref().and_then(point) {
                a.use_card(control);
            }
        }),
        WM_NCDESTROY => {
            paint::forget(hwnd);
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}
