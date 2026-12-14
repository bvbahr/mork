//! One reader of the client's report lines, shared by `frames.rs`, `trial/logs.rs`, `window.rs`,
//! `run/window_smoke.rs` and `capi`'s report-line agreement tests, on top of `timing.rs`.
//!
//! A line of a kind this reader knows that does not read as that kind is a broken instrument and
//! fails `ClientReport::read` with `timing::broken`. Lines of other kinds (free-form client output
//! or server lines) are ignored here.

use std::collections::BTreeMap;

use crate::timing::{Timing, broken, timing};

/// What the `window:` line says when the measured window opened (`client/src/measure.h`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Window {
    pub frames: u64,
    pub fps: f64,
    /// The view was not whole as the window closed (`; not whole at close`).
    pub not_whole_at_close: bool,
    /// The tail after `; short of ` when the window closed short of its frames (e.g. `"300 frames"`).
    pub short_of: Option<String>,
}

impl Window {
    /// Whether the window closed short of the frames a p99 needs.
    pub fn is_short(&self) -> bool {
        self.short_of.is_some()
    }
}

/// The `window:` line of a measured-window run: either an opened window or `window: none, <why>`.
#[derive(Clone, Debug, PartialEq)]
pub enum WindowReport {
    Opened(Window),
    None { reason: String },
}

impl WindowReport {
    /// Why a window run's measured window voids the run (`frames.rs`), or `None` when the window
    /// opened, stayed whole and ran its frames.
    pub fn void_reason(&self) -> Option<String> {
        match self {
            Self::None { reason } => Some(format!("its measured window never opened: {reason}")),
            Self::Opened(window) => {
                let mut reason = String::new();
                if window.not_whole_at_close {
                    reason.push_str("the view was not whole as its measured window closed");
                }
                if let Some(short_of) = &window.short_of {
                    if !reason.is_empty() {
                        reason.push_str(", and ");
                    }
                    reason.push_str("its measured window closed short of ");
                    reason.push_str(short_of);
                }
                (!reason.is_empty()).then_some(reason)
            }
        }
    }
}

/// What the client held as its visit ended, by its `memory at exit:` line (`client/src/report.h`).
/// Each is `None` where the client could not read it (`unknown`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Memory {
    /// `None` is a broken read, as the system always says what a process holds.
    pub resident: Option<u64>,
    /// `None` where the driver does not say: not judged, never held.
    pub gpu_memory: Option<u64>,
}

/// One frozen memory block line (`memory <block> frozen: ...`, `client/src/report.c`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrozenMemory {
    pub block_bytes: u64,
    pub footprints_bytes: u64,
    pub resident_bytes: Option<u64>,
}

/// `untimed gpu frames: <untimed> of <frames>` (`client/src/window_main.c`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UntimedGpu {
    pub untimed: u64,
    pub frames: u64,
}

/// The client workers' queue pressure over the whole run (`client/src/report.c`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Queue {
    pub refused: u64,
    pub most_out: u64,
    pub capacity: u64,
}

/// Whether the client's session was still held when a shot was taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionState {
    Held,
    Ended,
}

/// One `shot:` line (`client/src/window_main.c`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shot {
    Viewpoint { name: String, session: SessionState },
    Eyes { session: SessionState },
    Ui { name: String },
}

/// One `display:` line (`client/src/display.h`, `client/src/display_line.c`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisplayInfo {
    /// Everything after `display: `, as the render path carries it.
    pub raw: String,
    pub backend: String,
    pub compositor: String,
    pub window_manager: String,
    pub width: u32,
    pub height: u32,
}

/// One `check: viewpoint ...` line (`client/src/window_main.c`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CheckViewpoint {
    Judged { name: String, counts: BTreeMap<String, u64> },
    Unjudged { name: String },
}

/// Per-cause unjudged breakdown on `builds predicted:` (`core/src/predict/builds.rs`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UnjudgedCauses {
    pub fallback: u64,
    pub unready: u64,
    pub crowded: u64,
    pub full_frame: u64,
    pub no_slot: u64,
    pub table_full: u64,
}

