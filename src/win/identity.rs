//! Recognizes a file after it was renamed or moved, by the number that Windows gave it on its drive.
//! Files are only asked for that number. They are not read, and not downloaded from a cloud.
use super::{from_wide, wide};
use deskspace_core::layout::Source;
use deskspace_core::origin;
use windows::core::{Owned, Result, PCWSTR};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::*;

/// Files on such a drive keep their number. On others, like most USB sticks, it can change any time.
const BY_NUMBER: u32 = 0x0100_0000;

unsafe fn open(path: &str) -> Result<Owned<HANDLE>> {
    let path = wide(path);
    let share = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
    // For a link, this is about the link.
    let flags = FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT;
    CreateFileW(PCWSTR(path.as_ptr()), FILE_READ_ATTRIBUTES.0, share, None, OPEN_EXISTING, flags, None).map(|h| Owned::new(h))
}

unsafe fn read(file: HANDLE) -> Result<FILE_ID_INFO> {
    let mut info = FILE_ID_INFO::default();
    GetFileInformationByHandleEx(file, FileIdInfo, &mut info as *mut _ as _, size_of::<FILE_ID_INFO>() as u32)?;
    Ok(info)
}

/// How to recognize a file later. The number is empty if its drive has none that lasts.
pub fn of(name: &str) -> Option<Source> {
    unsafe {
        let file = open(name).ok()?;
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        GetFileInformationByHandle(*file, &mut info).ok()?;
        let mut flags = 0;
        _ = GetVolumeInformationByHandleW(*file, None, None, None, Some(&mut flags), None);
        let id = read(*file).ok().filter(|_| flags & BY_NUMBER != 0);
        let id = id.map(|i| format!("{:016x}-{:032x}", i.VolumeSerialNumber, u128::from_le_bytes(i.FileId.Identifier)));
        let folder = info.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0;
        Some(Source { name: name.into(), id: id.unwrap_or_default(), folder })
    }
}

/// Where a file is now that was at `name` before. None if it was deleted, or is on another drive.
pub fn whereabouts(name: &str, id: &str) -> Option<String> {
    let (volume, number) = id.split_once('-')?;
    let (volume, number) = (u64::from_str_radix(volume, 16).ok()?, u128::from_str_radix(number, 16).ok()?);
    let drive = origin::folders(name).last().filter(|d| d.ends_with(':'))?;
    unsafe {
        let drive = open(&format!("{drive}\\")).ok()?;
        // Another drive can have the same letter now.
        if read(*drive).ok()?.VolumeSerialNumber != volume {
            return None;
        }
        let wanted = FILE_ID_DESCRIPTOR {
            dwSize: size_of::<FILE_ID_DESCRIPTOR>() as u32,
            Type: ExtendedFileIdType,
            Anonymous: FILE_ID_DESCRIPTOR_0 { ExtendedFileId: FILE_ID_128 { Identifier: number.to_le_bytes() } },
        };
        let share = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
        let flags = FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT;
        let file = Owned::new(OpenFileById(*drive, &wanted, FILE_READ_ATTRIBUTES.0, share, None, flags).ok()?);
        let mut path = vec![0u16; 1024];
        let mut length = GetFinalPathNameByHandleW(*file, &mut path, VOLUME_NAME_DOS) as usize;
        if length > path.len() {
            path = vec![0; length + 1];
            length = GetFinalPathNameByHandleW(*file, &mut path, VOLUME_NAME_DOS) as usize;
        }
        if length == 0 || length > path.len() {
            return None;
        }
        let path = from_wide(&path);
        let path = path.strip_prefix(r"\\?\").filter(|p| !p.starts_with("UNC"))?;
        (path != name && !origin::is_recycled(path)).then(|| path.to_string())
    }
}
