//! Starts the app at sign-in through Task Scheduler.
use windows::core::{w, Error, Interface, Result, BSTR, HRESULT, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, LocalFree, ERROR_FILE_NOT_FOUND, E_FAIL, HANDLE, HLOCAL};
use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows::Win32::Security::{GetTokenInformation, TokenUser, TOKEN_QUERY, TOKEN_USER};
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, VS_FIXEDFILEINFO};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::System::Registry::*;
use windows::Win32::System::TaskScheduler::*;
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::Win32::System::Variant::VARIANT;

/// Task Scheduler's scale runs from 0 (highest) to 10. Its default, 7, is below normal.
const PRIORITY: u32 = 4;
const ARGUMENTS: &str = "--startup";
const RUN_KEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const RUN_VALUE: PCWSTR = w!("DeskSpace");

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    pub enabled: bool,
    /// Whether an entry from before Desk Space used Task Scheduler is still there.
    pub legacy: bool,
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn executable() -> Result<String> {
    Ok(std::env::current_exe().map_err(Error::from)?.to_string_lossy().into_owned())
}

/// The security ID of the current user, such as `S-1-5-21-...`.
pub fn user_sid() -> Result<String> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)?;
        // Aligned for the structure at the start of the buffer.
        let mut buf = [0u64; 32];
        let mut len = 0;
        let read = GetTokenInformation(token, TokenUser, Some(buf.as_mut_ptr() as _), size_of_val(&buf) as u32, &mut len);
        _ = CloseHandle(token);
        read?;
        let mut text = PWSTR::null();
        ConvertSidToStringSidW((*(buf.as_ptr() as *const TOKEN_USER)).User.Sid, &mut text)?;
        let sid = text.to_string().unwrap_or_default();
        LocalFree(Some(HLOCAL(text.0 as _)));
        Ok(sid)
    }
}

/// Each Windows account gets its own task, since the root folder is shared. The .NET releases
/// used the same name.
fn task_name(sid: &str) -> BSTR {
    BSTR::from(format!("DeskSpace-{sid}"))
}

fn task_xml(exe: &str, sid: &str) -> String {
    let folder = escape(exe.rsplit_once('\\').map_or("", |p| p.0));
    let exe = escape(exe);
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Description>Shows your Desk Space panels when you sign in.</Description></RegistrationInfo>
  <Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{sid}</UserId></LogonTrigger></Triggers>
  <Principals><Principal id="DeskSpaceUser">
    <UserId>{sid}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel>
  </Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>{PRIORITY}</Priority>
  </Settings>
  <Actions Context="DeskSpaceUser"><Exec>
    <Command>{exe}</Command><Arguments>{ARGUMENTS}</Arguments><WorkingDirectory>{folder}</WorkingDirectory>
  </Exec></Actions>
</Task>"#
    )
}

struct Tasks {
    folder: ITaskFolder,
    name: BSTR,
    sid: String,
}

impl Tasks {
    unsafe fn open() -> Result<Self> {
        let service: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        let none = VARIANT::default();
        service.Connect(&none, &none, &none, &none)?;
        let sid = user_sid()?;
        Ok(Self { folder: service.GetFolder(&BSTR::from("\\"))?, name: task_name(&sid), sid })
    }

    unsafe fn find(&self) -> Result<Option<IRegisteredTask>> {
        match self.folder.GetTask(&self.name) {
            Ok(t) => Ok(Some(t)),
            Err(e) if e.code() == ERROR_FILE_NOT_FOUND.to_hresult() => Ok(None),
            Err(e) => Err(e),
        }
    }

    unsafe fn register(&self, xml: &BSTR) -> Result<()> {
        let none = VARIANT::default();
        let flags = TASK_CREATE_OR_UPDATE.0;
        self.folder.RegisterTask(&self.name, xml, flags, &none, &none, TASK_LOGON_INTERACTIVE_TOKEN, &none)?;
        Ok(())
    }

    /// The file that the task starts, and its arguments. None while the task is off.
    unsafe fn command(&self) -> Result<Option<(String, String)>> {
        let Some(task) = self.find()? else { return Ok(None) };
        if !task.Enabled()?.as_bool() {
            return Ok(None);
        }
        let action: IExecAction = task.Definition()?.Actions()?.get_Item(1)?.cast()?;
        let (mut path, mut arguments) = (BSTR::new(), BSTR::new());
        action.Path(&mut path)?;
        action.Arguments(&mut arguments)?;
        Ok(Some((path.to_string().trim_matches('"').into(), arguments.to_string())))
    }

