//! A rung run's supervisor (`harness trial supervise`) as the trial driver starts it: the harness as a
//! process, over a stand-in script, so its ownership of all the run leaves is proven by construction,
//! not by what a pass over `/proc` happened to see. The driver's cleanup around it is proven in
//! trial.rs.

use std::fs;
use std::io::{ErrorKind, Read};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

/// How long the run may take to say what it must: past it, it is stuck, not slow.
const HANG: Duration = Duration::from_secs(60);

/// A run's work folder, with the two FIFOs the test holds the run by, removed with it. Every open
/// of a FIFO, the test's and the run's, is one that does not wait for the other end, so a test that
/// fails at any point leaves nothing blocked: the orphan's read ends as the test's end of `hold`
/// closes, and the script writes to `told` whether or not the test still reads it. Only an orphan
/// that reaches `hold` after the test has given up on it, a minute late, waits there for good.
struct Work {
    folder: PathBuf,
    /// The orphan the run leaves reads this until the test lets go of its end.
    hold: PathBuf,
    /// Where the orphan says its pid and the script says it goes on, which the script and the
    /// children it starts then hold open until they end.
    told: PathBuf,
}

impl Work {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("mork-harness-{}-supervise-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).expect("the work folder is made");
        let work = Self { hold: folder.join("hold"), told: folder.join("told"), folder };
        let made = Command::new("mkfifo").arg(&work.hold).arg(&work.told).status().expect("mkfifo runs");
        assert!(made.success(), "the FIFOs are made");
        work
    }

    fn file(&self, name: &str) -> PathBuf {
        self.folder.join(name)
    }

