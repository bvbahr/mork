//! A panic means the core's state cannot be trusted: say everything known, then abort (D-WAITJHUJJGGWCIPM).

use std::backtrace::Backtrace;
use std::io::Write;
use std::sync::Once;

static INSTALL: Once = Once::new();

/// Installs the hook once per process; every entry point that creates a core calls it.
pub fn install() {
    INSTALL.call_once(|| {
        std::panic::set_hook(Box::new(|info| {
            let message = info
                .payload()
                .downcast_ref::<&str>()
                .copied()
                .or_else(|| info.payload().downcast_ref::<String>().map(String::as_str))
                .unwrap_or("<non-string payload>");
            let location = info.location().map_or_else(|| "<unknown>".to_string(), ToString::to_string);
            let mut err = std::io::stderr().lock();
            let _ = writeln!(
                err,
                "actors-core PANIC (api v{}): {message}\n  at {location}\n  thread: {}\nbacktrace:\n{}",
                crate::ffi::ACTORS_API_VERSION,
                std::thread::current().name().unwrap_or("<unnamed>"),
                Backtrace::force_capture(),
            );
            let _ = err.flush();
            std::process::abort();
        }));
    });
}