    /// Whether the task is on and starts this copy of the app.
    unsafe fn starts_this_app(&self) -> Result<bool> {
        let same = |a: &str, b: &str| a.to_lowercase() == b.to_lowercase();
        let exe = executable()?;
        Ok(self.command()?.is_some_and(|(path, arguments)| same(&path, &exe) && same(&arguments, ARGUMENTS)))
    }
}

/// The version of a program, from its file.
fn version(path: &str) -> Option<(u32, u32)> {
    let path = super::wide(path);
    let path = PCWSTR(path.as_ptr());
    unsafe {
        let mut data = vec![0u8; GetFileVersionInfoSizeW(path, None) as usize];
        GetFileVersionInfoW(path, None, data.len() as u32, data.as_mut_ptr() as _).ok()?;
        let (mut info, mut len) = (std::ptr::null_mut(), 0);
        let found = VerQueryValueW(data.as_ptr() as _, w!("\\"), &mut info, &mut len).as_bool();
        let info = (found && len as usize >= size_of::<VS_FIXEDFILEINFO>()).then(|| (info as *const VS_FIXEDFILEINFO).read_unaligned())?;
        Some((info.dwFileVersionMS, info.dwFileVersionLS))
    }
}

/// Lets the task start this copy if it starts an older version, or a file that is gone. Each release has
/// its version in the file name. Never turns the setting on, and leaves a newer or equal version alone.
pub fn follow_update() -> Result<()> {
    unsafe {
        _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Some((path, _)) = Tasks::open()?.command()? else { return Ok(()) };
        let gone = matches!(std::path::Path::new(&path).try_exists(), Ok(false));
        let exe = executable()?;
        if gone || version(&path).zip(version(&exe)).is_some_and(|(theirs, ours)| theirs < ours) {
            set(true)?;
            super::log::add("Start with Windows now starts this version.");
        }
        Ok(())
    }
}

unsafe fn legacy_command() -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut size = size_of_val(&buf) as u32;
    RegGetValueW(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as _), Some(&mut size))
        .is_ok()
        .then(|| super::from_wide(&buf))
}

/// Reads the setting. Call it on a thread of its own, because Task Scheduler can be slow.
pub fn read() -> Result<State> {
    unsafe {
        _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let legacy = legacy_command();
        let old = format!("\"{}\" {ARGUMENTS}", executable()?).to_lowercase();
        let enabled = Tasks::open()?.starts_this_app()? || legacy.as_ref().is_some_and(|l| l.to_lowercase() == old);
        Ok(State { enabled, legacy: legacy.is_some() })
    }
}

/// Creates or removes the sign-in task, and retires an older entry. Call it on a thread of its own.
pub fn set(enabled: bool) -> Result<()> {
    unsafe {
        _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let tasks = Tasks::open()?;
        let previous = tasks.find()?;
        if enabled {
            let previous = previous.map(|t| t.Xml()).transpose()?;
            let replaced = tasks.register(&BSTR::from(task_xml(&executable()?, &tasks.sid))).and_then(|()| {
                let works = tasks.starts_this_app()?;
                works.then_some(()).ok_or_else(|| Error::new(E_FAIL, "The new task could not be checked."))
            });
            if let Err(e) = replaced {
                let undone = match &previous {
                    Some(xml) => tasks.register(xml),
                    None => tasks.find()?.map_or(Ok(()), |_| tasks.folder.DeleteTask(&tasks.name, 0)),
                };
                if let Err(u) = undone {
                    super::log::add(&format!("The previous startup task was not put back: {u}"));
                }
                return Err(e);
            }
        } else if previous.is_some() {
            tasks.folder.DeleteTask(&tasks.name, 0)?;
        }
        // Only now, so that a failure above can't leave the app without any startup entry.
        match RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE) {
            e if e.is_err() && e != ERROR_FILE_NOT_FOUND => Err(Error::from_hresult(HRESULT::from_win32(e.0))),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn task_starts_the_exe_at_normal_priority() {
        let xml = task_xml(r"C:\Tools & more\DeskSpace.exe", "S-1-5-21-1");
        assert!(xml.contains(r"<Command>C:\Tools &amp; more\DeskSpace.exe</Command><Arguments>--startup</Arguments>"));
        assert!(xml.contains(r"<WorkingDirectory>C:\Tools &amp; more</WorkingDirectory>"));
        assert!(xml.contains("<Priority>4</Priority>"));
        assert!(user_sid().unwrap().starts_with("S-1-"));
    }
}
