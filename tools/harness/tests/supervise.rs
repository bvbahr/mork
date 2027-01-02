//! A rung run's supervisor (`harness trial supervise`) as the trial driver starts it: the harness as a
//! process, over a stand-in script, so its ownership of all the run leaves is proven by construction,
//! not by what a pass over `/proc` happened to see. The driver's cleanup around it is proven in
//! trial.rs.

#[allow(dead_code)] // The folder is used as its path, never by `path`.
#[path = "../../../test-support/src/scratch.rs"]
mod scratch;

use scratch::Scratch;
use std::fs;
use std::io::{ErrorKind, Read};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

/// How long the run may take to say what it must: past it, it is stuck, not slow.
const HANG: Duration = Duration::from_secs(60);

/// A run's work folder, with the two FIFOs the test holds the run by, removed with it. Every open
/// of a FIFO, the test's and the run's, is one that does not wait for the other end, so a test that
/// fails at any point leaves nothing blocked: the orphan's read ends as the test's end of `hold`
/// closes, and the script writes to `told` whether or not the test still reads it. Only an orphan
/// that reaches `hold` after the test has given up on it, a minute late, waits there for good.
struct Work {
    folder: Scratch,
    /// The orphan the run leaves reads this until the test lets go of its end.
    hold: PathBuf,
    /// Where the orphan says its pid and the script says it goes on, which the script and the
    /// children it starts then hold open until they end.
    told: PathBuf,
}

impl Work {
    fn new(name: &str) -> Self {
        let folder = Scratch::new(&format!("harness-supervise-{name}"));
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
            "echo orphan $$ 1<> \"{told}\"; read x < \"{hold}\"; \
             read pid name state up rest < /proc/$$/stat; echo $up > \"{}\"",
            self.file("parent").display()
        );
        format!(
            "(env -i setsid sh -c '{orphan}' >/dev/null 2>&1 </dev/null &); \
             exec 3<> \"{told}\"; echo script >&3; {rest}"
        )
    }
}

/// How long a failing test leaves a harness it started to end by itself before it asks it to.
const OWN_END: Duration = Duration::from_secs(5);

/// A harness the test started and has not waited for. A test that fails first still sees it end,
/// asking it and at last making it, so that nothing writes into the work folder once it has gone:
/// declare this after the `Work`, and before what the run waits on, which then goes first.
#[derive(Default)]
struct Started(Option<Child>);

impl Started {
    fn child(&mut self) -> &mut Child {
        self.0.as_mut().expect("the harness was started")
    }

    fn output(&mut self) -> Output {
        self.0.take().expect("the harness was started").wait_with_output().expect("the harness ends")
    }
}

