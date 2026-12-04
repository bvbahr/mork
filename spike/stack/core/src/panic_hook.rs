//! A panic means the core's state cannot be trusted: say everything we know, then abort.

use std::backtrace::Backtrace;
use std::io::Write;
use std::sync::Once;

static INSTALL: Once = Once::new();

/// Installs the hook once per process; safe to call from every entry point.
pub fn install() {
    INSTALL.call_once(|| {
        std::panic::set_hook(Box::new(|info| {
            let message = if let Some(text) = info.payload().downcast_ref::<&str>() {
                *text
            } else if let Some(text) = info.payload().downcast_ref::<String>() {
                text.as_str()
            } else {
                "<non-string payload>"
            };
            let location = info.location().map_or_else(
                || "<unknown location>".to_string(),
                |l| format!("{}:{}:{}", l.file(), l.line(), l.column()),
            );
            let thread = std::thread::current();
            let backtrace = Backtrace::force_capture();
            let mut err = std::io::stderr().lock();
            let _ = writeln!(
                err,
                "mork-core PANIC (api v{}, core {}): {message}\n  at {location}\n  thread: {}\nbacktrace:\n{backtrace}",
                crate::state::MORK_API_VERSION,
                env!("CARGO_PKG_VERSION"),
                thread.name().unwrap_or("<unnamed>"),
            );
            let _ = err.flush();
            std::process::abort();
        }));
    });
}