/// Parsed `builds predicted:` summary line (`core/src/predict/builds.rs#BuildReportLine`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BuildsReport {
    pub raw: String,
    pub sent: u64,
    pub judged_landed: u64,
    pub judged_denied: u64,
    pub judged_unjudged: u64,
    pub unjudged_causes: UnjudgedCauses,
    pub outcomes_landed: u64,
    pub outcomes_denied: u64,
    pub outcomes_unstored: u64,
    pub outcomes_dropped: u64,
    pub outcomes_refused: u64,
    pub rollbacks: u64,
    pub mispredicted: u64,
    pub missed: u64,
    pub overlays: u64,
    pub remeshes: u64,
    pub slots_peak: u64,
    pub waits: u64,
    pub wait_total_us: u64,
    pub wait_max_us: u64,
}

/// All client report lines parsed from a client log.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClientReport {
    pub timings: BTreeMap<String, Timing>,
    pub marks: BTreeMap<String, Option<u64>>,
    pub frozen_memory: BTreeMap<String, FrozenMemory>,
    pub memory: Option<Memory>,
    pub untimed_gpu: Option<UntimedGpu>,
    pub window: Option<WindowReport>,
    pub window_line: Option<String>,
    pub shots: Vec<Shot>,
    pub display: Option<DisplayInfo>,
    pub checks: Vec<CheckViewpoint>,
    pub beam_exposure: Vec<String>,
    pub queue: Option<Queue>,
    pub actors: Vec<String>,
    pub walk_moving: Option<String>,
    pub walk_stationary: Option<String>,
    pub builds_predicted: Option<BuildsReport>,
}

/// Parses a `window:` line (`window: none, <why>` or `window: <frames> frames over <ms> ms, <fps> fps; ...`).
pub fn parse_window_line(line: &str) -> Option<WindowReport> {
    if let Some(reason) = line.strip_prefix("window: none, ") {
        return (!reason.is_empty()).then(|| WindowReport::None { reason: reason.to_owned() });
    }
    if line.starts_with("window: none") {
        return None;
    }
    let parts: Vec<&str> = line.strip_prefix("window: ")?.split("; ").collect();
    let first: Vec<&str> = parts.first()?.split_whitespace().collect();
    Some(WindowReport::Opened(Window {
        frames: first.first()?.parse().ok()?,
        fps: first.get(first.iter().position(|word| *word == "fps")?.checked_sub(1)?)?.parse().ok()?,
        not_whole_at_close: parts.contains(&"not whole at close"),
        short_of: parts.iter().find_map(|part| part.strip_prefix("short of ").map(str::to_owned)),
    }))
}

/// Parses the first `window:` line in `text`, without failing on other lines (used before the void
/// verdict, when a failed client may have left truncated output elsewhere in the log).
pub fn first_window_in(text: &str) -> Option<WindowReport> {
    text.lines().find(|line| line.starts_with("window: ")).and_then(parse_window_line)
}

/// Parses `memory at exit: resident <bytes> bytes|unknown; gpu memory <bytes> bytes|unknown`.
pub fn parse_memory_at_exit(line: &str) -> Option<Memory> {
    let (resident, gpu_memory) = line.strip_prefix("memory at exit: resident ")?.split_once("; gpu memory ")?;
    Some(Memory {
        resident: parse_bytes_or_unknown(resident).ok()?,
        gpu_memory: parse_bytes_or_unknown(gpu_memory).ok()?,
    })
}

/// Parses `memory <block> frozen: block <bytes> bytes, footprints <bytes> bytes, resident <bytes> bytes|unknown`.
pub fn parse_frozen_memory(line: &str) -> Option<(&str, FrozenMemory)> {
    let rest = line.strip_prefix("memory ")?;
    let (block, rest) = rest.split_once(" frozen: block ")?;
    if block.is_empty() || block.contains(char::is_whitespace) {
        return None;
    }
    let (block_str, rest) = rest.split_once(" bytes, footprints ")?;
    let (footprints_str, resident_str) = rest.split_once(" bytes, resident ")?;
    Some((
        block,
        FrozenMemory {
            block_bytes: block_str.parse().ok()?,
            footprints_bytes: footprints_str.parse().ok()?,
            resident_bytes: parse_bytes_or_unknown(resident_str).ok()?,
        },
    ))
}

fn parse_bytes_or_unknown(said: &str) -> Result<Option<u64>, ()> {
    match said {
        "unknown" => Ok(None),
        _ => said.strip_suffix(" bytes").and_then(|num| num.parse().ok()).map(Some).ok_or(()),
    }
}

