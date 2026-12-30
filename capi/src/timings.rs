//! The client's timings: what each named system on the main thread, the GPU and the workers take,
//! counted where the budgets can read them as percentiles (D-CBCY4M2MH23FPM7A). The core times its
//! own systems; the client times its own and hands the core the durations, so one histogram
//! mechanism serves both languages and lives in the process block.
//!
//! Beside the histograms, a ring of the newest frames keeps what each timing counted in each frame,
//! filled by the same calls or from the same histograms' running totals, so that the debug text's
//! recent figures, a profile's rows and the reports' summaries are three readings of one recording
//! and cannot disagree about a frame shorter than a row's cell holds (`FrameRow::add`).

// The timings are made in their place in the process block.
#![allow(unsafe_code)]

use std::fmt;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64};
use std::time::Duration;

use mork_core::metrics::{self, Histogram, MorkSummary, Totals};
use mork_core::workers::Pool;
use mork_core::{clock, thread_cpu};
use mork_heap::HeapCounts;

/// How many timing codes there are: a client reads every timing by asking for codes 0 up to it.
/// Named as a literal because the header takes constants as literals; `MorkTiming::ALL`'s type
/// holds it to the list.
pub const MORK_TIMINGS: usize = 28;

/// What the GPU's timings count by, as a report names it: the GPU's own timer queries.
const GPU_TIMER: &str = "gpu timer";

/// What a profile's rows begin with: the line naming the columns, a whole frame's row, and the row
/// of the frame under way. No one is the start of another, nor of a timing's name.
const COLUMNS: &str = "columns:";
const WHOLE: &str = "whole";
const UNDER_WAY: &str = "under-way";
/// The column that says whether a profile was written in the frame.
const CAPTURE: &str = "capture";
/// The heap's columns, after the timings', in the order a row writes them: the Rust heap's
/// allocations, frees and bytes asked for over the frame, a reallocation counted as a free and an
/// allocation of its whole new size, the Rust heap's bytes live at its end, and the process's
/// resident bytes last read, which hold the C side's memory too (`FrameRow`).
const HEAP_COLUMNS: [&str; 5] = ["allocations", "frees", "bytes", "live-bytes", "resident-bytes"];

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
    /// The main thread's CPU telling the actors what to do: the client's systems that drive the
    /// player's own actor, and the core's scripted crowd (`Actors::script_crowd`) in each pump.
    ActorsScript = 9,
    /// The GPU's time on a frame's actors, from timer queries.
    GpuActors = 10,
    /// The GPU's time on a frame's uploads, from timer queries.
    GpuUpload = 11,
    /// The GPU's time on a frame's terrain, from timer queries.
    GpuTerrain = 12,
    /// The worker thread's CPU on a mesh job, from its start to its end: one chunk lit and meshed.
    MeshJob = 13,
    /// The main thread's CPU on the frame's terrain step, the system its budget holds: the changed mesh
    /// pages and carried lights handed to the GPU, and the runs seen listed. `TerrainPages` and
    /// `TerrainCull` are parts of it, so a run names which part of a step went over.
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
    /// The main thread's CPU taking the frame's mesh pages from the core: the changed ones handed to
    /// the GPU, the live pages' sectors and chains copied for the cull, the taking told back. Part of
    /// `TerrainUpload`.
    TerrainPages = 20,
    /// The main thread's CPU listing the runs the frame's camera may see and handing them to the GPU:
    /// part of `TerrainUpload`.
    TerrainCull = 21,
    /// The main thread's CPU on the frame's actors before they are drawn, a system of its own: the composed
    /// poses and each figure's box handed on, the figures the camera may see listed, the beams' walks proved
    /// clear for them, and the GPU given what is drawn.
    ActorsUpload = 22,
    /// The worker thread's CPU on a cone job, from its start to its end: a flashlight beam's opacity box built.
    ConeJob = 23,
    /// The GPU's time on a frame's trees and rocks, from timer queries.
    GpuPlants = 24,
    /// The GPU's time on a frame's trees, rocks and terrain together, from timer queries.
    GpuLand = 25,
    /// The GPU's time on the frame's window, from timer queries: the UI's upload, the world's picture drawn
    /// into the window, and the UI over it.
    GpuWindow = 26,
    /// The GPU's time on the sky the light's trial draws, from timer queries: part of `GpuTerrain`.
    GpuSky = 27,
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
        Self::TerrainPages,
        Self::TerrainCull,
        Self::ActorsUpload,
        Self::ConeJob,
        Self::GpuPlants,
        Self::GpuLand,
        Self::GpuWindow,
        Self::GpuSky,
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
            Self::TerrainPages => "terrain-pages",
            Self::TerrainCull => "terrain-cull",
            Self::ActorsUpload => "actors-upload",
            Self::ConeJob => "cone-job",
            Self::GpuPlants => "gpu-plants",
            Self::GpuLand => "gpu-land",
            Self::GpuWindow => "gpu-window",
            Self::GpuSky => "gpu-sky",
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
            | Self::TerrainPages
            | Self::TerrainCull
            | Self::ActorsUpload
            | Self::Ui
            | Self::UiScript
            | Self::ColumnJob
            | Self::LightJob
            | Self::ConeJob => thread_cpu::CLOCK,
            Self::Gpu
            | Self::GpuActors
            | Self::GpuUpload
            | Self::GpuTerrain
            | Self::GpuPlants
            | Self::GpuLand
            | Self::GpuWindow
            | Self::GpuSky => GPU_TIMER,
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
    /// under way, which is not whole yet and is not among them. A frame a profile was written in is
    /// left out, here and in every figure below: its stall is the capture's, not the game's.
    pub frames: u32,
    /// Of those, the frames in which the timing counted anything: the GPU's timed frames, as its
    /// timer drops a result that is late.
    pub counted: u32,
    /// The wall time the frames took, in microseconds: from the first of them beginning to the frame
    /// under way beginning, less the time of the frames left out. `frames` over it is the frame rate.
    pub span_us: u64,
    /// The microseconds the timing counted in a counted frame, on average and at most.
    pub mean_us: u64,
    pub worst_us: u64,
    /// The durations the counted frames held: a worker timing's jobs.
    pub durations: u64,
}

