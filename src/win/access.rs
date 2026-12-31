//! Tells screen readers what is in our windows, through UI Automation. Windows only loads that, and this
//! only does something, once a screen reader or another tool asks.
// The names of Windows, and the types of functions that are looked up by name.
#![allow(non_upper_case_globals, clippy::missing_transmute_annotations)]
use super::app::{self, with, App, CONTROLLER, WM_ACCESS};
use deskspace_core::access::{Kind, Node};
use deskspace_core::layout::Area;
use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use windows::core::{implement, w, Error, Interface, IUnknown, BOOL, BSTR, HRESULT, PCSTR, PCWSTR, Result, s};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER, SAFEARRAY};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::Ole::{SafeArrayCreateVector, SafeArrayPutElement};
use windows::Win32::System::Variant::{VARIANT, VT_I4};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;
use windows::Win32::UI::WindowsAndMessaging::*;

/// What a screen reader can do with something on the desktop, or in the search.
pub const OPEN: usize = 0;
pub const SELECT: usize = 1;
pub const ADD: usize = 2;
pub const REMOVE: usize = 3;
pub const FOCUS: usize = 4;

struct Api {
    answer: unsafe extern "system" fn(HWND, WPARAM, LPARAM, *mut c_void) -> LRESULT,
    host: unsafe extern "system" fn(HWND, *mut *mut c_void) -> HRESULT,
    raise: unsafe extern "system" fn(*mut c_void, UIA_EVENT_ID) -> HRESULT,
    changed: unsafe extern "system" fn(*mut c_void, UIA_PROPERTY_ID, VARIANT, VARIANT) -> HRESULT,
    /// Not in the first versions of Windows 10.
    say: Option<unsafe extern "system" fn(*mut c_void, NotificationKind, NotificationProcessing, *mut c_void, *mut c_void) -> HRESULT>,
}

fn api() -> Option<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    API.get_or_init(|| unsafe {
        let library = LoadLibraryW(w!("uiautomationcore.dll")).ok()?;
        let find = |name: PCSTR| GetProcAddress(library, name);
        Some(Api {
            answer: std::mem::transmute(find(s!("UiaReturnRawElementProvider"))?),
            host: std::mem::transmute(find(s!("UiaHostProviderFromHwnd"))?),
            raise: std::mem::transmute(find(s!("UiaRaiseAutomationEvent"))?),
            changed: std::mem::transmute(find(s!("UiaRaiseAutomationPropertyChangedEvent"))?),
            say: std::mem::transmute(find(s!("UiaRaiseNotificationEvent"))),
        })
    })
    .as_ref()
}

struct Seen {
    hwnd: isize,
    at: Instant,
    nodes: Vec<Node>,
}