impl Drop for Started {
    fn drop(&mut self) {
        let Some(child) = &mut self.0 else { return };
        let started = Instant::now(); // wall: guard
        let mut asked = false;
        while matches!(child.try_wait(), Ok(None)) {
            let waited = started.elapsed(); // wall: guard
            if !asked && waited >= OWN_END {
                asked = true;
                let _ = Command::new("kill").args(["-s", "TERM", &child.id().to_string()]).status();
            }
            if waited >= HANG {
                let _ = child.kill();
                let _ = child.wait();
                return;
            }
            std::thread::sleep(Duration::from_millis(10)); // wall: pace
        }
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
    let mut supervisor = Started::default();
    let hold = fs::File::options().read(true).write(true).open(&work.hold).expect("the hold FIFO opens");
    let mut told_fifo =
        fs::File::options().read(true).custom_flags(libc::O_NONBLOCK).open(&work.told).expect("the told FIFO opens");
    supervisor.0 = Some(
        Command::new(env!("CARGO_BIN_EXE_mork-harness"))
            .args(["trial", "supervise"])
            .arg(ended)
            .args(["sh", "-c", line])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the harness runs"),
    );
    let pid = told(&mut told_fifo);
    let process = PathBuf::from("/proc").join(&pid);
    assert!(process.exists(), "the process the run left, {pid}, is held by the test");
    assert!(
        supervisor.child().try_wait().expect("the supervisor can be asked").is_none(),
        "the supervisor lives while what the run left does"
    );
    let supervisor_pid = supervisor.child().id().to_string();
    drop(hold);
    let output = supervisor.output();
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
        fs::write(out.join("content").join(set).join("worldgen.json"), "{}").expect("worldgen.json");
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
             (env -i setsid sh -c 'echo grandchild $$ 1<> \"{told_path}\"; exec sleep 60' >/dev/null 2>&1 </dev/null &)\n\
             echo server $$ 1<> \"{told_path}\"\n\
             exec sleep 60\n"
        );
        let (out, cargo, run_dir) = standin_client_test_layout(&work, &server_script);
        let mut told_fifo =
            fs::File::options().read(true).custom_flags(libc::O_NONBLOCK).open(&work.told).expect("open told fifo");
        let child = Command::new(env!("CARGO_BIN_EXE_mork-harness"))
            .args(["run", "client-test", "linux"])
            .env("MORK_ROOT", work.folder.as_os_str())
            .env("MORK_OUT", &out)
            .env_remove("MORK_MEASURED_VIEW")
            .env("CARGO_TARGET_DIR", &cargo)
            .env("MORK_RUN_DIR", &run_dir)
            .env("MORK_BUSIEST_SAMPLE", "0")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("harness spawns");
        let mut harness = Started(Some(child));
        let harness_pid = harness.child().id().to_string();
        let (server_pid, grandchild_pid) = read_server_and_grandchild(&mut told_fifo);
        assert!(Path::new(&format!("/proc/{server_pid}")).exists(), "server {server_pid} running before {sig_name}");
        assert!(
            Path::new(&format!("/proc/{grandchild_pid}")).exists(),
            "grandchild {grandchild_pid} running before {sig_name}"
        );

        let sent = Command::new("kill").args(["-s", sig_name, &harness_pid]).status().expect("kill runs");
        assert!(sent.success(), "kill -s {sig_name} {harness_pid}");

        let output = harness.output();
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
        .env("MORK_ROOT", work.folder.as_os_str())
        .env("MORK_OUT", &out)
        .env_remove("MORK_MEASURED_VIEW")
        .env("CARGO_TARGET_DIR", &cargo)
        .env("MORK_RUN_DIR", &run_dir)
        .env("MORK_BUSIEST_SAMPLE", "0")
        .output()
        .expect("harness runs");
    assert_eq!(output.status.code(), Some(1), "expected exit 1, got {:?}", output.status);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("server did not start (exited early)"), "stderr missing early-exit reason: {stderr}");
    assert!(stderr.contains("cannot bind 127.0.0.1:0: address in use"), "stderr missing server log: {stderr}");
}

