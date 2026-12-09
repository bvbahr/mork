//! A rung run's figures, read from the lines its run already prints (the limits slice's DESIGN.md,
//! KPIs): the client's `timing` lines (client/src/report.c), its `window:` line (client/src/measure.h),
//! its join mark, and the players scenario's `trial:` verdict (server/tests/world.rs). And the verdict
//! on a ran rung against the budgets, on each limit the trial reports.

use std::collections::BTreeMap;

use crate::trial::plan::{Judged, Limit, Plan, Unit};

/// A timing's summary: each percentile as the bounds of its bucket, in microseconds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Timing {
    pub p50: [u64; 2],
    pub p95: [u64; 2],
    pub p99: [u64; 2],
    pub max: u64,
    pub mean: u64,
    pub counted: u64,
}

/// What the `window:` line says, of what is judged or reported.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Window {
    pub frames: u64,
    pub fps: f64,
    pub resident: u64,
    /// `None` where the driver has no DRM fdinfo memory keys: not judged, never held.
    pub gpu_memory: Option<u64>,
}

/// A rung run's figures.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Logs {
    pub timings: BTreeMap<String, Timing>,
    /// The measured window as it closed; `None` when the log has none.
    pub window: Option<Window>,
    /// The `window:` line whole, unopened ones too.
    pub window_line: Option<String>,
    /// From connect to a playable view.
    pub join_us: Option<u64>,
    /// The scenario's own verdict, its `trial:` line without the word.
    pub verdict: Option<String>,
    /// The lines that say what load was drawn or seated: `actors:` and `players:`.
    pub load: Vec<String>,
}

/// `p50 12..13` and its like: the bounds after the word.
fn bounds(words: &[&str], word: &str) -> Option<[u64; 2]> {
    let at = words.iter().position(|said| *said == word)?;
    let (low, high) = words.get(at + 1)?.split_once("..")?;
    Some([low.parse().ok()?, high.parse().ok()?])
}

fn after(words: &[&str], word: &str) -> Option<u64> {
    let at = words.iter().position(|said| *said == word)?;
    words.get(at + 1)?.parse().ok()
}

/// `timing <name> [<clock>]: p50 <l>..<h> p95 <l>..<h> p99 <l>..<h> max <n> mean <n> us, <n> counted`.
fn timing(line: &str) -> Option<(String, Timing)> {
    let (name, rest) = line.strip_prefix("timing ")?.split_once(" [")?;
    let (_, figures) = rest.split_once("]: ")?;
    let words: Vec<&str> = figures.split_whitespace().collect();
    let counted = words.iter().position(|word| *word == "counted")?;
    Some((
        name.to_owned(),
        Timing {
            p50: bounds(&words, "p50")?,
            p95: bounds(&words, "p95")?,
            p99: bounds(&words, "p99")?,
            max: after(&words, "max")?,
            mean: after(&words, "mean")?,
            counted: words.get(counted.checked_sub(1)?)?.parse().ok()?,
        },
    ))
}

/// `window: <frames> frames over <ms> ms, <fps> fps; process cpu ...; resident <bytes> bytes; gpu
/// memory <bytes> bytes|unknown; view ...`; `None` for one that never opened (`window: none, ...`).
fn window(line: &str) -> Option<Window> {
    let parts: Vec<&str> = line.strip_prefix("window: ")?.split("; ").collect();
    let first: Vec<&str> = parts.first()?.split_whitespace().collect();
    let part = |name: &str| parts.iter().find_map(|part| part.strip_prefix(name));
    let gpu_memory = part("gpu memory ")?;
    Some(Window {
        frames: first.first()?.parse().ok()?,
        fps: first.get(first.iter().position(|word| *word == "fps")?.checked_sub(1)?)?.parse().ok()?,
        resident: part("resident ")?.strip_suffix(" bytes")?.parse().ok()?,
        gpu_memory: if gpu_memory == "unknown" { None } else { Some(gpu_memory.strip_suffix(" bytes")?.parse().ok()?) },
    })
}

