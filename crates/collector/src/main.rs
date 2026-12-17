//! netra-collector — GUI subsystem, so no console window appears when it is
//! started at logon; CLI subcommands attach to the parent console to print.
//!
//!   netra-collector [run] [--db PATH] [--console]   start the collector
//!   netra-collector launch                           start it fully detached (used by the UI)
//!   netra-collector status|live|pause|resume|reload|stop   talk to a running collector
//!   netra-collector report [--db PATH]               last-24h summary from the database
//!   netra-collector install-task | uninstall-task    (elevated) elevated logon task for ETW
//!   netra-collector task-status                      {"installed": bool}

#![windows_subsystem = "windows"]

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::OnceLock;
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use netra_collector::engine::{Engine, Msg};
use netra_collector::ipc::{self, Request};
use netra_collector::winevents::{self, SysEvent};
use netra_collector::{data_dir, default_db, logging, now_ms};
use netra_storage::Store;
use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
use windows::Win32::System::Console::{
    ATTACH_PARENT_PROCESS, AttachConsole, SetConsoleCtrlHandler,
};
use windows::Win32::System::Threading::CreateMutexW;
use windows::core::BOOL;
use windows::core::w;

static CTRL_TX: OnceLock<Sender<Msg>> = OnceLock::new();

/// Posts Shutdown and waits (bounded) until the engine has flushed.
fn shutdown_and_wait(tx: &Sender<Msg>) {
    let (ack_tx, ack_rx) = channel();
    if tx.send(Msg::Shutdown(Some(ack_tx))).is_ok() {
        let _ = ack_rx.recv_timeout(Duration::from_secs(4));
    }
}

unsafe extern "system" fn on_ctrl(_kind: u32) -> BOOL {
    // Ctrl+C, Ctrl+Break, console close, logoff, shutdown.
    if let Some(tx) = CTRL_TX.get() {
        shutdown_and_wait(tx);
    }
    true.into()
}

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

fn run(args: &[String]) -> anyhow::Result<()> {
    let console = args.iter().any(|a| a == "--console");
    let _log_guard = logging::init(&data_dir().join("logs"), console)?;

    // Single instance per user session.
    // SAFETY: no pointers; the handle is intentionally kept for process life.
    let mutex = unsafe { CreateMutexW(None, true, w!("Local\\Netra.Collector")) };
    // SAFETY: reads the calling thread's last-error value.
    if mutex.is_err() || unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        anyhow::bail!("another Netra collector is already running in this session");
    }

    let db = arg(args, "--db")
        .map(PathBuf::from)
        .unwrap_or_else(default_db);
    let store = Store::open(&db)
        .inspect_err(|e| tracing::error!(error = %e, "database open/migration failed"))?;
    let settings_store = Store::open(&db)?;
    tracing::info!(schema = store.schema_version()?, "database ready");
    let engine = Engine::new(store, settings_store)?;

    let (tx, rx) = channel::<Msg>();
    let _ = CTRL_TX.set(tx.clone());
    // SAFETY: registers a static extern fn. Without a console (normal
    // windowless run) this is harmless; logoff is handled via WM_ENDSESSION.
    let _ = unsafe { SetConsoleCtrlHandler(Some(on_ctrl), true) };

    let ev_tx = std::sync::Mutex::new(tx.clone());
    winevents::spawn(move |e| {
        let Ok(tx) = ev_tx.lock() else { return };
        if e == SysEvent::EndSession {
            shutdown_and_wait(&tx); // must finish before WM_ENDSESSION returns
        } else {
            let _ = tx.send(Msg::Sys(e));
        }
    })?;

    let ipc_tx = std::sync::Mutex::new(tx);
    ipc::serve(move |req| {
        let (rtx, rrx) = channel();
        let sent = ipc_tx
            .lock()
            .map(|t| t.send(Msg::Ipc(req, rtx)).is_ok())
            .unwrap_or(false);
        if !sent {
            return serde_json::json!({ "ok": false, "error": "collector is shutting down" });
        }
        rrx.recv_timeout(Duration::from_secs(3)).unwrap_or_else(
            |_| serde_json::json!({ "ok": false, "error": "collector did not respond" }),
        )
    })?;

    if console {
        eprintln!(
            "Netra collector running (db {}). Ctrl+C to stop.",
            db.display()
        );
    }
    engine.run(rx);
    Ok(())
}

/// Starts `run` as an orphaned, window-less process and returns at once.
/// Because this intermediate process exits, the collector has no living
/// parent: killing the UI's process tree (crash handlers, dev runners,
/// launchers using kill-on-close jobs) cannot take the collector with it.
fn launch() -> anyhow::Result<()> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
    let exe = std::env::current_exe()?;
    let base = CREATE_NO_WINDOW | DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP;
    let spawn = |flags| {
        std::process::Command::new(&exe)
            .arg("run")
            .creation_flags(flags)
            .spawn()
    };
    spawn(base | CREATE_BREAKAWAY_FROM_JOB).or_else(|_| spawn(base))?;
    Ok(())
}

fn report(args: &[String]) -> anyhow::Result<()> {
    let db = arg(args, "--db")
        .map(PathBuf::from)
        .unwrap_or_else(default_db);
    let s = Store::open(&db)?;
    let (to, from) = (now_ms() + 1, now_ms() - 86_400_000);
    println!("Last 24 h from {}", db.display());
    for u in s.usage_by_app(from, to)?.iter().take(15) {
        let m = u.active_ms / 60_000;
        println!(
            "  {:<30} {:>3}h {:02}m {:02}s",
            u.display_name,
            m / 60,
            m % 60,
            u.active_ms / 1000 % 60
        );
    }
    let (sent, recv) = s.network_totals(from, to)?;
    println!("  network (apps, excl. tunnel): down {recv} B, up {sent} B");
    println!("  connections seen: {}", s.count_connections(from, to)?);
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args
        .first()
        .map(String::as_str)
        .filter(|c| !c.starts_with("--"))
        .unwrap_or("run");
    if cmd != "run" || args.iter().any(|a| a == "--console") {
        // SAFETY: no pointers; failure just means there is no parent console
        // (output then goes to inherited handles, e.g. a pipe, or nowhere).
        let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    }
    let client = |r: Request| match ipc::request(r) {
        Ok(json) => {
            println!("{json}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(3)
        }
    };
    match cmd {
        "run" => match run(&args) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("error: {e:#}");
                tracing::error!(error = %e, "collector exited with error");
                ExitCode::from(1)
            }
        },
        "launch" => match launch() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("error: {e:#}");
                ExitCode::from(1)
            }
        },
        "install-task" | "uninstall-task" => {
            let r = if cmd == "install-task" {
                std::env::current_exe()
                    .map_err(anyhow::Error::from)
                    .and_then(|exe| netra_collector::task::install(&exe))
            } else {
                netra_collector::task::uninstall()
            };
            match r {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("error: {e:#}");
                    ExitCode::from(1)
                }
            }
        }
        "task-status" => {
            println!("{{\"installed\":{}}}", netra_collector::task::installed());
            ExitCode::SUCCESS
        }
        "status" => client(Request::Status),
        "live" => client(Request::Live),
        "pause" => client(Request::Pause),
        "resume" => client(Request::Resume),
        "reload" => client(Request::ReloadSettings),
        "stop" => client(Request::Shutdown),
        "report" => match report(&args) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("error: {e:#}");
                ExitCode::from(1)
            }
        },
        other => {
            eprintln!(
                "unknown command '{other}'. Commands: run, status, live, pause, resume, reload, stop, report"
            );
            ExitCode::from(2)
        }
    }
}
