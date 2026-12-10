//! The client's timings: what each named system on the main thread, the GPU and the workers take,
//! counted where the budgets can read them as percentiles (D-CBCY4M2MH23FPM7A). The core times its
//! own systems; the client times its own and hands the core the durations, so one histogram
//! mechanism serves both languages and lives in the process block.
//!
//! Beside the histograms, a ring of the newest frames keeps what each timing counted in each frame,
//! filled by the same calls, so that the debug text's recent figures, a profile's rows and the
//! reports' summaries are three readings of one recording and cannot disagree about a frame shorter
//! than a row's cell holds (`FrameRow::add`).

// The timings are made in their place in the process block.
#![allow(unsafe_code)]

use std::fmt;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::atomic::{AtomicU32, AtomicU64};
use std::time::Duration;

use mork_core::metrics::{self, Histogram, MorkSummary};
use mork_core::workers::Pool;
use mork_core::{clock, thread_cpu};

/// How many timing codes there are: a client reads every timing by asking for codes 0 up to it.
/// Named as a literal because the header takes constants as literals; `MorkTiming::ALL`'s type
/// holds it to the list.
pub const MORK_TIMINGS: usize = 20;

/// What the GPU's timings count by, as a report names it: the GPU's own timer queries.
const GPU_TIMER: &str = "gpu timer";

/// What a profile's rows begin with: the line naming the columns, a whole frame's row, and the row
/// of the frame under way. No one is the start of another, nor of a timing's name.
const COLUMNS: &str = "columns:";
const WHOLE: &str = "whole";
const UNDER_WAY: &str = "under-way";

/// What a timing measures. The core measures some itself and the client records the rest, as
/// `Timings::record_clients` says; `MorkTiming::clock` says which clock each is read on.
/// A thread's work, the core's and the client's alike, counts that thread's CPU, not the wall clock
/// (D-NBONQOCRU2UWE2FN): the graphics driver makes a frame wait for the screen inside whichever call
/// first needs the GPU, and a loaded host makes any thread wait for a CPU, and neither wait belongs to
/// the work. The frame interval and the latencies alone are wall. A span the system will not tell a
/// thread's CPU for is not counted (`thread_cpu::since`). Codes are appended, never renumbered: the
/// client compiles them in.
#[repr(u32)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MorkTiming {
    /// The API thread's CPU on one pump: the runtime's events merged and the replica advanced.
    Pump = 0,
    /// The worker thread's CPU on a job, from its start to its end.
    WorkerJob = 1,
    /// A worker's job, from its request to its completion, by the wall clock.
    WorkerLatency = 2,
    /// The main thread's CPU over a frame, from its start to its commit.
    Frame = 3,
    /// From one frame's start to the next one's, by the wall clock: the frame rate as seen.
    FrameInterval = 4,
    /// The main thread's CPU on the visit's step: what the client does with the view.
    Visit = 5,
    /// The main thread's CPU recording the frame's draws.
    Draw = 6,
    /// The GPU's time on a frame, from timer queries: all of its work, uploads included, which the
    /// frame's GPU budget is on.
    Gpu = 7,
    /// The API thread's CPU on one actors' pump, which composes every actor's pose; the core
    /// measures it.
    ActorsPump = 8,
    /// The main thread's CPU telling the actors what to do: the client's systems that drive them.
    ActorsScript = 9,
    /// The GPU's time on a frame's actors, from timer queries.
    GpuActors = 10,
    /// The GPU's time on a frame's uploads, from timer queries.
    GpuUpload = 11,
    /// The GPU's time on a frame's terrain, from timer queries.
    GpuTerrain = 12,
    /// The worker thread's CPU on a mesh job, from its start to its end: one chunk lit and meshed.
    MeshJob = 13,
    /// The main thread's CPU handing the GPU the frame's changed mesh pages.
    TerrainUpload = 14,
    /// The main thread's CPU on the UI: handing the script its view, judging its thread, and
    /// lowering its draw list into the frame's drawing.
    Ui = 15,
    /// The UI script thread's CPU on one script frame: the script's call, its tree's build and the
    /// collection after it. The main thread records it when the frame's list arrives.
    UiScript = 16,
    /// The worker thread's CPU on a column job, from its start to its end: one chunk column's tops
    /// found anew.
    ColumnJob = 17,
    /// An edit of a held chunk, from its arrival in a pump to the pump that holds the chunk as
    /// edited, by the wall clock: how soon a build shows in what the player aims at.
    EditShown = 18,
    /// The worker thread's CPU on a light job, from its start to its end: the box around one actor
    /// lit, for the light its body stands in and the grid of the light it carries.
    LightJob = 19,
}

