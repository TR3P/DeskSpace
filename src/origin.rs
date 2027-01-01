//! Tells the items of the desktop from files elsewhere, which a Space only refers to.

fn is_path(name: &str) -> bool {
    name.starts_with(r"\\") || name.as_bytes().get(1) == Some(&b':') && name.as_bytes()[0].is_ascii_alphabetic()
}

/// Whether an item is an app from the list of the Start menu, which has no file.
pub fn is_app(name: &str) -> bool {
    name.get(..APPS.len()).is_some_and(|s| s.eq_ignore_ascii_case(APPS))
}

pub const APPS: &str = r"shell:AppsFolder\";

/// The folder that a path is in. None for a whole drive.
pub fn folder(path: &str) -> Option<&str> {
    path.trim_end_matches('\\').rsplit_once('\\').map(|p| p.0)
}

/// Whether an item is something that isn't on the desktop: a file, folder or drive, an app from the
/// Start menu, or what a Space shows by itself. `desktops` are the folders whose files Windows shows there.
pub fn is_outside(name: &str, desktops: &[String]) -> bool {
    if is_app(name) || name.contains('|') {
        return true;
    }
    let within = |f: &str| desktops.iter().any(|d| d.trim_end_matches('\\').to_lowercase() == f.to_lowercase());
    is_path(name) && !folder(name).is_some_and(within)
}

/// Whether a path is below a folder, such as the one for temporary files.
pub fn is_below(path: &str, dir: &str) -> bool {
    let dir = dir.trim_end_matches('\\').to_lowercase() + r"\";
    path.to_lowercase().starts_with(&dir)
}

/// Whether Windows keeps a deleted file there.
pub fn is_recycled(path: &str) -> bool {
    path.to_lowercase().contains(r"\$recycle.bin\")
}

/// The name of a file after a file or folder was renamed or moved: itself, or one that it is in.
pub fn follow(name: &str, from: &str, to: &str) -> Option<String> {
    let end = from.trim_end_matches('\\').len();
    let start = name.get(..end).filter(|s| s.to_lowercase() == from[..end].to_lowercase())?;
    let rest = &name[start.len()..];
    (rest.is_empty() || rest.starts_with('\\')).then(|| to.trim_end_matches('\\').to_string() + rest)
}

/// Whether a file is this one, or somewhere in it.
pub fn is_within(name: &str, path: &str) -> bool {
    follow(name, path, "").is_some()
}

/// Whether a name is that of a file, and not of something like the Recycle Bin.
pub fn is_file(name: &str) -> bool {
    is_path(name)
}

/// The folders that a file is in, from the closest one to the drive.
pub fn folders(path: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(folder(path), |p| folder(p)).filter(|p| !p.trim_start_matches('\\').is_empty())
}

/// The drive or server of a path. One that doesn't answer shouldn't hold up the others.
pub fn root(path: &str) -> String {
    let parts = path.trim_start_matches('\\').split('\\');
    parts.take(1).collect::<String>().to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_elsewhere_are_told_apart() {
        let desktops = [r"D:\OneDrive\Desktop".to_string(), r"C:\Users\Public\Desktop\".to_string()];
        let outside = |n: &str| is_outside(n, &desktops);
        for inside in [r"d:\onedrive\desktop\Steam.lnk", r"C:\Users\Public\Desktop\Steam.lnk", "::{645FF040-5081-101B-9F08-00AA002F954E}", ""] {
            assert!(!outside(inside), "{inside}");
        }
        for elsewhere in [r"D:\OneDrive\Desktop\folder\a.txt", r"D:\OneDrive\Desktop", r"C:\", r"\\server\share\a.txt", r"C:\Users\Öl\Bild.png"] {
            assert!(outside(elsewhere), "{elsewhere}");
        }
    }

    #[test]
    fn files_are_followed() {
        let to = |n: &str, from: &str, to: &str| follow(n, from, to);
        assert_eq!(to(r"C:\a\x.txt", r"c:\A\X.txt", r"C:\b\y.txt").as_deref(), Some(r"C:\b\y.txt"));
        assert_eq!(to(r"C:\a\b\x.txt", r"C:\a", r"D:\n").as_deref(), Some(r"D:\n\b\x.txt"));
        assert_eq!(to(r"C:\ab\x.txt", r"C:\a", r"D:\n"), None);
        assert_eq!(to(r"C:\Öl", r"C:\Ö", "x"), None);
        assert_eq!(to(r"C:\a", r"C:\a\b", "x"), None);
        assert!(is_within(r"E:\a\b.txt", r"E:\") && is_within(r"E:\a", r"e:\A") && !is_within(r"E:\a", r"F:\"));
        assert_eq!(folders(r"C:\a\b\c.txt").collect::<Vec<_>>(), [r"C:\a\b", r"C:\a", "C:"]);
    }

    #[test]
    fn places_are_told_apart() {
        assert!(is_below(r"C:\Temp\x\a.png", r"c:\temp\"));
        assert!(!is_below(r"C:\Temporary\a.png", r"C:\Temp"));
        assert!(is_recycled(r"C:\$Recycle.Bin\S-1-5\$R1.txt") && !is_recycled(r"C:\a.txt"));
        assert_eq!((root(r"\\Server\share\a"), root(r"D:\a")), ("server".into(), "d:".into()));
        assert_eq!((folder(r"D:\a\b"), folder(r"D:\")), (Some(r"D:\a"), None));
    }
}