/// What the Rust heap counted over the same frames as `MorkRecent`'s, and the resident bytes read in
/// them, as the debug text shows them.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MorkRecentHeap {
    /// The allocations a frame, on average and at most.
    pub allocations_mean: u64,
    pub allocations_worst: u64,
    /// The bytes asked for a frame, on average and at most.
    pub bytes_mean: u64,
    pub bytes_worst: u64,
    /// The bytes live at the newest frame's end.
    pub live_bytes: i64,
    /// The process's resident bytes as the newest frame holds them, and how far they moved from the
    /// oldest frame's; 0 where a frame holds no reading.
    pub resident_bytes: u64,
    pub resident_change: i64,
}

/// One frame's row: when the frame began, and what each timing counted in it. All zero is an empty
/// row, as the process block is zeroed before the rows are placed in it. In C's order, what the
/// recent figures walk each frame first, so the walk reads the fewest cache lines it can.
#[repr(C)]
#[derive(Debug, Default)]
pub struct FrameRow {
    /// When the frame began, in microseconds on the client's monotonic clock: the reading its frame
    /// interval is measured from.
    start_us: AtomicU64,
    /// Whether a profile was written in the frame: its stall is the capture's, not the game's.
    capture: AtomicBool,
    /// By timing code: the microseconds counted, as its histogram counts them (`metrics::micros`),
    /// and how many durations made them.
    micros: [AtomicU32; MORK_TIMINGS],
    counts: [AtomicU32; MORK_TIMINGS],
    /// The Rust heap over the frame (`mork_heap`): the allocations, frees and bytes asked for
    /// between its boundary and the next, and the bytes live at the next. The C side's allocations,
    /// sokol's, the graphics driver's, the UI's and Luau's, are not among them.
    allocations: AtomicU32,
    frees: AtomicU32,
    bytes: AtomicU64,
    live_bytes: AtomicI64,
    /// The process's resident bytes as the client last read them, in this frame or one before it:
    /// 0 until its first reading after the ring was made or cleared.
    resident_bytes: AtomicU64,
}

impl FrameRow {
    fn clear(&self) {
        self.start_us.store(0, Relaxed);
        for cell in self.micros.iter().chain(&self.counts).chain([&self.allocations, &self.frees]) {
            cell.store(0, Relaxed);
        }
        self.bytes.store(0, Relaxed);
        self.live_bytes.store(0, Relaxed);
        self.resident_bytes.store(0, Relaxed);
        self.capture.store(false, Relaxed);
    }

    /// Ends the frame's heap with what the Rust heap counted over it.
    fn end_heap(&self, over: HeapCounts) {
        self.allocations.store(u32::try_from(over.allocations).unwrap_or(u32::MAX), Relaxed);
        self.frees.store(u32::try_from(over.frees).unwrap_or(u32::MAX), Relaxed);
        self.bytes.store(over.bytes, Relaxed);
        self.live_bytes.store(over.live_bytes, Relaxed);
    }

    /// What the Rust heap counted over the frame, and the bytes live at its end.
    fn heap(&self) -> HeapCounts {
        HeapCounts {
            allocations: u64::from(self.allocations.load(Relaxed)),
            frees: u64::from(self.frees.load(Relaxed)),
            bytes: self.bytes.load(Relaxed),
            live_bytes: self.live_bytes.load(Relaxed),
        }
    }

