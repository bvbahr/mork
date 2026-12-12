//! Running one rung: the run that exists today for the trial's load (`Script`), in a folder of its own
//! (`MORK_RUN_DIR`, env.sh) under a supervisor of its own (`supervise`), its output kept beside its
//! logs, its processes' resident memory polled against the trial's cap, whatever of it is left ended
//! when it exits or passes the cap, and its outcome read from its exit and its logs. The void verdict is the
//! rung run's own (the limits slice's DESIGN.md, Shape); the driver reads it from the exit code.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Child;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::sys::{Ended, Signal};
use crate::trial::logs::{self, Grounds, Logs, Unwhole, Verdict};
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

/// The driver's memory polls over a rung run, each a pass over its processes on this process's
/// thread: how many; their elapsed latency, from a pass's start to its end, in all and at the longest;
/// and the CPU the driver's thread spent on them, their cost to the machine the run measures on, which
/// the run's stamp counts among the others' share as the driver is not the run. In microseconds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Polls {
    pub count: u64,
    pub elapsed_us: u64,
    pub longest_us: u64,
    pub cpu_us: u64,
}

impl Polls {
    fn add(&mut self, elapsed: Duration, cpu_us: u64) {
        let us = u64::try_from(elapsed.as_micros()).unwrap_or(u64::MAX);
        self.count += 1;
        self.elapsed_us = self.elapsed_us.saturating_add(us);
        self.longest_us = self.longest_us.max(us);
        self.cpu_us = self.cpu_us.saturating_add(cpu_us);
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

/// How a pass finds a process and every process below it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Find {
    /// Down the kernel's list of each thread's children (`/proc/<pid>/task/<tid>/children`), reading
    /// only the run's processes and threads.
    Children,
    /// Over every process's parent in `/proc` (`Table`), where the kernel keeps no such list, as it
    /// does only when built with `CONFIG_PROC_CHILDREN`.
    Scan,
}

impl Find {
    /// The way this machine's kernel allows.
    fn available() -> Self {
        if Path::new("/proc/thread-self/children").exists() { Self::Children } else { Self::Scan }
    }

