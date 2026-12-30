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

        // Exit: close and force-close, right after start, after drags, and during a drag.
        let exe = "target/release/DeskSpace.exe";
        let free = || { let m = windows::Win32::System::Threading::OpenMutexW(windows::Win32::System::Threading::SYNCHRONIZATION_ACCESS_RIGHTS(0x100000), false, w!(r"Local\DeskSpace_v01")); match m { Ok(h) => { _ = windows::Win32::Foundation::CloseHandle(h); false } Err(_) => true } };
        let wait = |app: &mut std::process::Child, n: u128| { let t = std::time::Instant::now(); while t.elapsed().as_millis() < n { if matches!(app.try_wait(), Ok(Some(_))) && free() { return Some(t.elapsed().as_millis()); } ms(20); } None };
        let state = |id: u32| { _ = Command::new("powershell").args(["-NoProfile", "-Command", &format!("Get-Process -Id {id} | fl Id,HasExited,HandleCount,Responding; (Get-Process -Id {id}).Threads | ft Id,ThreadState,WaitReason")]).status(); };
        for k in 0..12 {
            let n = k % 4;
            for _ in 0..2 { let from = grab(7); down(from); go(from, mid(s, 1, 1)); ms(100); mouse(MOUSEEVENTF_LEFTUP); ms(700); let from = grab(7); down(from); go(from, (117, 540)); ms(100); mouse(MOUSEEVENTF_LEFTUP); ms(700); }
            if n == 3 { let from = grab(7); down(from); go(from, mid(s, 1, 1)); ms(100); }
            let id = app.id();
            let ask = n != 1;
            let mut gone = None;
            if ask { if n >= 2 { _ = Command::new("taskkill").args(["/PID", &id.to_string()]).status(); } else { let c = FindWindowW(w!("DeskSpaceController"), None).unwrap_or_default(); let t = GetWindowThreadProcessId(c, None); println!("   WM_QUIT to {t}: {:?}", PostThreadMessageW(t, WM_QUIT, windows::Win32::Foundation::WPARAM(0), windows::Win32::Foundation::LPARAM(0))); } if n == 3 { ms(500); mouse(MOUSEEVENTF_LEFTUP); } gone = wait(&mut app, 5000); check("closes when asked", gone.is_some(), format!("k={k} {gone:?}")); }
            if n == 3 { mouse(MOUSEEVENTF_LEFTUP); ms(700); }
            if gone.is_none() { state(id); _ = Command::new("taskkill").args(["/F", "/PID", &id.to_string()]).status(); gone = wait(&mut app, 8000); check("gone after a force-close", gone.is_some(), format!("k={k} {gone:?}")); if gone.is_none() { state(id); } }
            app = Command::new(exe).spawn().unwrap(); ms(3000);
            check("a new copy stays open", matches!(app.try_wait(), Ok(None)), format!("k={k}"));
            if at(7).unwrap() != (93, 516) { let from = grab(7); down(from); go(from, (117, 540)); ms(100); mouse(MOUSEEVENTF_LEFTUP); ms(700); }
        }
        _ = app.kill();
        println!("--- log\n{}", std::fs::read_to_string(store.folder.join("diagnostics.log")).unwrap_or_default());
    }
    println!("{failed} failed");
    std::process::exit(failed.min(1));
}
