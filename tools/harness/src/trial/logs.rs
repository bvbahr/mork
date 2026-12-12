//! A rung run's figures, read from the lines its run already prints (the limits slice's DESIGN.md,
//! KPIs): the client's `timing` lines (timing.rs), its `window:` line (client/src/measure.h), its
//! `memory at exit:` line (client/src/report.h), its marks and `queue:` line, the server's
//! `tick busy` line (server/src/stats.rs), and the players scenario's `players:` and `trial:` lines
//! (server/tests/world.rs).
//! And the verdict on a ran rung against the budgets, on each limit the trial reports.
//!
//! A line of a kind the reader knows that does not read as that kind is a broken instrument, and so
//! is a figure a budget asks for that a ran rung's logs do not give: either fails the rung run, never
//! a limit. A figure the run says it does not know (`gpu memory unknown`), and a system that counted
//! nothing, which the client does not print, are absent by right.

use std::collections::BTreeMap;

use crate::timing::{TIMINGS, Timing, broken, summary, timing};
use crate::trial::plan::{Judged, Limit, Plan, Unit};

/// What the `window:` line says: what is reported of it, and what it says against it (`Logs::unwhole`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Window {
    pub frames: u64,
    pub fps: f64,
    /// The view was not whole as the window closed (`; not whole at close`).
    pub not_whole_at_close: bool,
    /// The window closed short of the frames a p99 needs (`; short of <n> frames`).
    pub short: bool,
}

/// How a measured window says the view was not whole, where that is all its line says against it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unwhole {
    /// It never opened: the view was not whole in the window's longest wait.
    Unopened,
    /// It closed with its frames, the view no longer whole (`walk::Outcome::VoidUnwhole`).
    AtClose,
}

/// What the client held as its visit ended, by its `memory at exit:` line, which every visit prints,
/// measured or not (client/src/measure.h says why). Each is `None` where the client could not read it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Memory {
    /// `None` is a broken read, as the system always says what a process holds.
    pub resident: Option<u64>,
    /// `None` where the driver does not say: not judged, never held.
    pub gpu_memory: Option<u64>,
}

/// The figures the players scenario judges itself on (server/tests/world.rs `players_trial::verdict`),
/// as its `players:` line gives them: the report carries and spreads them, while their budgets and the
/// judging stay in the scenario.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Scenario {
    /// The sim thread's tick p99 on its CPU, its bucket's upper bound, in microseconds.
    pub tick_p99: u64,
    /// What the busiest player was sent over the window, in kbit/s.
    pub steady_kbit: u64,
    pub missed_ticks: u64,
    pub load_overruns: u64,
}

impl Scenario {
    /// Each figure by the name the scenario's verdict gives it, and whether it is a p99 (`is_p99`).
    pub fn figures(&self) -> [(&'static str, u64, bool); 4] {
        [
            ("tick.p99", self.tick_p99, true),
            ("steady", self.steady_kbit, false),
            ("missed_ticks", self.missed_ticks, false),
            ("load_overruns", self.load_overruns, false),
        ]
    }
}

/// The client workers' queue pressure over the whole run, its join included (core/src/workers.rs):
/// the tasks refused at the bound, the most ever out, and the bound, the queues' capacity.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Queue {
    pub refused: u64,
    pub most_out: u64,
    pub capacity: u64,
}

/// A rung run's figures.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Logs {
    pub timings: BTreeMap<String, Timing>,
    /// The measured window as it closed; `None` when the log has none, or one that never opened.
    pub window: Option<Window>,
    /// The `window:` line whole, unopened ones too.
    pub window_line: Option<String>,
    /// What the client held as it ended; `None` from a log with no such line.
    pub memory: Option<Memory>,
    /// The client's marks by name, in microseconds; `None` for one it said it cannot time, as a span
    /// from launch where the system does not say when the process started.
    pub marks: BTreeMap<String, Option<u64>>,
    /// From connect to a playable view: the client's mark, or the players scenario's last joiner's.
    pub join_us: Option<u64>,
    /// The players scenario's own figures.
    pub scenario: Option<Scenario>,
    /// The client's queue pressure; `None` from a run that prints none, which says nothing of it.
    pub queue: Option<Queue>,
    /// The server's tick on the sim thread's CPU: the players scenario's, over its window, which it
    /// judges; else the server's over its whole run, reported and not judged.
    pub tick: Option<Timing>,
    /// The scenario's own verdict, its `trial:` line without the word.
    pub verdict: Option<String>,
    /// The lines that say what load was drawn or seated: `actors:` and `players:`.
    pub load: Vec<String>,
}

/// `window: <frames> frames over <ms> ms, <fps> fps; process cpu ...; view ...[; not whole at close][; short
/// of <n> frames]`.
fn window(line: &str) -> Option<Window> {
    let parts: Vec<&str> = line.strip_prefix("window: ")?.split("; ").collect();
    let first: Vec<&str> = parts.first()?.split_whitespace().collect();
    Some(Window {
        frames: first.first()?.parse().ok()?,
        fps: first.get(first.iter().position(|word| *word == "fps")?.checked_sub(1)?)?.parse().ok()?,
        not_whole_at_close: parts.contains(&"not whole at close"),
        short: parts.iter().any(|part| part.starts_with("short of ")),
    })
}

/// `memory at exit: resident <bytes> bytes|unknown; gpu memory <bytes> bytes|unknown`.
fn memory(line: &str) -> Option<Memory> {
    let (resident, gpu_memory) = line.strip_prefix("memory at exit: resident ")?.split_once("; gpu memory ")?;
    let bytes = |said: &str| -> Option<Option<u64>> {
        match said {
            "unknown" => Some(None),
            _ => Some(Some(said.strip_suffix(" bytes")?.parse().ok()?)),
        }
    };
    Some(Memory { resident: bytes(resident)?, gpu_memory: bytes(gpu_memory)? })
}

