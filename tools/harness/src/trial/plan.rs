//! What a trial is made of, read from tools/harness/trials.json, the one home of the budgets, each
//! trial's rungs and the memory cap (the limits slice's DESIGN.md, One home per number), and which
//! budgets judge each part of the measured scenarios (scenarios/); what a trial runs and how a rung is
//! read is code (`Kind`), as is what the scenarios run (`Part`). A bundle ships the file where a
//! checkout has it (bundle.sh), so the harness finds it under `MORK_ROOT` either way.

use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::Exit;
use crate::trial::logs::Kpi;

/// Where trials.json is, under the folder the scripts run from.
pub fn file(root: &Path) -> PathBuf {
    root.join("tools/harness/trials.json")
}

/// A trial, by the dimension it steps: what each rung runs and how its figures are read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Skinned actors drawn: the crowd run (`harness run crowd`) at the rung's count.
    Actors,
    /// The view distance held, meshed and drawn: the unsynced frame run (`harness run frame-unsynced`) on the
    /// rung's content set, `trial-view-<m>`.
    View,
    /// Players seated and replicated: the world scenario `players_limit` (world.sh) with the rung's
    /// count, which judges itself.
    Players,
}

impl Kind {
    pub const ALL: [Self; 3] = [Self::Actors, Self::View, Self::Players];

    pub fn name(self) -> &'static str {
        match self {
            Self::Actors => "actors",
            Self::View => "view",
            Self::Players => "players",
        }
    }

    pub fn parse(name: &str) -> Result<Self, Exit> {
        Self::ALL.into_iter().find(|kind| kind.name() == name).ok_or_else(|| {
            let names: Vec<&str> = Self::ALL.iter().map(|kind| kind.name()).collect();
            Exit::fail(format!("trial: no trial '{name}'; the trials are {}", names.join(", ")))
        })
    }

    /// What a rung's value counts, for the report.
    pub fn unit(self) -> &'static str {
        match self {
            Self::Actors => "actors",
            Self::View => "m",
            Self::Players => "players",
        }
    }
}

/// A part of the measured scenarios (scripts/scenarios.sh), each a run of its own under its own stamp.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The world scenario, `scenario::world` (world.sh), which prints its figures as `figure` lines.
    World,
    /// The standing frame scenario without the wait on the refresh (`harness run frame-unsynced`).
    FrameUnsynced,
    /// The eight players a server is sized for, all in view (`frame-players` in `run/frame_run.rs`).
    FramePlayers,
    /// The eight players' world seen from the eyes of one looking down, only its own body in view
    /// (`frame-eyes` in `run/frame_run.rs`).
    FrameEyes,
    /// The UI held on a screen (`ui-screen` in `run/visit_run.rs`).
    UiScreen,
    /// The horde near the player, by day, by night and by night in the bench's own beam (`crowd-d256-near`,
    /// `crowd-d256-night-near` and `crowd-d256-night-near-lit` in `run/frame_run.rs`), each failing also on what its
    /// run's gates find (`frame_gates`).
    CrowdNear,
    CrowdNightNear,
    CrowdNightNearLit,
    /// The horde near the player as the server tells it, with two players, by day and by night in their lights
    /// (`crowd-d256-told-near` and `crowd-d256-told-night-near-lit` in `run/frame_run.rs`), gated likewise.
    CrowdToldNear,
    CrowdToldNightNearLit,
    /// A told horde that has come to arm's length on the new ground, by night in the player's flashlight
    /// (`new-ground-d256-night-lit` in `run/frame_run.rs`), gated on how much of it is drawn and lit.
    HordeArmsLengthLit,
}

impl Part {
    pub const ALL: [Self; 11] = [
        Self::World,
        Self::FrameUnsynced,
        Self::FramePlayers,
        Self::FrameEyes,
        Self::UiScreen,
        Self::CrowdNear,
        Self::CrowdNightNear,
        Self::CrowdNightNearLit,
        Self::CrowdToldNear,
        Self::CrowdToldNightNearLit,
        Self::HordeArmsLengthLit,
    ];