/// Parses `mark <name>: <ms>.<thousandths> ms` (in microseconds) or `mark <name>: unknown, <why>`.
pub fn parse_mark(line: &str) -> Option<(&str, Option<u64>)> {
    let (name, said) = line.strip_prefix("mark ")?.split_once(": ")?;
    if name.is_empty() {
        return None;
    }
    if said.starts_with("unknown, ") {
        return Some((name, None));
    }
    let (whole, thousandths) = said.strip_suffix(" ms")?.split_once('.')?;
    let (whole, part): (u64, u64) = (whole.parse().ok()?, thousandths.parse().ok()?);
    (thousandths.len() == 3).then_some((name, Some(whole * 1000 + part)))
}

/// Parses `untimed gpu frames: <untimed> of <frames>`.
pub fn parse_untimed_gpu(line: &str) -> Option<UntimedGpu> {
    let (untimed, frames) = line.strip_prefix("untimed gpu frames: ")?.split_once(" of ")?;
    Some(UntimedGpu { untimed: untimed.parse().ok()?, frames: frames.parse().ok()? })
}

/// Parses `queue: <n> refused, at most <n> out of <n>`.
pub fn parse_queue(line: &str) -> Option<Queue> {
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

/// Parses `shot: viewpoint ...`, `shot: eyes, ...`, or `shot: ui ...`.
pub fn parse_shot(line: &str) -> Option<Shot> {
    let rest = line.strip_prefix("shot: ")?;
    if let Some(ui) = rest.strip_prefix("ui ") {
        return (!ui.is_empty()).then(|| Shot::Ui { name: ui.to_owned() });
    }
    if let Some(eyes) = rest.strip_prefix("eyes, ") {
        let (before_session, session) = eyes.rsplit_once(", session ")?;
        let session = parse_session_state(session)?;
        // Validate `<runs> runs of <quads> quads drawn, <asked> builds asked, the last <ms> ms before`.
        let (runs_part, rest) = before_session.split_once(" runs of ")?;
        let _: u64 = runs_part.parse().ok()?;
        let (quads_part, rest) = rest.split_once(" quads drawn, ")?;
        let _: u64 = quads_part.parse().ok()?;
        let (asked_part, rest) = rest.split_once(" builds asked, the last ")?;
        let _: u64 = asked_part.parse().ok()?;
        let ms_part = rest.strip_suffix(" ms before")?;
        let _: u64 = ms_part.parse().ok()?;
        return Some(Shot::Eyes { session });
    }
    if let Some(vp) = rest.strip_prefix("viewpoint ") {
        let (name, rest) = vp.split_once(", ")?;
        if name.is_empty() {
            return None;
        }
        let (before_session, session) = rest.rsplit_once(", session ")?;
        let session = parse_session_state(session)?;
        let (runs_part, quads_part) = before_session.split_once(" runs of ")?;
        let _: u64 = runs_part.parse().ok()?;
        let quads_part = quads_part.strip_suffix(" quads drawn")?;
        let _: u64 = quads_part.parse().ok()?;
        return Some(Shot::Viewpoint { name: name.to_owned(), session });
    }
    None
}

fn parse_session_state(said: &str) -> Option<SessionState> {
    match said {
        "held" => Some(SessionState::Held),
        "ended" => Some(SessionState::Ended),
        _ => None,
    }
}

/// Parses `display: <backend>, compositor <on|off|unknown>, window manager <name>, window <w>x<h>`.
pub fn parse_display_line(line: &str) -> Option<DisplayInfo> {
    let raw = line.strip_prefix("display: ")?;
    let (backend, rest) = raw.split_once(", compositor ")?;
    let (compositor, rest) = rest.split_once(", window manager ")?;
    let (window_manager, size) = rest.split_once(", window ")?;
    let (w, h) = size.split_once('x')?;
    if backend.is_empty() || window_manager.is_empty() {
        return None;
    }
    if !matches!(compositor, "on" | "off" | "unknown") {
        return None;
    }
    Some(DisplayInfo {
        raw: raw.to_owned(),
        backend: backend.to_owned(),
        compositor: compositor.to_owned(),
        window_manager: window_manager.to_owned(),
        width: w.parse().ok()?,
        height: h.parse().ok()?,
    })
}

/// Finds and parses the first `display:` line in `text`, returning its raw payload after `display: `.
pub fn first_display_in(text: &str) -> Option<&str> {
    text.lines().find(|line| line.starts_with("display: ")).and_then(|line| {
        parse_display_line(line)?;
        line.strip_prefix("display: ")
    })
}

/// Parses `check: viewpoint ...`.
pub fn parse_check_viewpoint(line: &str) -> Option<CheckViewpoint> {
    let rest = line.strip_prefix("check: viewpoint ")?;
    if let Some((name, after_name)) = rest.split_once(", ") {
        if name.is_empty() {
            return None;
        }
        let mut counts = BTreeMap::new();
        for part in after_name.split(", ") {
            if part.starts_with("worst ") {
                break;
            }
            let (count_str, kind) = part.split_once(' ')?;
            let count: u64 = count_str.parse().ok()?;
            counts.insert(kind.to_owned(), count);
        }
        return counts.contains_key("samples").then(|| CheckViewpoint::Judged { name: name.to_owned(), counts });
    }
    let name = rest.split_whitespace().next()?;
    (!name.is_empty()).then(|| CheckViewpoint::Unjudged { name: name.to_owned() })
}

/// Parses `builds predicted: ...`, including its required per-cause unjudged breakdown
/// (`(... fallback / ... unready / ... crowded / ... full-frame / ... no-slot / ... table-full)`).
pub fn parse_builds_predicted(line: &str) -> Option<BuildsReport> {
    let rest = line.strip_prefix("builds predicted: sent ")?;
    let (sent_s, rest) = rest.split_once(", judged ")?;
    let (judged_landed_s, rest) = rest.split_once(" landed / ")?;
    let (judged_denied_s, rest) = rest.split_once(" denied / ")?;
    let (judged_unjudged_s, rest) = rest.split_once(" unjudged (")?;
    let (causes_str, rest) = rest.split_once("), outcomes ")?;
    let unjudged_causes = parse_unjudged_causes(causes_str)?;
    let (outcomes_landed_s, rest) = rest.split_once(" landed / ")?;
    let (outcomes_denied_s, rest) = rest.split_once(" denied / ")?;
    let (outcomes_unstored_s, rest) = rest.split_once(" unstored / ")?;
    let (outcomes_dropped_s, rest) = rest.split_once(" dropped / ")?;
    let (outcomes_refused_s, rest) = rest.split_once(" refused, rollbacks ")?;
    let (rollbacks_s, rest) = rest.split_once(", mispredicted ")?;
    let (mispredicted_s, rest) = rest.split_once(", missed ")?;
    let (missed_s, rest) = rest.split_once(", overlays ")?;
    let (overlays_s, rest) = rest.split_once(", remeshes ")?;
    let (remeshes_s, rest) = rest.split_once(", slots peak ")?;
    let (slots_peak_s, rest) = rest.split_once(", waits ")?;
    let (waits_s, rest) = rest.split_once(" (total ")?;
    let (wait_total_s, rest) = rest.split_once(" us, max ")?;
    let wait_max_s = rest.strip_suffix(" us)")?;
    Some(BuildsReport {
        raw: line.to_owned(),
        sent: sent_s.parse().ok()?,
        judged_landed: judged_landed_s.parse().ok()?,
        judged_denied: judged_denied_s.parse().ok()?,
        judged_unjudged: judged_unjudged_s.parse().ok()?,
        unjudged_causes,
        outcomes_landed: outcomes_landed_s.parse().ok()?,
        outcomes_denied: outcomes_denied_s.parse().ok()?,
        outcomes_unstored: outcomes_unstored_s.parse().ok()?,
        outcomes_dropped: outcomes_dropped_s.parse().ok()?,
        outcomes_refused: outcomes_refused_s.parse().ok()?,
        rollbacks: rollbacks_s.parse().ok()?,
        mispredicted: mispredicted_s.parse().ok()?,
        missed: missed_s.parse().ok()?,
        overlays: overlays_s.parse().ok()?,
        remeshes: remeshes_s.parse().ok()?,
        slots_peak: slots_peak_s.parse().ok()?,
        waits: waits_s.parse().ok()?,
        wait_total_us: wait_total_s.parse().ok()?,
        wait_max_us: wait_max_s.parse().ok()?,
    })
}

fn parse_unjudged_causes(text: &str) -> Option<UnjudgedCauses> {
    let (fallback_s, rest) = text.split_once(" fallback / ")?;
    let (unready_s, rest) = rest.split_once(" unready / ")?;
    let (crowded_s, rest) = rest.split_once(" crowded / ")?;
    let (full_frame_s, rest) = rest.split_once(" full-frame / ")?;
    let (no_slot_s, rest) = rest.split_once(" no-slot / ")?;
    let table_full_s = rest.strip_suffix(" table-full")?;
    Some(UnjudgedCauses {
        fallback: fallback_s.parse().ok()?,
        unready: unready_s.parse().ok()?,
        crowded: crowded_s.parse().ok()?,
        full_frame: full_frame_s.parse().ok()?,
        no_slot: no_slot_s.parse().ok()?,
        table_full: table_full_s.parse().ok()?,
    })
}

impl ClientReport {
    /// Parses every known client report line in `text`; returns `Err(broken(line))` on the first
    /// line of a known kind that does not read as that kind.
    pub fn read(text: &str) -> Result<Self, String> {
        let mut report = Self::default();
        for line in text.lines() {
            if line.starts_with("timing ") {
                let (name, _, figures) = timing(line).ok_or_else(|| broken(line))?;
                report.timings.insert(name.to_owned(), figures);
            } else if line.starts_with("mark ") {
                let (name, span) = parse_mark(line).ok_or_else(|| broken(line))?;
                report.marks.insert(name.to_owned(), span);
            } else if line.starts_with("memory at exit: ") {
                report.memory = Some(parse_memory_at_exit(line).ok_or_else(|| broken(line))?);
            } else if line.starts_with("memory ") {
                let (block, frozen) = parse_frozen_memory(line).ok_or_else(|| broken(line))?;
                report.frozen_memory.insert(block.to_owned(), frozen);
            } else if line.starts_with("untimed gpu frames: ") {
                report.untimed_gpu = Some(parse_untimed_gpu(line).ok_or_else(|| broken(line))?);
            } else if line.starts_with("window: ") {
                let parsed = parse_window_line(line).ok_or_else(|| broken(line))?;
                if report.window.is_none() {
                    report.window = Some(parsed);
                    report.window_line = Some(line.to_owned());
                }
            } else if line.starts_with("shot: ") {
                report.shots.push(parse_shot(line).ok_or_else(|| broken(line))?);
            } else if line.starts_with("display: ") {
                let parsed = parse_display_line(line).ok_or_else(|| broken(line))?;
                report.display.get_or_insert(parsed);
            } else if line.starts_with("check: viewpoint ") {
                report.checks.push(parse_check_viewpoint(line).ok_or_else(|| broken(line))?);
            } else if line.starts_with("beam-exposure ") {
                report.beam_exposure.push(line.to_owned());
            } else if line.starts_with("queue: ") {
                report.queue = Some(parse_queue(line).ok_or_else(|| broken(line))?);
            } else if line.starts_with("actors: ") {
                report.actors.push(line.to_owned());
            } else if line.starts_with("walk moving: ") {
                if !line.starts_with("walk moving: path ") {
                    return Err(broken(line));
                }
                report.walk_moving = Some(line.to_owned());
            } else if line.starts_with("walk stationary: ") {
                if !line.starts_with("walk stationary: eligible ") {
                    return Err(broken(line));
                }
                report.walk_stationary = Some(line.to_owned());
            } else if line.starts_with("builds predicted: ") {
                report.builds_predicted = Some(parse_builds_predicted(line).ok_or_else(|| broken(line))?);
            }
        }
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_frozen_memory_untimed_shots_display_checks_and_builds() {
        let log = "\
display: x11, compositor off, window manager none, window 1280x720
mark launch-to-main: 4.500 ms
mark launch-to-init: unknown, the system does not say when the process started
memory process frozen: block 1024 bytes, footprints 1024 bytes, resident 4096 bytes
memory ui frozen: block 512 bytes, footprints 1536 bytes, resident unknown
shot: viewpoint near, 10 runs of 64 quads drawn, session held
shot: eyes, 6539 runs of 16 quads drawn, 1 builds asked, the last 210 ms before, session ended
shot: ui main
check: viewpoint near, 120 samples, 110 judged, 50 lit, 10 carried, 20 beamed, 5 actors, 3 coarse, 2 coarse-beamed, 10 skipped, 0 outside, 0 darker, worst 0.000 levels at voxel (0, 0, 0), 1.2 ms over 3 frames
check: viewpoint dark never settled in 60 frames
untimed gpu frames: 2 of 100
beam-exposure all (published/listed:frames): 0/0:100
builds predicted: sent 14, judged 10 landed / 3 denied / 1 unjudged (0 fallback / 0 unready / 1 crowded / 0 full-frame / 0 no-slot / 0 table-full), outcomes 9 landed / 3 denied / 1 unstored / 0 dropped / 1 refused, rollbacks 2, mispredicted 2, missed 0, overlays 11, remeshes 29, slots peak 3, waits 4 (total 1250 us, max 500 us)
memory at exit: resident 123 bytes; gpu memory unknown
";
        let report = ClientReport::read(log).unwrap();
        assert_eq!(
            report.display,
            Some(DisplayInfo {
                raw: "x11, compositor off, window manager none, window 1280x720".into(),
                backend: "x11".into(),
                compositor: "off".into(),
                window_manager: "none".into(),
                width: 1280,
                height: 720,
            })
        );
        assert_eq!(report.marks["launch-to-main"], Some(4500));
        assert_eq!(report.marks["launch-to-init"], None);
        assert_eq!(
            report.frozen_memory["process"],
            FrozenMemory { block_bytes: 1024, footprints_bytes: 1024, resident_bytes: Some(4096) }
        );
        assert_eq!(
            report.frozen_memory["ui"],
            FrozenMemory { block_bytes: 512, footprints_bytes: 1536, resident_bytes: None }
        );
        assert_eq!(
            report.shots,
            vec![
                Shot::Viewpoint { name: "near".into(), session: SessionState::Held },
                Shot::Eyes { session: SessionState::Ended },
                Shot::Ui { name: "main".into() },
            ]
        );
        assert_eq!(report.untimed_gpu, Some(UntimedGpu { untimed: 2, frames: 100 }));
        assert_eq!(report.checks.len(), 2);
        match &report.checks[0] {
            CheckViewpoint::Judged { name, counts } => {
                assert_eq!(name, "near");
                assert_eq!(counts["carried"], 10);
                assert_eq!(counts["coarse-beamed"], 2);
                assert_eq!(counts["actors"], 5);
            }
            CheckViewpoint::Unjudged { .. } => panic!("expected judged"),
        }
        assert_eq!(report.checks[1], CheckViewpoint::Unjudged { name: "dark".into() });
        let builds = report.builds_predicted.as_ref().unwrap();
        assert_eq!((builds.sent, builds.judged_landed, builds.outcomes_landed, builds.overlays), (14, 10, 9, 11));
        assert_eq!(
            builds.unjudged_causes,
            UnjudgedCauses { fallback: 0, unready: 0, crowded: 1, full_frame: 0, no_slot: 0, table_full: 0 }
        );
    }

    #[test]
    fn window_void_reasons_match_each_condition() {
        let unopened =
            parse_window_line("window: none, the view was not whole in 60000 ms; view 10/9/100 chunks").unwrap();
        assert_eq!(
            unopened.void_reason().as_deref(),
            Some("its measured window never opened: the view was not whole in 60000 ms; view 10/9/100 chunks")
        );
        let whole = parse_window_line("window: 1200 frames over 20000 ms, 60 fps").unwrap();
        assert_eq!(whole.void_reason(), None);
        let unwhole = parse_window_line("window: 1200 frames over 20000 ms, 60 fps; not whole at close").unwrap();
        assert_eq!(unwhole.void_reason().as_deref(), Some("the view was not whole as its measured window closed"));
        let short = parse_window_line("window: 900 frames over 60000 ms, 15 fps; short of 300 frames").unwrap();
        assert_eq!(short.void_reason().as_deref(), Some("its measured window closed short of 300 frames"));
        let both =
            parse_window_line("window: 900 frames over 60000 ms, 15 fps; not whole at close; short of 300 frames")
                .unwrap();
        assert_eq!(
            both.void_reason().as_deref(),
            Some(
                "the view was not whole as its measured window closed, and its measured window closed short of 300 frames"
            )
        );
    }

    #[test]
    fn malformed_known_report_lines_are_rejected() {
        for bad in [
            "memory process frozen: block 10 bytes",
            "memory bogus: 123",
            "untimed gpu frames: 2",
            "shot: viewpoint near, session held",
            "shot: eyes, bad",
            "display: x11, compositor maybe, window manager none, window 1280x720",
            "display: x11, compositor off, window manager none, window wide",
            "window: none",
            "builds predicted: sent 5",
            "builds predicted: sent 5, judged 4 landed / 0 denied / 1 unjudged, \
             outcomes 4 landed / 0 denied / 0 unstored / 0 dropped / 0 refused, \
             rollbacks 0, mispredicted 0, missed 0, overlays 4, remeshes 8, \
             slots peak 2, waits 0 (total 0 us, max 0 us)",
            "walk moving: bad",
            "walk stationary: bad",
        ] {
            assert!(ClientReport::read(bad).is_err(), "expected error for: {bad}");
        }
    }
}