thread_local! {
    /// A screen reader or a similar tool asked about one of our windows.
    static ASKED: Cell<bool> = const { Cell::new(false) };
    /// What was in the window that was asked about last. The areas are on the screen, in pixels.
    static SEEN: RefCell<Option<Seen>> = const { RefCell::new(None) };
    /// Where the keyboard was when it was told last.
    static TOLD: RefCell<Option<(isize, Node)>> = const { RefCell::new(None) };
    static SAID: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Answers WM_GETOBJECT. None for what Windows answers better itself.
pub unsafe fn answer(hwnd: HWND, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    if lp.0 as i32 != UiaRootObjectId {
        return None;
    }
    let api = api()?;
    ASKED.set(true);
    let root: IRawElementProviderSimple = Root { hwnd }.into();
    Some((api.answer)(hwnd, wp, lp, root.as_raw()))
}

/// A window is gone.
pub fn forget(hwnd: HWND) {
    if ASKED.get() {
        if let Some(api) = api() {
            unsafe { (api.answer)(hwnd, WPARAM(0), LPARAM(0), std::ptr::null_mut()) };
        }
    }
}

/// Gives a box to type in a name.
pub fn name_box(edit: HWND, name: &str) {
    let name = super::wide(name);
    unsafe {
        let named = CoCreateInstance::<_, IAccPropServices>(&CAccPropServices, None, CLSCTX_INPROC_SERVER);
        _ = named.and_then(|s| s.SetHwndPropStr(edit, OBJID_CLIENT.0 as u32, CHILDID_SELF, PROPID_ACC_NAME, PCWSTR(name.as_ptr())));
    }
}

fn is_class(hwnd: HWND, class: PCWSTR) -> bool {
    let mut name = [0; 32];
    let len = unsafe { GetClassNameW(hwnd, &mut name) } as usize;
    name[..len] == *unsafe { class.as_wide() }
}

/// Whether it is a window for one item or Space. What is in it belongs to the desktop as a whole.
fn is_piece(hwnd: HWND) -> bool {
    is_class(hwnd, app::ITEM) || is_class(hwnd, app::GRIP)
}

fn desktop() -> Option<HWND> {
    with(|a| a.items.floor_window()).flatten()
}

/// Looks at a window. Uses what it was before while the app is in use.
fn look(hwnd: HWND, fresh: bool) -> Vec<Node> {
    let known = |old: bool| SEEN.with(|s| s.borrow().as_ref().filter(|s| s.hwnd == hwnd.0 as isize && (old || s.at.elapsed() < Duration::from_millis(150))).map(|s| s.nodes.clone()));
    if let Some(nodes) = known(false).filter(|_| !fresh) {
        return nodes;
    }
    let Some(nodes) = with(|a| a.nodes_of(hwnd)) else { return known(true).unwrap_or_default() };
    let nodes = nodes.unwrap_or_default();
    SEEN.set(Some(Seen { hwnd: hwnd.0 as isize, at: Instant::now(), nodes: nodes.clone() }));
    nodes
}

/// Tells where the keyboard is now, and what changed there. For after a key, a click or a command.
pub fn tell() {
    if !ASKED.get() {
        return;
    }
    let Some(api) = api() else { return };
    let focus = unsafe { GetFocus() };
    if let Some((finder, text)) = with(|a| a.finder_says(focus)).flatten() {
        if let Some(say) = api.say.filter(|_| SAID.replace(text.clone()) != text) {
            let from: IRawElementProviderSimple = Root { hwnd: finder }.into();
            let (text, about) = (BSTR::from(text), BSTR::from("found"));
            unsafe {
                // It takes over neither of them.
                let raw = |b: &BSTR| std::mem::transmute_copy::<BSTR, *mut c_void>(b);
                _ = say(from.as_raw(), NotificationKind_Other, NotificationProcessing_MostRecent, raw(&text), raw(&about));
            }
        }
        return;
    }
    SAID.take();
    let Some(node) = look(focus, true).into_iter().find(|n| n.focused) else {
        TOLD.take();
        return;
    };
    let old = TOLD.replace(Some((focus.0 as isize, node.clone())));
    let part: IRawElementProviderSimple = Part { hwnd: focus, id: node.id }.into();
    unsafe {
        match old.filter(|o| o.0 == focus.0 as isize && o.1.id == node.id) {
            None => _ = (api.raise)(part.as_raw(), UIA_AutomationFocusChangedEventId),
            Some((_, old)) => {
                let change = |id, from: VARIANT, to: VARIANT| _ = (api.changed)(part.as_raw(), id, from, to);
                if old.name != node.name {
                    change(UIA_NamePropertyId, old.name.as_str().into(), node.name.as_str().into());
                }
                if old.value != node.value {
                    let text = |v: &Option<String>| v.as_deref().unwrap_or_default().into();
                    change(UIA_ValueValuePropertyId, text(&old.value), text(&node.value));
                }
                if old.on != node.on && node.kind == Kind::Tick {
                    change(UIA_ToggleToggleStatePropertyId, (old.on as i32).into(), (node.on as i32).into());
                } else if node.on && !old.on {
                    _ = (api.raise)(part.as_raw(), UIA_SelectionItem_ElementSelectedEventId);
                }
            }
        }
    }
}

/// There is none.
fn nothing<T>() -> Result<T> {
    Err(Error::empty())
}

fn gone() -> Error {
    HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32).into()
}

fn on_screen(a: Area) -> UiaRect {
    UiaRect { left: a.x, top: a.y, width: a.w, height: a.h }
}

/// A whole window.
#[implement(IRawElementProviderSimple, IRawElementProviderFragment, IRawElementProviderFragmentRoot)]
struct Root {
    hwnd: HWND,
}

