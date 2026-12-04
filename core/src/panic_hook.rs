//! A panic means the core's state cannot be trusted: say everything we know, then abort.
//! The report goes to stderr and, when the client named a crash log, is appended there too, so
//! a player's crash leaves something to attach to a bug.

use std::backtrace::Backtrace;
use std::fs::OpenOptions;
use std::io::Write;
use std::panic::PanicHookInfo;
use std::path::{Path, PathBuf};
use std::sync::{Once, OnceLock};

static INSTALL: Once = Once::new();
static CRASH_LOG: OnceLock<PathBuf> = OnceLock::new();

/// Installs the hook once per process; later calls change nothing, so every entry point can call
/// it, before it has anything to say about where reports go.
pub fn install() {
    INSTALL.call_once(|| {
        std::panic::set_hook(Box::new(move |info| {
            let report = report(info);
            let mut err = std::io::stderr().lock();
            let _ = err.write_all(report.as_bytes());
            let _ = err.flush();
            if let Some(path) = CRASH_LOG.get() {
                append(path, &report);
            }
            std::process::abort();
        }));
    });
}

/// Names the file a panic's report is appended to besides stderr. The first path wins, so a core
/// started again in the same process keeps the log it had.
pub fn set_crash_log(path: PathBuf) {
    let _ = CRASH_LOG.set(path);
}

fn report(info: &PanicHookInfo<'_>) -> String {
    let message = if let Some(text) = info.payload().downcast_ref::<&str>() {
        *text
    } else if let Some(text) = info.payload().downcast_ref::<String>() {
        text.as_str()
    } else {
        "<non-string payload>"
    };
    let location = info
        .location()
        .map_or_else(|| "<unknown location>".to_string(), |l| format!("{}:{}:{}", l.file(), l.line(), l.column()));
    let thread = std::thread::current();
    format!(
        "mork-core PANIC (core {}): {message}\n  at {location}\n  thread: {}\nbacktrace:\n{}\n",
        env!("CARGO_PKG_VERSION"),
        thread.name().unwrap_or("<unnamed>"),
        Backtrace::force_capture(),
    )
}

fn append(path: &Path, report: &str) {
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = file.write_all(report.as_bytes());
    }
}