impl MorkTiming {
    /// Every timing, in code order.
    pub(crate) const ALL: [Self; MORK_TIMINGS] = [
        Self::Pump,
        Self::WorkerJob,
        Self::WorkerLatency,
        Self::Frame,
        Self::FrameInterval,
        Self::Visit,
        Self::Draw,
        Self::Gpu,
        Self::ActorsPump,
        Self::ActorsScript,
        Self::GpuActors,
        Self::GpuUpload,
        Self::GpuTerrain,
        Self::MeshJob,
        Self::TerrainUpload,
        Self::Ui,
        Self::UiScript,
        Self::ColumnJob,
        Self::EditShown,
        Self::LightJob,
    ];

    /// The timing a code from C names; `None` for a code that names none.
    pub fn from_code(code: u32) -> Option<Self> {
        Self::ALL.into_iter().find(|timing| *timing as u32 == code)
    }

    /// The timing's name, as a report prints it and the measurement scripts read it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Pump => "pump",
            Self::WorkerJob => "worker-job",
            Self::WorkerLatency => "worker-latency",
            Self::Frame => "frame",
            Self::FrameInterval => "frame-interval",
            Self::Visit => "visit",
            Self::Draw => "draw",
            Self::Gpu => "gpu",
            Self::ActorsPump => "actors-pump",
            Self::ActorsScript => "actors-script",
            Self::GpuActors => "gpu-actors",
            Self::GpuUpload => "gpu-upload",
            Self::GpuTerrain => "gpu-terrain",
            Self::MeshJob => "mesh-job",
            Self::TerrainUpload => "terrain-upload",
            Self::Ui => "ui",
            Self::UiScript => "ui-script",
            Self::ColumnJob => "column-job",
            Self::EditShown => "edit-shown",
            Self::LightJob => "light-job",
        }
    }

    /// The clock the timing is read on, as a report names it: the one place that says it
    /// (D-NBONQOCRU2UWE2FN).
    pub const fn clock(self) -> &'static str {
        match self {
            Self::WorkerLatency | Self::FrameInterval | Self::EditShown => clock::WALL,
            Self::Pump
            | Self::WorkerJob
            | Self::Frame
            | Self::Visit
            | Self::Draw
            | Self::ActorsPump
            | Self::ActorsScript
            | Self::MeshJob
            | Self::TerrainUpload
            | Self::Ui
            | Self::UiScript
            | Self::ColumnJob
            | Self::LightJob => thread_cpu::CLOCK,
            Self::Gpu | Self::GpuActors | Self::GpuUpload | Self::GpuTerrain => GPU_TIMER,
        }
    }
}

/// What one timing counted over the frames of a recent window, as the debug text shows it: the mean
/// and the worst a frame, which sixty frames hold where a percentile would be one frame's value
/// under another name.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MorkRecent {
    /// The whole frames in the window: each that began at most the window's length before the frame
    /// under way, which is not whole yet and is not among them.
    pub frames: u32,
    /// Of those, the frames in which the timing counted anything: the GPU's timed frames, as its
    /// timer drops a result that is late.
    pub counted: u32,
    /// From the first of the frames beginning to the frame under way beginning, in microseconds: the
    /// wall time the frames took, which `frames` over it is the frame rate of.
    pub span_us: u64,
    /// The microseconds the timing counted in a counted frame, on average and at most.
    pub mean_us: u64,
    pub worst_us: u64,
}

/// One frame's row: when the frame began, and what each timing counted in it. All zero is an empty
/// row, as the process block is zeroed before the rows are placed in it.
#[derive(Debug, Default)]
pub struct FrameRow {
    /// When the frame began, in microseconds on the client's monotonic clock: the reading its frame
    /// interval is measured from.
    start_us: AtomicU64,
    /// By timing code: the microseconds counted, as its histogram counts them (`metrics::micros`),
    /// and how many durations made them.
    micros: [AtomicU32; MORK_TIMINGS],
    counts: [AtomicU32; MORK_TIMINGS],
}

impl FrameRow {
    fn clear(&self) {
        self.start_us.store(0, Relaxed);
        for cell in self.micros.iter().chain(&self.counts) {
            cell.store(0, Relaxed);
        }
    }

