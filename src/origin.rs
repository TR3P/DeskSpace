//! Tells the items of the desktop from files elsewhere, which a Space only refers to.

fn is_path(name: &str) -> bool {
    name.starts_with(r"\\") || name.as_bytes().get(1) == Some(&b':') && name.as_bytes()[0].is_ascii_alphabetic()
}

/// The folder that a path is in. None for a whole drive.
pub fn folder(path: &str) -> Option<&str> {
    path.trim_end_matches('\\').rsplit_once('\\').map(|p| p.0)
}

/// Whether an item is a file, folder or drive that isn't on the desktop. `desktops` are the folders
/// whose files Windows shows there.
pub fn is_outside(name: &str, desktops: &[String]) -> bool {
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
    fn places_are_told_apart() {
        assert!(is_below(r"C:\Temp\x\a.png", r"c:\temp\"));
        assert!(!is_below(r"C:\Temporary\a.png", r"C:\Temp"));
        assert!(is_recycled(r"C:\$Recycle.Bin\S-1-5\$R1.txt") && !is_recycled(r"C:\a.txt"));
        assert_eq!((root(r"\\Server\share\a"), root(r"D:\a")), ("server".into(), "d:".into()));
        assert_eq!((folder(r"D:\a\b"), folder(r"D:\")), (Some(r"D:\a"), None));
    }
}
