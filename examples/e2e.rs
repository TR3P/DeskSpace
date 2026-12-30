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
        let c = |n: &str, a, b| (n.to_string(), a, b);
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

        let was = at(3).unwrap(); let from = grab(3); down(from); go(from, mid(s, 2, 1)); ms(100); shot("1-hover-empty-cell"); let seen = trace(3);
        check("drop goes straight to the cell", seen == [was, spot(s, 2, 1)] && cells().contains(&c("probe3", 2, 1)), format!("{seen:?} {:?}", cells()));

        let mut n = [0u16; 64]; let q = mid(s, 2, 1); GetClassNameW(WindowFromPoint(windows::Win32::Foundation::POINT { x: q.0, y: q.1 }), &mut n);
        let n = String::from_utf16_lossy(&n); check("clicks reach the icon after a drop", n.starts_with("SysListView32"), n.trim_end_matches('\0').into());
        let from = grab(4); let edge = (s.0 + 8 + 78 + 4, s.1 + 60); down(from); go(from, edge); ms(150);
        check("items make room while hovering", at(2) == Some(spot(s, 2, 0)) && at(1) == Some(spot(s, 0, 0)), format!("{:?} {:?}", at(1), at(2)));
        key(VK_ESCAPE); ms(200); mouse(MOUSEEVENTF_LEFTUP); ms(500);
        check("Esc puts them back", at(2) == Some(spot(s, 1, 0)) && cells().len() == 3, format!("{:?} {:?} {:?}", at(2), at(4), cells()));

        // Selects two, and drops them between the first two items.
        let ctrl = |f| { SendInput(&[INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VK_CONTROL, dwFlags: f, ..Default::default() } } }], size_of::<INPUT>() as i32); ms(50); };
        down(grab(4)); mouse(MOUSEEVENTF_LEFTUP); ms(700); ctrl(KEYBD_EVENT_FLAGS(0)); down(grab(5)); mouse(MOUSEEVENTF_LEFTUP); ms(200); ctrl(KEYEVENTF_KEYUP); ms(700);
        let was = at(4).unwrap(); let from = grab(4); down(from); go(from, edge); ms(100); shot("2-two-between-items"); let seen = trace(4);
        check("two items go in together", seen == [was, spot(s, 1, 0)] && cells() == [c("probe1", 0, 0), c("probe2", 0, 1), c("probe3", 2, 1), c("probe4", 1, 0), c("probe5", 2, 0)], format!("{seen:?} {:?}", cells()));

        down((250, 600)); mouse(MOUSEEVENTF_LEFTUP); ms(600);
        let from = grab(7); down(from); go(from, mid(s, 1, 1)); ms(100); let seen = trace(7);
        check("the last cell", seen.len() == 2 && cells().len() == 6, format!("{seen:?} {:?}", cells()));
        let was = at(8); let from = grab(8); down(from); go(from, mid(s, 1, 0)); ms(100); shot("3-full"); let seen = trace(8);
        check("a full grid refuses it", seen.len() == 1 && at(8) == was && cells().len() == 6, format!("{seen:?}"));

        let from = grab(8); down(from); go(from, mid(p, 0, 0)); ms(200); shot("3b-folder"); mouse(MOUSEEVENTF_LEFTUP); ms(1500);
        check("Windows moves a file into a folder", at(8).is_none() && std::path::Path::new(&format!("{desk}folderF\\probe8.txt")).exists(), format!("{:?}", at(8)));
        let b = named("645FF040").unwrap(); let from = (b.0 + 24, b.1 + 24); down(from); go(from, mid(p, 2, 0)); ms(100); up();
        check("the Recycle Bin", named("645FF040") == Some(spot(p, 2, 0)), format!("{:?}", named("645FF040")));

        let h = (s.0 + 100, s.1 + 17); down(h); go(h, (h.0 + 110, h.1 + 60)); ms(50); shot("4-moving"); up();
        let s = { let sp = &store.load().0.spaces[0]; (sp.bounds.x as i32, sp.bounds.y as i32) };
        check("items travel with the Space", s != (420, 60) && [(1, 0, 0), (4, 1, 0), (5, 2, 0), (2, 0, 1), (3, 2, 1)].iter().all(|&(n, a, b)| at(n) == Some(spot(s, a, b))), format!("{s:?} {:?} {:?} {:?} {:?}", at(1), at(2), at(3), at(4)));

        let e = (s.0 + 257, s.1 + 120); down(e); go(e, (e.0 - 150, e.1)); up();
        let w = store.load().0.spaces[0].bounds.w;
        check("resize stops at the outermost item", (8 + 3 * 78 + 8..256).contains(&(w as i32)), format!("{w}"));

        std::fs::rename(format!("{desk}probe1.txt"), format!("{desk}probe1.renamed.txt")).unwrap(); ms(7000);
        check("a renamed item keeps its cell", cells().iter().any(|i| i.0.contains("renamed") && (i.1, i.2) == (0, 0)), format!("{:?} {:?}", at(1), cells()));

        let from = grab(3); down(from); go(from, (250, 500)); up();
        check("dragged out of the Space", !cells().iter().any(|i| i.0 == "probe3") && at(3) != Some(spot(s, 2, 1)), format!("{:?} {:?}", at(3), cells()));

        _ = SetCursorPos(s.0 + 60, s.1 + 17); mouse(MOUSEEVENTF_MOVE); ms(400); shot("5-header-buttons");
        let w = store.load().0.spaces[0].bounds.w as i32;
        let del = (s.0 + w - 21, s.1 + 17); _ = SetCursorPos(del.0, del.1); mouse(MOUSEEVENTF_MOVE); ms(300); shot("6-delete-hot");
        down(del); mouse(MOUSEEVENTF_LEFTUP); ms(800); shot("7-delete-question"); key(VK_RETURN); ms(500);
        check("Enter keeps the Space", store.load().0.spaces.len() == 2, String::new());
        let edit = (s.0 + w - 49, s.1 + 17); down(edit); mouse(MOUSEEVENTF_LEFTUP); ms(800); shot("8-customize");
        key(VK_ESCAPE); ms(500);
        down(del); mouse(MOUSEEVENTF_LEFTUP); ms(800); key(VK_LEFT); ms(100); key(VK_RETURN); ms(800);
        check("Yes deletes it, and icons stay", store.load().0.spaces.len() == 1 && at(4) == Some(spot(s, 1, 0)), format!("{:?}", at(4)));
        shot("9-end");
        _ = app.kill();
        println!("--- log\n{}", std::fs::read_to_string(store.folder.join("diagnostics.log")).unwrap_or_default());
    }
    println!("{failed} failed");
    std::process::exit(failed.min(1));
}
