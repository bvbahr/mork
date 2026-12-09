//! Running one rung: the run that exists today for the trial's load (`Script`), in a folder of its own
//! (`MORK_RUN_DIR`, env.sh) and a process group of its own, its output kept beside its logs, its
//! processes' resident memory polled against the trial's cap, whatever of it is left ended when it
//! exits or passes the cap, and its outcome read from its exit and its logs. The void verdict is the
//! rung run's own (the limits slice's DESIGN.md, Shape); the driver reads it from the exit code.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::sys::Signal;
use crate::trial::logs::{self, Grounds, Logs, Verdict};
use crate::trial::plan::{Kind, Plan, Trial};
use crate::trial::walk::{Outcome, Rungs};
use crate::{Exit, machine, sys, verdict};

/// What a rung of the trial runs, and the names its run gives its logs.
struct Script {
    file: &'static str,
    arguments: Vec<String>,
    environment: Vec<(&'static str, String)>,
    /// The run's name, which its stamp and logs are named after.
    name: &'static str,
    /// The log its figures are read from, and its server's where it starts one.
    log: &'static str,
    server_log: Option<&'static str>,
}

fn script(kind: Kind, value: u32) -> Script {
    match kind {
        Kind::Actors => Script {
            file: "crowd.sh",
            arguments: vec![value.to_string()],
            environment: Vec::new(),
            name: "crowd",
            log: "crowd-client.log",
            server_log: Some("crowd-server.log"),
        },
        Kind::View => Script {
            file: "frame-unsynced.sh",
            arguments: vec![format!("trial-view-{value}")],
            environment: Vec::new(),
            name: "frame-unsynced",
            log: "frame-unsynced-client.log",
            server_log: Some("frame-unsynced-server.log"),
        },
        Kind::Players => Script {
            file: "world.sh",
            arguments: vec!["--ignored".into(), "players_limit".into()],
            environment: vec![("MORK_TRIAL_PLAYERS", value.to_string())],
            name: "world",
            log: "world.log",
            server_log: None,
        },
    }
}

/// The file a rung run's output goes to, beside the logs its run writes.
pub const CONSOLE: &str = "console.log";

/// How often the rung run's resident memory is read.
const POLL: Duration = Duration::from_millis(250);

/// How long the rung run's processes are given to end when asked before they are made to.
const GRACE: Duration = Duration::from_secs(5);

/// One rung run, as the report gives it.
#[derive(Debug)]
pub struct Made {
    pub value: u32,
    /// Its count among the runs of its rung, from 1.
    pub run: u32,
    /// Its folder, under the trial's.
    pub folder: PathBuf,
    /// The status it exited with; `None` when the driver ended it at the memory cap, or a signal did.
    pub exit: Option<i32>,
    pub outcome: Outcome,
    /// For a run that failed though it exited 0, why: its logs broke the instrument.
    pub failure: Option<String>,
    pub logs: Logs,
    /// Its stamp, under the trial's folder, when it wrote one.
    pub stamp: Option<PathBuf>,
    /// Per limit, for a run that ran, what its verdict rested on.
    pub grounds: Vec<Grounds>,
    /// The most resident memory its process tree held at a poll, and the cap it was held to.
    pub resident_peak: u64,
    pub memory_cap: u64,
    /// What the polls cost the machine the run measures on.
    pub polls: Polls,
}

/// The driver's memory polls over a rung run, each a pass over `/proc` on this process's thread: how
/// many, and their wall time in all and at the longest, in microseconds. Their CPU is among the
/// others' share the run's stamp counts, as the driver is not the run; this says how much of it was the
/// driver's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Polls {
    pub count: u64,
    pub total_us: u64,
    pub longest_us: u64,
}

impl Polls {
    fn add(&mut self, took: Duration) {
        let us = u64::try_from(took.as_micros()).unwrap_or(u64::MAX);
        self.count += 1;
        self.total_us = self.total_us.saturating_add(us);
        self.longest_us = self.longest_us.max(us);
    }
}

/// Runs a trial's rungs from the folder the scripts run from, into the trial's folder.
pub struct Runner<'a> {
    pub root: &'a Path,
    pub folder: &'a Path,
    pub plan: &'a Plan,
    pub trial: &'a Trial,
    pub made: Vec<Made>,
    pub out: &'a mut dyn Write,
}

