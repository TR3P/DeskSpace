#[cfg(windows)]
#[path = "../src/win/icons.rs"]
#[allow(dead_code)]
mod icons;
#[cfg(not(windows))]
fn main() {}
#[cfg(windows)]
fn main() -> windows::core::Result<()> {
    use std::{collections::HashSet, process::Command, thread::sleep, time::{Duration, Instant}};
    use windows::core::*;
    use windows::Win32::Foundation::*;
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::System::Com::*;
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    use windows::Win32::UI::Shell::*;
    use windows::Win32::UI::WindowsAndMessaging::*;
    let ms = |n| sleep(Duration::from_millis(n));
    unsafe fn class(h: HWND) -> String { let mut n = [0u16; 128]; let l = GetClassNameW(h, &mut n); String::from_utf16_lossy(&n[..l as usize]) }
    unsafe extern "system" fn add(h: HWND, l: LPARAM) -> BOOL { if IsWindowVisible(h).as_bool() { (*(l.0 as *mut HashSet<isize>)).insert(h.0 as isize); } TRUE }
    let tops = || { let mut s: HashSet<isize> = HashSet::new(); unsafe { _ = EnumWindows(Some(add), LPARAM(&mut s as *mut _ as isize)); } s };
    let shot = |n: &str| { _ = Command::new("powershell").args(["-NoProfile", "-File", "shot.ps1", n]).status(); };
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let progman = FindWindowW(w!("Progman"), None)?;
        SendMessageTimeoutW(progman, 0x052C, WPARAM(0xD), LPARAM(1), SMTO_ABORTIFHUNG, 1000, None);
        let mut view = FindWindowExW(Some(progman), None, w!("SHELLDLL_DefView"), None);
        let mut worker = None;
        while view.is_err() { let host = FindWindowExW(None, worker, w!("WorkerW"), None)?; view = FindWindowExW(Some(host), None, w!("SHELLDLL_DefView"), None); worker = Some(host); }
        let view = view?;
        let host = GetParent(view)?;
        let list = FindWindowExW(Some(view), None, w!("SysListView32"), None)?;
        println!("view {view:?} in {} list {list:?}", class(host));
        let ic = icons::Icons::open(list)?;
        let windows: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER)?;
        let mut hw = 0;
        let found = windows.FindWindowSW(&VARIANT::from(0i32), &VARIANT::default(), SWC_DESKTOP, &mut hw, SWFO_NEEDDISPATCH)?;
        let browser: IShellBrowser = found.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser)?;
        let fv: IFolderView2 = browser.QueryActiveShellView()?.cast()?;
        let sv: IShellView = fv.cast()?;
        let reg = || { let o = Command::new("reg").args(["query", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "/v", "HideIcons"]).output().unwrap(); String::from_utf8_lossy(&o.stdout).split_whitespace().last().unwrap_or("none").to_string() };
        let state = |t: &str| println!("{t}: list visible {} flags {:x} HideIcons {} items {:?} first {:?}", IsWindowVisible(list).as_bool(), fv.GetCurrentFolderFlags().unwrap_or(9), reg(), fv.ItemCount(SVGIO_ALLVIEW), ic.items().ok().and_then(|i| i.first().map(|i| (i.name.clone(), i.at))));
        let index = |t: &str| (0..fv.ItemCount(SVGIO_ALLVIEW).unwrap_or(0)).find(|&i| fv.GetItem::<IShellItem>(i).and_then(|s| s.GetDisplayName(SIGDN_NORMALDISPLAY)).is_ok_and(|n| n.to_string().unwrap().contains(t)));
        // Opens the menu, and tells how long until a new window shows, and which.
        let menu = |t: &str, open: &dyn Fn()| {
            let before = tops(); let start = Instant::now(); open();
            let mut new = vec![];
            while start.elapsed().as_millis() < 4000 { new = tops().difference(&before).copied().collect(); if !new.is_empty() { break; } ms(2); }
            let after = start.elapsed().as_millis(); ms(900);
            let now: Vec<_> = tops().difference(&before).map(|h| { let h = HWND(*h as _); let mut r = RECT::default(); _ = GetWindowRect(h, &mut r); (class(h), r.left, r.top, r.right - r.left, r.bottom - r.top) }).collect();
            println!("MENU {t}: {} after {after} ms, {now:?}, foreground {}", if new.is_empty() { "nothing" } else { "opened" }, class(GetForegroundWindow()));
            shot(t);
            for _ in 0..2 { for f in [KEYBD_EVENT_FLAGS(0), KEYEVENTF_KEYUP] { SendInput(&[INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VK_ESCAPE, dwFlags: f, ..Default::default() } } }], size_of::<INPUT>() as i32); } ms(400); }
            println!("   left open: {}", tops().difference(&before).count());
        };
        let click = |x: i32, y: i32| { _ = SetCursorPos(x, y); ms(100); for f in [MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP] { SendInput(&[INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: f, ..Default::default() } } }], size_of::<INPUT>() as i32); } };
        let select = |t: &str| { let i = index(t).unwrap(); fv.SelectItem(i, (SVSI_SELECT.0 | SVSI_DESELECTOTHERS.0 | SVSI_FOCUSED.0) as u32) };
        let ask = |x: i32, y: i32| { _ = SetCursorPos(x, y); _ = PostMessageW(Some(view), WM_CONTEXTMENU, WPARAM(list.0 as usize), LPARAM(((y as u32) << 16 | x as u32) as isize)); };
        while let Ok(w) = FindWindowW(w!("#32770"), None) { _ = PostMessageW(Some(w), WM_CLOSE, WPARAM(0), LPARAM(0)); ms(400); if !IsWindowVisible(w).as_bool() { break; } }
        for t in ["System Properties", "Performance Options"] { let t = HSTRING::from(t); if let Ok(w) = FindWindowW(None, &t) { println!("closing {t}"); _ = PostMessageW(Some(w), WM_CLOSE, WPARAM(0), LPARAM(0)); ms(400); } }
        state("start");
        let at = ic.items()?.iter().find(|i| i.name.contains("probe1")).unwrap().at;
        for k in 0..3 { menu(&format!("shown-real-click-{k}"), &|| click(at.0 + 24, at.1 + 24)); }
        for k in 0..3 { println!("{:?}", select("probe1")); menu(&format!("shown-asked-{k}"), &|| ask(600, 300)); }

        let hwnds = |t: &str| { let mut out = vec![]; let mut n = GetWindow(list, GW_CHILD); while let Ok(h) = n { out.push(class(h)); n = GetWindow(h, GW_HWNDNEXT); } println!("{t}: children of the list {out:?}, below (700,400) {}", class(WindowFromPoint(POINT { x: 700, y: 400 }))); };
        let ex = GetWindowLongPtrW(list, GWL_EXSTYLE);
        println!("exstyle {ex:x}");
        for way in ["alpha", "region", "offscreen", "hidden"] {
            let t = Instant::now();
            let mut r = RECT::default(); _ = GetWindowRect(list, &mut r);
            match way {
                "alpha" => { SetWindowLongPtrW(list, GWL_EXSTYLE, ex | WS_EX_LAYERED.0 as isize); println!("{:?}", SetLayeredWindowAttributes(list, COLORREF(0), 0, LWA_ALPHA)); }
                "region" => { println!("region {}", SetWindowRgn(list, Some(CreateRectRgn(0, 0, 0, 0)), true)); }
                "offscreen" => { println!("{:?}", SetWindowPos(list, None, -9000, 0, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE)); }
                _ => { _ = ShowWindow(list, SW_HIDE); }
            }
            println!("==== {way} in {:?}", t.elapsed()); ms(500);
            state(way); hwnds(way); shot(&format!("{way}-0"));
            for k in 0..3 { println!("select {:?}", select(if k == 1 { "folderF" } else { "probe1" })); menu(&format!("{way}-asked-{k}"), &|| ask(600, 300)); }
            menu(&format!("{way}-empty"), &|| click(700, 400));
            // Rename, like the menu does it.
            _ = select("probe2"); println!("rename {:?}", fv.SelectItem(index("probe2").unwrap(), SVSI_EDIT.0 as u32)); ms(300); hwnds("renaming");
            for f in [KEYBD_EVENT_FLAGS(0), KEYEVENTF_KEYUP] { SendInput(&[INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VK_ESCAPE, dwFlags: f, ..Default::default() } } }], size_of::<INPUT>() as i32); } ms(300);
            match way {
                "alpha" => { _ = SetLayeredWindowAttributes(list, COLORREF(0), 255, LWA_ALPHA); SetWindowLongPtrW(list, GWL_EXSTYLE, ex); _ = RedrawWindow(Some(list), None, None, RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_ALLCHILDREN); }
                "region" => { SetWindowRgn(list, None, true); }
                "offscreen" => { _ = SetWindowPos(list, None, 0, 0, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); }
                _ => { _ = ShowWindow(list, SW_SHOWNA); }
            }
            ms(500); state("restored"); shot(&format!("{way}-restored"));
        }
    }
    Ok(())
}