/// The mark the join is read from.
const JOIN_MARK: &str = "connect-to-playable";
// The marks the first frame is read from, each from the process's start (`client/src/window_main.c`):
// the client's own start before sokol takes over, sokol's window and graphics context made, and the
// first frame presented.
const BEFORE_SOKOL_MARK: &str = "launch-to-main-end";
const CONTEXT_MARK: &str = "launch-to-init";
const FIRST_FRAME_MARK: &str = "launch-to-first-frame";

/// The client's own span to its first frame: what it ran before sokol, and from sokol's graphics
/// context to the first frame presented. The span between is sokol making the window and the context,
/// whose making waits for a suspended GPU to wake (L-QJRSJPSAI3AV32QW), and no client mark falls
/// inside it to say when the GPU was ready. For each launch mark the system gives the process's start or
/// does not (`report.c`'s `report_launch_mark`); a run where it gave some and not others, like marks
/// out of their order, is a broken read.
fn own_first_frame(marks: &BTreeMap<String, Option<u64>>) -> Figure {
    let read = |mark: &str| marks.get(mark).copied();
    let (Some(before), Some(context), Some(presented)) =
        (read(BEFORE_SOKOL_MARK), read(CONTEXT_MARK), read(FIRST_FRAME_MARK))
    else {
        return Figure::Missing;
    };
    match (before, context, presented) {
        (None, None, None) => Figure::Unknown,
        (Some(before), Some(context), Some(presented)) if before <= context => {
            presented.checked_sub(context).map_or(Figure::Missing, |after| Figure::Is(before + after))
        }
        _ => Figure::Missing,
    }
}

/// `mark <name>: <ms>.<thousandths> ms`, in microseconds, or `mark <name>: unknown, <why>` (client/src/
/// report.h), as `None`.
fn mark(line: &str) -> Option<(&str, Option<u64>)> {
    let (name, said) = line.strip_prefix("mark ")?.split_once(": ")?;
    if said.starts_with("unknown, ") {
        return Some((name, None));
    }
    let (whole, thousandths) = said.strip_suffix(" ms")?.split_once('.')?;
    let (whole, part): (u64, u64) = (whole.parse().ok()?, thousandths.parse().ok()?);
    (thousandths.len() == 3).then_some((name, Some(whole * 1000 + part)))
}

/// The `players:` line's tick on the sim thread's CPU: `tick busy [<clock>] <summary>, [<clock>] ...`.
fn tick(line: &str) -> Option<Timing> {
    let (_, rest) = line.split_once("tick busy [")?;
    let (_, rest) = rest.split_once("] ")?;
    summary(&rest[..rest.find(" counted")? + " counted".len()])
}

/// A duration as Rust's `{:.2?}` prints one (`5.23s`, `850.00ms`, `12.00µs`), in microseconds.
fn duration_us(said: &str) -> Option<u64> {
    let (number, scale) = [("ms", 1e3), ("µs", 1.0), ("ns", 1e-3), ("s", 1e6)]
        .iter()
        .find_map(|(unit, scale)| Some((said.strip_suffix(unit)?, *scale)))?;
    let value: f64 = number.parse().ok()?;
    // Rounded to the microsecond, which a duration printed to two places never passes.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    (value >= 0.0).then(|| (value * scale).round() as u64)
}

/// The players scenario's figures in its `players:` line, its tick read already, and its last joiner's
/// join: `... held <duration> after its join began ...; ... steady <n> kbit/s ...; <n> ticks missed, <n>
/// loads waited for; ...`.
fn scenario(line: &str, tick: &Timing) -> Option<(Scenario, u64)> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let before = |word: &str| -> Option<u64> {
        words.get(words.iter().position(|said| *said == word)?.checked_sub(1)?)?.parse().ok()
    };
    let after =
        |word: &str| -> Option<u64> { words.get(words.iter().position(|said| *said == word)? + 1)?.parse().ok() };
    let held = words.iter().position(|said| *said == "held")?;
    let join = duration_us(words.get(held + 1)?)?;
    Some((
        Scenario {
            tick_p99: tick.p99[1],
            steady_kbit: after("steady")?,
            missed_ticks: before("ticks")?,
            load_overruns: before("loads")?,
        },
        join,
    ))
}

/// `queue: <n> refused, at most <n> out of <n>` (client/src/report.c `report_queue`).
fn queue(line: &str) -> Option<Queue> {
    let words: Vec<&str> = line.strip_prefix("queue: ")?.split_whitespace().collect();
    match words[..] {
        [refused, "refused,", "at", "most", most_out, "out", "of", capacity] => Some(Queue {
            refused: refused.parse().ok()?,
            most_out: most_out.parse().ok()?,
            capacity: capacity.parse().ok()?,
        }),
        _ => None,
    }
}