/// The memory the kernel says is available to start new work without swapping, in bytes.
fn memory_available() -> Result<u64, Exit> {
    let meminfo = fs::read_to_string("/proc/meminfo")?;
    meminfo
        .lines()
        .find_map(|line| line.strip_prefix("MemAvailable:")?.trim().strip_suffix(" kB")?.parse::<u64>().ok())
        .map(|kib| kib * 1024)
        .ok_or_else(|| Exit::fail("trial: /proc/meminfo gives no MemAvailable"))
}

/// The machine's processes as one pass over `/proc` read them: each one's children and group.
struct Table {
    children: BTreeMap<u32, Vec<u32>>,
    group: BTreeMap<u32, u32>,
}

impl Table {
    fn read() -> Self {
        let mut table = Self { children: BTreeMap::new(), group: BTreeMap::new() };
        for entry in fs::read_dir("/proc").into_iter().flatten().filter_map(Result::ok) {
            let Some(pid) = entry.file_name().to_str().and_then(|name| name.parse().ok()) else { continue };
            if let Some((parent, group)) = machine::parent_and_group(pid) {
                table.children.entry(parent).or_default().push(pid);
                table.group.insert(pid, group);
            }
        }
        table
    }

    fn children(&self, pid: u32) -> impl Iterator<Item = u32> + '_ {
        self.children.get(&pid).into_iter().flatten().copied()
    }

    /// The process, while it is there, and every process below it.
    fn tree(&self, root: u32, found: &mut BTreeSet<u32>) {
        if self.group.contains_key(&root) && found.insert(root) {
            for child in self.children(root) {
                self.tree(child, found);
            }
        }
    }
}

/// The variable in a rung run's environment that names it, which every process it starts inherits, so
/// that one it left is known as its own wherever it went (`Processes`).
const OWNER: &str = "MORK_TRIAL_RUN";

/// Whether a process's environment holds the entry, `<name>=<value>`.
fn carries(pid: u32, entry: &str) -> bool {
    fs::read(format!("/proc/{pid}/environ"))
        .is_ok_and(|environ| environ.split(|byte| *byte == 0).any(|said| said == entry.as_bytes()))
}

/// A rung run's processes: the run's own and every one below it, and every one it left that this
/// process adopted (`sys::adopt_orphans`). The ownership is the run's name in their environment
/// (`OWNER`), unique to the run, so an orphan is the run's however soon its parent ended, even before
/// any pass over `/proc` saw it under the run; a process seen once stays the run's to reap.
struct Processes {
    run: u32,
    owner: String,
    seen: BTreeSet<u32>,
}

impl Processes {
    /// A name for the next rung run, unique to it: this process's pid and a count of its runs.
    fn owner() -> String {
        static RUNS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let run = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        format!("{}-{run}", std::process::id())
    }

    /// The processes of the run started as `run`, whose environment names it `owner`.
    fn new(run: u32, owner: String) -> Self {
        Self { run, owner, seen: BTreeSet::new() }
    }

    /// The run's processes there are now, from one pass over `/proc`.
    fn now(&mut self) -> Vec<u32> {
        let table = Table::read();
        let mut found = BTreeSet::new();
        table.tree(self.run, &mut found);
        let entry = format!("{OWNER}={}", self.owner);
        let left = table
            .children(std::process::id())
            .filter(|pid| *pid != self.run && (self.seen.contains(pid) || carries(*pid, &entry)));
        for pid in left.collect::<Vec<_>>() {
            table.tree(pid, &mut found);
        }
        self.seen.extend(&found);
        found.into_iter().collect()
    }

    /// Ends whatever of the run is left: asks its group and each of its processes to end, gives them the
    /// grace, then makes those still there end, reaping each as it does. Refused when one outlives
    /// even that, which only a process stuck in the kernel does.
    fn end(&mut self, grace: Duration) -> Result<(), Exit> {
        for (signal, wait) in [(Signal::Terminate, grace), (Signal::Kill, grace)] {
            sys::signal_group(self.run, signal);
            self.now().into_iter().for_each(|pid| sys::signal(pid, signal));
            let deadline = Instant::now() + wait;
            loop {
                self.seen.iter().for_each(|&pid| sys::reap(pid));
                if self.now().is_empty() {
                    return Ok(());
                }
                if Instant::now() > deadline {
                    break;
                }
                thread::sleep(Duration::from_millis(20));
            }
        }
        Err(Exit::fail(format!("trial: the rung run's processes {:?} outlive SIGKILL", self.now())))
    }
}

