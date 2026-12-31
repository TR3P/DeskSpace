//! Puts items into Spaces for the rules that the user turned on, and shows the window for those rules.
use super::access;
use super::app::{self, post, with, App, RULES, WM_CLOSE_RULES, WM_FACTS};
use super::customize::tab_step;
use super::theme::{color_boxes, dark_mode};
use super::textbox::TextBox;
use super::{from_wide, games, log, paint, wide};
use deskspace_core::access::Node;
use deskspace_core::theme::{self, Theme};
use deskspace_core::raster::Canvas;
use deskspace_core::rect::Rect;
use deskspace_core::rulebook::{Book, Control, HEIGHT, MATCHES, RANKS, TITLE, WIDTH};
use deskspace_core::rules::{self, Condition, Facts, Field, Games, Kind, Needs};
use std::os::windows::fs::MetadataExt;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::core::{w, Interface, Result, GUID, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, STGM_READ};
use windows::Win32::UI::Controls::{EM_SETCUEBANNER, WM_MOUSELEAVE};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// How long after a change the rules look at it. A new file often gets its name only then.
const SETTLE: Duration = Duration::from_millis(1500);
/// How many files of a folder are looked at.
const MOST_FILES: usize = 2000;

/// The rules as they work.
#[derive(Default)]
pub struct Watch {
    due: Option<Instant>,
    /// Items of the desktop may have changed, and not only the time.
    changed: bool,
    /// The last look that was started. Results of an earlier one are not used.
    asked: usize,
    reading: bool,
}

pub struct RuleWindow {
    pub hwnd: HWND,
    book: Book,
    /// The box of each condition that has one.
    edits: Vec<Option<TextBox>>,
    scale: f64,
    facts: Option<Vec<Facts>>,
    pressed: Option<Control>,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_secs())
}

/// Reads what the rules need to know about items, on a thread of its own.
fn read(controller: HWND, asked: usize, items: Vec<(String, String)>, folders: Vec<String>, needs: Needs) {
    let controller = controller.0 as isize;
    std::thread::spawn(move || unsafe {
        _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let games = if needs.game { games::read() } else { Games::default() };
        let mut facts: Vec<_> = items.into_iter().filter_map(|(name, label)| about(name, label, &games, needs)).collect();
        for folder in folders {
            let Ok(files) = std::fs::read_dir(&folder) else { continue };
            let names = files.take(MOST_FILES).flatten().filter_map(|f| f.path().into_os_string().into_string().ok());
            facts.extend(names.filter_map(|n| {
                let label = n.rsplit('\\').next().unwrap_or(&n).to_string();
                about(n, label, &games, needs)
            }));
        }
        let facts = Box::into_raw(Box::new(facts));
        if PostMessageW(Some(HWND(controller as _)), WM_FACTS, WPARAM(asked), LPARAM(facts as isize)).is_err() {
            drop(Box::from_raw(facts));
        }
        CoUninitialize();
    });
}

/// None for a file that is hidden, gone or still being written.
unsafe fn about(name: String, label: String, games: &Games, needs: Needs) -> Option<Facts> {
    let info = std::fs::metadata(&name).ok()?;
    if info.file_attributes() & 6 != 0 || rules::is_passing(&name) {
        return None;
    }
    let lower = name.to_lowercase();
    let mut app = None;
    let target = if !needs.target {
        String::new()
    } else if lower.ends_with(".lnk") {
        let (path, arguments) = opened_by(&name).unwrap_or_default();
        app = Some(path.clone()).filter(|p| !p.is_empty());
        format!("{path} {arguments}").trim().to_string()
    } else if lower.ends_with(".url") {
        std::fs::read(&name).map(|b| address(&b)).unwrap_or_default()
    } else {
        String::new()
    };
    let kind = rules::kind(&name, info.is_dir(), &target);
    if kind == Kind::App {
        app = Some(name.clone());
    }
    let maker = app.filter(|a| needs.maker && a.to_lowercase().ends_with(".exe")).map(|a| maker(&a)).unwrap_or_default();
    let game = needs.game && games.has(&name, &target);
    let time = |t: std::io::Result<SystemTime>| t.ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |t| t.as_secs());
    Some(Facts { kind, target, maker, game, changed: time(info.modified()), created: time(info.created()), name, label })
}