    /// Adds a duration of `micros` to the timing's cell; one that will not fit holds the most it can,
    /// some 71 minutes, where the histogram keeps days: only a frame across a suspend gets there, and
    /// its row then holds less than the summary counted.
    fn add(&self, timing: MorkTiming, micros: u64) {
        let code = timing as usize;
        let micros = u32::try_from(micros).unwrap_or(u32::MAX);
        // One thread writes the ring, so a load and a store are the whole add.
        self.micros[code].store(self.micros[code].load(Relaxed).saturating_add(micros), Relaxed);
        self.counts[code].store(self.counts[code].load(Relaxed).saturating_add(1), Relaxed);
    }

    /// The microseconds the timing counted in the frame and how many durations made them.
    fn cell(&self, timing: MorkTiming) -> (u64, u32) {
        let code = timing as usize;
        (u64::from(self.micros[code].load(Relaxed)), self.counts[code].load(Relaxed))
    }
}

/// The newest frames' rows, in the process block past the core (`state::footprint`), as many as the
/// client's content keeps (`MorkProfiling::frames_kept`): the frame under way is filled as its
/// timings are counted, and a frame that begins takes over the oldest row, so the ring never grows.
/// Only the API thread writes it; its cells are atomics because the timings are shared.
#[cfg_attr(test, derive(Default))]
pub struct FrameRing {
    rows: &'static [FrameRow],
    /// Frames begun since the ring was made or cleared: the frame under way is the last of them.
    begun: AtomicU64,
}

impl FrameRing {
    /// A ring over `rows`, empty as zeroed rows are.
    pub const fn new(rows: &'static [FrameRow]) -> Self {
        Self { rows, begun: AtomicU64::new(0) }
    }

    /// The row of the `frame`th frame begun since the ring was cleared.
    fn row(&self, frame: u64) -> &FrameRow {
        // The remainder is below the rows' count, a `usize`.
        #[allow(clippy::cast_possible_truncation)]
        &self.rows[(frame % self.rows.len() as u64) as usize]
    }

    /// The frames begun, and none when there are no rows to keep them in.
    fn begun(&self) -> u64 {
        if self.rows.is_empty() { 0 } else { self.begun.load(Relaxed) }
    }

    /// Starts the row of a frame that began at `start_us`, over the oldest.
    fn begin(&self, start_us: u64) {
        if self.rows.is_empty() {
            return;
        }
        let frame = self.begun.load(Relaxed);
        let row = self.row(frame);
        row.clear();
        row.start_us.store(start_us, Relaxed);
        self.begun.store(frame + 1, Relaxed);
    }

    /// Counts a duration of `micros` for the timing in the frame under way; nothing before the first
    /// frame begins.
    fn add(&self, timing: MorkTiming, micros: u64) {
        if let Some(frame) = self.begun().checked_sub(1) {
            self.row(frame).add(timing, micros);
        }
    }

    fn clear(&self) {
        for row in self.rows {
            row.clear();
        }
        self.begun.store(0, Relaxed);
    }

    /// The rows kept, oldest first, the frame under way last.
    fn kept(&self) -> impl Iterator<Item = &FrameRow> {
        let begun = self.begun();
        (begun - begun.min(self.rows.len() as u64)..begun).map(|frame| self.row(frame))
    }

    /// What each of `timings` counted over the whole frames that began at most `window_us` before
    /// the frame under way, into `out` by place, in one walk of the window.
    fn recent(&self, timings: &[MorkTiming], window_us: u64, out: &mut [MorkRecent]) {
        let out = &mut out[..timings.len()];
        out.fill(MorkRecent::default());
        let Some(under_way) = self.begun().checked_sub(1) else {
            return;
        };
        let now = self.row(under_way).start_us.load(Relaxed);
        let whole = under_way.min(self.rows.len() as u64 - 1);
        let mut totals = [0; MORK_TIMINGS];
        let (mut frames, mut span_us) = (0, 0);
        for frame in (under_way - whole..under_way).rev() {
            let row = self.row(frame);
            let since = now.saturating_sub(row.start_us.load(Relaxed));
            if since > window_us {
                break;
            }
            frames += 1;
            span_us = since;
            for ((recent, total), timing) in out.iter_mut().zip(&mut totals).zip(timings) {
                let (micros, count) = row.cell(*timing);
                if count > 0 {
                    recent.counted += 1;
                    *total += micros;
                    recent.worst_us = recent.worst_us.max(micros);
                }
            }
        }
        for (recent, total) in out.iter_mut().zip(totals) {
            recent.frames = frames;
            recent.span_us = span_us;
            recent.mean_us = total.checked_div(u64::from(recent.counted)).unwrap_or(0);
        }
    }
}

