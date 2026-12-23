//! The verdicts on a run (D-4DCUEZRCVRYPM5K4): a run whose conditions make its time or its failure
//! mean nothing is void, neither pass nor fail, and is run again. The suite (`judge`) shares the load
//! rule with the reference machine, whose power profile and supply also matter; each needs its own
//! governor (`Measurement`). The runs that measure apart from the suite use the same limits
//! mise.toml sets, `TEST_OTHERS_PERCENT` and `TEST_QUIET_WAIT_SECONDS`, which a bundle carries in its
//! measure.env, through budget.sh's gate: its verdict (`run_verdict`), and the answer whether a run
//! measures, which the run's logs carry back to deploy.sh (`run_tell`, `logs_hold`).

use std::fs;
use std::io::Write;
use std::path::Path;

use crate::{Done, Exit, lock, number, runs, stamp};

/// The exit status of a void run: it neither passed nor failed, and is run again.
pub const VOID: u8 = 3;

/// Ends a run that is void, whatever its time and its tests: it says why on a line of its own, on
/// stdout beside the lines it judges, as a verdict on the run, not an error.
pub fn void(out: &mut dyn Write, what: &str, why: &str) -> Exit {
    match writeln!(out, "{what} is void, neither pass nor fail: {why}; run it again") {
        Ok(()) => Exit::status(VOID),
        Err(error) => error.into(),
    }
}

/// The load rule, and the one place it is applied: other processes' share of the machine's CPU, in
/// percent and unrounded, is at most the limit. A measured run waits for it before it starts (wait.rs),
/// and is judged by it when it ends.
pub fn quiet(share: f64, limit: f64) -> bool {
    share <= limit
}

/// The kind of run a judgement is of, which decides the governor it counts on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Measurement {
    /// A run that holds no measurement lock exclusively, so no governor is asked of it.
    Unlocked,
    /// The suite's timed run and its harness build's, on the measuring host.
    Suite,
    /// A run on the reference machine.
    Reference,
}

impl Measurement {
    /// The governor rule, and the one place it is held: why a run of this kind does not count on
    /// `governor`, a stamp's governor line without the part's name, if it does not. The suite's time
    /// is taken on performance, which its measuring host runs; the reference machine's budgets are
    /// judged on powersave (D-CBCY4M2MH23FPM7A). A time on one is never held against the other's
    /// limit. A measured run is checked before it waits and again before it starts (wait.rs), and
    /// judged on its exit.
    pub fn wrong_governor(self, governor: &str) -> Option<String> {
        let needed = match self {
            Self::Unlocked => return None,
            Self::Suite => "performance",
            Self::Reference => "powersave",
        };
        (governor != needed).then(|| format!("its CPU governor is not {needed}"))
    }
}

/// The line that says other processes' share, over `when`.
pub fn share_said(out: &mut dyn Write, share: f64, limit: f64, when: &str) -> Done {
    Ok(writeln!(
        out,
        "other processes used {share:.1} % of the machine's CPU {when}; a run counts with at most {} %",
        number(limit)
    )?)
}

/// A limit the environment sets, which mise.toml and a bundle's measure.env both do.
pub fn setting<T: std::str::FromStr>(name: &str) -> Result<T, Exit> {
    std::env::var(name)
        .ok()
        .and_then(|value| value.parse().ok())
        .ok_or_else(|| Exit::fail(format!("harness: {name} is set in mise.toml, and in a bundle")))
}

/// Says what a run took of its budget, and fails when it took more.
pub fn budget(what: &str, spent: u64, limit: u64, out: &mut dyn Write) -> Done {
    took(what, spent, limit, out)?;
    over(what, spent, limit)
}

fn took(what: &str, spent: u64, limit: u64, out: &mut dyn Write) -> Done {
    Ok(writeln!(out, "{what} took {spent} s of its {limit} s budget")?)
}

fn over(what: &str, spent: u64, limit: u64) -> Done {
    if spent > limit {
        return Err(Exit::fail(format!(
            "{what} is over its budget; make it faster, or raise the budget in mise.toml on purpose"
        )));
    }
    Ok(())
}

/// Ends a run's stamp for its verdict, before anything else judges the run, `status` being the one the
/// run would exit with. A run that drew names the GPU its client logged and the render path; a run
/// that failed before its client named a GPU drew nothing it can name, and is stamped as headless, as
/// is a run that names no client log. A stamp refused for an unknown CPU governor or power line, one
/// that changed during the run among them, is the machine's doing, which the verdict weighs
/// (`why_void`), so the stamp still ends. Any other failure to end it is the run's own, an instrument
/// failure, and ends the run: with `status` when the run failed already, and with 1 when it did not.
pub fn stamp_end(file: &Path, pid: u32, status: u8, client: Option<(&Path, &str)>) -> Done {
    let named_gpu =
        |log: &Path| std::fs::read_to_string(log).is_ok_and(|text| text.lines().any(|line| line.starts_with("gpu ")));
    let drew = match client {
        Some((log, render_path)) if status == 0 || named_gpu(log) => stamp::Drew::Window { log, render_path },
        _ => stamp::Drew::Headless,
    };
    let Err(refused) = stamp::end(file, pid, &drew) else { return Ok(()) };
    if let Some(said) = &refused.said {
        eprintln!("{said}");
    }
    let path = file.to_string_lossy();
    if ["governor", "power"].iter().any(|part| stamp::part(&path, part).is_ok_and(|value| value.starts_with("unknown")))
    {
        return Ok(());
    }
    Err(Exit { status: if status == 0 { 1 } else { status }, said: Some("the run could not end its stamp".into()) })
}

/// Whether an ended stamp verifies; it says why on stderr when it does not.
fn holds(file: &Path) -> bool {
    let Err(refused) = stamp::verify(file) else { return true };
    if let Some(said) = refused.said {
        eprintln!("{said}");
    }
    false
}

/// Why the stamp of the suite's Rust tests voids its run, if it does: it does not hold, a governor
/// or power line that changed during the tests among the reasons, or its governor is not the
/// suite's. The suite's own stamp reads the machine at the run's ends alone, so a governor that
/// changed and changed back during the tests shows in this one only.
fn tests_void(file: &Path) -> Result<Option<String>, Exit> {
    if !holds(file) {
        return Ok(Some("its Rust tests' stamp does not hold".into()));
    }
    let governor = stamp::part(&file.to_string_lossy(), "governor")?;
    Ok(Measurement::Suite.wrong_governor(&governor).map(|why| format!("{why} in its Rust tests' stamp")))
}

