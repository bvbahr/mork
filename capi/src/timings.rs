//! The client's timings: what each named system on the main thread, the GPU and the workers take,
//! counted where the budgets can read them as percentiles (D-CBCY4M2MH23FPM7A). The core times its
//! own systems; the client times its own and hands the core the durations, so one histogram
//! mechanism serves both languages and lives in the process block.

// The timings are made in their place in the process block.
#![allow(unsafe_code)]

use std::time::Duration;

use mork_core::metrics::{Histogram, MorkSummary};
use mork_core::workers::Pool;
use mork_core::{clock, thread_cpu};

use crate::settings::MorkText;

/// How many timing codes there are: a client reads every timing by asking for codes 0 up to it.
/// Named as a literal because the header takes constants as literals; `MorkTiming::ALL`'s type
/// holds it to the list.
pub const MORK_TIMINGS: usize = 20;

/// What the GPU's timings count by, as a report names it: the GPU's own timer queries.
const GPU_TIMER: &str = "gpu timer";

/// A timing's name and the clock it is read on, as a report prints them: the core's words, so that
/// every client's report names a timing and a clock as the server's does (D-GFA2WEPZTFD5MWA7).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MorkTimingInfo {
    pub name: MorkText,
    pub clock: MorkText,
}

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

    /// The name and the clock, in the texts that cross to C.
    pub(crate) fn info(self) -> MorkTimingInfo {
        MorkTimingInfo { name: MorkText::of(self.name()), clock: MorkText::of(self.clock()) }
    }
}

/// The histograms of the timings the API thread records; the workers' live in their pool. They are
/// some kilobytes each, so they are made in their place in the block (`init_in_place`), never on a
/// stack.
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
}

impl Timings {
    /// Makes empty timings at `at`.
    ///
    /// # Safety
    /// `at` must be valid for a write of a `Timings` and aligned for one.
    pub unsafe fn init_in_place(at: *mut Self) {
        // SAFETY: the caller guarantees the place. Every field is a histogram of atomic counters
        // only, and all of them at zero is an empty histogram.
        unsafe { at.write_bytes(0, 1) };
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

    /// Counts a duration the client measured; false for a timing the core measures itself. This is
    /// the one place that says which timings are the client's.
    pub fn record_clients(&self, timing: MorkTiming, duration: Duration) -> bool {
        let histogram = match timing {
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
                return false;
            }
        };
        histogram.record(duration);
        true
    }

    /// Forgets everything every timing has counted, the workers' too, so that what follows is
    /// counted on its own: a measured window opens (`mork_core_timings_clear`).
    pub fn clear(&self, pool: &Pool) {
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::MORK_TEXT_BYTES;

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

    #[test]
    fn timings_made_in_place_are_empty() {
        let mut place = std::mem::MaybeUninit::<Timings>::uninit();
        // SAFETY: the place is a `Timings`' own.
        unsafe { Timings::init_in_place(place.as_mut_ptr()) };
        // SAFETY: just made.
        let timings = unsafe { place.assume_init_ref() };
        let pool = Pool::new();
        for timing in [MorkTiming::Pump, MorkTiming::Frame, MorkTiming::Gpu] {
            assert_eq!(timings.summary(timing, &pool).count, 0, "{timing:?}");
        }
    }
}
