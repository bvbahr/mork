//! A rung run's supervisor (`harness trial supervise`) as the trial driver starts it: the harness as a
//! process, over a stand-in script, so its ownership of all the run leaves is proven by construction,
//! not by what a pass over `/proc` happened to see. The driver's cleanup around it is proven in
//! trial.rs.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

fn work(name: &str) -> PathBuf {
    let work = std::env::temp_dir().join(format!("mork-harness-{}-supervise-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).expect("the work folder is made");
    work
}

/// The supervisor over `sh -c <line>`, saying how the script ended in `ended`, run to its end. The line
/// writes the pid of the process it leaves to `left` and sends that process's output elsewhere, so the
/// captured pipes close with the supervisor: while the process lives the supervisor must too, and once
/// the supervisor has ended the process is gone.
fn supervise(ended: &Path, left: &Path, line: &str) -> Output {
    let supervisor = Command::new(env!("CARGO_BIN_EXE_mork-harness"))
        .args(["trial", "supervise"])
        .arg(ended)
        .args(["sh", "-c", line])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the harness runs");
    let started = Instant::now();
    while !left.is_file() && started.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(10));
    }
    let pid = fs::read_to_string(left).expect("the run says what it left").trim().to_owned();
    let process = PathBuf::from("/proc").join(&pid);
    std::thread::sleep(Duration::from_millis(100));
    let mut supervisor = supervisor;
    assert!(process.exists(), "the process the run left, {pid}, is there for a second");
    assert!(
        supervisor.try_wait().expect("the supervisor can be asked").is_none(),
        "the supervisor lives while what the run left does"
    );
    let output = supervisor.wait_with_output().expect("the supervisor ends");
    assert!(!process.exists(), "the process the run left, {pid}, is gone once the supervisor has ended");
    output
}

/// A line leaving an orphan that clears its environment, leaves its session and sleeps a second, its
/// output sent elsewhere and its pid written to `left`.
fn leaving(left: &Path) -> String {
    format!("env -i setsid sleep 1 >/dev/null 2>&1 </dev/null & echo $! > {}", left.display())
}

/// What the run leaves, an orphan that cleared its environment and left its session among them, stays
/// the supervisor's: it ends only once all are reaped, zombies included, and says the script's exit.
#[test]
fn the_supervisor_reaps_all_the_run_leaves_before_it_ends() {
    let work = work("reaps");
    let ended = work.join("run.ended");
    let left = work.join("left");
    let output = supervise(&ended, &left, &format!("{}; (exit 0) & (sleep 0.01) & exit 7", leaving(&left)));
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(fs::read_to_string(&ended).expect("the run's end is said"), "exit 7");
    let _ = fs::remove_dir_all(&work);
}

/// A supervisor that cannot say how the script ended still reaps all it left, and only then fails.
#[test]
fn a_supervisor_that_cannot_say_how_the_run_ended_fails_only_once_all_are_reaped() {
    let work = work("unsaid");
    let ended = work.join("no-such-folder/run.ended");
    let left = work.join("left");
    let output = supervise(&ended, &left, &format!("{}; exit 0", leaving(&left)));
    assert!(!output.status.success(), "the failure to say it is kept");
    assert!(String::from_utf8_lossy(&output.stderr).contains("cannot be said"), "{output:?}");
    let _ = fs::remove_dir_all(&work);
}
