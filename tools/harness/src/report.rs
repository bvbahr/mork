//! One reader of the client's report lines, shared by `frames.rs`, `trial/logs.rs`, `window.rs`,
//! `run/window_smoke.rs` and `capi`'s report-line agreement tests, on top of `timing.rs`.
//!
//! A line of a kind this reader knows that does not read as that kind is a broken instrument and
//! fails `ClientReport::read` with `timing::broken`. Lines of other kinds (free-form client output
//! or server lines, the server's `builds: applied …` among them) are ignored here.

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

/// What the frozen session block holds for the drawn actors (`memory session actors:`,
/// `client/src/report.c`): the table's slots and the bytes over a session of the same spec drawing none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SessionActors {
    pub slots: u64,
    pub bytes: u64,
}

/// `untimed gpu frames: <untimed> of <frames>` (`client/src/window_main.c`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UntimedGpu {
    pub untimed: u64,
    pub frames: u64,
}

/// `cracks: <fewest> to <most> runs, ... chunks, ... cracks drawn over <frames> frames` (`client/src/terrain.c`):
/// of each, the fewest and the most a counted frame drew.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CracksDrawn {
    pub runs: (u64, u64),
    pub chunks: (u64, u64),
    pub cracks: (u64, u64),
    pub frames: u64,
}

/// `struck: <fewest> to <most> plants, one aimed at in <aimed> of <frames> frames` (`client/src/plants_render.c`): the
/// fewest and the most plants a counted frame drew struck, and how many frames drew one as aimed at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StruckDrawn {
    pub plants: (u64, u64),
    pub aimed: u64,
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

/// What a picture of the world held, as its `shot:` line says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drawn {
    /// Runs of terrain quads drawn.
    pub terrain_runs: u64,
    /// Actors submitted as the view may see them, the client's own among them where the view is not from its eyes.
    pub actors: u64,
}

/// One `shot:` line (`client/src/window_main.c`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shot {
    Viewpoint { name: String, session: SessionState, drawn: Drawn },
    Eyes { session: SessionState, drawn: Drawn },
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

/// What a player's replays came to, as `walk moving:` and `walk stationary:` each give it
/// (`capi/src/walk_report.rs#write_counts`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WalkCounts {
    pub eligible: u64,
    pub comparable: u64,
    pub corrected: u64,
    pub corrected_on_wire: u64,
    pub corrected_state_only: u64,
    pub unmatched_unshown: u64,
    pub unmatched_overtaken: u64,
    pub stalls: u64,
    pub fallbacks_entered: u64,
    pub fallbacks_left: u64,
    pub fallback_jumps: u64,
    pub ring_overflows: u64,
    pub holes: u64,
    pub fenced: u64,
    pub too_far: u64,
    pub refusals: u64,
    pub seeds: u64,
    pub resets: u64,
    pub steps: u64,
}

/// The `walk moving:` line: the part of the visit in which the player moved
/// (`capi/src/walk_report.rs#write_walk`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WalkMoving {
    pub path_m: f64,
    pub ticks: u64,
    pub words: u64,
    pub counts: WalkCounts,
    pub steps_at_most: u64,
    pub largest_correction_m: f64,
    pub rtt_ms: u64,
    pub lead_ticks: u64,
    pub clipped: u64,
}

/// A `refetches:` line, or the `settling refetches:` one: what the view fetched again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Refetches {
    pub chunks: u64,
    pub columns: u64,
    pub digests_differing: u64,
}

/// The visit log's `settled: at server tick <n>, <m> ticks heard` (`client/src/visit.c`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Settled {
    pub server_tick: u64,
    pub heard: u64,
}

/// What the lines of a shuttling walk say of it and of the client's squares (`stretch: …`, `square frames: …`);
/// all zero where there are none. Both are of the frames of the walk alone, after the join.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shuttle {
    pub turned_back: bool,
    /// Frames of its stretches a square was being made in, and chunks of a left square let go in them.
    pub made_in: u64,
    pub let_go: u64,
    /// Frames filed under a square being made, and under a left square's chunks being let go.
    pub making_frames: u64,
    pub letting_frames: u64,
}

impl Shuttle {
    /// Adds one stretch's line, without its `stretch: leg `.
    fn stretch(&mut self, rest: &str) -> Option<()> {
        let mut cursor = Cursor(rest);
        self.turned_back |= cursor.count(" along ")? > 0;
        if let Some((_, squares)) = rest.split_once("; a square made in ") {
            let mut cursor = Cursor(squares);
            self.made_in += cursor.count(" frames, ")?;
            self.let_go += cursor.count(" chunks let go")?;
            cursor.finished()?;
        }
        Some(())
    }
}

