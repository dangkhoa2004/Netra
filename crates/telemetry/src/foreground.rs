//! Foreground window -> process sampling.

use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForegroundSample {
    pub pid: u32,
    pub exe_path: Option<String>,
}

/// Current foreground process. `None` when no window has focus (e.g. during
/// desktop switches, secure desktop/UAC, or the lock screen transition).
pub fn current() -> Option<ForegroundSample> {
    // SAFETY: no arguments; returns a possibly-null HWND.
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.is_invalid() {
        return None;
    }
    let mut pid = 0u32;
    // SAFETY: hwnd may be stale; the API then returns 0 and leaves pid at 0.
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if pid == 0 {
        return None;
    }
    Some(ForegroundSample {
        pid,
        exe_path: crate::process::image_path(pid),
    })
}

/// Shell / system foreground owners that are not "using an app".
/// LockApp.exe is the lock screen; it must never accrue usage.
pub fn is_non_app(exe_name: &str) -> bool {
    matches!(
        exe_name.to_ascii_lowercase().as_str(),
        "lockapp.exe"
            | "logonui.exe"
            | "consent.exe"
            | "searchhost.exe"
            | "shellexperiencehost.exe"
            | "startmenuexperiencehost.exe"
    )
}
