//! A trial's one report (the limits slice's DESIGN.md, The report): report.json, the machine-readable
//! one, and report.md, the table rendered from it, both in the trial's folder beside its rung runs.

use std::fmt::Write;
use std::path::Path;

use serde_json::{Map, Value, json};

use crate::trial::logs::Verdict;
use crate::trial::plan::{Judged, Plan, Trial};
use crate::trial::rung::Made;
use crate::trial::walk::{Outcome, State, Walk};
use crate::{Exit, lock, stamp};

fn outcome_word(outcome: &Outcome) -> &'static str {
    match outcome {
        Outcome::Ran(_) => "ran",
        Outcome::Void => "void",
        Outcome::Failed => "failed",
        Outcome::CappedMemory => "capped-memory",
        Outcome::CappedJoin => "capped-join",
    }
}

/// The machine the trial ran on: its first stamp, part by part; whether it ran through deploy, which
/// measures on the reference machine and gives it the lock it holds (lock.rs `measured`); and how its
/// frames reached a screen.
fn machine(folder: &Path, made: &[Made]) -> Result<Value, Exit> {
    let Some(file) = made.iter().find_map(|made| made.stamp.as_ref()) else { return Ok(Value::Null) };
    let text = stamp::read(&folder.join(file))?;
    let mut machine: Map<String, Value> =
        stamp::parts(&text).into_iter().map(|(part, value)| (part.to_owned(), value.into())).collect();
    let display = machine.get("render-path").cloned().unwrap_or(Value::Null);
    machine.insert("reference".into(), lock::measured(&std::env::var("MORK_MEASURE_LOCK").unwrap_or_default()).into());
    machine.insert("display".into(), display);
    Ok(machine.into())
}

fn rung(folder: &Path, trial: &Trial, made: &Made) -> Result<Value, Exit> {
    let timings: Map<String, Value> = made
        .logs
        .timings
        .iter()
        .map(|(name, timing)| {
            let figures = json!({ "p50": timing.p50, "p95": timing.p95, "p99": timing.p99, "max": timing.max,
                                  "mean": timing.mean, "counted": timing.counted });
            (name.clone(), figures)
        })
        .collect();
    let window = made.logs.window.as_ref().map(|window| {
        json!({ "frames": window.frames, "fps": window.fps, "resident_bytes": window.resident,
                "gpu_memory_bytes": window.gpu_memory })
    });
    let mut verdicts = Map::new();
    if let Outcome::Ran(said) = &made.outcome {
        for ((limit, verdict), grounds) in trial.limits.iter().zip(said).zip(&made.grounds) {
            let broke = match verdict {
                Verdict::Breaks(broke) => {
                    broke.iter().map(|broke| json!({ "kpi": broke.kpi, "said": broke.said })).collect()
                }
                Verdict::Holds | Verdict::HostBound(_) => Vec::new(),
            };
            let mut entry = json!({ "verdict": verdict.word(), "broke": broke, "figures": grounds.figures,
                                    "unjudged": grounds.unjudged });
            if let Verdict::HostBound(said) = verdict {
                entry["host_bound"] = said.clone().into();
            }
            verdicts.insert(limit.bound.clone(), entry);
        }
    }
    let others = match &made.stamp {
        Some(file) => stamp::share(&stamp::read(&folder.join(file))?).ok().map(Value::from),
        None => None,
    };
    Ok(json!({
        "value": made.value, "run": made.run, "exit": made.exit, "outcome": outcome_word(&made.outcome),
        "verdicts": verdicts, "timings": timings, "window": window, "window_line": made.logs.window_line,
        "join_us": made.logs.join_us, "load": made.logs.load,
        "stamp": made.stamp.as_ref().map(|file| file.display().to_string()),
        "folder": made.folder.display().to_string(), "others_percent": others,
        "resident_peak_bytes": made.resident_peak, "memory_cap_bytes": made.memory_cap,
    }))
}