/// What a shortcut opens, and with what. It isn't followed, so nothing is searched for.
pub unsafe fn opened_by(shortcut: &str) -> Result<(String, String)> {
    let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
    let path = wide(shortcut);
    link.cast::<IPersistFile>()?.Load(PCWSTR(path.as_ptr()), STGM_READ)?;
    let (mut target, mut arguments) = ([0; 1024], [0; 1024]);
    link.GetPath(&mut target, std::ptr::null_mut(), 0)?;
    link.GetArguments(&mut arguments)?;
    Ok((from_wide(&target), from_wide(&arguments)))
}

/// The address in a file for a web link.
fn address(file: &[u8]) -> String {
    let text = String::from_utf8_lossy(file);
    let line = text.lines().find_map(|l| l.trim().strip_prefix("URL="));
    line.unwrap_or_default().trim().to_string()
}

/// The company and the product that an app names.
unsafe fn maker(app: &str) -> String {
    const COMPANY: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xD5CDD502_2E9C_101B_9397_08002B2CF9AE), pid: 15 };
    const PRODUCT: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x0CEF7D53_FA64_11D1_A203_0000F81FEDEE), pid: 7 };
    let path = wide(app);
    let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem2>(PCWSTR(path.as_ptr()), None) else { return String::new() };
    let text = |key: &PROPERTYKEY| {
        let text = item.GetString(key).ok()?;
        let out = text.to_string().ok();
        CoTaskMemFree(Some(text.0 as _));
        out
    };
    [text(&COMPANY), text(&PRODUCT)].into_iter().flatten().collect::<Vec<_>>().join(", ")
}

impl RuleWindow {
    fn px(&self, v: f64) -> i32 {
        (v * self.scale).round() as i32
    }

    fn redraw(&self) {
        let (w, h) = (self.px(WIDTH), self.px(HEIGHT));
        let mut px = vec![0; (w * h * 4) as usize];
        self.book.draw(&mut Canvas { px: &mut px, w, h, scale: self.scale }, &mut paint::Ink);
        _ = paint::show(self.hwnd, w, h, &px);
    }

    fn hit(&self, (x, y): (i32, i32)) -> Option<Control> {
        self.book.hit(x as f64 / self.scale, y as f64 / self.scale)
    }

    /// Puts a box where each text goes.
    fn place_boxes(&mut self) {
        for e in self.edits.drain(..).flatten() {
            app::destroy(e.hwnd);
        }
        for (i, c) in self.book.rules.conditions.iter().enumerate() {
            let edit = self.book.text_area(i).and_then(|a| {
                let r = Rect::new(self.px(a.x), self.px(a.y), self.px(a.w), self.px(a.h));
                let edit = TextBox::new(self.hwnd, &format!("Condition {}, text", i + 1), &c.value, r, 14.0, self.scale, 0)?;
                let hint = wide(c.field.hint());
                unsafe { SendMessageW(edit.hwnd, EM_SETCUEBANNER, Some(WPARAM(1)), Some(LPARAM(hint.as_ptr() as isize))) };
                Some(edit)
            });
            self.edits.push(edit);
        }
    }

    /// Gives the keyboard to what the focus is on.
    fn follow_focus(&self) {
        let edit = match self.book.focus {
            Some(Control::Value(i)) => self.edits.get(i).and_then(|e| e.as_ref()).map(|e| e.hwnd),
            _ => None,
        };
        unsafe { _ = SetFocus(Some(edit.unwrap_or(self.hwnd))) };
    }

    fn box_with(&self, hwnd: isize) -> Option<usize> {
        self.edits.iter().position(|e| e.as_ref().is_some_and(|e| e.hwnd.0 as isize == hwnd))
    }
}

impl App {
    /// What a screen reader learns about the window, and its scale.
    pub fn rule_parts(&self, hwnd: HWND) -> Option<(f64, Vec<Node>)> {
        self.rules.as_ref().filter(|w| w.hwnd == hwnd).map(|w| (w.scale, w.book.nodes()))
    }

    pub fn focus_rule(&mut self, hwnd: HWND, id: i32) {
        if let Some(w) = self.rules.as_mut().filter(|w| w.hwnd == hwnd) {
            let all = w.book.controls();
            w.book.focus = all.into_iter().find(|c| deskspace_core::access::id(&format!("{c:?}")) == id);
            w.redraw();
        }
    }

    /// Something changed that rules can be about.
    pub fn rules_soon(&mut self) {
        if self.layout.spaces.iter().any(|s| s.rules.as_ref().is_some_and(|r| r.on)) {
            self.watch.due = Some(Instant::now() + SETTLE);
            self.watch.changed = true;
        }
    }

