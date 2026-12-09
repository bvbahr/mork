//! A trial's one report (the limits slice's DESIGN.md, The report): report.json, the machine-readable
//! one, and report.md, the table rendered from it, both in the trial's folder beside its rung runs; and
//! several machines' reports of one trial side by side (`compare`).

use std::fmt::Write;
use std::path::Path;

use serde_json::{Map, Value, json};

use crate::trial::logs::{Kpi, Timing, Verdict};
use crate::trial::plan::{Judged, Kind, Plan, Trial};
use crate::trial::rung::Made;
use crate::trial::walk::{Outcome, State, Walk};
use crate::{Exit, lock, stamp, verdict};

/// The environment deploy sets for a run on its target (scripts/deploy.sh): the ssh destination it
/// deployed to, which is the reference machine (AGENTS.md, Drive).
pub const DEPLOY_TARGET: &str = "MORK_DEPLOY_TARGET";

/// A p99's spread over a rung's runs is noisy past this share of its least, in percent.
const NOISY_PERCENT: u64 = 10;

pub fn outcome_word(outcome: &Outcome) -> &'static str {
    match outcome {
        Outcome::Ran(_) => "ran",
        Outcome::Void => "void",
        Outcome::Failed => "failed",
        Outcome::CappedMemory => "capped-memory",
        Outcome::CappedJoin => "capped-join",
    }
}

/// The machine the trial ran on: its first stamp, part by part; whether its runs were measured (held
/// the measurement lock exclusively, lock.rs `measured`); whether it is the reference machine, which
/// only deploy says, by naming its target; and how its frames reached a screen, composited or not.
fn machine(folder: &Path, made: &[Made], measured: bool, deploy_target: Option<&str>) -> Result<Value, Exit> {
    let Some(file) = made.iter().find_map(|made| made.stamp.as_ref()) else { return Ok(Value::Null) };
    let text = stamp::read(&folder.join(file))?;
    let mut machine: Map<String, Value> =
        stamp::parts(&text).into_iter().map(|(part, value)| (part.to_owned(), value.into())).collect();
    let display = machine.get("render-path").cloned().unwrap_or(Value::Null);
    let composited = display.as_str().is_some_and(verdict::composited);
    machine.insert("measured".into(), measured.into());
    machine.insert("reference".into(), deploy_target.is_some().into());
    machine.insert("deploy_target".into(), deploy_target.into());
    machine.insert("display".into(), display);
    machine.insert("composited".into(), composited.into());
    Ok(machine.into())
}

fn summary(timing: &Timing) -> Value {
    json!({ "p50": timing.p50, "p95": timing.p95, "p99": timing.p99, "max": timing.max, "mean": timing.mean,
            "counted": timing.counted })
}

/// The p99 of the trial's own load on the GPU: the actors' share for actors, the terrain's for the
/// view; the players load no GPU.
fn own_share(kind: Kind, made: &Made) -> Option<u64> {
    let p99 = |name: &str| made.logs.timings.get(name).map(|timing| timing.p99[1]);
    match kind {
        Kind::Actors => Some(p99("gpu-actors")? + p99("gpu-upload")?),
        Kind::View => p99("gpu-terrain"),
        Kind::Players => None,
    }
}