    /// Its name, which its run's stamp and logs are named by.
    pub fn name(self) -> &'static str {
        match self {
            Self::World => "world",
            Self::FrameUnsynced => "frame-unsynced",
            Self::FramePlayers => "frame-players",
            Self::FrameEyes => "frame-eyes",
            Self::UiScreen => "ui-screen",
            Self::CrowdNear => "crowd-d256-near",
            Self::CrowdNightNear => "crowd-d256-night-near",
            Self::CrowdNightNearLit => "crowd-d256-night-near-lit",
            Self::CrowdToldNear => "crowd-d256-told-near",
            Self::CrowdToldNightNearLit => "crowd-d256-told-night-near-lit",
            Self::HordeArmsLengthLit => "new-ground-d256-night-lit",
        }
    }

    /// Whether it draws, its figures read from its client's log.
    pub fn drawn(self) -> bool {
        self != Self::World
    }

    pub fn parse(name: &str) -> Result<Self, Exit> {
        Self::ALL.into_iter().find(|part| part.name() == name).ok_or_else(|| {
            let names: Vec<&str> = Self::ALL.iter().map(|part| part.name()).collect();
            bad(format!("names a scenario part '{name}'; the parts are {}", names.join(", ")))
        })
    }

    /// The log its figures are read from, in the run's folder.
    pub fn log(self) -> String {
        if self.drawn() { format!("{}-client.log", self.name()) } else { "world.log".into() }
    }
}

/// What a budget's limit counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Micros,
    Bytes,
    /// A rate, in kilobits a second.
    Kbit,
    /// Events: ticks missed, frames waited.
    Count,
}

impl Unit {
    pub const ALL: [Self; 4] = [Self::Micros, Self::Bytes, Self::Kbit, Self::Count];

    /// The key a budget gives its limit under, which names the unit.
    pub fn key(self) -> &'static str {
        match self {
            Self::Micros => "limit_us",
            Self::Bytes => "limit_bytes",
            Self::Kbit => "limit_kbit",
            Self::Count => "limit_count",
        }
    }
}

/// One budget: a KPI (logs.rs's `Kpi` says the ones there are) at most its limit, and the record that
/// sets it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Budget {
    /// Its name in trials.json, which the limits name it by.
    pub kpi: String,
    pub read: Kpi,
    pub limit: u64,
    pub unit: Unit,
    pub cites: String,
    /// The world scenario's figures it holds too, each a figure's name or the end of one after a dot
    /// (`tick.cpu.p99` holds every phase's): a client's KPI that the scenario's viewer also gives, or
    /// all a `world.` KPI is read from.
    pub figures: Vec<String>,
    /// Whether its figures are each phase's: every phase the world scenario counts ticks over
    /// (`<phase>.ticks`) must give one of them, so that a phase that stops printing one is a broken
    /// instrument, not a budget held by the other phases.
    pub each_phase: bool,
}

impl Budget {
    /// Whether it holds the world scenario's figure of that name.
    pub fn holds(&self, figure: &str) -> bool {
        self.figures.iter().any(|held| names(held, figure))
    }
}

/// Whether a budget's listed figure `held` names the figure `figure`: the whole of its name, or the end
/// of it after a dot.
pub fn names(held: &str, figure: &str) -> bool {
    figure == held || figure.strip_suffix(held).is_some_and(|before| before.ends_with('.'))
}

/// How a limit's rungs are judged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Judged {
    /// By the driver, on these KPIs, each against its budget.
    Budgets(Vec<String>),
    /// By the rung run itself, which prints its verdict (`trial: ...`) against the budgets it reads
    /// from trials.json's `budgets`, so no server number has a second home here.
    Scenario,
}

/// A limit a trial reports: what bounds it, and how a rung is judged against it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Limit {
    pub bound: String,
    pub judged: Judged,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trial {
    pub kind: Kind,
    /// The rungs' values, ascending.
    pub rungs: Vec<u32>,
    pub limits: Vec<Limit>,
}

/// A manual round of distinct valid visits of one build and workload. Each KPI must pass
/// independently. Its limits replace only the corresponding global limits for this exact run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Round {
    pub name: String,
    pub valid_visits: u64,
    pub passes_per_kpi: u64,
    pub budgets: Vec<Budget>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    /// A rung run whose process tree passes this share of the memory available as it starts is ended
    /// there, before swap measures the disk.
    pub memory_cap_percent: u64,
    pub budgets: Vec<Budget>,
    pub trials: Vec<Trial>,
    pub rounds: Vec<Round>,
    /// The budgets that judge each part of the measured scenarios, by their KPIs.
    pub scenarios: Vec<(Part, Vec<String>)>,
}

fn bad(said: impl Into<String>) -> Exit {
    Exit::fail(format!("trial: trials.json {}", said.into()))
}

