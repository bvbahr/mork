//! mork's test harness: the measurement law and supervised runs. The stamp every measurement
//! carries (stamp.rs, with the identity of the code in identity.rs and the machine's figures in
//! machine.rs), the measurement lock (lock.rs), the wait for a quiet host (wait.rs), the verdicts
//! on a run (verdict.rs), the run table (runs.rs), the trials that walk a load over runs to find a
//! machine's limits (trial/), the measured scenarios judged by their budgets and kept and compared
//! in the results store (scenarios/), the archives' sizes kept per commit (sizes.rs), a play
//! profile read back (profile.rs), the frame runs' judgement (frames.rs), all reading the client's
//! report and timing lines (report.rs, timing.rs), the suite's shape: its ledger of server tests
//! (ledger.rs) and its tests' times and the shared world's targets (`suite_times.rs`), and the
//! supervision modules: checkout and bundle layout (layout.rs), process groups and signal handling
//! (process.rs), server and headless player lifecycle (server.rs), windowed client supervision
//! (window.rs), and the supervised runs (`run/`). The
//! scripts reach it through env.sh's `harness`: in a checkout `cargo run -p mork-harness`, in a
//! bundle the release binary build.sh built for it. `MORK_ROOT`, which that function sets, is the
//! folder the scripts run from: a checkout, or a bundle laid out like one.

mod frames;
mod identity;
mod integrate;
mod layout;
mod ledger;
mod lock;
mod machine;
mod picture;
mod process;
mod profile;
mod run;
mod runs;
mod scenarios;
/// test-support's scratch folder, compiled in by path, as the harness takes no dependency on the
/// workspace (Cargo.toml).
#[cfg(test)]
#[allow(dead_code)] // The tests here use the folder as its path, never by `path`.
#[path = "../../../test-support/src/scratch.rs"]
mod scratch;
mod server;
mod sizes;
mod stamp;
mod suite_times;
mod sys;
mod trial;
mod verdict;
mod wait;
mod window;

