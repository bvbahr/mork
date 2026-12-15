//! Process supervision for harness runs: one `Supervisor` scope that adopts orphans and catches
//! HUP, INT and TERM, and one `Process` type that owns a child's process group, ends and reaps it
//! on drop, on a panic and on a caught signal, and waits for log lines or exit with deadlines.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::sys::Signal;
use crate::{Done, Exit, machine, sys};

/// Poll cadence for child exit and log lines (finer than the shell's 0.1 s).
const POLL: Duration = Duration::from_millis(10);

/// Default grace period between `SIGTERM` and `SIGKILL` when stopping a process group or leftovers.
pub const DEFAULT_GRACE: Duration = Duration::from_secs(2);

/// Maximum wait after `SIGKILL` before giving up on a process stuck in uninterruptible sleep.
const KILL_REAP_CAP: Duration = Duration::from_secs(5);

/// Scope for a supervised run: adopts orphans (`PR_SET_CHILD_SUBREAPER`) and catches HUP, INT and
/// TERM. Dropping it ends and reaps any descendants still alive (such as grandchildren left by
/// wine or Xvfb after their parent exited) so their CPU counts as the run's own and nothing leaks.
pub struct Supervisor {
    grace: Duration,
}

impl Supervisor {
    pub fn enter() -> Result<Self, Exit> {
        sys::adopt_orphans()?;
        sys::catch_signals()?;
        Ok(Self { grace: DEFAULT_GRACE })
    }

    /// Runs `body` under a `Supervisor`, reaping all processes and descendants before returning,
    /// and turning any caught HUP, INT or TERM signal into an unjudged `128 + n` exit.
    pub fn run(body: impl FnOnce() -> Done) -> Done {
        let result = {
            let _supervisor = Self::enter()?;
            body()
        };
        if let Some(sig) = sys::caught_signal() {
            return Err(sys::signal_exit(sig));
        }
        result
    }
}

impl Drop for Supervisor {
    fn drop(&mut self) {
        reap_descendants(self.grace);
    }
}

/// Ends and reaps any remaining descendants of this process.
pub(crate) fn reap_descendants(grace: Duration) {
    while sys::try_wait_any().is_some() {}
    let me = std::process::id();
    let mut left = descendants_of(me);
    if left.is_empty() {
        return;
    }
    for &pid in &left {
        sys::signal(pid, Signal::Terminate);
    }
    let started = Instant::now();
    while !left.is_empty() && started.elapsed() < grace {
        while sys::try_wait_any().is_some() {}
        left = descendants_of(me);
        if left.is_empty() {
            return;
        }
        thread::sleep(POLL);
    }
    if !left.is_empty() {
        let kill_started = Instant::now();
        while !left.is_empty() && kill_started.elapsed() < KILL_REAP_CAP {
            for &pid in &left {
                sys::signal(pid, Signal::Kill);
            }
            while sys::try_wait_any().is_some() {}
            left = descendants_of(me);
            if left.is_empty() {
                break;
            }
            thread::sleep(POLL);
        }
    }
}

/// How a pass finds a process and every process below it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Find {
    /// Down the kernel's list of each thread's children (`/proc/<pid>/task/<tid>/children`), reading
    /// only the run's processes and threads.
    Children,
    /// Over every process's parent in `/proc` (`Table`), where the kernel keeps no such list, as it
    /// does only when built with `CONFIG_PROC_CHILDREN`.
    Scan,
}

impl Find {
    /// The way this machine's kernel allows.
    pub(crate) fn available() -> Self {
        if Path::new("/proc/thread-self/children").exists() { Self::Children } else { Self::Scan }
    }

    /// The process, while it is there, and every process below it, as `/proc` gives them now.
    pub(crate) fn tree(self, root: u32) -> BTreeSet<u32> {
        let mut found = BTreeSet::new();
        match self {
            Self::Children => children_tree(root, &mut found),
            Self::Scan => Table::read().tree(root, &mut found),
        }
        found
    }
}