/// Something in a window.
#[implement(IRawElementProviderSimple, IRawElementProviderFragment, IInvokeProvider, IToggleProvider, IValueProvider, ISelectionItemProvider)]
struct Part {
    hwnd: HWND,
    id: i32,
}

const OPTIONS: ProviderOptions = ProviderOptions(ProviderOptions_ServerSideProvider.0 | ProviderOptions_UseComThreading.0);

impl IRawElementProviderSimple_Impl for Root_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        Ok(OPTIONS)
    }

    fn GetPatternProvider(&self, _: UIA_PATTERN_ID) -> Result<IUnknown> {
        nothing()
    }

    fn GetPropertyValue(&self, id: UIA_PROPERTY_ID) -> Result<VARIANT> {
        let floor = is_class(self.hwnd, app::FLOOR);
        Ok(match id {
            UIA_ControlTypePropertyId if floor => UIA_ListControlTypeId.0.into(),
            UIA_ControlTypePropertyId => UIA_PaneControlTypeId.0.into(),
            UIA_NamePropertyId if floor => "Desktop".into(),
            UIA_IsKeyboardFocusablePropertyId if floor => true.into(),
            UIA_IsControlElementPropertyId | UIA_IsContentElementPropertyId if is_piece(self.hwnd) => false.into(),
            // Windows knows the rest, such as its title.
            _ => VARIANT::default(),
        })
    }

    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        let mut out = std::ptr::null_mut();
        unsafe {
            (api().ok_or_else(gone)?.host)(self.hwnd, &mut out).ok()?;
            if out.is_null() { nothing() } else { Ok(IRawElementProviderSimple::from_raw(out)) }
        }
    }
}

impl IRawElementProviderFragment_Impl for Root_Impl {
    fn Navigate(&self, to: NavigateDirection) -> Result<IRawElementProviderFragment> {
        if is_piece(self.hwnd) {
            return nothing();
        }
        go(self.hwnd, 0, to)
    }

    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        // Windows gives it one.
        Ok(std::ptr::null_mut())
    }

    fn BoundingRectangle(&self) -> Result<UiaRect> {
        let mut r = RECT::default();
        unsafe { GetWindowRect(self.hwnd, &mut r)? };
        Ok(UiaRect { left: r.left as f64, top: r.top as f64, width: (r.right - r.left) as f64, height: (r.bottom - r.top) as f64 })
    }

    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        Ok(std::ptr::null_mut())
    }

    fn SetFocus(&self) -> Result<()> {
        Ok(())
    }

    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        Ok(Root { hwnd: self.hwnd }.into())
    }
}

impl IRawElementProviderFragmentRoot_Impl for Root_Impl {
    fn ElementProviderFromPoint(&self, x: f64, y: f64) -> Result<IRawElementProviderFragment> {
        let hwnd = if is_piece(self.hwnd) { desktop().ok_or_else(gone)? } else { self.hwnd };
        // The last one is in front, and a Space is behind what is in it.
        let at = look(hwnd, false).into_iter().filter(|n| n.area.contains(x, y));
        match at.max_by_key(|n| n.kind != Kind::Group) {
            Some(n) => Ok(Part { hwnd, id: n.id }.into()),
            None => nothing(),
        }
    }

    fn GetFocus(&self) -> Result<IRawElementProviderFragment> {
        match look(self.hwnd, false).into_iter().find(|n| n.focused) {
            Some(n) => Ok(Part { hwnd: self.hwnd, id: n.id }.into()),
            None => nothing(),
        }
    }
}

/// What is next to a part of a window, or in it.
fn go(hwnd: HWND, from: i32, to: NavigateDirection) -> Result<IRawElementProviderFragment> {
    let nodes = look(hwnd, false);
    let parent = nodes.iter().find(|n| n.id == from).map_or(0, |n| n.parent);
    let of = |parent: i32| nodes.iter().filter(move |n| n.parent == parent).map(|n| n.id).collect::<Vec<_>>();
    let beside = |by: isize| {
        let all = of(parent);
        let i = all.iter().position(|i| *i == from)?.checked_add_signed(by)?;
        all.get(i).copied()
    };
    let id = match to {
        NavigateDirection_Parent if from == 0 => None,
        NavigateDirection_Parent if parent == 0 => return Ok(Root { hwnd }.into()),
        NavigateDirection_Parent => Some(parent),
        NavigateDirection_FirstChild => of(from).first().copied(),
        NavigateDirection_LastChild => of(from).last().copied(),
        NavigateDirection_NextSibling if from != 0 => beside(1),
        NavigateDirection_PreviousSibling if from != 0 => beside(-1),
        _ => None,
    };
    id.map_or_else(nothing, |id| Ok(Part { hwnd, id }.into()))
}

