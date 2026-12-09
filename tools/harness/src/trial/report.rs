//! A trial's one report (the limits slice's DESIGN.md, The report): report.json, the machine-readable
//! one, and report.md, the table rendered from it, both in the trial's folder beside its rung runs; and
//! several machines' reports of one trial side by side (`compare`).

use std::fmt::Write;
use std::path::Path;

use serde_json::{Map, Value, json};

use crate::trial::logs::{Kpi, Queue, Scenario, Timing, Verdict};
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
    let scenario = made.logs.scenario.map(|scenario| {
        scenario
            .figures()
            .iter()
            .map(|(name, figure, _)| ((*name).to_owned(), Value::from(*figure)))
            .collect::<Map<_, _>>()
    });
    let queue = made
        .logs
        .queue
        .map(|queue| json!({ "refused": queue.refused, "most_out": queue.most_out, "capacity": queue.capacity }));
    let others = match &made.stamp {
        Some(file) => stamp::share(&stamp::read(&folder.join(file))?).ok().map(Value::from),
        None => None,
    };
    Ok(json!({
        "value": made.value, "run": made.run, "exit": made.exit, "outcome": outcome_word(&made.outcome),
        "failure": made.failure, "verdicts": verdicts, "timings": timings, "window": window,
        "window_line": made.logs.window_line, "join_us": made.logs.join_us,
        "tick": made.logs.tick.as_ref().map(summary), "own_share_us": own_share(trial.kind, made),
        "load": made.logs.load, "scenario": scenario, "queue": queue,
        "stamp": made.stamp.as_ref().map(|file| file.display().to_string()),
        "folder": made.folder.display().to_string(), "others_percent": others,
        "resident_peak_bytes": made.resident_peak, "memory_cap_bytes": made.memory_cap,
        "polls": { "count": made.polls.count, "elapsed_us": made.polls.elapsed_us, "longest_us": made.polls.longest_us,
                   "cpu_us": made.polls.cpu_us },
    }))
}

/// The spread of each judged figure, named with whether it is a p99, over a rung's ran runs, and for a
/// p99 whether it is noisy.
fn spread(kpis: &[(String, bool)], place: usize, value: Option<u32>, made: &[Made]) -> Value {
    let mut spread = Map::new();
    for (kpi, p99) in kpis {
        let figures = made
            .iter()
            .filter(|made| Some(made.value) == value)
            .filter_map(|made| made.grounds.get(place)?.figures.get(kpi).copied());
        let (low, high) = figures.fold((u64::MAX, 0), |(low, high), figure| (low.min(figure), high.max(figure)));
        if low <= high {
            let noisy = p99.then(|| (high - low) * 100 > low * NOISY_PERCENT);
            spread.insert(kpi.clone(), json!({ "range": [low, high], "noisy": noisy }));
        }
    }
    spread.into()
}

/// The client's queue pressure at a rung, over its counted runs: the most any refused and had out, or
/// null where none said, which is unknown, not absent (core/src/workers.rs).
fn pressure_at(value: Option<u32>, made: &[Made]) -> Value {
    let queues: Vec<Queue> = made
        .iter()
        .filter(|made| Some(made.value) == value && matches!(made.outcome, Outcome::Ran(_) | Outcome::CappedJoin))
        .filter_map(|made| made.logs.queue)
        .collect();
    if queues.is_empty() {
        return Value::Null;
    }
    let most = |figure: fn(&Queue) -> u64| queues.iter().map(figure).max();
    json!({ "refused": most(|queue| queue.refused), "most_out": most(|queue| queue.most_out) })
}

/// The queue's pressure at a limit's two rungs, with its capacity: a fact apart from the voids, which
/// qualifies a limit and neither voids it nor calls it the machine's. None for the players, whose run
/// has no client.
fn pressure(trial: &Trial, value: Option<u32>, next: Option<u32>, made: &[Made]) -> Value {
    if trial.kind == Kind::Players {
        return Value::Null;
    }
    let capacity = made.iter().find_map(|made| made.logs.queue).map(|queue| queue.capacity);
    json!({ "capacity": capacity, "held": pressure_at(value, made), "next": pressure_at(next, made) })
}