/// The resident memory of the processes, in bytes; one that has ended holds none.
fn resident(pids: &[u32], page: u64) -> u64 {
    pids.iter()
        .filter_map(|pid| {
            let statm = fs::read_to_string(format!("/proc/{pid}/statm")).ok()?;
            statm.split_whitespace().nth(1)?.parse::<u64>().ok()
        })
        .sum::<u64>()
        * page
}

impl Runner<'_> {
    /// The rung run's process: the trial's script in the rung's folder, its output to its console.
    fn spawn(&self, script: &Script, folder: &Path, owner: &str) -> Result<std::process::Child, Exit> {
        fs::create_dir_all(folder)?;
        let console = File::create(folder.join(CONSOLE))?;
        // The run inherits the measurement lock's descriptor, as every script under the one that took
        // it does (lock.rs), so it finds itself measured and does not wait again. It leads a group of its
        // own, which ending it signals whole, and carries its name to all it starts (`Processes`).
        Command::new(self.root.join("scripts").join(script.file))
            .process_group(0)
            .args(&script.arguments)
            .envs(script.environment.iter().map(|(name, value)| (name, value)))
            .env("MORK_RUN_DIR", folder)
            .env(OWNER, owner)
            .stdin(Stdio::null())
            .stdout(console.try_clone()?)
            .stderr(console)
            .spawn()
            .map_err(|error| Exit::fail(format!("trial: {} does not start: {error}", script.file)))
    }

    /// The outcome of a run that exited: ran, judged; void; or failed, and why when its logs say. A view
    /// rung's run that is void only because its window never opened, where the void rule finds nothing
    /// else, is the view's cap: the view did not become whole in the window's longest wait.
    fn outcome(
        &mut self,
        script: &Script,
        exit: Option<i32>,
        logs: Result<&Logs, &String>,
        stamp: Option<&Path>,
    ) -> Result<(Outcome, Vec<Grounds>, Option<String>), Exit> {
        Ok(match (exit, logs) {
            (Some(0), Err(broken)) => (Outcome::Failed, Vec::new(), Some(broken.clone())),
            (Some(0), Ok(logs)) => {
                let judged: Result<Vec<_>, _> =
                    self.trial.limits.iter().map(|limit| logs::judge(limit, self.plan, logs)).collect();
                match judged {
                    Ok(judged) => {
                        let (verdicts, grounds) = judged.into_iter().unzip();
                        (Outcome::Ran(verdicts), grounds, None)
                    }
                    Err(missing) => (Outcome::Failed, Vec::new(), Some(missing)),
                }
            }
            (Some(status), logs) if i32::from(verdict::VOID) == status => {
                let unopened = self.trial.kind == Kind::View && logs.is_ok_and(Logs::unopened);
                let capped = match stamp {
                    Some(stamp) if unopened => verdict::join_capped(script.name, stamp, self.out)?,
                    _ => false,
                };
                (if capped { Outcome::CappedJoin } else { Outcome::Void }, Vec::new(), None)
            }
            _ => (Outcome::Failed, Vec::new(), None),
        })
    }

    fn said(outcome: &Outcome) -> String {
        match outcome {
            Outcome::Ran(verdicts) => verdicts.iter().map(Verdict::word).collect::<Vec<_>>().join(", "),
            Outcome::Void => "void".into(),
            Outcome::Failed => "failed".into(),
            Outcome::CappedMemory => "capped by memory".into(),
            Outcome::CappedJoin => "capped by the join".into(),
        }
    }
}

