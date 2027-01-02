//! The results store of the measured scenarios (the owner's answer: a `scenarios/` folder in the dert
//! shelf, a git repository kept in sync with its origin; see `scripts/scenarios-store.sh` for lookup).
//! Each run is an entry of its own under `runs/<id>/`, never written over: its report, its stamps and
//! logs, its kind (a main-line run, a branch's claim, a bisect's midpoint) and its comparison, which is
//! written once. Void runs are recorded too, as void, so the store shows what the machine was spent on.
//!
//! What the store owes is read from its entries and anchors alone: each scenario's coverage cursor
//! (its last valid main-line run), the comparisons, anchors, void retries and confirmations
//! outstanding, and the day's runs against the cap (`due`); and how far each budget is from its
//! figures over the runs (`headroom`).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use super::{FAILED, ONCE, PASSED, parts, share_taken};
use crate::trial::plan::Plan;
use crate::{Done, Exit, identity, number, stamp};

const RUNS: &str = "runs";
const ANCHORS: &str = "anchors";
const ENTRY: &str = "entry.json";
const COMPARE_JSON: &str = "compare.json";
const COMPARE_MD: &str = "compare.md";
/// The verdicts of runs that measured nothing a baseline can use: void, run again, and broken, which
/// failed before it was judged (a check of the scenario, a crash, an instrument gone quiet).
const VOID: &str = "void";
const BROKEN: &str = "broken";
/// The runs a baseline is the median of; the anchor stands alone until there are as many.
const BASELINE_RUNS: usize = 5;
/// Runs of the scenarios a day on the reference machine that held its lock (owner question 6).
const DAILY_CAP: usize = 4;
/// Runs of main's head the daily run makes before it holds for the lead: a run void in its wait for
/// a quiet machine holds no lock, so the cap does not bound them.
const ATTEMPTS: usize = 3;

fn fail(said: impl Into<String>) -> Exit {
    Exit::fail(format!("scenarios: {}", said.into()))
}

/// Why a run was made, which decides whether it moves a coverage cursor and enters a baseline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A run of a first-parent commit of main: the daily run, or the lead's after a risky merge.
    Main,
    /// A unit's claim, on its branch.
    Branch,
    /// A midpoint of a range being bisected.
    Bisect,
}

impl Kind {
    const ALL: [Self; 3] = [Self::Main, Self::Branch, Self::Bisect];

    fn name(self) -> &'static str {
        match self {
            Self::Main => "main",
            Self::Branch => "branch",
            Self::Bisect => "bisect",
        }
    }

    pub fn parse(name: &str) -> Result<Self, Exit> {
        Self::ALL
            .into_iter()
            .find(|kind| kind.name() == name)
            .ok_or_else(|| fail(format!("no kind of run '{name}'; the kinds are main, branch and bisect")))
    }
}

/// An entry of the store.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: String,
    pub run: String,
    pub kind: Kind,
    pub confirms: Option<String>,
    /// The UTC day it was recorded on, which the cap counts by.
    pub day: String,
    pub verdict: String,
    /// Whether it held the reference machine's lock: a run that began a stamp did, and a void one that
    /// did not voided in its wait for a quiet machine.
    pub held_lock: bool,
    pub machine: String,
    pub commit: String,
    /// The code's identity as the build recorded it (`harness stamp`), and its checkout's changes,
    /// `clean` for every main-line run.
    pub name: String,
    pub changes: String,
    pub parts: Vec<String>,
    /// Its folder, and what is in it as read: its report and its comparison, once written.
    pub folder: PathBuf,
    pub report: Option<Value>,
    pub compared: Option<Value>,
}

fn read_json(file: &Path) -> Result<Option<Value>, Exit> {
    match fs::read_to_string(file) {
        Ok(text) => serde_json::from_str(&text)
            .map(Some)
            .map_err(|error| fail(format!("{} is not JSON: {error}", file.display()))),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(fail(format!("{} cannot be read: {error}", file.display()))),
    }
}

fn write_json(file: &Path, value: &Value) -> Done {
    let json = serde_json::to_string_pretty(value).map_err(|error| fail(error.to_string()))?;
    Ok(fs::write(file, json + "\n")?)
}

