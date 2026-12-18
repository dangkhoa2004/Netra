//! Optional elevated collector via Windows Task Scheduler.
//!
//! Per-app traffic and DNS evidence need an ETW session, which Windows only
//! grants to administrators. Instead of elevating the UI, the user can opt in
//! (one UAC prompt) to a logon task that runs *only the collector* with
//! highest privileges. The task is defined in XML so it:
//! * starts at logon of this user only (InteractiveToken, no stored password),
//! * keeps running on battery and has no 72 h execution limit,
//! * restarts up to 3 times, 1 minute apart, if the collector crashes.

use std::os::windows::process::CommandExt;
use std::process::Command;

pub const TASK_NAME: &str = r"Netra\Collector";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn task_xml(exe: &str, user_sid: &str) -> String {
    let exe = xml_escape(exe);
    let sid = xml_escape(user_sid);
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Description>Netra collector with permission to read Windows network events (per-app traffic, DNS evidence). Data stays on this PC.</Description></RegistrationInfo>
  <Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{sid}</UserId></LogonTrigger></Triggers>
  <Principals><Principal id="Author"><UserId>{sid}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>true</AllowHardTerminate>
    <StartWhenAvailable>true</StartWhenAvailable>
    <RunOnlyIfNetworkAvailable>false</RunOnlyIfNetworkAvailable>
    <IdleSettings><StopOnIdleEnd>false</StopOnIdleEnd><RestartOnIdle>false</RestartOnIdle></IdleSettings>
    <AllowStartOnDemand>true</AllowStartOnDemand>
    <Enabled>true</Enabled>
    <Hidden>false</Hidden>
    <RunOnlyIfIdle>false</RunOnlyIfIdle>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>7</Priority>
    <RestartOnFailure><Interval>PT1M</Interval><Count>3</Count></RestartOnFailure>
  </Settings>
  <Actions Context="Author"><Exec><Command>{exe}</Command><Arguments>run</Arguments></Exec></Actions>
</Task>"#
    )
}

fn schtasks(args: &[&str]) -> std::io::Result<std::process::Output> {
    Command::new("schtasks.exe")
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
}

/// Whether the task exists (works unelevated).
pub fn installed() -> bool {
    schtasks(&["/Query", "/TN", TASK_NAME])
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Starts the task now (no UAC prompt once installed).
pub fn run_now() -> anyhow::Result<()> {
    let o = schtasks(&["/Run", "/TN", TASK_NAME])?;
    anyhow::ensure!(
        o.status.success(),
        "schtasks /Run failed: {}",
        String::from_utf8_lossy(&o.stderr).trim()
    );
    Ok(())
}

/// Must be called from an elevated process (the UI requests it via UAC).
pub fn install(exe: &std::path::Path) -> anyhow::Result<()> {
    let sid = crate::ipc::current_user_sid()?;
    let xml = task_xml(&exe.to_string_lossy(), &sid);
    let path = std::env::temp_dir().join(format!("netra-task-{}.xml", std::process::id()));
    // Task Scheduler expects UTF-16 LE with BOM for XML imports.
    let mut bytes = vec![0xFF, 0xFE];
    bytes.extend(xml.encode_utf16().flat_map(u16::to_le_bytes));
    std::fs::write(&path, bytes)?;
    let o = schtasks(&[
        "/Create",
        "/TN",
        TASK_NAME,
        "/XML",
        &path.to_string_lossy(),
        "/F",
    ]);
    let _ = std::fs::remove_file(&path);
    let o = o?;
    anyhow::ensure!(
        o.status.success(),
        "schtasks /Create failed: {}",
        String::from_utf8_lossy(&o.stderr).trim()
    );
    Ok(())
}

pub fn uninstall() -> anyhow::Result<()> {
    if !installed() {
        return Ok(());
    }
    let o = schtasks(&["/Delete", "/TN", TASK_NAME, "/F"])?;
    anyhow::ensure!(
        o.status.success(),
        "schtasks /Delete failed: {}",
        String::from_utf8_lossy(&o.stderr).trim()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xml_has_safe_settings_and_escapes() {
        let x = task_xml(r#"C:\A & B\netra-collector.exe"#, "S-1-5-21-1");
        assert!(x.contains(r"C:\A &amp; B\netra-collector.exe"));
        assert!(x.contains("<RunLevel>HighestAvailable</RunLevel>"));
        assert!(x.contains("<DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>"));
        assert!(x.contains("<ExecutionTimeLimit>PT0S</ExecutionTimeLimit>"));
        assert!(x.contains(
            "<RestartOnFailure><Interval>PT1M</Interval><Count>3</Count></RestartOnFailure>"
        ));
        assert!(x.contains("<LogonType>InteractiveToken</LogonType>"));
    }
}
