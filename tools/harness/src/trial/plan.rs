//! What a trial is made of, read from tools/harness/trials.json, the one home of the client's
//! budgets, each trial's rungs and the memory cap (the limits slice's DESIGN.md, One home per number);
//! what a trial runs and how a rung is read is code (`Kind`). A bundle ships the file where a checkout
//! has it (bundle.sh), so the harness finds it under `MORK_ROOT` either way.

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
    /// Skinned actors drawn: the crowd run (crowd.sh) at the rung's count.
    Actors,
    /// The view distance held, meshed and drawn: the unsynced frame run (frame-unsynced.sh) on the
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

/// What a budget's limit counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Micros,
    Bytes,
}

impl Unit {
    /// The key a budget gives its limit under, which names the unit.
    pub fn key(self) -> &'static str {
        match self {
            Self::Micros => "limit_us",
            Self::Bytes => "limit_bytes",
        }
    }
}

/// One budget: a KPI (logs.rs's `Kpi` says the ones there are) at most its limit, the record that
/// sets it, and, for one whose application to the reference machine is deferred, the record that
/// defers it: such a budget is judged as written and reported as historical (D-I3IQ65MTM54VNXKW).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Budget {
    /// Its name in trials.json, which the limits name it by.
    pub kpi: String,
    pub read: Kpi,
    pub limit: u64,
    pub unit: Unit,
    pub cites: String,
    pub deferred_by: Option<String>,
}

/// How a limit's rungs are judged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Judged {
    /// By the driver, on these KPIs, each against its budget.
    Budgets(Vec<String>),
    /// By the rung run itself, which prints its verdict (`trial: ...`), with the constants its scenario
    /// already holds, so no server number has a second home here.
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    /// A rung run whose process tree passes this share of the memory available as it starts is ended
    /// there, before swap measures the disk.
    pub memory_cap_percent: u64,
    pub budgets: Vec<Budget>,
    pub trials: Vec<Trial>,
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
        fields(&json, "the file", &["schema", "memory_cap_percent", "budgets", "trials"])?;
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
        let mut plan = Self { memory_cap_percent, budgets, trials: Vec::new() };
        for (name, trial) in trials {
            let trial = plan.parse_trial(Kind::parse(name)?, trial)?;
            plan.trials.push(trial);
        }
        Ok(plan)
    }

    fn budget(budget: &Value) -> Result<Budget, Exit> {
        fields(budget, "a budget", &["kpi", "limit_us", "limit_bytes", "ref", "deferred_by", "systems"])?;
        let kpi = text(&budget["kpi"], "a budget's kpi")?;
        let systems = match &budget["systems"] {
            Value::Null => None,
            Value::Array(names) => Some(
                names
                    .iter()
                    .map(|name| text(name, &format!("a system of budget {kpi}")).map(str::to_owned))
                    .collect::<Result<Vec<_>, _>>()?,
            ),
            _ => return Err(bad(format!("budget {kpi}'s systems are not a list"))),
        };
        let read = Kpi::read(kpi, systems).map_err(|said| bad(format!("budget {kpi}: {said}")))?;
        let units = [Unit::Micros, Unit::Bytes];
        let mut given = units.into_iter().filter(|unit| !budget[unit.key()].is_null());
        let (Some(unit), None) = (given.next(), given.next()) else {
            return Err(bad(format!("budget {kpi} gives no limit, or more than one: limit_us or limit_bytes")));
        };
        if unit != read.unit() {
            return Err(bad(format!("budget {kpi} gives its limit in a unit the KPI is not read in")));
        }
        let deferred_by = match &budget["deferred_by"] {
            Value::Null => None,
            record => Some(text(record, &format!("budget {kpi}'s deferred_by"))?.to_owned()),
        };
        Ok(Budget {
            kpi: kpi.to_owned(),
            read,
            limit: count(&budget[unit.key()], &format!("budget {kpi}'s limit"))?,
            unit,
            cites: text(&budget["ref"], &format!("budget {kpi}'s ref"))?.to_owned(),
            deferred_by,
        })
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
                            self.budget_of(kpi)
                                .map(|_| kpi.to_owned())
                                .ok_or_else(|| bad(format!("{name}'s {bound} names {kpi}, which has no budget")))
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
        self.budgets.iter().find(|budget| budget.kpi == kpi)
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
        for budget in &plan.budgets {
            assert_eq!(budget.cites, "D-CBCY4M2MH23FPM7A", "{} cites the budgets' decision", budget.kpi);
        }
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
                name.strip_prefix("trial-view-")?.strip_suffix(".jsonnet")?.parse().ok()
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
        let deferred = budgets(r#"{"kpi": "resident", "limit_bytes": 1, "ref": "D", "deferred_by": "E"}"#).unwrap();
        assert_eq!(deferred.budgets[0].deferred_by.as_deref(), Some("E"));
        assert!(budgets(r#"{"kpi": "system.max", "limit_us": 3000, "ref": "D", "systems": ["draw", "ui"]}"#).is_ok());
        let file = |extra: &str| {
            Plan::parse(&format!(r#"{{"schema": 1, "memory_cap_percent": 80, "budgets": [], "trials": {{}}{extra}}}"#))
        };
        assert!(file("").is_ok());
        assert!(file(r#", "budget": []"#).is_err(), "an unknown field of the file");
    }
}