/// Compiles a stand-in content set `set` under `out`: the timings a run's guards are made from.
fn standin_content(out: &Path, set: &str) {
    let content = out.join("content").join(set);
    fs::create_dir_all(&content).expect("content dir");
    fs::write(content.join("client.json"), r#"{"visit":{"ticks":20,"timeout_ms":30000}}"#).expect("client.json");
    fs::write(content.join("server.json"), r#"{"tick_hz":30,"idle_timeout_ms":10000}"#).expect("server.json");
    fs::write(content.join("worldgen.json"), "{}").expect("worldgen.json");
    fs::write(
        content.join("view.json"),
        r#"{"camera":{"travel_ms":2500,"check_settle_frames":120,"viewpoints":[{"name":"near","hold_ms":1500}]}}"#,
    )
    .expect("view.json");
}

/// Builds a stand-in checkout/bundle layout for a frame run on `set` with a compiled content set,
/// unpacked assets marker, matching identity files, a synthetic `MORK_STAMP_SYS`, and
/// caller-provided stand-in server and headless client scripts. Does not create `run_dir`.
fn standin_frame_run_layout(
    work: &Work,
    set: &str,
    server_script: &str,
    seat_script: &str,
) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
    let out = work.file("out");
    let cargo = work.file("cargo");
    let run_dir = work.file("run");
    let stamp_sys = work.file("sys");

    standin_content(&out, set);

    fs::create_dir_all(out.join("assets")).expect("assets dir");
    fs::write(out.join("assets/.unpacked"), "").expect("assets/.unpacked");

    let id_text = "commit 0123456789abcdef\nchanges clean\nname 0123456789\n";
    fs::create_dir_all(out.join("linux")).expect("linux dir");
    fs::write(out.join("linux/identity"), id_text).expect("client identity");
    fs::create_dir_all(cargo.join("release")).expect("cargo release dir");
    fs::write(cargo.join("release/identity"), id_text).expect("server identity");

    let gov = stamp_sys.join("devices/system/cpu/cpu0/cpufreq");
    fs::create_dir_all(&gov).expect("cpufreq dir");
    fs::write(gov.join("scaling_governor"), "performance\n").expect("scaling_governor");

    write_script(&cargo.join("release/mork-server"), server_script);
    write_script(&out.join("linux/client"), seat_script);
    (out, cargo, run_dir, stamp_sys)
}

fn frame_run_command(run: &str, work: &Work, out: &Path, cargo: &Path, run_dir: &Path, stamp_sys: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_mork-harness"));
    cmd.args(["run", run])
        .env_remove("MORK_DISPLAY")
        .env_remove("MORK_SOFTWARE_RENDER")
        .env_remove("MORK_MEASURE_LOCK")
        .env("MORK_ROOT", work.folder.as_os_str())
        .env("MORK_OUT", out)
        .env_remove("MORK_MEASURED_VIEW")
        .env("CARGO_TARGET_DIR", cargo)
        .env("MORK_RUN_DIR", run_dir)
        .env("MORK_STAMP_SYS", stamp_sys)
        .env("MORK_BUSIEST_SAMPLE", "0");
    cmd
}

/// A drawn frame run with neither `MORK_DISPLAY` nor `MORK_SOFTWARE_RENDER=1` is refused (exit 2)
/// before creating `run_dir` or writing a stamp.
#[test]
fn frame_run_without_display_or_software_render_is_refused_without_run_dir() {
    let work = Work::new("frame-refused");
    let (out, cargo, run_dir, stamp_sys) =
        standin_frame_run_layout(&work, "doll-grounded", "#!/bin/sh\nexit 0\n", "#!/bin/sh\nexit 0\n");
    let output =
        frame_run_command("doll-grounded", &work, &out, &cargo, &run_dir, &stamp_sys).output().expect("harness runs");
    assert_eq!(output.status.code(), Some(2), "expected exit 2, got {:?}", output.status);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("doll-grounded draws on a real display: set MORK_DISPLAY, or MORK_SOFTWARE_RENDER=1"),
        "stderr missing display refusal: {stderr}"
    );
    assert!(!run_dir.exists(), "refused frame run must not create run_dir");
}

/// A server that exits at once under `MORK_SOFTWARE_RENDER=1` fails with exit 1, reports why with
/// its log, and ends its stamp as headless even if a stale client log beforehand named a GPU.
#[test]
fn frame_run_failed_server_start_ends_stamp_headless_despite_stale_client_log() {
    let work = Work::new("frame-server-fail");
    let (out, cargo, run_dir, stamp_sys) = standin_frame_run_layout(
        &work,
        "doll-grounded",
        "#!/bin/sh\nprintf 'cannot bind 127.0.0.1:0: address in use\\r\\n' >&2\nexit 1\n",
        "#!/bin/sh\nexit 0\n",
    );
    fs::create_dir_all(&run_dir).expect("run dir");
    fs::write(run_dir.join("doll-grounded-client.log"), "gpu vendor AMD | renderer VERDE | version 4.5 Mesa\n")
        .expect("stale client log");

    let output = frame_run_command("doll-grounded", &work, &out, &cargo, &run_dir, &stamp_sys)
        .env("MORK_SOFTWARE_RENDER", "1")
        .output()
        .expect("harness runs");
    assert_eq!(output.status.code(), Some(1), "expected exit 1, got {:?}", output.status);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("server did not start (exited early)"), "stderr missing server failure: {stderr}");
    assert!(stderr.contains("cannot bind 127.0.0.1:0: address in use"), "stderr missing server log: {stderr}");

    let stamp_text = fs::read_to_string(run_dir.join("doll-grounded.stamp")).expect("stamp written");
    assert!(stamp_text.contains("ticks-after "), "stamp must be ended:\n{stamp_text}");
    assert!(stamp_text.contains("gpu none:"), "stamp must record headless gpu:\n{stamp_text}");
    assert!(stamp_text.contains("render-path none: headless"), "stamp must record headless render-path:\n{stamp_text}");
}