/// Each limit's outcome: its state, the highest rung that held and the lowest that did not, what broke
/// there, the spread of its judged figures over each of the two rungs' runs, and the queue's pressure
/// there.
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
        let kpis: Vec<(String, bool)> = match &limit.judged {
            Judged::Budgets(kpis) => kpis
                .iter()
                .map(|kpi| (kpi.clone(), plan.budget_of(kpi).is_some_and(|budget| budget.read.is_p99())))
                .collect(),
            Judged::Scenario => {
                Scenario::default().figures().iter().map(|(name, _, p99)| ((*name).to_owned(), *p99)).collect()
            }
        };
        let spread = json!({ "held": spread(&kpis, place, value, made), "next": spread(&kpis, place, next, made) });
        // A trial's last rung is its trial cap, the most of its load it asks for: a limit that holds
        // there is not the machine's, and establishes no engine capacity above it.
        let trial_cap = found.state == State::HoldsAtCap;
        limits.push(json!({ "bound": limit.bound, "state": found.state.word(), "value": value, "next": next,
                            "bound_by": bound_by, "spread": spread, "trial_cap": trial_cap,
                            "pressure": pressure(trial, value, next, made) }));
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

/// A budget as report.md says it: its limit, its reference, and whether its figure's application to
/// the reference machine is deferred.
fn budget_said(budget: &Value) -> String {
    let deferred = match budget["deferred_by"].as_str() {
        Some(by) => format!(
            "; {}'s historical figure, its application to the reference machine deferred ({by})",
            cell(&budget["ref"])
        ),
        None => String::new(),
    };
    format!("{} at most {} ({}){deferred}", cell(&budget["kpi"]), limit_said(budget), cell(&budget["ref"]))
}

/// Whether a KPI reads the GPU's timer, which a compositor makes a lower bound (L-HIBYQSNT77ESV437).
fn reads_gpu(kpi: &str) -> bool {
    kpi.starts_with("gpu.") || kpi == "actors.gpu-share"
}