impl Rungs for Runner<'_> {
    fn run(&mut self, rung: usize) -> Result<Outcome, Exit> {
        let value = self.trial.rungs[rung];
        let run = u32::try_from(self.made.iter().filter(|made| made.value == value).count() + 1).unwrap_or(u32::MAX);
        let folder = PathBuf::from("rungs").join(format!("{value}-{run}"));
        let script = script(self.trial.kind, value);
        let memory_cap = memory_available()? / 100 * self.plan.memory_cap_percent;
        let page = sys::page_size()?;
        writeln!(self.out, "trial {}: rung {value} {}, run {run}", self.trial.kind.name(), self.trial.kind.unit())?;
        let owner = Processes::owner();
        let mut child = self.spawn(&script, &self.folder.join(&folder), &owner)?;
        let mut processes = Processes::new(child.id(), owner);
        let mut resident_peak = 0;
        let mut polls = Polls::default();
        let exit = loop {
            if let Some(status) = child.try_wait()? {
                break Some(status.code());
            }
            let polled = Instant::now();
            resident_peak = resident_peak.max(resident(&processes.now(), page));
            polls.add(polled.elapsed());
            if resident_peak > memory_cap {
                break None;
            }
            thread::sleep(POLL);
        };
        // What the run left, or the run itself at the cap, is ended before the next run starts.
        processes.end(GRACE)?;
        let capped = exit.is_none();
        let exit = exit.flatten();
        let read = |name: &str| fs::read_to_string(self.folder.join(&folder).join(name)).unwrap_or_default();
        let logs = Logs::read(&format!("{}\n{}", read(script.log), script.server_log.map(read).unwrap_or_default()));
        let stamp = folder.join(format!("{}.stamp", script.name));
        let stamp = self.folder.join(&stamp).is_file().then_some(stamp);
        let (outcome, grounds, failure) = if capped {
            (Outcome::CappedMemory, Vec::new(), None)
        } else {
            let stamp = stamp.as_ref().map(|stamp| self.folder.join(stamp));
            self.outcome(&script, exit, logs.as_ref(), stamp.as_deref())?
        };
        let why = failure.as_ref().map(|why| format!(" ({why})")).unwrap_or_default();
        writeln!(self.out, "trial {}: rung {value}, run {run}: {}{why}", self.trial.kind.name(), Self::said(&outcome))?;
        self.made.push(Made {
            value,
            run,
            folder,
            exit,
            outcome: outcome.clone(),
            failure,
            logs: logs.unwrap_or_default(),
            stamp,
            grounds,
            resident_peak,
            memory_cap,
            polls,
        });
        Ok(outcome)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A run that will not end when asked, and leaves a process that will not either, is made to end
    /// within its grace, and nothing of it is left.
    #[test]
    fn ending_a_run_makes_what_will_not_end_end_within_its_grace() {
        sys::adopt_orphans().unwrap();
        let owner = Processes::owner();
        let mut child = Command::new("sh")
            .args(["-c", "trap '' TERM; (trap '' TERM; setsid sleep 60 & sleep 60) & sleep 60"])
            .process_group(0)
            .env(OWNER, &owner)
            .spawn()
            .unwrap();
        let mut processes = Processes::new(child.id(), owner);
        let started = Instant::now();
        while processes.now().len() < 4 && started.elapsed() < Duration::from_secs(5) {
            thread::sleep(Duration::from_millis(20));
        }
        let pids = processes.now();
        assert!(pids.len() >= 4, "the run and what it started: {pids:?}");
        let ending = Instant::now();
        processes.end(Duration::from_millis(300)).unwrap();
        assert!(ending.elapsed() < Duration::from_secs(2), "bounded: {:?}", ending.elapsed());
        assert!(child.try_wait().is_err() || child.try_wait().unwrap().is_some(), "the run is reaped");
        for pid in pids {
            assert!(machine::parent(pid).is_none(), "process {pid} is left");
        }
    }

    /// A process the run leaves in a session of its own, its parent gone before any pass saw it, is
    /// still the run's: adopted, it carries the run's name.
    #[test]
    fn a_process_left_before_it_was_seen_is_the_runs() {
        sys::adopt_orphans().unwrap();
        let owner = Processes::owner();
        let mut child = Command::new("sh")
            .args(["-c", "setsid sleep 60 & exit 0"])
            .process_group(0)
            .env(OWNER, &owner)
            .spawn()
            .unwrap();
        let mut processes = Processes::new(child.id(), owner);
        assert!(child.wait().unwrap().success(), "the run ended at once, its process unseen");
        let started = Instant::now();
        let mut left = processes.now();
        while left.is_empty() && started.elapsed() < Duration::from_secs(5) {
            thread::sleep(Duration::from_millis(20));
            left = processes.now();
        }
        assert!(!left.is_empty(), "the orphan is found as the run's");
        processes.end(Duration::from_millis(300)).unwrap();
        for pid in left {
            assert!(machine::parent(pid).is_none(), "process {pid} is left");
        }
    }
}
