//! The measured scenarios (D-XZPKTZAKR3B25SHE): a run of scripts/scenarios.sh on the reference machine,
//! its parts each under a stamp of its own, judged against the budgets trials.json gives each part
//! (`judge`), then kept in the results store, one entry a run, and compared there with the runs before
//! it on the same machine (store.rs).
//!
//! A run is judged only once it is valid: void comes first (D-V5L3RY3OGNJDL3DT), and a part's stamp
//! that does not verify voids the run. A valid run over any budget fails at once, whatever any
//! comparison would allow. A figure no budget holds is recorded and compared, never judged.

mod store;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::io::Write;
use std::path::Path;

use serde_json::{Value, json};

use crate::trial::logs::{Figure, Kpi, Logs, said};
use crate::trial::plan::{Budget, Part, Plan, Unit, names};
use crate::{Done, Exit, number, stamp, verdict};

pub use mork_harness::figures::{Figures, Measured, world_figures};
pub use store::{Kind, compare, due, headroom, pin, record};

/// The files `judge` writes in the run's folder, which the store keeps with the run.
const REPORT_JSON: &str = "report.json";
const REPORT_MD: &str = "report.md";

/// What a run of the scenarios runs: `scenarios` every part, drawn, and `scenario-world` the world
/// alone, undrawn (bundle-run.sh).
pub fn parts(run: &str) -> Result<&'static [Part], Exit> {
    match run {
        "scenarios" => Ok(&Part::ALL),
        "scenario-world" => Ok(&[Part::World]),
        _ => Err(Exit::fail(format!("scenarios: no run '{run}'; the runs are scenarios and scenario-world"))),
    }
}

/// The unit of a span a run times once.
pub const ONCE: &str = "s";

/// The figure sokol's making of the window and graphics context is reported as, in a part that judges
/// the first frame (the owner, 2026-12-11: a figure of its own, in no budget). The GPU's wake is in it
/// when the client starts cold, as the owner ruled it falls inside sokol's span.
const SOKOL_SPAN: &str = "sokol-span";

/// The units a count is given in, which a budget held in counts judges.
const COUNTS: [&str; 3] = ["ticks", "loads", "frames"];

/// The figure's value in a budget's unit; `None` when it is not given in one that converts, which is
/// a broken instrument, never a figure within its budget.
pub fn in_unit(figure: &Measured, unit: Unit) -> Option<f64> {
    match (unit, figure.unit.as_str()) {
        (Unit::Micros, "us") | (Unit::Bytes, "bytes") | (Unit::Kbit, "kbit/s") => Some(figure.value),
        (Unit::Micros, ONCE) => Some(figure.value * 1e6),
        (Unit::Count, unit) if COUNTS.contains(&unit) => Some(figure.value),
        _ => None,
    }
}

/// The first phase the world scenario counted ticks over, by its `<phase>.ticks` figure, that gives none of the
/// figures of a budget held in each phase.
fn phase_without<'a>(budget: &Budget, figures: &'a Figures) -> Option<&'a str> {
    let gives = |phase: &str| budget.figures.iter().any(|held| figures.contains_key(&format!("{phase}.{held}")));
    let mut phases = figures.keys().filter_map(|name| name.strip_suffix(".ticks"));
    phases.find(|phase| budget.each_phase && !gives(phase))
}

fn unit_word(unit: Unit) -> &'static str {
    match unit {
        Unit::Micros => "us",
        Unit::Bytes => "bytes",
        Unit::Kbit => "kbit/s",
        Unit::Count => "count",
    }
}

/// A budget broken: the figure over it, and by what.
#[derive(Clone, Debug, PartialEq)]
pub struct Breach {
    pub kpi: String,
    pub figure: String,
    pub said: String,
}

/// What one budget judged in a run: the figures it held, in its unit.
#[derive(Clone, Debug, PartialEq)]
pub struct Held {
    pub kpi: String,
    pub figures: BTreeMap<String, f64>,
}

/// A run's judgement: its figures, each budget's grounds, the breaches, and the KPIs a part said it
/// does not know (`gpu memory unknown`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Judged {
    pub figures: Figures,
    pub held: Vec<Held>,
    pub breaches: Vec<Breach>,
    pub unjudged: Vec<String>,
}

impl Judged {
    fn hold(&mut self, budget: &Budget, figure: &str, value: f64) {
        if !self.held.iter().any(|held| held.kpi == budget.kpi) {
            self.held.push(Held { kpi: budget.kpi.clone(), figures: BTreeMap::new() });
        }
        let held = self.held.iter_mut().find(|held| held.kpi == budget.kpi).expect("pushed if it was not there");
        held.figures.insert(figure.to_owned(), value);
        // A limit is a whole number in its unit; a figure past it by any amount breaks it.
        #[allow(clippy::cast_precision_loss)]
        let limit = budget.limit as f64;
        if value > limit {
            self.breaches.push(Breach {
                kpi: budget.kpi.clone(),
                figure: figure.to_owned(),
                said: format!(
                    "{} {} over its {}",
                    number(value),
                    unit_word(budget.unit),
                    said(budget.limit, budget.unit)
                ),
            });
        }
    }

