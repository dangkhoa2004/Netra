//! Input-idle detection via GetLastInputInfo. Only the timestamp of the last
//! input is read; no key or mouse event content is ever observed.

use std::time::Duration;
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

/// Time since the last keyboard/mouse input in this session.
pub fn idle_duration() -> Option<Duration> {
    let mut info = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    // SAFETY: `info` is a correctly sized LASTINPUTINFO.
    if !unsafe { GetLastInputInfo(&mut info) }.as_bool() {
        return None;
    }
    // SAFETY: no arguments.
    let now = unsafe { GetTickCount() };
    Some(Duration::from_millis(idle_ms(now, info.dwTime) as u64))
}

/// 32-bit tick difference, correct across the ~49.7 day wrap.
pub fn idle_ms(now_tick: u32, last_input_tick: u32) -> u32 {
    now_tick.wrapping_sub(last_input_tick)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_tick_wrap() {
        assert_eq!(idle_ms(5, u32::MAX - 4), 10);
        assert_eq!(idle_ms(1000, 400), 600);
    }
}