/// A seated player that exits before printing `joined` fails the run with exit 1 and
/// "exited before joining", with the stamp ended.
#[test]
fn frame_run_failed_seat_join_reports_exit_before_joining_and_ends_stamp() {
    let work = Work::new("frame-seat-fail");
    let (out, cargo, run_dir, stamp_sys) = standin_frame_run_layout(
        &work,
        "doll-grounded",
        "#!/bin/sh\necho 'listening 127.0.0.1:4444'\nexec sleep 60\n",
        "#!/bin/sh\necho 'connection refused' >&2\nexit 1\n",
    );
    let output = frame_run_command("doll-grounded", &work, &out, &cargo, &run_dir, &stamp_sys)
        .env("MORK_SOFTWARE_RENDER", "1")
        .output()
        .expect("harness runs");
    assert_eq!(output.status.code(), Some(1), "expected exit 1, got {:?}", output.status);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("exited before joining"), "stderr missing seat failure: {stderr}");

    let stamp_text = fs::read_to_string(run_dir.join("doll-grounded.stamp")).expect("stamp written");
    assert!(stamp_text.contains("ticks-after "), "stamp must be ended:\n{stamp_text}");
    assert!(stamp_text.contains("gpu none:"), "stamp must record headless gpu:\n{stamp_text}");
}

/// Makes `stamp_sys` the sysfs of a laptop on mains at the firmware power profile `profile`.
fn standin_power(stamp_sys: &Path, profile: &str) {
    let firmware = stamp_sys.join("firmware/acpi");
    fs::create_dir_all(&firmware).expect("firmware dir");
    fs::write(firmware.join("platform_profile"), format!("{profile}\n")).expect("platform_profile");
    let mains = stamp_sys.join("class/power_supply/AC");
    fs::create_dir_all(&mains).expect("power_supply dir");
    fs::write(mains.join("type"), "Mains\n").expect("supply type");
    fs::write(mains.join("online"), "1\n").expect("supply online");
}

/// The run `run` as the reference machine measures it: on display `:0`, whose `xset` is the one given,
/// under the measurement lock held exclusively by the `flock` the harness runs under, as budget.sh
/// holds it.
fn measured_frame_command(
    run: &str,
    work: &Work,
    (out, cargo, run_dir, stamp_sys): &(PathBuf, PathBuf, PathBuf, PathBuf),
    xset: &str,
) -> Command {
    let bin = work.file("bin");
    write_script(&bin.join("xset"), xset);
    write_script(&bin.join("xrandr"), "#!/bin/sh\nexit 0\n");
    let lock = work.file("measure.lock");
    fs::write(&lock, "").expect("lock file");
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap_or_default());

    let inner = frame_run_command(run, work, out, cargo, run_dir, stamp_sys);
    let mut cmd = Command::new("flock");
    cmd.arg("-x").arg(&lock).arg(inner.get_program()).args(inner.get_args());
    for (name, value) in inner.get_envs() {
        match value {
            Some(value) => cmd.env(name, value),
            None => cmd.env_remove(name),
        };
    }
    cmd.env("PATH", path)
        .env("MORK_DISPLAY", ":0")
        .env("MORK_MEASURE_LOCK", &lock)
        // These runs last milliseconds: the machine's busy ticks, counted in whole ticks and read apart
        // from the wall clock, can put a loaded host's share past 100, so no share spoils them; load is
        // not what they test.
        .env("TEST_OTHERS_PERCENT", "1000000");
    cmd
}

