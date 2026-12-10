//! A rung run's supervisor (`harness trial supervise`) as the trial driver starts it: the harness as a
//! process, over a stand-in script, so its ownership of all the run leaves is proven by construction,
//! not by what a pass over `/proc` happened to see. The driver's cleanup around it is proven in
//! trial.rs.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// A run's work folder, with the two FIFOs the test holds the run by, removed with it.
struct Work {
    folder: PathBuf,
    /// The orphan the run leaves reads this until the test lets go of its end.
    hold: PathBuf,
    /// The script holds this open from once its orphan is the supervisor's until it ends.
    script: PathBuf,
}

impl Work {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("mork-harness-{}-supervise-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).expect("the work folder is made");
        let work = Self { hold: folder.join("hold"), script: folder.join("script"), folder };
        let made = Command::new("mkfifo").arg(&work.hold).arg(&work.script).status().expect("mkfifo runs");
        assert!(made.success(), "the FIFOs are made");
        work
    }

    fn file(&self, name: &str) -> PathBuf {
        self.folder.join(name)
    }

    /// A line that leaves an orphan, holds the script FIFO open from then on, and goes on with `rest`.
    /// The orphan clears its environment, leaves its session, sends its output elsewhere, so the
    /// captured pipes close with the supervisor, writes its pid to `left` and blocks reading the hold
    /// FIFO; let go, it writes its parent to `parent`. The subshell it starts from has ended before
    /// the script goes on, so it is the supervisor's from then.
    fn leaving(&self, rest: &str) -> String {
        let orphan = format!(
            "echo $$ > {}; read x < {}; read pid name state up rest < /proc/$$/stat; echo $up > {}",
            self.file("left").display(),
            self.hold.display(),
            self.file("parent").display()
        );
        format!(
            "(env -i setsid sh -c '{orphan}' >/dev/null 2>&1 </dev/null &); exec 3> {}; {rest}",
            self.script.display()
        )
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

/// The supervisor over `sh -c <line>` for a line of `Work::leaving`, saying how the script ended in
/// `ended`, run to its end. The test holds the orphan the run leaves alive until the script has
/// ended, so the supervisor must live then; the orphan's parent when it is let go must be the
/// supervisor, and the orphan is gone once the supervisor has ended.
fn supervise(work: &Work, ended: &Path, line: &str) -> Output {
    let mut supervisor = Command::new(env!("CARGO_BIN_EXE_mork-harness"))
        .args(["trial", "supervise"])
        .arg(ended)
        .args(["sh", "-c", line])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the harness runs");
    // Opening the hold FIFO returns once the orphan reads it, which it does after writing its pid.
    let hold = fs::File::options().write(true).open(&work.hold).expect("the orphan reads the hold FIFO");
    let pid = fs::read_to_string(work.file("left")).expect("the run says what it left").trim().to_owned();
    let process = PathBuf::from("/proc").join(&pid);
    // The script FIFO reads to its end once the script and the children it started with it open
    // have ended.
    let mut script = fs::File::open(&work.script).expect("the script goes on past its orphan");
    script.read_to_end(&mut Vec::new()).expect("the script's end is read");
    assert!(process.exists(), "the process the run left, {pid}, is held by the test");
    assert!(
        supervisor.try_wait().expect("the supervisor can be asked").is_none(),
        "the supervisor lives while what the run left does"
    );
    let supervisor_pid = supervisor.id().to_string();
    drop(hold);
    let output = supervisor.wait_with_output().expect("the supervisor ends");
    let parent = fs::read_to_string(work.file("parent")).expect("the orphan says its parent");
    assert_eq!(parent.trim(), supervisor_pid, "the orphan was the supervisor's when it was let go");
    assert!(!process.exists(), "the process the run left, {pid}, is gone once the supervisor has ended");
    output
}

/// What the run leaves, an orphan that cleared its environment and left its session among them, stays
/// the supervisor's: it ends only once all are reaped, zombies included, and says the script's exit.
#[test]
fn the_supervisor_reaps_all_the_run_leaves_before_it_ends() {
    let work = Work::new("reaps");
    let ended = work.file("run.ended");
    let output = supervise(&work, &ended, &work.leaving("(exit 0) & (sleep 0.01) & exit 7"));
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(fs::read_to_string(&ended).expect("the run's end is said"), "exit 7");
}

/// A supervisor that cannot say how the run ended still reaps all it left, and only then fails.
#[test]
fn a_supervisor_that_cannot_say_how_the_run_ended_fails_only_once_all_are_reaped() {
    let work = Work::new("unsaid");
    let output = supervise(&work, &work.file("no-such-folder/run.ended"), &work.leaving("exit 0"));
    assert!(!output.status.success(), "the failure to say it is kept");
    assert!(String::from_utf8_lossy(&output.stderr).contains("cannot be said"), "{output:?}");
}
