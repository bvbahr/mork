//! The trial driver (slice/limits, its DESIGN.md): a trial steps one dimension of load over its rungs,
//! each rung a run that exists today (rung.rs), walked by one rule (walk.rs), each ran rung judged
//! against the client's budgets in trials.json (plan.rs, logs.rs), and writes one report (report.rs).
//! Its results are held as deploy holds a run's logs (`hold`), and several machines' reports of one
//! trial read side by side (`compare`).

pub mod logs;
pub mod plan;
mod report;
pub mod rung;
mod walk;

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::{Done, Exit, stamp, verdict};

pub use plan::Kind;
pub use rung::supervise;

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

/// What the trial reports under a folder say of its stamps: those of the rung runs they count, which
/// must each be there and verify, and those of the runs they do not count as a measurement, which hold
/// whatever they say: void runs, run again, and runs ended at the memory cap (`Outcome::stamp_counted`).
/// A failed run counts neither way: its stamp, where it left one, is verified as any other under the
/// folder.
#[derive(Debug, Default, PartialEq)]
pub struct Evidence {
    pub counted: Vec<PathBuf>,
    pub excused: Vec<PathBuf>,
}

/// The evidence the reports under a folder name; refused, saying which, for a report that is not one: no
/// list of rungs, a rung of no outcome the walk gives, or a counted rung that names no stamp.
pub fn evidence(folder: &Path) -> Result<Evidence, Exit> {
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
    use walk::Outcome;
    // Every outcome but a failure, which counts neither way.
    let words = |counted: bool| -> Vec<&str> {
        Outcome::ALL
            .iter()
            .filter(|outcome| **outcome != Outcome::Failed && outcome.stamp_counted() == counted)
            .map(report::outcome_word)
            .collect()
    };
    let (counted, excused) = (words(true), words(false));
    let failed = report::outcome_word(&Outcome::Failed);
    let mut found = Vec::new();
    reports(folder, &mut found);
    // The held folder's own report is a judged scenarios run's, beside its logs (scripts/scenarios.sh);
    // a trial's is in the trial's folder below it (scripts/trial.sh).
    found.retain(|file| *file != folder.join(REPORT_JSON));
    found.sort();
    let mut evidence = Evidence::default();
    for file in found {
        let report = read_report(&file)?;
        let malformed = |why: String| Exit::fail(format!("trial: {} is no trial report: {why}", file.display()));
        let trial = file.parent().expect("a report's file is in its trial's folder");
        let rungs = report["rungs"].as_array().ok_or_else(|| malformed("it lists no rungs".into()))?;
        for rung in rungs {
            let outcome = rung["outcome"].as_str().unwrap_or_default();
            let stamp = match &rung["stamp"] {
                Value::String(stamp) => Some(trial.join(stamp)),
                Value::Null => None,
                other => return Err(malformed(format!("a rung's stamp is {other}"))),
            };
            if counted.contains(&outcome) {
                evidence.counted.push(stamp.ok_or_else(|| malformed(format!("a {outcome} rung names no stamp")))?);
            } else if excused.contains(&outcome) {
                evidence.excused.extend(stamp);
            } else if outcome != failed {
                return Err(malformed(format!("a rung's outcome is {}", rung["outcome"])));
            }
        }
    }
    Ok(evidence)
}

/// Holds a trial's results as deploy holds a run's logs (`harness logs-hold`), wherever they ran: each
/// counted rung's stamp is there and verifies, every other stamp under the folder verifies but those no
/// trial counts, and there is one that does. The owner's results archive is held so on the build host
/// (the limits slice's DESIGN.md, Packaging).
pub fn hold(folder: &Path) -> Done {
    let evidence = evidence(folder)?;
    evidence.counted.iter().try_for_each(|file| stamp::verify(file))?;
    stamp::verify_folder(folder, &evidence.excused)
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

    /// A void rung run's stamp, and one capped by memory, do not hold a trial's results back; every other
    /// rung run's stamp does, and each counted rung's must be there, however many others verify.
    #[test]
    fn a_trial_holds_on_each_counted_stamp_but_for_those_of_runs_it_did_not_count() {
        let folder = std::env::temp_dir().join(format!("mork-trial-hold-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let trial = folder.join("trials/view");
        fs::create_dir_all(&trial).unwrap();
        let stamp = |value: u32| format!("rungs/{value}-1/frame-unsynced.stamp");
        let rung = |value: u32, outcome: &str| serde_json::json!({ "value": value, "outcome": outcome, "stamp": stamp(value) });
        let write = |rungs: serde_json::Value| {
            fs::write(trial.join(REPORT_JSON), serde_json::json!({ "rungs": rungs }).to_string()).unwrap();
        };
        // A rung the view capped counts as a ran one does: its run was measured on a quiet host; one the
        // view left void is excused as any void.
        write(serde_json::json!([
            rung(24, "void-unwhole"),
            rung(32, "void"),
            rung(48, "capped-memory"),
            rung(64, "ran"),
            rung(96, "capped-whole")
        ]));
        // A judged scenarios run's report, beside its logs, lists no rungs and is not a trial's.
        fs::write(folder.join(REPORT_JSON), serde_json::json!({ "verdict": "passed" }).to_string()).unwrap();
        assert_eq!(
            evidence(&folder).unwrap(),
            Evidence {
                counted: vec![trial.join(stamp(64)), trial.join(stamp(96))],
                excused: vec![trial.join(stamp(24)), trial.join(stamp(32)), trial.join(stamp(48))]
            }
        );
        // However the folder is spelled: relative to here, or as `trials/..`, as `hold .` from trials/ is.
        let here = std::env::current_dir().unwrap();
        let relative =
            here.components().skip(1).map(|_| "..").collect::<PathBuf>().join(folder.strip_prefix("/").unwrap());
        for spelled in [relative.clone(), relative.join("trials/view/.."), folder.join("trials/..")] {
            let found = evidence(&spelled).unwrap();
            assert_eq!((found.counted.len(), found.excused.len()), (2, 3), "{}", spelled.display());
        }
        for value in [24, 32, 48, 64, 96] {
            fs::create_dir_all(trial.join(format!("rungs/{value}-1"))).unwrap();
            fs::write(trial.join(stamp(value)), "broken\n").unwrap();
        }
        assert!(hold(&folder).is_err(), "the ran rungs' stamps are broken");
        // A whole stamp at 96 and none at 64: the one left verifies, yet 64's evidence is gone.
        fs::write(trial.join(stamp(96)), crate::stamp::tests::good()).unwrap();
        fs::remove_file(trial.join(stamp(64))).unwrap();
        let missing = hold(&folder).unwrap_err().said.unwrap_or_default();
        assert!(missing.contains("64-1/frame-unsynced.stamp is missing"), "{missing}");
        fs::write(trial.join(stamp(64)), crate::stamp::tests::good()).unwrap();
        assert!(hold(&folder).is_ok(), "each counted stamp whole, the uncounted ones excused");
        for malformed in [
            serde_json::json!({ "rungs": "none" }),
            serde_json::json!({ "rungs": [{ "value": 64, "outcome": "ran", "stamp": null }] }),
            serde_json::json!({ "rungs": [{ "value": 64, "outcome": "fine", "stamp": stamp(64) }] }),
            serde_json::json!({}),
        ] {
            fs::write(trial.join(REPORT_JSON), malformed.to_string()).unwrap();
            assert!(evidence(&folder).is_err(), "{malformed}");
        }
        fs::remove_dir_all(&folder).unwrap();
    }
}