/// A measured run whose server does not start is void, on the machine's firmware power profile, and
/// says so before its own failure: a run the machine spoiled is not one the code failed.
#[test]
fn a_measured_frame_run_whose_server_does_not_start_is_void_before_its_failure() {
    let work = Work::new("measured-server-fail");
    let layout = standin_frame_run_layout(
        &work,
        "base",
        "#!/bin/sh\nprintf 'cannot bind 127.0.0.1:0: address in use\\r\\n' >&2\nexit 1\n",
        "#!/bin/sh\nexit 0\n",
    );
    standin_power(&layout.3, "balanced");
    let output = measured_frame_command("frame", &work, &layout, "#!/bin/sh\necho 'Monitor is On'\n")
        .output()
        .expect("harness runs");
    assert_eq!(output.status.code(), Some(3), "expected exit 3 (void), got {:?}", output.status);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("the run held "), "the run was measured: {stdout}");
    assert!(
        stdout.contains("frame is void, neither pass nor fail") && stdout.contains("firmware power profile"),
        "stdout missing the void verdict naming the firmware profile: {stdout}"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.contains("cannot bind 127.0.0.1:0"), "the server's failure is not the run's: {stderr}");
    let stamp_text = fs::read_to_string(layout.2.join("frame.stamp")).expect("stamp written");
    assert!(stamp_text.contains("ticks-after "), "stamp must be ended:\n{stamp_text}");
}

/// A measured run whose one seated player leaves as soon as it has joined, on the firmware power
/// profile `profile`: what it said, and how it ended.
fn measured_run_whose_seat_left(name: &str, profile: &str) -> std::process::Output {
    let work = Work::new(name);
    let layout = standin_frame_run_layout(
        &work,
        "glow",
        "#!/bin/sh\necho 'listening 127.0.0.1:4444'\nexec sleep 60\n",
        "#!/bin/sh\necho 'joined as 1'\nexit 0\n",
    );
    write_script(&layout.0.join("linux/client-window"), "#!/bin/sh\nexit 0\n");
    standin_power(&layout.3, profile);
    measured_frame_command("frame-beam-night", &work, &layout, "#!/bin/sh\necho 'Monitor is On'\n")
        .output()
        .expect("harness runs")
}

/// A measured run that is void says nothing of the seat that left or the client that ran over before
/// its verdict: a seat that left the run is one the machine's load may have cost it.
#[test]
fn a_void_measured_frame_run_does_not_tell_of_a_seat_that_left_before_its_verdict() {
    let output = measured_run_whose_seat_left("measured-seat-left-void", "balanced");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(3), "expected exit 3 (void), got {:?}: {stdout}", output.status);
    assert!(stdout.contains("is void, neither pass nor fail"), "stdout missing the void verdict: {stdout}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.contains("seated player left"), "the seat's leaving is not the run's failure: {stderr}");
}

/// A measured run that counts tells the seat that left, after its verdict, and fails.
#[test]
fn a_counted_measured_frame_run_tells_of_a_seat_that_left_after_its_verdict() {
    let output = measured_run_whose_seat_left("measured-seat-left-counted", "performance");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "expected exit 1, got {:?}: {stdout}", output.status);
    assert!(stdout.contains("the run held "), "the run was measured: {stdout}");
    assert!(!stdout.contains("is void"), "the run counts: {stdout}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("seated player left"), "the kept reason is told: {stderr}");
}

