//! Asks this computer which games it knows. Only reads what launchers and Windows noted here.
use super::{from_wide, wide};
use deskspace_core::rules::Games;
use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::System::Registry::*;

pub fn read() -> Games {
    let mut games = Games::default();
    // Windows notes the apps that it takes for games, for its game bar.
    each_key(HKEY_CURRENT_USER, r"System\GameConfigStore\Children", |k| games.apps.extend(text(HKEY_CURRENT_USER, k, w!("MatchedExeFullPath"))));
    for (key, value) in [(r"SOFTWARE\WOW6432Node\GOG.com\Games", w!("path")), (r"SOFTWARE\WOW6432Node\Ubisoft\Launcher\Installs", w!("InstallDir"))] {
        each_key(HKEY_LOCAL_MACHINE, key, |k| games.folders.extend(text(HKEY_LOCAL_MACHINE, k, value)));
    }
    let data = std::env::var("ProgramData").unwrap_or_default();
    for file in std::fs::read_dir(format!(r"{data}\Epic\EpicGamesLauncher\Data\Manifests")).into_iter().flatten().flatten() {
        let place = std::fs::read(file.path()).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok());
        games.folders.extend(place.and_then(|v| Some(v.get("InstallLocation")?.as_str()?.to_string())));
    }
    for f in &mut games.folders {
        *f = f.replace('/', r"\");
    }
    // One for a whole drive would make everything there a game.
    games.folders.retain(|f| f.trim_end_matches('\\').len() > 3);
    games
}

fn each_key(root: HKEY, path: &str, mut f: impl FnMut(&str)) {
    let (wide_path, mut key) = (wide(path), HKEY::default());
    unsafe {
        if RegOpenKeyExW(root, PCWSTR(wide_path.as_ptr()), None, KEY_READ, &mut key).is_err() {
            return;
        }
        let mut names = Vec::new();
        for i in 0..5000 {
            let (mut name, mut len) = ([0u16; 256], 256);
            if RegEnumKeyExW(key, i, Some(PWSTR(name.as_mut_ptr())), &mut len, None, None, None, None).is_err() {
                break;
            }
            names.push(from_wide(&name));
        }
        _ = RegCloseKey(key);
        names.iter().for_each(|n| f(&format!(r"{path}\{n}")));
    }
}

fn text(root: HKEY, path: &str, value: PCWSTR) -> Option<String> {
    let (path, mut text, mut size) = (wide(path), [0u16; 1024], 2048);
    let read = unsafe { RegGetValueW(root, PCWSTR(path.as_ptr()), value, RRF_RT_REG_SZ, None, Some(text.as_mut_ptr() as _), Some(&mut size)) };
    read.is_ok().then(|| from_wide(&text)).filter(|t| !t.is_empty())
}