/// `mark connect-to-playable: <ms>.<ms> ms`, in microseconds.
fn join_us(line: &str) -> Option<u64> {
    let millis = line.strip_prefix("mark connect-to-playable: ")?.strip_suffix(" ms")?;
    let (whole, thousandths) = millis.split_once('.')?;
    let (whole, part): (u64, u64) = (whole.parse().ok()?, thousandths.parse().ok()?);
    (thousandths.len() == 3).then_some(whole * 1000 + part)
}

impl Logs {
    pub fn read(text: &str) -> Self {
        let mut logs = Self::default();
        for line in text.lines() {
            if let Some((name, figures)) = timing(line) {
                logs.timings.insert(name, figures);
            } else if line.starts_with("window: ") {
                logs.window = window(line);
                logs.window_line = Some(line.to_owned());
            } else if let Some(join) = join_us(line) {
                logs.join_us = Some(join);
            } else if let Some(verdict) = line.strip_prefix("trial: ") {
                logs.verdict = Some(verdict.to_owned());
            } else if line.starts_with("actors: ") || line.starts_with("players: ") {
                logs.load.push(line.to_owned());
            }
        }
        logs
    }

    /// Whether the client's measured window never opened: the view was not whole in time.
    pub fn unopened(&self) -> bool {
        self.window_line.as_deref().is_some_and(|line| line.starts_with("window: none"))
    }
}

/// A KPI a budget can be set on, as trials.json names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kpi {
    /// `<timing>.p50`, `.p95` or `.p99`: judged on its bucket's upper bound, so a limit is never
    /// flattered (B-QOFKQFYNQF2MXYAF).
    Timing { name: String, percentile: u8 },
    /// The actors' own share of the GPU's frame: `gpu-actors.p99` and `gpu-upload.p99` together, each
    /// on its upper bound.
    ActorsGpuShare,
    /// The client's resident memory as its window closed.
    Resident,
    /// Its GPU memory then, where the driver says.
    GpuMemory,
    /// From connect to a playable view.
    Join,
}