fn count(value: &Value, what: &str) -> Result<u64, Exit> {
    value.as_u64().ok_or_else(|| bad(format!("{what} is not a count")))
}

fn text<'a>(value: &'a Value, what: &str) -> Result<&'a str, Exit> {
    value.as_str().ok_or_else(|| bad(format!("{what} is not text")))
}

/// The object's fields, refused when it is not an object or names a field not among those known: a
/// misspelt field is a mistake, never a default.
fn fields<'a>(value: &'a Value, what: &str, known: &[&str]) -> Result<&'a serde_json::Map<String, Value>, Exit> {
    let object = value.as_object().ok_or_else(|| bad(format!("{what} is not an object")))?;
    match object.keys().find(|key| !known.contains(&key.as_str())) {
        Some(key) => Err(bad(format!("{what} has a field '{key}' it does not know; it knows {}", known.join(", ")))),
        None => Ok(object),
    }
}

impl Plan {
    pub fn load(root: &Path) -> Result<Self, Exit> {
        let file = file(root);
        let read = std::fs::read_to_string(&file)
            .map_err(|error| Exit::fail(format!("trial: {} cannot be read: {error}", file.display())))?;
        Self::parse(&read)
    }

    /// The plan the file's text gives; refused when anything in it is missing, unknown or out of order,
    /// as content is at load (PILLARS.md).
    pub fn parse(read: &str) -> Result<Self, Exit> {
        let json: Value = serde_json::from_str(read).map_err(|error| bad(format!("is not JSON: {error}")))?;
        fields(&json, "the file", &["schema", "memory_cap_percent", "budgets", "trials", "scenarios", "rounds"])?;
        if json["schema"] != 1 {
            return Err(bad("is not of schema 1"));
        }
        let memory_cap_percent = count(&json["memory_cap_percent"], "memory_cap_percent")?;
        if !(1..=100).contains(&memory_cap_percent) {
            return Err(bad("memory_cap_percent is not a share of 1 to 100"));
        }
        let budgets = json["budgets"]
            .as_array()
            .ok_or_else(|| bad("budgets is not a list"))?
            .iter()
            .map(Self::budget)
            .collect::<Result<Vec<_>, _>>()?;
        if let Some(twice) =
            budgets.iter().enumerate().find(|(at, budget)| budgets[..*at].iter().any(|before| before.kpi == budget.kpi))
        {
            return Err(bad(format!("gives budget {} twice", twice.1.kpi)));
        }
        let trials = json["trials"].as_object().ok_or_else(|| bad("trials is not an object"))?;
        let mut plan =
            Self { memory_cap_percent, budgets, trials: Vec::new(), scenarios: Vec::new(), rounds: Vec::new() };
        if let Some(rounds) = json.get("rounds") {
            for (name, round) in fields(rounds, "rounds", &["frame-beams"])? {
                plan.rounds.push(plan.parse_round(name, round)?);
            }
        }
        for (name, trial) in trials {
            let trial = plan.parse_trial(Kind::parse(name)?, trial)?;
            plan.trials.push(trial);
        }
        if !json["scenarios"].is_null() {
            plan.scenarios = plan.parse_scenarios(&json["scenarios"])?;
        }
        Ok(plan)
    }

    /// A list of text under the field, empty when the field is not given.
    fn texts(value: &Value, what: &str) -> Result<Vec<String>, Exit> {
        match value {
            Value::Null => Ok(Vec::new()),
            Value::Array(items) => items.iter().map(|item| text(item, what).map(str::to_owned)).collect(),
            _ => Err(bad(format!("{what}s are not a list"))),
        }
    }

