//! The results store of the measured scenarios (the owner's answer: a `scenarios/` folder in the dert
//! shelf, a git repository kept in sync with its origin; host config names it, as `MORK_SCENARIOS_STORE`).
//! Each run is an entry of its own under `runs/<id>/`, never written over: its report, its stamps and
//! logs, its kind (a main-line run, a branch's claim, a bisect's midpoint) and its comparison, which is
//! written once. Void runs are recorded too, as void, so the store shows what the machine was spent on.
//!
//! What the store owes is read from its entries alone: each scenario's coverage cursor (its last valid
//! main-line run), the void retries and the confirmations outstanding, and the day's runs against the
//! cap (`due`); and how far each budget is from its figures over the runs (`headroom`).

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use super::{FAILED, PASSED, parts, share_taken};
use crate::trial::plan::{Part, Plan};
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
/// The valid runs a baseline is the median of; the anchor stands alone until there are as many.
const BASELINE_RUNS: usize = 5;
/// Runs of the scenarios a day on the reference machine that held its lock (owner question 6).
const DAILY_CAP: usize = 4;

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
            "commit": self.commit, "parts": self.parts,
        })
    }

    /// Whether it measured: judged, passing or failing its budgets.
    pub fn valid(&self) -> bool {
        self.verdict == PASSED || self.verdict == FAILED
    }

    fn flags(&self) -> usize {
        self.compared.as_ref().and_then(|compared| compared["flags"].as_array()).map_or(0, Vec::len)
    }

    /// The figure's value in its report, if it gives it.
    fn figure(&self, name: &str) -> Option<f64> {
        self.report.as_ref()?["figures"][name]["value"].as_f64()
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

/// Whether a valid run needs no further run of its commit: one compared with no flag and no breach,
/// a confirming run once compared, or one a later run confirmed. A run still unconfirmed enters no
/// baseline, and the daily run owes its confirmation.
pub fn settled(entry: &Entry, all: &[Entry]) -> bool {
    let confirmed = all.iter().any(|later| later.confirms.as_deref() == Some(&entry.id) && later.valid());
    let clean =
        entry.compared.is_some() && (entry.confirms.is_some() || (entry.flags() == 0 && entry.verdict == PASSED));
    entry.valid() && (confirmed || clean)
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
    let commit = stamp::part(&provenance, "commit")?;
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
    let id = format!("{moment}-{run}");
    let folder = store.join(RUNS).join(&id);
    fs::create_dir_all(store.join(RUNS))?;
    fs::create_dir(&folder).map_err(|error| {
        fail(format!("{} cannot be made, and an entry is never written over: {error}", folder.display()))
    })?;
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

/// The file that names the anchor of a run on a machine.
fn anchor_file(store: &Path, run: &str, machine: &str) -> PathBuf {
    store.join(ANCHORS).join(format!("{run}@{machine}"))
}

/// Pins the run as the anchor of its run's comparisons on its machine, which only the lead or the
/// owner moves.
pub fn pin(store: &Path, id: &str, out: &mut dyn Write) -> Done {
    let entry = Entry::load(&store.join(RUNS).join(id))?;
    if !entry.valid() {
        return Err(fail(format!("{id} is {}, and only a valid run anchors", entry.verdict)));
    }
    fs::create_dir_all(store.join(ANCHORS))?;
    fs::write(anchor_file(store, &entry.run, &entry.machine), format!("{id}\n"))?;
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

    /// The references of a run not confirming another: the last valid, settled main-line runs of the
    /// same run on the same machine before it, when there are enough, and the anchor.
    fn chosen(store: &Path, entry: &Entry, all: &[Entry]) -> Self {
        let earlier: Vec<&Entry> = all
            .iter()
            .filter(|other| other.id < entry.id && other.kind == Kind::Main && other.run == entry.run)
            .filter(|other| other.machine == entry.machine && settled(other, all))
            .collect();
        let baseline = if earlier.len() < BASELINE_RUNS {
            Vec::new()
        } else {
            earlier[earlier.len() - BASELINE_RUNS..].iter().map(|other| other.id.clone()).collect()
        };
        let anchor = fs::read_to_string(anchor_file(store, &entry.run, &entry.machine))
            .ok()
            .map(|id| id.trim().to_owned())
            .filter(|id| *id != entry.id);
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

/// How the figure is compared: 10 % for a time or a rate, 5 % for bytes, an allowance of one for a
/// count that is none when healthy (a budget of 0 holds it), as 5 % of 0 is 0. A join is one sample
/// a run, which cannot tell a change from noise, so it is shown; so is any other count.
fn compared_as(plan: &Plan, name: &str, unit: &str) -> Compared {
    let held_by = |kpi: &str| plan.budget_of(kpi).is_some_and(|budget| budget.holds(name));
    if held_by("join") || Part::ALL.iter().any(|part| name == format!("{}.join", part.name())) {
        return Compared::Shown;
    }
    match unit {
        "us" | "s" | "kbit/s" => Compared::Share(0.10),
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
    let baseline = if references.baseline.is_empty() {
        format!("none yet (fewer than {BASELINE_RUNS} settled main-line runs)")
    } else {
        references.baseline.join(", ")
    };
    writeln!(text, "- baseline: {baseline}\n- anchor: {}", references.anchor.as_deref().unwrap_or("none pinned"))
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
            References::of(
                first
                    .compared
                    .as_ref()
                    .ok_or_else(|| fail(format!("{} is not compared, so it has no references", first.id)))?,
            )
        }
        None => References::chosen(store, entry, &all),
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
    /// A valid main-line run unconfirmed, the oldest: run its commit again, confirming it.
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
/// the drawn pair.
const COVERED: [(&str, &str); 2] = [("world", "world"), ("the drawn pair", "frame-unsynced")];

/// What the store owes on `today` for main's `head`, given the first-parent commits of main since a
/// commit (`since`).
pub fn owed(
    all: &[Entry],
    today: &str,
    head: &str,
    since: impl Fn(&str) -> Result<Vec<Commit>, Exit>,
) -> Result<Owed, Exit> {
    let spent = all.iter().filter(|entry| entry.day == today && entry.held_lock).count();
    if spent >= DAILY_CAP {
        return Ok(Owed::Capped(spent));
    }
    let main: Vec<&Entry> = all.iter().filter(|entry| entry.kind == Kind::Main).collect();
    if let Some(first) = main.iter().find(|entry| entry.valid() && !settled(entry, all)) {
        return Ok(Owed::Confirm { id: first.id.clone(), commit: first.commit.clone(), run: first.run.clone() });
    }
    match main.last() {
        Some(newest) if newest.verdict == VOID => return Ok(Owed::Retry),
        Some(newest) if newest.verdict == BROKEN && newest.commit == head => {
            return Ok(Owed::Nothing(format!("{} broke on main's head, which a fix mends, not a rerun", newest.id)));
        }
        _ => {}
    }
    for (scenario, part) in COVERED {
        let Some(cursor) = main.iter().rev().find(|entry| entry.valid() && entry.parts.iter().any(|ran| ran == part))
        else {
            return Ok(Owed::Run(format!("{scenario} has no valid main-line run")));
        };
        let commits = since(&cursor.commit)?;
        let counted: Vec<&Commit> =
            commits.iter().filter(|commit| commit.paths.iter().any(|path| measurable(path))).collect();
        if let Some(first) = counted.first() {
            return Ok(Owed::Run(format!(
                "{} of the commits since {scenario}'s cursor {} change what it measures, {} among them",
                counted.len(),
                cursor.commit,
                first.hash
            )));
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
/// `confirm <id> <commit> <run>`, `retry`, `run` or `skip`, each but confirm with why after a colon.
pub fn due(root: &Path, store: &Path, head: &str, out: &mut dyn Write) -> Done {
    let all = entries(store)?;
    let (today, _) = utc(SystemTime::now());
    match owed(&all, &today, head, |cursor| first_parent(root, cursor, head))? {
        Owed::Capped(spent) => writeln!(out, "capped: {spent} runs today held the machine, of {DAILY_CAP}")?,
        Owed::Confirm { id, commit, run } => writeln!(out, "confirm {id} {commit} {run}")?,
        Owed::Retry => writeln!(out, "retry: the newest main-line run was void")?,
        Owed::Run(why) => writeln!(out, "run: {why}")?,
        Owed::Nothing(why) => writeln!(out, "skip: {why}")?,
    }
    Ok(())
}

/// How far each budget is from its figures over the last `runs` valid, settled main-line runs: the
/// share of the budget the worst figure took, latest, median, worst, and the median of the older half
/// against the newer, the evidence for proposing to move a budget (B-6CKU3HWAWI3IKXAE). The owner rules.
pub fn headroom(store: &Path, runs: usize, out: &mut dyn Write) -> Done {
    let all = entries(store)?;
    let chosen: Vec<&Entry> = all.iter().filter(|entry| entry.kind == Kind::Main && settled(entry, &all)).collect();
    let chosen = &chosen[chosen.len().saturating_sub(runs)..];
    let mut taken: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    for entry in chosen {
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
            taken.entry(kpi).or_default().push(share);
        }
    }
    writeln!(
        out,
        "Over the last {} settled main-line runs; % of the budget taken (a budget of 0: the worst count)\n",
        chosen.len()
    )?;
    writeln!(out, "| budget | runs | latest | median | worst | older half → newer half |\n|---|---|---|---|---|---|")?;
    let said = |value: Option<f64>| value.map_or_else(|| "-".into(), |value| format!("{value:.0}"));
    for (kpi, shares) in &taken {
        let half = shares.len() / 2;
        writeln!(
            out,
            "| {kpi} | {} | {} | {} | {} | {} → {} |",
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

    /// A deploy's logs of a scenario-world run that ended with `status`, judged with a tick p99 of
    /// `tick`, as deploy.sh brings them back.
    fn logs(work: &Path, status: u8, tick: Option<u64>, commit: &str) -> PathBuf {
        let logs = work.join("deploy").join("scenario-world");
        let _ = fs::remove_dir_all(&logs);
        fs::create_dir_all(logs.join("run")).unwrap();
        fs::write(logs.join("status"), format!("{status}\n")).unwrap();
        fs::write(logs.join("provenance"), format!("commit {commit}\nname {commit}\n")).unwrap();
        fs::write(logs.join("run/shot.png"), "an image").unwrap();
        if let Some(tick) = tick {
            fs::write(logs.join("run/world.stamp"), good().replace("host test", "host rob1")).unwrap();
            let judged = super::super::judged(&plan(), &[Part::World], |_| Ok(world_log(tick, 0, 80))).unwrap();
            let report = super::super::report(&plan(), "scenario-world", &json!({}), &judged);
            write_json(&logs.join("run").join(super::super::REPORT_JSON), &report).unwrap();
        }
        logs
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
        let id = recorded(&store, &logs(&work, 0, Some(500), "c1"), Kind::Main, None, 0).unwrap();
        assert_eq!(id, "20261211T000000Z-scenario-world");
        let entry = Entry::load(&store.join(RUNS).join(&id)).unwrap();
        assert_eq!((entry.verdict.as_str(), entry.machine.as_str(), entry.commit.as_str()), (PASSED, "rob1", "c1"));
        assert!(entry.held_lock && entry.report.is_some());
        assert!(entry.folder.join("logs/run/world.stamp").is_file());
        assert!(!entry.folder.join("logs/run/shot.png").exists(), "the shots stay out of the store");
        assert!(recorded(&store, &logs(&work, 0, Some(500), "c1"), Kind::Main, None, 0).is_err(), "never written over");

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
        let plan = plan();
        let compare = |id: &str| {
            let all = entries(&store).unwrap();
            let entry = all.iter().find(|entry| entry.id == id).unwrap();
            let references = match &entry.confirms {
                Some(first) => {
                    References::of(all.iter().find(|other| other.id == *first).unwrap().compared.as_ref().unwrap())
                }
                None => References::chosen(&store, entry, &all),
            };
            let compared = comparison(&plan, entry, &references, &all);
            write_json(&entry.folder.join(COMPARE_JSON), &compared).unwrap();
            compared
        };
        let anchor = recorded(&store, &logs(&work, 0, Some(500), "c0"), Kind::Main, None, 0).unwrap();
        pin(&store, &anchor, &mut Vec::new()).unwrap();
        assert_eq!(compare(&anchor)["references"], json!({ "baseline": [], "anchor": null }), "its own anchor");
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
        let all = entries(&store).unwrap();
        assert!(!settled(all.last().unwrap(), &all), "a flagged run is unconfirmed");
        assert_eq!(owed(&all, "2026-12-11", "c2", |_| Ok(Vec::new())).unwrap(), Owed::Capped(7));
        assert_eq!(
            owed(&all, "2026-12-12", "c2", |_| Ok(Vec::new())).unwrap(),
            Owed::Confirm { id: slower.clone(), commit: "c2".into(), run: "scenario-world".into() }
        );

        // The confirming run is compared with the same references, though the store has grown.
        let confirming = recorded(&store, &logs(&work, 0, Some(560), "c2"), Kind::Main, Some(&slower), 660).unwrap();
        assert_eq!(compare(&confirming)["references"], compared["references"]);
        let all = entries(&store).unwrap();
        assert!(settled(&all[all.len() - 2], &all), "confirmed");
        assert!(
            matches!(owed(&all, "2026-12-12", "c2", |_| Ok(Vec::new())).unwrap(), Owed::Run(why) if why.starts_with("the drawn pair"))
        );
    }

    #[test]
    fn a_count_that_is_none_when_healthy_is_flagged_only_past_an_allowance_and_a_join_never() {
        let plan = plan();
        assert_eq!(compared_as(&plan, "walk.missed_ticks", "ticks"), Compared::Allowance(1.0));
        assert_eq!(compared_as(&plan, "walk.ticks", "ticks"), Compared::Shown);
        assert_eq!(compared_as(&plan, "viewer.join_to_playable", "s"), Compared::Shown);
        assert_eq!(compared_as(&plan, "frame-unsynced.join", "us"), Compared::Shown);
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
            machine: "rob1".into(),
            commit: commit.into(),
            parts: parts.iter().map(|part| (*part).to_owned()).collect(),
            folder: PathBuf::new(),
            report: None,
            compared: Some(json!({ "flags": [] })),
        }
    }

    #[test]
    fn the_day_is_skipped_only_when_every_cursor_is_covered_and_nothing_is_owed() {
        let both = ["world", "frame-unsynced", "ui-screen"];
        let covered = vec![main_run("1", PASSED, "a", &both, "2026-12-10", true)];
        let docs =
            |_: &str| Ok(vec![Commit { hash: "b".into(), paths: vec![".work/x/STATE.md".into(), "AGENTS.md".into()] }]);
        assert!(matches!(owed(&covered, "2026-12-11", "b", docs).unwrap(), Owed::Nothing(_)));
        let code =
            |_: &str| Ok(vec![Commit { hash: "b".into(), paths: vec!["AGENTS.md".into(), "core/src/lib.rs".into()] }]);
        assert!(
            matches!(owed(&covered, "2026-12-11", "b", code).unwrap(), Owed::Run(why) if why.contains("b among them"))
        );

        let mut voided = covered.clone();
        voided.push(main_run("2", VOID, "b", &both, "2026-12-11", true));
        assert_eq!(owed(&voided, "2026-12-11", "b", docs).unwrap(), Owed::Retry);

        let mut broken = covered.clone();
        broken.push(main_run("2", BROKEN, "b", &both, "2026-12-11", true));
        assert!(matches!(owed(&broken, "2026-12-11", "b", code).unwrap(), Owed::Nothing(why) if why.contains("a fix")));
        assert!(matches!(owed(&broken, "2026-12-11", "c", code).unwrap(), Owed::Run(_)), "the fix merged");

        let world_only = vec![main_run("1", PASSED, "a", &["world"], "2026-12-10", true)];
        assert!(
            matches!(owed(&world_only, "2026-12-11", "b", docs).unwrap(), Owed::Run(why) if why.starts_with("the drawn pair"))
        );

        let full: Vec<Entry> = (0..4).map(|n| main_run(&n.to_string(), VOID, "a", &both, "2026-12-11", true)).collect();
        assert_eq!(owed(&full, "2026-12-11", "b", docs).unwrap(), Owed::Capped(4));
        let waited: Vec<Entry> =
            (0..4).map(|n| main_run(&n.to_string(), VOID, "a", &both, "2026-12-11", false)).collect();
        assert_eq!(
            owed(&waited, "2026-12-11", "b", docs).unwrap(),
            Owed::Retry,
            "a void wait for a quiet machine spent nothing"
        );
    }
}
