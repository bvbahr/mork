//! The panic hook's report reaches the crash log. The hook aborts the process, so the panic runs in a
//! child: this test binary run again, told by an environment variable to be the one that panics.

use std::path::PathBuf;
use std::process::Command;

use mork_core::panic_hook;

const CHILD_LOG: &str = "MORK_TEST_CRASH_LOG";
const TEST_NAME: &str = "a_panic_leaves_a_report_in_the_crash_log";

#[test]
fn a_panic_leaves_a_report_in_the_crash_log() {
    if let Some(log) = std::env::var_os(CHILD_LOG) {
        panic_hook::install();
        panic_hook::set_crash_log(PathBuf::from(log));
        panic!("deliberate panic for the crash log");
    }

    let log = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("crash-log-{}.txt", std::process::id()));
    let _ = std::fs::remove_file(&log);
    let child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", TEST_NAME, "--nocapture"])
        .env(CHILD_LOG, &log)
        .output()
        .unwrap();

    assert!(!child.status.success(), "the child should have aborted");
    let report = std::fs::read_to_string(&log).expect("the panic hook wrote the crash log");
    assert!(report.contains("mork-core PANIC"), "{report}");
    assert!(report.contains("deliberate panic for the crash log"), "{report}");
    assert!(report.contains("backtrace:"), "{report}");
    let _ = std::fs::remove_file(&log);
}