/// Each limit's outcome: its state, the highest rung that held and the lowest that did not, what broke
/// there, and the spread of its judged figures over the held rung's runs.
fn limits(trial: &Trial, walk: &Walk, made: &[Made]) -> Value {
    let mut limits = Vec::new();
    for (place, (limit, found)) in trial.limits.iter().zip(&walk.found).enumerate() {
        let value = found.held.map(|rung| trial.rungs[rung]);
        let next = found.broke.map(|rung| trial.rungs[rung]);
        let mut bound_by: Vec<&str> = made
            .iter()
            .filter(|made| Some(made.value) == next)
            .filter_map(|made| match &made.outcome {
                Outcome::Ran(verdicts) => match &verdicts[place] {
                    Verdict::Breaks(broke) => Some(broke.iter().map(|broke| broke.kpi.as_str()).collect::<Vec<_>>()),
                    _ => None,
                },
                _ => None,
            })
            .flatten()
            .collect();
        bound_by.sort_unstable();
        bound_by.dedup();
        let mut spread = Map::new();
        if let Judged::Budgets(kpis) = &limit.judged {
            for kpi in kpis {
                let figures = made
                    .iter()
                    .filter(|made| Some(made.value) == value)
                    .filter_map(|made| made.grounds.get(place)?.figures.get(kpi).copied());
                let (low, high) =
                    figures.fold((u64::MAX, 0), |(low, high), figure| (low.min(figure), high.max(figure)));
                if low <= high {
                    spread.insert(kpi.clone(), json!([low, high]));
                }
            }
        }
        // A trial's last rung is the engine's cap on its load (MAX_SLOTS for the view, MAX_PLAYERS for
        // the players), so a limit that holds there is the engine's, not the machine's.
        let engine_cap = found.state == State::HoldsAtCap;
        limits.push(json!({ "bound": limit.bound, "state": found.state.word(), "value": value, "next": next,
                            "bound_by": bound_by, "spread": spread, "engine_cap": engine_cap }));
    }
    json!({ "limits": limits })
}

pub fn json(folder: &Path, plan: &Plan, trial: &Trial, walk: &Walk, made: &[Made]) -> Result<Value, Exit> {
    let judged: Vec<&str> = trial
        .limits
        .iter()
        .filter_map(|limit| match &limit.judged {
            Judged::Budgets(kpis) => Some(kpis.iter().map(String::as_str)),
            Judged::Scenario => None,
        })
        .flatten()
        .collect();
    let budgets: Vec<Value> = plan
        .budgets
        .iter()
        .filter(|budget| judged.contains(&budget.kpi.as_str()))
        .map(|budget| {
            let mut entry = json!({ "kpi": budget.kpi, "ref": budget.cites });
            entry[budget.unit.key()] = budget.limit.into();
            entry
        })
        .collect();
    Ok(json!({
        "schema": 1, "trial": trial.kind.name(), "unit": trial.kind.unit(),
        "machine": machine(folder, made)?,
        "memory_cap_percent": plan.memory_cap_percent,
        "budgets": budgets,
        "rungs": made.iter().map(|made| rung(folder, trial, made)).collect::<Result<Vec<_>, _>>()?,
        "limit": limits(trial, walk, made),
    }))
}