    /// Looks for items that rules take, when it is time to.
    pub fn check_rules(&mut self) {
        if !self.shows_items() {
            return;
        }
        if self.ticks % 120 == 0 && self.layout.spaces.iter().filter_map(|s| s.rules.as_ref()).any(|r| r.on && r.need_time()) {
            self.watch.due.get_or_insert(Instant::now());
        }
        let due = self.watch.due.is_some_and(|t| t <= Instant::now());
        if due && !self.watch.reading && !self.is_naming() {
            self.watch.due = None;
            self.read_facts();
        }
    }

    pub fn read_facts(&mut self) {
        let mut folders: Vec<String> = Vec::new();
        let draft = self.rules.as_ref().map(|w| &w.book.rules);
        for f in self.layout.spaces.iter().filter_map(|s| s.rules.as_ref()).filter(|r| r.on).chain(draft).flat_map(|r| &r.folders) {
            if !folders.iter().any(|k| k.eq_ignore_ascii_case(f)) {
                folders.push(f.clone());
            }
        }
        let on = || self.layout.spaces.iter().filter_map(|s| s.rules.as_ref()).filter(|r| r.on);
        // The window shows what any change to its rules would do, so it needs everything.
        let needs = if draft.is_some() { Needs::ALL } else { Needs::of(on()) };
        let all = draft.is_some() || self.watch.changed || on().any(|r| r.need_date());
        let items = if all { self.loose_files() } else { Vec::new() };
        self.watch.asked += 1;
        self.watch.reading = true;
        self.watch.changed = false;
        read(self.controller, self.watch.asked, items, folders, needs);
    }

    pub fn facts_read(&mut self, asked: usize, facts: Vec<Facts>) {
        if asked != self.watch.asked {
            return;
        }
        self.watch.reading = false;
        if !self.shows_items() {
            return;
        }
        if self.items.is_carrying() || self.is_naming() {
            // Later, so nothing moves away under the pointer.
            self.rules_soon();
        } else {
            self.use_rules(&facts);
        }
        if let Some(w) = &mut self.rules {
            w.facts = Some(facts);
            self.read_book();
        }
    }

    fn use_rules(&mut self, facts: &[Facts]) {
        let desktops = self.desktop_folders().to_vec();
        let assigned = rules::assign(&self.layout, facts, &desktops, now());
        let dropped = self.drop_brought();
        if assigned.is_empty() && !dropped {
            return;
        }
        self.layout.follow_rules(&assigned, &desktops);
        self.save();
        self.read_items();
        self.place_items();
    }

    /// Takes out files that rules brought in and that are gone by now. Returns whether there were any.
    fn drop_brought(&mut self) -> bool {
        let brought = self.layout.spaces.iter().filter_map(|s| s.rules.as_ref()).filter(|r| r.on).flat_map(|r| &r.brought);
        let gone: Vec<_> = brought.filter(|n| self.is_missing(n)).cloned().collect();
        if gone.is_empty() {
            return false;
        }
        self.layout.take_out(|i| gone.iter().any(|g| g == i));
        for r in self.layout.spaces.iter_mut().filter_map(|s| s.rules.as_mut()) {
            r.brought.retain(|n| !gone.contains(n));
        }
        true
    }