impl Entry {
    fn load(folder: &Path) -> Result<Self, Exit> {
        let file = folder.join(ENTRY);
        let json = read_json(&file)?.ok_or_else(|| fail(format!("{} is missing", file.display())))?;
        let text = |name: &str| {
            json[name].as_str().map(str::to_owned).ok_or_else(|| fail(format!("{} has no {name}", file.display())))
        };
        Ok(Self {
            id: text("id")?,
            run: text("run")?,
            kind: Kind::parse(&text("kind")?)?,
            confirms: json["confirms"].as_str().map(str::to_owned),
            day: text("day")?,
            verdict: text("verdict")?,
            held_lock: json["held_lock"].as_bool().unwrap_or(false),
            machine: text("machine")?,
            commit: text("commit")?,
            name: text("name")?,
            changes: text("changes")?,
            parts: json["parts"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect(),
            report: read_json(&folder.join(super::REPORT_JSON))?,
            compared: read_json(&folder.join(COMPARE_JSON))?,
            folder: folder.to_path_buf(),
        })
    }

    fn json(&self) -> Value {
        json!({
            "schema": 1, "id": self.id, "run": self.run, "kind": self.kind.name(), "confirms": self.confirms,
            "day": self.day, "verdict": self.verdict, "held_lock": self.held_lock, "machine": self.machine,
            "commit": self.commit, "name": self.name, "changes": self.changes, "parts": self.parts,
        })
    }

    /// Whether it measured: judged, passing or failing its budgets.
    pub fn valid(&self) -> bool {
        self.verdict == PASSED || self.verdict == FAILED
    }

    fn flags(&self) -> usize {
        self.compared.as_ref().and_then(|compared| compared["flags"].as_array()).map_or(0, Vec::len)
    }

    /// Whether its comparison had anything to compare it with: an anchor or a baseline.
    fn referenced(&self) -> bool {
        self.compared.as_ref().is_some_and(|compared| References::of(compared) != References::default())
    }

    /// Whether it compared clean: against references, with no flag, within every budget.
    fn clean(&self) -> bool {
        self.referenced() && self.flags() == 0 && self.verdict == PASSED
    }

    /// The figure's value in its report, if it gives it.
    fn figure(&self, name: &str) -> Option<f64> {
        self.report.as_ref()?["figures"][name]["value"].as_f64()
    }

    /// What it ran on beside its code, which only runs alike are compared across: each part's
    /// machine, governor, GPU, render path and ground, from its report's stamps.
    fn setup(&self) -> Option<Value> {
        let stamps = self.report.as_ref()?["stamps"].as_object()?;
        let setup: serde_json::Map<String, Value> = stamps
            .iter()
            .map(|(part, stamp)| {
                let mut stamp = stamp.clone();
                if let Some(parts) = stamp.as_object_mut() {
                    parts.remove("commit");
                    parts.remove("name");
                }
                (part.clone(), stamp)
            })
            .collect();
        Some(setup.into())
    }

    /// The ground its report's stamps name, `facets` or `blocks`: each part's, where they differ.
    fn ground(&self) -> String {
        let setup = self.setup();
        let parts = setup.as_ref().and_then(Value::as_object).into_iter().flatten();
        let named: BTreeSet<&str> = parts.filter_map(|(_, stamp)| stamp["ground"].as_str()).collect();
        if named.is_empty() { "not said".into() } else { named.into_iter().collect::<Vec<_>>().join(" and ") }
    }

    /// Whether it ran on the same machine with the same setup as `other`.
    fn alike(&self, other: &Self) -> bool {
        self.run == other.run && self.machine == other.machine && self.setup() == other.setup()
    }

    /// Where its machine and setup differ from `other`'s, for words that say why they are not alike.
    fn differences(&self, other: &Self) -> String {
        let flat = |entry: &Self| {
            let mut flat = BTreeMap::from([("machine".to_owned(), entry.machine.clone())]);
            for (part, stamp) in entry.setup().as_ref().and_then(Value::as_object).into_iter().flatten() {
                for (name, value) in stamp.as_object().into_iter().flatten() {
                    flat.insert(
                        format!("{part} {name}"),
                        value.as_str().map_or_else(|| value.to_string(), str::to_owned),
                    );
                }
            }
            flat
        };
        let (mine, theirs) = (flat(self), flat(other));
        let names: BTreeSet<&String> = mine.keys().chain(theirs.keys()).collect();
        let said = |value: Option<&String>| value.map_or("none", String::as_str).to_owned();
        names
            .into_iter()
            .filter(|name| mine.get(*name) != theirs.get(*name))
            .map(|name| format!("{name} {}, not {}", said(mine.get(name)), said(theirs.get(name))))
            .collect::<Vec<_>>()
            .join("; ")
    }
}

/// Every entry of the store, oldest first: an id begins with the time it was recorded.
pub fn entries(store: &Path) -> Result<Vec<Entry>, Exit> {
    let Ok(listed) = fs::read_dir(store.join(RUNS)) else { return Ok(Vec::new()) };
    let mut folders: Vec<PathBuf> =
        listed.filter_map(Result::ok).map(|entry| entry.path()).filter(|path| path.is_dir()).collect();
    folders.sort();
    folders.iter().map(|folder| Entry::load(folder)).collect()
}

/// The anchors of the store, each run's on each machine (`<run>@<machine>`), by the id they name.
pub type Anchors = BTreeMap<String, String>;

fn anchor_key(run: &str, machine: &str) -> String {
    format!("{run}@{machine}")
}

/// The anchors the store's `anchors/` folder names.
pub fn anchors(store: &Path) -> Result<Anchors, Exit> {
    let Ok(listed) = fs::read_dir(store.join(ANCHORS)) else { return Ok(Anchors::new()) };
    let mut anchors = Anchors::new();
    for file in listed.filter_map(Result::ok).map(|entry| entry.path()) {
        let id =
            fs::read_to_string(&file).map_err(|error| fail(format!("{} cannot be read: {error}", file.display())))?;
        let key = file.file_name().and_then(|name| name.to_str()).unwrap_or_default().to_owned();
        anchors.insert(key, id.trim().to_owned());
    }
    Ok(anchors)
}

/// Whether the run stands for its commit in a baseline: a valid main-line run that compared clean,
/// an anchor, or the valid confirmation, alike, of one that did not compare clean, which stands in its
/// place, so that a commit counts once and a flag that did not reproduce leaves no mark. That the
/// two are alike is asked here too, as a run is recorded and compared by its own commit's harness.
pub fn stands(entry: &Entry, all: &[Entry], anchors: &Anchors) -> bool {
    let anchor = anchors.values().any(|id| *id == entry.id);
    let compared = entry.compared.is_some();
    let confirms_alike = || all.iter().any(|first| entry.confirms.as_ref() == Some(&first.id) && entry.alike(first));
    entry.kind == Kind::Main
        && entry.valid()
        && (anchor || (compared && (confirms_alike() || entry.clean() && entry.confirms.is_none())))
}

/// The UTC day and the moment, as an entry's day and its id's start, of the time given.
fn utc(now: SystemTime) -> (String, String) {
    let seconds = now.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let (days, of_day) = (seconds / 86_400, seconds % 86_400);
    // Days since 1970-01-01 to a civil date (Howard Hinnant's days_from_civil, inverted).
    let z = days + 719_468;
    let (era, of_era) = (z / 146_097, z % 146_097);
    let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let day_of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 { month_index + 3 } else { month_index - 9 };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    let (hour, minute, second) = (of_day / 3600, of_day % 3600 / 60, of_day % 60);
    (format!("{year:04}-{month:02}-{day:02}"), format!("{year:04}{month:02}{day:02}T{hour:02}{minute:02}{second:02}Z"))
}

/// The files of a deploy's logs that the store keeps: the run's console, status and provenance, and
/// the logs and stamps of its folder, without its shots.
fn copy_logs(logs: &Path, into: &Path) -> Done {
    let kept = into.join("logs");
    fs::create_dir_all(kept.join("run"))?;
    for name in ["status", "console.log", "provenance"] {
        if logs.join(name).is_file() {
            fs::copy(logs.join(name), kept.join(name))?;
        }
    }
    for file in fs::read_dir(logs.join("run"))?.filter_map(Result::ok).map(|entry| entry.path()) {
        let image = file.extension().is_some_and(|extension| extension == "png");
        if file.is_file() && !image {
            fs::copy(&file, kept.join("run").join(file.file_name().expect("a listed file has a name")))?;
        }
    }
    Ok(())
}

/// Records a deploy's logs of a scenarios run, `logs` as deploy.sh brought them back (the folder named
/// after the run), as a new entry of the store, and says its id.
pub fn record(logs: &Path, store: &Path, kind: Kind, confirms: Option<&str>, out: &mut dyn Write) -> Done {
    record_at(logs, store, kind, confirms, SystemTime::now(), out)
}

fn record_at(
    logs: &Path,
    store: &Path,
    kind: Kind,
    confirms: Option<&str>,
    now: SystemTime,
    out: &mut dyn Write,
) -> Done {
    let run = logs.file_name().and_then(|name| name.to_str()).unwrap_or_default().to_owned();
    let ran = parts(&run)?;
    let status = fs::read_to_string(logs.join("status"))
        .map_err(|error| fail(format!("{} has no status: {error}", logs.display())))?;
    let status: u8 =
        status.trim().parse().map_err(|_| fail(format!("{}'s status is no exit status", logs.display())))?;
    let report = read_json(&logs.join("run").join(super::REPORT_JSON))?;
    let verdict = match (status, report.as_ref().and_then(|report| report["verdict"].as_str())) {
        (crate::verdict::VOID, _) => VOID,
        (0, Some(PASSED)) => PASSED,
        (1, Some(FAILED)) => FAILED,
        (0, None) => return Err(fail(format!("{run} passed unjudged, so it measured nothing, and is not recorded"))),
        _ => BROKEN,
    };
    let stamps: Vec<PathBuf> = ran
        .iter()
        .map(|part| logs.join("run").join(format!("{}.stamp", part.name())))
        .filter(|file| file.is_file())
        .collect();
    let machine =
        stamps.first().map(|file| stamp::part(&file.to_string_lossy(), "host")).transpose()?.unwrap_or_default();
    let provenance = logs.join("provenance").to_string_lossy().into_owned();
    let (commit, name, changes) =
        (stamp::part(&provenance, "commit")?, stamp::part(&provenance, "name")?, stamp::part(&provenance, "changes")?);
    if kind == Kind::Main && changes != "clean" {
        return Err(fail(format!(
            "{run} of {commit} was built from a checkout with changes ({changes}); a main-line run is a clean build of main"
        )));
    }
    let all = entries(store)?;
    if let Some(confirmed) = confirms {
        let first = all
            .iter()
            .find(|entry| entry.id == confirmed)
            .ok_or_else(|| fail(format!("no run {confirmed} to confirm")))?;
        if !first.valid() || first.run != run || first.commit != commit {
            return Err(fail(format!("{confirmed} is no valid {run} run of {commit}, so this run cannot confirm it")));
        }
    }
    let (day, moment) = utc(now);
    let (id, folder) = new_folder(store, &format!("{moment}-{run}"))?;
    let entry = Entry {
        id: id.clone(),
        run,
        kind,
        confirms: confirms.map(str::to_owned),
        day,
        verdict: verdict.to_owned(),
        held_lock: !stamps.is_empty(),
        machine,
        commit,
        name,
        changes,
        parts: ran.iter().map(|part| part.name().to_owned()).collect(),
        folder: folder.clone(),
        report: None,
        compared: None,
    };
    copy_logs(logs, &folder)?;
    for name in [super::REPORT_JSON, super::REPORT_MD] {
        if logs.join("run").join(name).is_file() {
            fs::copy(logs.join("run").join(name), folder.join(name))?;
        }
    }
    write_json(&folder.join(ENTRY), &entry.json())?;
    writeln!(out, "{id}")?;
    Ok(())
}

/// Create only the child: a missing store must not be silently recreated.
fn ensure_child(folder: &Path) -> Done {
    match fs::create_dir(folder) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::AlreadyExists && folder.is_dir() => Ok(()),
        Err(error) => Err(fail(format!("{} cannot be made: {error}", folder.display()))),
    }
}