    /// The process, while it is there, and every process below it, as `/proc` gives them now.
    fn tree(self, root: u32) -> BTreeSet<u32> {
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
        // The kernel writes only pids there, so every word parses.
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

/// The file in a rung run's folder its supervisor says how the run ended in: `exit <code>` or `signal
/// <number>`.
const ENDED: &str = "run.ended";

/// `harness trial supervise <ended-file> <script> <argument>...`: a rung run's supervisor, the driver's
/// child, which starts the script as its own and adopts every process below it whose parent ends
/// (`sys::adopt_orphans`). So every process the run starts stays below the supervisor until it is
/// reaped, whatever session, group or environment it takes, by construction (`Processes`). It reaps
/// each as it ends, zombies included, says how the script ended in the file as it does, and ends
/// itself once none is left: its end is what says the run is over (`Processes::end`). A failure to
/// say how the script ended does not end it before that; it fails with it once none is left.
pub fn supervise(ended: &Path, script: &str, arguments: &[&str]) -> crate::Done {
    sys::adopt_orphans()?;
    let run = Command::new(script)
        .args(arguments)
        .stdin(Stdio::null())
        .spawn()
        .map_err(|error| Exit::fail(format!("trial: {script} does not start: {error}")))?
        .id();
    let mut said = Ok(());
    while let Some((pid, how)) = sys::wait_any() {
        if pid == run {
            let how = match how {
                Ended::Exit(code) => format!("exit {code}"),
                Ended::Signal(number) => format!("signal {number}"),
            };
            let part = ended.with_extension("part");
            said = fs::write(&part, how).and_then(|()| fs::rename(&part, ended)).map_err(|error| {
                Exit::fail(format!("trial: how the run ended cannot be said in {}: {error}", ended.display()))
            });
        }
    }
    said
}

/// The command that starts a rung run's supervisor over the script, its arguments to follow: this
/// harness, in a process group of its own.
fn supervisor(ended: &Path, script: &Path) -> Result<Command, Exit> {
    let mut command = Command::new(std::env::current_exe()?);
    command.process_group(0).args(["trial", "supervise"]).arg(ended).arg(script).stdin(Stdio::null());
    Ok(command)
}

/// How the rung run ended, once its supervisor has said.
fn run_ended(file: &Path) -> Result<Option<Ended>, Exit> {
    let Ok(said) = fs::read_to_string(file) else { return Ok(None) };
    let how = match said.split_once(' ') {
        Some(("exit", code)) => code.parse().ok().map(Ended::Exit),
        Some(("signal", number)) => number.parse().ok().map(Ended::Signal),
        _ => None,
    };
    how.map(Some).ok_or_else(|| Exit::fail(format!("trial: {} says '{said}'", file.display())))
}

/// A rung run's processes: its supervisor and every process below it, which are all the run's own
/// and only the run's, as the supervisor adopts what the run leaves (`supervise`). Both ways of finding
/// them (`Find`) follow the one relation, a process's parent, so neither covers more than the other;
/// an orphan never leaves the subtree, re-parented to the supervisor. A pass can miss a process for a
/// moment, either way: one re-parented to the supervisor after the supervisor was read, or one whose
/// parent was reaped between reads. The kernel's lists add two such moments: a list skips a child as
/// a sibling is reaped while it is read, and the children of a thread that ends move to another
/// thread of its process, whose list may have been read already. The next pass finds it, and nothing
/// rests on one pass: `end` stops only at the supervisor's end.
struct Processes {
    supervisor: u32,
    find: Find,
}

impl Processes {
    /// The way of finding the run's processes is chosen once a run, as the kernel does not change.
    fn new(supervisor: u32) -> Self {
        Self { supervisor, find: Find::available() }
    }

    /// The supervisor and the run's processes there are now, from one pass.
    fn now(&self) -> Vec<u32> {
        self.find.tree(self.supervisor).into_iter().collect()
    }

    /// Ends whatever of the run is left below the supervisor, and the supervisor with it: until the
    /// supervisor has ended, which it does only once it has reaped every process below it, each pass
    /// finds the processes below it again and asks each to end (SIGTERM), for the grace, then makes
    /// them (SIGKILL), so one a pass missed or one started since is signalled on the next. A pass that
    /// finds none says nothing: only the supervisor's end does. Refused, the supervisor made to end
    /// too, when it has not ended a grace after the kills began, which only a process stuck in the
    /// kernel brings about; the supervisor is then reaped if it ends within a second, and the failure
    /// said either way, naming what was left.
    fn end(&self, supervisor: &mut Child, grace: Duration) -> Result<(), Exit> {
        let started = Instant::now();
        while supervisor.try_wait()?.is_none() {
            let spent = started.elapsed();
            let left: Vec<u32> = self.now().into_iter().filter(|pid| *pid != self.supervisor).collect();
            if spent > grace * 3 {
                supervisor.kill()?;
                let reaping = Instant::now();
                let mut reaped = supervisor.try_wait()?.is_some();
                while !reaped && reaping.elapsed() < REAP_WAIT {
                    thread::sleep(Duration::from_millis(20));
                    reaped = supervisor.try_wait()?.is_some();
                }
                let supervisor = if reaped { "killed and reaped" } else { "killed, not yet reaped" };
                return Err(Exit::fail(format!(
                    "trial: the rung run's supervisor had not ended {:?} after it was asked ({supervisor}), its \
                     processes {left:?} outliving SIGKILL",
                    grace * 3
                )));
            }
            let signal = if spent < grace { Signal::Terminate } else { Signal::Kill };
            for pid in left {
                sys::signal(pid, signal);
            }
            thread::sleep(Duration::from_millis(20));
        }
        Ok(())
    }
}

/// How long a supervisor killed at the cleanup's deadline is waited for, to reap it, before the
/// failure is said all the same.
const REAP_WAIT: Duration = Duration::from_secs(1);

/// The CPU time of the calling thread, in microseconds.
fn thread_cpu_us() -> u64 {
    u64::try_from(sys::thread_cpu().as_micros()).unwrap_or(u64::MAX)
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

/// The outcome of a rung run that said it is void. The view's own reasons are read only of a view
/// rung's run whose window says nothing else against it (`Logs::unwhole`), and only where its own gate
/// finds no other reason (`gate`, asked only then); any other run is void.
///
/// A window that never opened is the join's cap: the view was not whole in the window's longest wait.
/// A window that closed with the view not whole is `VoidUnwhole`, a void the walk runs again and caps on
/// the third in a row.
fn void_outcome(
    kind: Kind,
    logs: Option<&Logs>,
    gate: &mut dyn FnMut() -> Result<bool, Exit>,
) -> Result<Outcome, Exit> {
    let unwhole = if kind == Kind::View { logs.and_then(Logs::unwhole) } else { None };
    Ok(match unwhole {
        Some(unwhole) if gate()? => match unwhole {
            Unwhole::Unopened => Outcome::CappedJoin,
            Unwhole::AtClose => Outcome::VoidUnwhole,
        },
        _ => Outcome::Void,
    })
}

impl Runner<'_> {
    /// The rung run's process: the trial's script in the rung's folder, its output to its console.
    /// The rung run's supervisor (`supervise`), this harness again, which starts the trial's script.
    fn spawn(&self, script: &Script, folder: &Path) -> Result<Child, Exit> {
        fs::create_dir_all(folder)?;
        let console = File::create(folder.join(CONSOLE))?;
        // The run inherits the measurement lock's descriptor, as every script under the one that took
        // it does (lock.rs), so it finds itself measured and does not wait again.
        let mut supervisor = supervisor(&folder.join(ENDED), &self.root.join("scripts").join(script.file))?;
        supervisor
            .args(&script.arguments)
            .envs(script.environment.iter().map(|(name, value)| (name, value)))
            .env("MORK_RUN_DIR", folder)
            .stdout(console.try_clone()?)
            .stderr(console)
            .spawn()
            .map_err(|error| Exit::fail(format!("trial: {} does not start: {error}", script.file)))
    }

    /// The outcome of a run that exited: ran, judged; void, or capped by the view (`void_outcome`); or
    /// failed, and why when its logs say.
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
                let mut gate = || match stamp {
                    Some(stamp) => verdict::view_capped(script.name, stamp, self.out),
                    None => Ok(false),
                };
                (void_outcome(self.trial.kind, logs.ok(), &mut gate)?, Vec::new(), None)
            }
            _ => (Outcome::Failed, Vec::new(), None),
        })
    }

    fn said(outcome: &Outcome) -> String {
        match outcome {
            Outcome::Ran(verdicts) => verdicts.iter().map(Verdict::word).collect::<Vec<_>>().join(", "),
            Outcome::Void => "void".into(),
            Outcome::VoidUnwhole => "void, the view not whole as its window closed".into(),
            Outcome::Failed => "failed".into(),
            Outcome::CappedMemory => "capped by memory".into(),
            Outcome::CappedJoin => "capped by the join".into(),
            Outcome::CappedWhole => "capped by keeping the view whole".into(),
        }
    }
}