    /// Opens the window for the rules of a Space.
    pub fn open_rules(&mut self, id: &str) {
        self.close_rules();
        self.end_rename(true);
        self.close_customize();
        let Some(space) = self.layout.space(id) else { return };
        let dark = dark_mode();
        let book = Book::new(id.into(), space.name.clone(), space.rules.clone(), dark);
        let Some(m) = self.monitor_at(app::cursor()).or(self.monitors.first()) else { return };
        let work = m.work;
        let scale = (m.scale * theme::now().windows_text).min(work.h as f64 / HEIGHT).min(work.w as f64 / WIDTH);
        let (w, h) = ((WIDTH * scale).round() as i32, (HEIGHT * scale).round() as i32);
        unsafe {
            let created = CreateWindowExW(
                WS_EX_APPWINDOW, RULES, w!("Desk Space Rules"), WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN,
                work.x + (work.w - w) / 2, work.y + (work.h - h) / 2, w, h, None, None, Some(app::instance()), None,
            );
            let Ok(hwnd) = created else { return };
            _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &DWMWCP_ROUND as *const _ as _, 4);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, dark as isize);
            for size in [ICON_BIG, ICON_SMALL] {
                SendMessageW(hwnd, WM_SETICON, Some(WPARAM(size as usize)), Some(LPARAM(paint::app_icon().0 as isize)));
            }
            let mut window = RuleWindow { hwnd, book, edits: Vec::new(), scale, facts: None, pressed: None };
            window.place_boxes();
            window.redraw();
            self.rules = Some(window);
            _ = ShowWindow(hwnd, SW_SHOW);
            _ = SetForegroundWindow(hwnd);
        }
        self.read_facts();
    }

    /// Takes over another theme.
    pub fn color_rules(&mut self) {
        if let Some(w) = &mut self.rules {
            w.book.dark = dark_mode();
            w.redraw();
            color_boxes(w.hwnd, w.book.dark);
        }
    }

    pub fn close_rules(&mut self) {
        if let Some(w) = self.rules.take() {
            app::destroy(w.hwnd);
            self.trim_later();
        }
    }

    /// Finds out again what the rules in the window would take.
    fn read_book(&mut self) {
        let desktops = self.desktop_folders().to_vec();
        let Some(w) = &mut self.rules else { return };
        if let Some(facts) = &w.facts {
            w.book.read(&self.layout, facts, &desktops, now());
        }
        w.redraw();
    }

    fn save_rules(&mut self) {
        let Some(mut w) = self.rules.take() else { return };
        app::destroy(w.hwnd);
        let desktops = self.desktop_folders().to_vec();
        w.book.rules.conditions.iter_mut().for_each(|c| c.value = c.value.trim().into());
        let (book, facts) = (w.book, w.facts);
        self.step(|a| {
            let Some(s) = a.layout.space_mut(&book.id) else { return };
            let used = !book.rules.conditions.is_empty() || !book.rules.folders.is_empty();
            s.rules = used.then_some(book.rules);
            a.layout.stays.retain(|n| !book.freed.contains(n));
            let assigned = rules::assign(&a.layout, facts.as_deref().unwrap_or_default(), &desktops, now());
            a.layout.follow_rules(&assigned, &desktops);
        });
        self.save();
        self.read_items();
        self.place_items();
        // The ones that could not be read yet.
        self.rules_soon();
        self.trim_later();
    }

    /// Changes something in the window that doesn't need a menu.
    fn use_rule_control(&mut self, control: Control) {
        let Some(w) = &mut self.rules else { return };
        let r = &mut w.book.rules;
        match control {
            Control::Close | Control::Cancel => return self.close_rules(),
            Control::Save => return self.save_rules(),
            Control::On => r.on = !r.on,
            Control::Desktop => r.skip_desktop = !r.skip_desktop,
            Control::Add => w.book.add(),
            Control::Remove(i) if i < r.conditions.len() => _ = r.conditions.remove(i),
            Control::RemoveFolder(i) if i < r.folders.len() => _ = r.folders.remove(i),
            Control::Item(n) => _ = w.book.turn_item(n),
            _ => return,
        }
        if matches!(control, Control::Add | Control::Remove(_)) {
            w.place_boxes();
            if control == Control::Add {
                w.book.focus = Some(Control::Value(w.book.rules.conditions.len() - 1));
            }
            w.follow_focus();
        }
        self.read_book();
    }

    /// Takes over what was chosen in a menu.
    fn set_rule(&mut self, control: Control, choice: usize) {
        let Some(w) = &mut self.rules else { return };
        let r = &mut w.book.rules;
        match control {
            Control::Match => r.any = MATCHES[choice].0,
            Control::Rank => r.rank = RANKS[choice].0,
            Control::Field(i) => {
                if let Some(c) = r.conditions.get_mut(i).filter(|c| c.field != Field::ALL[choice]) {
                    let not = c.not;
                    *c = Condition { not, ..Condition::new(Field::ALL[choice]) };
                    w.place_boxes();
                    w.book.focus = Some(Control::Value(i));
                    w.follow_focus();
                }
            }
            Control::Not(i) => {
                if let Some(c) = r.conditions.get_mut(i) {
                    c.not = choice == 1;
                }
            }
            Control::Value(i) => {
                if let Some(c) = r.conditions.get_mut(i) {
                    c.value = c.field.choices().get(choice).map_or("", |c| c.0).into();
                }
            }
            _ => {}
        }
        self.read_book();
    }

    fn rule_typed(&mut self, edit: isize) {
        let Some(w) = &mut self.rules else { return };
        let Some(i) = w.box_with(edit) else { return };
        if let (Some(e), Some(c)) = (&w.edits[i], w.book.rules.conditions.get_mut(i)) {
            c.value = e.text();
        }
        self.read_book();
    }

    fn step_rules(&mut self, by: isize) {
        if let Some(w) = &mut self.rules {
            w.book.step_focus(by);
            w.follow_focus();
            w.redraw();
        }
    }
}