impl Logs {
    /// The figures in a rung run's log; refused, saying which, for a line of a kind it knows that
    /// does not read as that kind.
    pub fn read(text: &str) -> Result<Self, String> {
        let mut logs = Self::default();
        for line in text.lines() {
            if line.starts_with("timing ") {
                let (name, _, figures) = timing(line).ok_or_else(|| broken(line))?;
                logs.timings.insert(name.to_owned(), figures);
            } else if line.starts_with("window: ") {
                if !line.starts_with("window: none") {
                    logs.window = Some(window(line).ok_or_else(|| broken(line))?);
                }
                logs.window_line = Some(line.to_owned());
            } else if line.starts_with("memory at exit: ") {
                logs.memory = Some(memory(line).ok_or_else(|| broken(line))?);
            } else if line.starts_with("mark ") {
                let (name, span) = mark(line).ok_or_else(|| broken(line))?;
                // Through join_us, which the players scenario's line gives as well.
                if name == JOIN_MARK {
                    logs.join_us = Some(span.ok_or_else(|| broken(line))?);
                }
                logs.marks.insert(name.to_owned(), span);
            } else if let Some(verdict) = line.strip_prefix("trial: ") {
                logs.verdict = Some(verdict.to_owned());
            } else if line.starts_with("players: ") {
                let tick = tick(line).ok_or_else(|| broken(line))?;
                let (scenario, join) = scenario(line, &tick).ok_or_else(|| broken(line))?;
                (logs.tick, logs.scenario, logs.join_us) = (Some(tick), Some(scenario), Some(join));
                logs.load.push(line.to_owned());
            } else if line.starts_with("queue: ") {
                logs.queue = Some(queue(line).ok_or_else(|| broken(line))?);
            } else if let Some(figures) = line.strip_prefix("tick busy [thread cpu]: ") {
                let whole = summary(figures).ok_or_else(|| broken(line))?;
                logs.tick.get_or_insert(whole);
            } else if line.starts_with("actors: ") {
                logs.load.push(line.to_owned());
            }
        }
        Ok(logs)
    }

    /// How the client's measured window says the view was not whole, where its line says nothing else
    /// against it: a window that closed short of its frames as well is not the view's alone. The
    /// reasons weighed are those scripts/frames.sh's `frames_judge` voids a window run on.
    pub fn unwhole(&self) -> Option<Unwhole> {
        if self.window_line.as_deref().is_some_and(|line| line.starts_with("window: none")) {
            return Some(Unwhole::Unopened);
        }
        self.window.as_ref().filter(|window| window.not_whole_at_close && !window.short).map(|_| Unwhole::AtClose)
    }

    /// Sokol's making of the window and graphics context, the span the client's own first frame leaves
    /// out (`own_first_frame`): a figure of its own, which no budget holds (D-CBCY4M2MH23FPM7A). The
    /// GPU's wake is in it when the client starts cold. `None` where the marks do not give it, and for
    /// marks out of their order, which `own_first_frame` takes for a broken read that fails the part.
    pub fn sokol_span(&self) -> Option<u64> {
        let read = |mark: &str| self.marks.get(mark).copied().flatten();
        read(CONTEXT_MARK)?.checked_sub(read(BEFORE_SOKOL_MARK)?)
    }
}

/// A KPI a budget can be set on, as trials.json names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kpi {
    /// `<timing>.p50`, `.p95` or `.p99` of a timing the client prints: judged on its bucket's upper
    /// bound, so a limit is never flattered (B-QOFKQFYNQF2MXYAF).
    Timing { name: String, percentile: u8 },
    /// `system.max`: the longest any one of the named systems took in any frame of the window, as
    /// D-CBCY4M2MH23FPM7A bounds every system ("no single system over 3 ms in any frame"). A system that
    /// counted nothing took nothing.
    Systems(Vec<String>),
    /// The actors' own share of the GPU's frame: `gpu-actors.p99` and `gpu-upload.p99` together, each
    /// on its upper bound.
    ActorsGpuShare,
    /// The client's resident memory as its visit ended.
    Resident,
    /// Its GPU memory then, where the driver says.
    GpuMemory,
    /// From connect to a playable view.
    Join,
    /// The client's own span to its first frame presented, with the GPU ready (`own_first_frame`): the
    /// GPU's wake is neither in it nor judged (D-CBCY4M2MH23FPM7A). The whole span from the process's
    /// start is its mark `launch-to-first-frame`, reported beside it, as is sokol's span (`sokol_span`).
    FirstFrame,
    /// A `world.` KPI, read only from the world scenario's `figure` lines that its budget lists
    /// (scenarios/), in the unit its limit is given in.
    World,
}

/// What a ran rung's logs give for a KPI.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Figure {
    Is(u64),
    /// The run said it does not know (`gpu memory unknown`): not judged.
    Unknown,
    /// The logs do not give it: the instrument is broken.
    Missing,
}

impl Kpi {
    /// The KPI trials.json names, with the systems a `system.max` budget lists; refused for a name it
    /// does not know, a timing the client does not print, or systems given to anything else.
    pub fn read(name: &str, systems: Option<Vec<String>>) -> Result<Self, String> {
        let known = |timing: &str| {
            TIMINGS.contains(&timing).then_some(()).ok_or_else(|| format!("'{timing}' is no timing the client prints"))
        };
        let kpi = match name {
            "system.max" => {
                let systems = systems.ok_or("system.max lists its systems")?;
                if systems.is_empty() {
                    return Err("system.max lists no systems".into());
                }
                for (at, system) in systems.iter().enumerate() {
                    known(system)?;
                    if systems[..at].contains(system) {
                        return Err(format!("system {system} is listed twice"));
                    }
                }
                return Ok(Self::Systems(systems));
            }
            "actors.gpu-share" => Self::ActorsGpuShare,
            "resident" => Self::Resident,
            "gpu-memory" => Self::GpuMemory,
            "join" => Self::Join,
            "first-frame" => Self::FirstFrame,
            _ if name.starts_with("world.") => Self::World,
            _ => {
                let (timing, percentile) = name.rsplit_once('.').ok_or_else(|| format!("'{name}' is no KPI"))?;
                let percentile = match percentile {
                    "p50" => 50,
                    "p95" => 95,
                    "p99" => 99,
                    _ => return Err(format!("'{name}' is no KPI: a timing is judged at p50, p95 or p99")),
                };
                known(timing)?;
                Self::Timing { name: timing.to_owned(), percentile }
            }
        };
        match systems {
            Some(_) => Err("only system.max lists systems".into()),
            None => Ok(kpi),
        }
    }