/// What qualifies a limit as its report gives it: the deferred budgets that bound it, a GPU bound on a
/// composited display, the queue's pressure at its two rungs, and its trial cap.
fn qualified(report: &Value, limit: &Value) -> Vec<String> {
    let mut said = Vec::new();
    let bound_by: Vec<&str> = limit["bound_by"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    for kpi in &bound_by {
        let budget = report["budgets"].as_array().into_iter().flatten().find(|budget| budget["kpi"] == *kpi);
        if let Some(by) = budget.and_then(|budget| budget["deferred_by"].as_str()) {
            said.push(format!("{kpi}'s budget deferred ({by})"));
        }
    }
    if report["machine"]["composited"] == true && bound_by.iter().any(|kpi| reads_gpu(kpi)) {
        said.push("GPU-bound on a composited display: a lower bound".into());
    }
    let pressure = &limit["pressure"];
    if pressure.is_object() {
        for (side, at) in [("held", &limit["value"]), ("next", &limit["next"])] {
            match pressure[side]["refused"].as_u64() {
                _ if at.is_null() => {}
                Some(0) => {}
                Some(refused) => said.push(format!(
                    "pressure seen: the queue refused {refused} at {} (capacity {})",
                    cell(at),
                    cell(&pressure["capacity"])
                )),
                None => said.push(format!("queue pressure unknown at {}", cell(at))),
            }
        }
    }
    if limit["trial_cap"] == true {
        said.push("the trial cap, its last rung: not this machine's limit, and no engine capacity above it".into());
    }
    said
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
         own share p99 ms | tick p99 ms | resident MiB | GPU MiB | join ms | others % | steady kbit/s | queue refused \
         |\n|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|\n",
    );
    for rung in report["rungs"].as_array().into_iter().flatten() {
        writeln!(
            text,
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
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
            cell(&rung["scenario"]["steady"]),
            cell(&rung["queue"]["refused"]),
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
        let qualified = qualified(report, limit).iter().fold(String::new(), |text, said| text + "; " + said);
        writeln!(
            text,
            "- limit {}: {}, holds at {} {unit}, not at {}{}{}{}{qualified}",
            cell(&limit["bound"]),
            cell(&limit["state"]),
            cell(&limit["value"]),
            cell(&limit["next"]),
            if bound_by.is_empty() { String::new() } else { format!(", bound by {}", bound_by.join(", ")) },
            spread("held", &limit["value"]),
            spread("next", &limit["next"]),
            unit = cell(&report["unit"]),
        )
        .expect("a String takes any text");
    }
    text.push_str("\nBudgets judged:\n");
    for budget in report["budgets"].as_array().into_iter().flatten() {
        writeln!(text, "- {}", budget_said(budget)).expect("a String takes any text");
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

/// A figure compare sets side by side, one a rung's ran runs: its column's head, where a rung's JSON
/// gives it, how it is said, and whether it reads the GPU's timer.
struct Column {
    head: &'static str,
    figure: fn(&Value) -> Option<u64>,
    said: fn(u64) -> String,
    gpu: bool,
}

/// The figures that bear on each trial's limits: the frame's, the GPU's and memory for the actors and
/// the view, with the view's join and the queue's pressure; the scenario's own for the players.
fn columns(trial: &str) -> Vec<Column> {
    fn p99(rung: &Value, timing: &str) -> Option<u64> {
        rung["timings"][timing]["p99"][1].as_u64()
    }
    let mib = |bytes: u64| (bytes >> 20).to_string();
    let count = |figure: u64| figure.to_string();
    let frame = Column { head: "frame p99 ms", figure: |rung| p99(rung, "frame-interval"), said: ms, gpu: false };
    let cpu = Column { head: "main CPU p99 ms", figure: |rung| p99(rung, "frame"), said: ms, gpu: false };
    let gpu = Column { head: "GPU p99 ms", figure: |rung| p99(rung, "gpu"), said: ms, gpu: true };
    let resident = Column {
        head: "resident MiB",
        figure: |rung| rung["window"]["resident_bytes"].as_u64(),
        said: mib,
        gpu: false,
    };
    let join = Column { head: "join ms", figure: |rung| rung["join_us"].as_u64(), said: ms, gpu: false };
    let refused =
        Column { head: "queue refused", figure: |rung| rung["queue"]["refused"].as_u64(), said: count, gpu: false };
    match trial {
        "players" => vec![
            Column { head: "tick p99 ms", figure: |rung| rung["scenario"]["tick.p99"].as_u64(), said: ms, gpu: false },
            Column {
                head: "steady kbit/s",
                figure: |rung| rung["scenario"]["steady"].as_u64(),
                said: count,
                gpu: false,
            },
            Column {
                head: "missed ticks",
                figure: |rung| rung["scenario"]["missed_ticks"].as_u64(),
                said: count,
                gpu: false,
            },
            join,
        ],
        "actors" => vec![
            frame,
            cpu,
            gpu,
            Column { head: "own share p99 ms", figure: |rung| rung["own_share_us"].as_u64(), said: ms, gpu: true },
            resident,
            refused,
        ],
        _ => vec![frame, cpu, gpu, join, resident, refused],
    }
}

/// Several machines' reports of one trial side by side, one column group a machine: each limit with
/// what qualifies it, then each rung's figures that bear on the trial over its ran runs, then the
/// budgets where the machines' differ. A machine whose render path is composited has its GPU columns
/// marked not comparable (L-HIBYQSNT77ESV437). Refused for reports of different trials.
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
    let (head, rule) = group(&["state", "holds at", "not at", "bound by", "qualified"]);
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
            let qualified = qualified(report, &limit);
            let qualified = if qualified.is_empty() { "-".into() } else { qualified.join("; ") };
            write!(
                text,
                " {} | {} | {} | {bound_by} | {qualified} |",
                cell(&limit["state"]),
                cell(&limit["value"]),
                cell(&limit["next"])
            )
            .expect("a String takes any text");
        }
        text.push('\n');
    }
    let columns = columns(trial.as_str().unwrap_or_default());
    let heads: Vec<&str> = std::iter::once("outcomes").chain(columns.iter().map(|column| column.head)).collect();
    let (head, rule) = group(&heads);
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
            let outcomes: Vec<String> = runs.iter().map(|rung| outcome_cell(rung)).collect();
            write!(text, " {} |", if outcomes.is_empty() { "-".into() } else { outcomes.join(", ") })
                .expect("a String takes any text");
            for column in &columns {
                let figures: Vec<u64> = runs
                    .iter()
                    .filter(|rung| rung["outcome"] == "ran")
                    .filter_map(|rung| (column.figure)(rung))
                    .collect();
                let said = match (figures.iter().min(), figures.iter().max()) {
                    _ if column.gpu && report["machine"]["composited"] == true => "not comparable".into(),
                    (Some(&low), Some(&high)) if low == high => (column.said)(low),
                    (Some(&low), Some(&high)) => format!("{}..{}", (column.said)(low), (column.said)(high)),
                    _ => "-".into(),
                };
                write!(text, " {said} |").expect("a String takes any text");
            }
        }
        text.push('\n');
    }
    text.push_str(&budgets_compared(reports));
    Ok(text)
}