/// The choices of a control, and which one is chosen.
fn choices(w: &RuleWindow, control: Control) -> Option<(Vec<&'static str>, Option<usize>)> {
    let r = &w.book.rules;
    let condition = |i: usize| r.conditions.get(i);
    Some(match control {
        Control::Match => (MATCHES.iter().map(|m| m.1).collect(), MATCHES.iter().position(|m| m.0 == r.any)),
        Control::Rank => (RANKS.iter().map(|m| m.1).collect(), RANKS.iter().position(|m| m.0 == r.rank.signum())),
        Control::Field(i) => (Field::ALL.iter().map(|f| f.title()).collect(), Field::ALL.iter().position(|f| *f == condition(i).map_or(Field::Kind, |c| c.field))),
        Control::Not(i) => (condition(i)?.field.words().to_vec(), Some(condition(i)?.not as usize)),
        Control::Value(i) => {
            let c = condition(i).filter(|c| !c.field.is_text())?;
            (c.field.choices().iter().map(|c| c.1).collect(), c.field.choices().iter().position(|o| o.0 == c.value))
        }
        _ => return None,
    })
}

/// Uses a control. The app must not be borrowed, because messages keep arriving while a menu or the window
/// to pick a folder is open.
unsafe fn act(hwnd: HWND, control: Control) {
    if control == Control::AddFolder {
        if let Some(folder) = pick_folder(hwnd, w!("Take files from this folder")) {
            with(|a| {
                if let Some(w) = &mut a.rules {
                    w.book.add_folder(folder);
                    w.redraw();
                    a.read_facts();
                }
            });
        }
        return;
    }
    let menu = with(|a| {
        let w = a.rules.as_ref()?;
        let area = w.book.area(control);
        Some((choices(w, control)?, POINT { x: w.px(area.x), y: w.px(area.bottom() + 2.0) }))
    });
    let Some(((names, chosen), mut at)) = menu.flatten() else {
        with(|a| a.use_rule_control(control));
        return;
    };
    let Ok(menu) = CreatePopupMenu() else { return };
    for (i, name) in names.iter().enumerate() {
        let name = wide(name);
        _ = AppendMenuW(menu, MF_STRING, i + 1, PCWSTR(name.as_ptr()));
        if chosen == Some(i) {
            _ = CheckMenuRadioItem(menu, i as u32, i as u32, i as u32, MF_BYPOSITION.0);
        }
    }
    _ = ClientToScreen(hwnd, &mut at);
    let cmd = TrackPopupMenu(menu, TPM_RETURNCMD, at.x, at.y, None, hwnd, None);
    _ = DestroyMenu(menu);
    if cmd.0 > 0 {
        with(|a| a.set_rule(control, cmd.0 as usize - 1));
    }
}

pub unsafe fn pick_folder(owner: HWND, title: PCWSTR) -> Option<String> {
    let pick = || -> Result<String> {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        dialog.SetOptions(FOS_FORCEFILESYSTEM | FOS_PICKFOLDERS | FOS_PATHMUSTEXIST | FOS_NOCHANGEDIR | FOS_DONTADDTORECENT)?;
        dialog.SetTitle(title)?;
        dialog.Show(Some(owner))?;
        let path = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let out = String::from_utf16_lossy(path.as_wide());
        CoTaskMemFree(Some(path.0 as _));
        Ok(out)
    };
    match pick() {
        Ok(path) => Some(path),
        Err(e) if e.code() == ERROR_CANCELLED.to_hresult() => None,
        Err(e) => {
            log::add(&format!("Picking a folder: {e}"));
            None
        }
    }
}

/// Handles the keys in a text box that aren't for the text.
pub fn rule_key(msg: &MSG) -> bool {
    let key = VIRTUAL_KEY(msg.wParam.0 as u16);
    if !matches!(key, VK_RETURN | VK_ESCAPE | VK_TAB) {
        return false;
    }
    with(|a| {
        let Some(w) = &mut a.rules else { return false };
        let Some(i) = w.box_with(msg.hwnd.0 as isize) else { return false };
        w.book.focus = Some(Control::Value(i));
        match key {
            VK_ESCAPE => a.close_rules(),
            VK_RETURN => a.save_rules(),
            _ => a.step_rules(tab_step()),
        }
        true
    })
    .unwrap_or(false)
}