/// Why a run whose stamp has ended is void, each reason in turn, none when it counts; it says the
/// share and the governor it judged by. Void when the stamp does not hold (`stamp::verify` refuses
/// an unknown governor or power line, one that changed during the run among them), or other
/// processes' share passed the limit (`quiet`); and, on a measured run only, when its governor is
/// not the one its kind needs (`Measurement::wrong_governor`). The reference machine must also have
/// started on the budget's power settings.
fn why_void(file: &Path, limit: f64, measurement: Measurement, out: &mut dyn Write) -> Result<Vec<String>, Exit> {
    if !holds(file) {
        return Ok(vec!["its stamp does not hold".into()]);
    }
    let mut why = Vec::new();
    let share = stamp::share(&stamp::read(file)?)?;
    share_said(out, share, limit, "during the run")?;
    if !quiet(share, limit) {
        why.push(format!("other processes used more than {} % of the machine's CPU", number(limit)));
    }
    let governor = stamp::part(&file.to_string_lossy(), "governor")?;
    writeln!(out, "governor {governor}")?;
    why.extend(measurement.wrong_governor(&governor));
    if measurement == Measurement::Reference {
        let power = stamp::part(&file.to_string_lossy(), "power")?;
        writeln!(out, "power {power}")?;
        let (profile, supply) = power.split_once(", ").unwrap_or((&power, ""));
        if profile != "profile performance" {
            why.push("its firmware power profile is not performance".into());
        }
        if supply != "on AC" {
            why.push("its supply does not report AC online".into());
        }
    }
    Ok(why)
}

/// Whether a run in the harness's table (`runs.rs`) measures: the gate's one answer (from the
/// table and the run's display environment), which decides whether it waits for a quiet host, is
/// judged void, and has its logs held to its stamp.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Measures {
    Yes,
    Nothing,
}

impl Measures {
    /// The line the run's logs hold for it (`run_tell`).
    fn told(self, run: &str) -> String {
        match self {
            Self::Yes => format!("{run} measures"),
            Self::Nothing => format!("{run} measures nothing"),
        }
    }
}

/// A run of bundle-run.sh's as the gate judges it: its name, its ended stamp, its own reason to be
/// void (empty for none), the render path it drew by (empty for none) and whether it measures.
pub struct Run<'a> {
    pub name: &'a str,
    pub stamp: &'a Path,
    pub why: &'a str,
    pub render_path: &'a str,
    pub measures: Measures,
}

/// The renderers that draw on the CPU, as Mesa names them in the client's `gpu` line.
const SOFTWARE_RENDERERS: [&str; 3] = ["llvmpipe", "softpipe", "swrast"];

/// The gate's verdict on a run once its stamp has ended and its numbers are out, before anything else
/// fails it (D-V5L3RY3OGNJDL3DT). A run that drew (a render path given) is refused first (exit 2) when
/// its client drew on the real display `MORK_DISPLAY` names with a software renderer, as the `gpu` line
/// its stamp keeps says, measurement or evidence alike: such a run measures nothing of the GPU
/// (D-NBONQOCRU2UWE2FN), and running it again would not change that. A run with no display is a
/// software run asked for by name (env.sh's `display_needed`), and is not refused. A run that measures
/// ends void for any reason `why_void` finds, the governor and power rules only on a run that holds
/// `MORK_MEASURE_LOCK` exclusively, for its own reason, or, on a measured run that drew, for a
/// compositor between its frames and the screen that its render path names; otherwise it returns, and
/// counts. A run that measures nothing is not judged, and says any such reason it has.
pub fn run_verdict(name: &str, stamp: &Path, why: &str, render_path: &str, out: &mut dyn Write) -> Done {
    let entry = *runs::lookup(name)?;
    let (display, software) = runs::env_display();
    let lock = std::env::var("MORK_MEASURE_LOCK").unwrap_or_default();
    run_verdict_for(entry, stamp, why, render_path, &display, software, &lock, &|| setting("TEST_OTHERS_PERCENT"), out)
}

/// `run_verdict` for a run table entry, on the display, software flag, lock and others' limit given.
#[allow(clippy::too_many_arguments)]
pub fn run_verdict_for(
    entry: runs::Run,
    stamp: &Path,
    why: &str,
    render_path: &str,
    display: &str,
    software_render: bool,
    lock: &str,
    others: &dyn Fn() -> Result<f64, Exit>,
    out: &mut dyn Write,
) -> Done {
    let run = Run { name: entry.name, stamp, why, render_path, measures: entry.measures_in(display, software_render) };
    run_verdict_by(&run, display, lock, others, out)
}

/// `run_verdict` on the display, under the lock and others' limit given; the limit is asked for only
/// of a run that measures.
fn run_verdict_by(
    run: &Run,
    display: &str,
    lock: &str,
    others: &dyn Fn() -> Result<f64, Exit>,
    out: &mut dyn Write,
) -> Done {
    match void_reasons(run, display, lock, others, out)? {
        Some(reasons) if !reasons.is_empty() => Err(void(out, run.name, &reasons.join("; "))),
        _ => Ok(()),
    }
}

/// The gate itself, as `run_verdict` describes it: refused (exit 2) for a software renderer on a
/// named display; `None` for a run that measures nothing, which is not judged; else every reason the
/// run is void, none when it counts.
fn void_reasons(
    run: &Run,
    display: &str,
    lock: &str,
    others: &dyn Fn() -> Result<f64, Exit>,
    out: &mut dyn Write,
) -> Result<Option<Vec<String>>, Exit> {
    if !run.render_path.is_empty() && !display.is_empty() {
        let gpu = stamp::part(&run.stamp.to_string_lossy(), "gpu")?;
        if SOFTWARE_RENDERERS.iter().any(|renderer| gpu.contains(renderer)) {
            return Err(Exit {
                status: 2,
                said: Some(format!(
                    "{} drew with a software renderer on X display {display} ({gpu}): give it a display whose GL is \
                     the GPU's, or MORK_SOFTWARE_RENDER=1 without MORK_DISPLAY for a software run",
                    run.name
                )),
            });
        }
    }
    let measured = lock::measured(lock);
    let mut why = run.why.to_owned();
    if measured && composited(run.render_path) {
        if !why.is_empty() {
            why.push_str("; ");
        }
        why.push_str("a compositor ran on the measured display");
    }
    if run.measures == Measures::Nothing {
        if !why.is_empty() {
            writeln!(out, "{} is not judged, as it measures nothing: {why}", run.name)?;
        }
        return Ok(None);
    }
    if measured {
        writeln!(out, "the run held {lock} exclusively")?;
    }
    let measurement = if measured { Measurement::Reference } else { Measurement::Unlocked };
    let mut reasons = why_void(run.stamp, others()?, measurement, out)?;
    if !why.is_empty() {
        reasons.push(why);
    }
    Ok(Some(reasons))
}