/// The histograms of the timings the API thread records, and the ring of the frames they were
/// counted in; the workers' histograms live in their pool. They are some kilobytes each, so they are
/// made in their place in the block (`init_in_place`), never on a stack.
#[cfg_attr(test, derive(Default))]
pub struct Timings {
    pump: Histogram,
    frame: Histogram,
    frame_interval: Histogram,
    visit: Histogram,
    draw: Histogram,
    gpu: Histogram,
    actors_pump: Histogram,
    actors_script: Histogram,
    gpu_actors: Histogram,
    gpu_upload: Histogram,
    gpu_terrain: Histogram,
    terrain_upload: Histogram,
    ui: Histogram,
    ui_script: Histogram,
    edits_shown: Histogram,
    frames: FrameRing,
}

impl Timings {
    /// Makes empty timings at `at`, whose frames are kept in `rows`.
    ///
    /// # Safety
    /// `at` must be valid for a write of a `Timings` and aligned for one.
    pub unsafe fn init_in_place(at: *mut Self, rows: &'static [FrameRow]) {
        // SAFETY: the caller guarantees the place. Every field but the ring is a histogram of atomic
        // counters only, and all of them at zero is an empty histogram; the ring is written whole.
        unsafe {
            at.write_bytes(0, 1);
            std::ptr::addr_of_mut!((*at).frames).write(FrameRing::new(rows));
        }
    }

    /// Begins the row of a frame that began at `start_ns`: what is counted from here on is the new
    /// frame's.
    pub fn begin_frame(&self, start_ns: u64) {
        self.frames.begin(start_ns / 1000);
    }

    /// What each of `timings` counted over the recent window, frame by frame, into `out` by place.
    pub fn recent(&self, timings: &[MorkTiming], window_ms: u32, out: &mut [MorkRecent]) {
        self.frames.recent(timings, u64::from(window_ms) * 1000, out);
    }

    /// The timings the ring keeps a column of: those recorded through `record_clients`, the client's.
    fn in_rows(&self) -> impl Iterator<Item = MorkTiming> {
        MorkTiming::ALL.into_iter().filter(|timing| self.clients(*timing).is_some())
    }

    /// The ring's rows, oldest first, as a profile holds them: a line naming the columns, the frame's
    /// start and then each timing kept by its name, and a line a frame, each timing's cell its
    /// microseconds and the durations counted, `micros/count`. A row says whether its frame is whole
    /// or the one under way, the last, which has not counted all of it yet: its interval to the next
    /// frame, at least.
    pub fn write_rows(&self, out: &mut impl fmt::Write) -> fmt::Result {
        write!(out, "{COLUMNS} start-us")?;
        for timing in self.in_rows() {
            write!(out, " {}", timing.name())?;
        }
        writeln!(out)?;
        let mut rows = self.frames.kept().peekable();
        while let Some(row) = rows.next() {
            let frame = if rows.peek().is_some() { WHOLE } else { UNDER_WAY };
            write!(out, "{frame} {}", row.start_us.load(Relaxed))?;
            for timing in self.in_rows() {
                let (micros, count) = row.cell(timing);
                write!(out, " {micros}/{count}")?;
            }
            writeln!(out)?;
        }
        Ok(())
    }

    /// Counts the core's own pump, on the API thread's CPU.
    pub fn record_pump(&self, duration: Duration) {
        self.pump.record(duration);
    }

    /// Counts the core's own actors' pump, on the API thread's CPU.
    pub fn record_actors_pump(&self, duration: Duration) {
        self.actors_pump.record(duration);
    }

    /// Where the replica counts how soon its edits show.
    pub fn edits_shown(&self) -> &Histogram {
        &self.edits_shown
    }

    /// Counts a duration the client measured, in its histogram and in the frame under way; false for
    /// a timing the core measures itself.
    pub fn record_clients(&self, timing: MorkTiming, duration: Duration) -> bool {
        let Some(histogram) = self.clients(timing) else {
            return false;
        };
        histogram.record(duration);
        self.frames.add(timing, metrics::micros(duration));
        true
    }