pub unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let point = (lp.0 as i16 as i32, (lp.0 >> 16) as i16 as i32);
    match msg {
        WM_PAINT => paint::paint_window(hwnd),
        WM_ERASEBKGND => return LRESULT(1),
        WM_GETOBJECT => return access::answer(hwnd, wp, lp).unwrap_or_else(|| DefWindowProcW(hwnd, msg, wp, lp)),
        WM_NCHITTEST => {
            // The top moves the window.
            let mut p = POINT { x: point.0, y: point.1 };
            _ = ScreenToClient(hwnd, &mut p);
            let title = with(|a| {
                let w = a.rules.as_ref()?;
                Some((p.y as f64) < TITLE * w.scale && w.hit((p.x, p.y)).is_none())
            });
            return LRESULT(if title.flatten() == Some(true) { HTCAPTION } else { HTCLIENT } as isize);
        }
        WM_MOUSEMOVE => {
            app::track_leave(hwnd);
            set_hot(|w| w.hit(point));
        }
        WM_MOUSELEAVE => set_hot(|_| None),
        WM_LBUTTONDOWN => {
            SetCapture(hwnd);
            with(|a| {
                if let Some(w) = &mut a.rules {
                    w.pressed = w.hit(point);
                    w.book.focus = None;
                    w.follow_focus();
                    w.redraw();
                }
            });
        }
        WM_LBUTTONUP => {
            _ = ReleaseCapture();
            let used = with(|a| {
                let w = a.rules.as_mut()?;
                let over = w.hit(point);
                w.pressed.take().filter(|p| Some(*p) == over)
            });
            if let Some(control) = used.flatten() {
                act(hwnd, control);
            }
        }
        WM_MOUSEWHEEL => {
            let by = (wp.0 >> 16) as i16 as isize;
            with(|a| {
                if let Some(w) = &mut a.rules {
                    w.book.scroll(-by.signum() * 3);
                    w.redraw();
                }
            });
        }
        WM_KEYDOWN => match VIRTUAL_KEY(wp.0 as u16) {
            VK_ESCAPE => _ = with(App::close_rules),
            VK_TAB => _ = with(|a| a.step_rules(tab_step())),
            VK_LEFT | VK_UP => _ = with(|a| a.step_rules(-1)),
            VK_RIGHT | VK_DOWN => _ = with(|a| a.step_rules(1)),
            VK_SPACE | VK_RETURN => {
                if let Some(control) = with(|a| a.rules.as_ref().and_then(|w| w.book.focus)).flatten() {
                    act(hwnd, control);
                }
            }
            _ => {}
        },
        WM_COMMAND if (wp.0 >> 16) as u32 == EN_CHANGE => _ = with(|a| a.rule_typed(lp.0)),
        WM_CTLCOLOREDIT => {
            // Asked while the text box paints, which can be while the app is in use.
            let t = Theme::of(GetWindowLongPtrW(hwnd, GWLP_USERDATA) != 0);
            let dc = HDC(wp.0 as _);
            SetTextColor(dc, app::colorref(t.text));
            SetBkColor(dc, app::colorref(t.control));
            SetDCBrushColor(dc, app::colorref(t.control));
            return LRESULT(GetStockObject(DC_BRUSH).0 as isize);
        }
        WM_DPICHANGED => {
            let r = *(lp.0 as *const RECT);
            with(|a| {
                let work = a.monitor_at(((r.left + r.right) / 2, (r.top + r.bottom) / 2)).map(|m| m.work);
                let Some(w) = &mut a.rules else { return };
                let scale = (wp.0 & 0xffff) as f64 / 96.0 * theme::now().windows_text;
                w.scale = work.map_or(scale, |work| scale.min(work.h as f64 / HEIGHT).min(work.w as f64 / WIDTH));
                w.place_boxes();
                w.redraw();
                _ = SetWindowPos(hwnd, None, r.left, r.top, w.px(WIDTH), w.px(HEIGHT), SWP_NOZORDER | SWP_NOACTIVATE);
            });
        }
        // Posted, because this one can arrive while the app is in use.
        WM_CLOSE => post(WM_CLOSE_RULES, hwnd),
        WM_NCDESTROY => {
            paint::forget(hwnd);
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}

fn set_hot(find: impl Fn(&RuleWindow) -> Option<Control>) {
    with(|a| {
        if let Some(w) = &mut a.rules {
            let hot = find(w);
            if std::mem::replace(&mut w.book.hot, hot) != hot {
                w.redraw();
            }
        }
    });
}