/// Whether the render path a stamp keeps names a compositor between the frames and the screen: such a
/// run's GPU figures are a lower bound (L-HIBYQSNT77ESV437).
pub fn composited(render_path: &str) -> bool {
    render_path.contains("compositor on")
}

/// Whether a drawn run that is void because its view was not whole, its measured window never opened
/// or closed with the view not whole, is bound by the view rather than void: the gate finds no reason
/// but that one, judged as `run_verdict` judges, in the run's environment (`MORK_DISPLAY`,
/// `MORK_MEASURE_LOCK`, `TEST_OTHERS_PERCENT`), on the render path its stamp keeps. The view trial asks
/// it of such a rung run (trial/rung.rs), whose window says it was the view alone (trial/logs.rs).
pub fn view_capped(name: &str, stamp: &Path, out: &mut dyn Write) -> Result<bool, Exit> {
    let display = std::env::var("MORK_DISPLAY").unwrap_or_default();
    let lock = std::env::var("MORK_MEASURE_LOCK").unwrap_or_default();
    let render_path = stamp::part(&stamp.to_string_lossy(), "render-path")?;
    view_capped_by(name, stamp, &render_path, &display, &lock, &|| setting("TEST_OTHERS_PERCENT"), out)
}

/// `view_capped` on the render path and display, under the lock and others' limit given.
fn view_capped_by(
    name: &str,
    stamp: &Path,
    render_path: &str,
    display: &str,
    lock: &str,
    others: &dyn Fn() -> Result<f64, Exit>,
    out: &mut dyn Write,
) -> Result<bool, Exit> {
    let run = Run { name, stamp, why: "", render_path, measures: Measures::Yes };
    Ok(void_reasons(&run, display, lock, others, out)?.is_some_and(|reasons| reasons.is_empty()))
}

/// The file in a run's logs that holds the gate's answer for it, as the machine that ran it gave it.
const ANSWER_FILE: &str = "measures";

/// Writes the gate's answer for `run` (from `runs::TABLE` and the display environment) into the
/// run's logs, as `bundle-run.sh` does before the run waits, so that `deploy.sh`, on another
/// machine whose environment is not the run's (`MORK_DEPLOY_ENV`), reads the target's answer rather
/// than work out its own (`logs_hold`).
pub fn run_tell(run: &str, logs: &Path) -> Done {
    run_tell_as(run, logs, runs::measures_in_env(run)?)
}

fn run_tell_as(run: &str, logs: &Path, measures: Measures) -> Done {
    fs::write(logs.join(ANSWER_FILE), format!("{}\n", measures.told(run)))?;
    Ok(())
}

/// Whether a run's logs, brought back from where it ran, hold what its answer asks of them: they hold
/// only when every stamp under the folder verifies and there is one, but those a trial's report says
/// it did not count (`trial::hold`), unless
/// the answer, exactly, is that this run measures nothing. Logs with no answer, or another's, are held
/// to the stamp: a run that did not say it measures nothing is not let off it.
pub fn logs_hold(logs: &Path, run: &str) -> Done {
    let told = fs::read_to_string(logs.join(ANSWER_FILE)).unwrap_or_default();
    let told = told.trim_end_matches('\n');
    if told == Measures::Nothing.told(run) {
        return Ok(());
    }
    if told != Measures::Yes.told(run) {
        eprintln!(
            "the logs in {} do not say whether {run} measures, so they are held to a measurement's stamp",
            logs.display()
        );
    }
    crate::trial::hold(logs)
}

/// Says what a run took when no limit is set for it, so that it neither passes nor fails for it.
fn took_unlimited(what: &str, spent: u64, out: &mut dyn Write) -> Done {
    Ok(writeln!(
        out,
        "{what} took {spent} s; no limit is set for a run on performance, so it neither passes nor fails for its time"
    )?)
}

/// What a run's judgement weighs.
pub struct Judge<'a> {
    pub what: &'a str,
    /// `(limit, spent)` in seconds when the run's time is reported, `limit` being `None` while none
    /// is set; `None` when only the measurement's void conditions are judged (e.g.
    /// `suite-measure.sh --harness-build`).
    pub budget: Option<(Option<u64>, u64)>,
    pub stamp: &'a Path,
    /// The ended stamp of the suite's Rust tests; `None` for a run that has none, one that stopped
    /// before that stamp ended among them.
    pub tests_stamp: Option<&'a Path>,
    /// Others' limit, in percent.
    pub others: f64,
    /// The measurement lock, empty when the host names none.
    pub lock: &'a str,
    /// The status the run would exit with.
    pub status: u8,
}