impl Rungs for Runner<'_> {
    fn reread(&mut self, outcome: &Outcome) -> Result<(), Exit> {
        let made = self.made.last_mut().expect("the walk rereads a run it made");
        made.outcome = outcome.clone();
        writeln!(
            self.out,
            "trial {}: rung {}, run {}: {}, the third in a row",
            self.trial.kind.name(),
            made.value,
            made.run,
            Self::said(outcome)
        )?;
        Ok(())
    }

    fn run(&mut self, rung: usize) -> Result<Outcome, Exit> {
        let value = self.trial.rungs[rung];
        let run = u32::try_from(self.made.iter().filter(|made| made.value == value).count() + 1).unwrap_or(u32::MAX);
        let folder = PathBuf::from("rungs").join(format!("{value}-{run}"));
        let script = script(self.trial.kind, value);
        let memory_cap = memory_available()? / 100 * self.plan.memory_cap_percent;
        let page = sys::page_size()?;
        writeln!(self.out, "trial {}: rung {value} {}, run {run}", self.trial.kind.name(), self.trial.kind.unit())?;
        let ended = self.folder.join(&folder).join(ENDED);
        let mut supervisor = self.spawn(&script, &self.folder.join(&folder))?;
        let processes = Processes::new(supervisor.id());
        let mut resident_peak = 0;
        let mut polls = Polls::default();
        let exit = loop {
            // Read in this order, the supervisor's end cannot pass unseen the file it wrote before.
            let supervisor_gone = supervisor.try_wait()?.is_some();
            if let Some(how) = run_ended(&ended)? {
                break Some(match how {
                    Ended::Exit(code) => Some(code),
                    Ended::Signal(_) => None,
                });
            }
            if supervisor_gone {
                break Some(None);
            }
            let (polled, cpu) = (Instant::now(), thread_cpu_us());
            resident_peak = resident_peak.max(resident(&processes.now(), page));
            polls.add(polled.elapsed(), thread_cpu_us().saturating_sub(cpu));
            if resident_peak > memory_cap {
                break None;
            }
            thread::sleep(POLL);
        };
        // What the run left, or the run itself at the cap, is ended before the next run starts.
        processes.end(&mut supervisor, GRACE)?;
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
    use std::io::{BufRead, BufReader};

    /// A void view rung run whose window never opened is the join's cap, and one whose window closed
    /// not whole is `VoidUnwhole`, each only where its gate finds nothing else. Another trial's run, a
    /// window that is also short, or none, is void, and its gate is not asked.
    #[test]
    fn a_void_view_rung_is_read_as_the_view_only_where_its_window_and_gate_say_so() {
        let window = |tail: &str| {
            Logs::read(&format!(
                "window: 1500 frames over 20012 ms, 74.9 fps; process cpu 30000 ms; view 100/100/100 chunks at open, \
                 100/98/100 at close, 900 live pages, 300 runs drawn{tail}\n"
            ))
            .unwrap()
        };
        let unopened = Logs::read("window: none, the view was not whole in 60000 ms; view 10/9/100 chunks\n").unwrap();
        let (at_close, short) = (window("; not whole at close"), window("; not whole at close; short of 2000 frames"));
        let outcome = |kind: Kind, logs: Option<&Logs>, quiet: bool| {
            let mut asked = false;
            let outcome = void_outcome(kind, logs, &mut || {
                asked = true;
                Ok(quiet)
            })
            .unwrap();
            (outcome, asked)
        };
        assert_eq!(outcome(Kind::View, Some(&unopened), true), (Outcome::CappedJoin, true));
        assert_eq!(outcome(Kind::View, Some(&at_close), true), (Outcome::VoidUnwhole, true));
        assert_eq!(outcome(Kind::View, Some(&at_close), false), (Outcome::Void, true), "the gate found more");
        assert_eq!(outcome(Kind::View, Some(&short), true), (Outcome::Void, false), "short of its frames too");
        assert_eq!(outcome(Kind::View, Some(&window("")), true), (Outcome::Void, false), "whole: void for the host");
        assert_eq!(outcome(Kind::View, None, true), (Outcome::Void, false), "logs that do not read");
        assert_eq!(outcome(Kind::Actors, Some(&at_close), true), (Outcome::Void, false), "not the view trial");
    }

    /// A shell that starts a shell below it, which starts a sleep and says both pids; then, told to on
    /// its input, starts a sleep of its own and says its pid. The waits keep every process there until
    /// the test kills them.
    const TREE: &str = "sh -c 'sleep 60 & echo $$ $!; wait' & read go; sleep 60 & echo $!; wait";

    /// A tree of processes started for a test, killed whole as the test ends, however it ends.
    struct Started(Child);

    impl Drop for Started {
        fn drop(&mut self) {
            for pid in Find::Scan.tree(self.0.id()) {
                sys::signal(pid, Signal::Kill);
            }
            let _ = self.0.wait();
        }
    }

    fn pids(line: Option<std::io::Result<String>>) -> Vec<u32> {
        let line = line.expect("the tree says its pids").expect("the tree's output reads");
        line.split_whitespace().map(|pid| pid.parse().expect("a pid")).collect()
    }

    /// The tests below prove the children lists where the kernel keeps them, and the scan against
    /// itself where it does not; this one says when a machine that runs the suite proves only the scan.
    #[test]
    fn this_kernel_keeps_the_children_lists() {
        assert_eq!(Find::available(), Find::Children, "the kernel has no CONFIG_PROC_CHILDREN");
    }

    #[test]
    fn the_lists_find_a_grandchild_and_a_process_started_between_passes_as_the_scan_does() {
        let find = Find::available();
        let mut tree = Started(
            Command::new("sh")
                .args(["-c", TREE])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .expect("sh starts"),
        );
        let root = tree.0.id();
        let mut said = BufReader::new(tree.0.stdout.take().expect("the tree's output")).lines();
        let [child, grandchild] = pids(said.next())[..] else { panic!("the tree says two pids") };
        let first = find.tree(root);
        assert_eq!(first, BTreeSet::from([root, child, grandchild]));
        assert_eq!(Find::Scan.tree(root), first, "the scan finds the same");
        writeln!(tree.0.stdin.as_mut().expect("the tree's input"), "go").expect("the tree is told");
        let [started] = pids(said.next())[..] else { panic!("the tree says one pid") };
        let second = find.tree(root);
        assert_eq!(second, BTreeSet::from([root, child, grandchild, started]));
        assert_eq!(Find::Scan.tree(root), second, "the scan finds the same");
    }

    /// A child is on the list of the thread that started it, here one that is not the process's first,
    /// kept alive until the pass is done so the child stays on its list. The test process may have
    /// other children, so only this one is asked after.
    #[test]
    fn the_lists_find_a_child_another_thread_started() {
        let (say_child, child) = std::sync::mpsc::channel();
        let (say_done, done) = std::sync::mpsc::channel::<()>();
        let thread = thread::spawn(move || {
            let started = Started(Command::new("sleep").arg("60").spawn().expect("sleep starts"));
            say_child.send(started.0.id()).expect("the test hears the child");
            let _ = done.recv();
        });
        let child = child.recv().expect("the thread starts a child");
        let us = std::process::id();
        let (lists, scan) = (Find::available().tree(us), Find::Scan.tree(us));
        say_done.send(()).expect("the thread waits");
        thread.join().expect("the thread ends its child");
        assert!(lists.contains(&child), "the child of another thread is found");
        assert!(scan.contains(&child), "the scan finds it too");
    }

    /// The run's supervisor stood in for by a shell that waits for a process of another session and
    /// environment, which ignores SIGTERM: asked to end, it stays until the grace has passed, and is
    /// then made to. The grace is a short one here; the driver's own is `GRACE`, which the end-to-end
    /// test (tests/trial.rs) does not wait out.
    #[test]
    fn a_process_that_ignores_the_ask_is_made_to_end_once_the_grace_has_passed() {
        const GRACE: Duration = Duration::from_millis(400);
        let mut run = Started(
            Command::new("sh")
                .args(["-c", "env -i setsid sh -c \"trap '' TERM; echo ready; exec sleep 4244\" & wait"])
                .stdout(Stdio::piped())
                .spawn()
                .expect("sh starts"),
        );
        // Asked only once the leftover says it ignores the ask; a shell that fails to start it ends
        // its output instead, and the test fails on that.
        let mut said = BufReader::new(run.0.stdout.take().expect("the shell's output")).lines();
        let ready = said.next().transpose().expect("the shell's output reads");
        assert_eq!(ready.as_deref(), Some("ready"), "the leftover starts");
        let root = run.0.id();
        let left: Vec<u32> = Find::available().tree(root).into_iter().filter(|pid| *pid != root).collect();
        assert!(!left.is_empty(), "the supervisor has the leftover below it");

        // The supervisor ends only once what it waits for has, which SIGTERM does not bring about.
        let asked = Instant::now(); // wall: guard
        Processes::new(root).end(&mut run.0, GRACE).expect("the run ends");
        // A lower bound on a timer `end` owns: load only makes it longer.
        assert!(asked.elapsed() >= GRACE, "the leftover was made to end before the grace"); // wall: guard
        for pid in left {
            assert!(!Path::new(&format!("/proc/{pid}")).exists(), "{pid}, which ignored the ask, is still there");
        }
    }

    #[test]
    fn a_process_that_has_ended_is_found_until_it_is_reaped() {
        let find = Find::available();
        let mut ended = Command::new("true").spawn().expect("true starts");
        let pid = ended.id();
        let stat = format!("/proc/{pid}/stat");
        while !fs::read_to_string(&stat).expect("an unreaped process is there").contains(") Z ") {
            thread::yield_now();
        }
        assert_eq!(find.tree(pid), BTreeSet::from([pid]));
        assert_eq!(Find::Scan.tree(pid), BTreeSet::from([pid]));
        ended.wait().expect("true ends");
        assert_eq!(find.tree(pid), BTreeSet::new());
        assert_eq!(Find::Scan.tree(pid), BTreeSet::new());
    }
}