/// A new entry's folder, named `stem`, with a count after it when another entry was recorded in the
/// same second, as an entry is never written over; its id and its path.
fn new_folder(store: &Path, stem: &str) -> Result<(String, PathBuf), Exit> {
    ensure_child(&store.join(RUNS))?;
    let mut count = 1;
    loop {
        let id = if count == 1 { stem.to_owned() } else { format!("{stem}-{count}") };
        let folder = store.join(RUNS).join(&id);
        match fs::create_dir(&folder) {
            Ok(()) => return Ok((id, folder)),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => count += 1,
            Err(error) => return Err(fail(format!("{} cannot be made: {error}", folder.display()))),
        }
    }
}

/// Pins the run as the anchor of its run's comparisons on its machine, which only the lead or the
/// owner moves. An anchor is a run within every budget, of any kind: the first runs on the reference
/// machine are a unit's claim, made before any main-line run exists.
pub fn pin(store: &Path, id: &str, out: &mut dyn Write) -> Done {
    let entry = Entry::load(&store.join(RUNS).join(id))?;
    if entry.verdict != PASSED {
        return Err(fail(format!("{id} is {}, and only a run within every budget anchors", entry.verdict)));
    }
    ensure_child(&store.join(ANCHORS))?;
    fs::write(store.join(ANCHORS).join(anchor_key(&entry.run, &entry.machine)), format!("{id}\n"))?;
    Ok(writeln!(out, "{id} anchors {} on {}", entry.run, entry.machine)?)
}

/// The runs a comparison is made against.
#[derive(Clone, Debug, Default, PartialEq)]
struct References {
    baseline: Vec<String>,
    anchor: Option<String>,
}

impl References {
    fn of(compared: &Value) -> Self {
        let references = &compared["references"];
        Self {
            baseline: references["baseline"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect(),
            anchor: references["anchor"].as_str().map(str::to_owned),
        }
    }

    /// The references of a run not confirming another: the last main-line runs before it that stand
    /// for their commits, of the same run on the same machine and setup, when there are enough, and
    /// the anchor, when it ran on that setup.
    fn chosen(entry: &Entry, all: &[Entry], anchors: &Anchors) -> Self {
        let earlier: Vec<&Entry> = all
            .iter()
            .filter(|other| other.id < entry.id && other.alike(entry) && stands(other, all, anchors))
            .collect();
        let baseline = if earlier.len() < BASELINE_RUNS {
            Vec::new()
        } else {
            earlier[earlier.len() - BASELINE_RUNS..].iter().map(|other| other.id.clone()).collect()
        };
        let anchor = anchors
            .get(&anchor_key(&entry.run, &entry.machine))
            .filter(|id| **id != entry.id)
            .filter(|id| all.iter().any(|other| other.id == **id && other.alike(entry)))
            .cloned();
        Self { baseline, anchor }
    }
}

/// How a figure is compared: worse by more than a share of its reference, worse by more than an
/// allowance over it, or shown and never flagged.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Compared {
    Share(f64),
    Allowance(f64),
    Shown,
}

/// How the figure is compared. A span timed once a run (`ONCE`) is one sample, which cannot tell a
/// change from noise, so it is shown. Any other time or a rate is flagged past 10 %, bytes past 5 %,
/// and a count that is none when healthy (a budget of 0 holds it) past an allowance of one, as 5 % of
/// 0 is 0; any other count is shown.
fn compared_as(plan: &Plan, name: &str, unit: &str) -> Compared {
    match unit {
        ONCE => Compared::Shown,
        "us" | "kbit/s" => Compared::Share(0.10),
        "bytes" => Compared::Share(0.05),
        _ if plan.budgets.iter().any(|budget| budget.limit == 0 && budget.holds(name)) => Compared::Allowance(1.0),
        _ => Compared::Shown,
    }
}

fn worse(how: Compared, value: f64, reference: f64) -> bool {
    match how {
        Compared::Share(share) => value > reference * (1.0 + share),
        Compared::Allowance(allowance) => value > reference + allowance,
        Compared::Shown => false,
    }
}

fn median(mut values: Vec<f64>) -> Option<f64> {
    values.sort_by(f64::total_cmp);
    let middle = values.len() / 2;
    match values.len() {
        0 => None,
        length if length % 2 == 1 => Some(values[middle]),
        _ => Some(f64::midpoint(values[middle - 1], values[middle])),
    }
}

/// The comparison of a run's figures with its references.
fn comparison(plan: &Plan, entry: &Entry, references: &References, all: &[Entry]) -> Value {
    let find = |id: &str| all.iter().find(|other| other.id == id);
    let mut rows = Vec::new();
    let mut flags = Vec::new();
    let figures = entry.report.as_ref().and_then(|report| report["figures"].as_object()).cloned().unwrap_or_default();
    for (name, figure) in &figures {
        let (Some(value), unit) = (figure["value"].as_f64(), figure["unit"].as_str().unwrap_or_default()) else {
            continue;
        };
        let how = compared_as(plan, name, unit);
        let baseline = median(references.baseline.iter().filter_map(|id| find(id)?.figure(name)).collect());
        let anchor = references.anchor.as_deref().and_then(|id| find(id)?.figure(name));
        let mut flagged = Vec::new();
        for (against, reference) in [("baseline", baseline), ("anchor", anchor)] {
            if let Some(reference) = reference.filter(|reference| worse(how, value, *reference)) {
                flagged.push(against);
                flags.push(
                    json!({ "figure": name, "value": value, "unit": unit, "against": against, "reference": reference }),
                );
            }
        }
        rows.push(json!({
            "figure": name, "value": value, "unit": unit, "baseline": baseline, "anchor": anchor,
            "shown_only": how == Compared::Shown, "flagged": flagged,
        }));
    }
    json!({
        "schema": 1, "id": entry.id, "confirms": entry.confirms,
        "references": { "baseline": references.baseline, "anchor": references.anchor },
        "flags": flags, "figures": rows,
    })
}