fn rung(folder: &Path, plan: &Plan, trial: &Trial, made: &Made) -> Result<Value, Exit> {
    let timings: Map<String, Value> =
        made.logs.timings.iter().map(|(name, timing)| (name.clone(), summary(timing))).collect();
    let window = made.logs.window.as_ref().map(|window| {
        json!({ "frames": window.frames, "fps": window.fps, "resident_bytes": window.resident,
                "gpu_memory_bytes": window.gpu_memory })
    });
    let mut verdicts = Map::new();
    if let Outcome::Ran(said) = &made.outcome {
        for ((limit, verdict), grounds) in trial.limits.iter().zip(said).zip(&made.grounds) {
            let broke = match verdict {
                Verdict::Breaks(broke) => broke
                    .iter()
                    .map(|broke| {
                        let deferred_by = plan.budget_of(&broke.kpi).and_then(|budget| budget.deferred_by.clone());
                        json!({ "kpi": broke.kpi, "said": broke.said, "deferred_by": deferred_by })
                    })
                    .collect(),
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
        "failure": made.failure, "verdicts": verdicts, "timings": timings, "window": window,
        "window_line": made.logs.window_line, "join_us": made.logs.join_us,
        "tick": made.logs.tick.as_ref().map(summary), "own_share_us": own_share(trial.kind, made),
        "load": made.logs.load,
        "stamp": made.stamp.as_ref().map(|file| file.display().to_string()),
        "folder": made.folder.display().to_string(), "others_percent": others,
        "resident_peak_bytes": made.resident_peak, "memory_cap_bytes": made.memory_cap,
    }))
}

/// The spread of each judged figure over a rung's ran runs, and for a p99 whether it is noisy.
fn spread(plan: &Plan, kpis: &[String], place: usize, value: Option<u32>, made: &[Made]) -> Value {
    let mut spread = Map::new();
    for kpi in kpis {
        let figures = made
            .iter()
            .filter(|made| Some(made.value) == value)
            .filter_map(|made| made.grounds.get(place)?.figures.get(kpi).copied());
        let (low, high) = figures.fold((u64::MAX, 0), |(low, high), figure| (low.min(figure), high.max(figure)));
        if low <= high {
            let p99 = plan.budget_of(kpi).is_some_and(|budget| budget.read.is_p99());
            let noisy = p99.then(|| (high - low) * 100 > low * NOISY_PERCENT);
            spread.insert(kpi.clone(), json!({ "range": [low, high], "noisy": noisy }));
        }
    }
    spread.into()
}

/// Each limit's outcome: its state, the highest rung that held and the lowest that did not, what broke
/// there, and the spread of its judged figures over each of the two rungs' runs.
fn limits(plan: &Plan, trial: &Trial, walk: &Walk, made: &[Made]) -> Value {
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
        let kpis = match &limit.judged {
            Judged::Budgets(kpis) => kpis.as_slice(),
            Judged::Scenario => &[],
        };
        let spread =
            json!({ "held": spread(plan, kpis, place, value, made), "next": spread(plan, kpis, place, next, made) });
        // A trial's last rung is the engine's cap on its load (MAX_SLOTS for the view, MAX_PLAYERS for
        // the players), so a limit that holds there is the engine's, not the machine's.
        let engine_cap = found.state == State::HoldsAtCap;
        limits.push(json!({ "bound": limit.bound, "state": found.state.word(), "value": value, "next": next,
                            "bound_by": bound_by, "spread": spread, "engine_cap": engine_cap }));
    }
    json!({ "limits": limits })
}