/// The judgement of a run off CI on any exit but one by a signal, which is not judged; it ends
/// with the verdict. When `budget` is `Some((limit, spent))`, only a run that held the lock
/// exclusively is measured: an unmeasured pass says what it took, and on one line that its time is
/// not judged and how to have it counted, and an unmeasured failure leaves its exit to its tests.
/// When `budget` is `None`, the run is always a measured run and missing the exclusive lock voids
/// it. A measured run counts when its stamp holds, keeps to the suite's governor (`Measurement`)
/// and keeps to `quiet` (`why_void`), and the stamp of its Rust tests, if given, holds and names
/// that governor too (`tests_void`); it then fails as its tests did, saying that its failure
/// counts, or passes (and checks the limit, if one is set). One that misses any is void, a failed
/// one too, whose failure is then not judged. The lock is checked here, not read from the stamp, as
/// only the run's own process tree can tell who holds it.
pub fn judge(judge: &Judge, out: &mut dyn Write) -> Done {
    let Judge { what, budget, stamp, tests_stamp, others, lock, status } = *judge;
    let failed = if status == 0 { Ok(()) } else { Err(Exit::status(status)) };
    if let Some((limit, spent)) = budget {
        if status == 0 {
            match limit {
                Some(limit) => took(what, spent, limit, out)?,
                None => took_unlimited(what, spent, out)?,
            }
            if lock.is_empty() {
                writeln!(
                    out,
                    "time not judged: not run under a measurement lock exclusively, as MORK_MEASURE_LOCK names none on this host; for a counted run: name it in the host's mise config, then mise run test --measured"
                )?;
                return Ok(());
            }
            if !lock::measured(lock) {
                writeln!(
                    out,
                    "time not judged: not run under {lock} exclusively; for a counted run: mise run test --measured"
                )?;
                return Ok(());
            }
        } else if !lock::measured(lock) {
            return failed;
        }
    } else if lock.is_empty() || !lock::measured(lock) {
        let mut why = if lock.is_empty() {
            "it did not hold a measurement lock exclusively".to_owned()
        } else {
            format!("it did not hold {lock} exclusively")
        };
        if status != 0 {
            why = format!("{why}, so its failure (exit {status}) is not judged");
        }
        return Err(void(out, what, &why));
    }
    writeln!(out, "the run held {lock} exclusively")?;
    let mut why = why_void(stamp, others, Measurement::Suite, out)?;
    if let Some(tests) = tests_stamp {
        why.extend(tests_void(tests)?);
    }
    if !why.is_empty() {
        let mut why = why.join("; ");
        if status != 0 {
            why = format!("{why}, so its failure (exit {status}) is not judged");
        }
        return Err(void(out, what, &why));
    }
    if status != 0 {
        writeln!(out, "{what} counts, and failed (exit {status})")?;
        return failed;
    }
    match budget {
        Some((Some(limit), spent)) => over(what, spent, limit),
        Some((None, _)) | None => Ok(()),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::machine::{self, ticks_f64};
    use crate::stamp::tests::{begun, good, with, work};
    use crate::sys;
    use std::fs;

    #[test]
    fn the_load_rule_judges_the_share_unrounded() {
        assert!(quiet(7.0, 7.0));
        assert!(quiet(6.99, 7.0));
        assert!(!quiet(7.04, 7.0));
    }

    #[test]
    fn each_kind_of_run_counts_on_its_own_governor_alone() {
        use Measurement::*;
        let others = ["none, the kernel scales no core's clock", "mixed (2 performance, 1 powersave cores)"];
        for (kind, needed, other) in [(Suite, "performance", "powersave"), (Reference, "powersave", "performance")] {
            assert_eq!(kind.wrong_governor(needed), None, "{kind:?}");
            for found in [other].iter().chain(&others) {
                let why = format!("its CPU governor is not {needed}");
                assert_eq!(kind.wrong_governor(found), Some(why), "{kind:?} on {found}");
            }
        }
        assert_eq!(Unlocked.wrong_governor("performance"), None);
        assert_eq!(Unlocked.wrong_governor("powersave"), None);
    }

    /// A good stamp with its governor and its ticks set: 8 threads over 50 s, so that other
    /// processes' share in percent is their CPU-seconds over 4.
    pub(crate) fn judged_stamp(folder: &Path, name: &str, governor: &str, others: f64) -> std::path::PathBuf {
        let hz = ticks_f64(sys::ticks_per_second().unwrap());
        let text = with(&good(), "governor", &[&format!("governor {governor}")]);
        let text = with(&text, "power", &["power profile performance, on AC"]);
        let text = with(&text, "ticks-before", &["ticks-before 0 0 0 1 0 1000.0"]);
        let text = with(&text, "ticks-after", &[&format!("ticks-after {} 0 0 1 0 1050.0", others * hz)]);
        let file = folder.join(name);
        fs::write(&file, text).unwrap();
        file
    }

    /// How a run holds the lock while it is judged, taken by this process on a description of its own.
    enum Hold {
        Exclusive,
        Shared,
        None,
    }

    /// A lock file of the case's own, held as said; the file is kept open, and the lock with it, for as
    /// long as the case holds the handle.
    fn held_lock(folder: &Path, hold: &Hold) -> (std::path::PathBuf, fs::File) {
        let lock = folder.join("measure.lock");
        let file = fs::File::options().create(true).append(true).open(&lock).unwrap();
        match hold {
            Hold::Exclusive => file.lock().unwrap(),
            Hold::Shared => file.lock_shared().unwrap(),
            Hold::None => {}
        }
        (lock, file)
    }

    /// The verdict a judgement says it reached.
    #[derive(Debug, PartialEq)]
    enum Verdict {
        Pass,
        Fail,
        Void,
        Unjudged,
    }

    /// The suite's judgement of a run that took `spent` of 120 s and would exit with `status`, under the
    /// lock held as said (named unless `named` is false), against others' limit of 7 %: it must exit
    /// as the verdict says, a failure with the run's status, or with 1 for a run that passed its tests
    /// but not its time, and say so as the verdict says.
    fn judged(verdict: &Verdict, case: &str, spent: u64, status: u8, stamp: &Path, hold: &Hold, named: bool) {
        let folder = work(&format!("judged-{}", case.replace(' ', "-")));
        let (lock, _held) = held_lock(&folder, hold);
        let lock = if named { lock.to_string_lossy().into_owned() } else { String::new() };
        let mut said = Vec::new();
        let budget = Some((Some(120), spent));
        let judge = Judge { what: "the run", budget, stamp, tests_stamp: None, others: 7.0, lock: &lock, status };
        let exited = judge_exit(super::judge(&judge, &mut said));
        let said = String::from_utf8(said).unwrap();
        let want = match verdict {
            Verdict::Pass => 0,
            Verdict::Fail => status.max(1),
            Verdict::Void => VOID,
            Verdict::Unjudged => status,
        };
        assert_eq!(exited, want, "{case}: {said}");
        let lines = |start: &str| said.lines().filter(|line| line.starts_with(start)).count();
        assert_eq!(
            lines("the run is void, neither pass nor fail: "),
            usize::from(*verdict == Verdict::Void),
            "{case}: {said}"
        );
        assert_eq!(
            lines("time not judged: not run under "),
            usize::from(*verdict == Verdict::Unjudged && status == 0),
            "{case}: {said}"
        );
        assert_eq!(
            lines("the run counts, and failed "),
            usize::from(*verdict == Verdict::Fail && status != 0),
            "{case}: {said}"
        );
        if *verdict == Verdict::Void && status != 0 {
            assert!(
                said.contains(&format!(", so its failure (exit {status}) is not judged; run it again\n")),
                "{case}: {said}"
            );
        }
    }

    fn judge_exit(done: Done) -> u8 {
        done.map_or_else(|exit| exit.status, |()| 0)
    }

    #[test]
    fn the_suite_judges_a_measured_run_and_leaves_any_other_to_its_tests() {
        use {Hold::*, Verdict::*};
        let work = work("judge");
        let counts = judged_stamp(&work, "counts.stamp", "performance", 6.8);
        // The suite's measuring host need not describe laptop power settings.
        let desktop = with(&fs::read_to_string(&counts).unwrap(), "power", &["power profile none, no mains described"]);
        fs::write(&counts, desktop).unwrap();
        // 7.04 %, which reads 7.0 once rounded: the share is judged before it is rounded.
        let busy = judged_stamp(&work, "busy.stamp", "performance", 28.16);
        let powersave = judged_stamp(&work, "powersave.stamp", "powersave", 6.8);
        let none = judged_stamp(&work, "none.stamp", "none, the kernel scales no core's clock", 6.8);
        let unknown_governor = work.join("unknown-governor.stamp");
        fs::write(&unknown_governor, with(&good(), "governor", &["governor unknown: 1 of 8 cores name none"])).unwrap();
        let unknown_power = work.join("unknown-power.stamp");
        fs::write(
            &unknown_power,
            with(&good(), "power", &["power unknown: a mains supply does not say whether it is online"]),
        )
        .unwrap();
        judged(&Pass, "counts within its time", 100, 0, &counts, &Exclusive, true);
        judged(&Fail, "counts over its time", 130, 0, &counts, &Exclusive, true);
        judged(&Void, "beside busy others", 100, 0, &busy, &Exclusive, true);
        judged(&Void, "beside busy others over its time", 130, 0, &busy, &Exclusive, true);
        judged(&Void, "off performance", 100, 0, &powersave, &Exclusive, true);
        judged(&Void, "off performance over its time", 130, 0, &powersave, &Exclusive, true);
        judged(&Void, "scaling no core's clock", 100, 0, &none, &Exclusive, true);
        judged(&Void, "whose stamp does not hold", 100, 0, &unknown_governor, &Exclusive, true);
        judged(&Void, "whose power is unknown", 100, 0, &unknown_power, &Exclusive, true);
        judged(&Unjudged, "holding the lock shared", 100, 0, &counts, &Shared, true);
        judged(&Unjudged, "not holding the lock", 130, 0, &busy, &None, true);
        judged(&Unjudged, "on a host that names no lock", 100, 0, &counts, &Exclusive, false);
        // A measured run is judged when its tests fail too: a failure where the run counts stands, and
        // one where it does not is void.
        judged(&Fail, "counts whose tests failed", 60, 100, &counts, &Exclusive, true);
        judged(&Void, "beside busy others whose tests failed", 60, 100, &busy, &Exclusive, true);
        judged(&Void, "off performance whose tests failed", 60, 100, &powersave, &Exclusive, true);
        judged(&Unjudged, "not holding the lock whose tests failed", 60, 100, &busy, &None, true);
    }

    #[test]
    fn a_measured_run_without_a_single_budget_is_judged_for_void_conditions_alone() {
        let work = work("judge-no-budget");
        let counts = judged_stamp(&work, "counts.stamp", "performance", 6.8);
        let busy = judged_stamp(&work, "busy.stamp", "performance", 28.16);
        let powersave = judged_stamp(&work, "powersave.stamp", "powersave", 6.8);
        let unknown_power = unknown_power(&work);
        let (lock, file) = held_lock(&work, &Hold::Exclusive);
        let lock_str = lock.to_string_lossy().into_owned();
        let run = |stamp: &Path, lock: &str, status: u8| -> (u8, String) {
            let mut said = Vec::new();
            let j = Judge { what: "harness build", budget: None, stamp, tests_stamp: None, others: 7.0, lock, status };
            let code = judge_exit(super::judge(&j, &mut said));
            (code, String::from_utf8(said).unwrap())
        };
        let (code, said) = run(&counts, &lock_str, 0);
        assert_eq!(code, 0, "{said}");
        assert!(!said.contains("s budget"), "no budget line expected: {said}");
        assert!(said.contains("the run held "), "{said}");
        assert_eq!(run(&busy, &lock_str, 0).0, VOID, "busy host is void");
        assert_eq!(run(&powersave, &lock_str, 0).0, VOID, "off performance is void");
        assert_eq!(run(&unknown_power, &lock_str, 0).0, VOID, "changed power/governor is void");
        assert_eq!(run(&counts, &lock_str, 101).0, 101, "quiet failure keeps its exit");
        assert_eq!(run(&busy, &lock_str, 101).0, VOID, "busy failure is void");
        file.unlock().unwrap();
        assert_eq!(run(&counts, &lock_str, 0).0, VOID, "missing exclusive lock is void");
        assert_eq!(run(&counts, "", 0).0, VOID, "empty lock is void");
    }

    /// With no limit set the suite's counted run says its time and says no limit is set, neither
    /// passing nor failing for it, whatever the time; its failures and voids are as with a limit.
    #[test]
    fn a_suite_run_with_no_limit_reports_its_time_and_is_not_judged_by_it() {
        let work = work("judge-no-limit");
        let counts = judged_stamp(&work, "counts.stamp", "performance", 6.8);
        let powersave = judged_stamp(&work, "powersave.stamp", "powersave", 6.8);
        let (lock, _held) = held_lock(&work, &Hold::Exclusive);
        let lock = lock.to_string_lossy().into_owned();
        let run = |stamp: &Path, lock: &str, status: u8| -> (u8, String) {
            let mut said = Vec::new();
            let budget = Some((None, 9999));
            let judge = Judge { what: "the run", budget, stamp, tests_stamp: None, others: 7.0, lock, status };
            let code = judge_exit(super::judge(&judge, &mut said));
            (code, String::from_utf8(said).unwrap())
        };
        let unlimited = "the run took 9999 s; no limit is set for a run on performance, so it neither passes nor fails for its time";
        let (code, said) = run(&counts, &lock, 0);
        assert_eq!(code, 0, "{said}");
        assert!(said.lines().any(|line| line == unlimited), "{said}");
        assert!(!said.contains("budget"), "no limit was named: {said}");
        let (code, said) = run(&counts, "", 0);
        assert_eq!(code, 0, "{said}");
        assert!(said.contains("time not judged: ") && said.lines().any(|line| line == unlimited), "{said}");
        assert_eq!(run(&counts, &lock, 101).0, 101, "a counted failure keeps its exit");
        assert_eq!(run(&powersave, &lock, 0).0, VOID, "off performance is void with no limit too");
    }

    #[test]
    fn a_suite_run_is_judged_by_the_stamp_of_its_rust_tests_beside_its_own() {
        let work = work("judge-tests-stamp");
        let counts = judged_stamp(&work, "counts.stamp", "performance", 6.8);
        let powersave = judged_stamp(&work, "powersave.stamp", "powersave", 6.8);
        let changed = work.join("changed.stamp");
        let line = "governor unknown: it changed during the run, from 'performance' to 'powersave'";
        fs::write(&changed, with(&good(), "governor", &[line])).unwrap();
        let (lock, _held) = held_lock(&work, &Hold::Exclusive);
        let lock = lock.to_string_lossy().into_owned();
        let run = |tests: Option<&Path>, lock: &str, status: u8| -> (u8, String) {
            let mut said = Vec::new();
            let budget = Some((None, 100));
            let judge =
                Judge { what: "the run", budget, stamp: &counts, tests_stamp: tests, others: 7.0, lock, status };
            let code = judge_exit(super::judge(&judge, &mut said));
            (code, String::from_utf8(said).unwrap())
        };
        assert_eq!(run(None, &lock, 0).0, 0, "no stamp of the tests");
        assert_eq!(run(Some(&counts), &lock, 0).0, 0, "a stamp of the tests that holds");
        for status in [0, 101] {
            let (code, said) = run(Some(&changed), &lock, status);
            assert_eq!(code, VOID, "{said}");
            assert!(said.contains("is void, neither pass nor fail: its Rust tests' stamp does not hold"), "{said}");
            let (code, said) = run(Some(&powersave), &lock, status);
            assert_eq!(code, VOID, "{said}");
            assert!(said.contains("its CPU governor is not performance in its Rust tests' stamp"), "{said}");
            assert_eq!(run(Some(&changed), "", status).0, status, "an unmeasured run is its tests' alone");
        }
    }

    fn unknown_power(folder: &Path) -> std::path::PathBuf {
        let file = folder.join("unknown-power.stamp");
        fs::write(&file, with(&good(), "power", &["power unknown: a mains supply does not say whether it is online"]))
            .unwrap();
        file
    }

    const COMPOSITED: &str = "window on X display :0, mode 1920x1080 60.00; display: x11, compositor on, window manager kwin, window 1280x720";
    const UNCOMPOSITED: &str = "window on X display :0, mode 1920x1080 60.00; display: x11, compositor off, window manager kwin, window 1280x720";

    /// The gate's verdict on the run, on the display named (empty for none) and under the lock, against
    /// others' limit of 7 %, held to the exit wanted: counted (0), void, saying it is void exactly when
    /// it is, or refused (2), saying it drew with a software renderer exactly when it is. What it
    /// printed, and what it said on stderr.
    fn gated(want: u8, case: &str, run: &Run, display: &str, lock: &str) -> (String, String) {
        let mut said = Vec::new();
        let done = run_verdict_by(run, display, lock, &|| Ok(7.0), &mut said);
        let refused = done.as_ref().err().and_then(|exit| exit.said.clone()).unwrap_or_default();
        let said = String::from_utf8(said).unwrap();
        let lines = |text: &str, start: &str| text.lines().filter(|line| line.starts_with(start)).count();
        let void_lines = lines(&said, &format!("{} is void, neither pass nor fail: ", run.name));
        let refused_lines = lines(&refused, &format!("{} drew with a software renderer on X display ", run.name));
        assert_eq!(
            (judge_exit(done), void_lines, refused_lines),
            (want, usize::from(want == VOID), usize::from(want == 2)),
            "{case}: {said}{refused}"
        );
        (said, refused)
    }

    #[test]
    fn only_a_locked_measurement_on_the_reference_machine_requires_performance_and_reported_ac() {
        let work = work("reference-power");
        let counts = judged_stamp(&work, "counts.stamp", "powersave", 6.8);
        let text = fs::read_to_string(counts).unwrap();
        let stamp = work.join("power.stamp");
        let (lock, _held) = held_lock(&work, &Hold::Exclusive);
        let lock = lock.to_string_lossy();
        let profile = "its firmware power profile is not performance";
        let supply = "its supply does not report AC online";
        for (power, reason) in [
            ("profile balanced, on AC", profile),
            ("profile none, on AC", profile),
            ("profile performance, on battery", supply),
            ("profile performance, no mains described", supply),
            ("profile performance", supply),
        ] {
            fs::write(&stamp, with(&text, "power", &[&format!("power {power}")])).unwrap();
            let run = Run { name: "world", stamp: &stamp, why: "", render_path: "", measures: Measures::Yes };
            let (said, _) = gated(VOID, power, &run, "", &lock);
            assert!(said.contains(&format!("neither pass nor fail: {reason}; run it again")), "{said}");
            gated(0, power, &run, "", "");
            gated(0, power, &Run { measures: Measures::Nothing, ..run }, "", &lock);
        }
    }

    /// The gate's verdict on a run (world, scenarios or shot by name; whether it measures is the gate's
    /// answer, which runs.rs gives from TABLE and `runs::tests` proves) whose stamp
    /// and render path are given, with or without the lock held exclusively: it exits counted or void.
    #[test]
    fn the_gate_judges_a_run_that_measures_by_the_suites_rules_and_not_one_that_measures_nothing() {
        use Measures::{Nothing, Yes};
        let work = work("run-verdict");
        let counts = judged_stamp(&work, "counts.stamp", "powersave", 6.8);
        let busy = judged_stamp(&work, "busy.stamp", "powersave", 28.16);
        let performance = judged_stamp(&work, "performance.stamp", "performance", 6.8);
        let unknown_power = unknown_power(&work);
        let (lock, file) = held_lock(&work, &Hold::None);
        let lock = lock.to_string_lossy();
        let judged = |want: u8, case: &str, name: &str, stamp: &Path, why: &str, render_path: &str, measures| {
            gated(want, case, &Run { name, stamp, why, render_path, measures }, "", &lock).0
        };
        // Measured: the lock held exclusively.
        file.lock().unwrap();
        let said = judged(0, "a measured run that measures and counts", "world", &counts, "", "", Yes);
        assert!(said.starts_with("the run held "), "{said}");
        judged(VOID, "a measured run that measures off powersave", "world", &performance, "", "", Yes);
        judged(0, "a measured software shot beside busy other processes", "shot", &busy, "", "", Nothing);
        let said = judged(VOID, "a measured shot on a composited display", "shot", &counts, "", COMPOSITED, Yes);
        assert!(
            said.contains(
                "shot is void, neither pass nor fail: a compositor ran on the measured display; run it again\n"
            ),
            "{said}"
        );
        judged(0, "a measured shot on an uncomposited display", "shot", &counts, "", UNCOMPOSITED, Yes);
        let said =
            judged(0, "a measured software shot that names a compositor", "shot", &counts, "", COMPOSITED, Nothing);
        assert_eq!(said, "shot is not judged, as it measures nothing: a compositor ran on the measured display\n");
        // Unmeasured.
        file.unlock().unwrap();
        judged(0, "an unmeasured run that measures off powersave", "world", &performance, "", "", Yes);
        judged(VOID, "an unmeasured run that measures beside busy other processes", "world", &busy, "", "", Yes);
        judged(VOID, "the world scenario beside busy other processes", "scenario-world", &busy, "", "", Yes);
        judged(VOID, "an unmeasured run that measures whose stamp does not hold", "world", &unknown_power, "", "", Yes);
        judged(VOID, "a shot on a display whose stamp does not hold", "shot", &unknown_power, "", "", Yes);
        judged(0, "a software shot whose stamp does not hold", "shot", &unknown_power, "", "", Nothing);
        judged(0, "an unmeasured shot on a composited display", "shot", &counts, "", COMPOSITED, Yes);
        let said = judged(
            VOID,
            "a run that measures and gives its own reason",
            "world",
            &counts,
            "its window was short",
            "",
            Yes,
        );
        assert!(said.ends_with("world is void, neither pass nor fail: its window was short; run it again\n"), "{said}");
        let said = judged(
            0,
            "a run that measures nothing and gives its own reason",
            "doll-grounded",
            &busy,
            "its window was short",
            "",
            Nothing,
        );
        assert_eq!(said, "doll-grounded is not judged, as it measures nothing: its window was short\n");
    }

    /// A view rung run whose view was not whole, its window unopened or not whole at close, is the
    /// view's cap only where the gate finds no other reason: quiet and uncomposited it is; composited on
    /// a measured display, beside busy others, with a power line that changed, or off powersave on a
    /// measured run, it stays void.
    #[test]
    fn a_view_not_whole_is_the_view_cap_only_where_the_gate_finds_nothing_else() {
        let work = work("view-capped");
        let counts = judged_stamp(&work, "counts.stamp", "powersave", 6.8);
        let busy = judged_stamp(&work, "busy.stamp", "powersave", 28.16);
        let performance = judged_stamp(&work, "performance.stamp", "performance", 6.8);
        let unknown_power = unknown_power(&work);
        let (lock, file) = held_lock(&work, &Hold::Exclusive);
        let lock = lock.to_string_lossy();
        let capped = |stamp: &Path, render_path: &str| {
            view_capped_by("frame-unsynced", stamp, render_path, ":0", &lock, &|| Ok(7.0), &mut Vec::new()).unwrap()
        };
        assert!(capped(&counts, UNCOMPOSITED), "quiet and uncomposited");
        assert!(!capped(&counts, COMPOSITED), "composited on the measured display");
        assert!(!capped(&busy, UNCOMPOSITED), "beside busy others");
        assert!(!capped(&unknown_power, UNCOMPOSITED), "a power line the stamp refuses");
        assert!(!capped(&performance, UNCOMPOSITED), "off powersave on a measured run");
        file.unlock().unwrap();
        assert!(capped(&performance, UNCOMPOSITED), "off powersave, unmeasured, as the gate judges it");
    }

    /// A stamp like another but for the `gpu` line its client named.
    fn drawn_by(folder: &Path, name: &str, from: &Path, gpu: &str) -> std::path::PathBuf {
        let file = folder.join(name);
        fs::write(&file, with(&fs::read_to_string(from).unwrap(), "gpu", &[gpu])).unwrap();
        file
    }

    const LLVMPIPE: &str = "gpu vendor Mesa | renderer llvmpipe (LLVM 19.1.7, 256 bits) | version 4.5 (Core Profile) Mesa 25.0.7-2+deb13u1";

    /// What drew, as the stamp of a run that drew keeps the client's gpu line: the shot and ui-screen on
    /// a named display whose GL is llvmpipe are refused, a measured one on a loaded host too, before
    /// its verdict; the same runs on the Radeon pass that check (the control); a software run asked for
    /// by name, which llvmpipe draws under a virtual X server, stays as it is, not judged; and every
    /// software renderer of the list is refused, not llvmpipe alone.
    #[test]
    fn the_gate_refuses_a_run_drawn_by_a_software_renderer_on_a_named_display() {
        use Measures::{Nothing, Yes};
        let work = work("renderer");
        let counts = judged_stamp(&work, "counts.stamp", "powersave", 6.8);
        let busy = judged_stamp(&work, "busy.stamp", "powersave", 28.16);
        let llvmpipe = drawn_by(&work, "llvmpipe.stamp", &counts, LLVMPIPE);
        let llvmpipe_busy = drawn_by(&work, "llvmpipe-busy.stamp", &busy, LLVMPIPE);
        let radeon = drawn_by(&work, "radeon.stamp", &counts, crate::stamp::tests::RADEON);
        let softpipe = drawn_by(
            &work,
            "softpipe.stamp",
            &counts,
            "gpu vendor Mesa | renderer softpipe | version 3.3 (Core Profile) Mesa 25.0.7-2+deb13u1",
        );
        let software = "window under Xvfb; display: x11, compositor off, window manager none, window 1280x720";
        let (lock, file) = held_lock(&work, &Hold::None);
        let lock = lock.to_string_lossy();
        let drawn = |want: u8, case: &str, name: &str, stamp: &Path, display: &str, render_path: &str, measures| {
            gated(want, case, &Run { name, stamp, why: "", render_path, measures }, display, &lock)
        };
        for name in ["shot", "ui-screen"] {
            file.lock().unwrap();
            let case =
                format!("a measured {name} on a named display whose GL is llvmpipe, beside busy other processes");
            drawn(2, &case, name, &llvmpipe_busy, ":0", UNCOMPOSITED, Yes);
            file.unlock().unwrap();
            drawn(
                2,
                &format!("a {name} on a named display whose GL is llvmpipe"),
                name,
                &llvmpipe,
                ":0",
                UNCOMPOSITED,
                Yes,
            );
            let case = format!("a {name} on a named display whose GL is the Radeon's");
            drawn(0, &case, name, &radeon, ":0", UNCOMPOSITED, Yes);
            let case = format!("a software {name} asked for by name, drawn by llvmpipe");
            assert_eq!(
                drawn(0, &case, name, &llvmpipe, "", software, Nothing),
                (String::new(), String::new()),
                "{case}"
            );
        }
        let (_, refused) =
            drawn(2, "a shot on a named display whose GL is softpipe", "shot", &softpipe, ":0", UNCOMPOSITED, Yes);
        assert_eq!(
            refused,
            "shot drew with a software renderer on X display :0 (vendor Mesa | renderer softpipe | version 3.3 \
             (Core Profile) Mesa 25.0.7-2+deb13u1): give it a display whose GL is the GPU's, or \
             MORK_SOFTWARE_RENDER=1 without MORK_DISPLAY for a software run"
        );
    }

    /// Deploy holds a run's logs by the answer the target wrote into them: the same stamp, refused for
    /// a power line that changed, fails a measurement's logs and not those of a run that measures
    /// nothing; a measurement's whose stamp holds pass; logs that do not say whether the run measures,
    /// or hold another run's answer, are held as a measurement's; and with no stamp at all, a run that
    /// measures nothing holds, while a measurement (a void at the wait) fails.
    #[test]
    fn deploy_holds_a_runs_logs_by_the_answer_they_carry() {
        use Measures::{Nothing, Yes};
        let work = work("logs-hold");
        let counts = judged_stamp(&work, "counts.stamp", "powersave", 6.8);
        let unknown_power = unknown_power(&work);
        let mut case = 0;
        let mut held = |want: bool, what: &str, run: &str, told: Option<(&str, Measures)>, stamp: Option<&Path>| {
            case += 1;
            let logs = work.join(format!("logs-{case}"));
            fs::create_dir_all(&logs).unwrap();
            if let Some(stamp) = stamp {
                fs::copy(stamp, logs.join("run.stamp")).unwrap();
            }
            if let Some((told, measures)) = told {
                run_tell_as(told, &logs, measures).unwrap();
            }
            assert_eq!(logs_hold(&logs, run).is_ok(), want, "{what}");
        };
        held(
            false,
            "a measurement's logs whose stamp was refused",
            "scenario-world",
            Some(("scenario-world", Yes)),
            Some(&unknown_power),
        );
        held(
            true,
            "a software shot's logs whose stamp was refused",
            "shot",
            Some(("shot", Nothing)),
            Some(&unknown_power),
        );
        held(
            true,
            "a measurement's logs whose stamp holds",
            "scenario-world",
            Some(("scenario-world", Yes)),
            Some(&counts),
        );
        held(false, "logs that do not say whether the run measures", "scenario-world", None, Some(&unknown_power));
        held(
            false,
            "logs that hold another run's answer",
            "scenario-world",
            Some(("client-test", Nothing)),
            Some(&unknown_power),
        );
        held(
            true,
            "the logs of a run that measures nothing, with no stamp",
            "client-test",
            Some(("client-test", Nothing)),
            None,
        );
        held(false, "a measurement's logs with no stamp", "scenario-world", Some(("scenario-world", Yes)), None);
    }

    #[test]
    fn a_runs_stamp_is_ended_for_its_judgement_as_the_run_got() {
        let work = work("stamp-end");
        let me = std::process::id();
        let radeon = work.join("radeon.log");
        fs::write(&radeon, "gpu vendor AMD | renderer VERDE | version 4.5 Mesa\n").unwrap();
        let no_gpu = work.join("no-gpu.log");
        fs::write(&no_gpu, "visit-result OK\n").unwrap();
        let absent = work.join("absent.log");
        let window = "window on X display :0";
        let gpu = |file: &Path| stamp::part(&file.to_string_lossy(), "gpu").unwrap();
        // The machine's own governor or power may be unknown, which ends the stamp whatever else.
        let machine_known = !machine::governor(&machine::sys_root()).starts_with("governor unknown")
            && !machine::power(&machine::sys_root()).starts_with("power unknown");

        let file = begun(&work, "failed-no-gpu.stamp", &[]);
        stamp_end(&file, me, 100, Some((&absent, window))).unwrap();
        assert!(gpu(&file).starts_with("none: "), "a failed run whose client named no GPU is headless");
        let file = begun(&work, "failed-gpu.stamp", &[]);
        stamp_end(&file, me, 100, Some((&radeon, window))).unwrap();
        assert!(gpu(&file).starts_with("vendor AMD "), "a failed run whose client named its GPU drew");
        let file = begun(&work, "governor-changed.stamp", &[("governor", "governor unlike any machine's")]);
        stamp_end(&file, me, 100, Some((&absent, window))).unwrap();
        let file = begun(&work, "power-changed.stamp", &[("power", "power profile unlike any machine's")]);
        stamp_end(&file, me, 100, Some((&absent, window))).unwrap();
        let file = begun(&work, "headless-power-changed.stamp", &[("power", "power profile unlike any machine's")]);
        stamp_end(&file, me, 0, None).unwrap();
        assert!(gpu(&file).starts_with("none: "));
        if machine_known {
            let file = begun(&work, "passed-no-gpu.stamp", &[]);
            assert_eq!(stamp_end(&file, me, 0, Some((&no_gpu, window))).unwrap_err().status, 1);
            let file = begun(&work, "other-script.stamp", &[("ticks-before", "ticks-before 0 0 0 1 0 1000.0")]);
            assert_eq!(stamp_end(&file, me, 100, None).unwrap_err().status, 100);
        }
    }
}