/// Each machine's budgets, where they are not all the same: their limits were not judged alike.
fn budgets_compared(reports: &[Value]) -> String {
    let mut text = String::new();
    if reports.iter().any(|report| report["budgets"] != reports[0]["budgets"]) {
        text.push_str("\nThe machines' budgets differ, so their limits are not judged alike:\n");
        for (at, report) in reports.iter().enumerate() {
            let budgets: Vec<String> = report["budgets"].as_array().into_iter().flatten().map(budget_said).collect();
            writeln!(text, "- machine {}: {}", at + 1, budgets.join("; ")).expect("a String takes any text");
        }
    }
    text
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
    use crate::trial::logs::{
        Logs,
        tests::{client_log, players_line},
    };
    use crate::trial::walk::Found;
    use std::path::PathBuf;

    fn plan() -> Plan {
        Plan::parse(
            r#"{"schema": 1, "memory_cap_percent": 80,
                "budgets": [{"kpi": "gpu.p99", "limit_us": 14000, "ref": "D-CBCY4M2MH23FPM7A", "deferred_by": "D-I3IQ65MTM54VNXKW"},
                            {"kpi": "system.max", "limit_us": 3000, "ref": "D-CBCY4M2MH23FPM7A", "systems": ["draw"]},
                            {"kpi": "ui.p99", "limit_us": 3000, "ref": "D-CBCY4M2MH23FPM7A"}],
                "trials": {"view": {"rungs": [32, 64], "limits": {"frame": ["gpu.p99", "system.max"]}},
                           "players": {"rungs": [8, 12], "limits": {"server": "scenario"}}}}"#,
        )
        .unwrap()
    }

    fn made(plan: &Plan, value: u32, run: u32, gpu_high: u64, draw_max: u64) -> Made {
        // The queue refused at the higher rung only.
        let refused = if value > 32 { 5 } else { 0 };
        let log = client_log(gpu_high, 300 << 20, "unknown").replace("max 2900", &format!("max {draw_max}"));
        let log = format!(
            "{log}timing gpu-terrain [gpu timer]: p50 1..2 p95 3..4 p99 5000..5100 max 6000 mean 1 us, 9 counted\n\
             tick busy [thread cpu]: p50 34..34 p95 688..695 p99 1024..1039 max 1222 mean 104 us, 910 counted\n\
             queue: {refused} refused, at most 16384 out of 16384\n"
        );
        ran(plan, Kind::View, value, run, &log)
    }

    /// A rung run of `kind` whose log is `log`, judged as the trial judges it.
    fn ran(plan: &Plan, kind: Kind, value: u32, run: u32, log: &str) -> Made {
        let trial = plan.trial(kind).unwrap();
        let logs = Logs::read(log).unwrap();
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
            polls: crate::trial::rung::Polls { count: 4, elapsed_us: 20_000, longest_us: 6000, cpu_us: 9000 },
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

    /// A report of the players trial over 8 and 12 seated: 12 breaks on the tick, by the scenario's
    /// own verdict.
    pub fn players_report(host: &str, tick_at_12: u64) -> Value {
        let plan = plan();
        let trial = plan.trial(Kind::Players).unwrap();
        let log = |tick: u64, steady: u64, verdict: &str| {
            format!("{}\ntrial: {verdict}\n", players_line(tick, steady, 0, "1.25s"))
        };
        let made = [
            ran(&plan, Kind::Players, 8, 1, &log(3000, 700, "holds")),
            ran(&plan, Kind::Players, 8, 2, &log(3400, 760, "holds")),
            ran(&plan, Kind::Players, 12, 1, &log(tick_at_12, 900, "breaks tick.p99 9ms over 8ms")),
        ];
        let walk =
            Walk { runs: Vec::new(), found: vec![Found { state: State::Unsettled, held: Some(0), broke: Some(1) }] };
        let mut report = json(Path::new("/nonexistent"), &plan, trial, &walk, &made, true, None).unwrap();
        report["machine"] =
            json!({ "host": host, "composited": false, "measured": true, "deploy_target": Value::Null });
        report
    }

    /// The players' evidence is the scenario's figures, spread at both rungs like any judged ones, the
    /// tick's p99 flagged as noisy; their budgets stay the scenario's, so none is judged here.
    #[test]
    fn a_players_report_spreads_the_scenarios_figures_and_compares_them() {
        let report = players_report("reference", 9000);
        assert_eq!(report["budgets"], json!([]), "the scenario judges, by its own budgets");
        let limit = &report["limit"]["limits"][0];
        assert_eq!(limit["bound_by"], json!(["tick.p99"]));
        assert_eq!(limit["spread"]["held"]["tick.p99"], json!({ "range": [3000, 3400], "noisy": true }));
        assert_eq!(limit["spread"]["held"]["steady"], json!({ "range": [700, 760], "noisy": null }));
        assert_eq!(limit["spread"]["next"]["tick.p99"], json!({ "range": [9000, 9000], "noisy": false }));
        assert_eq!(limit["pressure"], Value::Null, "no client, no queue");
        assert_eq!(report["rungs"][2]["join_us"], json!(1_250_000));
        let markdown = markdown(&report);
        assert!(
            markdown
                .contains("at 8: load_overruns 2..2, missed_ticks 0..0, steady 700..760, tick.p99 3000..3400, noisy"),
            "{markdown}"
        );
        let compared = compare(&[report, players_report("owner", 11_000)]).unwrap();
        assert!(
            compared.contains(
                "| players | 1: outcomes | 1: tick p99 ms | 1: steady kbit/s | 1: missed ticks | 1: join ms |"
            ),
            "{compared}"
        );
        let row = compared.lines().find(|line| line.starts_with("| 12 |")).unwrap();
        assert_eq!(row, "| 12 | ran | 9.0 | 900 | 0 | 1250.0 | ran | 11.0 | 900 | 0 | 1250.0 |");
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
        assert_eq!(
            limit["pressure"],
            json!({ "capacity": 16384, "held": { "refused": 0, "most_out": 16384 }, "next": { "refused": 5, "most_out": 16384 } })
        );
        assert_eq!(report["rungs"][2]["queue"], json!({ "refused": 5, "most_out": 16384, "capacity": 16384 }));
        assert_eq!(
            report["rungs"][2]["polls"],
            json!({ "count": 4, "elapsed_us": 20000, "longest_us": 6000, "cpu_us": 9000 })
        );
        assert_eq!(report["feel"], Value::Null);
        let markdown = markdown(&report);
        assert_eq!(markdown.lines().filter(|line| line.starts_with("| 32 ") || line.starts_with("| 64 ")).count(), 3);
        assert!(
            markdown.contains(
                "- limit frame: unsettled, holds at 32 m, not at 64, bound by gpu.p99; at 32: gpu.p99 12000..13500, noisy, \
                 system.max 2000..2500; at 64: gpu.p99 15000..15000, system.max 2000..2000; gpu.p99's budget deferred \
                 (D-I3IQ65MTM54VNXKW); pressure seen: the queue refused 5 at 64 (capacity 16384)\n"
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
        let deferred = "gpu.p99's budget deferred (D-I3IQ65MTM54VNXKW)";
        let pressure = "pressure seen: the queue refused 5 at 64 (capacity 16384)";
        assert!(
            compared.contains(&format!(
                "| frame | unsettled | 32 | 64 | gpu.p99 | {deferred}; {pressure} | unsettled | 32 | 64 | gpu.p99 | \
                 {deferred}; GPU-bound on a composited display: a lower bound; {pressure} |"
            )),
            "{compared}"
        );
        let row = compared.lines().find(|line| line.starts_with("| 32 |")).unwrap();
        assert_eq!(
            row,
            "| 32 | ran, ran | 15.5 | 5.2 | 12.0..13.5 | 2345.7 | 300 | 0 | ran, ran | 15.5 | 5.2 | not comparable | 2345.7 \
             | 300 | 0 |"
        );
        assert!(!compared.contains("budgets differ"), "{compared}");
        let mut stricter = report(false, 15_000);
        stricter["budgets"][0]["limit_us"] = 10_000.into();
        let compared = compare(&[report(false, 15_000), stricter]).unwrap();
        assert!(
            compared.contains(
                "budgets differ, so their limits are not judged alike:\n- machine 1: gpu.p99 at most 14.0 ms"
            ),
            "{compared}"
        );
        assert!(compared.contains("- machine 2: gpu.p99 at most 10.0 ms"), "{compared}");
        let mut players = report(false, 15_000);
        players["trial"] = "players".into();
        assert!(compare(&[report(false, 15_000), players]).is_err(), "two trials");
        assert!(compare(&[]).is_err());
    }
}