fn compared_markdown(compared: &Value, verdict: &str) -> String {
    let id = compared["id"].as_str().unwrap_or("?");
    let mut text = format!("# {id}: {verdict}, compared\n\n");
    if let Some(confirms) = compared["confirms"].as_str() {
        writeln!(text, "Confirms {confirms}, against its references.").expect("a String takes any text");
    }
    let references = References::of(compared);
    if references == References::default() {
        writeln!(
            text,
            "**No references**: no anchor is pinned for this run on this machine and setup, so nothing is \
             compared. Pin one within every budget (`scenarios-store.sh pin <id>`)."
        )
        .expect("a String takes any text");
    }
    let baseline = if references.baseline.is_empty() {
        format!("none yet (fewer than {BASELINE_RUNS} main-line runs that stand for their commits)")
    } else {
        references.baseline.join(", ")
    };
    writeln!(text, "- baseline: {baseline}\n- anchor: {}", references.anchor.as_deref().unwrap_or("none"))
        .expect("a String takes any text");
    let flags = compared["flags"].as_array().map_or(0, Vec::len);
    writeln!(text, "- flagged: {flags}\n\n| figure | value | baseline | anchor | |\n|---|---|---|---|---|")
        .expect("a String takes any text");
    let cell = |value: &Value| value.as_f64().map_or_else(|| "-".into(), number);
    for row in compared["figures"].as_array().into_iter().flatten() {
        let mark = if row["shown_only"] == true {
            "shown".to_owned()
        } else {
            row["flagged"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(|against| format!("**worse than the {against}**"))
                .collect::<Vec<_>>()
                .join(", ")
        };
        writeln!(
            text,
            "| {} | {} {} | {} | {} | {mark} |",
            row["figure"].as_str().unwrap_or("?"),
            cell(&row["value"]),
            row["unit"].as_str().unwrap_or(""),
            cell(&row["baseline"]),
            cell(&row["anchor"])
        )
        .expect("a String takes any text");
    }
    text
}

/// Compares the run with its references, the ones the run it confirms was compared with when it
/// confirms one, and writes the comparison into its entry, once.
pub fn compare(root: &Path, store: &Path, id: &str, out: &mut dyn Write) -> Done {
    let all = entries(store)?;
    let entry =
        all.iter().find(|entry| entry.id == id).ok_or_else(|| fail(format!("no run {id} in {}", store.display())))?;
    if !entry.valid() {
        return Ok(writeln!(out, "{id} is {}: there is nothing to compare", entry.verdict)?);
    }
    if entry.compared.is_some() {
        return Err(fail(format!("{id} is compared already, and a comparison is never written over")));
    }
    let references = match &entry.confirms {
        Some(first) => {
            let first = all.iter().find(|other| other.id == *first).ok_or_else(|| fail(format!("no run {first}")))?;
            if !entry.alike(first) {
                return Err(fail(format!(
                    "{id} ran on another setup than {}, which it confirms ({}), so it is not compared as its \
                     confirmation",
                    first.id,
                    entry.differences(first)
                )));
            }
            References::of(
                first
                    .compared
                    .as_ref()
                    .ok_or_else(|| fail(format!("{} is not compared, so it has no references", first.id)))?,
            )
        }
        None => References::chosen(entry, &all, &anchors(store)?),
    };
    let compared = comparison(&Plan::load(root)?, entry, &references, &all);
    write_json(&entry.folder.join(COMPARE_JSON), &compared)?;
    let markdown = compared_markdown(&compared, &entry.verdict);
    fs::write(entry.folder.join(COMPARE_MD), &markdown)?;
    Ok(write!(out, "{markdown}")?)
}

/// A first-parent commit of main and the paths it changed against its first parent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Commit {
    pub hash: String,
    pub paths: Vec<String>,
}

/// Whether a change to the path can move a measurement: anything but a record under `.work/` or a
/// Markdown document outside `content/` (D-XZPKTZAKR3B25SHE). The test is by exclusion, so nothing
/// that matters is missed by a list.
pub fn measurable(path: &str) -> bool {
    let record = path.starts_with(".work/");
    let document =
        Path::new(path).extension().is_some_and(|extension| extension == "md") && !path.starts_with("content/");
    !(record || document)
}

/// What the daily run owes, the first that applies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Owed {
    /// The day's runs that held the machine reached the cap.
    Capped(usize),
    /// A valid main-line run recorded but not compared: compare it, which takes no run.
    Compare(String),
    /// What only the lead or the owner can give: an anchor to compare with, or a look at a head that
    /// ran its attempts, or at a confirmation that came back void or broken or ran on another setup.
    Held(String),
    /// A valid main-line run that did not compare clean, the oldest: run its commit again, confirming
    /// it. A valid confirmation, alike, settles it; any other holds the store, so it is run once unattended.
    Confirm {
        id: String,
        commit: String,
        run: String,
    },
    /// The newest main-line run was void: run again.
    Retry,
    /// A scenario never measured on main, or one whose commits since its cursor change what it measures.
    Run(String),
    Nothing(String),
}

/// The scenarios a coverage cursor is kept for, each by a part that runs only in it: the world, and
/// the drawn parts.
const COVERED: [(&str, &str); 2] = [("world", "world"), ("the drawn parts", "frame-unsynced")];

/// What a valid main-line run that confirms none owes, if anything: its comparison, an anchor to
/// compare it with, or a confirmation, unless a valid one, alike, was made. A confirmation that came
/// back void or broken, or ran on another setup, holds the store for a person to look, as a second
/// one would spend the machine on the same doubt.
fn owes(entry: &Entry, all: &[Entry], anchors: &Anchors) -> Option<Owed> {
    if entry.compared.is_none() {
        return Some(Owed::Compare(entry.id.clone()));
    }
    let anchor = anchors.values().any(|id| *id == entry.id);
    let confirmations: Vec<&Entry> = all.iter().filter(|later| later.confirms.as_deref() == Some(&entry.id)).collect();
    if anchor || entry.clean() || confirmations.iter().any(|later| later.valid() && later.alike(entry)) {
        return None;
    }
    if let Some(last) = confirmations.last() {
        if last.valid() {
            return Some(Owed::Held(format!(
                "{0}'s confirmation {1} ran on another setup ({2}), so it neither confirms nor clears it: \
                 look at why the setups differ, then confirm {0} by hand on its own setup \
                 (MORK_SCENARIOS_CONFIRMS={0}); if that setup cannot be had again, what becomes of the flag \
                 is the owner's to say",
                entry.id,
                last.id,
                last.differences(entry)
            )));
        }
        return Some(Owed::Held(format!(
            "{}'s confirmation {} came back {}: look at it, then confirm {} by hand \
             (MORK_SCENARIOS_CONFIRMS={})",
            entry.id, last.id, last.verdict, entry.id, entry.id
        )));
    }
    if !entry.referenced() {
        // A run compared before an anchor of its setup was pinned has no flag to confirm, but a
        // breach is absolute, so it is confirmed once an anchor lets the store go on.
        if References::chosen(entry, all, anchors).anchor.is_none() {
            return Some(Owed::Held(format!(
                "{} on {} has no anchor for its setup, so {} was compared with nothing: pin one within every \
                 budget (scenarios-store.sh pin <id>)",
                entry.run, entry.machine, entry.id
            )));
        }
        if entry.verdict != FAILED {
            return None;
        }
    }
    Some(Owed::Confirm { id: entry.id.clone(), commit: entry.commit.clone(), run: entry.run.clone() })
}

