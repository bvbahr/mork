//! The verdicts on a run (D-4DCUEZRCVRYPM5K4): a run whose conditions make its time or its failure
//! mean nothing is void, neither pass nor fail, and is run again. The two rules are applied here
//! alone: the load rule (`quiet`) and the governor rule (`powersave`). The suite judges its own run
//! (`judge`); the runs that measure apart from it are held to the same rules (`run_verdict`) by the
//! limits mise.toml sets, `TEST_OTHERS_PERCENT` and `TEST_QUIET_WAIT_SECONDS`, which a bundle carries
//! in its measure.env.

use std::io::Write;
use std::path::Path;

use crate::{Done, Exit, lock, number, stamp};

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

/// The governor rule, and the one place it is applied: a stamp's governor, its line without the part's
/// name, is plain powersave, the governor budgets are judged on (D-CBCY4M2MH23FPM7A). A measured run
/// checks it before it waits (wait.rs), and is judged by it on its exit.
pub fn powersave(governor: &str) -> bool {
    governor == "powersave"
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

/// Whether the run is judged by the governor rule: only a measured one is.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Measured {
    Yes,
    No,
}

/// Why a run whose stamp has ended is void, each reason in turn, none when it counts; it says the
/// share and the governor it judged by. Void when the stamp does not hold (`stamp::verify` refuses an
/// unknown governor or power line, one that changed during the run among them), or other processes'
/// share passed the limit (`quiet`); and, on a measured run only, when its governor is not powersave
/// (`powersave`). Which power profile and supply it ran on are recorded, not judged
/// (B-AHDLGENGYCIIONZC).
fn why_void(file: &Path, limit: f64, measured: Measured, out: &mut dyn Write) -> Result<Vec<String>, Exit> {
    if let Err(refused) = stamp::verify(file) {
        if let Some(said) = refused.said {
            eprintln!("{said}");
        }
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
    if measured == Measured::Yes && !powersave(&governor) {
        why.push("its CPU governor is not powersave".into());
    }
    Ok(why)
}

/// Once the stamp of a run that measures apart from the suite has ended, ends it void for any reason
/// `why_void` finds, the governor's only on a measured run (one that holds `MORK_MEASURE_LOCK`
/// exclusively), or for `why`, the run's own reason, empty for none. Returns when the run counts.
pub fn run_verdict(what: &str, file: &Path, why: &str, out: &mut dyn Write) -> Done {
    let lock = std::env::var("MORK_MEASURE_LOCK").unwrap_or_default();
    run_verdict_by(what, file, why, &lock, setting("TEST_OTHERS_PERCENT")?, out)
}

/// `run_verdict` under the lock and others' limit given.
fn run_verdict_by(what: &str, file: &Path, why: &str, lock: &str, others: f64, out: &mut dyn Write) -> Done {
    let measured = if lock::measured(lock) {
        writeln!(out, "the run held {lock} exclusively")?;
        Measured::Yes
    } else {
        Measured::No
    };
    let mut reasons = why_void(file, others, measured, out)?;
    if !why.is_empty() {
        reasons.push(why.to_owned());
    }
    if reasons.is_empty() { Ok(()) } else { Err(void(out, what, &reasons.join("; "))) }
}

/// What the suite's judgement weighs.
pub struct Judge<'a> {
    pub what: &'a str,
    /// The suite's budget, in seconds.
    pub limit: u64,
    /// The seconds its counted steps took.
    pub spent: u64,
    pub stamp: &'a Path,
    /// Others' limit, in percent.
    pub others: f64,
    /// The measurement lock, empty when the host names none.
    pub lock: &'a str,
    /// The status the run would exit with.
    pub status: u8,
}