/// A measured run whose display does not wake fails with the wake's reason, after the verdict that
/// the run counts has been said, and with its stamp ended.
#[test]
fn a_measured_frame_run_whose_display_does_not_wake_fails_after_its_verdict() {
    let work = Work::new("measured-wake-fail");
    let layout = standin_frame_run_layout(
        &work,
        "base",
        "#!/bin/sh\necho 'listening 127.0.0.1:4444'\nexec sleep 60\n",
        "#!/bin/sh\nexit 0\n",
    );
    standin_power(&layout.3, "performance");
    let output =
        measured_frame_command("frame", &work, &layout, "#!/bin/sh\necho 'unable to open display' >&2\nexit 1\n")
            .output()
            .expect("harness runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "expected exit 1, got {:?}: {stdout}", output.status);
    assert!(stdout.contains("the run held "), "the run was measured: {stdout}");
    assert!(!stdout.contains("is void"), "the run counts: {stdout}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("could not wake X display :0") && stderr.contains("unable to open display"),
        "stderr missing the wake reason: {stderr}"
    );
    let stamp_text = fs::read_to_string(layout.2.join("frame.stamp")).expect("stamp written");
    assert!(stamp_text.contains("ticks-after "), "stamp must be ended:\n{stamp_text}");
}

/// The stand-in layout of the visit runs: every set they run on, a server that fails to start with
/// `server_script`, and a windowed client that does nothing.
fn standin_visit_layout(work: &Work, server_script: &str) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
    let layout = standin_frame_run_layout(work, "base", server_script, "#!/bin/sh\nexit 0\n");
    for set in ["skewed", "first-person"] {
        standin_content(&layout.0, set);
    }
    write_script(&layout.0.join("linux/client-window"), "#!/bin/sh\nexit 0\n");
    layout
}

const SERVER_CANNOT_BIND: &str = "#!/bin/sh\nprintf 'cannot bind 127.0.0.1:0: address in use\\r\\n' >&2\nexit 1\n";
const SERVER_LISTENS: &str = "#!/bin/sh\necho 'listening 127.0.0.1:4444'\nexec sleep 60\n";

/// A drawn visit run with neither `MORK_DISPLAY` nor `MORK_SOFTWARE_RENDER=1` is refused (exit 2)
/// before its run folder, or the folder of its shot, is made.
#[test]
fn a_drawn_run_without_a_display_is_refused_before_its_run_dir() {
    for run in ["shot", "ui-screen", "first-person", "pitch", "walkers", "action"] {
        let work = Work::new(&format!("visit-refused-{run}"));
        let (out, cargo, run_dir, stamp_sys) = standin_visit_layout(&work, SERVER_LISTENS);
        let output = frame_run_command(run, &work, &out, &cargo, &run_dir, &stamp_sys).output().expect("harness runs");
        assert_eq!(output.status.code(), Some(2), "{run}: expected exit 2, got {:?}", output.status);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains(&format!("{run} draws on a real display: set MORK_DISPLAY, or MORK_SOFTWARE_RENDER=1")),
            "{run}: stderr missing display refusal: {stderr}"
        );
        assert!(!run_dir.exists(), "{run}: a refused run must not create run_dir");
        assert!(!out.join("shots").exists(), "{run}: a refused run must not create its shot's folder");
    }
}