    fn budget(budget: &Value) -> Result<Budget, Exit> {
        let keys = Unit::ALL.map(Unit::key);
        let known: Vec<&str> = ["kpi", "ref", "systems", "figures", "each_phase"].into_iter().chain(keys).collect();
        fields(budget, "a budget", &known)?;
        let kpi = text(&budget["kpi"], "a budget's kpi")?;
        let systems = match &budget["systems"] {
            Value::Null => None,
            Value::Array(_) => Some(Self::texts(&budget["systems"], &format!("a system of budget {kpi}"))?),
            _ => return Err(bad(format!("budget {kpi}'s systems are not a list"))),
        };
        let figures = Self::texts(&budget["figures"], &format!("a figure of budget {kpi}"))?;
        if !budget["figures"].is_null() && figures.is_empty() {
            return Err(bad(format!("budget {kpi} lists no figures")));
        }
        let read = Kpi::read(kpi, systems).map_err(|said| bad(format!("budget {kpi}: {said}")))?;
        if read == Kpi::World && figures.is_empty() {
            return Err(bad(format!("budget {kpi} is read from the world scenario's figures, and lists none")));
        }
        let each_phase = match &budget["each_phase"] {
            Value::Null => false,
            Value::Bool(each) => *each,
            _ => return Err(bad(format!("budget {kpi}'s each_phase is not true or false"))),
        };
        if each_phase && figures.is_empty() {
            return Err(bad(format!("budget {kpi} is held in each phase, and lists no figures")));
        }
        let mut given = Unit::ALL.into_iter().filter(|unit| !budget[unit.key()].is_null());
        let (Some(unit), None) = (given.next(), given.next()) else {
            return Err(bad(format!("budget {kpi} gives no limit, or more than one: {}", keys.join(", "))));
        };
        if read.unit().is_some_and(|read| read != unit) {
            return Err(bad(format!("budget {kpi} gives its limit in a unit the KPI is not read in")));
        }
        Ok(Budget {
            kpi: kpi.to_owned(),
            read,
            limit: count(&budget[unit.key()], &format!("budget {kpi}'s limit"))?,
            unit,
            cites: text(&budget["ref"], &format!("budget {kpi}'s ref"))?.to_owned(),
            figures,
            each_phase,
        })
    }

    fn parse_round(&self, name: &str, round: &Value) -> Result<Round, Exit> {
        fields(round, name, &["valid_visits", "passes_per_kpi", "limits_us"])?;
        let valid_visits = count(&round["valid_visits"], "valid_visits")?;
        let passes_per_kpi = count(&round["passes_per_kpi"], "passes_per_kpi")?;
        if (passes_per_kpi, valid_visits) != (3, 4) {
            return Err(bad(format!("round {name} requires three passes per KPI in four valid visits")));
        }
        let kpis = ["gpu-terrain.p99", "gpu.p99"];
        let limits = &round["limits_us"];
        fields(limits, "limits_us", &kpis)?;
        let mut budgets = Vec::new();
        for kpi in kpis {
            let base = self.budget_of(kpi).ok_or_else(|| bad(format!("round {name} has no base budget for {kpi}")))?;
            let limit = count(&limits[kpi], &format!("round {name}'s {kpi} limit"))?;
            if limit == 0 {
                return Err(bad(format!("round {name}'s {kpi} limit must be positive")));
            }
            budgets.push(Budget { limit, ..base.clone() });
        }
        Ok(Round { name: name.to_owned(), valid_visits, passes_per_kpi, budgets })
    }

    /// Each part of the measured scenarios and the budgets that judge it: the world scenario by
    /// budgets that hold its figures, the drawn parts by the client's KPIs, as a trial's frame is.
    fn parse_scenarios(&self, scenarios: &Value) -> Result<Vec<(Part, Vec<String>)>, Exit> {
        let parts = scenarios.as_object().ok_or_else(|| bad("scenarios is not an object"))?;
        let mut parsed = Vec::new();
        for (name, kpis) in parts {
            let part = Part::parse(name)?;
            let what = format!("a KPI of scenario part {name}");
            let kpis = Self::texts(kpis, &what)?;
            for (at, kpi) in kpis.iter().enumerate() {
                let budget = self
                    .budget_of(kpi)
                    .ok_or_else(|| bad(format!("scenario part {name} names {kpi}, which has no budget")))?;
                let fits = if part.drawn() { budget.read != Kpi::World } else { !budget.figures.is_empty() };
                if !fits {
                    return Err(bad(format!(
                        "scenario part {name} names {kpi}, whose budget reads no figure it gives"
                    )));
                }
                if kpis[..at].contains(kpi) {
                    return Err(bad(format!("scenario part {name} names {kpi} twice")));
                }
            }
            parsed.push((part, kpis));
        }
        if let Some(missing) = Part::ALL.into_iter().find(|part| parsed.iter().all(|(listed, _)| listed != part)) {
            return Err(bad(format!("scenarios lists no budgets for its part {}", missing.name())));
        }
        Ok(parsed)
    }

    /// The KPIs that judge a part of the measured scenarios.
    pub fn scenario(&self, part: Part) -> &[String] {
        self.scenarios.iter().find(|(listed, _)| *listed == part).map_or(&[], |(_, kpis)| kpis)
    }

