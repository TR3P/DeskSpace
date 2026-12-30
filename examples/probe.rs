#[cfg(windows)]
#[path = "../src/win/icons.rs"]
#[allow(dead_code)]
mod icons;
#[cfg(not(windows))]
fn main() {}
#[cfg(windows)]
fn main() -> windows::core::Result<()> {
    use std::{thread::sleep, time::{Duration, Instant}};
    use windows::core::w;
    use windows::Win32::Foundation::*;
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    use windows::Win32::UI::WindowsAndMessaging::*;
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let progman = FindWindowW(w!("Progman"), None)?;
        println!("progman {progman:?}");
        let mut host = progman;
        let mut view = FindWindowExW(Some(host), None, w!("SHELLDLL_DefView"), None);
        let mut worker = None;
        while view.is_err() {
            host = FindWindowExW(None, worker, w!("WorkerW"), None)?;
            view = FindWindowExW(Some(host), None, w!("SHELLDLL_DefView"), None);
            worker = Some(host);
        }
        let list = FindWindowExW(Some(view?), None, w!("SysListView32"), None)?;
        println!("list {list:?} visible {:?}", IsWindowVisible(list));
        let icons = icons::Icons::open(list)?;
        let show = |t: &str| -> windows::core::Result<Vec<icons::Item>> {
            let s = Instant::now();
            let items = icons.items()?;
            println!("{t}: {:?} in {:?}", icons.arrangement(), s.elapsed());
            for i in &items { println!("   {:?} selected={} {}", i.at, icons.is_selected(i), i.name.rsplit('\\').next().unwrap()); }
            Ok(items)
        };
        let items = show("start")?;
        let find = |v: &[icons::Item], n: &str| v.iter().position(|i| i.name.contains(n)).unwrap();
        let s = Instant::now();
        icons.place(&[(&items[find(&items, "probe1")], (433, 217)), (&items[find(&items, "probe2")], (533, 217))])?;
        println!("place took {:?}", s.elapsed());
        sleep(Duration::from_millis(300));
        let items = show("placed at 433,217 and 533,217")?;
        let s = Instant::now();
        for k in 0..60 { icons.place(&[(&items[find(&items, "probe1")], (433 + k, 217)), (&items[find(&items, "probe2")], (533 + k, 217))])?; }
        println!("60 moves of two took {:?}", s.elapsed());
        // A real drag of probe3, with the mouse.
        icons.place(&[(&items[find(&items, "probe3")], (433, 400))])?;
        sleep(Duration::from_millis(500));
        let items = show("before drag")?;
        let from = items[find(&items, "probe3")].at;
        let mouse = |f: MOUSE_EVENT_FLAGS| { SendInput(&[INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: f, ..Default::default() } } }], size_of::<INPUT>() as i32); };
        let state = |t: &str| {
            let tid = GetWindowThreadProcessId(list, None);
            let mut g = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
            _ = GetGUIThreadInfo(tid, &mut g);
            let mut n = [0u16; 64];
            GetClassNameW(g.hwndCapture, &mut n);
            let mut p = POINT::default();
            _ = GetCursorPos(&mut p);
            println!("{t}: capture {:?} {} flags {:?} cursor {p:?} under {:?}", g.hwndCapture, String::from_utf16_lossy(&n).trim_end_matches('\0'), g.flags, WindowFromPoint(p));
        };
        // Rubber band on empty desktop first.
        _ = SetCursorPos(700, 500); sleep(Duration::from_millis(100)); state("idle");
        mouse(MOUSEEVENTF_LEFTDOWN); sleep(Duration::from_millis(100)); state("band down");
        for k in 1..10 { _ = SetCursorPos(700 + k * 5, 500 + k * 5); mouse(MOUSEEVENTF_MOVE); sleep(Duration::from_millis(20)); }
        state("band moved"); mouse(MOUSEEVENTF_LEFTUP); sleep(Duration::from_millis(200));
        let c = (from.0 + 24, from.1 + 24);
        _ = SetCursorPos(c.0, c.1); sleep(Duration::from_millis(200));
        mouse(MOUSEEVENTF_LEFTDOWN); sleep(Duration::from_millis(150)); state("icon down");
        for k in 1..=30 { _ = SetCursorPos(c.0 + k * 5, c.1); mouse(MOUSEEVENTF_MOVE); sleep(Duration::from_millis(20)); if k == 5 { state("drag 5"); } }
        state("drag 30");
        let s = Instant::now();
        let items = show("during drag")?;
        icons.place(&[(&items[find(&items, "probe1")], (433, 60)), (&items[find(&items, "probe2")], (533, 60))])?;
        println!("place during drag {:?}", s.elapsed());
        sleep(Duration::from_millis(200));
        show("moved during drag")?;
        mouse(MOUSEEVENTF_LEFTUP); 
        for k in 0..6 { sleep(Duration::from_millis(30)); let i = icons.items()?; println!("  after up {}ms: {:?}", (k + 1) * 30, i[find(&i, "probe3")].at); }
        state("after drop");
        let items = show("dropped (cursor moved 150 right)")?;
        icons.place(&[(&items[find(&items, "probe3")], (601, 333))])?;
        sleep(Duration::from_millis(200));
        show("placed probe3 at 601,333")?;
    }
    Ok(())
}