/// A shot whose display does not wake fails with the wake's reason, after the verdict that the shot
/// counts has been said, with its stamp ended and no GPU named: the client never drew.
#[test]
fn a_shot_whose_display_does_not_wake_fails_after_its_verdict() {
    let work = Work::new("shot-wake-fail");
    let layout = standin_visit_layout(&work, SERVER_LISTENS);
    standin_power(&layout.3, "performance");
    let output =
        measured_frame_command("shot", &work, &layout, "#!/bin/sh\necho 'unable to open display' >&2\nexit 1\n")
            .output()
            .expect("harness runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "expected exit 1, got {:?}: {stdout}", output.status);
    assert!(stdout.contains("the run held "), "the shot was measured: {stdout}");
    assert!(!stdout.contains("is void"), "the shot counts: {stdout}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("could not wake X display :0") && stderr.contains("unable to open display"),
        "stderr missing the wake reason: {stderr}"
    );
    let stamp_text = fs::read_to_string(layout.2.join("shot.stamp")).expect("stamp written");
    assert!(stamp_text.contains("ticks-after "), "stamp must be ended:\n{stamp_text}");
    assert!(stamp_text.contains("gpu none:"), "no GPU is named of a client that never drew:\n{stamp_text}");
}

/// A shot the machine spoiled is void, and says nothing of its server that did not start: that failure
/// is not one the code made.
#[test]
fn a_void_shot_whose_server_does_not_start_tells_nothing_of_it() {
    let work = Work::new("shot-void-server-fail");
    let layout = standin_visit_layout(&work, SERVER_CANNOT_BIND);
    standin_power(&layout.3, "balanced");
    let output = measured_frame_command("shot", &work, &layout, "#!/bin/sh\necho 'Monitor is On'\n")
        .output()
        .expect("harness runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(3), "expected exit 3 (void), got {:?}: {stdout}", output.status);
    assert!(
        stdout.contains("shot is void, neither pass nor fail") && stdout.contains("firmware power profile"),
        "stdout missing the void verdict naming the firmware profile: {stdout}"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.contains("cannot bind 127.0.0.1:0"), "the server's failure is not the run's: {stderr}");
    let stamp_text = fs::read_to_string(layout.2.join("shot.stamp")).expect("stamp written");
    assert!(stamp_text.contains("ticks-after "), "stamp must be ended:\n{stamp_text}");
}

/// A ui-screen whose server does not start fails with its server's log, its stamp ended as one that
/// drew nothing though an earlier run's client log names a GPU, and no check of that log.
#[test]
fn a_ui_screen_whose_server_does_not_start_fails_with_its_stamp_ended_headless() {
    let work = Work::new("ui-screen-server-fail");
    let (out, cargo, run_dir, stamp_sys) = standin_visit_layout(&work, SERVER_CANNOT_BIND);
    fs::create_dir_all(&run_dir).expect("run dir");
    fs::write(
        run_dir.join("ui-screen-client.log"),
        "gpu vendor AMD | renderer VERDE | version 4.5 Mesa\ndeclined: art your game lacks\nui: the player quit\n",
    )
    .expect("stale client log");
    let output = frame_run_command("ui-screen", &work, &out, &cargo, &run_dir, &stamp_sys)
        .env("MORK_SOFTWARE_RENDER", "1")
        .output()
        .expect("harness runs");
    assert_eq!(output.status.code(), Some(1), "expected exit 1, got {:?}", output.status);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("server did not start (exited early)"), "stderr missing server failure: {stderr}");
    assert!(stderr.contains("cannot bind 127.0.0.1:0: address in use"), "stderr missing server log: {stderr}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    for said in [&stdout, &stderr] {
        assert!(
            !said.contains("was not declined") && !said.contains("did not quit") && !said.contains("did not report"),
            "no check of a log the run did not write: {said}"
        );
    }
    let stamp_text = fs::read_to_string(run_dir.join("ui-screen.stamp")).expect("stamp written");
    assert!(stamp_text.contains("ticks-after "), "stamp must be ended:\n{stamp_text}");
    assert!(stamp_text.contains("gpu none:"), "stamp must record headless gpu:\n{stamp_text}");
    assert!(stamp_text.contains("render-path none: headless"), "stamp must record headless render-path:\n{stamp_text}");
}

/// A ui-screen the machine spoiled is void, and says nothing of the display that would not wake.
#[test]
fn a_void_ui_screen_whose_display_does_not_wake_tells_nothing_of_it() {
    let work = Work::new("ui-screen-void-wake-fail");
    let layout = standin_visit_layout(&work, SERVER_LISTENS);
    standin_power(&layout.3, "balanced");
    let output =
        measured_frame_command("ui-screen", &work, &layout, "#!/bin/sh\necho 'unable to open display' >&2\nexit 1\n")
            .output()
            .expect("harness runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(3), "expected exit 3 (void), got {:?}: {stdout}", output.status);
    assert!(
        stdout.contains("ui-screen is void, neither pass nor fail") && stdout.contains("firmware power profile"),
        "stdout missing the void verdict naming the firmware profile: {stdout}"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.contains("could not wake X display"), "the display's failure is not the run's: {stderr}");
    let stamp_text = fs::read_to_string(layout.2.join("ui-screen.stamp")).expect("stamp written");
    assert!(stamp_text.contains("ticks-after "), "stamp must be ended:\n{stamp_text}");
}

/// A first-person visit whose server does not start fails the run with its stamp ended; no later visit
/// starts and no check is made of the visits that did not run.
#[test]
fn a_first_person_visit_whose_server_does_not_start_fails_with_its_stamp_ended() {
    let work = Work::new("first-person-server-fail");
    let (out, cargo, run_dir, stamp_sys) = standin_visit_layout(&work, SERVER_CANNOT_BIND);
    let output = frame_run_command("first-person", &work, &out, &cargo, &run_dir, &stamp_sys)
        .env("MORK_SOFTWARE_RENDER", "1")
        .output()
        .expect("harness runs");
    assert_eq!(output.status.code(), Some(1), "expected exit 1, got {:?}", output.status);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("server did not start (exited early)"), "stderr missing server failure: {stderr}");
    assert!(stderr.contains("cannot bind 127.0.0.1:0: address in use"), "stderr missing server log: {stderr}");
    assert!(run_dir.join("first-person-ahead-server.log").is_file(), "the first visit's server was started");
    assert!(!run_dir.join("first-person-down-server.log").exists(), "no later visit starts");
    let stdout = String::from_utf8_lossy(&output.stdout);
    for said in [&stdout, &stderr] {
        assert!(
            !said.contains("shot: eyes") && !said.contains("not from its eyes") && !said.contains("shots in"),
            "no check of visits that did not run: {said}"
        );
    }
    let stamp_text = fs::read_to_string(run_dir.join("first-person.stamp")).expect("stamp written");
    assert!(stamp_text.contains("ticks-after "), "stamp must be ended:\n{stamp_text}");
    assert!(stamp_text.contains("gpu none:"), "stamp must record headless gpu:\n{stamp_text}");
}

/// `harness run play` is a person's session on the display of their shell: with none it is refused
/// (exit 2) before anything is made.
#[test]
fn play_without_a_display_is_refused_before_anything_starts() {
    let work = Work::new("play-refused");
    let (out, cargo, run_dir, stamp_sys) = standin_visit_layout(&work, SERVER_LISTENS);
    let output = frame_run_command("play", &work, &out, &cargo, &run_dir, &stamp_sys)
        .env_remove("DISPLAY")
        .output()
        .expect("harness runs");
    assert_eq!(output.status.code(), Some(2), "expected exit 2, got {:?}", output.status);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("DISPLAY is not set"), "stderr missing the display refusal: {stderr}");
    assert!(!run_dir.exists(), "a refused play must not create run_dir");
}

/// A play whose server does not start says why with the server's log, and opens no window.
#[test]
fn play_with_a_server_that_does_not_start_says_why_with_its_log() {
    let work = Work::new("play-server-fail");
    let (out, cargo, run_dir, stamp_sys) = standin_visit_layout(&work, SERVER_CANNOT_BIND);
    let output = frame_run_command("play", &work, &out, &cargo, &run_dir, &stamp_sys)
        .env("DISPLAY", ":99")
        .output()
        .expect("harness runs");
    assert_eq!(output.status.code(), Some(1), "expected exit 1, got {:?}", output.status);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("server did not start (exited early)"), "stderr missing server failure: {stderr}");
    assert!(stderr.contains("cannot bind 127.0.0.1:0: address in use"), "stderr missing server log: {stderr}");
    assert!(!run_dir.join("play-client.log").exists(), "no window was opened");
}