    /// The histogram of a timing the client measures; `None` for one the core measures itself. This
    /// is the one place that says which timings are the client's.
    fn clients(&self, timing: MorkTiming) -> Option<&Histogram> {
        Some(match timing {
            MorkTiming::Frame => &self.frame,
            MorkTiming::FrameInterval => &self.frame_interval,
            MorkTiming::Visit => &self.visit,
            MorkTiming::Draw => &self.draw,
            MorkTiming::Gpu => &self.gpu,
            MorkTiming::ActorsScript => &self.actors_script,
            MorkTiming::GpuActors => &self.gpu_actors,
            MorkTiming::GpuUpload => &self.gpu_upload,
            MorkTiming::GpuTerrain => &self.gpu_terrain,
            MorkTiming::TerrainUpload => &self.terrain_upload,
            MorkTiming::Ui => &self.ui,
            MorkTiming::UiScript => &self.ui_script,
            MorkTiming::Pump
            | MorkTiming::WorkerJob
            | MorkTiming::WorkerLatency
            | MorkTiming::ActorsPump
            | MorkTiming::MeshJob
            | MorkTiming::ColumnJob
            | MorkTiming::EditShown
            | MorkTiming::LightJob => {
                return None;
            }
        })
    }

    /// Forgets everything every timing has counted, the workers' and the frames' rows too, so that
    /// what follows is counted on its own: a measured window opens (`mork_core_timings_clear`), and
    /// its rows and its summaries cover the same frames.
    pub fn clear(&self, pool: &Pool) {
        self.frames.clear();
        let histograms = [
            &self.pump,
            &self.frame,
            &self.frame_interval,
            &self.visit,
            &self.draw,
            &self.gpu,
            &self.actors_pump,
            &self.actors_script,
            &self.gpu_actors,
            &self.gpu_upload,
            &self.gpu_terrain,
            &self.terrain_upload,
            &self.ui,
            &self.ui_script,
            &self.edits_shown,
        ];
        for histogram in histograms {
            histogram.clear();
        }
        pool.clear_timings();
    }

    /// What a timing has counted so far, read in place.
    pub fn summary(&self, timing: MorkTiming, pool: &Pool) -> MorkSummary {
        match timing {
            MorkTiming::Pump => self.pump.summary(),
            MorkTiming::Frame => self.frame.summary(),
            MorkTiming::FrameInterval => self.frame_interval.summary(),
            MorkTiming::Visit => self.visit.summary(),
            MorkTiming::Draw => self.draw.summary(),
            MorkTiming::Gpu => self.gpu.summary(),
            MorkTiming::ActorsPump => self.actors_pump.summary(),
            MorkTiming::ActorsScript => self.actors_script.summary(),
            MorkTiming::GpuActors => self.gpu_actors.summary(),
            MorkTiming::GpuUpload => self.gpu_upload.summary(),
            MorkTiming::GpuTerrain => self.gpu_terrain.summary(),
            MorkTiming::TerrainUpload => self.terrain_upload.summary(),
            MorkTiming::Ui => self.ui.summary(),
            MorkTiming::UiScript => self.ui_script.summary(),
            MorkTiming::MeshJob => pool.meshing(),
            MorkTiming::ColumnJob => pool.topping(),
            MorkTiming::WorkerJob => pool.summaries().0,
            MorkTiming::WorkerLatency => pool.summaries().1,
            MorkTiming::EditShown => self.edits_shown.summary(),
            MorkTiming::LightJob => pool.lighting(),
        }
    }

    /// A line for each timing that has counted anything, in the shape the client's report prints
    /// (`client/src/report.c#report_timings`) and the harness reads.
    pub fn write_summaries(&self, pool: &Pool, out: &mut impl fmt::Write) -> fmt::Result {
        for timing in MorkTiming::ALL {
            let summary = self.summary(timing, pool);
            if summary.count > 0 {
                writeln!(out, "{}", TimingLine { timing, summary })?;
            }
        }
        Ok(())
    }
}

/// A timing's line, as the client's reports print it and a profile holds it: the timing's name, its
/// clock and its summary. Formatted here alone, so that the logs and the profiles cannot differ.
pub struct TimingLine {
    pub timing: MorkTiming,
    pub summary: MorkSummary,
}

