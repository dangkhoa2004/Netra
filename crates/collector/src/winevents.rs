//! Event-driven system notifications on a dedicated message-loop thread.
//!
//! * `SetWinEventHook(EVENT_SYSTEM_FOREGROUND)` — foreground switches, so
//!   sessions change at the switch instead of on the next 1 s sample.
//! * `WTSRegisterSessionNotification` — lock/unlock, console/remote
//!   disconnect/reconnect (fast user switching, RDP).
//! * `WM_POWERBROADCAST` — suspend/resume. Delivered only to top-level
//!   windows, hence a hidden (never shown) top-level window rather than a
//!   message-only one. Modern Standby (S0ix) may not send suspend; the
//!   lock/idle path and the sample-gap check cover it.
//! * `WM_QUERYENDSESSION`/`WM_ENDSESSION` — logoff/shutdown flush.

use std::sync::OnceLock;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::RemoteDesktop::{
    NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification,
};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SysEvent {
    Foreground,
    Locked,
    Unlocked,
    Suspend,
    Resume,
    EndSession,
}

type Callback = Box<dyn Fn(SysEvent) + Send + Sync>;
static CALLBACK: OnceLock<Callback> = OnceLock::new();

fn emit(e: SysEvent) {
    if let Some(cb) = CALLBACK.get() {
        cb(e);
    }
}

// WTS_SESSION_* and PBT_* values (winuser.h / wtsapi32.h).
const WTS_CONSOLE_CONNECT: usize = 0x1;
const WTS_CONSOLE_DISCONNECT: usize = 0x2;
const WTS_REMOTE_CONNECT: usize = 0x3;
const WTS_REMOTE_DISCONNECT: usize = 0x4;
const WTS_SESSION_LOCK: usize = 0x7;
const WTS_SESSION_UNLOCK: usize = 0x8;
const PBT_APMSUSPEND: usize = 0x4;
const PBT_APMRESUMESUSPEND: usize = 0x7;
const PBT_APMRESUMEAUTOMATIC: usize = 0x12;

/// Pure mapping, unit tested.
pub fn map_message(msg: u32, wparam: usize) -> Option<SysEvent> {
    match (msg, wparam) {
        (
            WM_WTSSESSION_CHANGE,
            WTS_SESSION_LOCK | WTS_CONSOLE_DISCONNECT | WTS_REMOTE_DISCONNECT,
        ) => Some(SysEvent::Locked),
        (WM_WTSSESSION_CHANGE, WTS_SESSION_UNLOCK | WTS_CONSOLE_CONNECT | WTS_REMOTE_CONNECT) => {
            Some(SysEvent::Unlocked)
        }
        (WM_POWERBROADCAST, PBT_APMSUSPEND) => Some(SysEvent::Suspend),
        (WM_POWERBROADCAST, PBT_APMRESUMESUSPEND | PBT_APMRESUMEAUTOMATIC) => {
            Some(SysEvent::Resume)
        }
        (WM_ENDSESSION, w) if w != 0 => Some(SysEvent::EndSession),
        _ => None,
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if let Some(e) = map_message(msg, wp.0) {
        emit(e); // EndSession: the callback blocks until data is flushed.
    }
    match msg {
        WM_POWERBROADCAST | WM_QUERYENDSESSION => LRESULT(1),
        // SAFETY: forwarding the unmodified message to the default procedure.
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}

unsafe extern "system" fn on_win_event(
    _: HWINEVENTHOOK,
    _: u32,
    _: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    emit(SysEvent::Foreground);
}

/// Starts the listener thread. `cb` runs on that thread; keep it short
/// (it should just post into the engine's channel).
pub fn spawn(cb: impl Fn(SysEvent) + Send + Sync + 'static) -> anyhow::Result<()> {
    CALLBACK
        .set(Box::new(cb))
        .map_err(|_| anyhow::anyhow!("event listener already started"))?;
    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<(), String>>();
    std::thread::Builder::new()
        .name("netra-winevents".into())
        .spawn(move || {
            // SAFETY: standard window-class registration / creation / message
            // loop on this thread; all pointers passed are valid for the calls.
            unsafe {
                let setup = (|| -> windows::core::Result<HWND> {
                    let hinst = GetModuleHandleW(None)?;
                    let class = w!("NetraCollectorEvents");
                    let wc = WNDCLASSW {
                        lpfnWndProc: Some(wndproc),
                        hInstance: hinst.into(),
                        lpszClassName: class,
                        ..Default::default()
                    };
                    if RegisterClassW(&wc) == 0 {
                        return Err(windows::core::Error::from_win32());
                    }
                    // Hidden top-level window: never passed to ShowWindow.
                    let hwnd = CreateWindowExW(
                        WINDOW_EX_STYLE(0),
                        class,
                        w!("Netra Collector"),
                        WS_OVERLAPPED,
                        0,
                        0,
                        0,
                        0,
                        None,
                        None,
                        Some(hinst.into()),
                        None,
                    )?;
                    WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION)?;
                    let hook = SetWinEventHook(
                        EVENT_SYSTEM_FOREGROUND,
                        EVENT_SYSTEM_FOREGROUND,
                        None,
                        Some(on_win_event),
                        0,
                        0,
                        WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                    );
                    if hook.is_invalid() {
                        return Err(windows::core::Error::from_win32());
                    }
                    Ok(hwnd)
                })();
                match setup {
                    Ok(_) => {
                        let _ = ready_tx.send(Ok(()));
                    }
                    Err(e) => {
                        let _ = ready_tx.send(Err(e.to_string()));
                        return;
                    }
                }
                let mut msg = MSG::default();
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        })?;
    match ready_rx.recv() {
        Ok(Ok(())) => Ok(()),
        Ok(Err(e)) => anyhow::bail!("event listener setup failed: {e}"),
        Err(_) => anyhow::bail!("event listener thread exited during setup"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_session_and_power_messages() {
        assert_eq!(
            map_message(WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK),
            Some(SysEvent::Locked)
        );
        assert_eq!(
            map_message(WM_WTSSESSION_CHANGE, WTS_REMOTE_DISCONNECT),
            Some(SysEvent::Locked)
        );
        assert_eq!(
            map_message(WM_WTSSESSION_CHANGE, WTS_SESSION_UNLOCK),
            Some(SysEvent::Unlocked)
        );
        assert_eq!(
            map_message(WM_POWERBROADCAST, PBT_APMSUSPEND),
            Some(SysEvent::Suspend)
        );
        assert_eq!(
            map_message(WM_POWERBROADCAST, PBT_APMRESUMEAUTOMATIC),
            Some(SysEvent::Resume)
        );
        assert_eq!(map_message(WM_ENDSESSION, 0), None); // shutdown cancelled
        assert_eq!(map_message(WM_ENDSESSION, 1), Some(SysEvent::EndSession));
    }
}