    /// Adds `count` durations of `micros` in all to the timing's cell; a sum that will not fit holds
    /// the most it can, some 71 minutes, where the histogram keeps days: only a frame across a suspend
    /// gets there, and its row then holds less than the summary counted.
    fn add(&self, timing: MorkTiming, micros: u64, count: u64) {
        let code = timing as usize;
        let micros = u32::try_from(micros).unwrap_or(u32::MAX);
        let count = u32::try_from(count).unwrap_or(u32::MAX);
        // One thread writes the ring, so a load and a store are the whole add.
        self.micros[code].store(self.micros[code].load(Relaxed).saturating_add(micros), Relaxed);
        self.counts[code].store(self.counts[code].load(Relaxed).saturating_add(count), Relaxed);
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

    /// Starts the row of a frame that began at `start_us`, over the oldest, with the resident bytes
    /// last read.
    fn begin(&self, start_us: u64) {
        if self.rows.is_empty() {
            return;
        }
        let resident = self.under_way().map_or(0, |row| row.resident_bytes.load(Relaxed));
        let frame = self.begun.load(Relaxed);
        let row = self.row(frame);
        row.clear();
        row.start_us.store(start_us, Relaxed);
        row.resident_bytes.store(resident, Relaxed);
        self.begun.store(frame + 1, Relaxed);
    }

    /// The row of the frame under way; none before the first frame begins.
    fn under_way(&self) -> Option<&FrameRow> {
        self.begun().checked_sub(1).map(|frame| self.row(frame))
    }

    /// Counts `count` durations of `micros` in all for the timing in the frame under way.
    fn add(&self, timing: MorkTiming, micros: u64, count: u64) {
        if let Some(row) = self.under_way() {
            row.add(timing, micros, count);
        }
    }

    /// Marks the frame under way as the one a profile is written in.
    fn mark_capture(&self) {
        if let Some(row) = self.under_way() {
            row.capture.store(true, Relaxed);
        }
    }

    /// Ends the heap of the frame under way with what was counted over it.
    fn end_heap(&self, over: HeapCounts) {
        if let Some(row) = self.under_way() {
            row.end_heap(over);
        }
    }

    /// Keeps the process's resident bytes, just read, in the frame under way and the frames after it;
    /// before the first frame begins there is no row to keep them in, and the reading is dropped.
    fn note_resident(&self, bytes: u64) {
        if let Some(row) = self.under_way() {
            row.resident_bytes.store(bytes, Relaxed);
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

    /// Hands `each` the whole frames that began at most `window_us` before the frame under way,
    /// newest first, but those a profile was written in, and returns how many it handed and the wall
    /// time they spanned (`MorkRecent::span_us`).
    fn walk_window(&self, window_us: u64, mut each: impl FnMut(&FrameRow)) -> (u32, u64) {
        let Some(under_way) = self.begun().checked_sub(1) else {
            return (0, 0);
        };
        let now = self.row(under_way).start_us.load(Relaxed);
        let whole = under_way.min(self.rows.len() as u64 - 1);
        let (mut frames, mut span_us, mut captured_us) = (0, 0, 0);
        // The start of the frame after the one read: a frame lasts until it.
        let mut next_us = now;
        for frame in (under_way - whole..under_way).rev() {
            let row = self.row(frame);
            let start_us = row.start_us.load(Relaxed);
            let since = now.saturating_sub(start_us);
            if since > window_us {
                break;
            }
            let lasted = next_us.saturating_sub(start_us);
            next_us = start_us;
            if row.capture.load(Relaxed) {
                captured_us += lasted;
                continue;
            }
            frames += 1;
            span_us = since - captured_us;
            each(row);
        }
        (frames, span_us)
    }

    /// What each of `timings` counted over the recent window (`walk_window`), into `out` by place, in
    /// one walk of the window.
    fn recent(&self, timings: &[MorkTiming], window_us: u64, out: &mut [MorkRecent]) {
        let out = &mut out[..timings.len()];
        out.fill(MorkRecent::default());
        let mut totals = [0; MORK_TIMINGS];
        let (frames, span_us) = self.walk_window(window_us, |row| {
            for ((recent, total), timing) in out.iter_mut().zip(&mut totals).zip(timings) {
                let (micros, count) = row.cell(*timing);
                if count > 0 {
                    recent.counted += 1;
                    recent.durations += u64::from(count);
                    *total += micros;
                    recent.worst_us = recent.worst_us.max(micros);
                }
            }
        });
        for (recent, total) in out.iter_mut().zip(totals) {
            recent.frames = frames;
            recent.span_us = span_us;
            recent.mean_us = total.checked_div(u64::from(recent.counted)).unwrap_or(0);
        }
    }

    /// What the Rust heap counted over the recent window (`walk_window`), and the resident bytes read
    /// in it.
    fn recent_heap(&self, window_us: u64) -> MorkRecentHeap {
        let mut heap = MorkRecentHeap::default();
        let (mut allocations, mut bytes) = (0, 0);
        // The oldest frame's resident bytes, which the walk reaches last.
        let mut oldest_resident = 0;
        let mut newest = true;
        let (frames, _) = self.walk_window(window_us, |row| {
            let counted = row.heap();
            let resident = row.resident_bytes.load(Relaxed);
            if newest {
                newest = false;
                heap.live_bytes = counted.live_bytes;
                heap.resident_bytes = resident;
            }
            allocations += counted.allocations;
            bytes += counted.bytes;
            heap.allocations_worst = heap.allocations_worst.max(counted.allocations);
            heap.bytes_worst = heap.bytes_worst.max(counted.bytes);
            oldest_resident = resident;
        });
        heap.allocations_mean = allocations.checked_div(u64::from(frames)).unwrap_or(0);
        heap.bytes_mean = bytes.checked_div(u64::from(frames)).unwrap_or(0);
        if heap.resident_bytes > 0 && oldest_resident > 0 {
            heap.resident_change = heap.resident_bytes.cast_signed() - oldest_resident.cast_signed();
        }
        heap
    }
}

/// The timings counted off the frame's own calls, by the workers' threads or by the replica into a
/// histogram it holds: each enters a row as what its histogram's running totals grew by between the
/// frame's boundary and the next (`Timings::begin_frame`), so a job lands in the row of the frame it
/// finished in, and no other.
const BETWEEN_FRAMES: [MorkTiming; 7] = [
    MorkTiming::WorkerJob,
    MorkTiming::WorkerLatency,
    MorkTiming::MeshJob,
    MorkTiming::ColumnJob,
    MorkTiming::LightJob,
    MorkTiming::ConeJob,
    MorkTiming::EditShown,
];

/// A histogram's running totals as the last boundary read them.
#[derive(Default)]
struct Taken {
    micros: AtomicU64,
    count: AtomicU64,
}

impl Taken {
    /// What the totals `now` grew by since they were last taken, taken in turn only when their count
    /// grew: micros read ahead of their count (`Histogram::totals`) wait for it, so every duration
    /// enters a row whole, its micros at worst a frame before its count.
    fn take(&self, now: Totals) -> Option<Totals> {
        let earlier = Totals { micros: self.micros.load(Relaxed), count: self.count.load(Relaxed) };
        let grown = now.since(earlier);
        (grown.count > 0).then(|| {
            self.store(now);
            grown
        })
    }

    fn store(&self, now: Totals) {
        self.micros.store(now.micros, Relaxed);
        self.count.store(now.count, Relaxed);
    }
}

/// The Rust heap's counts as the last boundary read them.
#[derive(Default)]
struct HeapTaken {
    allocations: AtomicU64,
    frees: AtomicU64,
    bytes: AtomicU64,
}

impl HeapTaken {
    /// Keeps `now` and returns what was kept before, the live bytes aside, which are not differenced.
    fn swap(&self, now: HeapCounts) -> HeapCounts {
        // Only the API thread takes them, so a load and a store are the whole swap.
        let earlier = HeapCounts {
            allocations: self.allocations.load(Relaxed),
            frees: self.frees.load(Relaxed),
            bytes: self.bytes.load(Relaxed),
            live_bytes: 0,
        };
        self.allocations.store(now.allocations, Relaxed);
        self.frees.store(now.frees, Relaxed);
        self.bytes.store(now.bytes, Relaxed);
        earlier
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
    gpu_plants: Histogram,
    gpu_land: Histogram,
    gpu_window: Histogram,
    gpu_sky: Histogram,
    terrain_upload: Histogram,
    terrain_pages: Histogram,
    terrain_cull: Histogram,
    actors_upload: Histogram,
    ui: Histogram,
    ui_script: Histogram,
    edits_shown: Histogram,
    frames: FrameRing,
    /// By place in `BETWEEN_FRAMES`: the running totals at the last frame's boundary.
    taken: [Taken; BETWEEN_FRAMES.len()],
    /// The process's heap counts at the last frame's boundary.
    heap_taken: HeapTaken,
}

impl Timings {
    /// Makes empty timings at `at`, whose frames are kept in `rows`.
    ///
    /// # Safety
    /// `at` must be valid for a write of a `Timings` and aligned for one.
    pub unsafe fn init_in_place(at: *mut Self, rows: &'static [FrameRow]) {
        // SAFETY: the caller guarantees the place. Every field but the ring is atomic counters only,
        // and all of them at zero is an empty histogram or no totals taken; the ring is written whole.
        unsafe {
            at.write_bytes(0, 1);
            std::ptr::addr_of_mut!((*at).frames).write(FrameRing::new(rows));
        }
    }

    /// Ends the frame under way with what the timings counted between frames since its boundary
    /// (`BETWEEN_FRAMES`) and what the Rust heap counted, and begins the row of a frame that
    /// began at `start_ns`: what is counted from here on is the new frame's.
    pub fn begin_frame(&self, start_ns: u64, pool: &Pool) {
        for (timing, taken) in BETWEEN_FRAMES.into_iter().zip(&self.taken) {
            if let Some(counted) = taken.take(self.histogram(timing, pool).totals()) {
                self.frames.add(timing, counted.micros, counted.count);
            }
        }
        let heap = HeapCounts::now();
        self.frames.end_heap(heap.since(&self.heap_taken.swap(heap)));
        self.frames.begin(start_ns / 1000);
    }

    /// Keeps the process's resident bytes, as the client just read them, in the frame under way and
    /// the frames after it until the next reading; a reading before the first frame is dropped.
    pub fn note_resident(&self, bytes: u64) {
        self.frames.note_resident(bytes);
    }

    /// What each of `timings` counted over the recent window, frame by frame, into `out` by place.
    pub fn recent(&self, timings: &[MorkTiming], window_ms: u32, out: &mut [MorkRecent]) {
        self.frames.recent(timings, u64::from(window_ms) * 1000, out);
    }

    /// What the Rust heap counted over the recent window, and the resident bytes read in it.
    pub fn recent_heap(&self, window_ms: u32) -> MorkRecentHeap {
        self.frames.recent_heap(u64::from(window_ms) * 1000)
    }

    /// Marks the frame under way as the one a profile is written in, so that its stall is read as the
    /// capture's: the rows keep the mark, and the recent figures pass the frame over.
    pub fn mark_capture(&self) {
        self.frames.mark_capture();
    }

    /// The ring's rows, oldest first, as a profile holds them: a line naming the columns, the frame's
    /// start, whether a profile was written in it, every timing by its name and then the heap's
    /// (`HEAP_COLUMNS`); and a line a frame, each timing's cell its microseconds and the durations
    /// counted, `micros/count`, and each of the heap's a number. A row says whether its frame is
    /// whole or the one under way, the last, which has not counted all of it yet: its interval to
    /// the next frame, the jobs finished and the heap's counts before the next, at least.
    pub fn write_rows(&self, out: &mut impl fmt::Write) -> fmt::Result {
        write!(out, "{COLUMNS} start-us {CAPTURE}")?;
        for timing in MorkTiming::ALL {
            write!(out, " {}", timing.name())?;
        }
        for column in HEAP_COLUMNS {
            write!(out, " {column}")?;
        }
        writeln!(out)?;
        let mut rows = self.frames.kept().peekable();
        while let Some(row) = rows.next() {
            let frame = if rows.peek().is_some() { WHOLE } else { UNDER_WAY };
            let capture = if row.capture.load(Relaxed) { "yes" } else { "no" };
            write!(out, "{frame} {} {capture}", row.start_us.load(Relaxed))?;
            for timing in MorkTiming::ALL {
                let (micros, count) = row.cell(timing);
                write!(out, " {micros}/{count}")?;
            }
            let HeapCounts { allocations, frees, bytes, live_bytes } = row.heap();
            let resident_bytes = row.resident_bytes.load(Relaxed);
            writeln!(out, " {allocations} {frees} {bytes} {live_bytes} {resident_bytes}")?;
        }
        Ok(())
    }

    /// Counts the core's own pump, on the API thread's CPU, in its histogram and in the frame under
    /// way.
    pub fn record_pump(&self, duration: Duration) {
        self.record(MorkTiming::Pump, &self.pump, duration);
    }

    /// Counts the core's own actors' pump, on the API thread's CPU, in its histogram and in the frame
    /// under way.
    pub fn record_actors_pump(&self, duration: Duration) {
        self.record(MorkTiming::ActorsPump, &self.actors_pump, duration);
    }

    /// Counts a duration the API thread measured in the timing's histogram and in the frame under way.
    fn record(&self, timing: MorkTiming, histogram: &Histogram, duration: Duration) {
        histogram.record(duration);
        self.frames.add(timing, metrics::micros(duration), 1);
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
        self.record(timing, histogram, duration);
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
            MorkTiming::GpuPlants => &self.gpu_plants,
            MorkTiming::GpuLand => &self.gpu_land,
            MorkTiming::GpuWindow => &self.gpu_window,
            MorkTiming::GpuSky => &self.gpu_sky,
            MorkTiming::TerrainUpload => &self.terrain_upload,
            MorkTiming::TerrainPages => &self.terrain_pages,
            MorkTiming::TerrainCull => &self.terrain_cull,
            MorkTiming::ActorsUpload => &self.actors_upload,
            MorkTiming::Ui => &self.ui,
            MorkTiming::UiScript => &self.ui_script,
            MorkTiming::Pump
            | MorkTiming::WorkerJob
            | MorkTiming::WorkerLatency
            | MorkTiming::ActorsPump
            | MorkTiming::MeshJob
            | MorkTiming::ColumnJob
            | MorkTiming::EditShown
            | MorkTiming::LightJob
            | MorkTiming::ConeJob => {
                return None;
            }
        })
    }

    /// Forgets everything every timing has counted, the workers' and the frames' rows too, so that
    /// what follows is counted on its own: a measured window opens (`mork_core_timings_clear`), and
    /// its rows and its summaries cover the same frames. A worker's job that finishes while it clears,
    /// or before the window's first frame begins, may be in the summaries and in no row.
    pub fn clear(&self, pool: &Pool) {
        self.frames.clear();
        for timing in MorkTiming::ALL {
            if let Place::Own(histogram) = self.locate(timing, pool) {
                histogram.clear();
            }
        }
        pool.clear_timings();
        for taken in &self.taken {
            taken.store(Totals::default());
        }
        // The process's heap is never cleared: the window's first row counts from here.
        self.heap_taken.swap(HeapCounts::now());
    }

    /// What a timing has counted so far, read in place.
    pub fn summary(&self, timing: MorkTiming, pool: &Pool) -> MorkSummary {
        self.histogram(timing, pool).summary()
    }

    /// The histogram a timing is counted in, the API thread's or the workers'.
    fn histogram<'a>(&'a self, timing: MorkTiming, pool: &'a Pool) -> &'a Histogram {
        match self.locate(timing, pool) {
            Place::Own(histogram) | Place::Pool(histogram) => histogram,
        }
    }

    /// Where a timing's histogram lives: `Place::Own` for `Timings`'s own, `Place::Pool` for
    /// `Pool`'s workers' histograms (cleared together under `Pool::clear_timings`).
    fn locate<'a>(&'a self, timing: MorkTiming, pool: &'a Pool) -> Place<'a> {
        let jobs = pool.jobs();
        match timing {
            MorkTiming::Pump => Place::Own(&self.pump),
            MorkTiming::Frame => Place::Own(&self.frame),
            MorkTiming::FrameInterval => Place::Own(&self.frame_interval),
            MorkTiming::Visit => Place::Own(&self.visit),
            MorkTiming::Draw => Place::Own(&self.draw),
            MorkTiming::Gpu => Place::Own(&self.gpu),
            MorkTiming::ActorsPump => Place::Own(&self.actors_pump),
            MorkTiming::ActorsScript => Place::Own(&self.actors_script),
            MorkTiming::GpuActors => Place::Own(&self.gpu_actors),
            MorkTiming::GpuUpload => Place::Own(&self.gpu_upload),
            MorkTiming::GpuTerrain => Place::Own(&self.gpu_terrain),
            MorkTiming::GpuPlants => Place::Own(&self.gpu_plants),
            MorkTiming::GpuLand => Place::Own(&self.gpu_land),
            MorkTiming::GpuWindow => Place::Own(&self.gpu_window),
            MorkTiming::GpuSky => Place::Own(&self.gpu_sky),
            MorkTiming::TerrainUpload => Place::Own(&self.terrain_upload),
            MorkTiming::TerrainPages => Place::Own(&self.terrain_pages),
            MorkTiming::TerrainCull => Place::Own(&self.terrain_cull),
            MorkTiming::ActorsUpload => Place::Own(&self.actors_upload),
            MorkTiming::Ui => Place::Own(&self.ui),
            MorkTiming::UiScript => Place::Own(&self.ui_script),
            MorkTiming::EditShown => Place::Own(&self.edits_shown),
            MorkTiming::MeshJob => Place::Pool(jobs.meshing),
            MorkTiming::ColumnJob => Place::Pool(jobs.topping),
            MorkTiming::WorkerJob => Place::Pool(jobs.service),
            MorkTiming::WorkerLatency => Place::Pool(jobs.latency),
            MorkTiming::LightJob => Place::Pool(jobs.lighting),
            MorkTiming::ConeJob => Place::Pool(jobs.coning),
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

/// Where a timing's histogram lives: `Timings`'s own, or `Pool`'s workers'.
enum Place<'a> {
    Own(&'a Histogram),
    Pool(&'a Histogram),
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
            MorkTiming::ConeJob,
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
        let jobs = pool.jobs();
        for histogram in [jobs.service, jobs.latency, jobs.meshing, jobs.topping, jobs.lighting, jobs.coning] {
            histogram.record(Duration::from_micros(5));
        }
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
        let pool = Pool::new();
        timings.record_clients(MorkTiming::Frame, Duration::from_micros(1));
        assert_eq!(column(&timings, MorkTiming::Frame), [], "no frame has begun");
        for frame in 1..=5 {
            timings.begin_frame(frame * 1_000_000, &pool);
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
            timings.begin_frame(frame * 16_666_667, &pool);
            timings.record_clients(MorkTiming::Frame, Duration::from_nanos(frame * 123_456 + 999));
            timings.record_clients(MorkTiming::FrameInterval, Duration::from_nanos(16_666_667));
            timings.record_pump(Duration::from_nanos(frame * 7_777 + 1));
            timings.record_actors_pump(Duration::from_nanos(frame * 3_333));
            pool.jobs().meshing.record(Duration::from_nanos(frame * 55_555));
            timings.edits_shown().record(Duration::from_nanos(frame * 11_111));
        }
        // The jobs of the frame under way are counted into its row as the next frame begins.
        timings.begin_frame(40 * 16_666_667, &pool);
        let timings_in_rows = [
            MorkTiming::Frame,
            MorkTiming::FrameInterval,
            MorkTiming::Pump,
            MorkTiming::ActorsPump,
            MorkTiming::MeshJob,
            MorkTiming::EditShown,
        ];
        for timing in timings_in_rows {
            let (micros, counts) = column(&timings, timing)
                .into_iter()
                .fold((0, 0), |(micros, counts), (cell, count)| (micros + cell, counts + u64::from(count)));
            let histogram = timings.histogram(timing, &pool).snapshot();
            assert_eq!(Duration::from_micros(micros), histogram.total(), "{timing:?}");
            assert_eq!(counts, timings.summary(timing, &pool).count, "{timing:?}");
        }
    }

    #[test]
    fn the_rows_count_every_job_a_worker_finishes_while_the_frames_begin() {
        const FRAMES: u64 = 20_000;
        let timings = keeping(usize::try_from(FRAMES).expect("a usize") + 1);
        let pool = Pool::new();
        let meshing = pool.jobs().meshing;
        let done = std::sync::atomic::AtomicBool::new(false);
        // A job before the first frame is in no row, so the first begins before the worker.
        timings.begin_frame(0, &pool);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                let mut job = 0_u64;
                while !done.load(Relaxed) {
                    meshing.record(Duration::from_micros(job % 97 + 1));
                    job += 1;
                }
            });
            // The boundaries are some nanoseconds each: they begin once the worker is recording.
            while meshing.totals().count == 0 {
                std::hint::spin_loop();
            }
            for frame in 1..FRAMES {
                timings.begin_frame(frame * 1000, &pool);
            }
            done.store(true, Relaxed);
        });
        // The worker has stopped: the last boundary takes all it counted.
        timings.begin_frame(FRAMES * 1000, &pool);
        let (micros, counts) = column(&timings, MorkTiming::MeshJob)
            .into_iter()
            .fold((0, 0), |(micros, counts), (cell, count)| (micros + cell, counts + u64::from(count)));
        assert!(counts > 0, "the worker finished jobs while the frames began");
        assert_eq!((micros, counts), (meshing.totals().micros, meshing.totals().count));
    }

    #[test]
    fn every_timing_reaches_the_rows_one_way() {
        let timings = Timings::default();
        // The timings the core counts itself on the API thread (`record_pump`, `record_actors_pump`).
        let cores_own = [MorkTiming::Pump, MorkTiming::ActorsPump];
        for timing in MorkTiming::ALL {
            let ways =
                [timings.clients(timing).is_some(), cores_own.contains(&timing), BETWEEN_FRAMES.contains(&timing)];
            assert_eq!(ways.into_iter().filter(|way| *way).count(), 1, "{timing:?}: {ways:?}");
        }
    }

    #[test]
    fn a_duration_is_taken_once_its_count_is_and_its_micros_wait_for_it() {
        let taken = Taken::default();
        let ahead = Totals { micros: 7, count: 0 };
        assert_eq!(taken.take(ahead), None, "micros read before their count are not taken");
        assert_eq!((taken.micros.load(Relaxed), taken.count.load(Relaxed)), (0, 0), "nor kept as taken");
        assert_eq!(taken.take(Totals { micros: 7, count: 1 }), Some(Totals { micros: 7, count: 1 }));
        assert_eq!(taken.take(Totals { micros: 7, count: 1 }), None, "nothing grew since");
    }

    #[test]
    fn a_row_keeps_what_the_recent_figures_walk_at_its_start() {
        // The process block's rows are this size each (`state::footprint`).
        assert_eq!(size_of::<FrameRow>(), 272);
        assert_eq!(std::mem::offset_of!(FrameRow, capture), 8);
        assert!(std::mem::offset_of!(FrameRow, allocations) > std::mem::offset_of!(FrameRow, counts));
    }

    #[test]
    fn jobs_finished_between_two_boundaries_land_in_that_row_and_no_other() {
        let timings = keeping(8);
        let pool = Pool::new();
        let jobs = pool.jobs();
        jobs.meshing.record(Duration::from_micros(1));
        timings.begin_frame(1000, &pool);
        jobs.meshing.record(Duration::from_micros(5));
        jobs.meshing.record(Duration::from_micros(6));
        jobs.latency.record(Duration::from_micros(40));
        timings.begin_frame(2000, &pool);
        timings.begin_frame(3000, &pool);
        jobs.meshing.record(Duration::from_micros(7));
        jobs.coning.record(Duration::from_micros(13));
        timings.edits_shown().record(Duration::from_micros(9));
        timings.begin_frame(4000, &pool);
        assert_eq!(column(&timings, MorkTiming::MeshJob), [(11, 2), (0, 0), (7, 1), (0, 0)], "none before the first");
        assert_eq!(column(&timings, MorkTiming::WorkerLatency), [(40, 1), (0, 0), (0, 0), (0, 0)]);
        assert_eq!(column(&timings, MorkTiming::EditShown), [(0, 0), (0, 0), (9, 1), (0, 0)]);
        assert_eq!(column(&timings, MorkTiming::ConeJob), [(0, 0), (0, 0), (13, 1), (0, 0)]);
        assert_eq!(column(&timings, MorkTiming::LightJob), [(0, 0); 4]);
    }

    #[test]
    fn clearing_the_timings_clears_the_rows() {
        let timings = keeping(4);
        let pool = Pool::new();
        timings.begin_frame(1000, &pool);
        timings.record_clients(MorkTiming::Frame, Duration::from_micros(5));
        timings.begin_frame(2000, &pool);
        timings.clear(&pool);
        assert_eq!(column(&timings, MorkTiming::Frame), []);
        assert_eq!(recent(&timings, MorkTiming::Frame, 1000), MorkRecent::default());
        timings.begin_frame(3000, &pool);
        timings.record_clients(MorkTiming::Frame, Duration::from_micros(7));
        assert_eq!(column(&timings, MorkTiming::Frame), [(7, 1)], "a frame after the clear starts afresh");
    }

    #[test]
    fn a_measured_window_that_opens_leaves_no_row_and_no_job_from_before_it() {
        let timings = keeping(4);
        let pool = Pool::new();
        let jobs = pool.jobs();
        timings.begin_frame(1000, &pool);
        jobs.meshing.record(Duration::from_micros(50));
        timings.begin_frame(2000, &pool);
        jobs.meshing.record(Duration::from_micros(30));
        timings.clear(&pool);
        timings.begin_frame(3000, &pool);
        jobs.meshing.record(Duration::from_micros(7));
        timings.begin_frame(4000, &pool);
        assert_eq!(
            column(&timings, MorkTiming::MeshJob),
            [(7, 1), (0, 0)],
            "a job before the window is in none of its rows, and one in it is not taken for one before"
        );
    }

    /// Each kept row's heap counts, oldest first.
    fn heap_column(timings: &Timings) -> Vec<HeapCounts> {
        timings.frames.kept().map(FrameRow::heap).collect()
    }

    #[test]
    fn an_allocation_shows_in_the_row_of_its_frame_and_its_free_in_the_frame_it_is_freed_in() {
        let timings = keeping(4);
        let pool = Pool::new();
        timings.begin_frame(1000, &pool);
        let kept = std::hint::black_box(vec![0_u8; 4096]);
        timings.begin_frame(2000, &pool);
        drop(kept);
        timings.begin_frame(3000, &pool);
        let rows = heap_column(&timings);
        // The test has the process to itself (`.config/nextest.toml`), but the runtime may allocate
        // beside it, so the counts are bounds.
        assert!(rows[0].allocations >= 1 && rows[0].bytes >= 4096, "{rows:?}");
        assert!(rows[1].frees >= 1, "{rows:?}");
        assert!(rows[0].live_bytes >= 4096 && rows[1].live_bytes < rows[0].live_bytes, "{rows:?}");
        assert_eq!(rows[2], HeapCounts::default(), "the frame under way has not ended");
    }

    #[test]
    fn the_resident_bytes_read_stay_in_the_rows_until_the_next_reading() {
        let timings = keeping(8);
        let pool = Pool::new();
        timings.begin_frame(1000, &pool);
        timings.begin_frame(2000, &pool);
        timings.note_resident(500);
        timings.begin_frame(3000, &pool);
        timings.begin_frame(4000, &pool);
        timings.note_resident(700);
        timings.begin_frame(5000, &pool);
        let resident: Vec<u64> = timings.frames.kept().map(|row| row.resident_bytes.load(Relaxed)).collect();
        assert_eq!(resident, [0, 500, 500, 700, 700]);
    }

    #[test]
    fn the_frame_a_profile_is_written_in_is_marked_and_passed_over_by_the_recent_figures() {
        let timings = keeping(8);
        let pool = Pool::new();
        // Frames of 10 ms but the capture's, which stalls for another 10.
        for (frame, start_ms) in [0_u64, 10, 30, 40].into_iter().enumerate() {
            timings.begin_frame(start_ms * 1_000_000, &pool);
            if frame == 1 {
                timings.mark_capture();
            }
            let stall = if frame == 1 { 900 } else { 0 };
            timings.record_clients(MorkTiming::Frame, Duration::from_micros(100 + stall));
        }
        assert_eq!(
            recent(&timings, MorkTiming::Frame, 1000),
            MorkRecent { frames: 2, counted: 2, span_us: 20_000, mean_us: 100, worst_us: 100, durations: 2 },
            "the capture's frame is in the window, but neither its stall nor its time is the game's"
        );
        let mut text = String::new();
        timings.write_rows(&mut text).expect("a string takes it");
        let marks: Vec<&str> = text.lines().skip(1).map(|line| line.split(' ').nth(2).expect("a mark")).collect();
        assert_eq!(marks, ["no", "yes", "no", "no"]);
    }

    #[test]
    fn a_recent_window_is_the_whole_frames_that_began_within_it_with_their_mean_and_worst() {
        let timings = keeping(8);
        // Frames 10 ms apart; the GPU timed every third.
        for frame in 0..6_u64 {
            timings.frames.begin(frame * 10_000);
            timings.frames.add(MorkTiming::Frame, 1000 + frame * 100, 1);
            if frame % 3 == 0 {
                timings.frames.add(MorkTiming::Gpu, 2000 + frame, 1);
            }
        }
        // The frame under way began at 50 ms; within 30 ms of it began those of 20, 30 and 40 ms.
        assert_eq!(
            recent(&timings, MorkTiming::Frame, 30),
            MorkRecent { frames: 3, counted: 3, span_us: 30_000, mean_us: 1300, worst_us: 1400, durations: 3 }
        );
        assert_eq!(
            recent(&timings, MorkTiming::Gpu, 30),
            MorkRecent { frames: 3, counted: 1, span_us: 30_000, mean_us: 2003, worst_us: 2003, durations: 1 },
            "the frame of 30 ms alone was timed"
        );
        let all = recent(&timings, MorkTiming::Frame, 1000);
        assert_eq!((all.frames, all.span_us, all.worst_us), (5, 50_000, 1400), "the window reaches past the first");
        assert_eq!(recent(&timings, MorkTiming::Draw, 1000).counted, 0);
    }

    #[test]
    fn a_recent_window_counts_the_durations_its_frames_held() {
        let timings = keeping(8);
        for (frame, jobs) in [0, 3, 0, 2, 0].into_iter().enumerate() {
            timings.frames.begin(frame as u64 * 10_000);
            if jobs > 0 {
                timings.frames.add(MorkTiming::MeshJob, 100 * jobs, jobs);
            }
        }
        let meshing = recent(&timings, MorkTiming::MeshJob, 1000);
        assert_eq!((meshing.frames, meshing.counted, meshing.durations), (4, 2, 5), "five jobs in two of four frames");
        assert_eq!((meshing.mean_us, meshing.worst_us), (250, 300), "a frame's jobs together");
    }

    #[test]
    fn a_recent_window_s_heap_is_its_frames_allocations_and_the_resident_bytes_read_in_it() {
        let timings = keeping(8);
        let counted = |allocations, bytes, live_bytes| HeapCounts { allocations, frees: 0, bytes, live_bytes };
        // Frames 10 ms apart, each row's heap ended as the next begins; the resident bytes read twice.
        let heaps = [counted(9, 900, 50), counted(1, 100, 60), counted(4, 400, 70), counted(2, 200, 80)];
        for (frame, heap) in heaps.into_iter().enumerate() {
            timings.frames.begin(frame as u64 * 10_000);
            match frame {
                1 => timings.frames.note_resident(5000),
                3 => timings.frames.note_resident(7000),
                _ => {}
            }
            timings.frames.end_heap(heap);
        }
        timings.frames.begin(40_000);
        // Within 30 ms of the frame under way, the frames of 10, 20 and 30 ms.
        assert_eq!(
            timings.recent_heap(30),
            MorkRecentHeap {
                allocations_mean: 7 / 3,
                allocations_worst: 4,
                bytes_mean: 700 / 3,
                bytes_worst: 400,
                live_bytes: 80,
                resident_bytes: 7000,
                resident_change: 2000,
            }
        );
        let all = timings.recent_heap(1000);
        assert_eq!((all.allocations_mean, all.allocations_worst), (16 / 4, 9), "the window reaches past the first");
        assert_eq!(all.resident_change, 0, "the first frame holds no reading to measure the change from");
        assert_eq!(keeping(3).recent_heap(1000), MorkRecentHeap::default(), "no frame has begun");
    }

    #[test]
    fn one_walk_of_the_window_says_what_each_timing_asked_for_counted() {
        let timings = keeping(8);
        for frame in 0..6_u64 {
            timings.frames.begin(frame * 10_000);
            timings.frames.add(MorkTiming::Frame, 1000 + frame * 100, 1);
            if frame % 3 == 0 {
                timings.frames.add(MorkTiming::Gpu, 2000 + frame, 1);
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
            timings.frames.add(MorkTiming::Frame, frame, 1);
        }
        let window = recent(&timings, MorkTiming::Frame, 1000);
        assert_eq!((window.frames, window.worst_us, window.span_us), (2, 8, 2), "the frame under way and two whole");
        assert_eq!(recent(&keeping(3), MorkTiming::Frame, 1000), MorkRecent::default(), "no frame has begun");
    }

    #[test]
    fn the_rows_are_written_with_a_column_for_each_timing() {
        let timings = keeping(4);
        timings.frames.begin(10);
        timings.record_clients(MorkTiming::Frame, Duration::from_micros(5));
        timings.frames.begin(20);
        let mut text = String::new();
        timings.write_rows(&mut text).expect("a string takes it");
        let mut lines = text.lines();
        let columns: Vec<&str> = lines.next().expect("the columns").split(' ').collect();
        assert_eq!(columns[..3], ["columns:", "start-us", "capture"]);
        assert_eq!(columns[3..3 + MORK_TIMINGS], MorkTiming::ALL.map(MorkTiming::name));
        assert_eq!(columns[3 + MORK_TIMINGS..], HEAP_COLUMNS);
        let frame = MorkTiming::Frame as usize + 3;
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