    fn parse_trial(&self, kind: Kind, trial: &Value) -> Result<Trial, Exit> {
        let name = kind.name();
        fields(trial, &format!("trial {name}"), &["rungs", "limits"])?;
        let rungs = trial["rungs"]
            .as_array()
            .ok_or_else(|| bad(format!("{name}'s rungs are not a list")))?
            .iter()
            .map(|rung| {
                count(rung, &format!("a rung of {name}"))
                    .and_then(|rung| u32::try_from(rung).map_err(|_| bad("a rung is too large")))
            })
            .collect::<Result<Vec<_>, _>>()?;
        if rungs.is_empty() || !rungs.windows(2).all(|pair| pair[0] < pair[1]) {
            return Err(bad(format!("{name}'s rungs are not one or more values, ascending")));
        }
        let limits = trial["limits"].as_object().ok_or_else(|| bad(format!("{name}'s limits are not an object")))?;
        let mut parsed = Vec::new();
        for (bound, judged) in limits {
            let judged = match judged {
                Value::String(by) if by == "scenario" => Judged::Scenario,
                Value::Array(kpis) if !kpis.is_empty() => Judged::Budgets(
                    kpis.iter()
                        .map(|kpi| {
                            let kpi = text(kpi, &format!("a KPI of {name}'s {bound}"))?;
                            match self.budget_of(kpi) {
                                None => Err(bad(format!("{name}'s {bound} names {kpi}, which has no budget"))),
                                Some(budget) if budget.read == Kpi::World => Err(bad(format!(
                                    "{name}'s {bound} names {kpi}, which only the world scenario gives"
                                ))),
                                Some(_) => Ok(kpi.to_owned()),
                            }
                        })
                        .collect::<Result<_, _>>()?,
                ),
                _ => return Err(bad(format!("{name}'s {bound} is neither a list of KPIs nor \"scenario\""))),
            };
            if let Judged::Budgets(kpis) = &judged
                && let Some(twice) = kpis.iter().enumerate().find(|(at, kpi)| kpis[..*at].contains(kpi))
            {
                return Err(bad(format!("{name}'s {bound} names {} twice", twice.1)));
            }
            parsed.push(Limit { bound: bound.clone(), judged });
        }
        // The players' rung judges itself; the drawn trials' are judged here.
        let by_scenario = kind == Kind::Players;
        if parsed.is_empty() || parsed.iter().any(|limit| (limit.judged == Judged::Scenario) != by_scenario) {
            return Err(bad(format!(
                "{name}'s limits must be {}",
                if by_scenario { "judged by its scenario" } else { "lists of KPIs with budgets" }
            )));
        }
        Ok(Trial { kind, rungs, limits: parsed })
    }

    pub fn budget_of(&self, kpi: &str) -> Option<&Budget> {
        self.budget_for(None, kpi)
    }

    /// Trials and shared scenarios have no round, even when they use the same content set.
    pub fn budget_for(&self, round: Option<&str>, kpi: &str) -> Option<&Budget> {
        let overrides = self.rounds.iter().find(|entry| Some(entry.name.as_str()) == round);
        overrides.into_iter().flat_map(|entry| &entry.budgets).chain(&self.budgets).find(|budget| budget.kpi == kpi)
    }