/// All client report lines parsed from a client log.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClientReport {
    pub timings: BTreeMap<String, Timing>,
    pub marks: BTreeMap<String, Option<u64>>,
    pub frozen_memory: BTreeMap<String, FrozenMemory>,
    pub memory: Option<Memory>,
    pub session_actors: Option<SessionActors>,
    pub untimed_gpu: Option<UntimedGpu>,
    pub window: Option<WindowReport>,
    pub window_line: Option<String>,
    pub shots: Vec<Shot>,
    pub display: Option<DisplayInfo>,
    pub checks: Vec<CheckViewpoint>,
    pub beam_exposure: Vec<String>,
    pub queue: Option<Queue>,
    pub actors: Vec<String>,
    pub walk_moving: Option<WalkMoving>,
    pub walk_stationary: Option<WalkCounts>,
    /// The same two lines as the client printed them when its view settled (`--settle`).
    pub settling_walk_moving: Option<WalkMoving>,
    pub settling_walk_stationary: Option<WalkCounts>,
    /// Missing whenever the measured window closed, which is no contradiction.
    pub refetches: Option<Refetches>,
    pub settling_refetches: Option<Refetches>,
    pub settled: Option<Settled>,
    pub builds_predicted: Option<BuildsReport>,
    /// The `builds: <n> asked of the server` line (`client/src/window_main.c`).
    pub builds_asked: Option<u64>,
    /// The rejoins whose old session's block the client said it gave back (`rejoin: … to the block given back`).
    pub rejoins: u64,
    pub shuttle: Shuttle,
    pub cracks_drawn: Option<CracksDrawn>,
    pub struck_drawn: Option<StruckDrawn>,
}

/// A line read piece by piece: literal words and the whole numbers between them.
struct Cursor<'a>(&'a str);

impl Cursor<'_> {
    fn literal(&mut self, text: &str) -> Option<()> {
        self.0 = self.0.strip_prefix(text)?;
        Some(())
    }

    /// The whole number the line goes on with, then the literal `then` after it.
    fn count(&mut self, then: &str) -> Option<u64> {
        let number = self.number()?;
        self.literal(then)?;
        Some(number)
    }

    fn number<T: std::str::FromStr>(&mut self) -> Option<T> {
        let end = self.0.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(self.0.len());
        let (number, rest) = self.0.split_at(end);
        self.0 = rest;
        number.parse().ok()
    }

    fn finished(&self) -> Option<()> {
        self.0.is_empty().then_some(())
    }
}

/// Reads the counts both walk lines carry, up to and including the number of their `steps`.
fn read_counts(cursor: &mut Cursor<'_>) -> Option<WalkCounts> {
    cursor.literal("eligible ")?;
    let eligible = cursor.count(", comparable ")?;
    let comparable = cursor.count(", corrected ")?;
    let corrected = cursor.count(" (")?;
    let corrected_on_wire = cursor.count(" on the wire, ")?;
    let corrected_state_only = cursor.count(" state only), unmatched ")?;
    let unmatched_unshown = cursor.count(" unshown and ")?;
    let unmatched_overtaken = cursor.count(" overtaken, stalls ")?;
    let stalls = cursor.count(", fallbacks ")?;
    let fallbacks_entered = cursor.count(" entered and ")?;
    let fallbacks_left = cursor.count(" left (")?;
    let fallback_jumps = cursor.count(" jumps), ring overflows ")?;
    let ring_overflows = cursor.count(", holes ")?;
    let holes = cursor.count(", fenced ")?;
    let fenced = cursor.count(", too far ")?;
    let too_far = cursor.count(", refusals ")?;
    let refusals = cursor.count(", seeds ")?;
    let seeds = cursor.count(", resets ")?;
    let resets = cursor.count(", steps ")?;
    let steps = cursor.number()?;
    Some(WalkCounts {
        eligible,
        comparable,
        corrected,
        corrected_on_wire,
        corrected_state_only,
        unmatched_unshown,
        unmatched_overtaken,
        stalls,
        fallbacks_entered,
        fallbacks_left,
        fallback_jumps,
        ring_overflows,
        holes,
        fenced,
        too_far,
        refusals,
        seeds,
        resets,
        steps,
    })
}