/// A child is on the list of the thread that started it, so every thread's list is read.
fn children_tree(root: u32, found: &mut BTreeSet<u32>) {
    let Ok(threads) = fs::read_dir(format!("/proc/{root}/task")) else { return };
    if !found.insert(root) {
        return;
    }
    for thread in threads.filter_map(Result::ok) {
        let Ok(children) = fs::read_to_string(thread.path().join("children")) else { continue };
        for child in children.split_whitespace().filter_map(|child| child.parse().ok()) {
            children_tree(child, found);
        }
    }
}

/// The machine's processes as one pass over `/proc` read them: which are there, and each one's
/// children.
struct Table {
    there: BTreeSet<u32>,
    children: BTreeMap<u32, Vec<u32>>,
}

impl Table {
    fn read() -> Self {
        let mut table = Self { there: BTreeSet::new(), children: BTreeMap::new() };
        for entry in fs::read_dir("/proc").into_iter().flatten().filter_map(Result::ok) {
            let Some(pid) = entry.file_name().to_str().and_then(|name| name.parse().ok()) else { continue };
            if let Some(parent) = machine::parent(pid) {
                table.children.entry(parent).or_default().push(pid);
                table.there.insert(pid);
            }
        }
        table
    }

    fn children(&self, pid: u32) -> impl Iterator<Item = u32> + '_ {
        self.children.get(&pid).into_iter().flatten().copied()
    }

    fn tree(&self, root: u32, found: &mut BTreeSet<u32>) {
        if self.there.contains(&root) && found.insert(root) {
            for child in self.children(root) {
                self.tree(child, found);
            }
        }
    }
}

/// Every descendant of `root` currently visible in `/proc` (excluding `root` itself).
fn descendants_of(root: u32) -> Vec<u32> {
    Find::available().tree(root).into_iter().filter(|&pid| pid != root).collect()
}

/// Outcome of waiting for a line in a process's log.
#[derive(Debug, PartialEq, Eq)]
pub enum LineWait<T> {
    Found(T),
    ProcessEnded { log: String },
    TimedOut { log: String },
}

/// Outcome of waiting for a process to exit within a deadline.
#[derive(Debug)]
pub enum WaitOutcome {
    Exited(ExitStatus),
    TimedOut,
}

/// Reads `log` with carriage returns stripped (for wine output).
pub fn read_log(log: &Path) -> String {
    fs::read(log).map(|bytes| String::from_utf8_lossy(&bytes).replace('\r', "")).unwrap_or_default()
}

/// A supervised child process in its own process group. Dropping it ends and reaps the group.
pub struct Process {
    child: Child,
    pgid: u32,
    grace: Duration,
    reaped: bool,
    group_done: bool,
}

impl Process {
    /// Spawns `command` in its own process group with `PR_SET_PDEATHSIG`, stdin closed, and
    /// stdout/stderr redirected to `log`, which is created and truncated before the child starts
    /// so that a log left by an earlier run is never read as this one's.
    pub fn spawn_logged(command: &mut Command, log: &Path) -> Result<Self, Exit> {
        Self::spawn_logged_with_header(command, log, "")
    }

    /// Like `spawn_logged`, writing `header` to the freshly truncated `log` before the child runs
    /// (for example, `gpus at launch:` ahead of a windowed client's output).
    pub fn spawn_logged_with_header(command: &mut Command, log: &Path, header: &str) -> Result<Self, Exit> {
        use std::io::Write;
        if let Some(parent) = log.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut file = File::create(log)?;
        if !header.is_empty() {
            file.write_all(header.as_bytes())?;
            file.flush()?;
        }
        let err = file.try_clone()?;
        command.stdin(Stdio::null()).stdout(Stdio::from(file)).stderr(Stdio::from(err));
        Self::spawn(command)
    }

    /// Spawns `command` in its own process group with `PR_SET_PDEATHSIG`, stdin/stdout/stderr null.
    pub fn spawn_quiet(command: &mut Command) -> Result<Self, Exit> {
        command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        Self::spawn(command)
    }

    fn spawn(command: &mut Command) -> Result<Self, Exit> {
        if let Some(sig) = sys::caught_signal() {
            return Err(sys::signal_exit(sig));
        }
        sys::isolate_child(command);
        let child = command.spawn()?;
        let pgid = child.id();
        Ok(Self { child, pgid, grace: DEFAULT_GRACE, reaped: false, group_done: false })
    }