    pub fn trial(&self, kind: Kind) -> Result<&Trial, Exit> {
        self.trials.iter().find(|trial| trial.kind == kind).ok_or_else(|| bad(format!("has no trial {}", kind.name())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
    }

    /// The checkout's own trials.json, as the driver reads it.
    pub fn checkout_plan() -> Plan {
        Plan::load(&manifest().join("../..")).expect("trials.json loads")
    }

    #[test]
    fn the_checkouts_trials_json_loads_with_every_trial() {
        let plan = checkout_plan();
        for kind in Kind::ALL {
            assert!(plan.trial(kind).is_ok(), "{}", kind.name());
        }
        for part in Part::ALL {
            assert!(!plan.scenario(part).is_empty(), "{}", part.name());
        }
        // An omitted run could leave the judge reading an old log. The order matters too: only
        // the first drawn part wakes a cold GPU.
        let script = include_str!("../../../../scripts/scenarios.sh");
        let order = Part::ALL.map(Part::name).join(" ");
        let all = format!("all) run=scenarios parts=\"{order}\" ;;");
        assert!(script.lines().any(|line| line.trim() == all), "scenarios.sh needs {all}");
        let world = format!("world) run=scenario-world parts={} ;;", Part::World.name());
        assert!(script.lines().any(|line| line.trim() == world), "scenarios.sh needs {world}");
        // The budgets' decision sets them; the edit drawn within frames is a bound the release build
        // keeps, which the build profiles' decision says the measured world holds.
        for budget in &plan.budgets {
            let cites = if budget.kpi == "world.edit_drawn" { "D-RST3TMLDWCF77PJZ" } else { "D-CBCY4M2MH23FPM7A" };
            assert_eq!(budget.cites, cites, "{} cites the record that sets it", budget.kpi);
        }
    }

    /// The owner holds the measured runs' near horde to its limits: a run gated on its framing that the scenarios
    /// left out, or judged by fewer of the frame's budgets, would let it past them.
    #[test]
    fn every_run_gated_on_its_framing_is_a_scenarios_part_judged_by_the_frame_budgets() {
        use crate::run::frame_run::RunGates;
        use crate::runs::{How, TABLE};

        let plan = checkout_plan();
        let framed: Vec<&str> = TABLE
            .iter()
            .filter(|run| matches!(
                run.how,
                How::Frames(def) if matches!(def.gates, RunGates::Framed | RunGates::Lit | RunGates::ToldFramed { .. })
            ))
            .map(|run| run.name)
            .collect();
        assert_eq!(
            framed,
            [
                "crowd-d256-near",
                "crowd-d256-night-near",
                "crowd-d256-night-near-lit",
                "crowd-d256-told-near",
                "crowd-d256-told-night-near-lit",
            ]
        );
        // The horde at arm's length is gated on what is drawn and lit, not on a framing.
        for name in framed.into_iter().chain(["new-ground-d256-night-lit"]) {
            let part = Part::parse(name).unwrap_or_else(|_| panic!("{name} is no part of the scenarios"));
            for kpi in ["gpu.p99", "frame.p99", "system.max", "actors.gpu-share", "resident", "gpu-memory"] {
                assert!(plan.scenario(part).iter().any(|judged| judged == kpi), "{name} is not judged by {kpi}");
            }
        }
    }

    #[test]
    fn only_the_exact_beams_round_has_its_own_gpu_limits() {
        let plan = checkout_plan();
        let limits = |name| ["gpu-terrain.p99", "gpu.p99"].map(|kpi| plan.budget_for(Some(name), kpi).unwrap().limit);
        assert_eq!(limits("frame-beams"), [24000, 27000]);
        for name in ["frame-beam", "frame-beams-coarse", "frame-beams-probe", "frame-eyes", "other"] {
            assert_eq!(limits(name), [7000, 14000], "{name}");
        }
        assert_eq!(plan.budget_of("gpu.p99").unwrap().limit, 14000);
    }

    #[test]
    fn a_misspelt_round_a_different_visit_rule_or_invalid_limits_are_refused() {
        let mut json: Value = serde_json::from_str(include_str!("../../trials.json")).unwrap();
        let round = json["rounds"]["frame-beams"].clone();
        json["rounds"]["frame-beems"] = round.clone();
        assert!(Plan::parse(&json.to_string()).is_err());
        for field in ["valid_visits", "passes_per_kpi", "limits_us"] {
            json["rounds"] = serde_json::json!({"frame-beams": round});
            json["rounds"]["frame-beams"][field] = 2.into();
            assert!(Plan::parse(&json.to_string()).is_err(), "{field}");
        }
        for kpi in ["gpu-terrain.p99", "gpu.p99"] {
            for invalid in [0.into(), (-1).into(), 1.5.into(), "1".into(), Value::Null] {
                json["rounds"] = serde_json::json!({"frame-beams": round});
                json["rounds"]["frame-beams"]["limits_us"][kpi] = invalid;
                assert!(Plan::parse(&json.to_string()).is_err(), "{kpi}");
            }
        }
    }

    #[test]
    fn a_budget_holds_a_figure_by_its_name_or_the_end_of_it_after_a_dot() {
        let plan = checkout_plan();
        let tick = plan.budget_of("world.tick").unwrap();
        assert!(tick.holds("walk.tick.cpu.p99"));
        assert!(tick.holds("viewer.walk.tick.cpu.p95"));
        assert!(!tick.holds("walk.tick.wall.p99"), "the wall's tick is the host's health, not the budget's");
        assert!(!tick.holds("walk.xtick.cpu.p99"), "a name that only ends in the same letters");
        let pump = plan.budget_of("pump.p99").unwrap();
        assert!(pump.holds("viewer.pump.p99_high"));
        assert!(!pump.holds("viewer.join.pump.p99_high"), "the join's pumps are no play's");
    }

    /// The view trial's rungs are listed in trials.json and nowhere else: each has its content set,
    /// and each such set is listed.
    #[test]
    fn every_view_rung_has_its_content_set_and_every_set_is_a_rung() {
        let listed: Vec<u32> = checkout_plan().trial(Kind::View).unwrap().rungs.clone();
        let mut sets: Vec<u32> = std::fs::read_dir(manifest().join("../../content/sets"))
            .unwrap()
            .filter_map(|entry| {
                let name = entry.unwrap().file_name().into_string().unwrap();
                name.strip_prefix("trial-view-")?.strip_suffix(".content.ts")?.parse().ok()
            })
            .collect();
        sets.sort_unstable();
        assert_eq!(listed, sets);
    }

    fn plan(trials: &str) -> Result<Plan, Exit> {
        Plan::parse(&format!(
            r#"{{"schema": 1, "memory_cap_percent": 80,
                "budgets": [{{"kpi": "gpu.p99", "limit_us": 14000, "ref": "D"}},
                            {{"kpi": "resident", "limit_bytes": 2147483648, "ref": "D"}}],
                "trials": {trials}}}"#
        ))
    }