/// Parses the rest of a `walk moving: ` line after its prefix.
pub fn parse_walk_moving(rest: &str) -> Option<WalkMoving> {
    let mut cursor = Cursor(rest);
    cursor.literal("path ")?;
    let path_m = cursor.number()?;
    cursor.literal(" m over ")?;
    let ticks = cursor.count(" ticks (")?;
    let words = cursor.count(" words), ")?;
    let counts = read_counts(&mut cursor)?;
    cursor.literal(", steps at most ")?;
    let steps_at_most = cursor.count(" for one base, the visit's largest correction ")?;
    let largest_correction_m = cursor.number()?;
    cursor.literal(" m, round trip ")?;
    let rtt_ms = cursor.count(" ms, inputs ")?;
    let lead_ticks = cursor.count(" ticks ahead (")?;
    let clipped = cursor.count(" clipped)")?;
    cursor.finished()?;
    Some(WalkMoving { path_m, ticks, words, counts, steps_at_most, largest_correction_m, rtt_ms, lead_ticks, clipped })
}

/// Parses the rest of a `walk stationary: ` line after its prefix.
pub fn parse_walk_stationary(rest: &str) -> Option<WalkCounts> {
    let mut cursor = Cursor(rest);
    let counts = read_counts(&mut cursor)?;
    cursor.finished()?;
    Some(counts)
}

/// Parses the rest of a `refetches: ` or `settling refetches: ` line after its prefix.
pub fn parse_refetches(rest: &str) -> Option<Refetches> {
    let mut cursor = Cursor(rest);
    cursor.literal("chunks ")?;
    let chunks = cursor.count(", columns ")?;
    let columns = cursor.count(", digests differing ")?;
    let digests_differing = cursor.number()?;
    cursor.finished()?;
    Some(Refetches { chunks, columns, digests_differing })
}

/// Parses the rest of a `settled: ` line after its prefix.
pub fn parse_settled(rest: &str) -> Option<Settled> {
    let mut cursor = Cursor(rest);
    cursor.literal("at server tick ")?;
    let server_tick = cursor.count(", ")?;
    let heard = cursor.count(" ticks heard")?;
    cursor.finished()?;
    Some(Settled { server_tick, heard })
}

/// Parses the rest of a `builds: ` line after its prefix.
pub fn parse_builds_asked(rest: &str) -> Option<u64> {
    let mut cursor = Cursor(rest);
    let asked = cursor.count(" asked of the server")?;
    cursor.finished()?;
    Some(asked)
}

/// Parses the rest of a `struck: ` line after its prefix.
pub fn parse_struck_drawn(rest: &str) -> Option<StruckDrawn> {
    let mut cursor = Cursor(rest);
    let plants = (cursor.count(" to ")?, cursor.count(" plants, one aimed at in ")?);
    let aimed = cursor.count(" of ")?;
    let frames = cursor.count(" frames")?;
    cursor.finished()?;
    Some(StruckDrawn { plants, aimed, frames })
}