    /// The world scenario judged: every budget its part names, on each figure the budget holds, of
    /// which there must be one, and one in each phase for a budget held in each. A figure that one of
    /// them names in full is that budget's alone, whatever holds the end of its name, so that one
    /// phase can have a limit of its own.
    fn world(&mut self, plan: &Plan, figures: &Figures) -> Result<(), String> {
        let in_full = |budget: &Budget, figure: &String| budget.figures.contains(figure);
        let own: Vec<&Budget> = plan.scenario(Part::World).iter().filter_map(|kpi| plan.budget_of(kpi)).collect();
        for kpi in plan.scenario(Part::World) {
            let budget = plan.budget_of(kpi).expect("trials.json names only KPIs with budgets (plan.rs)");
            // A figure named in full is not another's, that of a phase whose name ends with this one's; but in a
            // budget held in each phase the listed name is the end of each phase's, whoever names that in full.
            let stands_for = |held: &String, name: &String| {
                names(held, name)
                    && (budget.each_phase || name == held || !own.iter().any(|other| in_full(other, name)))
            };
            if let Some(missing) = budget.figures.iter().find(|held| !figures.keys().any(|name| stands_for(held, name)))
            {
                return Err(format!("the world scenario gives no {missing}, which {kpi} holds"));
            }
            if let Some(phase) = phase_without(budget, figures) {
                return Err(format!("the world scenario's phase {phase} gives none of {kpi}'s figures"));
            }
            let its = |name: &String| {
                budget.holds(name) && (in_full(budget, name) || !own.iter().any(|other| in_full(other, name)))
            };
            for (name, figure) in figures.iter().filter(|(name, _)| its(name)) {
                let value = in_unit(figure, budget.unit)
                    .ok_or_else(|| format!("the figure {name} is in {}, which {kpi} is not judged in", figure.unit))?;
                self.hold(budget, name, value);
            }
        }
        self.figures.extend(figures.clone());
        Ok(())
    }

    /// A drawn part judged on its client's log: every budget its part names, by the client's own KPI,
    /// with every timing's p99 kept as a figure for the comparison, and, where a budget of the part is
    /// a span the client times once, the client's marks too, except those that are already a budget's
    /// figure, so that the span it holds shows which of its phases moved, and where it judges the first
    /// frame, sokol's span that the first frame leaves out (`Logs::sokol_span`). A part with no such
    /// budget keeps none: its launch marks swing by seconds with whether it met the GPU asleep, which no
    /// budget counts.
    fn drawn(&mut self, plan: &Plan, part: Part, logs: &Logs) -> Result<(), String> {
        let name = part.name();
        for (timing, figures) in &logs.timings {
            #[allow(clippy::cast_precision_loss)]
            let measured = Measured { value: figures.p99[1] as f64, unit: "us".into() };
            self.figures.insert(format!("{name}.{timing}.p99"), measured);
        }
        let reads: Vec<&Kpi> = plan.scenario(part).iter().filter_map(|kpi| Some(&plan.budget_of(kpi)?.read)).collect();
        let spans = reads.iter().any(|kpi| kpi.once());
        let figured: Vec<&str> = reads.iter().filter_map(|kpi| kpi.mark()).collect();
        for (mark, span) in logs.marks.iter().filter(|(mark, _)| spans && !figured.contains(&mark.as_str())) {
            if let Some(micros) = span {
                #[allow(clippy::cast_precision_loss)]
                let measured = Measured { value: *micros as f64 / 1e6, unit: ONCE.into() };
                self.figures.insert(format!("{name}.{mark}"), measured);
            }
        }
        if reads.iter().any(|kpi| matches!(kpi, Kpi::FirstFrame))
            && let Some(micros) = logs.sokol_span()
        {
            #[allow(clippy::cast_precision_loss)]
            let measured = Measured { value: micros as f64 / 1e6, unit: ONCE.into() };
            self.figures.insert(format!("{name}.{SOKOL_SPAN}"), measured);
        }
        for kpi in plan.scenario(part) {
            let budget = plan.budget_of(kpi).expect("trials.json names only KPIs with budgets (plan.rs)");
            let figure = format!("{name}.{kpi}");
            match budget.read.figure(logs).0 {
                Figure::Missing => return Err(format!("{name}'s logs give no {kpi}")),
                Figure::Unknown => self.unjudged.push(figure),
                Figure::Is(value) => {
                    #[allow(clippy::cast_precision_loss)]
                    let value = value as f64;
                    let measured = if budget.read.once() {
                        Measured { value: value / 1e6, unit: ONCE.into() }
                    } else {
                        Measured { value, unit: unit_word(budget.unit).into() }
                    };
                    self.figures.insert(figure.clone(), measured);
                    self.hold(budget, &figure, value);
                }
            }
        }
        Ok(())
    }
}