    /// A line that leaves an orphan, holds `told` open from then on, says so on it, and goes on with
    /// `rest`. The orphan clears its environment, leaves its session, sends its output elsewhere, so
    /// the captured pipes close with the supervisor, says its pid on `told` and blocks reading
    /// `hold`; let go, it writes its parent to `parent`. The subshell it starts from has ended
    /// before the script goes on, so it is the supervisor's from then.
    fn leaving(&self, rest: &str) -> String {
        let (hold, told) = (self.hold.display(), self.told.display());
        let orphan = format!(
            "echo orphan $$ 1<> {told}; read x < {hold}; read pid name state up rest < /proc/$$/stat; echo $up > {}",
            self.file("parent").display()
        );
        format!(
            "(env -i setsid sh -c '{orphan}' >/dev/null 2>&1 </dev/null &); exec 3<> {told}; echo script >&3; {rest}"
        )
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

/// The orphan's pid, read from `told` once the orphan and the script have both spoken and every
/// writer has closed it: the script, and the children it started with it open, have ended then.
fn told(told: &mut fs::File) -> String {
    let (mut said, mut read) = (String::new(), [0; 64]);
    let started = Instant::now(); // wall: guard
    loop {
        match told.read(&mut read) {
            // Read before both have spoken, an end only says no writer has it open yet.
            Ok(0) if said.lines().count() == 2 => break,
            Ok(count) => said.push_str(std::str::from_utf8(&read[..count]).expect("the run says text")),
            Err(error) if error.kind() == ErrorKind::WouldBlock => {}
            Err(error) => panic!("the run's FIFO cannot be read: {error}"),
        }
        assert!(started.elapsed() < HANG, "the run said {said:?} and did not end within {HANG:?}"); // wall: guard
        std::thread::sleep(Duration::from_millis(10)); // wall: pace
    }
    said.lines().find_map(|line| line.strip_prefix("orphan ")).expect("the orphan says its pid").to_owned()
}

/// The supervisor over `sh -c <line>` for a line of `Work::leaving`, saying how the script ended in
/// `ended`, run to its end. The test holds the orphan the run leaves alive until the script has
/// ended; the orphan's parent when it is let go must be the supervisor, and the orphan is gone once
/// the supervisor has ended.
///
/// The check is one-sided. A correct supervisor never fails it, as it is the orphan's parent until
/// it reaps it. A supervisor that wrongly ends with its script can still pass, rarely: when the
/// test asks after it, lets the orphan go and the orphan reads its parent, all before that
/// supervisor has exited. No event marks a supervisor that has not ended, so none is waited for.
fn supervise(work: &Work, ended: &Path, line: &str) -> Output {
    // Opened before the run starts, and read and written, `hold` has the test as a writer until it
    // lets go; `told`, opened to read alone and without waiting, ends once the run's writers have.
    let hold = fs::File::options().read(true).write(true).open(&work.hold).expect("the hold FIFO opens");
    let mut told_fifo =
        fs::File::options().read(true).custom_flags(libc::O_NONBLOCK).open(&work.told).expect("the told FIFO opens");
    let mut supervisor = Command::new(env!("CARGO_BIN_EXE_mork-harness"))
        .args(["trial", "supervise"])
        .arg(ended)
        .args(["sh", "-c", line])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the harness runs");
    let pid = told(&mut told_fifo);
    let process = PathBuf::from("/proc").join(&pid);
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

/// Writes an executable script at `path`.
fn write_script(path: &Path, body: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("script parent dir");
    }
    fs::write(path, body).expect("script written");
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("script chmod");
}

/// Builds a minimal stand-in checkout/bundle layout for `harness run client-test linux` with a
/// passing `client-other-digest` and the caller's stand-in `mork-server` script.
fn standin_client_test_layout(work: &Work, server_script: &str) -> (PathBuf, PathBuf, PathBuf) {
    let out = work.file("out");
    let cargo = work.file("cargo");
    let run_dir = work.file("run");
    fs::create_dir_all(out.join("content/test")).expect("test content dir");
    fs::create_dir_all(out.join("content/test-short-view-distance")).expect("test-short-view-distance dir");
    for set in ["test", "test-short-view-distance"] {
        fs::write(out.join("content").join(set).join("client.json"), r#"{"visit":{"ticks":20,"timeout_ms":30000}}"#)
            .expect("client.json");
        fs::write(out.join("content").join(set).join("server.json"), r#"{"tick_hz":30,"idle_timeout_ms":10000}"#)
            .expect("server.json");
    }
    fs::create_dir_all(&run_dir).expect("run dir");
    write_script(
        &out.join("linux/client-other-digest"),
        "#!/bin/sh\nprintf \"the core's header carries a different digest from this program's (result 8)\\n\"\nexit 1\n",
    );
    write_script(&cargo.join("release/mork-server"), server_script);
    (out, cargo, run_dir)
}

/// Reads lines from `told` until both `server <pid>` and `grandchild <pid>` have been announced.
fn read_server_and_grandchild(told: &mut fs::File) -> (String, String) {
    let (mut said, mut buf) = (String::new(), [0u8; 128]);
    let started = Instant::now(); // wall: guard
    loop {
        match told.read(&mut buf) {
            Ok(0) => {}
            Ok(count) => said.push_str(std::str::from_utf8(&buf[..count]).expect("fifo utf8")),
            Err(error) if error.kind() == ErrorKind::WouldBlock => {}
            Err(error) => panic!("fifo read failed: {error}"),
        }
        let server = said.lines().find_map(|line| line.strip_prefix("server ")).map(str::to_owned);
        let grandchild = said.lines().find_map(|line| line.strip_prefix("grandchild ")).map(str::to_owned);
        if let (Some(s), Some(g)) = (server, grandchild) {
            return (s, g);
        }
        assert!(started.elapsed() < HANG, "stand-in never announced pids; saw {said:?}"); // wall: guard
        std::thread::sleep(Duration::from_millis(10)); // wall: pace
    }
}

/// A supervised run signalled mid-run with HUP, INT or TERM stops its process group, reaps any
/// detached grandchild it adopted, removes its temporary server data, exits 128+n, and writes no
/// verdict.
#[test]
fn a_signalled_supervised_run_leaves_nothing_running_exits_128_plus_n_and_writes_no_verdict() {
    for (sig_name, sig_num) in [("HUP", libc::SIGHUP), ("INT", libc::SIGINT), ("TERM", libc::SIGTERM)] {
        let work = Work::new(&format!("signal-{sig_name}"));
        let told_path = work.told.display();
        let server_script = format!(
            "#!/bin/sh\n\
             (env -i setsid sh -c 'echo grandchild $$ 1<> {told_path}; exec sleep 60' >/dev/null 2>&1 </dev/null &)\n\
             echo server $$ 1<> {told_path}\n\
             exec sleep 60\n"
        );
        let (out, cargo, run_dir) = standin_client_test_layout(&work, &server_script);
        let mut told_fifo =
            fs::File::options().read(true).custom_flags(libc::O_NONBLOCK).open(&work.told).expect("open told fifo");
        let harness = Command::new(env!("CARGO_BIN_EXE_mork-harness"))
            .args(["run", "client-test", "linux"])
            .env("MORK_ROOT", &work.folder)
            .env("MORK_OUT", &out)
            .env("CARGO_TARGET_DIR", &cargo)
            .env("MORK_RUN_DIR", &run_dir)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("harness spawns");
        let harness_pid = harness.id().to_string();
        let (server_pid, grandchild_pid) = read_server_and_grandchild(&mut told_fifo);
        assert!(Path::new(&format!("/proc/{server_pid}")).exists(), "server {server_pid} running before {sig_name}");
        assert!(
            Path::new(&format!("/proc/{grandchild_pid}")).exists(),
            "grandchild {grandchild_pid} running before {sig_name}"
        );

        let sent = Command::new("kill").args(["-s", sig_name, &harness_pid]).status().expect("kill runs");
        assert!(sent.success(), "kill -s {sig_name} {harness_pid}");

        let output = harness.wait_with_output().expect("harness exits");
        assert_eq!(
            output.status.code(),
            Some(128 + sig_num),
            "{sig_name}: expected exit {}, got {:?}; stderr={}",
            128 + sig_num,
            output.status,
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(output.stderr.is_empty(), "{sig_name}: unexpected stderr: {}", String::from_utf8_lossy(&output.stderr));
        assert!(!Path::new(&format!("/proc/{server_pid}")).exists(), "{sig_name}: server {server_pid} still running");
        assert!(
            !Path::new(&format!("/proc/{grandchild_pid}")).exists(),
            "{sig_name}: grandchild {grandchild_pid} still running"
        );
        assert!(
            !run_dir.join("client-linux/client-test-data").exists(),
            "{sig_name}: temporary server data folder left behind"
        );
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            !stdout.contains("void") && !stdout.contains("verdict"),
            "{sig_name}: unexpected verdict in stdout: {stdout}"
        );
    }
}

/// A server that exits before printing `listening` fails at once and includes its log in the error.
#[test]
fn a_failed_server_start_says_why_with_its_log() {
    let work = Work::new("failed-start");
    let (out, cargo, run_dir) = standin_client_test_layout(
        &work,
        "#!/bin/sh\nprintf 'cannot bind 127.0.0.1:0: address in use\\r\\n' >&2\nexit 1\n",
    );
    let output = Command::new(env!("CARGO_BIN_EXE_mork-harness"))
        .args(["run", "client-test", "linux"])
        .env("MORK_ROOT", &work.folder)
        .env("MORK_OUT", &out)
        .env("CARGO_TARGET_DIR", &cargo)
        .env("MORK_RUN_DIR", &run_dir)
        .output()
        .expect("harness runs");
    assert_eq!(output.status.code(), Some(1), "expected exit 1, got {:?}", output.status);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("server did not start (exited early)"), "stderr missing early-exit reason: {stderr}");
    assert!(stderr.contains("cannot bind 127.0.0.1:0: address in use"), "stderr missing server log: {stderr}");
}
