//! Process image-path resolution.

use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::core::PWSTR;

/// Full Win32 image path of `pid`, or `None` when the process has exited or is
/// protected beyond `PROCESS_QUERY_LIMITED_INFORMATION` (e.g. System, PID 4).
pub fn image_path(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    // SAFETY: OpenProcess has no pointer arguments; the returned handle is
    // closed below on every path.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    // SAFETY: `buf` is a valid writable buffer of `len` u16s and outlives the call.
    let res = unsafe {
        QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
    };
    // SAFETY: handle was returned by OpenProcess and is closed exactly once.
    let _ = unsafe { CloseHandle(handle) };
    res.ok()?;
    Some(String::from_utf16_lossy(&buf[..len as usize]))
}

/// File name component of an image path (`C:\x\chrome.exe` -> `chrome.exe`).
pub fn exe_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exe_name_strips_directories() {
        assert_eq!(
            exe_name(r"C:\Program Files\Google\chrome.exe"),
            "chrome.exe"
        );
        assert_eq!(exe_name("chrome.exe"), "chrome.exe");
    }

    #[test]
    fn current_process_resolves() {
        let p = image_path(std::process::id()).expect("own process must resolve");
        assert!(p.to_ascii_lowercase().ends_with(".exe"));
    }

    #[test]
    fn pid_zero_is_none() {
        assert!(image_path(0).is_none());
    }
}