/// The suite's judgement of its run off CI on any exit but one by a signal, which is not judged; it
/// ends with the verdict. Only a run that held the lock exclusively is measured. One that is not and
/// passed says on one line that its time is not judged and how to have it judged; any that is not
/// leaves its exit to its tests. A measured run counts when its stamp holds, keeps to `powersave` and
/// keeps to `quiet` (`why_void`); it then fails as its tests did, saying that its failure counts, or
/// passes or fails on its time. One that misses any is void, a failed one too, whose failure is then
/// not judged. The lock is checked here, not read from the stamp, as only the run's own process tree
/// can tell who holds it.
pub fn judge(judge: &Judge, out: &mut dyn Write) -> Done {
    let Judge { what, limit, spent, stamp, others, lock, status } = *judge;
    let failed = if status == 0 { Ok(()) } else { Err(Exit::status(status)) };
    if status == 0 {
        took(what, spent, limit, out)?;
        if lock.is_empty() {
            writeln!(
                out,
                "time not judged: not run under a measurement lock exclusively, as MORK_MEASURE_LOCK names none on this host; for a judged run: name it in the host's mise config, then mise run test --measured"
            )?;
            return Ok(());
        }
        if !lock::measured(lock) {
            writeln!(
                out,
                "time not judged: not run under {lock} exclusively; for a judged run: mise run test --measured"
            )?;
            return Ok(());
        }
    } else if !lock::measured(lock) {
        return failed;
    }
    writeln!(out, "the run held {lock} exclusively")?;
    let why = why_void(stamp, others, Measured::Yes, out)?;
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
    over(what, spent, limit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::machine::{self, NOT_POWERSAVE, ticks_f64};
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
    fn the_governor_rule_takes_plain_powersave_alone() {
        assert!(powersave("powersave"));
        assert!(!powersave(&format!("performance{NOT_POWERSAVE}")));
        assert!(!powersave(&format!("none, the kernel scales no core's clock{NOT_POWERSAVE}")));
    }

    /// A good stamp with its governor and its ticks set: 8 threads over 50 s, so that other
    /// processes' share in percent is their CPU-seconds over 4.
    fn judged_stamp(folder: &Path, name: &str, governor: &str, others: f64) -> std::path::PathBuf {
        let hz = ticks_f64(sys::ticks_per_second());
        let text = with(&good(), "governor", &[&format!("governor {governor}")]);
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
        let judge = Judge { what: "the run", limit: 120, spent, stamp, others: 7.0, lock: &lock, status };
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
        let counts = judged_stamp(&work, "counts.stamp", "powersave", 6.8);
        // 7.04 %, which reads 7.0 once rounded: the share is judged before it is rounded.
        let busy = judged_stamp(&work, "busy.stamp", "powersave", 28.16);
        let performance = judged_stamp(&work, "performance.stamp", &format!("performance{NOT_POWERSAVE}"), 6.8);
        let none =
            judged_stamp(&work, "none.stamp", &format!("none, the kernel scales no core's clock{NOT_POWERSAVE}"), 6.8);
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
        judged(&Void, "off powersave", 100, 0, &performance, &Exclusive, true);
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
        judged(&Void, "off powersave whose tests failed", 60, 100, &performance, &Exclusive, true);
        judged(&Unjudged, "not holding the lock whose tests failed", 60, 100, &busy, &None, true);
    }

    #[test]
    fn a_run_that_measures_is_judged_by_the_suites_rules_the_governors_only_when_measured() {
        let work = work("run-verdict");
        let counts = judged_stamp(&work, "counts.stamp", "powersave", 6.8);
        let busy = judged_stamp(&work, "busy.stamp", "powersave", 28.16);
        let performance = judged_stamp(&work, "performance.stamp", &format!("performance{NOT_POWERSAVE}"), 6.8);
        let unknown_power = work.join("unknown-power.stamp");
        fs::write(
            &unknown_power,
            with(&good(), "power", &["power unknown: a mains supply does not say whether it is online"]),
        )
        .unwrap();
        // The lock is held, as a measured run holds it, only for the cases that name it measured.
        let lock = work.join("measure.lock");
        let file = fs::File::options().create(true).append(true).open(&lock).unwrap();
        let lock = lock.to_string_lossy();
        let verdict = |stamp: &Path, why: &str| -> (u8, String) {
            let mut said = Vec::new();
            let exited = judge_exit(run_verdict_by("the run", stamp, why, &lock, 7.0, &mut said));
            (exited, String::from_utf8(said).unwrap())
        };
        let void_lines = |said: &str| said.lines().filter(|line| line.starts_with("the run is void, ")).count();
        file.lock().unwrap();
        let (exited, said) = verdict(&counts, "");
        assert_eq!((exited, void_lines(&said)), (0, 0), "a measured run that counts: {said}");
        assert!(said.starts_with("the run held "), "{said}");
        let (exited, said) = verdict(&performance, "");
        assert_eq!((exited, void_lines(&said)), (VOID, 1), "a measured run off powersave: {said}");
        file.unlock().unwrap();
        assert_eq!(verdict(&performance, "").0, 0, "an unmeasured run off powersave");
        assert_eq!(verdict(&busy, "").0, VOID, "an unmeasured run beside busy others");
        assert_eq!(verdict(&unknown_power, "").0, VOID, "an unmeasured run whose stamp does not hold");
        let (exited, said) = verdict(&counts, "its window was short");
        assert_eq!(exited, VOID, "a run that gives its own reason");
        assert!(
            said.ends_with("the run is void, neither pass nor fail: its window was short; run it again\n"),
            "{said}"
        );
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