use mork_harness::{frame_gates, report, timing};

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "\
usage: harness <command> [arguments]   (<pid> is the script that runs the measurement, normally $$)
  stamp identity               the commit, the tree of the files as they are, a name, which the core's
                               build announces as its build id; fails outside a checkout
  stamp unmoved <identity>     fails unless the checkout's identity is still <identity>, the one a build
                               recorded: what a build or a bundle takes from the checkout must be the
                               code its identity names
  stamp built <file>...        the identity the build wrote beside what it built; fails unless every
                               file holds the same one, so that the client and the server agree
  stamp begin <file> <test|release|asan|suite> <pid> [identity file]...
                               starts the stamp. test is cargo's test build: the dev profile, with what
                               Cargo.toml optimises in it; suite is the whole test suite, which runs that
                               and the release and asan builds. The identity files are what the build
                               wrote beside its binaries; without any, the checkout's own is taken
  stamp ground <file> <compiled content folder>
                               adds to a begun stamp which ground the run's content set has, facets or
                               blocks, for a run that has a world
  stamp end <file> <pid> headless
  stamp end <file> <pid> draws <client log> <render path>
                               adds the load after the run, the GPU that drew and the way its frames
                               reached a screen, then verifies. A CPU governor or a power line that
                               changed during the run is recorded as unknown, so the stamp is refused. A
                               run that draws needs the client's `gpu` line in its log, and names its
                               render path: a window on a real display and one under a virtual X server
                               are not the same measurement
  stamp part <file> <part>     the part's value: its line without the part's name; <file> may be -, for
                               an identity on stdin
  xvfb-render-path             the render path a window under Xvfb is stamped with
  lock-held <lock file>        how the run holds the lock: exclusive, shared or none
  measured <lock file>         exits 0 when the run holds the lock exclusively, which makes it measured,
                               and 1 when it does not
  wait-quiet <what> <others' limit in percent> <longest wait in seconds> [<lock file>]
                               holds the suite's run back until the host is quiet; given the lock, takes it
                               on descriptor 9, which the caller opened on it, and voids the run at once
                               off the performance governor
  run-wait <what> [<lock file>]
                               the same for a run that measures apart from the suite, by the limits in
                               TEST_OTHERS_PERCENT and TEST_QUIET_WAIT_SECONDS, unless it holds
                               MORK_MEASURE_LOCK exclusively already; one that measures nothing does not
                               wait and, given the lock, takes it exclusively at once
  stamp-end <stamp> <pid> <status> [<client log> <render path>]
                               ends a run's stamp for its verdict, <status> being the one the run would
                               exit with
  runs <--list|--measurements|--drawn|--recorded>
                               the named runs in the harness's table, or those that measure, draw or are
                               kept in the results store
  runs measures <run>          exits 0 when <run> measures in this environment, 1 when it measures nothing,
                               and 2 when <run> is unknown
  run-verdict <run> <stamp> <why> <render path>
                               the gate's verdict on a run in the table once its stamp has ended: one
                               that drew on the display MORK_DISPLAY names with a software renderer is
                               refused (exit 2) first; then one that measures ends void when it does not
                               count, one that measures nothing is not judged
  run-tell <run> <logs folder> writes into the run's logs whether it measures, for deploy to hold them by
  logs-hold <logs folder> <run>
                               fails unless the logs hold a complete stamp, or say the run measures nothing
  judge <what> <limit in seconds> <seconds spent> <stamp> <others' limit in percent> <lock file> <status>
        [<rust tests' stamp>]
  judge <what> <stamp> <others' limit in percent> <lock file> <status>
                               the suite's judgement of its run (or, without a budget, a measured run's
                               void judgement alone), an empty limit being none; exits with the verdict
  budget <what> <seconds spent> <limit in seconds>
                               says what a run took of its budget, and fails when it took more
  trial run <actors|view|players> <folder>
                               walks the trial's rungs (tools/harness/trials.json), each a run of its
                               load (`run crowd`, `run frame-unsynced`, or world.sh), under
                               <folder>/rungs/<value>-<run>/, judges each
                               ran rung by the budgets there and writes <folder>/report.json and report.md;
                               exits 3 when a rung was void three times in a row, 1 when one failed
  trial hold <folder>          fails unless each counted rung run's stamp is there and verifies, and every
                               other stamp under the folder but those of rung runs a trial's report says
                               were void or capped by memory, and one is left
  trial supervise <ended file> <program> <argument>...
                               a rung run's supervisor, which trial run starts: runs the program, adopts
                               and reaps all it leaves, and says how the program ended in the file
  trial compare <report.json>...
                               the reports of one trial from several machines, side by side
  scenarios judge <folder> <scenarios|scenario-world>
                               judges a run of the measured scenarios whose logs are in <folder>: void
                               unless each part's stamp verifies, then each figure against the budgets
                               trials.json names for its part; writes report.json and report.md there,
                               and fails when a figure broke its budget
  scenarios record <deploy logs> <store> <main|branch|bisect> [<id it confirms>]
                               keeps the run deploy brought back as a new entry of the results store,
                               void runs too, and says its id
  scenarios compare <store> <id>
                               compares the entry with the median of the last settled main-line runs and
                               the pinned anchor (a confirming run with the references of the run it
                               confirms), and writes the comparison into the entry, once
  scenarios pin <store> <id>   makes the entry the anchor of its run on its machine
  scenarios due <store> <main's head commit>
                               what the daily run owes: confirm <id> <commit> <run>, retry, run, skip or
                               capped, each but confirm with why
  scenarios headroom <store> <runs>
                               each budget's share taken over the last settled main-line runs, the
                               evidence for proposing to move a budget
  sizes record <bundle|results> <archive> <unpacked folder> <store>
                               appends the archive's sizes, packed, unpacked and by part, as one JSON
                               line keyed to the commit its provenance names, to <store>/sizes.jsonl,
                               unless that archive is recorded there already
  profile <file>               reads a play profile, which the client writes to profiles/ in its player
                               folder: what made it, that it is no measurement, and the frames that
                               stood out, with their systems and heap counts; fails on a line that does
                               not read as its kind or a column it does not know
  ledger <servers.txt>         fails unless the ledger of server tests keeps its form and names only tests
                               that `cargo nextest list --message-format json`, on stdin, listed
  suite-times <targets> <junit> [<main's junit>...]
                               the Rust tests' count, test-seconds, slowest tests, the tests added and
                               removed, the phases of the tests that report them and the tests with a
                               pinned target against it, from nextest's junit report, against main's,
                               newest first
  suite-targets <targets> <junit>
                               fails unless each test with a pinned target ran within it
  run client-test <linux|asan|windows>
                               drives the headless C client against a real server across the session
                               scenarios under the harness supervisor
  run window-smoke             runs the windowed client without unpacked assets under Xvfb, checking
                               post-session viewpoint culling and parsing its report lines
  run window-ui                drives the windowed client's UI screens and devtools keys under Xvfb
  run window-play              runs the windowed client as a player under Xvfb and reads its profile
  integrate <command> ...      what scripts/integrate.sh and scripts/main-runs.sh read and judge, in the
                               repository they run in:
                               cadence <state> <mode> <unit> <commit> <fix> (whether the merge is logged,
                               its number among the counted and the review; refuses a log that does not
                               read or ends without a newline, a counted merge when the review is due and
                               a review fix that names no review of the log), review-due <mode> <n>
                               <review>, log-line <mode> <unit> <commit> <CI run unfinished | none seen>
                               <n> <review> <fix> <gate: run and tree, or empty>, log-insert <state>
                               <saved record> <date> (the record into the state's Log), gated <merge>
                               <notes folder> (a commit that passed the gate with the merge's code),
                               reuse <merge> <branch runs> (the green run that tested the merge's code),
                               review-time <state> (when the last reviewed commit was made),
                               main-runs <state> <tip> <limit> <runs> <dispatched runs> (main's runs that
                               are not green and code commits without one since the review; 3 when any is
                               still to come),
                               tree <state> <saved record> (clean, pending or dirty), mode <commit>
                               <fix> (how the merge is logged: <review>:<finding> or empty),
                               log-commit <state> <saved record> <mode> <unit> <commit> <parent> <log
                               commit>, tip <checkpoint> <commit> <unit> <branch> <mode> (the tip to
                               integrate), checkpoint <file> <unit> <branch> <mode> <tip>, tips <branch>
                               <tip> (the refs to prune), integrated <commit> <tip> (a squash of the
                               tip), worktrees <repository> <branch> (what is removed or kept,
                               NUL-separated)
  run <frame run> [arguments]  runs a frame check, evidence or measured run from the run table through the
                               stamped-run gate; frame [ticks [set]], dig [ticks], frame-unsynced
                               [ticks | set], crowd [actors]
  run <visit run> [arguments]  runs the windowed client's visits of a server of their own through the same
                               gate; first-person, ui-screen [frames], shot [png]
  run play [--content <dir>] [--slot <name>] [--fresh]
                               a person's session in the windowed client on the display of their shell";

/// How a command ends when it does not succeed: the status it exits with, and what it says on stderr
/// first. A void run's verdict is said on stdout before (verdict.rs), as a verdict, not an error.
#[derive(Debug)]
pub struct Exit {
    pub status: u8,
    pub said: Option<String>,
}

impl Exit {
    /// A failure that says why.
    pub fn fail(said: impl Into<String>) -> Self {
        Self { status: 1, said: Some(said.into()) }
    }

    /// An exit with a status and nothing more to say.
    pub fn status(status: u8) -> Self {
        Self { status, said: None }
    }

    /// A command used wrongly: the usage, and status 2.
    pub(crate) fn usage() -> Self {
        Self { status: 2, said: Some(USAGE.into()) }
    }
}

impl From<io::Error> for Exit {
    fn from(error: io::Error) -> Self {
        Self::fail(format!("harness: {error}"))
    }
}

/// What a command gives: success, or how it ends.
pub type Done = Result<(), Exit>;

/// A number as awk prints one (its `%.6g`): six significant digits, no trailing zeros, so that a
/// share or a limit reads in a line as the scripts printed it.
pub fn number(value: f64) -> String {
    let trimmed = |text: String| {
        if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.').to_owned() } else { text }
    };
    // %g decides by the exponent the value has once rounded to six significant digits.
    let scientific = format!("{value:.5e}");
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    match usize::try_from(5 - exponent) {
        Ok(decimals) if exponent >= -4 => trimmed(format!("{value:.decimals$}")),
        _ => {
            let sign = if exponent < 0 { '-' } else { '+' };
            format!("{}e{sign}{:02}", trimmed(mantissa.to_owned()), exponent.unsigned_abs())
        }
    }
}

/// The folder the scripts run from, which env.sh's `harness` names.
fn root() -> Result<PathBuf, Exit> {
    std::env::var_os("MORK_ROOT")
        .map(PathBuf::from)
        .ok_or_else(|| Exit::fail("harness: MORK_ROOT names the checkout or the bundle it runs in (env.sh's harness)"))
}

/// An argument read as a number of some kind; one that is not one is a usage error.
fn parse<T: std::str::FromStr>(argument: &str) -> Result<T, Exit> {
    argument.parse().map_err(|_| Exit::usage())
}

fn run(arguments: &[String], out: &mut dyn Write) -> Done {
    let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["stamp", rest @ ..] => run_stamp(rest, out),
        ["lock-held", file] => Ok(writeln!(out, "{}", lock::held(Path::new(file)))?),
        ["measured", file] => {
            if lock::measured(file) {
                Ok(())
            } else {
                Err(Exit::status(1))
            }
        }
        ["wait-quiet", what, limit, longest, lock @ ..] if lock.len() <= 1 => {
            let lock = lock.first().filter(|file| !file.is_empty()).map(Path::new);
            let wait = wait::Wait::new(what, parse(limit)?, parse(longest)?, lock)?;
            wait::wait_quiet(&wait, &mut wait::Machine, out)
        }
        ["run-wait", what, lock @ ..] if lock.len() <= 1 => {
            wait::run_wait(what, lock.first().filter(|file| !file.is_empty()).map(Path::new), out)
        }
        ["stamp-end", file, pid, status] => verdict::stamp_end(Path::new(file), parse(pid)?, parse(status)?, None),
        ["stamp-end", file, pid, status, log, render_path] => {
            verdict::stamp_end(Path::new(file), parse(pid)?, parse(status)?, Some((Path::new(log), render_path)))
        }
        ["runs", "measures", name] => runs::measures_command(name),
        ["runs", flag] => runs::list(runs::List::parse(flag)?, out),
        ["run-verdict", name, file, why, render_path] => {
            verdict::run_verdict(name, Path::new(file), why, render_path, out)
        }
        ["run-tell", run, folder] => verdict::run_tell(run, Path::new(folder)),
        ["logs-hold", folder, run] => verdict::logs_hold(Path::new(folder), run),
        ["judge", what, limit, spent, file, others, lock, status, tests @ ..] if tests.len() <= 1 => verdict::judge(
            &verdict::Judge {
                what,
                budget: Some((if limit.is_empty() { None } else { Some(parse(limit)?) }, parse(spent)?)),
                stamp: Path::new(file),
                tests_stamp: tests.first().filter(|file| !file.is_empty()).map(Path::new),
                others: parse(others)?,
                lock,
                status: parse(status)?,
            },
            out,
        ),
        ["judge", what, file, others, lock, status] => verdict::judge(
            &verdict::Judge {
                what,
                budget: None,
                stamp: Path::new(file),
                tests_stamp: None,
                others: parse(others)?,
                lock,
                status: parse(status)?,
            },
            out,
        ),
        ["budget", what, spent, limit] => verdict::budget(what, parse(spent)?, parse(limit)?, out),
        ["trial", "run", kind, folder] => trial::run(&root()?, trial::Kind::parse(kind)?, Path::new(folder), out),
        ["trial", "hold", folder] => trial::hold(Path::new(folder)),
        ["trial", "supervise", ended, program, arguments @ ..] => {
            trial::supervise(Path::new(ended), program, arguments)
        }
        ["trial", "compare", files @ ..] if !files.is_empty() => trial::compare(files, out),
        ["scenarios", "judge", folder, run] => scenarios::judge(&root()?, Path::new(folder), run, out),
        ["scenarios", "record", logs, store, kind, confirms @ ..] if confirms.len() <= 1 => scenarios::record(
            Path::new(logs),
            Path::new(store),
            scenarios::Kind::parse(kind)?,
            confirms.first().copied(),
            out,
        ),
        ["scenarios", "compare", store, id] => scenarios::compare(&root()?, Path::new(store), id, out),
        ["scenarios", "pin", store, id] => scenarios::pin(Path::new(store), id, out),
        ["scenarios", "due", store, head] => scenarios::due(&root()?, Path::new(store), head, out),
        ["scenarios", "headroom", store, runs] => scenarios::headroom(Path::new(store), parse(runs)?, out),
        ["sizes", "record", kind, archive, unpacked, store] => sizes::record(
            &root()?,
            sizes::Kind::parse(kind)?,
            Path::new(archive),
            Path::new(unpacked),
            Path::new(store),
            out,
        ),
        ["profile", file] => profile::show(file, &fs::read_to_string(file)?, out),
        ["ledger", file] => ledger::check(file, &fs::read_to_string(file)?, &io::read_to_string(io::stdin())?, out),
        ["suite-times", targets, run, main @ ..] => {
            let main: Vec<String> = main.iter().map(fs::read_to_string).collect::<Result<_, _>>()?;
            suite_times::show(&fs::read_to_string(targets)?, &fs::read_to_string(run)?, &main, out)
        }
        ["suite-targets", targets, run] => {
            suite_times::hold(&fs::read_to_string(targets)?, &fs::read_to_string(run)?, out)
        }
        ["integrate", rest @ ..] => integrate::dispatch(rest, out),
        ["xvfb-render-path"] => Ok(writeln!(out, "{}", window::XVFB_RENDER_PATH)?),
        ["run", rest @ ..] => run::dispatch(rest, out),
        _ => Err(Exit::usage()),
    }
}

fn run_stamp(words: &[&str], out: &mut dyn Write) -> Done {
    match words {
        ["identity"] => Ok(writeln!(out, "{}", identity::identity(&root()?)?)?),
        ["unmoved", recorded] => identity::unmoved(&root()?, recorded),
        ["built", files @ ..] if !files.is_empty() => {
            let files: Vec<&Path> = files.iter().map(Path::new).collect();
            Ok(writeln!(out, "{}", identity::built(&files)?)?)
        }
        ["begin", file, profile, pid, files @ ..] => {
            let files: Vec<&Path> = files.iter().map(Path::new).collect();
            stamp::begin(&root()?, Path::new(file), profile, parse(pid)?, &files)
        }
        ["ground", file, content] => stamp::ground(Path::new(file), Path::new(content)),
        ["end", file, pid, "headless"] => stamp::end(Path::new(file), parse(pid)?, &stamp::Drew::Headless),
        ["end", file, pid, "draws", rest @ ..] if rest.len() <= 2 => {
            let log = rest.first().ok_or_else(|| stamp::die("a run that draws needs the log of the client"))?;
            let render_path = rest.get(1).ok_or_else(|| stamp::die("a run that draws names its render path"))?;
            stamp::end(Path::new(file), parse(pid)?, &stamp::Drew::Window { log: Path::new(log), render_path })
        }
        ["part", file, part] => Ok(writeln!(out, "{}", stamp::part(file, part)?)?),
        _ => Err(Exit::usage()),
    }
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let mut stdout = io::stdout().lock();
    match run(&arguments, &mut stdout) {
        Ok(()) => ExitCode::SUCCESS,
        Err(exit) => {
            let _ = stdout.flush();
            if let Some(said) = exit.said {
                eprintln!("{said}");
            }
            ExitCode::from(exit.status)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stamp::tests::{begun, work};
    use std::fs;

    /// A command as a script calls it: its status, what it printed and what it said on stderr.
    fn called(words: &[&str]) -> (u8, String, String) {
        let arguments: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
        let mut out = Vec::new();
        let (status, said) = match run(&arguments, &mut out) {
            Ok(()) => (0, String::new()),
            Err(exit) => (exit.status, exit.said.unwrap_or_default()),
        };
        (status, String::from_utf8(out).unwrap(), said)
    }

    /// test.sh ends its suite's stamp with the render path of the Xvfb it ran under, which the harness
    /// alone spells.
    #[test]
    fn xvfb_render_path_prints_the_harness_spelling() {
        let (status, out, _) = called(&["xvfb-render-path"]);
        assert_eq!((status, out), (0, format!("{}\n", window::XVFB_RENDER_PATH)));
        assert_eq!(called(&["xvfb-render-path", "extra"]).0, 2, "no arguments");
    }

    #[test]
    fn a_drawing_run_names_its_client_log_and_its_render_path() {
        let work = work("dispatch-draws");
        let stamp = begun(&work, "draws.stamp", &[]);
        let stamp = stamp.to_str().unwrap();
        let log = work.join("radeon.log");
        fs::write(&log, "gpu vendor AMD | renderer VERDE | version 4.5 Mesa\n").unwrap();
        let me = std::process::id().to_string();
        let (status, _, said) = called(&["stamp", "end", stamp, &me, "draws", log.to_str().unwrap()]);
        assert_eq!((status, said.as_str()), (1, "stamp: a run that draws names its render path"));
        let (status, _, said) = called(&["stamp", "end", stamp, &me, "draws"]);
        assert_eq!((status, said.as_str()), (1, "stamp: a run that draws needs the log of the client"));
    }

    /// The commands only a measured run calls, which CI never is, take their arguments in the order
    /// the scripts give them (test.sh's `suite_judge`, budget.sh).
    #[test]
    fn the_scripts_arguments_reach_the_commands_in_their_order() {
        let work = work("dispatch-order");
        let lock = work.join("measure.lock");
        let held = fs::File::options().create(true).append(true).open(&lock).unwrap();
        let lock = lock.to_str().unwrap();
        assert_eq!(called(&["measured", lock]).0, 1, "an unheld lock");
        held.lock().unwrap();
        assert_eq!(called(&["measured", lock]).0, 0, "a lock held exclusively");
        assert_eq!(called(&["measured"]).0, 2, "no lock named");

        let (status, out, _) = called(&["budget", "the run", "100", "120"]);
        assert_eq!((status, out.as_str()), (0, "the run took 100 s of its 120 s budget\n"));
        assert_eq!(called(&["budget", "the run", "130", "120"]).0, 1, "a run over its budget");

        // judge <what> <limit> <spent> <stamp> <others> <lock> <status>: unmeasured, a failure is the
        // run's own and a pass says what it took; measured, a stamp that does not hold voids it.
        let stamp = begun(&work, "judged.stamp", &[]);
        let stamp = stamp.to_str().unwrap();
        let (status, out, _) = called(&["judge", "the suite", "120", "130", stamp, "7", "", "0"]);
        assert_eq!(status, 0, "{out}");
        assert!(out.starts_with("the suite took 130 s of its 120 s budget\n"), "{out}");
        assert_eq!(called(&["judge", "the suite", "120", "100", stamp, "7", "", "5"]).0, 5);
        let (status, out, _) = called(&["judge", "the suite", "", "130", stamp, "7", "", "0"]);
        assert_eq!(status, 0, "{out}");
        assert!(out.starts_with("the suite took 130 s; no limit is set "), "{out}");
        let (status, out, _) = called(&["judge", "the suite", "120", "100", stamp, "7", lock, "0"]);
        assert_eq!(status, verdict::VOID, "{out}");
        assert!(out.contains("the suite is void, neither pass nor fail: its stamp does not hold"), "{out}");
        // The stamp of the suite's Rust tests comes last.
        let (status, out, _) = called(&["judge", "the suite", "120", "100", stamp, "7", lock, "0", "no.stamp"]);
        assert_eq!(status, verdict::VOID, "{out}");
        assert!(out.contains("; its Rust tests' stamp does not hold"), "{out}");
        let (status, out, _) = called(&["judge", "harness build", stamp, "7", lock, "0"]);
        assert_eq!(status, verdict::VOID, "{out}");
        assert!(out.contains("harness build is void, neither pass nor fail: its stamp does not hold"), "{out}");

        // runs <--list|--measurements|--drawn|--recorded> and runs measures <run>
        let (status, out, _) = called(&["runs", "--recorded"]);
        assert_eq!((status, out.as_str()), (0, "scenarios\nscenario-world\n"));
        assert_eq!(called(&["runs", "measures", "client-test"]).0, 1);
        assert_eq!(called(&["runs", "measures", "unknown-run"]).0, 2);

        // run-verdict <run> <stamp> <why> <render path>
        let (status, out, _) = called(&["run-verdict", "doll-grounded", stamp, "its window was short", ""]);
        assert_eq!(
            (status, out.as_str()),
            (0, "doll-grounded is not judged, as it measures nothing: its window was short\n")
        );
        assert_eq!(called(&["run-verdict", "unknown-run", stamp, "", ""]).0, 2, "an unknown run");

        let (status, _, said) = called(&["run"]);
        assert_eq!(status, 2, "run with no subcommand");
        assert!(said.starts_with("usage: harness"), "expected usage on stderr, got {said:?}");
        let (status, _, said) = called(&["run", "client-test", "bogus"]);
        assert_eq!(status, 2, "run client-test with unknown variant");
        assert!(said.contains("unknown variant 'bogus'"), "expected variant error on stderr, got {said:?}");

        assert_eq!(called(&["frames", "held"]).0, 2, "the frames' gates are run in-process, not a command");
    }

    #[test]
    fn numbers_read_as_awk_prints_them() {
        assert_eq!(number(1.7), "1.7");
        assert_eq!(number(7.04), "7.04");
        assert_eq!(number(7.0), "7");
        assert_eq!(number(-1.0), "-1");
        assert_eq!(number(1000.0), "1000");
        assert_eq!(number(0.2), "0.2");
        assert_eq!(number(0.0), "0");
        assert_eq!(number(12.345_678), "12.3457");
        assert_eq!(number(1e6), "1e+06");
        assert_eq!(number(1_234_567.0), "1.23457e+06");
        assert_eq!(number(0.000_012_5), "1.25e-05");
        assert_eq!(number(-2.5e-7), "-2.5e-07");
    }
}