/// Judges the run's parts, whose logs are in `folder`: the figures each gives, against the budgets
/// trials.json names for it.
pub fn judged(plan: &Plan, parts: &[Part], read: impl Fn(Part) -> Result<String, String>) -> Result<Judged, String> {
    if plan.scenarios.is_empty() {
        return Err("trials.json names no budgets for the scenarios".into());
    }
    let mut judged = Judged::default();
    for &part in parts {
        let log = read(part)?;
        if part.drawn() {
            judged.drawn(plan, part, &Logs::read(&log)?)?;
        } else {
            judged.world(plan, &world_figures(&log)?)?;
        }
    }
    Ok(judged)
}

/// The parts of a stamp a run is recorded by.
const KEPT_PARTS: [&str; 7] = ["commit", "name", "host", "governor", "gpu", "render-path", "ground"];

/// Judges the run of `run` whose logs are in `folder`, from the checkout or bundle at `root`: each
/// part's stamp must verify first, else the run is void. Writes report.json and report.md there, says
/// the report, and fails when a figure broke its budget.
pub fn judge(root: &Path, folder: &Path, run: &str, out: &mut dyn Write) -> Done {
    let parts = parts(run)?;
    let mut stamps = serde_json::Map::new();
    for part in parts {
        let file = folder.join(format!("{}.stamp", part.name()));
        if let Err(exit) = stamp::verify(&file) {
            let why = exit.said.unwrap_or_default();
            return Err(verdict::void(out, run, &format!("{}'s stamp does not hold: {why}", part.name())));
        }
        let text = stamp::read(&file)?;
        let kept: serde_json::Map<String, Value> = stamp::parts(&text)
            .into_iter()
            .filter(|(name, _)| KEPT_PARTS.contains(name))
            .map(|(name, value)| (name.to_owned(), value.into()))
            .collect();
        stamps.insert(part.name().to_owned(), kept.into());
    }
    let plan = Plan::load(root)?;
    let read = |part: Part| {
        let file = folder.join(part.log());
        fs::read_to_string(&file).map_err(|error| format!("{} cannot be read: {error}", file.display()))
    };
    let judged = judged(&plan, parts, read).map_err(|why| Exit::fail(format!("scenarios: {run}: {why}")))?;
    let report = report(&plan, run, &stamps.into(), &judged);
    let json = serde_json::to_string_pretty(&report).map_err(|error| Exit::fail(format!("scenarios: {error}")))?;
    fs::write(folder.join(REPORT_JSON), json + "\n")?;
    let markdown = markdown(&report);
    fs::write(folder.join(REPORT_MD), &markdown)?;
    write!(out, "{markdown}")?;
    if judged.breaches.is_empty() {
        Ok(())
    } else {
        Err(Exit::fail(format!("scenarios: {run} is over its budgets, so it failed")))
    }
}

/// The verdict a judged run is recorded with.
pub const PASSED: &str = "passed";
pub const FAILED: &str = "failed";

/// The report of a judged run.
fn report(plan: &Plan, run: &str, stamps: &Value, judged: &Judged) -> Value {
    let figures: serde_json::Map<String, Value> = judged
        .figures
        .iter()
        .map(|(name, figure)| (name.clone(), json!({ "value": figure.value, "unit": figure.unit })))
        .collect();
    let held: Vec<Value> = judged
        .held
        .iter()
        .map(|held| {
            let budget = plan.budget_of(&held.kpi).expect("judged only by budgets there are");
            let mut entry = json!({ "kpi": held.kpi, "ref": budget.cites, "figures": held.figures });
            entry[budget.unit.key()] = budget.limit.into();
            entry
        })
        .collect();
    let breaches: Vec<Value> = judged
        .breaches
        .iter()
        .map(|breach| json!({ "kpi": breach.kpi, "figure": breach.figure, "said": breach.said }))
        .collect();
    json!({
        "schema": 1,
        "run": run,
        "verdict": if judged.breaches.is_empty() { PASSED } else { FAILED },
        "stamps": stamps,
        "budgets": held,
        "breaches": breaches,
        "unjudged": judged.unjudged,
        "figures": figures,
    })
}

/// The limit a report's budget gives, with its unit.
pub fn limit_of(budget: &Value) -> Option<(u64, Unit)> {
    Unit::ALL.into_iter().find_map(|unit| Some((budget[unit.key()].as_u64()?, unit)))
}

