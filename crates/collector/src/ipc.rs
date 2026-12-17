//! Local IPC: a named pipe carrying one JSON request line and one JSON
//! response line per connection.
//!
//! Security:
//! * DACL grants access to the current user's SID only (`D:P(A;;GA;;;<sid>)`);
//!   the default pipe DACL would give Everyone read access.
//! * `PIPE_REJECT_REMOTE_CLIENTS` — no SMB/network access.
//! * `FILE_FLAG_FIRST_PIPE_INSTANCE` — fail if another process already owns
//!   the name (squatting) instead of silently sharing it.
//! * Clients connect with `SECURITY_IDENTIFICATION` so a rogue server cannot
//!   impersonate them.
//! * Requests are a closed enum (no SQL, paths or shell); size capped at 4 KiB.

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::*;
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{
    GetTokenInformation, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER,
    TokenUser,
};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Pipes::*;
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::{HSTRING, PWSTR};

const MAX_MSG: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Request {
    Status,
    Live,
    Pause,
    Resume,
    ReloadSettings,
    Shutdown,
    /// Keys must be on the allow-list in `config::validate_setting`.
    SetSettings {
        values: std::collections::BTreeMap<String, String>,
    },
    ClearData {
        scope: netra_storage::ClearScope,
    },
    /// Online backup into `%LOCALAPPDATA%\Netra\backups` (fixed location).
    Backup,
    MarkAlertsRead,
}

pub fn parse_request(line: &str) -> Result<Request, String> {
    if line.len() > MAX_MSG {
        return Err("request too large".into());
    }
    serde_json::from_str(line.trim()).map_err(|e| format!("invalid request: {e}"))
}

pub fn current_user_sid() -> anyhow::Result<String> {
    // SAFETY: token handle closed below; buffer is u64-aligned and sized by
    // the first GetTokenInformation call; the SID string is LocalFree'd.
    unsafe {
        let mut tok = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut tok)?;
        let mut len = 0u32;
        let _ = GetTokenInformation(tok, TokenUser, None, 0, &mut len);
        let mut buf = vec![0u64; (len as usize).div_ceil(8)];
        let r = GetTokenInformation(tok, TokenUser, Some(buf.as_mut_ptr().cast()), len, &mut len);
        let _ = CloseHandle(tok);
        r?;
        let user = &*(buf.as_ptr() as *const TOKEN_USER);
        let mut s = PWSTR::null();
        ConvertSidToStringSidW(user.User.Sid, &mut s)?;
        let out = s.to_string()?;
        let _ = LocalFree(Some(HLOCAL(s.0.cast())));
        Ok(out)
    }
}

pub fn pipe_name() -> anyhow::Result<String> {
    Ok(format!(r"\\.\pipe\Netra.Collector.{}", current_user_sid()?))
}

fn read_line(h: HANDLE) -> anyhow::Result<String> {
    let mut out = Vec::new();
    let mut buf = [0u8; 512];
    loop {
        let mut n = 0u32;
        // SAFETY: buf is valid for writes of its length; h is an open pipe.
        unsafe { ReadFile(h, Some(&mut buf), Some(&mut n), None) }?;
        if n == 0 {
            break;
        }
        out.extend_from_slice(&buf[..n as usize]);
        if out.contains(&b'\n') || out.len() > MAX_MSG {
            break;
        }
    }
    let line = out.split(|&b| b == b'\n').next().unwrap_or_default();
    Ok(String::from_utf8_lossy(line).into_owned())
}

fn write_line(h: HANDLE, s: &str) -> anyhow::Result<()> {
    let mut data = s.as_bytes().to_vec();
    data.push(b'\n');
    let mut n = 0u32;
    // SAFETY: data is valid for reads; h is an open pipe.
    unsafe { WriteFile(h, Some(&data), Some(&mut n), None) }?;
    Ok(())
}

