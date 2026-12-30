#[cfg(windows)]
#[path = "../src/win/icons.rs"]
#[allow(dead_code)]
mod icons;
#[cfg(not(windows))]
fn main() {}
#[cfg(windows)]
#[allow(unused)]
fn main() -> windows::core::Result<()> {
    use deskspace_core::layout::*;
    use std::{cell::Cell, collections::HashSet, process::Command, thread::sleep, time::{Duration, Instant}};
    use windows::core::*;
    use windows::Win32::Foundation::*;
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::System::Com::*;
    use windows::Win32::System::ProcessStatus::*;
    use windows::Win32::System::Threading::*;
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    use windows::Win32::UI::WindowsAndMessaging::*;
    let ms = |n| sleep(Duration::from_millis(n));
    unsafe fn class(h: HWND) -> String { let mut n = [0u16; 128]; let l = GetClassNameW(h, &mut n); String::from_utf16_lossy(&n[..l as usize]) }
    unsafe extern "system" fn add(h: HWND, l: LPARAM) -> BOOL { if IsWindowVisible(h).as_bool() { (*(l.0 as *mut HashSet<isize>)).insert(h.0 as isize); } TRUE }
    let tops = || { let mut s: HashSet<isize> = HashSet::new(); unsafe { _ = EnumWindows(Some(add), LPARAM(&mut s as *mut _ as isize)); } s };
    let failed = Cell::new(0);
    let check = |t: &str, ok: bool, d: String| { println!("{} {t}: {d}", if ok { "PASS" } else { failed.set(failed.get() + 1); "FAIL" }); };
    let shot = |n: &str| { _ = Command::new("powershell").args(["-NoProfile", "-File", "shot.ps1", n]).status(); };
    unsafe {
        _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let desk = std::env::var("USERPROFILE").unwrap() + "\\Desktop\\";
        let find_list = || -> Option<(HWND, HWND)> {
            let progman = FindWindowW(w!("Progman"), None).ok()?;
            let mut view = FindWindowExW(Some(progman), None, w!("SHELLDLL_DefView"), None); let mut worker = None;
            while view.is_err() { let host = FindWindowExW(None, worker, w!("WorkerW"), None).ok()?; view = FindWindowExW(Some(host), None, w!("SHELLDLL_DefView"), None); worker = Some(host); }
            Some((view.clone().ok()?, FindWindowExW(Some(view.ok()?), None, w!("SysListView32"), None).ok()?))
        };
        let hidden = || find_list().is_some_and(|l| GetWindowRgnBox(l.1, &mut RECT::default()) == NULLREGION);
        for t in ["System Properties", "Performance Options"] { let t = HSTRING::from(t); if let Ok(w) = FindWindowW(None, &t) { _ = PostMessageW(Some(w), WM_CLOSE, WPARAM(0), LPARAM(0)); ms(400); } }
        let mouse = |f: MOUSE_EVENT_FLAGS| { SendInput(&[INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: f, ..Default::default() } } }], size_of::<INPUT>() as i32); };
        let key = |k: VIRTUAL_KEY| { for f in [KEYBD_EVENT_FLAGS(0), KEYEVENTF_KEYUP] { SendInput(&[INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: k, dwFlags: f, ..Default::default() } } }], size_of::<INPUT>() as i32); } ms(60); };
        let text = |t: &str| for c in t.encode_utf16() { for f in [KEYEVENTF_UNICODE, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP] { SendInput(&[INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wScan: c, dwFlags: f, ..Default::default() } } }], size_of::<INPUT>() as i32); } ms(20); };
        let go = |a: (i32, i32), b: (i32, i32)| for k in 0..=15 { _ = SetCursorPos(a.0 + (b.0 - a.0) * k / 15, a.1 + (b.1 - a.1) * k / 15); mouse(MOUSEEVENTF_MOVE); ms(15); };
        let under = |x, y| class(WindowFromPoint(POINT { x, y }));
        let down = |a: (i32, i32)| { _ = SetCursorPos(a.0, a.1); mouse(MOUSEEVENTF_MOVE); ms(120); mouse(MOUSEEVENTF_LEFTDOWN); ms(80); };
        let up = || { mouse(MOUSEEVENTF_LEFTUP); ms(400); };
        // Opens a menu with a real right-click. Tells the time until it shows, and the width.
        let menu = |t: &str, p: (i32, i32), close: bool| -> i32 {
            _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(150);
            let w = under(p.0, p.1);
            let before = tops(); let start = Instant::now(); mouse(MOUSEEVENTF_RIGHTDOWN); mouse(MOUSEEVENTF_RIGHTUP);
            let size = || tops().difference(&before).map(|h| { let mut r = RECT::default(); _ = GetWindowRect(HWND(*h as _), &mut r); (r.right - r.left, r.bottom - r.top) }).filter(|r| r.1 > 100).max();
            while size().is_none() && start.elapsed().as_millis() < 5000 { ms(2); }
            let t1 = start.elapsed().as_millis(); ms(900);
            println!("   menu {t} on {w}: {t1} ms, {:?}", size()); let w = size().map_or(0, |s| s.0);
            if close { shot(&format!("menu-{t}")); key(VK_ESCAPE); ms(500); key(VK_ESCAPE); ms(400); }
            w
        };
        // Like a person: the button stays down for a while. Tells the time from release to menu.
        let hold = |t: &str, p: (i32, i32), close: bool| -> (i32, f64) {
            _ = SetCursorPos(p.0, p.1); mouse(MOUSEEVENTF_MOVE); ms(300);
            let before = tops(); mouse(MOUSEEVENTF_RIGHTDOWN); ms(100); let start = Instant::now(); mouse(MOUSEEVENTF_RIGHTUP);
            let size = || tops().difference(&before).map(|h| { let mut r = RECT::default(); _ = GetWindowRect(HWND(*h as _), &mut r); (r.right - r.left, r.bottom - r.top) }).filter(|r| r.1 > 100).max();
            while size().is_none() && start.elapsed().as_millis() < 5000 { ms(1); }
            let t1 = start.elapsed().as_secs_f64() * 1000.0; ms(700); let w = size().map_or(0, |s| s.0);
            println!("   hold {t}: {t1:.0} ms, {w}"); if close { key(VK_ESCAPE); ms(500); } (w, t1)
        };
        let many = |t: &str, ps: &[(i32, i32)]| { let mut v: Vec<f64> = (0..16).map(|k| hold(t, ps[k % ps.len()], true)).filter(|r| r.0 > 300).map(|r| r.1).collect(); v.sort_by(f64::total_cmp); println!("== {t}: {} menus, middle {:.0}, slowest {:.0}", v.len(), v.get(v.len() / 2).unwrap_or(&0.0), v.last().unwrap_or(&0.0)); };
        let store = Store::new(std::path::PathBuf::from(std::env::var("LOCALAPPDATA").unwrap()).join("DeskSpace").join("Native"));
        let item = |n: i32, col, row| GridItem { name: format!("{desk}probe{n}.txt"), col, row };
        let mk = |c: bool| Layout { containers: c, spaces: vec![Space { name: "Work".into(), bounds: Area::new(420.0, 60.0, 260.0, 250.0), grid: vec![item(1, 0, 0), item(2, 1, 0)], gathered: true, ..Default::default() }], ..Default::default() };
        let exe = std::env::var("EXE").unwrap_or("target/release/DeskSpace.exe".into());
        let at: Vec<(i32, i32)> = { let ic = icons::Icons::open(find_list().unwrap().1)?; ic.items()?.into_iter().filter(|i| i.name.contains("probe5.") || i.name.contains("probe6.")).map(|i| (i.at.0 + 24, i.at.1 + 24)).collect() };
        for _ in 0..3 { hold("warm up", at[0], true); }
        many("Explorer alone", &at);
        // Another app in front each time.
        let mut pad = Command::new("cmd").args(["/c", "start", "/max", "notepad"]).status(); ms(100);
        let mut np = None; for _ in 0..80 { np = FindWindowW(w!("Notepad"), None).ok(); if np.is_some() { break; } ms(100); } ms(1500);
        let np = np.unwrap_or_default(); _ = ShowWindow(np, SW_RESTORE); ms(300); _ = SetWindowPos(np, None, 700, 420, 300, 250, SWP_NOZORDER); ms(500); shot("notepad");
        let front = || { _ = SetCursorPos(850, 435); mouse(MOUSEEVENTF_MOVE); ms(100); mouse(MOUSEEVENTF_LEFTDOWN); mouse(MOUSEEVENTF_LEFTUP); ms(400); };
        let behind = |t: &str, ps: &[(i32, i32)]| { let mut v = vec![]; for k in 0..12 { front(); let ok = GetForegroundWindow() == np; let r = hold(t, ps[k % ps.len()], true); if ok && r.0 > 300 { v.push(r.1) } else { println!("   not in front: {}", class(GetForegroundWindow())) } } v.sort_by(f64::total_cmp); println!("== {t}: {} menus, middle {:.0}, slowest {:.0}", v.len(), v.get(v.len() / 2).unwrap_or(&0.0), v.last().unwrap_or(&0.0)); };
        behind("Explorer alone, app in front", &at);
        // Overlay, where Explorer handles its own icons.
        store.save(&mk(false)).unwrap(); let mut app = Command::new(&exe).spawn().unwrap(); ms(4000);
        many("Overlay", &at); behind("Overlay, app in front", &at); hold("first", at[0], false); shot("native-first"); println!("   native again on the same: {:?}", hold("x", at[0], false)); shot("native-again"); key(VK_ESCAPE); ms(500);
        let close = || { _ = PostMessageW(Some(FindWindowW(w!("DeskSpaceController"), None).unwrap_or_default()), WM_CLOSE, WPARAM(0), LPARAM(0)); ms(1500); };
        close(); println!("   exited {:?}", app.try_wait());
        store.save(&mk(true)).unwrap(); let mut app = Command::new(&exe).spawn().unwrap(); ms(5000);
        let load = || store.load().0;
        let loose = |t: &str| load().loose.iter().find(|l| l.name.contains(t)).map(|l| (l.x as i32 + 39, l.y as i32 + 26)).unwrap();
        let mid = |col: i32, row: i32| (420 + 8 + 78 * col + 39, 60 + 34 + 98 * row + 26);
        let (a, b) = (loose("probe5."), loose("probe6."));
        many("Containers, loose", &[a, b]); many("Containers, in a Space", &[mid(0, 0), mid(1, 0)]); many("Containers, same item", &[mid(0, 0)]);
        behind("Containers, loose, app in front", &[a, b]); behind("Containers, in a Space, app in front", &[mid(0, 0), mid(1, 0)]); _ = ShowWindow(np, SW_MINIMIZE); ms(500);
        ms(25000); hold("after 25 s of rest", a, true);
        many("Explorer has it too, empty desktop between", &[a]);
        let bare = (820, 420);
        check("empty desktop after a menu", (150..300).contains(&hold("empty", bare, true).0), String::new());
        // Pressed, moved away, released.
        for (n, from, to) in [("loose to empty", a, bare), ("Space to empty", mid(0, 0), bare), ("loose to loose", a, b), ("Space to header", mid(0, 0), (500, 76))] {
            _ = SetCursorPos(from.0, from.1); mouse(MOUSEEVENTF_MOVE); ms(200); let before = tops(); mouse(MOUSEEVENTF_RIGHTDOWN); ms(150); shot(&format!("press-{}", n.replace(' ', "-"))); go(from, to); mouse(MOUSEEVENTF_RIGHTUP); ms(1500);
            let opened = tops().difference(&before).count(); check(&format!("no menu, {n}"), opened == 0, format!("{opened}"));
            let w = hold("empty", bare, true).0; check(&format!("empty desktop keeps its menu, {n}"), (150..300).contains(&w), format!("{w}"));
        }
        // Quick second press on the same item, and on another while a menu is open.
        hold("first", a, false); let w = hold("again on the same", a, false).0; shot("again"); key(VK_ESCAPE); ms(500); check("again on the same", w > 300, format!("{w}")); ms(600); check("same item afterwards", hold("same later", a, true).0 > 280, String::new());
        mouse(MOUSEEVENTF_RIGHTDOWN); mouse(MOUSEEVENTF_RIGHTUP); ms(60); mouse(MOUSEEVENTF_RIGHTDOWN); mouse(MOUSEEVENTF_RIGHTUP); ms(1500); shot("quick-twice"); key(VK_ESCAPE); ms(600);
        hold("first", mid(0, 0), false); let w = hold("again in a Space", mid(0, 0), false).0; check("again in a Space", w > 300, format!("{w}")); key(VK_ESCAPE); ms(600);
        hold("first", a, false); ms(100); hold("another while open", mid(0, 0), false); ms(500); shot("another"); key(VK_ESCAPE); ms(600);
        // Delete proves that the menu is about the right item.
        hold("first", a, false); hold("delete another", mid(1, 0), false); { for _ in 0..4 { key(VK_RIGHT); } key(VK_RETURN); ms(2500); }
        let there = |n: i32| std::path::Path::new(&format!("{desk}probe{n}.txt")).exists(); println!("   there: {:?}", (1..=8).map(there).collect::<Vec<_>>()); check("the right item was deleted", !there(2) && (1..=8).filter(|&n| !there(n)).count() == 1, String::new());
        // The name box, and a right-click elsewhere.
        hold("rename", a, false); key(VK_RIGHT); key(VK_RIGHT); key(VK_RETURN); ms(600); text("fresh"); shot("name-box"); let w = hold("another while naming", b, true).0; shot("after-name-box"); ms(500);
        println!("   while naming: {w}, renamed {}", std::path::Path::new(&format!("{desk}fresh.txt")).exists());
        check("item menu after naming", hold("item", mid(0, 0), true).0 > 280, String::new());
        let w = hold("empty", bare, true).0; check("empty desktop after naming", (150..300).contains(&w), format!("{w}")); shot("end");
        hold("rename", mid(0, 0), false); key(VK_RIGHT); key(VK_RIGHT); key(VK_RETURN); ms(600); text("second"); key(VK_RETURN); ms(1500);
        check("rename in a Space", load().spaces[0].grid.iter().any(|i| i.name.contains("second")), String::new());
        let w = hold("empty", bare, true).0; check("empty desktop after a rename", (150..300).contains(&w), format!("{w}"));
        // Dragging still works.
        let from = loose("probe7."); down(from); go(from, mid(2, 1)); up(); check("drag into a Space", load().spaces[0].grid.iter().any(|i| i.name.contains("probe7") && (i.col, i.row) == (2, 1)), String::new());
        close(); check("exits", matches!(app.try_wait(), Ok(Some(_))) && !hidden(), String::new());
        println!("--- log"); println!("{}", std::fs::read_to_string(std::env::var("LOCALAPPDATA").unwrap() + "\\DeskSpace\\Native\\diagnostics.log").unwrap_or_default());
        println!("{} failed", failed.get());
    }
    Ok(())
}