/// The report of a trial run: as the walk found it, on the machine it ran on, whose provenance the
/// caller gives (`run` reads it from the environment deploy and bundle-run.sh set).
pub fn json(
    folder: &Path,
    plan: &Plan,
    trial: &Trial,
    walk: &Walk,
    made: &[Made],
    measured: bool,
    deploy_target: Option<&str>,
) -> Result<Value, Exit> {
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
            let mut entry = json!({ "kpi": budget.kpi, "ref": budget.cites, "deferred_by": budget.deferred_by });
            entry[budget.unit.key()] = budget.limit.into();
            if let Kpi::Systems(systems) = &budget.read {
                entry["systems"] = systems.clone().into();
            }
            entry
        })
        .collect();
    Ok(json!({
        "schema": 1, "trial": trial.kind.name(), "unit": trial.kind.unit(),
        "machine": machine(folder, made, measured, deploy_target)?,
        "memory_cap_percent": plan.memory_cap_percent,
        "budgets": budgets,
        "rungs": made.iter().map(|made| rung(folder, plan, trial, made)).collect::<Result<Vec<_>, _>>()?,
        "limit": limits(plan, trial, walk, made),
        "feel": Value::Null,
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

fn ms_cell(us: &Value) -> String {
    us.as_u64().map_or_else(|| "-".into(), ms)
}

/// A summary's percentile as its bucket's bounds, in milliseconds.
fn bucket(summary: &Value, percentile: &str) -> String {
    let bounds = &summary[percentile];
    match (bounds[0].as_u64(), bounds[1].as_u64()) {
        (Some(low), Some(high)) => format!("{}..{}", ms(low), ms(high)),
        _ => "-".into(),
    }
}

fn three(summary: &Value) -> String {
    ["p50", "p95", "p99"].map(|percentile| bucket(summary, percentile)).join(" / ")
}

fn mebibytes(value: &Value) -> String {
    value.as_u64().map_or_else(|| "-".into(), |bytes| (bytes >> 20).to_string())
}

/// A budget's limit in the unit it is read in.
fn limit_said(budget: &Value) -> String {
    match (budget["limit_us"].as_u64(), budget["limit_bytes"].as_u64()) {
        (Some(us), _) => format!("{} ms", ms(us)),
        (_, Some(bytes)) => format!("{} MiB", bytes >> 20),
        _ => "-".into(),
    }
}

fn verdicts_cell(rung: &Value) -> String {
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
    if verdicts.is_empty() { "-".into() } else { verdicts.join("; ") }
}

fn outcome_cell(rung: &Value) -> String {
    match rung["failure"].as_str() {
        Some(why) => format!("{}: {why}", cell(&rung["outcome"])),
        None => cell(&rung["outcome"]),
    }
}

/// A spread as `kpi lo..hi`, noisy ones said so.
fn spread_said(spread: &Value) -> Vec<String> {
    spread
        .as_object()
        .into_iter()
        .flatten()
        .map(|(kpi, spread)| {
            let noisy = if spread["noisy"] == true { ", noisy" } else { "" };
            format!("{kpi} {}..{}{noisy}", cell(&spread["range"][0]), cell(&spread["range"][1]))
        })
        .collect()
}

fn machine_said(machine: &Value) -> String {
    let reference = match machine["deploy_target"].as_str() {
        Some(target) => format!("the reference machine, deployed to as {target}"),
        None => "not the reference machine".into(),
    };
    format!(
        "{}, {}, {}; governor {}; power {}; {}; {}; {}",
        cell(&machine["host"]),
        cell(&machine["cpu-model"]),
        cell(&machine["gpu"]),
        cell(&machine["governor"]),
        cell(&machine["power"]),
        cell(&machine["display"]),
        if machine["measured"] == true { "measured" } else { "not measured" },
        reference,
    )
}

/// report.md: one row a rung run, then each limit, the budgets judged, the machine and the owner's
/// feel.
pub fn markdown(report: &Value) -> String {
    let mut text = format!("# Trial {}\n\n", cell(&report["trial"]));
    text.push_str(
        "| value | run | outcome | verdicts | fps | frame p50/p95/p99 ms | main CPU p99 ms | GPU p50/p95/p99 ms | \
         own share p99 ms | tick p99 ms | resident MiB | GPU MiB | join ms | others % |\n\
         |---|---|---|---|---|---|---|---|---|---|---|---|---|---|\n",
    );
    for rung in report["rungs"].as_array().into_iter().flatten() {
        writeln!(
            text,
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            cell(&rung["value"]),
            cell(&rung["run"]),
            outcome_cell(rung),
            verdicts_cell(rung),
            cell(&rung["window"]["fps"]),
            three(&rung["timings"]["frame-interval"]),
            bucket(&rung["timings"]["frame"], "p99"),
            three(&rung["timings"]["gpu"]),
            ms_cell(&rung["own_share_us"]),
            bucket(&rung["tick"], "p99"),
            mebibytes(&rung["window"]["resident_bytes"]),
            mebibytes(&rung["window"]["gpu_memory_bytes"]),
            ms_cell(&rung["join_us"]),
            rung["others_percent"].as_f64().map_or_else(|| "-".into(), |share| format!("{share:.1}")),
        )
        .expect("a String takes any text");
    }
    text.push('\n');
    for limit in report["limit"]["limits"].as_array().into_iter().flatten() {
        let bound_by: Vec<String> = limit["bound_by"].as_array().into_iter().flatten().map(cell).collect();
        let spread = |side: &str, rung: &Value| {
            let said = spread_said(&limit["spread"][side]);
            if said.is_empty() { String::new() } else { format!("; at {}: {}", cell(rung), said.join(", ")) }
        };
        writeln!(
            text,
            "- limit {}: {}, holds at {} {unit}, not at {}{}{}{}{}",
            cell(&limit["bound"]),
            cell(&limit["state"]),
            cell(&limit["value"]),
            cell(&limit["next"]),
            if bound_by.is_empty() { String::new() } else { format!(", bound by {}", bound_by.join(", ")) },
            spread("held", &limit["value"]),
            spread("next", &limit["next"]),
            if limit["engine_cap"] == true {
                "; the trial's last rung, the engine's cap, not this machine's limit"
            } else {
                ""
            },
            unit = cell(&report["unit"]),
        )
        .expect("a String takes any text");
    }
    text.push_str("\nBudgets judged:\n");
    for budget in report["budgets"].as_array().into_iter().flatten() {
        let deferred = match budget["deferred_by"].as_str() {
            Some(by) => format!(
                "; {}'s historical figure, its application to the reference machine deferred ({by})",
                cell(&budget["ref"])
            ),
            None => String::new(),
        };
        writeln!(
            text,
            "- {} at most {} ({}){deferred}",
            cell(&budget["kpi"]),
            limit_said(budget),
            cell(&budget["ref"])
        )
        .expect("a String takes any text");
    }
    let machine = &report["machine"];
    writeln!(text, "\nMachine: {}", machine_said(machine)).expect("a String takes any text");
    if machine["composited"] == true {
        text.push_str("GPU figures and the limits they bind are a lower bound: a compositor ran on the display.\n");
    }
    writeln!(text, "\nFeel (the owner's, watched in its window): {}", cell(&report["feel"]))
        .expect("a String takes any text");
    text
}

/// The trial's verdict as its exit says it: void or failed when a run ended it so, else it ran.
pub fn ended(walk: &Walk) -> Option<State> {
    walk.found.iter().map(|found| found.state).find(|state| matches!(state, State::Void | State::Failed))
}

/// Several machines' reports of one trial side by side, one column group a machine: each limit, then
/// each rung's figures over its ran runs. A machine whose render path is composited has its GPU
/// columns marked not comparable (L-HIBYQSNT77ESV437). Refused for reports of different trials.
pub fn compare(reports: &[Value]) -> Result<String, Exit> {
    let trial = &reports.first().ok_or_else(|| Exit::fail("trial compare: give it reports"))?["trial"];
    if let Some(other) = reports.iter().find(|report| report["trial"] != *trial || report["schema"] != 1) {
        return Err(Exit::fail(format!(
            "trial compare: the reports are not all of schema 1 and trial {}; one is of trial {}",
            cell(trial),
            cell(&other["trial"])
        )));
    }
    let mut text = format!("# Trial {} compared\n\n", cell(trial));
    for (at, report) in reports.iter().enumerate() {
        writeln!(text, "- machine {}: {}", at + 1, machine_said(&report["machine"])).expect("a String takes any text");
    }
    let group = |columns: &[&str]| {
        let mut head = String::from("|");
        let mut rule = String::from("|");
        for at in 1..=reports.len() {
            for column in columns {
                write!(head, " {at}: {column} |").expect("a String takes any text");
                rule.push_str("---|");
            }
        }
        (head, rule)
    };
    let (head, rule) = group(&["state", "holds at", "not at", "bound by"]);
    writeln!(text, "\n| limit {head}\n|---{rule}").expect("a String takes any text");
    let mut bounds: Vec<String> = Vec::new();
    for report in reports {
        for limit in report["limit"]["limits"].as_array().into_iter().flatten() {
            let bound = cell(&limit["bound"]);
            if !bounds.contains(&bound) {
                bounds.push(bound);
            }
        }
    }
    for bound in &bounds {
        write!(text, "| {bound} |").expect("a String takes any text");
        for report in reports {
            let limit = report["limit"]["limits"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|limit| cell(&limit["bound"]) == *bound)
                .cloned()
                .unwrap_or(Value::Null);
            let bound_by: Vec<String> = limit["bound_by"].as_array().into_iter().flatten().map(cell).collect();
            let bound_by = if bound_by.is_empty() { "-".into() } else { bound_by.join(", ") };
            write!(
                text,
                " {} | {} | {} | {bound_by} |",
                cell(&limit["state"]),
                cell(&limit["value"]),
                cell(&limit["next"])
            )
            .expect("a String takes any text");
        }
        text.push('\n');
    }
    let (head, rule) = group(&["outcomes", "frame p99 ms", "main CPU p99 ms", "GPU p99 ms", "resident MiB"]);
    writeln!(text, "\n| {} {head}\n|---{rule}", cell(&reports[0]["unit"])).expect("a String takes any text");
    let mut values: Vec<u64> = reports
        .iter()
        .flat_map(|report| report["rungs"].as_array().into_iter().flatten().filter_map(|rung| rung["value"].as_u64()))
        .collect();
    values.sort_unstable();
    values.dedup();
    for value in values {
        write!(text, "| {value} |").expect("a String takes any text");
        for report in reports {
            let runs: Vec<&Value> = report["rungs"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|rung| rung["value"].as_u64() == Some(value))
                .collect();
            let ran: Vec<&&Value> = runs.iter().filter(|rung| rung["outcome"] == "ran").collect();
            let range = |figure: &dyn Fn(&Value) -> Option<u64>, said: &dyn Fn(u64) -> String| {
                let figures: Vec<u64> = ran.iter().filter_map(|rung| figure(rung)).collect();
                match (figures.iter().min(), figures.iter().max()) {
                    (Some(&low), Some(&high)) if low == high => said(low),
                    (Some(&low), Some(&high)) => format!("{}..{}", said(low), said(high)),
                    _ => "-".into(),
                }
            };
            let p99 = |timing: &'static str| move |rung: &Value| rung["timings"][timing]["p99"][1].as_u64();
            let outcomes: Vec<String> = runs.iter().map(|rung| outcome_cell(rung)).collect();
            let gpu =
                if report["machine"]["composited"] == true { "not comparable".into() } else { range(&p99("gpu"), &ms) };
            write!(
                text,
                " {} | {} | {} | {gpu} | {} |",
                if outcomes.is_empty() { "-".into() } else { outcomes.join(", ") },
                range(&p99("frame-interval"), &ms),
                range(&p99("frame"), &ms),
                range(&|rung: &Value| rung["window"]["resident_bytes"].as_u64(), &|bytes| (bytes >> 20).to_string()),
            )
            .expect("a String takes any text");
        }
        text.push('\n');
    }
    Ok(text)
}

/// The provenance of the machine a trial runs on, from the run's environment: whether it holds the
/// measurement lock exclusively, and the target deploy names, which only a deploy to the reference
/// machine sets. `json` takes them as given, so its tests give them.
pub fn provenance() -> (bool, Option<String>) {
    let measured = lock::measured(&std::env::var("MORK_MEASURE_LOCK").unwrap_or_default());
    let target = std::env::var(DEPLOY_TARGET).ok().filter(|target| !target.is_empty());
    (measured, target)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::trial::logs::{Logs, tests::client_log};
    use crate::trial::walk::Found;
    use std::path::PathBuf;

    fn plan() -> Plan {
        Plan::parse(
            r#"{"schema": 1, "memory_cap_percent": 80,
                "budgets": [{"kpi": "gpu.p99", "limit_us": 14000, "ref": "D-CBCY4M2MH23FPM7A", "deferred_by": "D-I3IQ65MTM54VNXKW"},
                            {"kpi": "system.max", "limit_us": 3000, "ref": "D-CBCY4M2MH23FPM7A", "systems": ["draw"]},
                            {"kpi": "ui.p99", "limit_us": 3000, "ref": "D-CBCY4M2MH23FPM7A"}],
                "trials": {"view": {"rungs": [32, 64], "limits": {"frame": ["gpu.p99", "system.max"]}}}}"#,
        )
        .unwrap()
    }

    fn made(plan: &Plan, value: u32, run: u32, gpu_high: u64, draw_max: u64) -> Made {
        let trial = plan.trial(Kind::View).unwrap();
        let log = client_log(gpu_high, 300 << 20, "unknown").replace("max 2900", &format!("max {draw_max}"));
        let log = format!(
            "{log}timing gpu-terrain [gpu timer]: p50 1..2 p95 3..4 p99 5000..5100 max 6000 mean 1 us, 9 counted\n\
             tick busy [thread cpu]: p50 34..34 p95 688..695 p99 1024..1039 max 1222 mean 104 us, 910 counted\n"
        );
        let logs = Logs::read(&log).unwrap();
        let (verdict, grounds) = crate::trial::logs::judge(&trial.limits[0], plan, &logs).unwrap();
        Made {
            value,
            run,
            folder: PathBuf::from(format!("rungs/{value}-{run}")),
            exit: Some(0),
            outcome: Outcome::Ran(vec![verdict]),
            failure: None,
            logs,
            stamp: None,
            grounds: vec![grounds],
            resident_peak: 1,
            memory_cap: 2,
        }
    }

    /// A report of the view trial over 32 and 64 m, as a machine that is or is not composited gives it.
    pub fn report(composited: bool, gpu_at_64: u64) -> Value {
        let plan = plan();
        let trial = plan.trial(Kind::View).unwrap();
        let made =
            [made(&plan, 32, 1, 12_000, 2000), made(&plan, 32, 2, 13_500, 2500), made(&plan, 64, 1, gpu_at_64, 2000)];
        let walk =
            Walk { runs: Vec::new(), found: vec![Found { state: State::Unsettled, held: Some(0), broke: Some(1) }] };
        let mut report = json(Path::new("/nonexistent"), &plan, trial, &walk, &made, true, None).unwrap();
        let render_path = if composited { "x11, compositor on" } else { "x11, compositor off" };
        report["machine"] = json!({ "host": if composited { "owner" } else { "reference" }, "display": render_path,
                                    "composited": composited, "measured": true, "deploy_target": Value::Null });
        report
    }

    #[test]
    fn the_report_names_each_limit_what_bound_it_and_both_spreads_and_renders_a_row_a_run() {
        let report = report(false, 15_000);
        assert_eq!(
            report["budgets"],
            json!([{ "kpi": "gpu.p99", "limit_us": 14000, "ref": "D-CBCY4M2MH23FPM7A", "deferred_by": "D-I3IQ65MTM54VNXKW" },
                   { "kpi": "system.max", "limit_us": 3000, "ref": "D-CBCY4M2MH23FPM7A", "deferred_by": null,
                     "systems": ["draw"] }])
        );
        let limit = &report["limit"]["limits"][0];
        assert_eq!(limit["state"], "unsettled");
        assert_eq!((limit["value"].clone(), limit["next"].clone()), (json!(32), json!(64)));
        assert_eq!(limit["bound_by"], json!(["gpu.p99"]));
        assert_eq!(
            limit["spread"]["held"]["gpu.p99"],
            json!({ "range": [12000, 13500], "noisy": true }),
            "12.5 % apart"
        );
        assert_eq!(limit["spread"]["held"]["system.max"], json!({ "range": [2000, 2500], "noisy": null }), "not a p99");
        assert_eq!(limit["spread"]["next"]["gpu.p99"], json!({ "range": [15000, 15000], "noisy": false }));
        let broke = &report["rungs"][2]["verdicts"]["frame"]["broke"][0];
        assert_eq!(
            (broke["kpi"].clone(), broke["deferred_by"].clone()),
            (json!("gpu.p99"), json!("D-I3IQ65MTM54VNXKW"))
        );
        assert_eq!(report["feel"], Value::Null);
        let markdown = markdown(&report);
        assert_eq!(markdown.lines().filter(|line| line.starts_with("| 32 ") || line.starts_with("| 64 ")).count(), 3);
        assert!(
            markdown.contains(
                "- limit frame: unsettled, holds at 32 m, not at 64, bound by gpu.p99; at 32: gpu.p99 12000..13500, noisy, \
                 system.max 2000..2500; at 64: gpu.p99 15000..15000, system.max 2000..2000"
            ),
            "{markdown}"
        );
        assert!(
            markdown.contains(
                "- gpu.p99 at most 14.0 ms (D-CBCY4M2MH23FPM7A); D-CBCY4M2MH23FPM7A's historical figure, its application to \
                 the reference machine deferred (D-I3IQ65MTM54VNXKW)"
            ),
            "{markdown}"
        );
        assert!(markdown.contains("- system.max at most 3.0 ms (D-CBCY4M2MH23FPM7A)\n"), "{markdown}");
        assert!(markdown.contains("\nFeel (the owner's, watched in its window): -\n"), "{markdown}");
        assert!(markdown.contains("measured; not the reference machine"), "{markdown}");
    }

    /// The frame columns are the wall clock's frame interval, the main CPU the frame's thread CPU; the
    /// own share is the terrain's for the view; the tick the server's.
    #[test]
    fn a_row_gives_the_wall_and_cpu_frame_apart_the_own_share_and_the_tick() {
        let report = report(false, 15_000);
        let row = markdown(&report).lines().find(|line| line.starts_with("| 64 ")).unwrap().to_owned();
        let cells: Vec<&str> = row.split(" | ").collect();
        assert_eq!(cells[5], "13.0..13.5 / 14.0..14.5 / 15.0..15.5", "frame-interval, wall");
        assert_eq!(cells[6], "5.0..5.2", "frame, thread CPU");
        assert_eq!(cells[7], "9.0..9.5 / 11.0..11.5 / 12.0..15.0");
        assert_eq!(cells[8], "5.1", "gpu-terrain p99");
        assert_eq!(cells[9], "1.0..1.0", "the tick's p99, rounded to a tenth");
        assert_eq!(report["rungs"][2]["tick"]["p99"], json!([1024, 1039]));
    }

    #[test]
    fn a_composited_machine_is_said_a_lower_bound_and_compared_not_comparable() {
        let owner = report(true, 15_000);
        assert!(markdown(&owner).contains("a lower bound"));
        let compared = compare(&[report(false, 15_000), owner]).unwrap();
        assert!(compared.contains("- machine 1: reference, "), "{compared}");
        assert!(
            compared.contains("| frame | unsettled | 32 | 64 | gpu.p99 | unsettled | 32 | 64 | gpu.p99 |"),
            "{compared}"
        );
        let row = compared.lines().find(|line| line.starts_with("| 32 |")).unwrap();
        assert_eq!(
            row,
            "| 32 | ran, ran | 15.5 | 5.2 | 12.0..13.5 | 300 | ran, ran | 15.5 | 5.2 | not comparable | 300 |"
        );
        let mut players = report(false, 15_000);
        players["trial"] = "players".into();
        assert!(compare(&[report(false, 15_000), players]).is_err(), "two trials");
        assert!(compare(&[]).is_err());
    }
}