/// Creates the pipe (failing fast if the name is taken) and serves requests
/// on a background thread. `handle` maps a request to a JSON response.
pub fn serve(handle: impl Fn(Request) -> serde_json::Value + Send + 'static) -> anyhow::Result<()> {
    let name = HSTRING::from(pipe_name()?);
    // Explicit Medium integrity label: an elevated (High IL) collector stays
    // reachable by the normal, unelevated UI of the same user.
    let sddl = HSTRING::from(format!(
        "D:P(A;;GA;;;{})S:(ML;;NW;;;ME)",
        current_user_sid()?
    ));
    let mut psd = PSECURITY_DESCRIPTOR::default();
    // SAFETY: sddl is a valid NUL-terminated string; psd receives a
    // LocalAlloc'd descriptor that lives for the whole process (the pipe
    // handle is reused for every client, so it is never freed).
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(&sddl, SDDL_REVISION_1, &mut psd, None)
    }?;
    let sa = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: psd.0,
        bInheritHandle: false.into(),
    };
    // SAFETY: name/sa valid for the call. One instance, reused per client.
    let pipe = unsafe {
        CreateNamedPipeW(
            &name,
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            MAX_MSG as u32 * 16,
            MAX_MSG as u32,
            0,
            Some(&sa),
        )
    };
    if pipe.is_invalid() {
        anyhow::bail!(
            "cannot create IPC pipe (already in use?): {}",
            windows::core::Error::from_win32()
        );
    }
    let raw = pipe.0 as isize; // HANDLE is !Send; the thread becomes its sole owner.
    std::thread::Builder::new()
        .name("netra-ipc".into())
        .spawn(move || {
            let pipe = HANDLE(raw as *mut _);
            loop {
                // SAFETY: pipe is a valid server handle owned by this thread.
                let connected = unsafe { ConnectNamedPipe(pipe, None) };
                if let Err(e) = connected
                    && e.code() != ERROR_PIPE_CONNECTED.to_hresult()
                {
                    tracing::warn!(error = %e, "ConnectNamedPipe failed");
                    std::thread::sleep(std::time::Duration::from_millis(200));
                    continue;
                }
                let resp = match read_line(pipe) {
                    Ok(line) => match parse_request(&line) {
                        Ok(req) => handle(req),
                        Err(e) => serde_json::json!({ "ok": false, "error": e }),
                    },
                    Err(e) => serde_json::json!({ "ok": false, "error": e.to_string() }),
                };
                if let Err(e) = write_line(pipe, &resp.to_string()) {
                    tracing::debug!(error = %e, "IPC client went away before reply");
                }
                // SAFETY: flush + disconnect the same valid handle before reuse.
                unsafe {
                    let _ = FlushFileBuffers(pipe);
                    let _ = DisconnectNamedPipe(pipe);
                }
            }
        })?;
    Ok(())
}

/// Client side: send one request, return the raw JSON response.
pub fn request(req: Request) -> anyhow::Result<String> {
    let name = HSTRING::from(pipe_name()?);
    let mut waited = false;
    let h = loop {
        // SAFETY: name valid; SECURITY_IDENTIFICATION limits impersonation.
        let r = unsafe {
            CreateFileW(
                &name,
                (GENERIC_READ | GENERIC_WRITE).0,
                FILE_SHARE_NONE,
                None,
                OPEN_EXISTING,
                FILE_FLAGS_AND_ATTRIBUTES(SECURITY_SQOS_PRESENT.0 | SECURITY_IDENTIFICATION.0),
                None,
            )
        };
        match r {
            Ok(h) => break h,
            Err(e) if e.code() == ERROR_PIPE_BUSY.to_hresult() && !waited => {
                waited = true;
                // SAFETY: name valid.
                let _ = unsafe { WaitNamedPipeW(&name, 2000) };
            }
            Err(e) if e.code() == ERROR_FILE_NOT_FOUND.to_hresult() => {
                anyhow::bail!("collector is not running")
            }
            Err(e) => return Err(e.into()),
        }
    };
    let res = write_line(h, &serde_json::to_string(&req)?).and_then(|_| read_line(h));
    // SAFETY: h opened above, closed once.
    unsafe {
        let _ = CloseHandle(h);
    }
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_known_commands_only() {
        assert_eq!(parse_request(r#"{"cmd":"pause"}"#), Ok(Request::Pause));
        assert_eq!(parse_request("{\"cmd\":\"live\"}\r"), Ok(Request::Live));
        assert!(parse_request(r#"{"cmd":"exec","arg":"calc"}"#).is_err());
        assert!(parse_request("not json").is_err());
        assert!(parse_request(&"x".repeat(5000)).is_err());
        assert!(matches!(
            parse_request(r#"{"cmd":"clear_data","scope":"connections"}"#),
            Ok(Request::ClearData { .. })
        ));
        assert!(parse_request(r#"{"cmd":"clear_data","scope":"settings"}"#).is_err());
    }

    #[test]
    fn sid_resolves() {
        assert!(current_user_sid().unwrap().starts_with("S-1-5-"));
    }
}
