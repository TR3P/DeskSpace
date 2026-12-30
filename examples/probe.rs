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
        state("start");
        let at = ic.items()?.iter().find(|i| i.name.contains("probe1")).unwrap().at;
        for k in 0..3 { menu(&format!("shown-real-click-{k}"), &|| click(at.0 + 24, at.1 + 24)); }
        for k in 0..2 { println!("{:?}", select("probe1")); menu(&format!("shown-asked-{k}"), &|| ask(600, 300)); }

        // Way 1: the folder flag.
        let t = Instant::now();
        println!("NOICONS: {:?} in {:?}", fv.SetCurrentFolderFlags(FWF_NOICONS.0 as u32, FWF_NOICONS.0 as u32), t.elapsed()); ms(700);
        state("flag on"); shot("a-flag");
        println!("back: {:?}", fv.SetCurrentFolderFlags(FWF_NOICONS.0 as u32, 0)); ms(700); state("flag off");
        // Way 2: the command of the menu.
        let t = Instant::now(); SendMessageW(view, WM_COMMAND, Some(WPARAM(0x7402)), Some(LPARAM(0))); println!("toggled in {:?}", t.elapsed()); ms(700);
        state("command"); shot("b-command");
        for k in 0..3 { println!("select {:?}", select("probe1")); menu(&format!("hidden-asked-{k}"), &|| ask(600, 300)); }
        println!("select {:?}", select("folderF")); menu("hidden-asked-folder", &|| ask(600, 300));
        menu("hidden-empty-desktop", &|| click(700, 400));
        std::fs::write(std::env::var("USERPROFILE").unwrap() + "\\Desktop\\newfile.txt", "x").unwrap(); let t = Instant::now();
        while index("newfile").is_none() && t.elapsed().as_secs() < 5 { ms(10); } println!("new file listed after {:?}: {:?}", t.elapsed(), index("newfile"));

        // A per-pixel transparent child in front of the icon window, with real icons in it.
        for (n, parent) in [host, view].into_iter().enumerate() {
            let c = CreateWindowExW(WS_EX_LAYERED | WS_EX_NOPARENTNOTIFY, w!("Static"), None, WS_CHILD | WS_CLIPSIBLINGS | WS_VISIBLE, 0, 0, 1, 1, Some(parent), None, None, None)?;
            _ = SetWindowPos(c, Some(HWND_TOP), 300, 100 + 200 * n as i32, 300, 100, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: 300, biHeight: -100, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut bits = std::ptr::null_mut(); let bmp = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
            let px = std::slice::from_raw_parts_mut(bits as *mut u32, 30000);
            for (k, name) in ["folderF", "probe1", "Firefox", "Recycle"].iter().enumerate() {
                let Some(i) = index(name) else { continue };
                let t = Instant::now(); let f: IShellItemImageFactory = fv.GetItem(i)?;
                let b = match f.GetImage(SIZE { cx: 48, cy: 48 }, SIIGBF_ICONONLY) { Ok(b) => b, Err(e) => { println!("{name}: {e}"); continue } };
                let mut o = BITMAP::default(); GetObjectW(b.into(), size_of::<BITMAP>() as i32, Some(&mut o as *mut _ as _));
                println!("{name}: {}x{} {} bits in {:?}", o.bmWidth, o.bmHeight, o.bmBitsPixel, t.elapsed());
                let mut data = vec![0u32; 48 * 48]; let mut inf = info; inf.bmiHeader.biWidth = 48; inf.bmiHeader.biHeight = -48;
                let dc = CreateCompatibleDC(None); GetDIBits(dc, b, 0, 48, Some(data.as_mut_ptr() as _), &mut inf, DIB_RGB_COLORS);
                for y in 0..48 { for x in 0..48 { px[(y + 20) * 300 + x + 10 + 70 * k] = data[y * 48 + x]; } }
            }
            let dc = CreateCompatibleDC(None); SelectObject(dc, bmp.into());
            let bl = BLENDFUNCTION { BlendOp: 0, SourceConstantAlpha: 255, AlphaFormat: 1, ..Default::default() };
            println!("layered child in {}: {:?}", class(parent), UpdateLayeredWindow(c, None, None, Some(&SIZE { cx: 300, cy: 100 }), Some(dc), Some(&POINT::default()), COLORREF(0), Some(&bl), ULW_ALPHA));
            let top = |x, y| class(WindowFromPoint(POINT { x, y })); ms(300);
            println!("  on an icon: {}, on a clear spot: {}", top(300 + 24 + 10, 100 + 200 * n as i32 + 50), top(300 + 65, 100 + 200 * n as i32 + 5));
        }
        shot("c-layered");
        SendMessageW(view, WM_COMMAND, Some(WPARAM(0x7402)), Some(LPARAM(0))); ms(700); state("command again"); shot("d-back");
        // Way 3: only the list window.
        _ = ShowWindow(list, SW_HIDE); ms(500); state("window hidden"); println!("select {:?}", select("probe1")); menu("window-hidden-asked", &|| ask(600, 300)); _ = ShowWindow(list, SW_SHOWNA); state("shown again");
    }
    Ok(())
}