/// How much of its budget the worst figure a budget held took, in percent; `None` for a limit of 0.
#[allow(clippy::cast_precision_loss)]
pub fn share_taken(budget: &Value) -> Option<f64> {
    let (limit, _) = limit_of(budget)?;
    let worst = budget["figures"].as_object()?.values().filter_map(Value::as_f64).fold(0.0, f64::max);
    (limit > 0).then(|| worst * 100.0 / limit as f64)
}

/// The report as report.md says it: the verdict, what broke, and each budget's worst figure.
pub fn markdown(report: &Value) -> String {
    let mut text =
        format!("# {}: {}\n\n", report["run"].as_str().unwrap_or("?"), report["verdict"].as_str().unwrap_or("?"));
    if let Some(stamps) = report["stamps"].as_object() {
        for (part, stamp) in stamps {
            let get = |name: &str| stamp[name].as_str().unwrap_or("?").to_owned();
            writeln!(
                text,
                "- {part}: {} at {} ({}), governor {}",
                get("host"),
                get("commit"),
                get("name"),
                get("governor")
            )
            .expect("a String takes any text");
        }
        text.push('\n');
    }
    for breach in report["breaches"].as_array().into_iter().flatten() {
        let get = |name: &str| breach[name].as_str().unwrap_or("?").to_owned();
        writeln!(text, "- **breaks** {}: {} {}", get("kpi"), get("figure"), get("said"))
            .expect("a String takes any text");
    }
    text.push_str("\n| budget | limit | worst figure | taken | ref |\n|---|---|---|---|---|\n");
    for budget in report["budgets"].as_array().into_iter().flatten() {
        let (limit, unit) = limit_of(budget).unwrap_or((0, Unit::Count));
        let worst = budget["figures"]
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(name, value)| Some((name, value.as_f64()?)))
            .max_by(|a, b| a.1.total_cmp(&b.1));
        let worst = worst.map_or_else(|| "-".into(), |(name, value)| format!("{name} {}", number(value)));
        let taken = share_taken(budget).map_or_else(|| "-".into(), |share| format!("{share:.0} %"));
        writeln!(
            text,
            "| {} | {} | {worst} | {taken} | {} |",
            budget["kpi"].as_str().unwrap_or("?"),
            said(limit, unit),
            budget["ref"].as_str().unwrap_or("?")
        )
        .expect("a String takes any text");
    }
    let unjudged: Vec<&str> = report["unjudged"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    if !unjudged.is_empty() {
        writeln!(text, "\nNot judged, as the run does not know them: {}", unjudged.join(", "))
            .expect("a String takes any text");
    }
    text
}