/// A value as a cell: text as it is, nothing as a dash.
fn cell(value: &Value) -> String {
    match value {
        Value::Null => "-".into(),
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// Microseconds as milliseconds, to a tenth.
fn ms(us: u64) -> String {
    let tenths = (us + 50) / 100;
    format!("{}.{}", tenths / 10, tenths % 10)
}

/// A timing's percentile as its bucket's bounds, in milliseconds.
fn millis(rung: &Value, timing: &str, percentile: &str) -> String {
    let bounds = &rung["timings"][timing][percentile];
    match (bounds[0].as_u64(), bounds[1].as_u64()) {
        (Some(low), Some(high)) => format!("{}..{}", ms(low), ms(high)),
        _ => "-".into(),
    }
}

fn mebibytes(value: &Value) -> String {
    value.as_u64().map_or_else(|| "-".into(), |bytes| (bytes >> 20).to_string())
}

/// report.md: one row a rung run, then each limit, then the machine.
pub fn markdown(report: &Value) -> String {
    let mut text = format!("# Trial {}\n\n", cell(&report["trial"]));
    text.push_str(
        "| value | run | outcome | verdicts | fps | frame p50/p95/p99 ms | gpu p50/p95/p99 ms | resident MiB | gpu MiB | \
         join ms | others % |\n|---|---|---|---|---|---|---|---|---|---|---|\n",
    );
    for rung in report["rungs"].as_array().into_iter().flatten() {
        let verdicts: Vec<String> = rung["verdicts"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(bound, verdict)| {
                let broke: Vec<String> =
                    verdict["broke"].as_array().into_iter().flatten().map(|broke| cell(&broke["kpi"])).collect();
                let broke = if broke.is_empty() { String::new() } else { format!(" ({})", broke.join(", ")) };
                format!("{bound} {}{broke}", cell(&verdict["verdict"]))
            })
            .collect();
        let three = |timing: &str| ["p50", "p95", "p99"].map(|percentile| millis(rung, timing, percentile)).join(" / ");
        writeln!(
            text,
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            cell(&rung["value"]),
            cell(&rung["run"]),
            cell(&rung["outcome"]),
            if verdicts.is_empty() { "-".into() } else { verdicts.join("; ") },
            cell(&rung["window"]["fps"]),
            three("frame"),
            three("gpu"),
            mebibytes(&rung["window"]["resident_bytes"]),
            mebibytes(&rung["window"]["gpu_memory_bytes"]),
            rung["join_us"].as_u64().map_or_else(|| "-".into(), ms),
            rung["others_percent"].as_f64().map_or_else(|| "-".into(), |share| format!("{share:.1}")),
        )
        .expect("a String takes any text");
    }
    text.push('\n');
    for limit in report["limit"]["limits"].as_array().into_iter().flatten() {
        let bound_by: Vec<String> = limit["bound_by"].as_array().into_iter().flatten().map(cell).collect();
        writeln!(
            text,
            "- limit {}: {}, holds at {} {unit}, not at {}{}{}",
            cell(&limit["bound"]),
            cell(&limit["state"]),
            cell(&limit["value"]),
            cell(&limit["next"]),
            if bound_by.is_empty() { String::new() } else { format!(", bound by {}", bound_by.join(", ")) },
            if limit["engine_cap"] == true {
                "; the trial's last rung, the engine's cap, not this machine's limit"
            } else {
                ""
            },
            unit = cell(&report["unit"]),
        )
        .expect("a String takes any text");
    }
    let machine = &report["machine"];
    writeln!(
        text,
        "\nMachine: {}, {}, {}; governor {}; power {}; {}; reference {}",
        cell(&machine["host"]),
        cell(&machine["cpu-model"]),
        cell(&machine["gpu"]),
        cell(&machine["governor"]),
        cell(&machine["power"]),
        cell(&machine["display"]),
        cell(&machine["reference"]),
    )
    .expect("a String takes any text");
    text
}

/// The trial's verdict as its exit says it: void or failed when a run ended it so, else it ran.
pub fn ended(walk: &Walk) -> Option<State> {
    walk.found.iter().map(|found| found.state).find(|state| matches!(state, State::Void | State::Failed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trial::logs::{Logs, tests::client_log};
    use crate::trial::plan::Kind;
    use crate::trial::walk::Found;
    use std::path::PathBuf;

    #[test]
    fn the_report_names_each_limit_what_bound_it_and_its_spread_and_renders_a_row_a_run() {
        let plan = Plan::parse(
            r#"{"schema": 1, "memory_cap_percent": 80,
                "budgets": [{"kpi": "gpu.p99", "limit_us": 14000, "ref": "D-CBCY4M2MH23FPM7A"},
                            {"kpi": "draw.p99", "limit_us": 3000, "ref": "D-CBCY4M2MH23FPM7A"}],
                "trials": {"view": {"rungs": [32, 64], "limits": {"frame": ["gpu.p99"]}}}}"#,
        )
        .unwrap();
        let trial = plan.trial(Kind::View).unwrap();
        let made = |value, run, high: u64| {
            let logs = Logs::read(&client_log(high, 300 << 20, "unknown"));
            let (verdict, grounds) = crate::trial::logs::judge(&trial.limits[0], &plan, &logs);
            Made {
                value,
                run,
                folder: PathBuf::from(format!("rungs/{value}-{run}")),
                exit: Some(0),
                outcome: Outcome::Ran(vec![verdict]),
                logs,
                stamp: None,
                grounds: vec![grounds],
                resident_peak: 1,
                memory_cap: 2,
            }
        };
        let made = [made(32, 1, 12_000), made(32, 2, 13_000), made(64, 1, 15_000)];
        let walk =
            Walk { runs: Vec::new(), found: vec![Found { state: State::Unsettled, held: Some(0), broke: Some(1) }] };
        let report = json(Path::new("/nonexistent"), &plan, trial, &walk, &made).unwrap();
        assert_eq!(report["budgets"], json!([{ "kpi": "gpu.p99", "limit_us": 14000, "ref": "D-CBCY4M2MH23FPM7A" }]));
        let limit = &report["limit"]["limits"][0];
        assert_eq!(limit["state"], "unsettled");
        assert_eq!((limit["value"].clone(), limit["next"].clone()), (json!(32), json!(64)));
        assert_eq!(limit["bound_by"], json!(["gpu.p99"]));
        assert_eq!(limit["spread"]["gpu.p99"], json!([12000, 13000]));
        assert_eq!(report["rungs"][2]["verdicts"]["frame"]["broke"][0]["kpi"], "gpu.p99");
        assert_eq!(report["machine"], Value::Null, "no stamp, no machine");
        let markdown = markdown(&report);
        assert_eq!(markdown.lines().filter(|line| line.starts_with("| 32 ") || line.starts_with("| 64 ")).count(), 3);
        assert!(
            markdown.contains("- limit frame: unsettled, holds at 32 m, not at 64, bound by gpu.p99"),
            "{markdown}"
        );
    }
}