    #[test]
    fn a_plan_is_refused_whole_for_anything_missing_unknown_or_out_of_order() {
        assert!(plan(r#"{"view": {"rungs": [32, 64], "limits": {"frame": ["gpu.p99", "resident"]}}}"#).is_ok());
        assert!(plan(r#"{"players": {"rungs": [1, 2], "limits": {"server": "scenario"}}}"#).is_ok());
        for refused in [
            r#"{"sight": {"rungs": [32], "limits": {"frame": ["gpu.p99"]}}}"#,
            r#"{"view": {"rungs": [64, 32], "limits": {"frame": ["gpu.p99"]}}}"#,
            r#"{"view": {"rungs": [], "limits": {"frame": ["gpu.p99"]}}}"#,
            r#"{"view": {"rungs": [32], "limits": {"frame": ["gpu.p95"]}}}"#,
            r#"{"view": {"rungs": [32], "limits": {"frame": []}}}"#,
            r#"{"view": {"rungs": [32], "limits": {"frame": "scenario"}}}"#,
            r#"{"players": {"rungs": [1], "limits": {"server": ["gpu.p99"]}}}"#,
            r#"{"view": {"rungs": [32], "limits": {}}}"#,
            r#"{"view": {"rungs": [32], "limits": {"frame": ["gpu.p99", "gpu.p99"]}}}"#,
            r#"{"view": {"rungs": [32], "limit": {"frame": ["gpu.p99"]}}}"#,
            r#"{"view": {"rungs": [32], "limits": {"frame": ["gpu.p99"]}, "cap": 3}}"#,
        ] {
            assert!(plan(refused).is_err(), "{refused}");
        }
        let budgets = |budget: &str| {
            Plan::parse(&format!(r#"{{"schema": 1, "memory_cap_percent": 80, "budgets": [{budget}], "trials": {{}}}}"#))
        };
        assert!(budgets(r#"{"kpi": "draw.p99", "limit_us": 3000, "ref": "D"}"#).is_ok());
        assert!(budgets(r#"{"kpi": "draw.p99", "limit_bytes": 3000, "ref": "D"}"#).is_err(), "a time in bytes");
        assert!(budgets(r#"{"kpi": "draw.p99", "limit_us": 3000, "limit_bytes": 1, "ref": "D"}"#).is_err());
        assert!(budgets(r#"{"kpi": "draw.p99", "ref": "D"}"#).is_err());
        assert!(budgets(r#"{"kpi": "draw.p99", "limit_us": 3000}"#).is_err(), "a budget cites its record");
        assert!(budgets(r#"{"kpi": "glory", "limit_us": 3000, "ref": "D"}"#).is_err());
        assert!(budgets(r#"{"kpi": "gup.p99", "limit_us": 3000, "ref": "D"}"#).is_err(), "no timing the client prints");
        assert!(budgets(r#"{"kpi": "draw.p99", "limit_us": 3000, "ref": "D", "note": "x"}"#).is_err(), "unknown field");
        assert!(
            budgets(r#"{"kpi": "draw.p99", "limit_us": 3000, "ref": "D"}, {"kpi": "draw.p99", "limit_us": 2000, "ref": "D"}"#)
                .is_err(),
            "a budget given twice"
        );
        assert!(budgets(r#"{"kpi": "system.max", "limit_us": 3000, "ref": "D", "systems": ["draw", "ui"]}"#).is_ok());
        let file = |extra: &str| {
            Plan::parse(&format!(r#"{{"schema": 1, "memory_cap_percent": 80, "budgets": [], "trials": {{}}{extra}}}"#))
        };
        assert!(file("").is_ok());
        assert!(file(r#", "budget": []"#).is_err(), "an unknown field of the file");
    }

    #[test]
    fn the_scenarios_parts_are_judged_by_budgets_that_read_what_each_gives() {
        let scenarios = |budgets: &str, scenarios: &str| {
            Plan::parse(&format!(
                r#"{{"schema": 1, "memory_cap_percent": 80, "trials": {{}},
                    "budgets": [{{"kpi": "gpu.p99", "limit_us": 14000, "ref": "D"}},
                                {{"kpi": "join", "limit_us": 5000000, "ref": "D", "figures": ["viewer.join_to_playable"]}},
                                {budgets}],
                    "scenarios": {scenarios}}}"#
            ))
        };
        let tick = r#"{"kpi": "world.tick", "limit_us": 8000, "ref": "D", "figures": ["tick.cpu.p99"]}"#;
        let drawn = r#""frame-players": ["gpu.p99"], "frame-eyes": ["gpu.p99"], "ui-screen": ["gpu.p99"],
            "crowd-d256-near": ["gpu.p99"], "crowd-d256-night-near": ["gpu.p99"],
            "crowd-d256-night-near-lit": ["gpu.p99"], "crowd-d256-told-near": ["gpu.p99"],
            "crowd-d256-told-night-near-lit": ["gpu.p99"], "new-ground-d256-night-lit": ["gpu.p99"]"#;
        let parts = |world: &str| format!(r#"{{"world": {world}, "frame-unsynced": ["gpu.p99", "join"], {drawn}}}"#);
        let plan = scenarios(tick, &parts(r#"["world.tick", "join"]"#)).unwrap();
        assert_eq!(plan.scenario(Part::World), ["world.tick", "join"]);
        assert_eq!(plan.scenario(Part::FrameUnsynced), ["gpu.p99", "join"]);
        for (budget, world) in [
            (tick, r#"["gpu.p99"]"#),
            (tick, r#"["world.tick", "world.tick"]"#),
            (tick, r#"["world.steady"]"#),
            (r#"{"kpi": "world.tick", "limit_us": 8000, "ref": "D"}"#, r#"["join"]"#),
            (r#"{"kpi": "world.tick", "limit_us": 8000, "ref": "D", "figures": []}"#, r#"["join"]"#),
            (r#"{"kpi": "world.lost", "limit_count": 0, "limit_us": 0, "ref": "D", "figures": ["x"]}"#, r#"["join"]"#),
            (r#"{"kpi": "frame.p99", "limit_count": 8, "ref": "D", "figures": ["x"]}"#, r#"["join"]"#),
        ] {
            assert!(scenarios(budget, &parts(world)).is_err(), "{budget} {world}");
        }
        let world_in_frame = format!(r#"{{"world": ["world.tick"], "frame-unsynced": ["world.tick"], {drawn}}}"#);
        assert!(scenarios(tick, &world_in_frame).is_err(), "a world figure's budget judges no drawn part");
        assert!(
            scenarios(tick, r#"{"world": ["world.tick"], "frame-unsynced": ["join"], "ui-screen": ["gpu.p99"]}"#)
                .is_err(),
            "a part unlisted"
        );
        let unknown = format!(r#"{{"world": ["world.tick"], "frame": [], "frame-unsynced": [], {drawn}}}"#);
        assert!(scenarios(tick, &unknown).is_err(), "a part the scenarios do not run");
        let trial = Plan::parse(&format!(
            r#"{{"schema": 1, "memory_cap_percent": 80, "budgets": [{tick}],
                "trials": {{"view": {{"rungs": [32], "limits": {{"frame": ["world.tick"]}}}}}}}}"#
        ));
        assert!(trial.is_err(), "a world figure's budget judges no trial");
    }
}
