//! The trial driver (slice/limits, its DESIGN.md): a trial steps one dimension of load over its rungs,
//! each rung a run that exists today (rung.rs), walked by one rule (walk.rs), each ran rung judged
//! against the client's budgets in trials.json (plan.rs, logs.rs), and writes one report (report.rs).
//! Its results are held as deploy holds a run's logs (`hold`), and several machines' reports of one
//! trial read side by side (`compare`).

mod logs;
mod plan;
mod report;
mod rung;
mod walk;

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::{Done, Exit, stamp, sys, verdict};

pub use plan::Kind;

/// The files a trial writes in its folder, which a new run of it replaces.
const REPORT_JSON: &str = "report.json";
const REPORT_MD: &str = "report.md";
const RUNGS: &str = "rungs";

/// Runs the trial into the folder, from the checkout or bundle at `root`: its rung runs under
/// `rungs/<value>-<run>/`, its report beside them, which it also says. Exits as its runs ended it: void
/// (exit 3) or failed, else 0 whatever its limits came to.
pub fn run(root: &Path, kind: Kind, folder: &Path, out: &mut dyn Write) -> Done {
    let plan = plan::Plan::load(root)?;
    let trial = plan.trial(kind)?;
    sys::adopt_orphans()?;
    fs::create_dir_all(folder)?;
    for file in [REPORT_JSON, REPORT_MD] {
        if folder.join(file).exists() {
            fs::remove_file(folder.join(file))?;
        }
    }
    if folder.join(RUNGS).exists() {
        fs::remove_dir_all(folder.join(RUNGS))?;
    }
    let mut runner = rung::Runner { root, folder, plan: &plan, trial, made: Vec::new(), out: &mut *out };
    let walked = walk::walk(trial.rungs.len(), trial.limits.len(), &mut runner)?;
    let made = std::mem::take(&mut runner.made);
    let (measured, deploy_target) = report::provenance();
    let report = report::json(folder, &plan, trial, &walked, &made, measured, deploy_target.as_deref())?;
    let json = serde_json::to_string_pretty(&report).map_err(|error| Exit::fail(format!("trial: {error}")))?;
    fs::write(folder.join(REPORT_JSON), json + "\n")?;
    let markdown = report::markdown(&report);
    fs::write(folder.join(REPORT_MD), &markdown)?;
    write!(out, "{markdown}")?;
    match report::ended(&walked) {
        Some(walk::State::Void) => {
            Err(verdict::void(out, &format!("trial {}", kind.name()), "a rung was void three times in a row"))
        }
        Some(_) => Err(Exit::fail(format!("trial {}: a rung run failed; its console.log says why", kind.name()))),
        None => Ok(()),
    }
}

fn read_report(file: &Path) -> Result<Value, Exit> {
    let text = fs::read_to_string(file)
        .map_err(|error| Exit::fail(format!("trial: {} cannot be read: {error}", file.display())))?;
    serde_json::from_str(&text).map_err(|error| Exit::fail(format!("trial: {} is not JSON: {error}", file.display())))
}

/// The stamps under the folder that no trial counts as a measurement: those of rung runs its report
/// says were void, which it ran again, or ended at the memory cap. A trial's results hold with these
/// whatever they say; every other stamp under the folder must verify (`hold`).
pub fn unmeasured(folder: &Path) -> Result<Vec<PathBuf>, Exit> {
    fn reports(folder: &Path, found: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(folder) else { return };
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            if path.is_dir() {
                reports(&path, found);
            } else if path.file_name().is_some_and(|name| name == REPORT_JSON) {
                found.push(path);
            }
        }
    }
    let mut found = Vec::new();
    reports(folder, &mut found);
    let mut unmeasured = Vec::new();
    for file in found {
        let report = read_report(&file)?;
        let trial = file.parent().expect("a report's file is in its trial's folder");
        for rung in report["rungs"].as_array().into_iter().flatten() {
            let outcome = rung["outcome"].as_str().unwrap_or_default();
            let counts = outcome != report::outcome_word(&walk::Outcome::Void)
                && outcome != report::outcome_word(&walk::Outcome::CappedMemory);
            if let (false, Some(stamp)) = (counts, rung["stamp"].as_str()) {
                unmeasured.push(trial.join(stamp));
            }
        }
    }
    Ok(unmeasured)
}

/// Holds a trial's results as deploy holds a run's logs (`harness logs-hold`), wherever they ran: every
/// stamp under the folder verifies but those no trial counts (`unmeasured`), and there is one that
/// does. The owner's results archive is held so on rob1 (the limits slice's DESIGN.md, Packaging).
pub fn hold(folder: &Path) -> Done {
    stamp::verify_folder(folder, &unmeasured(folder)?)
}

/// Several machines' reports of one trial side by side (report.rs `compare`), said on `out`.
pub fn compare(files: &[&str], out: &mut dyn Write) -> Done {
    let reports = files.iter().map(|file| read_report(Path::new(file))).collect::<Result<Vec<_>, _>>()?;
    write!(out, "{}", report::compare(&reports)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A void rung run's stamp, and a capped one's, do not hold a trial's results back; every other
    /// rung run's stamp does.
    #[test]
    fn a_trial_holds_but_for_the_stamps_of_runs_it_did_not_count() {
        let folder = std::env::temp_dir().join(format!("mork-trial-hold-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let trial = folder.join("trials/view");
        fs::create_dir_all(&trial).unwrap();
        let rung = |value: u32, outcome: &str| serde_json::json!({ "value": value, "outcome": outcome, "stamp": format!("rungs/{value}-1/frame-unsynced.stamp") });
        let report = serde_json::json!({ "rungs": [rung(32, "void"), rung(48, "capped-memory"), rung(64, "ran")] });
        fs::write(trial.join(REPORT_JSON), report.to_string()).unwrap();
        assert_eq!(
            unmeasured(&folder).unwrap(),
            [trial.join("rungs/32-1/frame-unsynced.stamp"), trial.join("rungs/48-1/frame-unsynced.stamp")]
        );
        for value in [32, 48, 64] {
            fs::create_dir_all(trial.join(format!("rungs/{value}-1"))).unwrap();
            fs::write(trial.join(format!("rungs/{value}-1/frame-unsynced.stamp")), "broken\n").unwrap();
        }
        assert!(hold(&folder).is_err(), "the ran rung's stamp is broken");
        fs::remove_file(trial.join("rungs/64-1/frame-unsynced.stamp")).unwrap();
        assert!(hold(&folder).is_err(), "no stamp that counts");
        fs::remove_dir_all(&folder).unwrap();
    }
}