impl Kpi {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "actors.gpu-share" => Some(Self::ActorsGpuShare),
            "resident" => Some(Self::Resident),
            "gpu-memory" => Some(Self::GpuMemory),
            "join" => Some(Self::Join),
            _ => {
                let (timing, percentile) = name.rsplit_once('.')?;
                let percentile = match percentile {
                    "p50" => 50,
                    "p95" => 95,
                    "p99" => 99,
                    _ => return None,
                };
                (!timing.is_empty()).then(|| Self::Timing { name: timing.to_owned(), percentile })
            }
        }
    }

    pub fn unit(&self) -> Unit {
        match self {
            Self::Resident | Self::GpuMemory => Unit::Bytes,
            Self::Timing { .. } | Self::ActorsGpuShare | Self::Join => Unit::Micros,
        }
    }

    /// The KPI's figure in the logs; `None` when they do not give it, which is not judged.
    pub fn figure(&self, logs: &Logs) -> Option<u64> {
        let p99 = |name: &str| logs.timings.get(name).map(|timing| timing.p99[1]);
        match self {
            Self::Timing { name, percentile } => logs.timings.get(name).map(|timing| match percentile {
                50 => timing.p50[1],
                95 => timing.p95[1],
                _ => timing.p99[1],
            }),
            Self::ActorsGpuShare => Some(p99("gpu-actors")? + p99("gpu-upload")?),
            Self::Resident => logs.window.as_ref().map(|window| window.resident),
            Self::GpuMemory => logs.window.as_ref().and_then(|window| window.gpu_memory),
            Self::Join => logs.join_us,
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

/// What a limit's verdict rests on: the figures judged, and the KPIs the logs gave none for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Grounds {
    pub figures: BTreeMap<String, u64>,
    pub unjudged: Vec<String>,
}

fn said(value: u64, unit: Unit) -> String {
    match unit {
        Unit::Micros => format!("{value} us"),
        Unit::Bytes => format!("{value} bytes"),
    }
}

/// The verdict on a ran rung for one limit, and what it rested on. A scenario's verdict is its own
/// line; a rung run that printed none has broken its contract, which is said as a break of `trial`.
pub fn judge(limit: &Limit, plan: &Plan, logs: &Logs) -> (Verdict, Grounds) {
    let mut judged = Grounds::default();
    let Judged::Budgets(kpis) = &limit.judged else {
        let verdict = match logs.verdict.as_deref() {
            Some("holds") => Verdict::Holds,
            Some(said) if said.starts_with("host-bound ") => Verdict::HostBound(said["host-bound ".len()..].to_owned()),
            Some(said) => Verdict::Breaks(
                said.strip_prefix("breaks ")
                    .unwrap_or(said)
                    .split(", ")
                    .map(|broke| {
                        let (kpi, said) = broke.split_once(' ').unwrap_or((broke, ""));
                        Broke { kpi: kpi.to_owned(), said: said.to_owned() }
                    })
                    .collect(),
            ),
            None => {
                Verdict::Breaks(vec![Broke { kpi: "trial".into(), said: "the scenario printed no verdict".into() }])
            }
        };
        return (verdict, judged);
    };
    let mut broke = Vec::new();
    for kpi in kpis {
        let budget = plan.budget_of(kpi).expect("trials.json names only KPIs with budgets (plan.rs)");
        match Kpi::parse(kpi).expect("trials.json names only KPIs there are (plan.rs)").figure(logs) {
            None => judged.unjudged.push(kpi.clone()),
            Some(figure) => {
                judged.figures.insert(kpi.clone(), figure);
                if figure > budget.limit {
                    broke.push(Broke {
                        kpi: kpi.clone(),
                        said: format!("{} over its {}", said(figure, budget.unit), said(budget.limit, budget.unit)),
                    });
                }
            }
        }
    }
    (if broke.is_empty() { Verdict::Holds } else { Verdict::Breaks(broke) }, judged)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A client log of a window run, its figures as given.
    pub fn client_log(gpu_p99_high: u64, resident: u64, gpu_memory: &str) -> String {
        format!(
            "mark connect-to-playable: 2345.678 ms\n\
             actors: 0 drawn\n\
             window: 1500 frames over 20012 ms, 74.9 fps; process cpu 30000 ms; resident {resident} bytes; gpu memory \
             {gpu_memory}; view 100/100/100 chunks at open, 100/100/100 at close, 900 live pages, 300 runs drawn\n\
             timing gpu [gpu timer]: p50 9000..9500 p95 11000..11500 p99 12000..{gpu_p99_high} max 13000 mean 9100 us, 1490 counted\n\
             timing frame [thread cpu]: p50 3000..3100 p95 4000..4100 p99 5000..5200 max 6000 mean 3000 us, 1500 counted\n\
             timing frame-interval [wall]: p50 13000..13500 p95 14000..14500 p99 15000..15500 max 16000 mean 13300 us, 1500 counted\n\
             untimed gpu frames: 10 of 1500\n"
        )
    }

    #[test]
    fn the_lines_a_window_run_prints_read_as_its_figures() {
        let logs = Logs::read(&client_log(12_500, 300_000_000, "200000000 bytes"));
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
        assert_eq!(logs.timings.len(), 3);
        assert_eq!(
            logs.window,
            Some(Window { frames: 1500, fps: 74.9, resident: 300_000_000, gpu_memory: Some(200_000_000) })
        );
        assert_eq!(logs.join_us, Some(2_345_678));
        assert_eq!(logs.load, ["actors: 0 drawn"]);
        assert!(!logs.unopened());
        let unknown = Logs::read(&client_log(12_500, 1, "unknown"));
        assert_eq!(unknown.window.unwrap().gpu_memory, None);
        let unopened = Logs::read("window: none, the view was not whole in 60000 ms; view 10/9/100 chunks\n");
        assert!(unopened.unopened());
        assert_eq!(unopened.window, None);
    }

    #[test]
    fn a_kpi_reads_its_bucket_upper_bound_and_the_actors_share_adds_two() {
        let mut logs = Logs::read(&client_log(12_500, 1, "unknown"));
        assert_eq!(Kpi::parse("gpu.p99").unwrap().figure(&logs), Some(12_500));
        assert_eq!(Kpi::parse("gpu.p50").unwrap().figure(&logs), Some(9500));
        assert_eq!(Kpi::parse("frame.p95").unwrap().figure(&logs), Some(4100));
        assert_eq!(Kpi::parse("join").unwrap().figure(&logs), Some(2_345_678));
        assert_eq!(Kpi::parse("gpu-memory").unwrap().figure(&logs), None, "unknown is not judged");
        assert_eq!(Kpi::parse("actors.gpu-share").unwrap().figure(&logs), None, "no actors' timings");
        let share = |name: &str, high: u64| (name.to_owned(), Timing { p99: [high - 100, high], ..Timing::default() });
        logs.timings.extend([share("gpu-actors", 3000), share("gpu-upload", 1200)]);
        assert_eq!(Kpi::parse("actors.gpu-share").unwrap().figure(&logs), Some(4200));
        assert_eq!(Kpi::parse("gpu.p90"), None);
        assert_eq!(Kpi::parse(".p99"), None);
    }

    fn plan() -> Plan {
        Plan::parse(
            r#"{"schema": 1, "memory_cap_percent": 80,
                "budgets": [{"kpi": "gpu.p99", "limit_us": 14000, "ref": "D"},
                            {"kpi": "gpu-memory", "limit_bytes": 1000, "ref": "D"}],
                "trials": {"view": {"rungs": [32], "limits": {"frame": ["gpu.p99", "gpu-memory"]}},
                           "players": {"rungs": [1], "limits": {"server": "scenario"}}}}"#,
        )
        .unwrap()
    }

    #[test]
    fn a_ran_rung_holds_within_every_budget_and_breaks_naming_each_figure_over() {
        let plan = plan();
        let frame = &plan.trial(crate::trial::plan::Kind::View).unwrap().limits[0];
        let (verdict, judged) = judge(frame, &plan, &Logs::read(&client_log(14_000, 1, "unknown")));
        assert_eq!(verdict, Verdict::Holds, "a figure at its budget holds");
        assert_eq!(judged.unjudged, ["gpu-memory"]);
        assert_eq!(judged.figures["gpu.p99"], 14_000);
        let (verdict, _) = judge(frame, &plan, &Logs::read(&client_log(14_001, 1, "1001 bytes")));
        assert_eq!(
            verdict,
            Verdict::Breaks(vec![
                Broke { kpi: "gpu.p99".into(), said: "14001 us over its 14000 us".into() },
                Broke { kpi: "gpu-memory".into(), said: "1001 bytes over its 1000 bytes".into() },
            ])
        );
    }

    #[test]
    fn a_scenario_rung_is_judged_by_its_own_line() {
        let plan = plan();
        let server = &plan.trial(crate::trial::plan::Kind::Players).unwrap().limits[0];
        let verdict = |log: &str| judge(server, &plan, &Logs::read(log)).0;
        assert_eq!(verdict("trial: holds\n"), Verdict::Holds);
        assert_eq!(
            verdict("trial: breaks tick.p99 9ms over 8ms, steady 300 kbit/s over 256\n"),
            Verdict::Breaks(vec![
                Broke { kpi: "tick.p99".into(), said: "9ms over 8ms".into() },
                Broke { kpi: "steady".into(), said: "300 kbit/s over 256".into() },
            ])
        );
        assert_eq!(
            verdict("trial: host-bound missed_ticks 2, load_overruns 0\n"),
            Verdict::HostBound("missed_ticks 2, load_overruns 0".into())
        );
        assert!(matches!(verdict("players: 4 seated\n"), Verdict::Breaks(_)), "no verdict printed");
    }
}
