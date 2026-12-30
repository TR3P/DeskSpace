#[cfg(windows)]
#[path = "../src/win/icons.rs"]
#[allow(dead_code)]
mod icons;
#[cfg(not(windows))]
fn main() {}
#[cfg(windows)]
fn main() -> windows::core::Result<()> {
    use deskspace_core::layout::*;
    use std::{process::Command, thread::sleep, time::Duration};
    use windows::core::w;
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows::Win32::Foundation::HWND;
    let ms = |n| sleep(Duration::from_millis(n));
    let mut failed = 0;
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let desk = std::env::var("USERPROFILE").unwrap() + "\\Desktop\\";
        let store = Store::new(std::path::PathBuf::from(std::env::var("LOCALAPPDATA").unwrap()).join("DeskSpace").join("Native"));
        let item = |n: i32, col, row| GridItem { name: format!("{desk}probe{n}.txt"), col, row };
        let l = Layout { spaces: vec![
            Space { name: "Work".into(), bounds: Area::new(420.0, 60.0, 260.0, 250.0), grid: vec![item(1, 0, 0), item(2, 1, 0)], gathered: true, ..Default::default() },
            Space { name: "Plain".into(), bounds: Area::new(420.0, 420.0, 260.0, 150.0), ..Default::default() }], ..Default::default() };
        store.save(&l).unwrap();
        let progman = FindWindowW(w!("Progman"), None)?;
        let mut view = FindWindowExW(Some(progman), None, w!("SHELLDLL_DefView"), None);
        let mut worker = None;
        while view.is_err() {
            let host = FindWindowExW(None, worker, w!("WorkerW"), None)?;
            view = FindWindowExW(Some(host), None, w!("SHELLDLL_DefView"), None);
            worker = Some(host);
        }
        let list = FindWindowExW(Some(view?), None, w!("SysListView32"), None)?;
        let icons = icons::Icons::open(list)?;
        let at = |n: i32| icons.items().unwrap().iter().find(|i| i.name.contains(&format!("probe{n}."))).map(|i| i.at);
        let shot = |n: &str| { _ = Command::new("powershell").args(["-NoProfile", "-File", "shot.ps1", n]).status(); };
        let cells = || -> Vec<(String, i32, i32)> {
            let mut v: Vec<_> = store.load().0.spaces.iter().find(|s| s.name == "Work").map(|s| s.grid.clone()).unwrap_or_default().iter()
                .map(|i| (i.name.rsplit('\\').next().unwrap().replace(".txt", ""), i.col, i.row)).collect();
            v.sort(); v
        };
        icons.arrange_freely()?;
        {
            let all = icons.items()?;
            let f = |n: &str| all.iter().find(|i| i.name.contains(n)).unwrap();
            icons.place(&[(f("folderF"), (455, 480)), (f("probe6."), (540, 440))])?;
        }
        ms(300);
        let mut app = Command::new("target/release/DeskSpace.exe").spawn().unwrap();
        ms(5000);
        while let Ok(w) = FindWindowW(w!("#32770"), None) { println!("closing a dialog"); _ = PostMessageW(Some(w), WM_CLOSE, windows::Win32::Foundation::WPARAM(0), windows::Win32::Foundation::LPARAM(0)); ms(400); if !IsWindowVisible(w).as_bool() { break; } }
        if let Ok(w) = FindWindowW(None, w!("System Properties")) { _ = PostMessageW(Some(w), WM_CLOSE, windows::Win32::Foundation::WPARAM(0), windows::Win32::Foundation::LPARAM(0)); ms(300); }
        let c = |n: &str, a: i32, b: i32| (n.to_string(), a, b);
        let mut check = |t: &str, ok: bool, d: String| { println!("{:?} {} {t}: {d}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() % 3600, if ok { "PASS" } else { failed += 1; "FAIL" }); };
        let mouse = |f: MOUSE_EVENT_FLAGS| { SendInput(&[INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: f, ..Default::default() } } }], size_of::<INPUT>() as i32); };
        let key = |k: VIRTUAL_KEY| for f in [KEYBD_EVENT_FLAGS(0), KEYEVENTF_KEYUP] { SendInput(&[INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: k, dwFlags: f, ..Default::default() } } }], size_of::<INPUT>() as i32); };
        let under = |t: &str| { let mut p = windows::Win32::Foundation::POINT::default(); _ = GetCursorPos(&mut p); let w = WindowFromPoint(p); let (mut n, mut r) = ([0u16; 64], [0u16; 64]); GetClassNameW(w, &mut n); GetClassNameW(GetAncestor(w, GA_ROOT), &mut r); println!("   {t} at {p:?}: {} in {}", String::from_utf16_lossy(&n).trim_end_matches('\0'), String::from_utf16_lossy(&r).trim_end_matches('\0')); };
        let go = |a: (i32, i32), b: (i32, i32)| for k in 0..=15 { _ = SetCursorPos(a.0 + (b.0 - a.0) * k / 15, a.1 + (b.1 - a.1) * k / 15); mouse(MOUSEEVENTF_MOVE); ms(15); };
        let down = |a: (i32, i32)| { _ = SetCursorPos(a.0, a.1); mouse(MOUSEEVENTF_MOVE); ms(150); under("press"); mouse(MOUSEEVENTF_LEFTDOWN); ms(120); };
        let up = || { mouse(MOUSEEVENTF_LEFTUP); ms(700); };
        let spot = |s: (i32, i32), col: i32, row: i32| (s.0 + 8 + 78 * col + 15, s.1 + 34 + 98 * row + 2);
        let mid = |s, col, row| { let p = spot(s, col, row); (p.0 + 24, p.1 + 24) };
        let s = (420, 60);
        let grab = |n| { let p = at(n).unwrap(); (p.0 + 24, p.1 + 24) };
        let named = |t: &str| icons.items().unwrap().iter().find(|i| i.name.contains(t)).map(|i| i.at);
        // Lets go, and lists every place where the icon is seen from then on.
        let trace = |n: i32| {
            let all = icons.items().unwrap();
            let it = all.iter().find(|i| i.name.contains(&format!("probe{n}."))).unwrap();
            let mut seen = vec![icons.position(it).unwrap()];
            mouse(MOUSEEVENTF_LEFTUP);
            let t = std::time::Instant::now();
            while t.elapsed().as_millis() < 700 {
                if let Some(p) = icons.position(it) { if seen.last() != Some(&p) { seen.push(p); } }
            }
            seen
        };
        let p = (420, 420);
        check("saved items are on their cells", at(1) == Some(spot(s, 0, 0)) && at(2) == Some(spot(s, 1, 0)), format!("{:?} {:?}", at(1), at(2)));
        check("icons inside a Space get cells", named("folderF") == Some(spot(p, 0, 0)) && at(6) == Some(spot(p, 1, 0)), format!("{:?} {:?}", named("folderF"), at(6)));
        shot("0-start");

        // Stress: the same item in and out, first with the app, then without it.
        let ping = |h: HWND| { let t = std::time::Instant::now(); let r = SendMessageTimeoutW(h, WM_NULL, windows::Win32::Foundation::WPARAM(0), windows::Win32::Foundation::LPARAM(0), SMTO_BLOCK, 3000, None); (r.0 != 0 || t.elapsed().as_millis() < 2900, t.elapsed().as_millis()) };
        let grip = FindWindowExW(FindWindowW(w!("Progman"), None).ok(), None, w!("DeskSpaceGrip"), None).unwrap_or_default();
        let thread = GetWindowThreadProcessId(list, None);
        let capture = || { let mut g = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() }; _ = GetGUIThreadInfo(thread, &mut g); let mut n = [0u16; 64]; if !g.hwndCapture.is_invalid() { GetClassNameW(g.hwndCapture, &mut n); } String::from_utf16_lossy(&n).trim_end_matches('\0').to_string() };
        for with_app in [true, false] {
            if !with_app { _ = app.kill(); ms(1500); }
            let (mut bad, mut slow) = (0, 0);
            for k in 0..70 {
                let inside = k % 2 == 0;
                let from = grab(7); let was = at(7).unwrap();
                let to = if inside { mid(s, 1, 1) } else { (117, 540) };
                down(from); go(from, to); ms(100);
                let c1 = capture(); let (e1, d1) = (ping(list), ping(grip));
                mouse(MOUSEEVENTF_LEFTUP);
                let t = std::time::Instant::now();
                let mut end = None; let mut log = vec![];
                while t.elapsed().as_millis() < 6000 {
                    let c = capture();
                    if log.last().map(|l: &(u128, String)| &l.1) != Some(&c) { log.push((t.elapsed().as_millis(), c.clone())); }
                    if c.is_empty() && at(7) != Some(was) { end = Some(t.elapsed().as_millis()); break; }
                    ms(20);
                }
                if end.is_none_or(|e| e > 400) || c1 != "CLIPBRDWNDCLASS" {
                    if end.is_none() { bad += 1; } else { slow += 1; }
                    println!("ODD app={with_app} k={k} end={end:?} before release: capture {c1:?} explorer {e1:?} deskspace {d1:?}; after {log:?}; now {:?} {:?}", ping(list), ping(grip));
                    if bad + slow < 4 { shot(&format!("odd-{with_app}-{k}")); }
                }
                ms(700);
            }
            check(if with_app { "stress with the app" } else { "stress without it" }, bad == 0, format!("{bad} bad, {slow} slow of 70"));
        }
        _ = app.kill();
        println!("--- log\n{}", std::fs::read_to_string(store.folder.join("diagnostics.log")).unwrap_or_default());
    }
    println!("{failed} failed");
    std::process::exit(failed.min(1));
}