/// What the store owes on `today` for main's `head`, given its anchors and the first-parent commits
/// of main since a commit (`since`).
pub fn owed(
    all: &[Entry],
    anchors: &Anchors,
    today: &str,
    head: &str,
    since: impl Fn(&str) -> Result<Vec<Commit>, Exit>,
) -> Result<Owed, Exit> {
    let spent = all.iter().filter(|entry| entry.day == today && entry.held_lock).count();
    if spent >= DAILY_CAP {
        return Ok(Owed::Capped(spent));
    }
    // A confirmation runs an older commit again, so it moves no cursor and is no retry's reason.
    let main: Vec<&Entry> = all.iter().filter(|entry| entry.kind == Kind::Main && entry.confirms.is_none()).collect();
    if let Some(owed) = main.iter().filter(|entry| entry.valid()).find_map(|entry| owes(entry, all, anchors)) {
        return Ok(owed);
    }
    let tried = main.iter().filter(|entry| entry.commit == head).count();
    let attempt = |owed: Owed| {
        if tried < ATTEMPTS {
            owed
        } else {
            Owed::Held(format!("main's head {head} was run {tried} times, as often as it may be, and still owes a run"))
        }
    };
    match main.last() {
        Some(newest) if newest.verdict == VOID => return Ok(attempt(Owed::Retry)),
        Some(newest) if newest.verdict == BROKEN && newest.commit == head => {
            return Ok(Owed::Nothing(format!("{} broke on main's head, which a fix mends, not a rerun", newest.id)));
        }
        _ => {}
    }
    for (scenario, part) in COVERED {
        let Some(cursor) = main.iter().rev().find(|entry| entry.valid() && entry.parts.iter().any(|ran| ran == part))
        else {
            return Ok(attempt(Owed::Run(format!("{scenario} has no valid main-line run"))));
        };
        let commits = since(&cursor.commit)?;
        let counted: Vec<&Commit> =
            commits.iter().filter(|commit| commit.paths.iter().any(|path| measurable(path))).collect();
        if let Some(first) = counted.first() {
            return Ok(attempt(Owed::Run(format!(
                "{} of the commits since {scenario}'s cursor {} change what it measures, {} among them",
                counted.len(),
                cursor.commit,
                first.hash
            ))));
        }
    }
    Ok(Owed::Nothing("every commit since each cursor changed only records and documents".into()))
}

/// The first-parent commits of main after `cursor` up to `head`, in the checkout at `root`, each with
/// the paths it changed against its first parent.
fn first_parent(root: &Path, cursor: &str, head: &str) -> Result<Vec<Commit>, Exit> {
    let range = format!("{cursor}..{head}");
    let what = format!("the commits {range} cannot be listed");
    let log = identity::read(
        identity::git(root).args([
            "log",
            "--first-parent",
            "--diff-merges=first-parent",
            "--name-only",
            "--format=%x00%H",
            &range,
        ]),
        &what,
    )?;
    Ok(log
        .split('\0')
        .filter_map(|commit| {
            let mut lines = commit.lines().filter(|line| !line.is_empty());
            Some(Commit { hash: lines.next()?.to_owned(), paths: lines.map(str::to_owned).collect() })
        })
        .collect())
}

/// Says what the daily run owes on main's head, `head` in the checkout at `root`, as one line: `capped`,
/// `compare <id>`, `held`, `confirm <id> <commit> <run>`, `retry`, `run` or `skip`, each but compare
/// and confirm with why after a colon.
pub fn due(root: &Path, store: &Path, head: &str, out: &mut dyn Write) -> Done {
    let all = entries(store)?;
    let (today, _) = utc(SystemTime::now());
    match owed(&all, &anchors(store)?, &today, head, |cursor| first_parent(root, cursor, head))? {
        Owed::Capped(spent) => writeln!(out, "capped: {spent} runs today held the machine, of {DAILY_CAP}")?,
        Owed::Compare(id) => writeln!(out, "compare {id}")?,
        Owed::Held(why) => writeln!(out, "held: {why}")?,
        Owed::Confirm { id, commit, run } => writeln!(out, "confirm {id} {commit} {run}")?,
        Owed::Retry => writeln!(out, "retry: the newest main-line run was void")?,
        Owed::Run(why) => writeln!(out, "run: {why}")?,
        Owed::Nothing(why) => writeln!(out, "skip: {why}")?,
    }
    Ok(())
}