impl Part {
    fn node(&self) -> Result<Node> {
        look(self.hwnd, false).into_iter().find(|n| n.id == self.id).ok_or_else(gone)
    }

    /// Does something once the app is free.
    fn ask(&self, what: usize) -> Result<()> {
        self.node()?;
        unsafe { PostMessageW(Some(FindWindowW(CONTROLLER, None)?), WM_ACCESS, WPARAM((self.id as usize) << 4 | what), LPARAM(self.hwnd.0 as isize)) }
    }

    /// Presses it, like the mouse would.
    fn press(&self) -> Result<()> {
        if is_class(self.hwnd, app::FLOOR) || is_class(self.hwnd, app::FINDER) {
            return self.ask(OPEN);
        }
        let a = self.node()?.area;
        let mut r = RECT::default();
        unsafe {
            GetWindowRect(self.hwnd, &mut r)?;
            let (x, y) = ((a.x + a.w / 2.0) as i32 - r.left, (a.y + a.h / 2.0) as i32 - r.top);
            let at = LPARAM((y as u16 as isize) << 16 | x as u16 as isize);
            PostMessageW(Some(self.hwnd), WM_LBUTTONDOWN, WPARAM(1), at)?;
            PostMessageW(Some(self.hwnd), WM_LBUTTONUP, WPARAM(0), at)
        }
    }
}

impl IRawElementProviderSimple_Impl for Part_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        Ok(OPTIONS)
    }

    fn GetPatternProvider(&self, id: UIA_PATTERN_ID) -> Result<IUnknown> {
        let n = self.node()?;
        let has = match id {
            UIA_InvokePatternId => matches!(n.kind, Kind::Button | Kind::Item),
            UIA_TogglePatternId => n.kind == Kind::Tick,
            UIA_SelectionItemPatternId => matches!(n.kind, Kind::Choice | Kind::Item),
            UIA_ValuePatternId => n.value.is_some(),
            _ => false,
        };
        let part = || Part { hwnd: self.hwnd, id: self.id };
        match id {
            _ if !has => nothing(),
            UIA_InvokePatternId => IInvokeProvider::from(part()).cast(),
            UIA_TogglePatternId => IToggleProvider::from(part()).cast(),
            UIA_SelectionItemPatternId => ISelectionItemProvider::from(part()).cast(),
            _ => IValueProvider::from(part()).cast(),
        }
    }

    fn GetPropertyValue(&self, id: UIA_PROPERTY_ID) -> Result<VARIANT> {
        let n = self.node()?;
        let text = |s: &str| if s.is_empty() { VARIANT::default() } else { s.into() };
        Ok(match id {
            UIA_ControlTypePropertyId => match n.kind {
                Kind::Button => UIA_ButtonControlTypeId,
                Kind::Tick => UIA_CheckBoxControlTypeId,
                Kind::Choice => UIA_RadioButtonControlTypeId,
                Kind::Slider => UIA_SliderControlTypeId,
                Kind::Text => UIA_TextControlTypeId,
                Kind::Item => UIA_ListItemControlTypeId,
                Kind::Group => UIA_GroupControlTypeId,
            }.0.into(),
            UIA_NamePropertyId => text(&n.name),
            UIA_HelpTextPropertyId | UIA_FullDescriptionPropertyId => text(&n.note),
            UIA_IsKeyboardFocusablePropertyId => (!matches!(n.kind, Kind::Text | Kind::Group)).into(),
            UIA_HasKeyboardFocusPropertyId => (n.focused && unsafe { GetFocus() } == self.hwnd).into(),
            // It is scrolled away.
            UIA_IsOffscreenPropertyId => (n.area.w <= 0.0).into(),
            UIA_IsEnabledPropertyId | UIA_IsControlElementPropertyId | UIA_IsContentElementPropertyId => true.into(),
            _ => VARIANT::default(),
        })
    }

    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        nothing()
    }
}