    #[cfg(test)]
    pub fn with_grace(mut self, grace: Duration) -> Self {
        self.grace = grace;
        self
    }

    fn poll_exit(&mut self) -> Result<Option<ExitStatus>, Exit> {
        if self.reaped {
            return Ok(None);
        }
        if let Some(status) = self.child.try_wait()? {
            self.reaped = true;
            self.check_group_done();
            return Ok(Some(status));
        }
        Ok(None)
    }

    /// Non-blocking liveness poll: true while the child process has not exited.
    pub(crate) fn running(&mut self) -> bool {
        if self.reaped {
            return false;
        }
        matches!(self.poll_exit(), Ok(None))
    }

    /// Waits up to `deadline` for a condition over the whole CR-stripped log to hold. Stops at
    /// once if the process exits first, or if HUP/INT/TERM is caught.
    pub fn wait_for_log<T>(
        &mut self,
        log: &Path,
        deadline: Duration,
        mut check: impl FnMut(&str) -> Option<T>,
    ) -> Result<LineWait<T>, Exit> {
        let started = Instant::now();
        loop {
            if let Some(sig) = sys::caught_signal() {
                self.stop();
                return Err(sys::signal_exit(sig));
            }
            // Ask whether the process ended before reading the log, so a line written right
            // before exit is never missed.
            let ended = self.reaped || self.poll_exit()?.is_some();
            let text = read_log(log);
            if let Some(found) = check(&text) {
                return Ok(LineWait::Found(found));
            }
            if ended {
                return Ok(LineWait::ProcessEnded { log: text });
            }
            if started.elapsed() >= deadline {
                return Ok(LineWait::TimedOut { log: text });
            }
            thread::sleep(POLL);
        }
    }

    /// Waits up to `deadline` for a line in `log` (CR-stripped) that `parse` accepts. Stops at
    /// once if the process exits first, or if HUP/INT/TERM is caught.
    pub fn wait_for_line<T>(
        &mut self,
        log: &Path,
        deadline: Duration,
        mut parse: impl FnMut(&str) -> Option<T>,
    ) -> Result<LineWait<T>, Exit> {
        self.wait_for_log(log, deadline, |text| text.lines().find_map(&mut parse))
    }

    /// Holds for `duration` while the process remains running. Returns `Ok(true)` if the process
    /// stayed alive through `duration`, `Ok(false)` if it exited early, or `Err(signal_exit)` if
    /// HUP/INT/TERM was caught.
    pub fn hold_alive(&mut self, duration: Duration) -> Result<bool, Exit> {
        let started = Instant::now();
        loop {
            if let Some(sig) = sys::caught_signal() {
                self.stop();
                return Err(sys::signal_exit(sig));
            }
            if self.reaped || self.poll_exit()?.is_some() {
                return Ok(false);
            }
            if started.elapsed() >= duration {
                return Ok(true);
            }
            thread::sleep(POLL);
        }
    }

    /// Waits up to `deadline` for the process to exit. Stops and reaps the group if `deadline`
    /// elapses or if HUP/INT/TERM is caught.
    pub fn wait_within(&mut self, deadline: Duration) -> Result<WaitOutcome, Exit> {
        let started = Instant::now();
        loop {
            if let Some(sig) = sys::caught_signal() {
                self.stop();
                return Err(sys::signal_exit(sig));
            }
            if let Some(status) = self.poll_exit()? {
                return Ok(WaitOutcome::Exited(status));
            }
            if started.elapsed() >= deadline {
                self.stop();
                return Ok(WaitOutcome::TimedOut);
            }
            thread::sleep(POLL);
        }
    }

    /// Once the leader is reaped, drains any reparented group members and retires `self.pgid` as
    /// soon as the group is gone so later calls never signal or reap a reused pgid.
    fn check_group_done(&mut self) -> bool {
        if self.group_done {
            return true;
        }
        if self.reaped {
            while sys::try_wait_group(self.pgid).is_some() {}
            if !sys::group_alive(self.pgid) {
                self.group_done = true;
            }
        }
        self.group_done
    }

