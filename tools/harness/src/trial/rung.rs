//! Running one rung: the run that exists today for the trial's load (`Script`), in a folder of its own
//! (`MORK_RUN_DIR`, env.sh), its output kept beside its logs, its process tree's resident memory polled
//! against the trial's cap, and its outcome read from its exit and its logs. The void verdict is the
//! rung run's own (the limits slice's DESIGN.md, Shape); the driver reads it from the exit code.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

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
    /// The log its figures are read from.
    log: &'static str,
}

fn script(kind: Kind, value: u32) -> Script {
    match kind {
        Kind::Actors => Script {
            file: "crowd.sh",
            arguments: vec![value.to_string()],
            environment: Vec::new(),
            name: "crowd",
            log: "crowd-client.log",
        },
        Kind::View => Script {
            file: "frame-unsynced.sh",
            arguments: vec![format!("trial-view-{value}")],
            environment: Vec::new(),
            name: "frame-unsynced",
            log: "frame-unsynced-client.log",
        },
        Kind::Players => Script {
            file: "world.sh",
            arguments: vec!["--ignored".into(), "players_limit".into()],
            environment: vec![("MORK_TRIAL_PLAYERS", value.to_string())],
            name: "world",
            log: "world.log",
        },
    }
}

/// The file a rung run's output goes to, beside the logs its run writes.
pub const CONSOLE: &str = "console.log";

/// How often the rung run's resident memory is read.
const POLL: Duration = Duration::from_millis(250);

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
    pub logs: Logs,
    /// Its stamp, under the trial's folder, when it wrote one.
    pub stamp: Option<PathBuf>,
    /// Per limit, for a run that ran, what its verdict rested on.
    pub grounds: Vec<Grounds>,
    /// The most resident memory its process tree held at a poll, and the cap it was held to.
    pub resident_peak: u64,
    pub memory_cap: u64,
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

/// The process and every process below it, parents before their children.
fn tree(root: u32) -> Vec<u32> {
    let mut children: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for entry in fs::read_dir("/proc").into_iter().flatten().filter_map(Result::ok) {
        let Some(pid) = entry.file_name().to_str().and_then(|name| name.parse().ok()) else { continue };
        if let Some(parent) = machine::parent(pid) {
            children.entry(parent).or_default().push(pid);
        }
    }
    let mut found = vec![root];
    let mut seen = BTreeSet::from([root]);
    let mut next = 0;
    while let Some(&pid) = found.get(next) {
        next += 1;
        for &child in children.get(&pid).into_iter().flatten() {
            if seen.insert(child) {
                found.push(child);
            }
        }
    }
    found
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
    fn spawn(&self, script: &Script, folder: &Path) -> Result<std::process::Child, Exit> {
        fs::create_dir_all(folder)?;
        let console = File::create(folder.join(CONSOLE))?;
        // The run inherits the measurement lock's descriptor, as every script under the one that took
        // it does (lock.rs), so it finds itself measured and does not wait again.
        Command::new(self.root.join("scripts").join(script.file))
            .args(&script.arguments)
            .envs(script.environment.iter().map(|(name, value)| (name, value)))
            .env("MORK_RUN_DIR", folder)
            .stdin(Stdio::null())
            .stdout(console.try_clone()?)
            .stderr(console)
            .spawn()
            .map_err(|error| Exit::fail(format!("trial: {} does not start: {error}", script.file)))
    }

    /// The outcome of a run that exited: ran, judged; void; or failed. A view rung's run that is void
    /// only because its window never opened, on a host the void rule says was quiet, is the view's
    /// cap: the view did not become whole in the window's longest wait.
    fn outcome(
        &mut self,
        exit: Option<i32>,
        logs: &Logs,
        stamp: Option<&Path>,
    ) -> Result<(Outcome, Vec<Grounds>), Exit> {
        Ok(match exit {
            Some(0) => {
                let (verdicts, grounds) =
                    self.trial.limits.iter().map(|limit| logs::judge(limit, self.plan, logs)).unzip();
                (Outcome::Ran(verdicts), grounds)
            }
            Some(status) if i32::from(verdict::VOID) == status => {
                let unopened = self.trial.kind == Kind::View && logs.unopened();
                let counts = match stamp {
                    Some(stamp) if unopened => verdict::counts(stamp, self.out)?,
                    _ => false,
                };
                (if counts { Outcome::CappedJoin } else { Outcome::Void }, Vec::new())
            }
            _ => (Outcome::Failed, Vec::new()),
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
        let mut child = self.spawn(&script, &self.folder.join(&folder))?;
        let mut resident_peak = 0;
        let exit = loop {
            if let Some(status) = child.try_wait()? {
                break status.code();
            }
            let pids = tree(child.id());
            resident_peak = resident_peak.max(resident(&pids, page));
            if resident_peak > memory_cap {
                // Children first, so that none is left without the parent that would reap it.
                pids.iter().rev().for_each(|&pid| sys::terminate(pid));
                child.wait()?;
                break None;
            }
            thread::sleep(POLL);
        };
        let read = |name: &str| fs::read_to_string(self.folder.join(&folder).join(name)).unwrap_or_default();
        let logs = Logs::read(&read(script.log));
        let stamp = folder.join(format!("{}.stamp", script.name));
        let stamp = self.folder.join(&stamp).is_file().then_some(stamp);
        let (outcome, grounds) = if exit.is_none() && resident_peak > memory_cap {
            (Outcome::CappedMemory, Vec::new())
        } else {
            self.outcome(exit, &logs, stamp.as_ref().map(|stamp| self.folder.join(stamp)).as_deref())?
        };
        writeln!(self.out, "trial {}: rung {value}, run {run}: {}", self.trial.kind.name(), Self::said(&outcome))?;
        self.made.push(Made {
            value,
            run,
            folder,
            exit,
            outcome: outcome.clone(),
            logs,
            stamp,
            grounds,
            resident_peak,
            memory_cap,
        });
        Ok(outcome)
    }
}