/// Parses the rest of a `cracks: ` line after its prefix.
pub fn parse_cracks_drawn(rest: &str) -> Option<CracksDrawn> {
    let mut cursor = Cursor(rest);
    let mut spread = |then| Some((cursor.count(" to ")?, cursor.count(then)?));
    let runs = spread(" runs, ")?;
    let chunks = spread(" chunks, ")?;
    let cracks = spread(" cracks drawn over ")?;
    let frames = cursor.count(" frames")?;
    cursor.finished()?;
    Some(CracksDrawn { runs, chunks, cracks, frames })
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

/// Parses `memory session actors: <slots> slots, <bytes> bytes over a session of none`.
pub fn parse_session_actors(line: &str) -> Option<SessionActors> {
    let rest = line.strip_prefix("memory session actors: ")?;
    let (slots, rest) = rest.split_once(" slots, ")?;
    let bytes = rest.strip_suffix(" bytes over a session of none")?;
    Some(SessionActors { slots: slots.parse().ok()?, bytes: bytes.parse().ok()? })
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
        // Validate `<runs> runs of <quads> quads drawn, <actors> actors submitted, <asked> builds asked, the last <ms> ms before`.
        let (runs_part, rest) = before_session.split_once(" runs of ")?;
        let terrain_runs = runs_part.parse().ok()?;
        let (quads_part, rest) = rest.split_once(" quads drawn, ")?;
        let _: u64 = quads_part.parse().ok()?;
        let (actors_part, rest) = rest.split_once(" actors submitted, ")?;
        let actors = actors_part.parse().ok()?;
        let (asked_part, rest) = rest.split_once(" builds asked, the last ")?;
        let _: u64 = asked_part.parse().ok()?;
        let ms_part = rest.strip_suffix(" ms before")?;
        let _: u64 = ms_part.parse().ok()?;
        return Some(Shot::Eyes { session, drawn: Drawn { terrain_runs, actors } });
    }
    if let Some(vp) = rest.strip_prefix("viewpoint ") {
        let (name, rest) = vp.split_once(", ")?;
        if name.is_empty() {
            return None;
        }
        let (before_session, session) = rest.rsplit_once(", session ")?;
        let session = parse_session_state(session)?;
        let (runs_part, quads_part) = before_session.split_once(" runs of ")?;
        let terrain_runs = runs_part.parse().ok()?;
        let (quads_part, actors_part) = quads_part.split_once(" quads drawn, ")?;
        let _: u64 = quads_part.parse().ok()?;
        let actors = actors_part.strip_suffix(" actors submitted")?.parse().ok()?;
        let drawn = Drawn { terrain_runs, actors };
        return Some(Shot::Viewpoint { name: name.to_owned(), session, drawn });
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
            } else if line.starts_with("rejoin: ") && line.contains(" frames to the block given back, ") {
                report.rejoins += 1;
            } else if let Some(rest) = line.strip_prefix("stretch: leg ") {
                report.shuttle.stretch(rest).ok_or_else(|| broken(line))?;
            } else if let Some(rest) = line.strip_prefix("square frames: while a square was being made: ") {
                report.shuttle.making_frames = Cursor(rest).count(" frames, ").ok_or_else(|| broken(line))?;
            } else if let Some(rest) = line.strip_prefix("square frames: while a left square's chunks were let go: ") {
                report.shuttle.letting_frames = Cursor(rest).count(" frames, ").ok_or_else(|| broken(line))?;
            } else if line.starts_with("memory at exit: ") {
                report.memory = Some(parse_memory_at_exit(line).ok_or_else(|| broken(line))?);
            } else if line.starts_with("memory session actors: ") {
                report.session_actors = Some(parse_session_actors(line).ok_or_else(|| broken(line))?);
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
            } else if let Some(rest) = line.strip_prefix("cracks: ") {
                let parsed = parse_cracks_drawn(rest).ok_or_else(|| broken(line))?;
                report.cracks_drawn.get_or_insert(parsed);
            } else if let Some(rest) = line.strip_prefix("struck: ") {
                let parsed = parse_struck_drawn(rest).ok_or_else(|| broken(line))?;
                report.struck_drawn.get_or_insert(parsed);
            } else if let Some(rest) = line.strip_prefix("walk moving: ") {
                let parsed = parse_walk_moving(rest).ok_or_else(|| broken(line))?;
                report.walk_moving.get_or_insert(parsed);
            } else if let Some(rest) = line.strip_prefix("walk stationary: ") {
                let parsed = parse_walk_stationary(rest).ok_or_else(|| broken(line))?;
                report.walk_stationary.get_or_insert(parsed);
            } else if let Some(rest) = line.strip_prefix("settling walk moving: ") {
                let parsed = parse_walk_moving(rest).ok_or_else(|| broken(line))?;
                report.settling_walk_moving.get_or_insert(parsed);
            } else if let Some(rest) = line.strip_prefix("settling walk stationary: ") {
                let parsed = parse_walk_stationary(rest).ok_or_else(|| broken(line))?;
                report.settling_walk_stationary.get_or_insert(parsed);
            } else if let Some(rest) = line.strip_prefix("refetches: ") {
                let parsed = parse_refetches(rest).ok_or_else(|| broken(line))?;
                report.refetches.get_or_insert(parsed);
            } else if let Some(rest) = line.strip_prefix("settling refetches: ") {
                let parsed = parse_refetches(rest).ok_or_else(|| broken(line))?;
                report.settling_refetches.get_or_insert(parsed);
            } else if let Some(rest) = line.strip_prefix("settled: ") {
                let parsed = parse_settled(rest).ok_or_else(|| broken(line))?;
                report.settled.get_or_insert(parsed);
            } else if line.starts_with("builds predicted: ") {
                report.builds_predicted = Some(parse_builds_predicted(line).ok_or_else(|| broken(line))?);
            } else if let Some(rest) =
                // The server's own `builds: applied …` line shares the prefix and reaches this reader
                // through the trial's joined logs; it is not the client's line.
                line.strip_prefix("builds: ").filter(|rest| !rest.starts_with("applied "))
            {
                let parsed = parse_builds_asked(rest).ok_or_else(|| broken(line))?;
                report.builds_asked.get_or_insert(parsed);
            }
        }
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lines_of_a_shuttling_walk_are_added_up() {
        let report = ClientReport::read(
            "stretch: leg 0 along 16 to 32 m, z 1.0 m, at 2.0 s: 9 frames, 1 over 14000 us, worst 15000 us; \
             a square made in 4 frames, 7 chunks let go\n\
             stretch: leg 1 along 0 to 16 m, z 1.0 m, at 9.0 s: 9 frames, 0 over 14000 us, worst 5000 us; \
             a square made in 2 frames, 0 chunks let go\n\
             square frames: while a square was being made: 6 frames, p50 8 us, p99 9 us, worst 9 us\n\
             square frames: while a left square's chunks were let go: 3 frames, p50 8 us, p99 9 us, worst 9 us\n",
        )
        .expect("read");
        let seen = Shuttle { turned_back: true, made_in: 6, let_go: 7, making_frames: 6, letting_frames: 3 };
        assert_eq!(report.shuttle, seen);
    }

    #[test]
    fn parses_frozen_memory_untimed_shots_display_checks_and_builds() {
        let log = "\
display: x11, compositor off, window manager none, window 1280x720
mark launch-to-main: 4.500 ms
mark launch-to-init: unknown, the system does not say when the process started
memory process frozen: block 1024 bytes, footprints 1024 bytes, resident 4096 bytes
memory ui frozen: block 512 bytes, footprints 1536 bytes, resident unknown
memory session actors: 16 slots, 103296 bytes over a session of none
shot: viewpoint near, 10 runs of 64 quads drawn, 1 actors submitted, session held
shot: eyes, 6539 runs of 16 quads drawn, 1 actors submitted, 1 builds asked, the last 210 ms before, session ended
shot: ui main
check: viewpoint near, 120 samples, 110 judged, 50 lit, 10 carried, 20 beamed, 5 actors, 3 coarse, 2 coarse-beamed, 10 skipped, 0 outside, 0 darker, 1 bad-records, worst 0.000 levels at voxel (0, 0, 0), 1.2 ms over 3 frames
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
        assert_eq!(report.session_actors, Some(SessionActors { slots: 16, bytes: 103_296 }));
        assert_eq!(
            report.shots,
            vec![
                Shot::Viewpoint {
                    name: "near".into(),
                    session: SessionState::Held,
                    drawn: Drawn { terrain_runs: 10, actors: 1 },
                },
                Shot::Eyes { session: SessionState::Ended, drawn: Drawn { terrain_runs: 6539, actors: 1 } },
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
                assert_eq!(counts["bad-records"], 1);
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

    const COUNTS_TEXT: &str = "eligible 1, comparable 2, corrected 3 (4 on the wire, 5 state only), \
         unmatched 6 unshown and 7 overtaken, stalls 8, fallbacks 9 entered and 10 left (11 jumps), \
         ring overflows 12, holes 13, fenced 14, too far 15, refusals 16, seeds 17, resets 18, steps 19";

    const COUNTS: WalkCounts = WalkCounts {
        eligible: 1,
        comparable: 2,
        corrected: 3,
        corrected_on_wire: 4,
        corrected_state_only: 5,
        unmatched_unshown: 6,
        unmatched_overtaken: 7,
        stalls: 8,
        fallbacks_entered: 9,
        fallbacks_left: 10,
        fallback_jumps: 11,
        ring_overflows: 12,
        holes: 13,
        fenced: 14,
        too_far: 15,
        refusals: 16,
        seeds: 17,
        resets: 18,
        steps: 19,
    };

    fn walk_moving_text() -> String {
        format!(
            "walk moving: path 3.500 m over 41 ticks (42 words), {COUNTS_TEXT}, steps at most 20 for one base, \
             the visit's largest correction 0.250000 m, round trip 40 ms, inputs 3 ticks ahead (2 clipped)"
        )
    }

    fn walk_moving() -> WalkMoving {
        WalkMoving {
            path_m: 3.5,
            ticks: 41,
            words: 42,
            counts: COUNTS,
            steps_at_most: 20,
            largest_correction_m: 0.25,
            rtt_ms: 40,
            lead_ticks: 3,
            clipped: 2,
        }
    }

    #[test]
    fn reads_walk_settling_refetches_settled_and_builds_asked_strictly() {
        let moving = walk_moving_text();
        let log = format!(
            "settling {moving}\n\
             settling walk stationary: {COUNTS_TEXT}\n\
             settling refetches: chunks 1, columns 2, digests differing 3\n\
             settled: at server tick 90, 61 ticks heard\n\
             {moving}\n\
             walk stationary: {COUNTS_TEXT}\n\
             refetches: chunks 4, columns 5, digests differing 6\n\
             builds: 23 asked of the server\n"
        );
        let report = ClientReport::read(&log).unwrap();
        assert_eq!(report.walk_moving, Some(walk_moving()));
        assert_eq!(report.settling_walk_moving, Some(walk_moving()));
        assert_eq!(report.walk_stationary, Some(COUNTS));
        assert_eq!(report.settling_walk_stationary, Some(COUNTS));
        assert_eq!(report.settling_refetches, Some(Refetches { chunks: 1, columns: 2, digests_differing: 3 }));
        assert_eq!(report.refetches, Some(Refetches { chunks: 4, columns: 5, digests_differing: 6 }));
        assert_eq!(report.settled, Some(Settled { server_tick: 90, heard: 61 }));
        assert_eq!(report.builds_asked, Some(23));

        // A measured window that closed leaves no `refetches:` line, which is no contradiction.
        let closed = ClientReport::read(&format!("{moving}\nbuilds: 0 asked of the server\n")).unwrap();
        assert_eq!(closed.refetches, None);
        assert_eq!(closed.builds_asked, Some(0));

        // Each kind keeps its first line.
        let twice = ClientReport::read(&format!(
            "{moving}\n{}\nbuilds: 1 asked of the server\nbuilds: 2 asked of the server\n",
            moving.replace("path 3.500", "path 9.000")
        ))
        .unwrap();
        assert_eq!(twice.walk_moving, Some(walk_moving()));
        assert_eq!(twice.builds_asked, Some(1));
    }

    #[test]
    fn a_malformed_walk_settling_refetches_settled_or_builds_asked_line_is_broken() {
        let moving = walk_moving_text();
        for bad in [
            moving.replace(", round trip 40 ms", ""),
            moving.replace("path 3.500", "path far"),
            moving.replace("stalls 8", "stalls eight"),
            format!("{moving} and more"),
            format!("settling {}", moving.replace("(2 clipped)", "(2 clipped")),
            format!("walk stationary: {}", COUNTS_TEXT.replace(", steps 19", "")),
            format!("walk stationary: {COUNTS_TEXT}, steps at most 3"),
            format!("settling walk stationary: {}", COUNTS_TEXT.replace("holes 13", "holes")),
            "refetches: chunks 4, columns 5".to_owned(),
            "settling refetches: chunks a, columns 2, digests differing 3".to_owned(),
            "settled: at server tick 90".to_owned(),
            "settled: at server tick 90, many ticks heard".to_owned(),
            "builds: many asked of the server".to_owned(),
            "builds: 4".to_owned(),
        ] {
            let said = ClientReport::read(&bad).unwrap_err();
            assert_eq!(said, broken(&bad), "{bad}");
        }
    }

    /// The server's own `builds: applied …` line shares the client's prefix and reaches this reader
    /// through the trial's joined logs (`trial/rung.rs`): it is no `builds:` line of the client's.
    #[test]
    fn the_servers_builds_line_is_no_clients_builds_asked_line() {
        let server = "builds: applied 75 breaks 96 placings; ignored 0 while stalled, 0 with the store full, \
                      denied Unplaceable 0 OutOfReach 0 NotHeld 0 Empty 0 Taken 0 Occupied 0 Floating 0 Unseen 3; \
                      outcomes 680 datagrams 7624 bytes\n";
        assert_eq!(ClientReport::read(server).unwrap().builds_asked, None);
        let joined = format!("builds: 5 asked of the server\n{server}");
        assert_eq!(ClientReport::read(&joined).unwrap().builds_asked, Some(5));
        let said = ClientReport::read("builds: 4x asked of the server").unwrap_err();
        assert_eq!(said, broken("builds: 4x asked of the server"));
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
            "memory session actors: 16 slots",
            "memory session actors: many slots, 10 bytes over a session of none",
            "memory session actors: 16 slots, 10 bytes",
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