    /// Reaps the direct child (first, so `std::process::Child` keeps ownership of its wait) and
    /// any reparented members of `self.pgid`, retiring `self.pgid` once the entire group is gone.
    fn group_gone(&mut self) -> bool {
        if self.group_done {
            return true;
        }
        if !self.reaped && matches!(self.child.try_wait(), Ok(Some(_))) {
            self.reaped = true;
        }
        self.check_group_done()
    }

    /// Ends the process group with `SIGTERM`, escalating to `SIGKILL` after `self.grace`, and
    /// reaps the direct child and any reparented group members.
    pub fn stop(&mut self) {
        if self.group_gone() {
            return;
        }
        sys::signal_group(self.pgid, Signal::Terminate);
        let started = Instant::now();
        while started.elapsed() < self.grace {
            if self.group_gone() {
                return;
            }
            thread::sleep(POLL);
        }
        self.kill_now();
    }

    /// Ends the process group immediately with `SIGKILL` and reaps the direct child and any
    /// reparented group members.
    pub fn kill_now(&mut self) {
        if self.group_gone() {
            return;
        }
        let started = Instant::now();
        while started.elapsed() < KILL_REAP_CAP {
            sys::signal_group(self.pgid, Signal::Kill);
            if self.group_gone() {
                return;
            }
            thread::sleep(POLL);
        }
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    struct Work(PathBuf);

    impl Work {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("mork-harness-{}-process-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("work dir created");
            Self(dir)
        }

        fn file(&self, name: &str) -> PathBuf {
            self.0.join(name)
        }

        fn fifo(&self, name: &str) -> (PathBuf, File) {
            let path = self.file(name);
            let status = Command::new("mkfifo").arg(&path).status().expect("mkfifo runs");
            assert!(status.success(), "mkfifo failed for {}", path.display());
            let hold = File::options().read(true).write(true).open(&path).expect("fifo opens");
            (path, hold)
        }
    }

    impl Drop for Work {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn line_wait_finds_a_line_already_written_and_strips_cr() {
        let work = Work::new("already");
        let log = work.file("out.log");
        let mut command = Command::new("sh");
        command.args(["-c", "printf 'listening 127.0.0.1:4321\\r\\n'; exec sleep 60"]);
        let mut proc = Process::spawn_logged(&mut command, &log).unwrap();
        // Wait for the line to appear; even if already written before the first poll it is found.
        let found = proc
            .wait_for_line(&log, Duration::from_secs(5), |line| line.strip_prefix("listening ").map(str::to_owned))
            .unwrap();
        assert_eq!(found, LineWait::Found("127.0.0.1:4321".to_owned()));
        // A second wait on the same log finds the line already there immediately.
        let again = proc
            .wait_for_line(&log, Duration::from_millis(50), |line| line.strip_prefix("listening ").map(str::to_owned))
            .unwrap();
        assert_eq!(again, LineWait::Found("127.0.0.1:4321".to_owned()));
    }

    #[test]
    fn line_wait_finds_a_line_that_comes_late() {
        use std::io::Write;
        let work = Work::new("late");
        let log = work.file("out.log");
        let (gate, mut hold) = work.fifo("gate");
        let mut released = false;
        let mut command = Command::new("sh");
        command.args([
            "-c",
            &format!("echo 'starting'; read x < '{}'; echo 'ready: late'; exec sleep 60", gate.display()),
        ]);
        let mut proc = Process::spawn_logged(&mut command, &log).unwrap();
        let found = proc
            .wait_for_line(&log, Duration::from_secs(5), |line| {
                if line == "starting" && !released {
                    writeln!(hold, "go").expect("fifo write");
                    released = true;
                }
                line.strip_prefix("ready: ").map(str::to_owned)
            })
            .unwrap();
        assert!(released, "expected late-release gate to fire during wait_for_line");
        assert_eq!(found, LineWait::Found("late".to_owned()));
    }

    #[test]
    fn line_wait_times_out_when_the_line_never_comes() {
        let work = Work::new("never");
        let log = work.file("out.log");
        let mut command = Command::new("sh");
        command.args(["-c", "printf 'still starting\\r\\n'; exec sleep 60"]);
        let mut proc = Process::spawn_logged(&mut command, &log).unwrap();
        let started =
            proc.wait_for_line(&log, Duration::from_secs(5), |line| (line == "still starting").then_some(())).unwrap();
        assert_eq!(started, LineWait::Found(()));
        let wait = proc
            .wait_for_line(&log, Duration::from_millis(80), |line| line.strip_prefix("listening ").map(str::to_owned))
            .unwrap();
        assert_eq!(wait, LineWait::TimedOut { log: "still starting\n".to_owned() });
    }

    #[test]
    fn line_wait_stops_at_once_when_the_process_ends_first_and_returns_the_log() {
        let work = Work::new("ended-first");
        let log = work.file("out.log");
        let mut command = Command::new("sh");
        command.args(["-c", "printf 'fatal: port in use\\r\\n'; exit 1"]);
        let mut proc = Process::spawn_logged(&mut command, &log).unwrap();
        let wait = proc
            .wait_for_line(&log, Duration::from_secs(5), |line| line.strip_prefix("listening ").map(str::to_owned))
            .unwrap();
        assert_eq!(wait, LineWait::ProcessEnded { log: "fatal: port in use\n".to_owned() });
    }

    #[test]
    fn spawn_logged_empties_a_stale_log_before_starting() {
        use std::io::Write;
        let work = Work::new("stale");
        let log = work.file("out.log");
        fs::write(&log, "joined: stale\n").unwrap();
        let (gate, mut hold) = work.fifo("gate");
        let mut command = Command::new("sh");
        command.args(["-c", &format!("read x < '{}'; echo 'joined: fresh'; exec sleep 60", gate.display())]);
        let mut proc = Process::spawn_logged(&mut command, &log).unwrap();
        assert!(read_log(&log).is_empty(), "stale log was not emptied before child ran");
        writeln!(hold, "go").expect("fifo write");
        let found = proc
            .wait_for_line(&log, Duration::from_secs(5), |line| line.strip_prefix("joined: ").map(str::to_owned))
            .unwrap();
        assert_eq!(found, LineWait::Found("fresh".to_owned()));
    }

    #[test]
    fn process_escalates_to_sigkill_after_grace_on_drop() {
        let work = Work::new("ignore-term");
        let log = work.file("out.log");
        let mut command = Command::new("sh");
        command.args(["-c", "trap '' TERM; echo ready; exec sleep 60"]);
        let mut proc = Process::spawn_logged(&mut command, &log).unwrap().with_grace(Duration::from_millis(150));
        let pid = proc.pgid;
        let ready = proc.wait_for_line(&log, Duration::from_secs(5), |line| (line == "ready").then_some(())).unwrap();
        assert_eq!(ready, LineWait::Found(()));
        let started = Instant::now(); // wall: guard
        drop(proc);
        assert!(started.elapsed() >= Duration::from_millis(150), "killed before grace elapsed"); // wall: guard
        assert!(!Path::new(&format!("/proc/{pid}")).exists(), "process {pid} still exists after drop");
    }

    #[test]
    fn process_stop_ends_and_reaps_non_leader_group_member_ignoring_sigterm() {
        let work = Work::new("group-member-ignore-term");
        let log = work.file("out.log");
        let mut command = Command::new("sh");
        command.args(["-c", "(trap '' TERM; sh -c 'echo bg $$; exec sleep 60') & exec sleep 60"]);
        let mut proc = Process::spawn_logged(&mut command, &log).unwrap().with_grace(Duration::from_millis(150));
        let leader = proc.pgid;
        let LineWait::Found(bg_pid) = proc
            .wait_for_line(&log, Duration::from_secs(5), |line| line.strip_prefix("bg ").map(str::to_owned))
            .unwrap()
        else {
            panic!("background group member never announced its pid");
        };
        assert!(Path::new(&format!("/proc/{bg_pid}")).exists(), "member {bg_pid} running before drop");
        let started = Instant::now(); // wall: guard
        drop(proc);
        assert!(started.elapsed() >= Duration::from_millis(150), "escalated before grace elapsed for group member"); // wall: guard
        assert!(!Path::new(&format!("/proc/{leader}")).exists(), "leader {leader} still exists after drop");
        assert!(!Path::new(&format!("/proc/{bg_pid}")).exists(), "group member {bg_pid} still exists after drop");
    }

    #[test]
    fn process_stop_ends_surviving_group_member_after_leader_already_exited() {
        let work = Work::new("leader-exited-member-alive");
        let log = work.file("out.log");
        let (ready, _hold) = work.fifo("ready");
        let mut command = Command::new("sh");
        command.args([
            "-c",
            &format!(
                "sh -c 'echo bg $$; echo $$ > \"{}\"; exec sleep 60' & read x < '{}'; exit 0",
                ready.display(),
                ready.display()
            ),
        ]);
        let mut proc = Process::spawn_logged(&mut command, &log).unwrap().with_grace(Duration::from_millis(150));
        let outcome = proc.wait_within(Duration::from_secs(5)).unwrap();
        assert!(matches!(outcome, WaitOutcome::Exited(status) if status.success()), "leader did not exit cleanly");
        let bg_pid = read_log(&log)
            .lines()
            .find_map(|line| line.strip_prefix("bg ").map(str::to_owned))
            .expect("background group member announced its pid before leader exited");
        assert!(Path::new(&format!("/proc/{bg_pid}")).exists(), "member {bg_pid} running after leader exited");
        drop(proc);
        assert!(!Path::new(&format!("/proc/{bg_pid}")).exists(), "group member {bg_pid} survived drop");
    }

    #[test]
    fn process_retires_pgid_once_group_is_gone_and_stop_sends_no_signal() {
        let work = Work::new("pgid-retired");
        let log = work.file("victim.log");
        let mut short = Command::new("sh");
        short.args(["-c", "exit 0"]);
        let mut proc = Process::spawn_quiet(&mut short).unwrap();
        let outcome = proc.wait_within(Duration::from_secs(5)).unwrap();
        assert!(matches!(outcome, WaitOutcome::Exited(status) if status.success()));
        assert!(proc.group_done, "single-process child should retire its pgid on exit");

        // Start a live victim in its own process group (ignoring SIGTERM so an accidental stop
        // would also stall for grace) and point the retired Process at the victim's pgid to
        // simulate kernel pgid reuse.
        let mut victim_cmd = Command::new("sh");
        victim_cmd.args(["-c", "trap '' TERM; echo ready; exec sleep 60"]);
        let mut victim = Process::spawn_logged(&mut victim_cmd, &log).unwrap().with_grace(Duration::from_millis(50));
        let ready = victim.wait_for_line(&log, Duration::from_secs(5), |line| (line == "ready").then_some(())).unwrap();
        assert_eq!(ready, LineWait::Found(()));
        let victim_pgid = victim.pgid;
        assert!(sys::group_alive(victim_pgid), "victim group should be alive");

        proc.pgid = victim_pgid;
        proc.stop();
        proc.kill_now();
        drop(proc);

        assert!(victim.poll_exit().unwrap().is_none(), "retired Process signalled reused pgid");
        assert!(sys::group_alive(victim_pgid), "victim group should still be alive after retired Process dropped");

        // Also check the stop() -> group_done path on a process stopped directly.
        let mut stopped_cmd = Command::new("sh");
        stopped_cmd.args(["-c", "exec sleep 60"]);
        let mut stopped = Process::spawn_quiet(&mut stopped_cmd).unwrap();
        stopped.stop();
        assert!(stopped.group_done, "stop() should retire pgid once the group is gone");
        stopped.pgid = victim_pgid;
        stopped.stop();
        stopped.kill_now();
        drop(stopped);

        assert!(victim.poll_exit().unwrap().is_none(), "stopped Process signalled reused pgid");
        assert!(sys::group_alive(victim_pgid), "victim group should still be alive after second retired Process");

        drop(victim);
        assert!(!sys::group_alive(victim_pgid), "victim group should be gone after its own drop");
    }
}