/// How far each budget is from its figures over the last `runs` main-line runs that stand for their
/// commits, of each run on each machine and setup apart, as runs of two setups are not compared (a change
/// of ground among them): the share of the budget the worst figure took, latest,
/// median, worst, and the median of the older half against the newer, the evidence for proposing to
/// move a budget (D-XZPKTZAKR3B25SHE). The owner rules.
pub fn headroom(store: &Path, runs: usize, out: &mut dyn Write) -> Done {
    let (all, anchors) = (entries(store)?, anchors(store)?);
    let mut taken: BTreeMap<(String, String), Vec<f64>> = BTreeMap::new();
    let mut counted: BTreeMap<String, usize> = BTreeMap::new();
    // Each setup met, newest first, with the name its rows go under.
    let mut setups: Vec<(&Entry, String)> = Vec::new();
    for entry in all.iter().rev().filter(|entry| stands(entry, &all, &anchors)) {
        let of = if let Some((_, of)) = setups.iter().find(|(other, _)| other.alike(entry)) {
            of.clone()
        } else {
            let mut of = format!("{} on {}, ground {}", entry.run, entry.machine, entry.ground());
            let alike_in_name = setups.iter().filter(|(_, other)| other.split(" (").next() == Some(&of)).count();
            if alike_in_name > 0 {
                let _ = write!(of, " (setup {})", alike_in_name + 1);
            }
            setups.push((entry, of.clone()));
            of
        };
        let count = counted.entry(of.clone()).or_default();
        if *count == runs {
            continue;
        }
        *count += 1;
        for budget in entry.report.as_ref().and_then(|report| report["budgets"].as_array()).into_iter().flatten() {
            let kpi = budget["kpi"].as_str().unwrap_or("?").to_owned();
            // A budget of none has no share to take: its worst figure is said as it is.
            let share = share_taken(budget).unwrap_or_else(|| {
                budget["figures"]
                    .as_object()
                    .into_iter()
                    .flatten()
                    .filter_map(|(_, value)| value.as_f64())
                    .fold(0.0, f64::max)
            });
            // Read newest first; said oldest first.
            taken.entry((of.clone(), kpi)).or_default().insert(0, share);
        }
    }
    writeln!(
        out,
        "Over the last {runs} main-line runs that stand for their commits, of each run on each machine and setup, the newest setup first; % of \
         the budget taken (a budget of 0: the worst count)\n"
    )?;
    writeln!(
        out,
        "| run | budget | runs | latest | median | worst | older half → newer half |\n|---|---|---|---|---|---|---|"
    )?;
    let said = |value: Option<f64>| value.map_or_else(|| "-".into(), |value| format!("{value:.0}"));
    for ((of, kpi), shares) in &taken {
        let half = shares.len() / 2;
        writeln!(
            out,
            "| {of} | {kpi} | {} | {} | {} | {} | {} → {} |",
            shares.len(),
            said(shares.last().copied()),
            said(median(shares.clone())),
            said(shares.iter().copied().reduce(f64::max)),
            said(median(shares[..half].to_vec())),
            said(median(shares[half..].to_vec()))
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenarios::tests::{plan, world_log};
    use crate::stamp::tests::{good, work};
    use crate::trial::plan::Part;
    use std::time::Duration;

    /// A moment `seconds` into 1970, which no clock read gives.
    // wall: synthetic
    fn at(seconds: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(seconds)
    }

    #[test]
    fn a_moment_reads_as_its_utc_day() {
        assert_eq!(utc(at(0)), ("1970-01-01".into(), "19700101T000000Z".into()));
        assert_eq!(utc(at(1_796_947_200 + 3723)), ("2026-12-11".into(), "20261211T010203Z".into()));
        assert_eq!(utc(at(951_782_400)), ("2000-02-29".into(), "20000229T000000Z".into()));
    }

    #[test]
    fn records_and_documents_alone_move_no_measurement() {
        for path in [".work/slice/x/STATE.md", "AGENTS.md", "docs/a.md", ".work/decisions/D.md"] {
            assert!(!measurable(path), "{path}");
        }
        for path in ["content/sets/a.md", "server/src/lib.rs", "Cargo.lock", ".github/workflows/ci.yml", "scripts/x.sh"]
        {
            assert!(measurable(path), "{path}");
        }
    }

    /// The machine the tests' runs are recorded on.
    const MACHINE: &str = "measured-host";

    /// A deploy's logs of a scenario-world run that ended with `status`, judged with a tick p99 of
    /// `tick`, as deploy.sh brings them back, built from a checkout with `changes`.
    fn logs_of(work: &Path, status: u8, tick: Option<u64>, commit: &str, changes: &str) -> PathBuf {
        let logs = work.join("deploy").join("scenario-world");
        let _ = fs::remove_dir_all(&logs);
        fs::create_dir_all(logs.join("run")).unwrap();
        fs::write(logs.join("status"), format!("{status}\n")).unwrap();
        fs::write(logs.join("provenance"), format!("commit {commit}\nchanges {changes}\nname {commit}\n")).unwrap();
        fs::write(logs.join("run/shot.png"), "an image").unwrap();
        if let Some(tick) = tick {
            fs::write(logs.join("run/world.stamp"), good().replace("host test", &format!("host {MACHINE}"))).unwrap();
            let judged = super::super::judged(&plan(), &[Part::World], |_| Ok(world_log(tick, 0, 80))).unwrap();
            let report = super::super::report(&plan(), "scenario-world", &json!({}), &judged);
            write_json(&logs.join("run").join(super::super::REPORT_JSON), &report).unwrap();
        }
        logs
    }

    fn logs(work: &Path, status: u8, tick: Option<u64>, commit: &str) -> PathBuf {
        logs_of(work, status, tick, commit, "clean")
    }

    fn recorded(store: &Path, logs: &Path, kind: Kind, confirms: Option<&str>, seconds: u64) -> Result<String, Exit> {
        let mut out = Vec::new();
        record_at(logs, store, kind, confirms, at(1_796_947_200 + seconds), &mut out)?;
        Ok(String::from_utf8(out).unwrap().trim().to_owned())
    }

    #[test]
    fn a_run_is_recorded_once_with_its_verdict_logs_and_kind() {
        let work = work("store-record");
        let store = work.join("store");
        assert!(new_folder(&store, "missing").is_err());
        fs::create_dir(&store).unwrap();
        let id = recorded(&store, &logs(&work, 0, Some(500), "c1"), Kind::Main, None, 0).unwrap();
        assert_eq!(id, "20261211T000000Z-scenario-world");
        let entry = Entry::load(&store.join(RUNS).join(&id)).unwrap();
        assert_eq!((entry.verdict.as_str(), entry.machine.as_str(), entry.commit.as_str()), (PASSED, MACHINE, "c1"));
        assert_eq!((entry.name.as_str(), entry.changes.as_str()), ("c1", "clean"));
        assert!(entry.held_lock && entry.report.is_some());
        assert!(entry.folder.join("logs/run/world.stamp").is_file());
        assert!(!entry.folder.join("logs/run/shot.png").exists(), "the shots stay out of the store");
        let again = recorded(&store, &logs(&work, 0, Some(500), "c1"), Kind::Main, None, 0).unwrap();
        assert_eq!(again, "20261211T000000Z-scenario-world-2", "in the same second, never written over");

        let dirty = logs_of(&work, 0, Some(500), "c1", "a1b2c3");
        assert!(recorded(&store, &dirty, Kind::Main, None, 30).unwrap_err().said.unwrap().contains("clean build"));
        assert!(recorded(&store, &dirty, Kind::Branch, None, 30).is_ok(), "a unit's claim may have changes");

        let void = recorded(&store, &logs(&work, 3, None, "c2"), Kind::Main, None, 60).unwrap();
        let void = Entry::load(&store.join(RUNS).join(void)).unwrap();
        assert_eq!((void.verdict.as_str(), void.held_lock), (VOID, false), "void in its wait, before any stamp");
        let failed = recorded(&store, &logs(&work, 1, Some(9000), "c3"), Kind::Branch, None, 120).unwrap();
        assert_eq!(Entry::load(&store.join(RUNS).join(failed)).unwrap().verdict, FAILED);
        let broken = recorded(&store, &logs(&work, 101, None, "c4"), Kind::Bisect, None, 180).unwrap();
        assert_eq!(Entry::load(&store.join(RUNS).join(broken)).unwrap().verdict, BROKEN);
        assert!(recorded(&store, &logs(&work, 0, None, "c5"), Kind::Main, None, 240).is_err(), "passed unjudged");
        assert!(
            recorded(&store, &logs(&work, 0, Some(500), "c9"), Kind::Main, Some(&id), 300).is_err(),
            "another commit"
        );
    }

    #[test]
    fn a_flagged_run_is_confirmed_against_the_references_it_was_compared_with() {
        let work = work("store-compare");
        let store = work.join("store");
        fs::create_dir(&store).unwrap();
        let plan = plan();
        let compare = |id: &str| {
            let all = entries(&store).unwrap();
            let entry = all.iter().find(|entry| entry.id == id).unwrap();
            let references = match &entry.confirms {
                Some(first) => {
                    References::of(all.iter().find(|other| other.id == *first).unwrap().compared.as_ref().unwrap())
                }
                None => References::chosen(entry, &all, &anchors(&store).unwrap()),
            };
            let compared = comparison(&plan, entry, &references, &all);
            write_json(&entry.folder.join(COMPARE_JSON), &compared).unwrap();
            compared
        };
        let owed_on = |today: &str| {
            owed(&entries(&store).unwrap(), &anchors(&store).unwrap(), today, "c2", |_| Ok(Vec::new())).unwrap()
        };
        let anchor = recorded(&store, &logs(&work, 0, Some(500), "c0"), Kind::Main, None, 0).unwrap();
        assert_eq!(owed_on("2026-12-12"), Owed::Compare(anchor.clone()), "a run is compared before anything else");
        assert_eq!(compare(&anchor)["references"], json!({ "baseline": [], "anchor": null }));
        assert!(
            matches!(owed_on("2026-12-12"), Owed::Held(why) if why.contains("no anchor")),
            "a run compared with nothing stands for nothing until an anchor is pinned"
        );
        assert!(
            pin(
                &store,
                &recorded(&store, &logs(&work, 1, Some(9000), "c0"), Kind::Branch, None, 1).unwrap(),
                &mut Vec::new()
            )
            .is_err(),
            "over a budget"
        );
        pin(&store, &anchor, &mut Vec::new()).unwrap();
        for run in 1..=5 {
            let id = recorded(&store, &logs(&work, 0, Some(500 + run), "c1"), Kind::Main, None, run * 60).unwrap();
            assert_eq!(compare(&id)["flags"], json!([]));
        }
        let slower = recorded(&store, &logs(&work, 0, Some(560), "c2"), Kind::Main, None, 600).unwrap();
        let compared = compare(&slower);
        assert_eq!(compared["references"]["baseline"].as_array().unwrap().len(), 5);
        let flagged: Vec<&str> =
            compared["flags"].as_array().unwrap().iter().filter_map(|flag| flag["against"].as_str()).collect();
        assert_eq!(flagged, ["baseline", "anchor"], "560 us against 503 and 500, past 10 %");
        let anchors = anchors(&store).unwrap();
        let all = entries(&store).unwrap();
        assert!(!stands(all.last().unwrap(), &all, &anchors), "a flagged run stands for nothing unconfirmed");
        assert_eq!(owed_on("2026-12-11"), Owed::Capped(8));
        assert_eq!(
            owed_on("2026-12-12"),
            Owed::Confirm { id: slower.clone(), commit: "c2".into(), run: "scenario-world".into() }
        );

        // The confirming run is compared with the same references, though the store has grown, and
        // stands for the commit in the flagged run's place.
        let confirming = recorded(&store, &logs(&work, 0, Some(560), "c2"), Kind::Main, Some(&slower), 660).unwrap();
        assert_eq!(compare(&confirming)["references"], compared["references"]);
        let all = entries(&store).unwrap();
        assert!(
            stands(all.last().unwrap(), &all, &anchors) && !stands(&all[all.len() - 2], &all, &anchors),
            "the commit counts once"
        );
        assert!(matches!(owed_on("2026-12-12"), Owed::Run(why) if why.starts_with("the drawn parts")));
    }

    /// A main-line run of commit `c1` that took `tick` on `governor`.
    fn governed(work: &Path, tick: u64, governor: &str, confirms: Option<&str>, seconds: u64) -> String {
        let logs = logs(work, 0, Some(tick), "c1");
        let file = logs.join("run").join(super::super::REPORT_JSON);
        let mut report = read_json(&file).unwrap().unwrap();
        report["stamps"] = json!({ "world": { "governor": governor } });
        write_json(&file, &report).unwrap();
        recorded(&work.join("store"), &logs, Kind::Main, confirms, seconds).unwrap()
    }

    fn compared(store: &Path, id: &str) -> Result<(), Exit> {
        super::compare(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."), store, id, &mut Vec::new())
    }

    /// A store whose anchor and flagged run are on powersave; their ids.
    fn flagged_on_powersave(work: &Path) -> (PathBuf, String, String) {
        let store = work.join("store");
        fs::create_dir(&store).unwrap();
        let anchor = governed(work, 500, "powersave", None, 0);
        pin(&store, &anchor, &mut Vec::new()).unwrap();
        compared(&store, &anchor).unwrap();
        let flagged = governed(work, 600, "powersave", None, 60);
        compared(&store, &flagged).unwrap();
        (store, anchor, flagged)
    }

    /// A run of the store's whose stamps say `ground`, or none as an entry from before it has.
    fn grounded(work: &Path, tick: u64, ground: Option<&str>, seconds: u64) -> String {
        let logs = logs(work, 0, Some(tick), "c1");
        let file = logs.join("run").join(super::super::REPORT_JSON);
        let mut report = read_json(&file).unwrap().unwrap();
        report["stamps"] = match ground {
            Some(ground) => json!({ "world": { "governor": "governor performance", "ground": ground } }),
            None => json!({ "world": { "governor": "governor performance" } }),
        };
        write_json(&file, &report).unwrap();
        recorded(&work.join("store"), &logs, Kind::Main, None, seconds).unwrap()
    }

    #[test]
    fn a_run_on_other_ground_is_neither_reference_nor_in_the_same_headroom() {
        let work = work("store-ground");
        let store = work.join("store");
        fs::create_dir(&store).unwrap();
        let before = grounded(&work, 500, None, 0);
        pin(&store, &before, &mut Vec::new()).unwrap();
        compared(&store, &before).unwrap();
        let load = |id: &str| Entry::load(&store.join(RUNS).join(id)).unwrap();
        // A second on the old ground, which compares clean and so stands for its commit beside the anchor.
        compared(&store, &grounded(&work, 500, None, 30)).unwrap();

        // The first run on the new ground has nothing to be compared with, anchored as the old is.
        let first = grounded(&work, 500, Some("facets"), 60);
        compared(&store, &first).unwrap();
        assert!(!load(&first).referenced());
        assert_eq!(load(&first).differences(&load(&before)), "world ground facets, not none");
        // The second names the first, once that is pinned.
        pin(&store, &first, &mut Vec::new()).unwrap();
        let second = grounded(&work, 500, Some("facets"), 120);
        compared(&store, &second).unwrap();
        let compared_with = References::of(load(&second).compared.as_ref().unwrap());
        assert_eq!(compared_with.anchor, Some(first));

        let mut out = Vec::new();
        headroom(&store, 8, &mut out).unwrap();
        let said = String::from_utf8(out).unwrap();
        for rows in ["ground facets |", "ground not said |"] {
            assert!(said.contains(&format!("scenario-world on {MACHINE}, {rows}")), "{said}");
        }
    }

    fn owed_in(store: &Path) -> Owed {
        owed(&entries(store).unwrap(), &anchors(store).unwrap(), "2026-12-12", "c1", |_| Ok(Vec::new())).unwrap()
    }

    fn stands_in(store: &Path, id: &str) -> bool {
        let all = entries(store).unwrap();
        stands(all.iter().find(|entry| entry.id == id).unwrap(), &all, &anchors(store).unwrap())
    }

    #[test]
    fn a_confirmation_on_the_same_governor_settles_the_flag_and_stands_for_the_commit() {
        let work = work("store-confirm-alike");
        let (store, _, flagged) = flagged_on_powersave(&work);
        assert!(matches!(owed_in(&store), Owed::Confirm { .. }));
        let same = governed(&work, 600, "powersave", Some(&flagged), 120);
        compared(&store, &same).unwrap();
        assert!(matches!(owed_in(&store), Owed::Run(why) if why.starts_with("the drawn parts")));
        assert!(stands_in(&store, &same));
    }

    #[test]
    fn a_confirmation_on_another_governor_is_refused_by_compare_with_how_it_differs() {
        let work = work("store-confirm-refused");
        let (store, _, flagged) = flagged_on_powersave(&work);
        let other = governed(&work, 400, "performance", Some(&flagged), 120);
        let why = compared(&store, &other).unwrap_err().said.unwrap();
        assert!(why.contains("another setup") && why.contains("world governor performance, not powersave"), "{why}");
        assert!(!store.join(RUNS).join(&other).join(COMPARE_JSON).exists());
    }

    #[test]
    fn a_confirmation_on_another_governor_neither_settles_the_flag_nor_stands() {
        let work = work("store-confirm-unsettled");
        let (store, anchor, flagged) = flagged_on_powersave(&work);
        let other = governed(&work, 400, "performance", Some(&flagged), 120);
        // As a confirmed commit's older harness would leave it, which compared across setups.
        let clean = json!({ "flags": [], "references": { "baseline": [], "anchor": anchor } });
        write_json(&store.join(RUNS).join(&other).join(COMPARE_JSON), &clean).unwrap();
        assert!(!stands_in(&store, &other));
        let owed = owed_in(&store);
        assert!(
            matches!(&owed, Owed::Held(why) if why.contains(&other) && why.contains("world governor performance")),
            "{owed:?}"
        );
        let same = governed(&work, 600, "powersave", Some(&flagged), 180);
        compared(&store, &same).unwrap();
        assert!(matches!(owed_in(&store), Owed::Run(_)), "one on its own setup settles it after all");
    }

    #[test]
    fn a_confirmation_that_comes_back_void_or_broken_holds_the_store_for_a_look() {
        let work = work("store-confirm-void");
        let store = work.join("store");
        fs::create_dir(&store).unwrap();
        let anchors = Anchors::new();
        let flagged = recorded(&store, &logs(&work, 0, Some(500), "c1"), Kind::Main, None, 0).unwrap();
        let flags =
            json!({ "flags": [{ "figure": "walk.tick.cpu.p99" }], "references": { "baseline": [], "anchor": "a" } });
        write_json(&store.join(RUNS).join(&flagged).join(COMPARE_JSON), &flags).unwrap();
        let owed_now = || owed(&entries(&store).unwrap(), &anchors, "2026-12-11", "c1", |_| Ok(Vec::new())).unwrap();
        assert!(matches!(owed_now(), Owed::Confirm { .. }));
        let void = recorded(&store, &logs(&work, 3, None, "c1"), Kind::Main, Some(&flagged), 60).unwrap();
        assert!(
            matches!(owed_now(), Owed::Held(why) if why.contains(&void) && why.contains("came back void")),
            "a void confirmation neither confirms nor clears, and is not run again unattended"
        );
        let broken = recorded(&store, &logs(&work, 101, None, "c1"), Kind::Main, Some(&flagged), 120).unwrap();
        assert!(matches!(owed_now(), Owed::Held(why) if why.contains(&broken) && why.contains("came back broken")));
        let all = entries(&store).unwrap();
        assert!(!stands(&all[0], &all, &anchors), "a run its confirmation did not measure stays out of every baseline");
        recorded(&store, &logs(&work, 0, Some(500), "c1"), Kind::Main, Some(&flagged), 180).unwrap();
        assert!(
            matches!(owed_now(), Owed::Run(why) if why.starts_with("the drawn parts")),
            "a valid confirmation, made by hand, settles it"
        );
    }

    #[test]
    fn a_breach_compared_before_any_anchor_is_confirmed_once_one_is_pinned() {
        let work = work("store-breach-unanchored");
        let store = work.join("store");
        fs::create_dir(&store).unwrap();
        let anchor = recorded(&store, &logs(&work, 0, Some(500), "c0"), Kind::Main, None, 0).unwrap();
        let breach = recorded(&store, &logs(&work, 1, Some(9000), "c1"), Kind::Main, None, 60).unwrap();
        let unreferenced = json!({ "flags": [], "references": { "baseline": [], "anchor": null } });
        for id in [&anchor, &breach] {
            write_json(&store.join(RUNS).join(id).join(COMPARE_JSON), &unreferenced).unwrap();
        }
        let owed_now = || {
            owed(&entries(&store).unwrap(), &anchors(&store).unwrap(), "2026-12-11", "c1", |_| Ok(Vec::new())).unwrap()
        };
        assert!(matches!(owed_now(), Owed::Held(why) if why.contains("no anchor")));
        pin(&store, &anchor, &mut Vec::new()).unwrap();
        assert_eq!(owed_now(), Owed::Confirm { id: breach, commit: "c1".into(), run: "scenario-world".into() });
    }

    #[test]
    fn a_count_that_is_none_when_healthy_is_flagged_only_past_an_allowance_and_a_span_timed_once_never() {
        let plan = plan();
        assert_eq!(compared_as(&plan, "walk.missed_ticks", "ticks"), Compared::Allowance(1.0));
        assert_eq!(compared_as(&plan, "walk.ticks", "ticks"), Compared::Shown);
        assert_eq!(compared_as(&plan, "viewer.join_to_playable", "s"), Compared::Shown);
        assert_eq!(compared_as(&plan, "phase.walk.seconds", "s"), Compared::Shown);
        assert_eq!(compared_as(&plan, "walk.tick.cpu.p99", "us"), Compared::Share(0.10));
        assert_eq!(compared_as(&plan, "server.block", "bytes"), Compared::Share(0.05));
        assert!(!worse(Compared::Allowance(1.0), 1.0, 0.0), "one missed tick is no regression");
        assert!(worse(Compared::Allowance(1.0), 2.0, 0.0));
        assert!(!worse(Compared::Share(0.10), 110.0, 100.0));
        assert!(worse(Compared::Share(0.10), 110.5, 100.0));
    }

    fn main_run(id: &str, verdict: &str, commit: &str, parts: &[&str], day: &str, held_lock: bool) -> Entry {
        Entry {
            id: id.into(),
            run: "scenarios".into(),
            kind: Kind::Main,
            confirms: None,
            day: day.into(),
            verdict: verdict.into(),
            held_lock,
            machine: MACHINE.into(),
            commit: commit.into(),
            name: commit.into(),
            changes: "clean".into(),
            parts: parts.iter().map(|part| (*part).to_owned()).collect(),
            folder: PathBuf::new(),
            report: None,
            compared: Some(json!({ "flags": [], "references": { "baseline": [], "anchor": "0" } })),
        }
    }

    fn owed_by(all: &[Entry], today: &str, head: &str, changed: &[&str]) -> Owed {
        let since = |_: &str| {
            Ok(vec![Commit { hash: head.into(), paths: changed.iter().map(|path| (*path).to_owned()).collect() }])
        };
        owed(all, &Anchors::new(), today, head, since).unwrap()
    }

    #[test]
    fn the_day_is_skipped_only_when_every_cursor_is_covered_and_nothing_is_owed() {
        let both = Part::ALL.map(Part::name);
        let (docs, code) = (&[".work/x/STATE.md", "AGENTS.md"][..], &["AGENTS.md", "core/src/lib.rs"][..]);
        let covered = vec![main_run("1", PASSED, "a", &both, "2026-12-10", true)];
        assert!(matches!(owed_by(&covered, "2026-12-11", "b", docs), Owed::Nothing(_)));
        assert!(matches!(owed_by(&covered, "2026-12-11", "b", code), Owed::Run(why) if why.contains("b among them")));

        let mut voided = covered.clone();
        voided.push(main_run("2", VOID, "b", &both, "2026-12-11", true));
        assert_eq!(owed_by(&voided, "2026-12-11", "b", docs), Owed::Retry);

        let mut broken = covered.clone();
        broken.push(main_run("2", BROKEN, "b", &both, "2026-12-11", true));
        assert!(matches!(owed_by(&broken, "2026-12-11", "b", code), Owed::Nothing(why) if why.contains("a fix")));
        assert!(matches!(owed_by(&broken, "2026-12-11", "c", code), Owed::Run(_)), "the fix merged");

        let world_only = vec![main_run("1", PASSED, "a", &["world"], "2026-12-10", true)];
        assert!(
            matches!(owed_by(&world_only, "2026-12-11", "b", docs), Owed::Run(why) if why.starts_with("the drawn parts"))
        );

        let full: Vec<Entry> = (0..4).map(|n| main_run(&n.to_string(), VOID, "a", &both, "2026-12-11", true)).collect();
        assert_eq!(owed_by(&full, "2026-12-11", "b", docs), Owed::Capped(4));
        let waited: Vec<Entry> =
            (0..2).map(|n| main_run(&n.to_string(), VOID, "b", &both, "2026-12-11", false)).collect();
        assert_eq!(
            owed_by(&waited, "2026-12-11", "b", docs),
            Owed::Retry,
            "a void wait for a quiet machine spent nothing"
        );
        let tried: Vec<Entry> =
            (0..ATTEMPTS).map(|n| main_run(&n.to_string(), VOID, "b", &both, "2026-12-12", false)).collect();
        assert!(
            matches!(owed_by(&tried, "2026-12-12", "b", docs), Owed::Held(why) if why.contains("3 times")),
            "a head is run so many times, however long the machine stays busy"
        );
    }
}