    /// The unit it is read in; a `world.` KPI's is its budget's.
    pub fn unit(&self) -> Option<Unit> {
        match self {
            Self::Resident | Self::GpuMemory => Some(Unit::Bytes),
            Self::Timing { .. } | Self::Systems(_) | Self::ActorsGpuShare | Self::Join | Self::FirstFrame => {
                Some(Unit::Micros)
            }
            Self::World => None,
        }
    }

    /// The client's mark that is its figure as printed, if it is one. The first frame's figure is
    /// worked out from its marks (`own_first_frame`), which stay figures of their own.
    pub fn mark(&self) -> Option<&'static str> {
        match self {
            Self::Join => Some(JOIN_MARK),
            _ => None,
        }
    }

    /// Whether it is one span a run times once, as a join is, rather than a statistic over samples.
    pub fn once(&self) -> bool {
        matches!(self, Self::Join | Self::FirstFrame)
    }

    /// Whether its spread over a rung's runs is a p99's, which the report flags as noisy past 10 %.
    pub fn is_p99(&self) -> bool {
        matches!(self, Self::Timing { percentile: 99, .. } | Self::ActorsGpuShare)
    }

    /// The KPI's figure in a ran rung's logs, and for `system.max` the system that took it.
    pub fn figure(&self, logs: &Logs) -> (Figure, Option<String>) {
        let given = |figure: Option<u64>| figure.map_or(Figure::Missing, Figure::Is);
        let p99 = |name: &str| logs.timings.get(name).map(|timing| timing.p99[1]);
        match self {
            Self::Timing { name, percentile } => (
                given(logs.timings.get(name).map(|timing| match percentile {
                    50 => timing.p50[1],
                    95 => timing.p95[1],
                    _ => timing.p99[1],
                })),
                None,
            ),
            Self::Systems(systems) => {
                let longest = systems
                    .iter()
                    .filter_map(|system| Some((logs.timings.get(system)?.max, system)))
                    .max_by_key(|(max, _)| *max);
                match longest {
                    Some((max, system)) => (Figure::Is(max), Some(system.clone())),
                    None => (Figure::Is(0), None),
                }
            }
            Self::ActorsGpuShare => (given(p99("gpu-actors").zip(p99("gpu-upload")).map(|(a, b)| a + b)), None),
            // The system always says what a process holds, so a resident it did not say is a broken
            // read; GPU memory is unknown where the driver does not say.
            Self::Resident => (given(logs.memory.and_then(|memory| memory.resident)), None),
            Self::GpuMemory => (
                logs.memory.map_or(Figure::Missing, |memory| memory.gpu_memory.map_or(Figure::Unknown, Figure::Is)),
                None,
            ),
            Self::Join => (given(logs.join_us), None),
            Self::FirstFrame => (own_first_frame(&logs.marks), None),
            Self::World => (Figure::Missing, None),
        }
    }
}

/// A figure over its budget, or what the scenario said broke.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Broke {
    pub kpi: String,
    pub said: String,
}

/// A ran rung's verdict on one limit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Every judged figure within its budget.
    Holds,
    Breaks(Vec<Broke>),
    /// Broke only on the wall-time counters a loaded host breaks (the players scenario's): reported,
    /// never a limit.
    HostBound(String),
}

impl Verdict {
    pub fn word(&self) -> &'static str {
        match self {
            Self::Holds => "holds",
            Self::Breaks(_) => "breaks",
            Self::HostBound(_) => "host-bound",
        }
    }
}

/// What a limit's verdict rests on: the figures judged, and the KPIs the run said it does not know.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Grounds {
    pub figures: BTreeMap<String, u64>,
    pub unjudged: Vec<String>,
}

pub fn said(value: u64, unit: Unit) -> String {
    match unit {
        Unit::Micros => format!("{value} us"),
        Unit::Bytes => format!("{value} bytes"),
        Unit::Kbit => format!("{value} kbit/s"),
        Unit::Count => value.to_string(),
    }
}

