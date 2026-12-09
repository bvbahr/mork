//! The trial driver (slice/limits, its DESIGN.md): a trial steps one dimension of load over its rungs,
//! each rung a run that exists today (rung.rs), walked by one rule (walk.rs), each ran rung judged
//! against the client's budgets in trials.json (plan.rs, logs.rs), and writes one report (report.rs).

mod logs;
mod plan;
mod report;
mod rung;
mod walk;

use std::fs;
use std::io::Write;
use std::path::Path;

use crate::{Done, Exit, verdict};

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
    let report = report::json(folder, &plan, trial, &walked, &made)?;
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