impl fmt::Display for TimingLine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "timing {} [{}]: {}", self.timing.name(), self.timing.clock(), self.summary)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{MORK_TEXT_BYTES, MorkText};

    #[test]
    fn every_code_names_its_timing_and_no_other() {
        for (code, timing) in MorkTiming::ALL.into_iter().enumerate() {
            assert_eq!(timing as usize, code, "the list is in code order, with no gap");
            assert_eq!(MorkTiming::from_code(timing as u32), Some(timing));
        }
        let past_the_end = u32::try_from(MorkTiming::ALL.len()).expect("a few timings");
        assert_eq!(MorkTiming::from_code(past_the_end), None);
    }

    #[test]
    fn every_timing_has_a_name_of_its_own_and_a_clock() {
        let clocks = [clock::WALL, thread_cpu::CLOCK, GPU_TIMER];
        let mut names = std::collections::HashSet::new();
        for timing in MorkTiming::ALL {
            let name = timing.name();
            assert!(!name.is_empty(), "{timing:?} has no name");
            assert!(
                name.bytes().all(|byte| byte.is_ascii_lowercase() || byte == b'-'),
                "{timing:?}'s name {name:?} is not lowercase words joined by '-'"
            );
            assert!(names.insert(name), "{timing:?}'s name {name:?} names another timing too");
            assert!(clocks.contains(&timing.clock()), "{timing:?} is read on no clock the core names");
        }
        for label in MorkTiming::ALL.into_iter().map(MorkTiming::name).chain(clocks) {
            assert!(!label.is_empty() && label.len() < MORK_TEXT_BYTES, "{label:?} is a text with its NUL");
        }
    }

    #[test]
    fn only_the_frame_interval_and_the_latencies_are_wall() {
        // D-NBONQOCRU2UWE2FN: what a thread does is timed on its CPU; what is seen to pass is wall.
        let wall = [MorkTiming::FrameInterval, MorkTiming::WorkerLatency, MorkTiming::EditShown];
        for timing in MorkTiming::ALL.into_iter().filter(|timing| timing.clock() != GPU_TIMER) {
            let expected = if wall.contains(&timing) { clock::WALL } else { thread_cpu::CLOCK };
            assert_eq!(timing.clock(), expected, "{timing:?}");
        }
    }

    #[test]
    fn the_client_records_its_own_timings_and_not_the_cores() {
        let timings = Timings::default();
        let pool = Pool::new();
        let cores = [
            MorkTiming::Pump,
            MorkTiming::WorkerJob,
            MorkTiming::WorkerLatency,
            MorkTiming::ActorsPump,
            MorkTiming::MeshJob,
            MorkTiming::ColumnJob,
            MorkTiming::EditShown,
            MorkTiming::LightJob,
        ];
        for timing in MorkTiming::ALL {
            let recorded = timings.record_clients(timing, Duration::from_micros(5));
            assert_eq!(recorded, !cores.contains(&timing), "{timing:?}");
            assert_eq!(timings.summary(timing, &pool).count, u64::from(recorded), "{timing:?}");
        }
        timings.record_pump(Duration::from_micros(5));
        assert_eq!(timings.summary(MorkTiming::Pump, &pool).count, 1);
        timings.record_actors_pump(Duration::from_micros(5));
        assert_eq!(timings.summary(MorkTiming::ActorsPump, &pool).count, 1);
    }

    #[test]
    fn clearing_forgets_every_timing() {
        let timings = Timings::default();
        let pool = Pool::new();
        for timing in MorkTiming::ALL {
            timings.record_clients(timing, Duration::from_micros(5));
        }
        timings.record_pump(Duration::from_micros(5));
        timings.record_actors_pump(Duration::from_micros(5));
        timings.edits_shown().record(Duration::from_micros(5));
        timings.clear(&pool);
        for timing in MorkTiming::ALL {
            assert_eq!(timings.summary(timing, &pool).count, 0, "{timing:?}");
        }
    }

    /// Timings that keep `frames` rows, leaked as the process block outlives its core.
    fn keeping(frames: usize) -> Timings {
        let rows: &'static [FrameRow] = Box::leak((0..frames).map(|_| FrameRow::default()).collect());
        Timings { frames: FrameRing::new(rows), ..Timings::default() }
    }

    /// Each kept row's cell of the timing, oldest first.
    fn column(timings: &Timings, timing: MorkTiming) -> Vec<(u64, u32)> {
        timings.frames.kept().map(|row| row.cell(timing)).collect()
    }

    /// What the one timing counted over the recent window.
    fn recent(timings: &Timings, timing: MorkTiming, window_ms: u32) -> MorkRecent {
        let mut out = [MorkRecent::default()];
        timings.recent(&[timing], window_ms, &mut out);
        out[0]
    }

    #[test]
    fn a_frame_has_a_row_of_what_it_counted_and_the_oldest_row_is_taken_over() {
        let timings = keeping(3);
        timings.record_clients(MorkTiming::Frame, Duration::from_micros(1));
        assert_eq!(column(&timings, MorkTiming::Frame), [], "no frame has begun");
        for frame in 1..=5 {
            timings.begin_frame(frame * 1_000_000);
            timings.record_clients(MorkTiming::Frame, Duration::from_micros(frame * 100));
            timings.record_clients(MorkTiming::Gpu, Duration::from_micros(frame));
            timings.record_clients(MorkTiming::Gpu, Duration::from_micros(frame));
        }
        assert_eq!(column(&timings, MorkTiming::Frame), [(300, 1), (400, 1), (500, 1)]);
        assert_eq!(column(&timings, MorkTiming::Gpu), [(6, 2), (8, 2), (10, 2)]);
        assert_eq!(column(&timings, MorkTiming::Draw), [(0, 0); 3]);
    }

    #[test]
    fn the_rows_count_what_the_histograms_count() {
        let timings = keeping(64);
        let pool = Pool::new();
        for frame in 0..40_u64 {
            timings.begin_frame(frame * 16_666_667);
            timings.record_clients(MorkTiming::Frame, Duration::from_nanos(frame * 123_456 + 999));
            timings.record_clients(MorkTiming::FrameInterval, Duration::from_nanos(16_666_667));
        }
        for timing in [MorkTiming::Frame, MorkTiming::FrameInterval] {
            let (micros, counts) = column(&timings, timing)
                .into_iter()
                .fold((0, 0), |(micros, counts), (cell, count)| (micros + cell, counts + u64::from(count)));
            let histogram = timings.clients(timing).expect("the client's").snapshot();
            assert_eq!(Duration::from_micros(micros), histogram.total(), "{timing:?}");
            assert_eq!(counts, timings.summary(timing, &pool).count, "{timing:?}");
        }
    }

    #[test]
    fn clearing_the_timings_clears_the_rows() {
        let timings = keeping(4);
        let pool = Pool::new();
        timings.begin_frame(1000);
        timings.record_clients(MorkTiming::Frame, Duration::from_micros(5));
        timings.begin_frame(2000);
        timings.clear(&pool);
        assert_eq!(column(&timings, MorkTiming::Frame), []);
        assert_eq!(recent(&timings, MorkTiming::Frame, 1000), MorkRecent::default());
        timings.begin_frame(3000);
        timings.record_clients(MorkTiming::Frame, Duration::from_micros(7));
        assert_eq!(column(&timings, MorkTiming::Frame), [(7, 1)], "a frame after the clear starts afresh");
    }

    #[test]
    fn a_recent_window_is_the_whole_frames_that_began_within_it_with_their_mean_and_worst() {
        let timings = keeping(8);
        // Frames 10 ms apart; the GPU timed every third.
        for frame in 0..6_u64 {
            timings.frames.begin(frame * 10_000);
            timings.frames.add(MorkTiming::Frame, 1000 + frame * 100);
            if frame % 3 == 0 {
                timings.frames.add(MorkTiming::Gpu, 2000 + frame);
            }
        }
        // The frame under way began at 50 ms; within 30 ms of it began those of 20, 30 and 40 ms.
        assert_eq!(
            recent(&timings, MorkTiming::Frame, 30),
            MorkRecent { frames: 3, counted: 3, span_us: 30_000, mean_us: 1300, worst_us: 1400 }
        );
        assert_eq!(
            recent(&timings, MorkTiming::Gpu, 30),
            MorkRecent { frames: 3, counted: 1, span_us: 30_000, mean_us: 2003, worst_us: 2003 },
            "the frame of 30 ms alone was timed"
        );
        let all = recent(&timings, MorkTiming::Frame, 1000);
        assert_eq!((all.frames, all.span_us, all.worst_us), (5, 50_000, 1400), "the window reaches past the first");
        assert_eq!(recent(&timings, MorkTiming::Draw, 1000).counted, 0);
    }

    #[test]
    fn one_walk_of_the_window_says_what_each_timing_asked_for_counted() {
        let timings = keeping(8);
        for frame in 0..6_u64 {
            timings.frames.begin(frame * 10_000);
            timings.frames.add(MorkTiming::Frame, 1000 + frame * 100);
            if frame % 3 == 0 {
                timings.frames.add(MorkTiming::Gpu, 2000 + frame);
            }
        }
        let asked = [MorkTiming::Gpu, MorkTiming::Draw, MorkTiming::Frame];
        let mut out = [MorkRecent { frames: 99, ..MorkRecent::default() }; 4];
        timings.recent(&asked, 30, &mut out);
        let each: Vec<MorkRecent> = asked.iter().map(|timing| recent(&timings, *timing, 30)).collect();
        assert_eq!(out[..3], each);
        assert_eq!(out[3].frames, 99, "past the timings asked for, nothing is written");
    }

    #[test]
    fn a_recent_window_holds_no_more_than_the_ring_keeps() {
        let timings = keeping(3);
        for frame in 0..10_u64 {
            timings.frames.begin(frame);
            timings.frames.add(MorkTiming::Frame, frame);
        }
        let window = recent(&timings, MorkTiming::Frame, 1000);
        assert_eq!((window.frames, window.worst_us, window.span_us), (2, 8, 2), "the frame under way and two whole");
        assert_eq!(recent(&keeping(3), MorkTiming::Frame, 1000), MorkRecent::default(), "no frame has begun");
    }

    #[test]
    fn the_rows_are_written_with_a_column_for_each_of_the_clients_timings() {
        let timings = keeping(4);
        timings.frames.begin(10);
        timings.record_clients(MorkTiming::Frame, Duration::from_micros(5));
        timings.frames.begin(20);
        let mut text = String::new();
        timings.write_rows(&mut text).expect("a string takes it");
        let mut lines = text.lines();
        let columns: Vec<&str> = lines.next().expect("the columns").split(' ').collect();
        assert_eq!(columns[..2], ["columns:", "start-us"]);
        let names: Vec<&str> = timings.in_rows().map(MorkTiming::name).collect();
        assert_eq!(columns[2..], names);
        assert!(!names.contains(&"pump") && names.contains(&"frame"));
        let frame = names.iter().position(|name| *name == "frame").expect("a column") + 2;
        let rows: Vec<Vec<&str>> = lines.map(|line| line.split(' ').collect()).collect();
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[0][0], rows[0][1], rows[0][frame]), ("whole", "10", "5/1"));
        assert_eq!((rows[1][0], rows[1][1], rows[1][frame]), ("under-way", "20", "0/0"), "the last row is under way");
        assert!(rows.iter().all(|row| row.len() == columns.len()));
    }

    #[test]
    fn every_timings_line_fits_a_text_at_its_longest() {
        let most = metrics::MAX_MICROS;
        let summary = MorkSummary {
            count: u64::MAX,
            p50_low_us: most,
            p50_high_us: most,
            p95_low_us: most,
            p95_high_us: most,
            p99_low_us: most,
            p99_high_us: most,
            max_us: most,
            mean_us: most,
        };
        for timing in MorkTiming::ALL {
            let line = TimingLine { timing, summary }.to_string();
            assert!(line.len() < MORK_TEXT_BYTES, "{line}");
            let text = MorkText::written(TimingLine { timing, summary });
            let written: Vec<u8> =
                text.chars.iter().take_while(|char| **char != 0).map(|char| char.to_ne_bytes()[0]).collect();
            assert_eq!(written, line.as_bytes());
        }
    }

    #[test]
    fn what_a_profiles_line_begins_with_begins_no_other() {
        let names = MorkTiming::ALL.map(MorkTiming::name);
        let starts = [COLUMNS, WHOLE, UNDER_WAY];
        for (at, start) in starts.iter().enumerate() {
            for other in names.iter().chain(&starts[..at]).chain(&starts[at + 1..]) {
                assert!(!other.starts_with(start) && !start.starts_with(other), "{start} and {other}");
            }
        }
    }

    #[test]
    fn timings_made_in_place_are_empty() {
        let mut place = std::mem::MaybeUninit::<Timings>::uninit();
        // SAFETY: the place is a `Timings`' own, and no row is kept.
        unsafe { Timings::init_in_place(place.as_mut_ptr(), &[]) };
        // SAFETY: just made.
        let timings = unsafe { place.assume_init_ref() };
        let pool = Pool::new();
        for timing in [MorkTiming::Pump, MorkTiming::Frame, MorkTiming::Gpu] {
            assert_eq!(timings.summary(timing, &pool).count, 0, "{timing:?}");
        }
    }
}