/// The verdict on a ran rung for one limit, and what it rested on; refused, saying which, when the
/// logs miss a figure a budget asks for. A scenario's verdict is its own line, which a ran scenario
/// rung must print with its figures (`Scenario`), the grounds it judged on.
pub fn judge(limit: &Limit, plan: &Plan, logs: &Logs) -> Result<(Verdict, Grounds), String> {
    let mut grounds = Grounds::default();
    let Judged::Budgets(kpis) = &limit.judged else {
        let scenario = logs.scenario.ok_or("the scenario printed no figures")?;
        grounds.figures = scenario.figures().iter().map(|(name, figure, _)| ((*name).to_owned(), *figure)).collect();
        let verdict = match logs.verdict.as_deref() {
            Some("holds") => Verdict::Holds,
            Some(said) if said.starts_with("host-bound ") => Verdict::HostBound(said["host-bound ".len()..].to_owned()),
            Some(said) if said.starts_with("breaks ") => Verdict::Breaks(
                said["breaks ".len()..]
                    .split(", ")
                    .map(|broke| {
                        let (kpi, said) = broke.split_once(' ').unwrap_or((broke, ""));
                        Broke { kpi: kpi.to_owned(), said: said.to_owned() }
                    })
                    .collect(),
            ),
            Some(said) => return Err(format!("the scenario's verdict '{said}' is none it gives")),
            None => return Err("the scenario printed no verdict".into()),
        };
        return Ok((verdict, grounds));
    };
    let mut broke = Vec::new();
    for kpi in kpis {
        let budget = plan.budget_of(kpi).expect("trials.json names only KPIs with budgets (plan.rs)");
        match budget.read.figure(logs) {
            (Figure::Missing, _) => return Err(format!("the logs give no {kpi}")),
            (Figure::Unknown, _) => grounds.unjudged.push(kpi.clone()),
            (Figure::Is(figure), took) => {
                grounds.figures.insert(kpi.clone(), figure);
                if figure > budget.limit {
                    let by = took.map(|system| format!(" ({system})")).unwrap_or_default();
                    broke.push(Broke {
                        kpi: kpi.clone(),
                        said: format!("{}{by} over its {}", said(figure, budget.unit), said(budget.limit, budget.unit)),
                    });
                }
            }
        }
    }
    Ok((if broke.is_empty() { Verdict::Holds } else { Verdict::Breaks(broke) }, grounds))
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// The launch marks `client_log` opens with.
    pub const LAUNCH: &str = "mark launch-to-main-end: 7.500 ms\n\
        mark launch-to-init: 210.500 ms\n\
        mark launch-to-first-frame: 310.543 ms\n";

    /// A client log of a window run, its figures as given.
    pub fn client_log(gpu_p99_high: u64, resident: u64, gpu_memory: &str) -> String {
        format!(
            "{LAUNCH}\
             mark connect-to-playable: 2345.678 ms\n\
             actors: 0 drawn\n\
             window: 1500 frames over 20012 ms, 74.9 fps; process cpu 30000 ms; view 100/100/100 chunks at open, \
             100/100/100 at close, 900 live pages, 300 runs drawn\n\
             timing gpu [gpu timer]: p50 9000..9500 p95 11000..11500 p99 12000..{gpu_p99_high} max 13000 mean 9100 us, 1490 counted\n\
             timing frame [thread cpu]: p50 3000..3100 p95 4000..4100 p99 5000..5200 max 6000 mean 3000 us, 1500 counted\n\
             timing frame-interval [wall]: p50 13000..13500 p95 14000..14500 p99 15000..15500 max 16000 mean 13300 us, 1500 counted\n\
             timing draw [thread cpu]: p50 100..110 p95 200..210 p99 300..310 max 2900 mean 120 us, 1500 counted\n\
             timing terrain-upload [thread cpu]: p50 100..110 p95 200..210 p99 300..310 max 3100 mean 120 us, 1500 counted\n\
             untimed gpu frames: 10 of 1500\n\
             memory at exit: resident {resident} bytes; gpu memory {gpu_memory}\n"
        )
    }

    #[test]
    fn the_lines_a_window_run_prints_read_as_its_figures() {
        let logs = Logs::read(&client_log(12_500, 300_000_000, "200000000 bytes")).unwrap();
        assert_eq!(
            logs.timings["gpu"],
            Timing {
                p50: [9000, 9500],
                p95: [11000, 11500],
                p99: [12000, 12500],
                max: 13000,
                mean: 9100,
                counted: 1490
            }
        );
        assert_eq!(logs.timings.len(), 5);
        assert_eq!(logs.window, Some(Window { frames: 1500, fps: 74.9, not_whole_at_close: false, short: false }));
        assert_eq!(logs.memory, Some(Memory { resident: Some(300_000_000), gpu_memory: Some(200_000_000) }));
        assert_eq!(logs.join_us, Some(2_345_678));
        assert_eq!(logs.marks["launch-to-init"], Some(210_500));
        assert_eq!(logs.marks.len(), 4);
        assert_eq!(logs.load, ["actors: 0 drawn"]);
        assert_eq!(logs.unwhole(), None);
        let unknown = Logs::read(&client_log(12_500, 1, "unknown")).unwrap();
        assert_eq!(unknown.memory.unwrap().gpu_memory, None);
    }

    /// The view not whole is the window's only word against it when the window never opened, or closed
    /// with its frames but not whole; closed short of its frames as well, it is not the view's alone.
    #[test]
    fn a_window_says_the_view_was_not_whole_only_where_nothing_else_is_against_it() {
        let unopened = Logs::read("window: none, the view was not whole in 60000 ms; view 10/9/100 chunks\n").unwrap();
        assert_eq!(unopened.unwhole(), Some(Unwhole::Unopened));
        assert_eq!(unopened.window, None);
        let closed = |tail: &str| {
            Logs::read(&format!(
                "window: 1500 frames over 20012 ms, 74.9 fps; process cpu 30000 ms; view 100/100/100 chunks at open, \
                 100/98/100 at close, 900 live pages, 300 runs drawn{tail}\n"
            ))
            .unwrap()
        };
        let at_close = closed("; not whole at close");
        assert_eq!(at_close.unwhole(), Some(Unwhole::AtClose));
        assert_eq!(
            at_close.window.as_ref().map(|window| (window.frames, window.not_whole_at_close)),
            Some((1500, true))
        );
        let also_short = closed("; not whole at close; short of 2000 frames");
        assert!(also_short.window.as_ref().is_some_and(|window| window.short));
        assert_eq!(also_short.unwhole(), None, "short of its frames as well");
        assert_eq!(closed("; short of 2000 frames").unwhole(), None, "short alone");
    }

    #[test]
    fn memory_is_read_from_the_end_of_a_visit_measured_or_not() {
        let visit = "builds: 0 asked of the server\nmemory at exit: resident unknown; gpu memory 5 bytes\n";
        let logs = Logs::read(visit).unwrap();
        assert_eq!(logs.window, None);
        assert_eq!(Kpi::Resident.figure(&logs).0, Figure::Missing, "a resident not read breaks the instrument");
        assert_eq!(Kpi::GpuMemory.figure(&logs).0, Figure::Is(5));
        let unknown = Logs::read("memory at exit: resident 7 bytes; gpu memory unknown\n").unwrap();
        assert_eq!(Kpi::Resident.figure(&unknown).0, Figure::Is(7));
        assert_eq!(Kpi::GpuMemory.figure(&unknown).0, Figure::Unknown, "a driver that does not say");
        let silent = Logs::read("builds: 0 asked of the server\n").unwrap();
        assert_eq!(Kpi::Resident.figure(&silent).0, Figure::Missing);
        assert_eq!(Kpi::GpuMemory.figure(&silent).0, Figure::Missing);
    }

    #[test]
    fn a_line_of_a_known_kind_that_does_not_read_breaks_the_instrument() {
        for broken in [
            "timing gpu [gpu timer]: p50 9000..9500 p95 11000 p99 12000..12500 max 13000 mean 9100 us, 1490 counted",
            "timing gpu [gpu timer]: p50 9000..9500 p95 11000..11500 p99 12000..12500 max 13000 mean 9100 us, 1490",
            "window: many frames over 20012 ms, 74.9 fps; view 100/100/100 chunks",
            "memory at exit: resident many bytes; gpu memory unknown",
            "memory at exit: resident 5 bytes",
            "mark connect-to-playable: 2345.67 ms",
            "mark connect-to-playable: unknown, the system does not say when the process started",
            "mark launch-to-init 210.500 ms",
            "players: 4 seated, ...; window 10s of 300 ticks: tick busy [thread cpu] p50 1..2, [wall] p50 1..2",
        ] {
            assert!(Logs::read(broken).is_err(), "{broken}");
        }
    }

    /// A players scenario's line as server/tests/world.rs prints one.
    pub fn players_line(tick_p99_high: u64, steady_kbit: u64, missed: u64, joined: &str) -> String {
        format!(
            "players: 4 seated, 4 of 4 at their places when the window opened and 4 at the fewest in it, the farthest \
             30 m from the centre; the last joiner's view distance held {joined} after its join began (meshing tail \
             2.00s); window 10s of 300 ticks: tick busy [thread cpu] p50 100..110 p95 200..210 p99 \
             300..{tick_p99_high} max 400 mean 120 us, 300 counted, [wall] p50 1..2 p95 1..2 p99 1..2 max 3 mean 1 \
             us, 300 counted; lateness p50 1..2; steady {steady_kbit} kbit/s to the busiest; {missed} ticks missed, 2 \
             loads waited for; inputs late 0, refused 0; the process's CPU 900 ms, of which the sim thread's ticks 30 \
             ms and the rest the scripted clients' and the server's other threads"
        )
    }

    #[test]
    fn the_queue_line_gives_the_pressure_and_one_that_does_not_read_breaks() {
        let logs = Logs::read("queue: 12 refused, at most 16384 out of 16384\n").unwrap();
        assert_eq!(logs.queue, Some(Queue { refused: 12, most_out: 16_384, capacity: 16_384 }));
        assert!(Logs::read("queue: 12 refused\n").is_err());
        assert_eq!(Logs::read("").unwrap().queue, None, "a run that prints none says nothing of it");
    }

    #[test]
    fn the_servers_line_gives_the_tick_where_the_scenario_gives_none() {
        let server = "tick busy [thread cpu]: p50 34..34 p95 688..695 p99 1024..1039 max 1222 mean 104 us, 910 counted\n\
                      tick busy [wall]: p50 37..37 p95 704..711 p99 1056..1071 max 2605 mean 110 us, 910 counted\n";
        assert_eq!(
            Logs::read(server).unwrap().tick.map(|tick| tick.p99),
            Some([1024, 1039]),
            "the CPU's, not the wall's"
        );
        let both = format!("{}\n{server}", players_line(6, 1, 0, "1.00s"));
        assert_eq!(Logs::read(&both).unwrap().tick.map(|tick| tick.p99), Some([300, 6]), "the scenario's window");
    }

    #[test]
    fn the_players_line_gives_the_tick() {
        let line = players_line(320, 900, 0, "1.25s");
        let logs = Logs::read(&line).unwrap();
        assert_eq!(logs.tick.map(|tick| tick.p99), Some([300, 320]));
        assert_eq!(
            logs.scenario,
            Some(Scenario { tick_p99: 320, steady_kbit: 900, missed_ticks: 0, load_overruns: 2 }),
            "the figures the scenario judges"
        );
        assert_eq!(logs.join_us, Some(1_250_000), "the last joiner's");
        assert_eq!(Logs::read(&players_line(320, 900, 0, "850.00ms")).unwrap().join_us, Some(850_000));
        assert!(Logs::read(&players_line(320, 900, 0, "soon")).is_err(), "a join that does not read");
        assert_eq!(logs.load.len(), 1);
    }

    /// The players line of the trial's first rung on the reference machine, updated to the `held`
    /// phrasing world-test prints (owner, 2026-12-12).
    const REFERENCE_PLAYERS: &str = "players: 1 seated, 1 of 1 at their places when the window opened and 1 at \
        the fewest in it, the farthest 0 m from the centre; the last joiner's view distance held 3.20s after its join \
        began (meshing tail 2.08s); window 20s of 600 ticks: tick busy [thread cpu] p50 53..53 p95 66..66 p99 73..73 max 95 mean 51 us, \
        600 counted, [wall] p50 61..61 p95 75..75 p99 83..83 max 104 mean 59 us, 600 counted; lateness p50 164..165 \
        p95 272..275 p99 288..291 max 379 mean 180 us, 600 counted; steady 79 kbit/s to the busiest; 0 ticks missed, \
        0 loads waited for; inputs late 0, refused 0; the process's CPU 1480 ms, of which the sim thread's ticks 30 ms \
        and the rest the scripted clients' and the server's other threads";

    /// A players rung's log as world.sh writes it: libtest's own lines around the scenario's, each line
    /// the scenario printed at the start of its own (scripts/env.sh `libtest_lines`, which
    /// scripts/measure-test.sh proves on the same output).
    #[test]
    fn a_players_rung_reads_from_the_log_world_sh_writes() {
        let log = format!(
            "\nrunning 1 test\ntest players_limit ...\n{REFERENCE_PLAYERS}\ntrial: holds\nok\n\n\
             test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 26 filtered out; finished in 25.40s\n\n"
        );
        let logs = Logs::read(&log).unwrap();
        assert_eq!(
            logs.scenario,
            Some(Scenario { tick_p99: 73, steady_kbit: 79, missed_ticks: 0, load_overruns: 0 }),
            "the figures the scenario judges"
        );
        assert_eq!(logs.join_us, Some(3_200_000));
        assert_eq!(logs.verdict.as_deref(), Some("holds"));
        let plan = plan();
        let server = &plan.trial(crate::trial::plan::Kind::Players).unwrap().limits[0];
        assert_eq!(judge(server, &plan, &logs).map(|(verdict, _)| verdict), Ok(Verdict::Holds));
        // libtest's announcement left unended, as the binary prints it, hides the line from a reader
        // of line starts: the log is world.sh's to make well formed, not the reader's to search.
        let unended = log.replace("test players_limit ...\n", "test players_limit ... ");
        assert_eq!(Logs::read(&unended).unwrap().scenario, None);
    }

    #[test]
    fn a_kpi_is_one_the_client_prints_and_reads_its_upper_bound() {
        let mut logs = Logs::read(&client_log(12_500, 1, "unknown")).unwrap();
        let figure = |name: &str, logs: &Logs| Kpi::read(name, None).unwrap().figure(logs).0;
        assert_eq!(figure("gpu.p99", &logs), Figure::Is(12_500));
        assert_eq!(figure("gpu.p50", &logs), Figure::Is(9500));
        assert_eq!(figure("frame.p95", &logs), Figure::Is(4100));
        assert_eq!(figure("join", &logs), Figure::Is(2_345_678));
        assert_eq!(figure("first-frame", &logs), Figure::Is(7500 + 310_543 - 210_500), "sokol's span left out");
        assert_eq!(figure("gpu-memory", &logs), Figure::Unknown, "the run says it does not know");
        assert_eq!(figure("actors.gpu-share", &logs), Figure::Missing, "no actors' timings");
        assert_eq!(figure("ui.p99", &logs), Figure::Missing);
        let share = |name: &str, high: u64| (name.to_owned(), Timing { p99: [high - 100, high], ..Timing::default() });
        logs.timings.extend([share("gpu-actors", 3000), share("gpu-upload", 1200)]);
        assert_eq!(figure("actors.gpu-share", &logs), Figure::Is(4200));
        for refused in ["gpu.p90", ".p99", "gup.p99", "frame", "glory"] {
            assert!(Kpi::read(refused, None).is_err(), "{refused}");
        }
    }

    /// The launch marks of the unsynced frame part of a judged run on the reference machine
    /// (20261211T112415Z-scenarios, 3b6baa8a), its GPU suspended at launch, as the client printed them.
    pub const REFERENCE_LAUNCH: &str = "mark launch-to-main: 6.729 ms\n\
        mark launch-to-main-end: 7.127 ms\n\
        mark launch-to-init: 4207.078 ms\n\
        mark launch-to-init-end: 4288.011 ms\n\
        mark launch-to-first-frame: 4298.736 ms\n";

    /// The same marks with the GPU's wake, inside sokol's span, stretched to 20 s.
    pub fn reference_launch_woken_late() -> String {
        REFERENCE_LAUNCH
            .replace("init: 4207.078", "init: 20207.078")
            .replace("init-end: 4288.011", "init-end: 20288.011")
            .replace("frame: 4298.736", "frame: 20298.736")
    }

    #[test]
    fn the_first_frame_is_the_clients_own_span_with_the_gpus_wake_left_out() {
        let figure = |log: &str| Kpi::FirstFrame.figure(&Logs::read(log).unwrap()).0;
        assert_eq!(figure(REFERENCE_LAUNCH), Figure::Is(7127 + 4_298_736 - 4_207_078), "before sokol and after it");
        assert_eq!(figure(&reference_launch_woken_late()), figure(REFERENCE_LAUNCH), "a longer wake is no part of it");
        let sokol = |log: &str| Logs::read(log).unwrap().sokol_span();
        assert_eq!(sokol(REFERENCE_LAUNCH), Some(4_207_078 - 7127), "sokol's span, the wake in it");
        assert_eq!(sokol(&reference_launch_woken_late()), Some(20_207_078 - 7127));
        let untimed = |mark: &str| format!("mark {mark}: unknown, the system does not say when the process started\n");
        let unknown = [BEFORE_SOKOL_MARK, CONTEXT_MARK, FIRST_FRAME_MARK].map(untimed).concat();
        assert_eq!(figure(&unknown), Figure::Unknown, "not judged");
        assert_eq!(sokol(&unknown), None, "nor reported");
        let partly = untimed(BEFORE_SOKOL_MARK) + "mark launch-to-init: 4207.078 ms\n" + &untimed(FIRST_FRAME_MARK);
        assert_eq!(figure(&partly), Figure::Missing, "some marks timed and some not");
        for mark in [BEFORE_SOKOL_MARK, CONTEXT_MARK, FIRST_FRAME_MARK] {
            let line = REFERENCE_LAUNCH.lines().find(|line| line.starts_with(&format!("mark {mark}:"))).unwrap();
            assert_eq!(figure(&REFERENCE_LAUNCH.replace(line, "")), Figure::Missing, "without {mark}");
        }
        let out_of_order = REFERENCE_LAUNCH.replace("first-frame: 4298.736", "first-frame: 4000.000");
        assert_eq!(figure(&out_of_order), Figure::Missing, "a first frame before its context");
        let out_of_order = REFERENCE_LAUNCH.replace("main-end: 7.127", "main-end: 5000.000");
        assert_eq!(figure(&out_of_order), Figure::Missing, "a context before sokol was given the window");
    }

    #[test]
    fn the_system_kpi_is_the_longest_any_listed_system_took_in_a_frame() {
        let logs = Logs::read(&client_log(12_500, 1, "unknown")).unwrap();
        let systems = |names: &[&str]| Some(names.iter().map(|name| (*name).to_owned()).collect());
        let kpi = Kpi::read("system.max", systems(&["pump", "draw", "terrain-upload", "ui-script"])).unwrap();
        assert_eq!(
            kpi.figure(&logs),
            (Figure::Is(3100), Some("terrain-upload".into())),
            "pump and ui-script counted nothing"
        );
        let idle = Kpi::read("system.max", systems(&["ui-script"])).unwrap();
        assert_eq!(idle.figure(&logs), (Figure::Is(0), None), "a system that counted nothing took nothing");
        assert!(Kpi::read("system.max", None).is_err());
        assert!(Kpi::read("system.max", systems(&[])).is_err());
        assert!(Kpi::read("system.max", systems(&["draw", "draw"])).is_err());
        assert!(Kpi::read("system.max", systems(&["drew"])).is_err());
        assert!(Kpi::read("gpu.p99", systems(&["draw"])).is_err());
    }

    fn plan() -> Plan {
        Plan::parse(
            r#"{"schema": 1, "memory_cap_percent": 80,
                "budgets": [{"kpi": "gpu.p99", "limit_us": 14000, "ref": "D"},
                            {"kpi": "system.max", "limit_us": 3000, "ref": "D", "systems": ["draw", "terrain-upload"]},
                            {"kpi": "gpu-memory", "limit_bytes": 1000, "ref": "D"},
                            {"kpi": "ui.p99", "limit_us": 3000, "ref": "D"}],
                "trials": {"view": {"rungs": [32], "limits": {"frame": ["gpu.p99", "system.max", "gpu-memory"]}},
                           "actors": {"rungs": [64], "limits": {"frame": ["ui.p99"]}},
                           "players": {"rungs": [1], "limits": {"server": "scenario"}}}}"#,
        )
        .unwrap()
    }

    #[test]
    fn a_ran_rung_holds_within_every_budget_breaks_naming_each_figure_over_and_fails_on_one_missing() {
        let plan = plan();
        let frame = &plan.trial(crate::trial::plan::Kind::View).unwrap().limits[0];
        let held = client_log(14_000, 1, "unknown").replace("max 3100", "max 3000");
        let (verdict, grounds) = judge(frame, &plan, &Logs::read(&held).unwrap()).unwrap();
        assert_eq!(verdict, Verdict::Holds, "a figure at its budget holds");
        assert_eq!(grounds.unjudged, ["gpu-memory"]);
        assert_eq!(grounds.figures["gpu.p99"], 14_000);
        let (verdict, _) = judge(frame, &plan, &Logs::read(&client_log(14_001, 1, "1001 bytes")).unwrap()).unwrap();
        assert_eq!(
            verdict,
            Verdict::Breaks(vec![
                Broke { kpi: "gpu.p99".into(), said: "14001 us over its 14000 us".into() },
                Broke { kpi: "system.max".into(), said: "3100 us (terrain-upload) over its 3000 us".into() },
                Broke { kpi: "gpu-memory".into(), said: "1001 bytes over its 1000 bytes".into() },
            ])
        );
        let ui = &plan.trial(crate::trial::plan::Kind::Actors).unwrap().limits[0];
        assert_eq!(judge(ui, &plan, &Logs::read(&held).unwrap()), Err("the logs give no ui.p99".into()));
    }

    #[test]
    fn a_scenario_rung_is_judged_by_its_own_line() {
        let plan = plan();
        let server = &plan.trial(crate::trial::plan::Kind::Players).unwrap().limits[0];
        let figures = players_line(320, 900, 0, "1.25s");
        let judged = |log: &str| judge(server, &plan, &Logs::read(&format!("{figures}\n{log}")).unwrap());
        let verdict = |log: &str| judged(log).map(|(verdict, _)| verdict);
        assert_eq!(verdict("trial: holds\n"), Ok(Verdict::Holds));
        let grounds = judged("trial: holds\n").unwrap().1.figures;
        assert_eq!(
            grounds.into_iter().collect::<Vec<_>>(),
            [("load_overruns".into(), 2), ("missed_ticks".into(), 0), ("steady".into(), 900), ("tick.p99".into(), 320)],
            "the figures the scenario judged on, carried as its grounds"
        );
        assert_eq!(
            judge(server, &plan, &Logs::read("trial: holds\n").unwrap()).map(|(verdict, _)| verdict),
            Err("the scenario printed no figures".into())
        );
        assert_eq!(
            verdict("trial: breaks tick.p99 9ms over 8ms, steady 300 kbit/s over 256\n"),
            Ok(Verdict::Breaks(vec![
                Broke { kpi: "tick.p99".into(), said: "9ms over 8ms".into() },
                Broke { kpi: "steady".into(), said: "300 kbit/s over 256".into() },
            ]))
        );
        assert_eq!(
            verdict("trial: host-bound missed_ticks 2, load_overruns 0\n"),
            Ok(Verdict::HostBound("missed_ticks 2, load_overruns 0".into()))
        );
        assert!(verdict("").is_err(), "no verdict printed");
        assert!(verdict("trial: fine\n").is_err(), "a verdict the scenario does not give");
    }
}
