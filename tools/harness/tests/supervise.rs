//! A rung run's supervisor (`harness trial supervise`) as the trial driver starts it: the harness as a
//! process, over a stand-in script, so its ownership of all the run leaves is proven by construction,
//! not by what a pass over `/proc` happened to see. The driver's cleanup around it is proven in
//! trial.rs.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, Instant};

fn work(name: &str) -> PathBuf {
    let work = std::env::temp_dir().join(format!("mork-harness-{}-supervise-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).expect("the work folder is made");
    work
}

/// The supervisor over `sh -c <line>`, saying how the script ended in `ended`, run to its end.
fn supervise(ended: &Path, line: &str) -> (Output, Duration) {
    let started = Instant::now();
    let output = Command::new(env!("CARGO_BIN_EXE_mork-harness"))
        .args(["trial", "supervise"])
        .arg(ended)
        .args(["sh", "-c", line])
        .output()
        .expect("the harness runs");
    (output, started.elapsed())
}

/// Whether a process whose command line is `sleep <seconds>` is there.
fn sleeping(seconds: &str) -> bool {
    let wanted = format!("sleep\0{seconds}\0");
    fs::read_dir("/proc")
        .expect("/proc is there")
        .filter_map(Result::ok)
        .any(|entry| fs::read(entry.path().join("cmdline")).is_ok_and(|cmdline| cmdline == wanted.as_bytes()))
}

/// What the run leaves, an orphan that cleared its environment and left its session among them, stays
/// the supervisor's: it ends only once all are reaped, zombies included, and says the script's exit.
#[test]
fn the_supervisor_reaps_all_the_run_leaves_before_it_ends() {
    let work = work("reaps");
    let ended = work.join("run.ended");
    let (output, took) = supervise(&ended, "env -i setsid sleep 0.71 & (exit 0) & (sleep 0.01) & exit 7");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert!(took >= Duration::from_millis(700), "it outlived the orphan: {took:?}");
    assert_eq!(fs::read_to_string(&ended).unwrap(), "exit 7");
    assert!(!sleeping("0.71"), "the orphan is reaped");
    let _ = fs::remove_dir_all(&work);
}

/// A supervisor that cannot say how the script ended still reaps all it left, and only then fails.
#[test]
fn a_supervisor_that_cannot_say_how_the_run_ended_fails_only_once_all_are_reaped() {
    let work = work("unsaid");
    let ended = work.join("no-such-folder/run.ended");
    let (output, took) = supervise(&ended, "env -i setsid sleep 0.72 & exit 0");
    assert!(!output.status.success(), "the failure to say it is kept");
    assert!(String::from_utf8_lossy(&output.stderr).contains("cannot be said"), "{output:?}");
    assert!(took >= Duration::from_millis(700), "it did not end before the orphan: {took:?}");
    assert!(!sleeping("0.72"), "the orphan is reaped");
    let _ = fs::remove_dir_all(&work);
}