impl IRawElementProviderFragment_Impl for Part_Impl {
    fn Navigate(&self, to: NavigateDirection) -> Result<IRawElementProviderFragment> {
        go(self.hwnd, self.id, to)
    }

    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        unsafe {
            let out = SafeArrayCreateVector(VT_I4, 0, 2);
            for (i, v) in [UiaAppendRuntimeId as i32, self.id].iter().enumerate() {
                SafeArrayPutElement(out, &(i as i32), v as *const i32 as _)?;
            }
            Ok(out)
        }
    }

    fn BoundingRectangle(&self) -> Result<UiaRect> {
        Ok(on_screen(self.node()?.area))
    }

    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        Ok(std::ptr::null_mut())
    }

    fn SetFocus(&self) -> Result<()> {
        self.ask(FOCUS)
    }

    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        Ok(Root { hwnd: self.hwnd }.into())
    }
}

impl IInvokeProvider_Impl for Part_Impl {
    fn Invoke(&self) -> Result<()> {
        self.press()
    }
}

impl IToggleProvider_Impl for Part_Impl {
    fn Toggle(&self) -> Result<()> {
        self.press()
    }

    fn ToggleState(&self) -> Result<ToggleState> {
        Ok(if self.node()?.on { ToggleState_On } else { ToggleState_Off })
    }
}

impl IValueProvider_Impl for Part_Impl {
    fn SetValue(&self, _: &PCWSTR) -> Result<()> {
        Err(HRESULT(UIA_E_NOTSUPPORTED as i32).into())
    }

    fn Value(&self) -> Result<BSTR> {
        Ok(self.node()?.value.unwrap_or_default().into())
    }

    fn IsReadOnly(&self) -> Result<BOOL> {
        // The arrow keys change it.
        Ok(TRUE)
    }
}

impl ISelectionItemProvider_Impl for Part_Impl {
    fn Select(&self) -> Result<()> {
        if self.node()?.kind == Kind::Choice { self.press() } else { self.ask(SELECT) }
    }

    fn AddToSelection(&self) -> Result<()> {
        if self.node()?.kind == Kind::Choice { self.press() } else { self.ask(ADD) }
    }

    fn RemoveFromSelection(&self) -> Result<()> {
        if self.node()?.kind == Kind::Choice { Err(HRESULT(UIA_E_INVALIDOPERATION as i32).into()) } else { self.ask(REMOVE) }
    }

    fn IsSelected(&self) -> Result<BOOL> {
        Ok(self.node()?.on.into())
    }

    fn SelectionContainer(&self) -> Result<IRawElementProviderSimple> {
        Ok(Root { hwnd: self.hwnd }.into())
    }
}

impl App {
    /// What is in one of our windows, with areas on the screen. None for windows that need no help.
    fn nodes_of(&self, hwnd: HWND) -> Option<Vec<Node>> {
        if self.items.floor_window() == Some(hwnd) {
            return Some(self.desktop_nodes());
        }
        let (scale, mut nodes) = self.settings_parts(hwnd).or_else(|| self.panel_parts(hwnd))
            .or_else(|| self.rule_parts(hwnd)).or_else(|| self.profile_parts(hwnd)).or_else(|| self.restore_parts(hwnd)).or_else(|| self.finder_parts(hwnd))?;
        let mut r = RECT::default();
        unsafe { GetWindowRect(hwnd, &mut r).ok()? };
        for a in nodes.iter_mut().map(|n| &mut n.area) {
            *a = Area::new(r.left as f64 + a.x * scale, r.top as f64 + a.y * scale, a.w * scale, a.h * scale);
        }
        Some(nodes)
    }

    /// Does what a screen reader asked for.
    pub fn serve(&mut self, asked: usize, hwnd: HWND) {
        let (what, id) = (asked & 15, (asked >> 4) as i32);
        if self.items.floor_window() == Some(hwnd) {
            return self.serve_desktop(what, id);
        }
        if what == FOCUS {
            unsafe { _ = SetForegroundWindow(hwnd) };
            self.focus_setting(hwnd, id);
            self.focus_panel(hwnd, id);
            self.focus_rule(hwnd, id);
            self.focus_profile(hwnd, id);
            self.focus_restore(hwnd, id);
        }
        self.serve_finder(what, hwnd, id);
    }
}