#[cfg(test)]
pub mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::trial::logs::tests::{LAUNCH, REFERENCE_LAUNCH, client_log, reference_launch_woken_late};

    const PLAN: &str = r#"{"schema": 1, "memory_cap_percent": 80, "trials": {},
                "budgets": [{"kpi": "gpu.p99", "limit_us": 14000, "ref": "D"},
                            {"kpi": "gpu-memory", "limit_bytes": 1000, "ref": "D"},
                            {"kpi": "join", "limit_us": 5000000, "ref": "D", "figures": ["viewer.join_to_playable"]},
                            {"kpi": "first-frame", "limit_us": 500000, "ref": "D"},
                            {"kpi": "world.tick", "limit_us": 8000, "ref": "D", "figures": ["tick.cpu.p99", "tick.cpu.p95"],
                             "each_phase": true},
                            {"kpi": "world.missed_ticks", "limit_count": 0, "ref": "D", "figures": ["missed_ticks"],
                             "each_phase": true},
                            {"kpi": "world.steady", "limit_kbit": 256, "ref": "D", "figures": ["walk.steady"]}],
                "scenarios": {"world": ["world.tick", "world.missed_ticks", "world.steady", "join"],
                              "frame-unsynced": ["gpu.p99", "gpu-memory", "join", "first-frame"],
                              "frame-players": ["gpu.p99"],
                              "frame-eyes": ["gpu.p99"], "ui-screen": ["gpu.p99"],
                              "crowd-d256-near": ["gpu.p99"], "crowd-d256-night-near": ["gpu.p99"],
                              "crowd-d256-night-near-lit": ["gpu.p99"], "crowd-d256-told-near": ["gpu.p99"],
                              "crowd-d256-told-night-near-lit": ["gpu.p99"],
                              "horde-d256-night-lit": ["gpu.p99"]}}"#;

    pub fn plan() -> Plan {
        Plan::parse(PLAN).unwrap()
    }

    fn checkout() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    /// A world log as world.sh writes one: libtest's lines around the scenario's.
    pub fn world_log(tick_p99: u64, missed: u64, steady: u64) -> String {
        format!(
            "running 1 test\ntest scenario::world ...\nfigure walk.ticks 1000 ticks\n\
             figure walk.tick.cpu.p99 {tick_p99} us\nfigure walk.tick.wall.p99 9000 us\nfigure walk.missed_ticks {missed} ticks\n\
             figure desk.tick.cpu.p95 900 us\nfigure desk.missed_ticks 0 ticks\nfigure walk.steady {steady} kbit/s\n\
             figure viewer.join_to_playable 2.5 s\nfigure phase.walk.seconds 34.2 s\nok\n"
        )
    }

    fn judged_logs(world: &str, frame: &str) -> Result<Judged, String> {
        let (world, frame) = (world.to_owned(), frame.to_owned());
        judged(&plan(), &Part::ALL[..2], |part| Ok(if part == Part::World { world.clone() } else { frame.clone() }))
    }

    #[test]
    fn a_figure_line_reads_as_its_name_value_and_unit() {
        let figures = world_figures(&world_log(500, 0, 80)).unwrap();
        assert_eq!(figures["walk.steady"], Measured { value: 80.0, unit: "kbit/s".into() });
        assert_eq!(figures["viewer.join_to_playable"], Measured { value: 2.5, unit: "s".into() });
        assert_eq!(figures.len(), 9);
        assert!(world_figures("figure walk.steady 80\n").is_err(), "no unit");
        assert!(world_figures("figure walk.steady many kbit/s\n").is_err(), "no number");
        assert!(world_figures("figure a 1 s\nfigure a 2 s\n").is_err(), "twice");
        for value in ["NaN", "inf", "-1"] {
            assert!(world_figures(&format!("figure a {value} s\n")).is_err(), "{value}");
        }
    }

    #[test]
    fn a_scenario_whose_checks_failed_or_whose_phase_gives_no_figure_breaks_the_instrument() {
        let frame = client_log(12_500, 300, "200 bytes");
        let failed = world_log(500, 0, 80) + "check failed: walk: the walkers went 3.1 m on average\n";
        let said = judged_logs(&failed, &frame).unwrap_err();
        assert!(said.contains("checks failed: walk: the walkers went 3.1 m"), "{said}");
        let desk = world_log(500, 0, 80) + "figure desk.ticks 40 ticks\n";
        let said = judged_logs(&desk.replace("figure desk.missed_ticks 0 ticks\n", ""), &frame).unwrap_err();
        assert!(said.contains("phase desk gives none of world.missed_ticks's figures"), "{said}");
        assert!(judged_logs(&desk, &frame).is_ok(), "the desk's p95 holds its tick");
        let roof = world_log(500, 0, 80) + "figure roof.clean.ticks 220 ticks\nfigure roof.clean.tick.cpu.p95 900 us\n";
        let said = judged_logs(&roof, &frame).unwrap_err();
        assert!(
            said.contains("phase roof.clean gives none of world.missed_ticks's figures"),
            "a phase named in two parts: {said}"
        );
        let roof = roof + "figure roof.clean.missed_ticks 0 ticks\n";
        let held = judged_logs(&roof, &frame).unwrap().held;
        let tick = held.iter().find(|held| held.kpi == "world.tick").unwrap();
        assert!(tick.figures.contains_key("roof.clean.tick.cpu.p95"), "{tick:?}");
        let in_pages = world_log(500, 0, 80).replace("walk.missed_ticks 0 ticks", "walk.missed_ticks 0 pages");
        assert!(judged_logs(&in_pages, &frame).unwrap_err().contains("not judged in"), "no count but listed units");
        let pred_phase = world_log(500, 0, 80)
            + "figure predict_build.ticks 150 ticks\nfigure predict_build.tick.cpu.p95 900 us\n\
               figure predict_build.missed_ticks 0 ticks\n";
        let no_pred = pred_phase.clone() + "figure predict_build.judged_landed 0 builds\n";
        assert!(
            judged_logs(&no_pred, &frame).unwrap_err().contains("predict_build timed window had no predicted build"),
            "zero predicted builds in predict_build window must be rejected"
        );
        assert!(
            judged_logs(&pred_phase, &frame).unwrap_err().contains("predict_build timed window had no predicted build"),
            "omitted predict_build.judged_landed must be rejected"
        );
        let some_pred = pred_phase + "figure predict_build.judged_landed 12 builds\n";
        assert!(judged_logs(&some_pred, &frame).is_ok(), "positive predicted builds pass");
    }

    #[test]
    fn a_figure_a_budget_names_in_full_is_held_by_that_budget_alone() {
        let mut plan = plan();
        let mut own = plan.budget_of("world.tick").unwrap().clone();
        (own.kpi, own.limit) = ("world.desk_tick".into(), 13_000);
        (own.figures, own.each_phase) = (vec!["desk.tick.cpu.p95".into()], false);
        plan.budgets.push(own);
        plan.scenarios.iter_mut().find(|(part, _)| *part == Part::World).unwrap().1.push("world.desk_tick".into());
        let judge = |desk: u64, walk: u64| {
            let log =
                world_log(walk, 0, 80).replace("desk.tick.cpu.p95 900 us", &format!("desk.tick.cpu.p95 {desk} us"));
            judged(&plan, &[Part::World], |_| Ok(log.clone())).unwrap()
        };
        let within = judge(12_999, 500);
        assert_eq!(within.breaches, []);
        let held = |judged: &Judged, kpi: &str| -> Vec<String> {
            judged.held.iter().find(|held| held.kpi == kpi).unwrap().figures.keys().cloned().collect()
        };
        assert_eq!(held(&within, "world.tick"), ["walk.tick.cpu.p99"]);
        assert_eq!(held(&within, "world.desk_tick"), ["desk.tick.cpu.p95"]);
        let broken =
            |desk, walk| judge(desk, walk).breaches.iter().map(|breach| breach.kpi.clone()).collect::<Vec<_>>();
        assert_eq!(broken(13_001, 500), ["world.desk_tick"]);
        assert_eq!(broken(900, 8_001), ["world.tick"], "every other phase keeps its limit");
    }

    #[test]
    fn a_figure_named_in_full_does_not_stand_for_one_its_name_ends_with() {
        let mut plan = plan();
        let steady = plan.budgets.iter_mut().find(|budget| budget.kpi == "world.steady").unwrap();
        steady.figures = vec!["edits.busiest".into(), "horde.edits.busiest".into()];
        let both = world_log(500, 0, 80) + "figure edits.busiest 90 kbit/s\nfigure horde.edits.busiest 90 kbit/s\n";
        let judge = |log: &str| judged(&plan, &[Part::World], |_| Ok(log.to_owned()));
        assert!(judge(&both).is_ok());
        for gone in ["edits.busiest", "horde.edits.busiest"] {
            let log = both.replace(&format!("figure {gone} 90 kbit/s\n"), "");
            let said = judge(&log).unwrap_err();
            assert!(said.contains(&format!("gives no {gone}, which world.steady holds")), "{said}");
        }
    }

    #[test]
    fn a_log_without_the_missed_ticks_of_any_burst_beside_the_horde_is_refused() {
        // Those bursts give no `.ticks`, so they are no phases: the budget names each of their figures.
        let checkout = Plan::load(&checkout()).unwrap();
        let mut plan = plan();
        let budget = plan.budgets.iter_mut().find(|budget| budget.kpi == "world.missed_ticks").unwrap();
        *budget = checkout.budget_of("world.missed_ticks").unwrap().clone();
        let bursts = ["edits.gathered", "edits.desk.gathered", "edits.desk.spread", "edits.spread"]
            .map(|burst| format!("figure r256.{burst}.missed_ticks 0 ticks\n"));
        let whole = world_log(500, 0, 80) + &bursts.concat();
        let judge = |log: &str| judged(&plan, &[Part::World], |_| Ok(log.to_owned()));
        assert_eq!(judge(&whole).unwrap().breaches, []);
        for gone in &bursts {
            let said = judge(&whole.replace(gone, "")).unwrap_err();
            assert!(said.contains("missed_ticks, which world.missed_ticks holds"), "{gone}: {said}");
        }
    }

    #[test]
    fn a_run_holds_within_every_budget_and_breaks_on_any_figure_over_one() {
        let frame = client_log(12_500, 300, "200 bytes");
        let judged = judged_logs(&world_log(7999, 0, 256), &frame).unwrap();
        assert_eq!(judged.breaches, []);
        let tick = judged.held.iter().find(|held| held.kpi == "world.tick").unwrap();
        assert_eq!(tick.figures.keys().collect::<Vec<_>>(), ["desk.tick.cpu.p95", "walk.tick.cpu.p99"]);
        let join = judged.held.iter().find(|held| held.kpi == "join").unwrap();
        assert_eq!(join.figures["viewer.join_to_playable"], 2_500_000.0, "seconds read in microseconds");
        assert_eq!(judged.figures["frame-unsynced.gpu.p99"].value, 12_500.0);
        assert_eq!(
            judged.figures["frame-unsynced.join"],
            Measured { value: 2.345_678, unit: ONCE.into() },
            "a join is timed once, in seconds"
        );
        assert_eq!(judged.figures["frame-unsynced.draw.p99"].value, 310.0, "every timing is a figure");
        let first_frame = judged.held.iter().find(|held| held.kpi == "first-frame").unwrap();
        assert_eq!(first_frame.figures["frame-unsynced.first-frame"], 107_543.0, "the client's own span");
        assert_eq!(
            judged.figures["frame-unsynced.launch-to-init"],
            Measured { value: 0.2105, unit: ONCE.into() },
            "a part whose budget is a span timed once keeps the client's marks, timed once"
        );
        assert_eq!(
            judged.figures["frame-unsynced.launch-to-first-frame"],
            Measured { value: 0.310_543, unit: ONCE.into() },
            "the whole span from launch, reported and not judged"
        );
        assert_eq!(
            judged.figures["frame-unsynced.sokol-span"],
            Measured { value: 0.203, unit: ONCE.into() },
            "sokol's span, a figure of its own and not judged"
        );
        assert!(!judged.figures.contains_key("frame-unsynced.connect-to-playable"), "the join's figure already");
        let players =
            super::judged(&plan(), &[Part::FramePlayers], |_| Ok(client_log(12_500, 300, "200 bytes"))).unwrap();
        assert!(
            !players.figures.keys().any(|figure| figure.contains("launch-to") || figure.contains(SOKOL_SPAN)),
            "no budget of the players' part is a span"
        );

        let slow_start = client_log(12_500, 300, "200 bytes").replace("first-frame: 310.543", "first-frame: 800.000");
        let broke = judged_logs(&world_log(500, 0, 80), &slow_start).unwrap().breaches;
        assert_eq!(
            broke,
            [Breach {
                kpi: "first-frame".into(),
                figure: "frame-unsynced.first-frame".into(),
                said: "597000 us over its 500000 us".into()
            }]
        );

        let broke = judged_logs(&world_log(8001, 1, 257), &client_log(14_001, 300, "1001 bytes")).unwrap();
        let broke: Vec<(&str, &str)> = broke.breaches.iter().map(|b| (b.kpi.as_str(), b.figure.as_str())).collect();
        assert_eq!(
            broke,
            [
                ("world.tick", "walk.tick.cpu.p99"),
                ("world.missed_ticks", "walk.missed_ticks"),
                ("world.steady", "walk.steady"),
                ("gpu.p99", "frame-unsynced.gpu.p99"),
                ("gpu-memory", "frame-unsynced.gpu-memory"),
            ],
            "one missed tick breaks its budget of none"
        );
    }

    /// A GPU that wakes for longer than the whole budget fails nothing: the reference machine's launch
    /// marks, as they were and with the wake stretched to 20 s, the whole span reported as it was.
    #[test]
    fn a_first_frame_holds_however_long_the_gpu_takes_to_wake() {
        for (launch, whole) in [(REFERENCE_LAUNCH, 4.298_736), (&reference_launch_woken_late(), 20.298_736)] {
            let frame = client_log(12_500, 300, "200 bytes").replace(LAUNCH, launch);
            let judged = judged_logs(&world_log(500, 0, 80), &frame).unwrap();
            assert_eq!(judged.breaches, [], "{launch}");
            let first_frame = judged.held.iter().find(|held| held.kpi == "first-frame").unwrap();
            assert_eq!(first_frame.figures["frame-unsynced.first-frame"], 98_785.0, "{launch}");
            assert_eq!(
                judged.figures["frame-unsynced.launch-to-first-frame"],
                Measured { value: whole, unit: ONCE.into() },
                "the whole span from launch, reported"
            );
        }
    }

    #[test]
    fn a_figure_a_budget_holds_that_the_run_does_not_give_breaks_the_instrument() {
        let frame = client_log(12_500, 300, "unknown");
        let no_steady = world_log(500, 0, 80).replace("figure walk.steady 80 kbit/s\n", "");
        assert!(judged_logs(&no_steady, &frame).unwrap_err().contains("walk.steady"));
        let in_ms = world_log(500, 0, 80).replace("80 kbit/s", "80 ms");
        assert!(judged_logs(&in_ms, &frame).unwrap_err().contains("not judged in"));
        let no_gpu = frame.lines().filter(|line| !line.starts_with("timing gpu ")).collect::<Vec<_>>().join("\n");
        assert!(judged_logs(&world_log(500, 0, 80), &no_gpu).unwrap_err().contains("give no gpu.p99"));
        let unknown = judged_logs(&world_log(500, 0, 80), &frame).unwrap();
        assert_eq!(unknown.unjudged, ["frame-unsynced.gpu-memory"], "a figure the run says it does not know");
    }

    /// The string literals of the call whose arguments `rest` begins with.
    fn literals(rest: &str) -> Vec<String> {
        let (mut depth, mut found) = (1, Vec::new());
        let mut chars = rest.chars();
        while let Some(c) = chars.next() {
            match c {
                '(' => depth += 1,
                ')' => depth -= 1,
                '"' => found.push(chars.by_ref().take_while(|&c| c != '"').collect()),
                _ => {}
            }
            if depth == 0 {
                break;
            }
        }
        found
    }

    /// The figures a source of the world scenario reports, by name and unit as they are written there: a part that is
    /// put in, `{name}`, stands as itself, so that the figures of one phase keep one name.
    fn written_figures(source: &str) -> Vec<(String, String)> {
        let calls = source.match_indices("report(").filter(|(at, _)| {
            // Not another function, a method, `account::report` or a declaration.
            let before = &source[..*at];
            !before.ends_with(|c: char| c.is_alphanumeric() || "_.:".contains(c)) && !before.ends_with("fn ")
        });
        calls
            .map(|(at, call)| {
                let rest = source[at + call.len()..].trim_start();
                let text = rest.chars().take(60).collect::<String>();
                assert!(rest.starts_with('"') || rest.starts_with("&format!(\""), "a name not written out: {text}");
                let mut literals = literals(rest);
                let unit = literals.pop().expect("a unit");
                assert!(!literals.is_empty(), "a unit not written out: {text}");
                (literals.swap_remove(0), unit)
            })
            .collect()
    }

    fn sources(folder: &Path, into: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                sources(&path, into);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                into.push(path);
            }
        }
    }

    /// Every figure the world scenario reports is one `judge` takes, read from its source, as a run that ends in a
    /// name `judge` refuses is half an hour lost.
    #[test]
    fn the_world_scenario_reports_only_figures_the_judge_takes() {
        let tests = checkout().join("server/tests");
        let mut files = vec![tests.join("world.rs")];
        sources(&tests.join("support"), &mut files);
        let reported: Vec<(String, String)> =
            files.iter().flat_map(|file| written_figures(&fs::read_to_string(file).unwrap())).collect();
        assert!(reported.iter().any(|(name, _)| name == "{name}.ticks"), "the phases' own figures are read");
        let figures: Figures =
            reported.iter().map(|(name, unit)| (name.clone(), Measured { value: 0.0, unit: unit.clone() })).collect();
        let plan = Plan::load(&checkout()).unwrap();
        for kpi in plan.scenario(Part::World) {
            let budget = plan.budget_of(kpi).unwrap();
            let without = phase_without(budget, &figures);
            assert_eq!(without, None, "a figure of this name and .ticks is a phase, and has none of {kpi}'s figures");
            for (name, unit) in reported.iter().filter(|(name, _)| budget.holds(name)) {
                let figure = Measured { value: 0.0, unit: unit.clone() };
                assert!(in_unit(&figure, budget.unit).is_some(), "{name} is in {unit}, which {kpi} is not judged in");
            }
        }
    }

    #[test]
    fn a_judged_run_s_report_says_which_ground_it_ran_on() {
        let work = crate::stamp::tests::work("scenarios-ground");
        let plan = crate::trial::plan::file(&work);
        fs::create_dir_all(plan.parent().unwrap()).unwrap();
        fs::write(plan, PLAN).unwrap();
        fs::write(work.join("world.log"), world_log(500, 0, 80)).unwrap();
        fs::write(work.join("world.stamp"), crate::stamp::tests::good() + "ground facets\n").unwrap();
        judge(&work, &work, "scenario-world", &mut Vec::new()).unwrap();
        let report: Value = serde_json::from_str(&fs::read_to_string(work.join(REPORT_JSON)).unwrap()).unwrap();
        assert_eq!(report["stamps"]["world"]["ground"], "facets", "{report}");
    }

    #[test]
    fn a_run_is_judged_only_when_every_part_s_stamp_holds() {
        let work = crate::stamp::tests::work("scenarios-judge");
        fs::write(work.join("world.log"), world_log(500, 0, 80)).unwrap();
        let mut out = Vec::new();
        let exit = judge(Path::new("."), &work, "scenario-world", &mut out).unwrap_err();
        assert_eq!(exit.status, verdict::VOID);
        assert!(String::from_utf8(out).unwrap().contains("world's stamp does not hold"));
        assert!(!work.join(REPORT_JSON).exists());
    }

    #[test]
    fn the_report_says_each_budget_s_worst_figure_and_what_it_took() {
        let judged = judged_logs(&world_log(4000, 0, 300), &client_log(7000, 300, "200 bytes")).unwrap();
        let report = report(&plan(), "scenarios", &json!({}), &judged);
        assert_eq!(report["verdict"], FAILED);
        let markdown = markdown(&report);
        assert!(markdown.contains("| world.tick | 8000 us | walk.tick.cpu.p99 4000 | 50 % | D |"), "{markdown}");
        assert!(
            markdown.contains("- **breaks** world.steady: walk.steady 300 kbit/s over its 256 kbit/s"),
            "{markdown}"
        );
        assert!(markdown.contains("| world.missed_ticks | 0 | walk.missed_ticks 0 | - | D |"), "{markdown}");
    }
}
