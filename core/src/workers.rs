//! The core's workers (D-AHGQ7ATNXARUGNTS): a fixed set of threads started at init, fed through one
//! mutex-and-condvar queue (ordinary and limb-shading FIFOs under one lock) by the API thread. Each
//! does the task it takes in the session record the task names—building a chunk, finding a chunk
//! column's tops, lighting and meshing a chunk, lighting the box around an actor, or shading actors'
//! limbs for a flashlight—and reports it through a completion queue the pump drains: a worker never
//! publishes anything to the client itself.
//!
//! The queue is one lock on purpose: at realistic job costs it scaled near-linearly where measured (see
//! the decision), and it cannot lose a wake-up. The queue and each worker's scratch live in the
//! process block, so a request allocates nothing.

// The session is reached through a pointer, valid while jobs are in flight.
#![allow(unsafe_code)]

use std::sync::atomic::{
    AtomicBool, AtomicPtr, AtomicU32, AtomicU64, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
};
use std::sync::{Arc, Condvar, Mutex, RwLock};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::actors::arena::{Arena, Full};
use crate::fifo::Fifo;
use crate::inbox::{Inbox, Parcel};
use crate::metrics::{Distribution, Histogram};
use crate::protocol::fold_check;
use crate::session::{
    ColumnMode, JobKind, LIGHT_SLOTS, MAX_CONE_JOBS_OUT, MAX_PAGES_PER_MESH, MAX_TRIM, MeshJob, NO_SLOT, OPEN_TOPS,
    Outcome, Session, SquareSource, Task, TopsChanged, WorkerSide, square_slot,
};
use crate::world::block::MorkBlockTable;
use crate::world::buildings::trim::Bared;
use crate::world::chunk::{self, Blocks};
use crate::world::codec::{self, chunk_hash};
use crate::world::cone::{BeamChunk, OpacityBox, OpacityBoxWriter, shade_beam_snapshot};
use crate::world::coords::{AREA, ChunkPos, EDGE, VOLUME, column_index, local_xyz};
use crate::world::finish::{FinishGround, Finisher};
use crate::world::ground::{self, HeldSides, SquareView};
use crate::world::light::{ActorBox, ColumnTops, Gather, LightVolume, List, NO_TOP, neighbour};
use crate::world::map::{Square, square_of, square_of_voxel};
use crate::world::mesh::{MAX_QUADS, Mesher, Quad, Slopes};
use crate::world::plants::glow::{chunk_glows, may_glow};
use crate::world::plants::{ColumnPlants, PlantRules};
use crate::world::sky::{Heights, SEEDED};
use crate::world::voxel::{Voxel, all_legal};
use crate::world::worldgen::Generator;
use crate::{clock, thread_cpu};

/// The most ordinary tasks a session has out at once, queued, in work or done and not yet taken
/// back (`Pool::next_done`), which sizes the ordinary pending and completion queues (limb-shading
/// tasks are bounded apart by `MAX_QUEUED_SHADES`). It is a bound of its own, not one task per
/// record a session holds (`MAX_SLOTS` chunk slots, as many mesh slots and fewer columns), so that
/// the slots can grow without growing the queues: a task refused past it is listed and tried again,
/// as one that finds no free slot is (replica.rs). The queues need only keep every worker fed
/// between two pumps, each of which hands out and takes back as many tasks as content's `pump`
/// limits allow: this holds many pumps' worth of the base set's, so a join fills them before it
/// meets the bound.
pub const MAX_QUEUED_TASKS: usize = 1 << 14;
/// The most flashlight-shading tasks out at once: one per light slot, held apart from ordinary
/// tasks so shade work never counts toward `is_at_rest` and stays ahead of terrain work.
pub const MAX_QUEUED_SHADES: usize = LIGHT_SLOTS as usize;

type TaskQueue = Mutex<Fifo<u32, MAX_QUEUED_TASKS>>;
type ShadeQueue = Mutex<Fifo<u32, MAX_QUEUED_SHADES>>;

/// Pending work for the pool: shade jobs go ahead of ordinary jobs so limb shadows finish within
/// a frame, but after `LIGHT_SLOTS` shade jobs in a row an ordinary job goes next if one waits so
/// terrain work never starves under steady shading. The beams' boxes are the first of the ordinary jobs,
/// so that lights keep up with their holders while new ground is built, but never two in a row while
/// another waits. The boxes of others go first too: as few are out at once, one behind the meshes would
/// keep the player's own from being asked for. How much of the workers they take while much waits is
/// bounded where they are asked for (`Replica::beam_due`): a box takes as long as many meshes.
struct JobQueues {
    ordinary: Fifo<u32, MAX_QUEUED_TASKS>,
    boxes: Fifo<u32, { MAX_CONE_JOBS_OUT as usize }>,
    shade: Fifo<u32, MAX_QUEUED_SHADES>,
    consecutive_shades: u32,
    /// Whether the last ordinary job taken was from `boxes`.
    box_went: bool,
}

impl JobQueues {
    fn new() -> Self {
        Self {
            ordinary: Fifo::new(0),
            boxes: Fifo::new(0),
            shade: Fifo::new(0),
            consecutive_shades: 0,
            box_went: false,
        }
    }

    fn pop_ordinary(&mut self) -> Option<u32> {
        let queued = if self.box_went { self.ordinary.pop() } else { None };
        let beam_box = if queued.is_none() { self.boxes.pop() } else { None };
        self.box_went = beam_box.is_some();
        queued.or(beam_box).or_else(|| self.ordinary.pop())
    }

    fn pop(&mut self) -> Option<u32> {
        if self.consecutive_shades >= LIGHT_SLOTS
            && let Some(task) = self.pop_ordinary()
        {
            self.consecutive_shades = 0;
            return Some(task);
        }
        if let Some(task) = self.shade.pop() {
            self.consecutive_shades = self.consecutive_shades.saturating_add(1);
            return Some(task);
        }
        if let Some(task) = self.pop_ordinary() {
            self.consecutive_shades = 0;
            return Some(task);
        }
        None
    }
}

/// What the workers have done, cumulative since init. Counters, read for reporting, not synchronisation.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MorkWorkerStats {
    pub generated: u64,
    pub installed: u64,
    pub edited: u64,
    /// Shown-slot overlay jobs built from a resident chunk and a predicted voxel list.
    pub overlaid: u64,
    /// Jobs whose chunk came out with a hash other than the server's.
    pub mismatched: u64,
    /// Jobs whose input was not a chunk of the announced blocks.
    pub failed: u64,
    pub cancelled: u64,
    /// Chunks lit and meshed.
    pub meshed: u64,
    /// Meshes that found too few free pages, and were not stored.
    pub out_of_pages: u64,
    /// Slants that found no room for their shape in a beam's box, so that the beam met a whole block there.
    pub slants_shut: u64,
    /// Chunk columns whose tops were found.
    pub columns: u64,
    /// Boxes around actors lit, for the light they stand in and the one they carry.
    pub lit: u64,
    /// Ordinary tasks refused because `MAX_QUEUED_TASKS` were out, each listed and tried again: the
    /// ordinary queues' pressure, which a measured window's start does not clear, so a join's
    /// refusals still show.
    pub refused: u64,
    /// The most ordinary tasks that were ever out at once, against `MAX_QUEUED_TASKS` (limb-shading
    /// tasks are counted apart).
    pub most_out: u64,
}

#[derive(Default)]
struct Counters {
    generated: AtomicU64,
    installed: AtomicU64,
    edited: AtomicU64,
    overlaid: AtomicU64,
    mismatched: AtomicU64,
    failed: AtomicU64,
    cancelled: AtomicU64,
    meshed: AtomicU64,
    out_of_pages: AtomicU64,
    slants_shut: AtomicU64,
    columns: AtomicU64,
    lit: AtomicU64,
}

pub struct Pool {
    jobs: Mutex<JobQueues>,
    wake: Condvar,
    done: TaskQueue,
    shade_done: ShadeQueue,
    /// Jobs requested and not yet finished (ordinary and shade together): while nonzero the
    /// session block may not be returned.
    in_flight: AtomicU32,
    /// Ordinary tasks submitted and not yet taken back by `next_done`, which the API thread alone
    /// counts: at most `MAX_QUEUED_TASKS`, so neither queue can be full when a task is pushed onto
    /// it. Shade tasks are counted apart in `shade_out` so they do not hold `is_at_rest`.
    out: AtomicUsize,
    /// Shade tasks submitted and not yet taken back by `next_shade_done`: at most
    /// `MAX_QUEUED_SHADES`.
    shade_out: AtomicUsize,
    /// What `submit` saw of the bound (`MorkWorkerStats`). The API thread alone writes them, so each is
    /// a plain load and store, no read-modify-write: the bound's check costs one load and a branch more.
    refused: AtomicU64,
    most_out: AtomicUsize,
    stop: AtomicBool,
    /// The session the queued jobs belong to; null between sessions.
    session: AtomicPtr<Session>,
    /// The rules that place the trees and rocks of a faceted session's map, where its content has any.
    plants: RwLock<Option<Arc<PlantRules>>>,
    counters: Counters,
    /// Serialises whole-pool snapshots (`timings`) and clears (`clear_timings`) against workers
    /// recording a finished job's timings (`record_job_timings`). Workers take the shared side so
    /// they never block one another — each histogram's atomics handle concurrent writers — while
    /// snapshots and clears take the exclusive side so no job is ever half-recorded or half-cleared
    /// across `service` and `latency`.
    timing_gate: RwLock<()>,
    /// The worker thread's CPU on each job, and each job's wall time from its request to its
    /// completion.
    service: Histogram,
    latency: Histogram,
    /// The worker thread's CPU on each mesh job: what a chunk costs to light and mesh.
    meshing: Histogram,
    /// The worker thread's CPU on each column job: what finding a column's tops costs, as an edit's
    /// relight begins.
    topping: Histogram,
    /// The worker thread's CPU on each light job: what lighting the box around an actor costs.
    lighting: Histogram,
    /// The worker thread's CPU on each cone job: what building a flashlight beam's opacity box costs.
    coning: Histogram,
}

/// The workers' histograms (`Pool::jobs`), as `Pool` describes each.
pub struct JobHistograms<'a> {
    pub service: &'a Histogram,
    pub latency: &'a Histogram,
    pub meshing: &'a Histogram,
    pub topping: &'a Histogram,
    pub lighting: &'a Histogram,
    pub coning: &'a Histogram,
}

impl Default for Pool {
    fn default() -> Self {
        Self::new()
    }
}

impl Pool {
    pub fn new() -> Self {
        Self {
            jobs: Mutex::new(JobQueues::new()),
            wake: Condvar::new(),
            done: Mutex::new(Fifo::new(0)),
            shade_done: Mutex::new(Fifo::new(0)),
            in_flight: AtomicU32::new(0),
            out: AtomicUsize::new(0),
            shade_out: AtomicUsize::new(0),
            refused: AtomicU64::new(0),
            most_out: AtomicUsize::new(0),
            stop: AtomicBool::new(false),
            session: AtomicPtr::new(std::ptr::null_mut()),
            plants: RwLock::new(None),
            counters: Counters::default(),
            timing_gate: RwLock::new(()),
            service: Histogram::default(),
            latency: Histogram::default(),
            meshing: Histogram::default(),
            topping: Histogram::default(),
            lighting: Histogram::default(),
            coning: Histogram::default(),
        }
    }

    /// Makes `session` the one the workers serve.
    pub fn attach(&self, session: &Session) {
        self.session.store(std::ptr::from_ref(session).cast_mut(), Release);
    }

    /// Attaches the rules of the map's trees and rocks, whose block light mesh jobs find; dropped on [`Self::detach`].
    pub fn attach_plants(&self, rules: Arc<PlantRules>) {
        *self.plants.write().expect("a panic aborts, so the lock is never poisoned") = Some(rules);
    }

    pub fn detach(&self) {
        self.session.store(std::ptr::null_mut(), Release);
        *self.plants.write().expect("a panic aborts, so the lock is never poisoned") = None;
    }

    fn plants(&self) -> Option<Arc<PlantRules>> {
        self.plants.read().expect("a panic aborts, so the lock is never poisoned").clone()
    }

    /// True once every requested job has finished and so no worker holds the session.
    pub fn is_quiet(&self) -> bool {
        self.in_flight.load(Acquire) == 0
    }

    /// API thread: true while an ordinary task submitted has not been taken back by `next_done`.
    /// Shade tasks are counted apart (`has_shade_out`) so a breathing actor in a beam never holds
    /// `is_at_rest`.
    pub fn has_tasks_out(&self) -> bool {
        self.out.load(Relaxed) > 0
    }

    /// API thread: true while a shade task submitted has not been taken back by `next_shade_done`.
    pub fn has_shade_out(&self) -> bool {
        self.shade_out.load(Relaxed) > 0
    }

    /// API thread: queues an ordinary task of the attached session, a beam's box ahead of the rest
    /// (`JobQueues`); false when `MAX_QUEUED_TASKS` are out.
    pub fn submit(&self, task: Task) -> bool {
        assert!(!matches!(task, Task::Shade(_)), "use submit_shade for Task::Shade");
        if self.out.load(Relaxed) == MAX_QUEUED_TASKS {
            self.refused.store(self.refused.load(Relaxed) + 1, Relaxed);
            return false;
        }
        let mut jobs = self.jobs.lock().expect("a panic aborts, so the lock is never poisoned");
        let word = task.encode();
        let queued = if matches!(task, Task::Cone(_)) { jobs.boxes.push(word) } else { jobs.ordinary.push(word) };
        assert!(queued, "the queued are some of the tasks out, so the queue has room");
        // Counted under the lock, before any worker can take the job.
        self.in_flight.fetch_add(1, Relaxed);
        drop(jobs);
        let out = self.out.fetch_add(1, Relaxed) + 1;
        if out > self.most_out.load(Relaxed) {
            self.most_out.store(out, Relaxed);
        }
        self.wake.notify_one();
        true
    }

    /// The ordinary tasks queued that no worker has begun, a beam's boxes left out.
    pub(crate) fn waiting(&self) -> usize {
        self.jobs.lock().expect("a panic aborts, so the lock is never poisoned").ordinary.len()
    }

    /// API thread: queues a flashlight-shading task for light slot `light` ahead of ordinary work;
    /// false when `MAX_QUEUED_SHADES` are out.
    pub(crate) fn submit_shade(&self, light: u32) -> bool {
        if self.shade_out.load(Relaxed) == MAX_QUEUED_SHADES {
            return false;
        }
        let task = Task::Shade(light);
        let mut jobs = self.jobs.lock().expect("a panic aborts, so the lock is never poisoned");
        assert!(jobs.shade.push(task.encode()), "shade_out bounds the shade queue");
        self.in_flight.fetch_add(1, Relaxed);
        drop(jobs);
        self.shade_out.fetch_add(1, Relaxed);
        self.wake.notify_one();
        true
    }

    /// API thread: the next finished ordinary task, if any. Never waits for a worker, only for the
    /// moment a worker holds the lock to queue one.
    pub fn next_done(&self) -> Option<Task> {
        let task = self.done.lock().expect("a panic aborts, so the lock is never poisoned").pop()?;
        self.out.fetch_sub(1, Relaxed);
        Some(Task::decode(task))
    }

    /// API thread: the next finished shade task's light slot, if any.
    pub fn next_shade_done(&self) -> Option<u32> {
        let word = self.shade_done.lock().expect("a panic aborts, so the lock is never poisoned").pop()?;
        self.shade_out.fetch_sub(1, Relaxed);
        let Task::Shade(light) = Task::decode(word) else { unreachable!("shade_done holds only Task::Shade") };
        Some(light)
    }

    /// The next queued task, still counted as out, for `by_hand` to run.
    #[cfg(test)]
    pub(crate) fn take_for_test(&self) -> Option<Task> {
        Some(Task::decode(self.jobs.lock().expect("a panic aborts, so the lock is never poisoned").pop()?))
    }

    #[cfg(test)]
    pub(crate) fn pop_work_for_test(&self) -> Option<Task> {
        let task = Task::decode(self.jobs.lock().expect("a panic aborts, so the lock is never poisoned").pop()?);
        self.in_flight.fetch_sub(1, Relaxed);
        if matches!(task, Task::Shade(_)) {
            self.shade_out.fetch_sub(1, Relaxed);
        } else {
            self.out.fetch_sub(1, Relaxed);
        }
        Some(task)
    }

    /// Says of a task taken with `take_for_test`, which the test has finished itself, that it is done.
    #[cfg(test)]
    pub(crate) fn finish_for_test(&self, task: Task) {
        assert!(self.done.lock().expect("a panic aborts, so the lock is never poisoned").push(task.encode()));
        self.in_flight.fetch_sub(1, Relaxed);
    }

    /// API thread: ends the workers once the queue has drained.
    pub fn stop(&self) {
        let jobs = self.jobs.lock().expect("a panic aborts, so the lock is never poisoned");
        self.stop.store(true, Relaxed);
        drop(jobs);
        self.wake.notify_all();
    }

    pub fn stats(&self) -> MorkWorkerStats {
        let counters = &self.counters;
        MorkWorkerStats {
            generated: counters.generated.load(Relaxed),
            installed: counters.installed.load(Relaxed),
            edited: counters.edited.load(Relaxed),
            overlaid: counters.overlaid.load(Relaxed),
            mismatched: counters.mismatched.load(Relaxed),
            failed: counters.failed.load(Relaxed),
            cancelled: counters.cancelled.load(Relaxed),
            meshed: counters.meshed.load(Relaxed),
            out_of_pages: counters.out_of_pages.load(Relaxed),
            slants_shut: counters.slants_shut.load(Relaxed),
            columns: counters.columns.load(Relaxed),
            lit: counters.lit.load(Relaxed),
            refused: self.refused.load(Relaxed),
            most_out: self.most_out.load(Relaxed) as u64,
        }
    }

    /// The worker threads' CPU on each job, and each job's wall time from its request to its
    /// completion, read at one instant so no finishing job is split between them.
    pub fn timings(&self) -> (Distribution, Distribution) {
        let _snapshot = self.timing_gate.write().expect("a panic aborts, so the lock is never poisoned");
        (self.service.snapshot(), self.latency.snapshot())
    }

    /// The histograms the workers count their jobs into, to read in place: summed up, or their
    /// running totals.
    pub fn jobs(&self) -> JobHistograms<'_> {
        JobHistograms {
            service: &self.service,
            latency: &self.latency,
            meshing: &self.meshing,
            topping: &self.topping,
            lighting: &self.lighting,
            coning: &self.coning,
        }
    }

    /// Forgets how long jobs have run so far, under the exclusive gate so no job is half-cleared
    /// between histograms (`Histogram::clear`). A live core clears its timings through
    /// `Timings::clear`, which takes the frames' running totals again with them.
    pub fn clear_timings(&self) {
        let _clear = self.timing_gate.write().expect("a panic aborts, so the lock is never poisoned");
        for histogram in [&self.service, &self.latency, &self.meshing, &self.topping, &self.lighting, &self.coning] {
            histogram.clear();
        }
    }

    /// Records one finished job's timings: its thread CPU into `service` and its kind's histogram
    /// when the system told it, and its wall latency into `latency`, under the shared gate so a
    /// concurrent `timings` snapshot or `clear_timings` sees either every histogram updated for the
    /// job or none.
    fn record_job_timings(&self, work: Option<Work>, took: Option<Duration>, latency: Duration) {
        let _recording = self.timing_gate.read().expect("a panic aborts, so the lock is never poisoned");
        if let Some(took) = took {
            self.service.record(took);
            match work {
                Some(Work::Mesh) => self.meshing.record(took),
                Some(Work::Column) => self.topping.record(took),
                Some(Work::Light | Work::Shade) => self.lighting.record(took),
                Some(Work::Cone) => self.coning.record(took),
                Some(Work::Chunk(_) | Work::Square) | None => {}
            }
        }
        self.latency.record(latency);
    }

    fn next_work(&self) -> Option<Task> {
        let mut jobs = self.jobs.lock().expect("a panic aborts, so the lock is never poisoned");
        loop {
            if let Some(task) = jobs.pop() {
                return Some(Task::decode(task));
            }
            if self.stop.load(Relaxed) {
                return None;
            }
            jobs = self.wake.wait(jobs).expect("a panic aborts, so the lock is never poisoned");
        }
    }
}

/// What a worker keeps between jobs, laid in the process block before it starts, so that neither
/// its start nor a job allocates.
struct Scratch<'a> {
    generator: Generator<Arena<'a>>,
    blocks: &'a mut Blocks,
    volume: LightVolume<Arena<'a>>,
    actor_box: ActorBox<Arena<'a>>,
    mesher: Mesher<Arena<'a>>,
    slopes: Slopes<Arena<'a>>,
    finisher: Finisher<Arena<'a>>,
    quads: List<Quad, Arena<'a>>,
    trim: List<Quad, Arena<'a>>,
    /// The faces that a chunk's trim stands in the place of.
    bared: Bared,
    pages: &'a mut [u32],
}

impl<'a> Scratch<'a> {
    fn made_in(arena: &Arena<'a>) -> Result<Self, Full> {
        let blocks = arena.slice(VOLUME, Voxel::default())?;
        Ok(Self {
            generator: Generator::made_in(arena)?,
            blocks: blocks.try_into().expect("a chunk's voxels"),
            volume: LightVolume::made_in(arena)?,
            actor_box: ActorBox::made_in(arena)?,
            mesher: Mesher::made_in(arena)?,
            slopes: Slopes::made_in(arena)?,
            finisher: Finisher::made_in(arena)?,
            quads: List::made_in(arena, MAX_QUADS, Quad::default())?,
            trim: List::made_in(arena, MAX_TRIM, Quad::default())?,
            bared: Bared::default(),
            pages: arena.slice(MAX_PAGES_PER_MESH, 0)?,
        })
    }
}

/// The bytes of a block one worker's scratch takes, at the block alignment.
pub fn scratch_bytes() -> usize {
    Arena::measure(|arena| Scratch::made_in(arena).map(drop)).expect("the heap makes any buffer")
}

/// What a task came to, for the counters.
#[derive(Clone, Copy)]
enum Work {
    Chunk(JobKind),
    Mesh,
    Column,
    Light,
    /// A beam's opacity box: counted with the light slots and timed apart in `coning`.
    Cone,
    /// Limb-by-limb flashlight shading of actors for one beam: light work, timed with the light slots'.
    Shade,
    /// The making of a map square, which no histogram or counter of the jobs takes in.
    Square,
}

/// A worker thread's whole life.
fn work(pool: &Pool, inbox: &Inbox, mut scratch: Scratch<'_>) {
    while let Some(task) = pool.next_work() {
        serve(pool, inbox, &mut scratch, task);
    }
}

/// Runs `task`, taken from the queue, and hands it back as done.
#[allow(unsafe_code)]
fn serve(pool: &Pool, inbox: &Inbox, scratch: &mut Scratch<'_>, task: Task) {
    // SAFETY: a job exists only while `in_flight` counts it, and the client gets the session
    // block back only after that count reaches zero, so the pointer is live.
    let session = unsafe { &*pool.session.load(Acquire) };
    let started = thread_cpu::used();
    // SAFETY: this worker holds the task's job, and the side lives only for it.
    let side = unsafe { session.worker_side(task) };
    let (work, outcome) = if side.is_cancelled() {
        (None, Outcome::Cancelled)
    } else {
        match task {
            Task::Chunk(slot) => {
                let kind = session.job(slot).kind;
                (Some(Work::Chunk(kind)), build_chunk(&side, session, slot, inbox, scratch))
            }
            Task::Mesh(mesh) => (Some(Work::Mesh), mesh_chunk(pool, &side, session, mesh, scratch)),
            Task::Column(column) => (Some(Work::Column), find_tops(&side, session, column, scratch)),
            Task::Light(light) => (Some(Work::Light), light_actor(&side, session, light, scratch)),
            Task::Cone(cone) => (Some(Work::Cone), build_beam_box(pool, &side, session, cone)),
            Task::Shade(light) => (Some(Work::Shade), shade_actors(&side, session, light)),
            Task::Square(_) => (Some(Work::Square), side.make_square()),
        }
    };
    // The job's own work on this thread's CPU; a job whose CPU the system will not tell is left
    // out of the job timings (`thread_cpu::since`), while its latency is counted all the same.
    let took = thread_cpu::since(started);
    let finished = clock::now_ns();
    let latency = Duration::from_nanos(finished.saturating_sub(session.requested_ns(task)));
    // A square's making is timed with no job's: it is rare and long, and the histograms are of the jobs.
    if !matches!(task, Task::Square(_)) {
        pool.record_job_timings(work, took, latency);
    }
    // Counted first, so a client that sees the completion also sees it in the stats.
    count(&pool.counters, work, outcome);
    side.finish(outcome);
    if matches!(task, Task::Shade(_)) {
        assert!(
            pool.shade_done.lock().expect("a panic aborts, so the lock is never poisoned").push(task.encode()),
            "shade_out bounds shade_done"
        );
    } else {
        assert!(
            pool.done.lock().expect("a panic aborts, so the lock is never poisoned").push(task.encode()),
            "the done are some of the tasks out, so the queue has room"
        );
    }
    // The last word about the session: after this the client may take the block back.
    pool.in_flight.fetch_sub(1, Release);
}

/// A worker's work on the test's own thread, a task at a time.
#[cfg(test)]
pub(crate) fn by_hand<R>(f: impl FnOnce(&mut dyn FnMut(&Pool, &Inbox, Task)) -> R) -> R {
    let mut block = crate::actors::arena::OwnedBlock::new(scratch_bytes());
    let mut scratch = Scratch::made_in(&block.arena()).expect("measured");
    f(&mut |pool, inbox, task| serve(pool, inbox, &mut scratch, task))
}

/// `f` of the square the job's chunk lies in, with what it is made from: the job was submitted with its square
/// there, so `None` is a fault of ours, which its job reports as `Failed`.
fn read_square<R>(session: &Session, sq: Square, f: impl FnOnce(SquareView<'_>, &SquareSource) -> R) -> Option<R> {
    let source = session.square_source()?;
    session.squares()?.read(square_slot(sq), sq, |built| f(built, &source))
}

fn build_chunk(side: &WorkerSide, session: &Session, slot: u32, inbox: &Inbox, scratch: &mut Scratch) -> Outcome {
    let job = session.job(slot);
    let faceted = session.worldgen().is_faceted();
    let mut generated_ground = None;
    match job.kind {
        JobKind::Generate => {
            if faceted {
                let Some(ground) = read_square(session, square_of(job.pos), |built, source| {
                    ground::generate_map_chunk(
                        session.worldgen(),
                        session.table(),
                        &source.map,
                        built,
                        source.seed,
                        job.pos,
                        scratch.blocks,
                    )
                }) else {
                    return Outcome::Failed;
                };
                generated_ground = Some(ground);
            } else {
                scratch.generator.generate_chunk(session.worldgen(), job.seed, job.pos, scratch.blocks);
            }
        }
        JobKind::Install => {
            let parcel = Parcel { buffer: job.source, len: job.input_len };
            // SAFETY: the API thread handed the parcel over with this job and frees it only after
            // the completion is delivered.
            let bytes = unsafe { inbox.read(parcel) };
            if codec::decode(bytes, session.kinds(), scratch.blocks).is_err() {
                return Outcome::Failed;
            }
        }
        JobKind::Edit => {
            // SAFETY: the API thread keeps the source slot as it is until this job's completion.
            chunk::load(unsafe { side.payload(job.source) }, scratch.blocks);
            // SAFETY: as above; the record is this job's until its completion.
            let record = unsafe { side.edit_input(job.record) };
            for edit in &record.voxels[..record.len as usize] {
                let Some(block) = scratch.blocks.get_mut(usize::from(edit.index)) else {
                    return Outcome::Failed;
                };
                *block = edit.voxel;
            }
        }
        JobKind::Overlay => {
            // SAFETY: the API thread keeps the source slot and overlay record untouched until completion.
            chunk::load(unsafe { side.payload(job.source) }, scratch.blocks);
            // SAFETY: as above; `slot` owns its 1-to-1 overlay record.
            let overlay = unsafe { side.overlay_input(slot) };
            for voxel in &overlay.voxels[..overlay.len as usize] {
                let Some(block) = scratch.blocks.get_mut(usize::from(voxel.index)) else {
                    return Outcome::Failed;
                };
                *block = voxel.voxel;
            }
        }
    }
    // What the palette does not name or the ground cannot hold would mean nothing to the client.
    if !all_legal(scratch.blocks, session.table(), faceted) {
        return Outcome::Failed;
    }
    if faceted {
        let Some(chunk_ground) = build_faceted_ground(side, session, slot, &job, generated_ground, scratch.blocks)
        else {
            return Outcome::Failed;
        };
        // SAFETY: the slot is Writing and this worker's alone.
        unsafe { side.write_ground(slot, chunk_ground) };
    }
    // SAFETY: the slot is Writing and this worker's alone.
    chunk::store(scratch.blocks, unsafe { side.payload_mut(slot) });
    if job.kind == JobKind::Overlay {
        return Outcome::Built;
    }
    let hash = chunk_hash(scratch.blocks.iter().copied());
    // A section of edits says its chunk's hash folded; an answer says it whole.
    let found = if job.kind == JobKind::Edit { u64::from(fold_check(hash)) } else { hash };
    if found == job.expected_hash { Outcome::Ready { hash } } else { Outcome::Mismatch { hash } }
}

/// Builds the `ChunkGround` for `slot` on a faceted session: `Generate` uses the already-computed
/// ground, `Install` computes nodes from the map square and decodes marks via `voxel_mark`, and
/// `Edit` / `Overlay` copy the source slot's nodes (even when `job.seed == 0`) and patch marks.
fn build_faceted_ground(
    side: &WorkerSide,
    session: &Session,
    slot: u32,
    job: &crate::session::Job,
    generated: Option<crate::movement::facets::ChunkGround>,
    blocks: &Blocks,
) -> Option<crate::movement::facets::ChunkGround> {
    let table = session.table();
    match job.kind {
        JobKind::Generate => generated,
        JobKind::Install => {
            let nodes = read_square(session, square_of(job.pos), |built, source| {
                ground::chunk_nodes(&source.map, built, source.seed, job.pos)
            })?;
            Some(ground::chunk_ground_from(nodes, blocks, table))
        }
        JobKind::Edit => {
            // SAFETY: the API thread keeps the source slot and edit record untouched until completion.
            let mut cg = unsafe { side.ground(job.source) }.clone();
            // SAFETY: as above.
            let record = unsafe { side.edit_input(job.record) };
            for edit in &record.voxels[..record.len as usize] {
                let (x, y, z) = local_xyz(usize::from(edit.index));
                cg.set_mark([x, y, z], ground::voxel_mark(edit.voxel, table));
            }
            Some(cg)
        }
        JobKind::Overlay => {
            // SAFETY: the API thread keeps the source slot and overlay record untouched until completion.
            let mut cg = unsafe { side.ground(job.source) }.clone();
            // SAFETY: as above.
            let overlay = unsafe { side.overlay_input(slot) };
            for voxel in &overlay.voxels[..overlay.len as usize] {
                let (x, y, z) = local_xyz(usize::from(voxel.index));
                cg.set_mark([x, y, z], ground::voxel_mark(voxel.voxel, table));
            }
            Some(cg)
        }
    }
}

fn mesh_chunk(pool: &Pool, side: &WorkerSide, session: &Session, mesh: u32, scratch: &mut Scratch) -> Outcome {
    let job = session.mesh_job(mesh);
    let table = session.table();
    // SAFETY: the API thread keeps the job's column records and chunk slots as they are until
    // its completion.
    let tops = job.columns.map(|column| unsafe { side.tops(column) });
    scratch.volume.begin(job.pos, tops);
    // Over the job's own sources, not the slots of its `JobGround`: that form made a whole job about a fifth
    // slower, and `mesh_job`'s benches, which find their chunks in a way of their own, do not show it. What `lay_slot`
    // itself costs they do, `mesh_job::street` in full.
    for (n, source) in job.sources.into_iter().enumerate().filter(|(_, source)| *source != NO_SLOT) {
        // SAFETY: as above.
        scratch.volume.lay_slot(n, unsafe { side.payload(source) }, table);
    }
    scratch.quads.clear();
    scratch.trim.clear();
    if session.worldgen().is_faceted() {
        if job.sources[neighbour(0, 0, 0)] != NO_SLOT {
            // SAFETY: as above.
            let Some(lit) = (unsafe { mesh_faceted_chunk(side, session, &job, scratch) }) else {
                return Outcome::Failed;
            };
            if !store_plant_glows(pool, side, session, mesh, scratch, lit) {
                return Outcome::Failed;
            }
        }
        return if side.store_mesh(mesh, job.pos, &scratch.quads, &scratch.trim, scratch.pages) {
            Outcome::Built
        } else {
            Outcome::Failed
        };
    }
    // SAFETY: as above.
    let ground = unsafe { side.mesh_ground(&job) };
    // Coarse meshes keep plain steps.
    let cap = if job.level == 0 { job.ramp_cap } else { 0 };
    scratch.slopes.derive(&scratch.volume, &ground, table, cap);
    // A chunk none of whose voxels shows a face shows none coarser either.
    if Mesher::has_faces(&scratch.volume, &scratch.slopes) {
        scratch.volume.flood(table);
        match job.level as usize {
            0 => scratch.mesher.mesh(&scratch.volume, &scratch.slopes, &mut scratch.quads),
            level => scratch.mesher.mesh_coarse(&scratch.volume, level, &mut scratch.quads),
        }
        scratch.finisher.finish(
            &scratch.volume,
            FinishGround::Slopes(&scratch.slopes),
            table,
            job.level as usize,
            &mut scratch.quads,
        );
    }
    if side.store_mesh(mesh, job.pos, &scratch.quads, &scratch.trim, scratch.pages) {
        Outcome::Built
    } else {
        Outcome::Failed
    }
}

/// Meshes the held chunk of `job`, whose neighbourhood `scratch.volume` holds, on faceted ground, and lays its
/// buildings' trim. Whether that flooded the light of `scratch.volume`; `None` where the chunk's square is not there
/// (`read_square`).
///
/// # Safety
/// `job` is `side`'s own, whose source slots the API thread leaves alone until it finishes.
unsafe fn mesh_faceted_chunk(
    side: &WorkerSide,
    session: &Session,
    job: &MeshJob,
    scratch: &mut Scratch,
) -> Option<bool> {
    const ADJ: [[i32; 3]; 6] = [[-1, 0, 0], [1, 0, 0], [0, -1, 0], [0, 1, 0], [0, 0, -1], [0, 0, 1]];
    let (table, wg) = (session.table(), session.worldgen());
    let (square, level) = (square_of(job.pos), job.level as usize);
    // SAFETY: from the caller.
    let ground = |source| unsafe { side.ground(source) };
    let centre_ground = ground(job.sources[neighbour(0, 0, 0)]);
    let has_faces = Mesher::has_faces_faceted(&scratch.volume, centre_ground);
    scratch.bared = Bared::default();
    let mut is_flooded = has_faces;
    if has_faces {
        scratch.volume.flood(table);
    }
    // From afar the trim goes first, as faces are joined only once it is known which of them a pane stands for.
    if level > 0 {
        is_flooded = read_square(session, square, |built, source| {
            lay_trim(built, source, job.pos, table, true, is_flooded, scratch)
        })?;
    }
    if has_faces {
        let adj =
            ADJ.map(|[dx, dy, dz]| Some(job.sources[neighbour(dx, dy, dz)]).filter(|&s| s != NO_SLOT).map(ground));
        let meshed = read_square(session, square, |built, source| {
            let Scratch { mesher, volume, quads, bared, .. } = &mut *scratch;
            let sliver =
                |v, held: &HeldSides<'_>| ground::generated_sliver_block(wg, &source.map, built, source.seed, v, held);
            if level > 0 {
                mesher.mesh_faceted_afar(volume, centre_ground, adj, sliver, |quad| bared.hides(quad), quads);
            } else {
                mesher.mesh_faceted(volume, centre_ground, adj, sliver, 0, quads);
            }
        });
        meshed?;
        let ground = FinishGround::Faceted(centre_ground);
        scratch.finisher.finish(&scratch.volume, ground, table, level, &mut scratch.quads);
    }
    if level == 0 {
        is_flooded = read_square(session, square, |built, source| {
            lay_trim(built, source, job.pos, table, false, is_flooded, scratch)
        })?;
        let Scratch { quads, bared, .. } = scratch;
        if bared.any() {
            quads.retain(|&quad| !bared.hides(quad));
        }
    }
    Some(is_flooded)
}

/// Lays the trim that the buildings near the chunk at `pos` draw in it, near by or `afar`, and tells `Scratch::bared` the faces
/// that panes stand in the place of; its light is flooded only if there is any, where that `is_flooded` not yet.
/// Whether it now is.
fn lay_trim(
    built: SquareView<'_>,
    source: &SquareSource,
    pos: ChunkPos,
    table: &MorkBlockTable,
    afar: bool,
    mut is_flooded: bool,
    scratch: &mut Scratch,
) -> bool {
    if source.trim.is_empty() {
        return is_flooded;
    }
    for near in built.buildings.iter().filter_map(|building| source.trim.near(&building.placed, pos)) {
        if !std::mem::replace(&mut is_flooded, true) {
            scratch.volume.flood(table);
        }
        let put = |triangle| scratch.trim.push(triangle);
        if afar {
            near.draw_afar(&source.map.buildings, &scratch.volume, table, &mut scratch.bared, put);
        } else {
            near.draw(&source.map.buildings, &scratch.volume, table, &mut scratch.bared, put);
        }
    }
    is_flooded
}

/// Finds the block light over the plants that reach into the chunk the mesh job is of, `lit` or not yet. False where
/// a square its columns lie in is not there, which the job was submitted with.
fn store_plant_glows(
    pool: &Pool,
    side: &WorkerSide,
    session: &Session,
    mesh: u32,
    scratch: &mut Scratch,
    lit: bool,
) -> bool {
    let table = session.table();
    let volume = &mut scratch.volume;
    if !lit && !may_glow(volume, table) {
        return true;
    }
    let Some(rules) = pool.plants() else { return true };
    if !lit {
        volume.flood(table);
    }
    let glows = chunk_glows(volume, table, &rules, |column| {
        read_square(session, square_of(column.key()), |built, source| {
            ColumnPlants::of(&source.map, &rules, built, source.seed, column, 0)
        })
    });
    if let Some(glows) = &glows {
        side.store_glows(mesh, glows);
    }
    glows.is_some()
}

fn light_actor(side: &WorkerSide, session: &Session, light: u32, scratch: &mut Scratch) -> Outcome {
    let job = session.light_job(light);
    let table = session.table();
    // SAFETY: the API thread keeps the job's column records and chunk slots as they are until its
    // completion.
    let tops = job.columns.map(|column| if column == NO_SLOT { &OPEN_TOPS } else { unsafe { side.tops(column) } });
    scratch.actor_box.begin(job.body, tops);
    for (n, source) in job.sources.into_iter().enumerate().filter(|(_, source)| *source != NO_SLOT) {
        // SAFETY: as above.
        let bytes = unsafe { side.payload(source) };
        scratch.actor_box.lay(n, |index| chunk::voxel(bytes, index).block(), table);
    }
    side.set_actor_light(light, scratch.actor_box.actor_light(table, job.body));
    if job.level > 0 {
        // SAFETY: the slot is Writing and this worker's alone, and the API thread reads this buffer
        // only once the job is delivered.
        scratch.actor_box.carried(job.eye, job.level, unsafe { side.light_buffer_mut(light, job.buffer) });
    }
    Outcome::Built
}

fn build_beam_box(pool: &Pool, side: &WorkerSide, session: &Session, cone: u32) -> Outcome {
    let job = session.cone_job(cone);
    let table = session.table();
    let faceted = session.worldgen().is_faceted();
    // SAFETY: the record is Writing and this worker's alone, its job names the buffer, which the
    // API thread reads only once the job is delivered.
    let words = unsafe { side.beam_buffer_mut(job.light, job.buffer) };
    // SAFETY: the API thread keeps the job's column records and chunk slots as they are until its
    // completion.
    let tops = job.columns.map(|column| if column == NO_SLOT { &OPEN_TOPS } else { unsafe { side.tops(column) } });
    let chunks = job.sources.map(|source| {
        (source != NO_SLOT).then(|| {
            // SAFETY: as above; the API thread keeps the job's source slots untouched until completion.
            unsafe { BeamChunk { bytes: side.payload(source), ground: faceted.then(|| side.ground(source)) } }
        })
    });
    let lost = OpacityBoxWriter::build(words, job.centre, tops, &chunks, faceted, table);
    pool.counters.slants_shut.fetch_add(u64::from(lost), Relaxed);
    Outcome::Built
}

fn shade_actors(side: &WorkerSide, session: &Session, light: u32) -> Outcome {
    let job = session.shade_job(light);
    // SAFETY: the API thread pinned `(light, job.box_buffer)` and `job.snapshot` for this job's
    // life, and owns `(light, job.output)` solely until it finishes.
    let (words, snapshot, (gens_out, words_out)) = unsafe {
        (
            side.beam_buffer(light, job.box_buffer),
            side.shade_pose_snapshot(job.snapshot),
            side.shade_output_mut(light, job.output),
        )
    };
    let box_ = OpacityBox { words, centre: job.centre };
    shade_beam_snapshot(&box_, &job.beam, &snapshot, gens_out, words_out);
    Outcome::Built
}

fn find_tops(side: &WorkerSide, session: &Session, column: u32, scratch: &mut Scratch) -> Outcome {
    let job = session.column_job(column);
    // SAFETY: the record is Writing and this worker's alone, and its job's heights were written
    // when it was requested.
    let (held, heights) = unsafe { (side.tops_mut(column), side.column_input(column)) };
    let found = match job.mode {
        ColumnMode::Edit => *held,
        ColumnMode::Fresh | ColumnMode::Reseed => {
            let (worldgen, table) = (session.worldgen(), session.table());
            if worldgen.is_faceted() {
                let mut tops = [NO_TOP; AREA];
                let edge = i32::try_from(EDGE).expect("chunk edge");
                let (base_x, base_z) = (job.x * edge, job.z * edge);
                let found = read_square(session, square_of_voxel(base_x, base_z), |built, source| {
                    for z in 0..EDGE {
                        for x in 0..EDGE {
                            tops[column_index(x, z)] = ground::map_column_top(
                                worldgen,
                                &source.map,
                                built,
                                source.seed,
                                base_x + i32::try_from(x).expect("local x"),
                                base_z + i32::try_from(z).expect("local z"),
                                |id| table.opaque(id),
                            );
                        }
                    }
                });
                if found.is_none() {
                    return Outcome::Failed;
                }
                tops
            } else {
                scratch.generator.column_tops(worldgen, job.seed, job.x, job.z, table, scratch.blocks)
            }
        }
    };
    side.set_changed(column, lay_heights(held, &found, heights, job.mode == ColumnMode::Fresh));
    Outcome::Built
}

/// Sets `held` to the heights where there are any and to the `found` tops where there are not,
/// and says which heights the tops moved among. A column with no tops held, a `fresh` one, has
/// none to compare: light may change at any height.
fn lay_heights(held: &mut ColumnTops, found: &ColumnTops, heights: &Heights, fresh: bool) -> TopsChanged {
    let mut changed = if fresh { TopsChanged::EVERYTHING } else { TopsChanged::NONE };
    for ((top, &found), &height) in held.iter_mut().zip(found).zip(heights) {
        let new = if height == SEEDED { found } else { height };
        if !fresh && *top != new {
            changed.moved(*top, new);
        }
        *top = new;
    }
    changed
}

fn count(counters: &Counters, work: Option<Work>, outcome: Outcome) {
    let counter = match (outcome, work) {
        (Outcome::Ready { .. } | Outcome::Built, Some(Work::Square)) => return,
        (Outcome::Cancelled, _) | (_, None) => &counters.cancelled,
        (Outcome::Ready { .. } | Outcome::Built, Some(Work::Chunk(JobKind::Generate))) => &counters.generated,
        (Outcome::Ready { .. } | Outcome::Built, Some(Work::Chunk(JobKind::Install))) => &counters.installed,
        (Outcome::Ready { .. } | Outcome::Built, Some(Work::Chunk(JobKind::Edit))) => &counters.edited,
        (Outcome::Ready { .. } | Outcome::Built, Some(Work::Chunk(JobKind::Overlay))) => &counters.overlaid,
        (Outcome::Ready { .. } | Outcome::Built, Some(Work::Mesh)) => &counters.meshed,
        (Outcome::Ready { .. } | Outcome::Built, Some(Work::Column)) => &counters.columns,
        (Outcome::Ready { .. } | Outcome::Built, Some(Work::Light | Work::Cone | Work::Shade)) => &counters.lit,
        (Outcome::Mismatch { .. }, _) => &counters.mismatched,
        (Outcome::Failed, Some(Work::Mesh)) => &counters.out_of_pages,
        (Outcome::Failed, _) => &counters.failed,
    };
    counter.fetch_add(1, Relaxed);
}

/// Starts the whole pool or leaves no thread holding the caller's block. Each worker's scratch is
/// laid in `scratch`, which holds `count` times `scratch_bytes`.
pub fn start(
    count: u32,
    pool: &'static Pool,
    inbox: &'static Inbox,
    scratch: &Arena<'static>,
) -> std::io::Result<Vec<JoinHandle<()>>> {
    start_with(count, pool, |index| {
        let scratch = Scratch::made_in(scratch).expect("the block holds every worker's scratch");
        try_spawn(index, pool, inbox, scratch)
    })
}

fn start_with(
    count: u32,
    pool: &Pool,
    mut spawn: impl FnMut(u32) -> std::io::Result<JoinHandle<()>>,
) -> std::io::Result<Vec<JoinHandle<()>>> {
    let mut workers = Vec::with_capacity(count as usize);
    for index in 0..count {
        match spawn(index) {
            Ok(worker) => workers.push(worker),
            Err(error) => {
                stop_and_join(pool, workers);
                return Err(error);
            }
        }
    }
    Ok(workers)
}

pub fn stop_and_join(pool: &Pool, workers: Vec<JoinHandle<()>>) {
    pool.stop();
    for worker in workers {
        // A worker that panicked has already aborted the process.
        let _ = worker.join();
    }
}

fn try_spawn(
    index: u32,
    pool: &'static Pool,
    inbox: &'static Inbox,
    scratch: Scratch<'static>,
) -> std::io::Result<JoinHandle<()>> {
    std::thread::Builder::new().name(format!("mork-worker-{index}")).spawn(move || work(pool, inbox, scratch))
}

/// Replica tests start a single worker once their jobs are queued.
#[cfg(test)]
pub(crate) fn spawn(index: u32, pool: &'static Pool, inbox: &'static Inbox) -> JoinHandle<()> {
    // Leaked, as a test's session and pool are.
    let block = Box::leak(Box::new(crate::actors::arena::OwnedBlock::new(scratch_bytes())));
    let scratch = Scratch::made_in(&block.arena()).expect("the block is measured");
    try_spawn(index, pool, inbox, scratch).expect("start the test worker")
}

const _: () = assert!(VOLUME <= u16::MAX as usize + 1, "an edit's voxel index fits a u16");

#[cfg(test)]
mod house_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actors::arena::OwnedBlock;
    use crate::session::tests_support::session_of;
    use crate::session::{ApiSide, NO_PAGE};
    use crate::session::{ColumnJob, ConeJob, Job, LightJob, MeshJob, MorkSessionSpec, OverlayVoxel};
    use crate::world::chunk::air;
    use crate::world::cone::{BEAM_BOX_CHUNKS, BEAM_BOX_COLUMNS, BEAM_BOX_WORDS, beam_box_chunk, beam_box_origin};
    use crate::world::coords::{AREA, EDGE, SHIFT, local_index};
    use crate::world::light::{
        ACTOR_BOX_CHUNKS, ACTOR_BOX_COLUMNS, Body, NEIGHBOUR_COLUMNS, NEIGHBOURS, NO_TOP, neighbour,
        neighbour_column_offset,
    };
    use crate::world::plants::PlantId;
    use crate::world::slope::Ramps;
    use crate::world::voxel::{RampMode, Voxel};
    use crate::world::{ChunkPos, ColumnPos, VoxelPos};
    use mork_test_support::thread_allocations;

    const SEED_TOP: i32 = 20;

    #[test]
    fn a_failed_start_joins_every_worker_already_waiting_for_jobs() {
        use std::sync::Arc;

        let pool = Arc::new(Pool::new());
        let result = start_with(3, &pool, |index| {
            if index == 2 {
                return Err(std::io::Error::other("no more threads"));
            }
            let pool = pool.clone();
            std::thread::Builder::new().spawn(move || assert_eq!(pool.next_work(), None))
        });
        assert_eq!(result.expect_err("third start failed").to_string(), "no more threads");
        assert_eq!(Arc::strong_count(&pool), 1, "no worker still holds the block");
    }

    #[test]
    fn a_full_queue_of_terrain_jobs_still_gets_on_under_steady_shade_work() {
        let pool = Pool::new();
        for slot in 0..MAX_QUEUED_TASKS {
            assert!(pool.submit(Task::Chunk(u32::try_from(slot).expect("a slot"))));
        }
        assert!(!pool.submit(Task::Chunk(0)), "ordinary queue is full");
        // Keep shade work waiting at every dequeue alongside the full ordinary queue: shade goes
        // first for LIGHT_SLOTS jobs in a row, then the very next job taken must be ordinary.
        let mut streak = 0_u32;
        let mut ordinary_next = 0_u32;
        let mut next_light = 0_u32;
        for step in 0..((LIGHT_SLOTS + 1) * 3) {
            if !pool.has_shade_out() {
                assert!(pool.submit_shade(next_light % LIGHT_SLOTS));
                next_light += 1;
            }
            let taken = pool.pop_work_for_test().expect("work waits");
            if streak == LIGHT_SLOTS {
                assert_eq!(
                    taken,
                    Task::Chunk(ordinary_next),
                    "step {step}: after {LIGHT_SLOTS} shade jobs in a row, the next job must be ordinary"
                );
                ordinary_next += 1;
                streak = 0;
            } else {
                assert!(
                    matches!(taken, Task::Shade(_)),
                    "step {step}: shade waits with streak {streak} < {LIGHT_SLOTS}, got {taken:?}"
                );
                streak += 1;
            }
        }
        assert_eq!(ordinary_next, 3);
        assert_eq!(streak, 0);
    }

    /// A beam's box passes the meshes queued before it, one of them going between two boxes, and gives way to
    /// shading like any ordinary task, no longer than `LIGHT_SLOTS` jobs in a row; it counts as one out.
    #[test]
    fn a_beams_box_is_taken_before_the_meshes_queued_before_it() {
        let pool = Pool::new();
        let meshes_then_boxes = || {
            assert!(pool.submit(Task::Mesh(0)) && pool.submit(Task::Mesh(1)));
            assert!(pool.submit(Task::Cone(1)) && pool.submit(Task::Cone(0)));
        };
        let take = || pool.pop_work_for_test().expect("work waits");
        meshes_then_boxes();
        assert_eq!([take(), take(), take(), take()], [Task::Cone(1), Task::Mesh(0), Task::Cone(0), Task::Mesh(1)]);
        assert!(!pool.has_tasks_out(), "the boxes were counted out and taken back");

        meshes_then_boxes();
        for light in 0..LIGHT_SLOTS {
            assert!(pool.submit_shade(light));
        }
        for light in 0..LIGHT_SLOTS {
            assert_eq!(take(), Task::Shade(light));
        }
        assert!(pool.submit_shade(0));
        assert_eq!([take(), take()], [Task::Cone(1), Task::Shade(0)], "shading lets the box through in its turn");

        while pool.submit(Task::Mesh(0)) {}
        assert!(!pool.submit(Task::Cone(1)), "the bound holds for a box too");
    }

    /// With eight beams on the move as many boxes as may be out are asked for again by each ordinary turn, and shading
    /// that never stops leaves one job in `LIGHT_SLOTS` + 1 to those.
    #[test]
    fn boxes_due_at_every_ordinary_turn_leave_every_other_one_to_the_queue() {
        let pool = Pool::new();
        for mesh in 0..3 {
            assert!(pool.submit(Task::Mesh(mesh)));
        }
        let mut out = [false; MAX_CONE_JOBS_OUT as usize];
        let mut ordinary = Vec::new();
        while ordinary.len() < 8 {
            while pool.submit_shade(0) {}
            for (cone, out) in (0..).zip(&mut out) {
                *out = *out || pool.submit(Task::Cone(cone));
            }
            match pool.pop_work_for_test().expect("work waits") {
                Task::Shade(_) => {}
                Task::Cone(cone) => {
                    out[cone as usize] = false;
                    ordinary.push("box");
                }
                _ => ordinary.push("mesh"),
            }
        }
        assert_eq!(ordinary, ["box", "mesh", "box", "mesh", "box", "mesh", "box", "box"]);
    }

    #[test]
    #[allow(clippy::cast_precision_loss)] // VOXELS_PER_METRE is 2
    fn a_shade_job_allocates_nothing_and_does_not_count_in_ordinary_tasks_out() {
        use crate::actors::position::MorkPosition;
        use crate::actors::table::MorkActorHandle;
        use crate::session::tests_support::session_of_with_shade;
        use crate::session::{ShadeJob, ShadeSizing};
        use crate::world::cone::{Beam, MorkBounds, ShadeActorPose};
        use crate::world::coords::VOXELS_PER_METRE;

        clock::start();
        let spec = MorkSessionSpec {
            squares: 0,
            square_buildings: 0,
            square_doors: 0,
            resident_chunks: 2,
            spare_slots: 1,
            actors: 0,
            remote_actors: 0,
            columns: 1,
            mesh_pages: 1,
            predicted_builds: 0,
            predicted_slots: 0,
        };
        let (mut api, block, memory) = session_of_with_shade(&spec, ShadeSizing { actors: 4, max_bones: 18 });
        let (pool, inbox) = (Pool::new(), Inbox::new());
        pool.attach(&api);

        let centre = VoxelPos::new(8, 8, 8);
        // SAFETY: test plays the cone worker writing beam buffer 0 before the shade worker starts.
        unsafe {
            let side = api.worker_side(Task::Cone(0));
            let words = side.beam_buffer_mut(0, 0);
            let writer = OpacityBoxWriter::begin(words, centre, [&crate::session::OPEN_TOPS; BEAM_BOX_COLUMNS]);
            assert_eq!(writer.finish(), 0, "no slant lost");
        }
        // SAFETY: no shade job is in flight yet.
        unsafe {
            let (header, actors, middles) = api.shade_pose_snapshot_mut(0);
            header.origin = MorkPosition::default();
            header.count = 1;
            let m = |v: [f32; 3]| v.map(|c| c / VOXELS_PER_METRE as f32);
            actors[0] = ShadeActorPose {
                handle: MorkActorHandle { slot: 2, generation: 7 },
                bones: 2,
                bounds: MorkBounds { low: m([7.0, 7.0, 16.0]), high: m([10.0, 10.0, 18.0]) },
            };
            middles[0] = m([8.5, 8.5, 17.0]);
            middles[1] = [f32::NAN; 3];
        }
        let job = ShadeJob {
            beam: Beam {
                frame: ChunkPos::new(0, 0, 0),
                eye: [8.5, 8.5, 8.5],
                look: [0.0, 0.0, 1.0],
                cos_half_angle: 0.7,
                range: 40.0,
                level: 15,
            },
            centre,
            box_buffer: 0,
            snapshot: 0,
            output: 0,
        };
        assert!(api.request_shade(0, &job, 0));
        assert!(pool.submit_shade(0));
        assert!(!pool.has_tasks_out(), "shade jobs stay out of has_tasks_out");
        assert!(pool.has_shade_out());
        assert!(!pool.is_quiet(), "in-flight shade jobs keep is_quiet false");
        pool.stop();

        let mut scratch_block = OwnedBlock::new(scratch_bytes());
        let scratch = Scratch::made_in(&scratch_block.arena()).expect("measured");
        let allocations = std::thread::scope(|scope| {
            scope
                .spawn(|| {
                    let before = thread_allocations();
                    work(&pool, &inbox, scratch);
                    thread_allocations() - before
                })
                .join()
                .expect("worker ends")
        });
        assert_eq!(allocations, 0, "shade job allocated");
        assert!(pool.is_quiet());
        assert_eq!(pool.next_done(), None, "shade completions go to shade_done");
        assert_eq!(pool.next_shade_done(), Some(0));
        assert!(!pool.has_shade_out());
        // SAFETY: worker finished and was drained.
        let (gens, words) = unsafe { api.shade_output(0, 0) };
        assert_eq!(gens[2], 7);
        assert_eq!(words[2], 0b01, "vertex-bearing bone lit, vertexless bone 0");
        // SAFETY: allocated by `session_of_with_shade`.
        unsafe { std::alloc::dealloc(block, memory) };
    }

    #[test]
    fn the_tasks_out_are_bounded_apart_from_the_slots_until_one_is_taken_back() {
        let pool = Pool::new();
        for slot in 0..MAX_QUEUED_TASKS {
            assert!(pool.submit(Task::Chunk(u32::try_from(slot).expect("a slot"))), "task {slot} of the bound");
        }
        assert!(!pool.submit(Task::Mesh(0)), "a task past the bound is refused, to be tried again");
        // A worker's part, done here: it takes a job and queues its completion.
        let job = pool.jobs.lock().expect("unpoisoned").pop().expect("a job");
        assert!(pool.done.lock().expect("unpoisoned").push(job));
        assert!(!pool.submit(Task::Mesh(0)), "a completion not yet taken back is still out");
        assert_eq!(pool.next_done(), Some(Task::Chunk(0)));
        assert!(pool.submit(Task::Mesh(0)), "taken back, it makes room for one more");
        assert!(!pool.submit(Task::Mesh(1)));
        let stats = pool.stats();
        assert_eq!(
            (stats.refused, stats.most_out),
            (3, MAX_QUEUED_TASKS as u64),
            "each refusal counted, and the bound met"
        );
        pool.clear_timings();
        assert_eq!(pool.stats().refused, 3, "a measured window's start keeps the join's pressure");
    }

    /// Queues a job of every kind a worker takes, over the chunk the ground's surface runs through
    /// and the columns around it. `overlaid` is the session's first overlay slot.
    fn queue_every_kind(api: &ApiSide, overlaid: u32, pool: &Pool, inbox: &Inbox) {
        let world = crate::content::tests_support::test_shared();
        let worldgen = world.worldgen();
        let submit = |requested: bool, task: Task| {
            assert!(requested && pool.submit(task), "{task:?}");
        };

        // The chunk the ground's surface runs through, so that its mesh has faces at every level.
        let pos = ChunkPos::new(0, crate::world::worldgen::surface_height(&worldgen, 1, 8, 8) >> SHIFT, 0);
        let mut ground = air();
        Generator::new().generate_chunk(&worldgen, 1, pos, &mut ground);
        let ground_hash = chunk_hash(ground.iter().copied());
        let mut encoded = Vec::new();
        codec::encode(&ground, &mut encoded);
        let parcel = inbox.put(&encoded).expect("a free buffer");
        let job = Job {
            kind: JobKind::Generate,
            pos,
            seed: 1,
            version: 0,
            expected_hash: ground_hash,
            source: 0,
            input_len: 0,
            record: 0,
        };
        submit(api.request_chunk(0, &job, 0), Task::Chunk(0));
        let install = Job { kind: JobKind::Install, source: parcel.buffer, input_len: parcel.len, ..job };
        submit(api.request_chunk(1, &install, 0), Task::Chunk(1));
        let mut edited = ground.clone();
        edited[0] = Voxel::default();
        let edited_check = u64::from(fold_check(chunk_hash(edited.iter().copied())));
        let edit = Job { kind: JobKind::Edit, expected_hash: edited_check, ..job };
        submit(api.request_edit(2, &edit, &[OverlayVoxel { index: 0, voxel: Voxel::default() }], 0), Task::Chunk(2));
        let overlay = Job { kind: JobKind::Overlay, ..edit };
        let voxels = [OverlayVoxel { index: 0, voxel: Voxel::default() }];
        submit(api.request_overlay(overlaid, &overlay, &voxels, 0), Task::Chunk(overlaid));
        for c in 0..NEIGHBOUR_COLUMNS {
            let [x, z] = neighbour_column_offset(c);
            let record = u32::try_from(c).expect("few");
            let job = ColumnJob { seed: 1, x, z, mode: ColumnMode::Fresh };
            submit(api.request_column(record, &job, &[SEEDED; AREA], 0), Task::Column(record));
        }
        let mut sources = [NO_SLOT; NEIGHBOURS];
        sources[neighbour(0, 0, 0)] = 0;
        let columns = std::array::from_fn(|c| u32::try_from(c).expect("few"));
        for level in 0..=2 {
            let job = MeshJob { pos, version: 0, level, sources, columns, ramp_cap: 5 };
            submit(api.request_mesh(level, &job, 0), Task::Mesh(level));
        }
        let feet = pos.voxel(0);
        let eye = VoxelPos::new(feet.x, feet.y + 3, feet.z);
        let light = LightJob {
            body: Body { low: feet, high: eye },
            eye,
            level: 8,
            buffer: 0,
            sources: [0; ACTOR_BOX_CHUNKS],
            columns: [NO_SLOT; ACTOR_BOX_COLUMNS],
        };
        submit(api.request_light(0, &light, 0), Task::Light(0));
        let cone = ConeJob {
            centre: eye,
            light: 0,
            buffer: 0,
            sources: [0; BEAM_BOX_CHUNKS],
            columns: [NO_SLOT; BEAM_BOX_COLUMNS],
        };
        submit(api.request_cone(0, &cone, 0), Task::Cone(0));
    }

    /// Each level's mesh has quads in pages, and the cone's box, under open sky, holds the voxels
    /// of its chunks: the jobs went through the paths that write them.
    #[allow(unsafe_code)]
    fn assert_outputs_written(api: &ApiSide) {
        for level in 0..=2 {
            let mesh = api.mesh(level);
            assert!(mesh.quads > 0 && mesh.first_page != NO_PAGE, "level {level}: {mesh:?}");
        }
        // SAFETY: the buffer is `BEAM_BOX_WORDS` long, and the worker that wrote it has ended.
        let cone = unsafe { std::slice::from_raw_parts(api.beam_buffer(0, 0), BEAM_BOX_WORDS) };
        assert!(cone.iter().any(|&word| word != 0), "the cone's box is empty");
    }

    /// One worker over every kind of job: neither laying its scratch nor any statement of its
    /// thread allocates (D-PSG42SGCEEZ762OS).
    #[allow(unsafe_code)]
    #[test]
    fn a_worker_allocates_nothing_over_a_job_of_every_kind() {
        clock::start();
        let spec = MorkSessionSpec {
            squares: 0,
            square_buildings: 0,
            square_doors: 0,
            resident_chunks: 4,
            spare_slots: 1,
            actors: 0,
            remote_actors: 0,
            columns: 9,
            mesh_pages: 1024,
            predicted_builds: 1,
            predicted_slots: 1,
        };
        let (api, block, memory) = session_of(&spec);
        let (pool, inbox) = (Pool::new(), Inbox::new());
        pool.attach(&api);
        queue_every_kind(&api, spec.regular_slots().expect("accepted"), &pool, &inbox);
        pool.stop();

        let mut scratch_block = OwnedBlock::new(scratch_bytes());
        let before = thread_allocations();
        let scratch = Scratch::made_in(&scratch_block.arena()).expect("the block is measured");
        let making = thread_allocations() - before;
        let allocations = std::thread::scope(|scope| {
            scope
                .spawn(|| {
                    let before = thread_allocations();
                    work(&pool, &inbox, scratch);
                    thread_allocations() - before
                })
                .join()
                .expect("the worker ends")
        });
        let stats = pool.stats();
        assert_eq!(
            (stats.generated, stats.installed, stats.edited, stats.overlaid, stats.columns, stats.meshed, stats.lit),
            (1, 1, 1, 1, 9, 3, 2),
            "every job did its work"
        );
        let jobs = pool.jobs();
        if jobs.service.summary().count > 0 {
            assert_eq!((jobs.lighting.summary().count, jobs.coning.summary().count), (1, 1));
        }
        assert_outputs_written(&api);
        assert_eq!((making, allocations), (0, 0), "the scratch or the worker allocated");
        // SAFETY: allocated by `session_of` with this layout, and the worker has ended.
        unsafe { std::alloc::dealloc(block, memory) };
    }

    fn seeded() -> ColumnTops {
        [SEED_TOP; AREA]
    }

    fn heights_with(set: &[(usize, i32)]) -> Heights {
        let mut heights = [SEEDED; AREA];
        for &(index, top) in set {
            heights[index] = top;
        }
        heights
    }

    /// Marked stone to y 8, raised by one block where `x` is below 10, as the middle of a mesh job
    /// with a slot of the same ground at y 8 beside it in +x, or none.
    #[allow(unsafe_code)]
    #[test]
    fn a_marked_edge_beside_an_absent_neighbour_stays_down() {
        let spec = MorkSessionSpec {
            squares: 0,
            square_buildings: 0,
            square_doors: 0,
            resident_chunks: 2,
            spare_slots: 1,
            actors: 0,
            remote_actors: 0,
            columns: 1,
            mesh_pages: 1,
            predicted_builds: 0,
            predicted_slots: 0,
        };
        let (api, block, memory) = session_of(&spec);
        let table = crate::content::tests_support::test_shared().table();
        let marked = Voxel::new(crate::content::tests_support::test_block("stone"), RampMode::On(5)).expect("a mode");
        for (slot, edge) in [(0_u32, 10_usize), (1, 0)] {
            let mut blocks: chunk::Blocks = [Voxel::default(); VOLUME];
            for x in 0..EDGE {
                for z in 0..EDGE {
                    for y in 0..=8 + usize::from(x < edge) {
                        blocks[local_index(x, y, z)] = marked;
                    }
                }
            }
            // SAFETY: the test plays the worker that owns the slot, before anything reads it.
            unsafe {
                let worker = api.worker_side(Task::Chunk(slot));
                chunk::store(&blocks, worker.payload_mut(slot));
            }
        }
        // SAFETY: the test plays the mesh job's worker.
        let worker = unsafe { api.worker_side(Task::Mesh(0)) };
        // The rises of the cells 10 to 12 at z 8, with the slot `beside` in +x.
        let rises = |beside: u32| {
            let mut sources = [NO_SLOT; NEIGHBOURS];
            sources[neighbour(0, 0, 0)] = 0;
            sources[neighbour(1, 0, 0)] = beside;
            let job = MeshJob {
                pos: ChunkPos::new(0, 0, 0),
                version: 0,
                level: 0,
                sources,
                columns: [0; NEIGHBOUR_COLUMNS],
                ramp_cap: 5,
            };
            // SAFETY: both slots are written, and nothing writes them again.
            let ground = unsafe { worker.mesh_ground(&job) };
            let ramps = Ramps::new(&ground, &table, job.ramp_cap);
            [10, 11, 12].map(|x| ramps.slope_by_corner(VoxelPos::new(x, 8, 8)).map(|slope| slope.rises))
        };
        assert_eq!(rises(1), [Some([64, 64, 51, 51]), Some([51, 51, 38, 38]), Some([38, 38, 26, 26])]);
        // The corners at x 12 are 4 cells from the first column that is not held, nearer than the run
        // of 5; those at x 11 are 5 from it, so the cell between x 10 and 11 is as it was.
        assert_eq!(rises(NO_SLOT), [Some([64, 64, 51, 51]), Some([51, 51, 0, 0]), None]);
        // SAFETY: allocated by `session_of` with this layout, and nothing reads the session after.
        unsafe { std::alloc::dealloc(block, memory) };
    }

    #[test]
    fn tops_that_did_not_move_report_nothing() {
        let mut held = seeded();
        let changed = lay_heights(&mut held, &seeded(), &[SEEDED; AREA], false);
        assert!(changed.is_none());
        assert_eq!(held, seeded());
    }

    #[test]
    fn the_range_spans_where_each_moved_top_was_and_came_to_be() {
        let mut held = seeded();
        // One top raised to 50, one lowered to -10, one set to what it already was.
        let heights = heights_with(&[(3, 50), (9, -10), (12, SEED_TOP)]);
        let changed = lay_heights(&mut held, &seeded(), &heights, false);
        assert_eq!(changed, TopsChanged { lowest: -10, highest: 50 });
        assert_eq!((held[3], held[9], held[12], held[0]), (50, -10, SEED_TOP, SEED_TOP));
    }

    #[test]
    fn a_height_taken_away_returns_the_top_to_the_seeds() {
        let mut held = seeded();
        held[4] = 60;
        let changed = lay_heights(&mut held, &seeded(), &[SEEDED; AREA], false);
        assert_eq!(changed, TopsChanged { lowest: SEED_TOP, highest: 60 });
        assert_eq!(held[4], SEED_TOP);
    }

    #[test]
    fn a_column_with_no_tops_held_changes_at_every_height() {
        let mut held = [NO_TOP; AREA];
        let changed = lay_heights(&mut held, &seeded(), &heights_with(&[(1, 7)]), true);
        assert_eq!(changed, TopsChanged::EVERYTHING);
        assert_eq!((held[1], held[0]), (7, SEED_TOP));
    }

    /// Stops scoped test workers on unwind too, so a failing assertion never hangs the scope
    /// (L-Q7Y2ZKIDZFEMTR64).
    struct Stop<'a>(&'a AtomicBool);

    impl Drop for Stop<'_> {
        fn drop(&mut self) {
            self.0.store(true, Relaxed);
        }
    }

    #[test]
    fn timings_never_split_a_job_between_service_and_latency() {
        let pool = Pool::new();
        let done = AtomicBool::new(false);
        std::thread::scope(|scope| {
            let _stop = Stop(&done);
            let (pool, done) = (&pool, &done);
            for worker in 0..2_u64 {
                scope.spawn(move || {
                    let mut job = worker;
                    while !done.load(Relaxed) {
                        pool.record_job_timings(
                            Some(Work::Mesh),
                            Some(Duration::from_micros(job % 97 + 1)),
                            Duration::from_micros(job % 131 + 1),
                        );
                        job += 1;
                    }
                });
            }
            while pool.jobs().latency.totals().count == 0 {
                std::hint::spin_loop();
            }
            let (first_service, first_latency) = pool.timings();
            assert_eq!(
                first_service.count(),
                first_latency.count(),
                "a job was split between service and latency while workers were recording"
            );
            for _ in 0..200 {
                let (service, latency) = pool.timings();
                assert_eq!(
                    service.count(),
                    latency.count(),
                    "a job was split between service and latency while workers were recording"
                );
            }
            while pool.jobs().latency.totals().count <= first_latency.count() {
                std::hint::spin_loop();
            }
            let (service, latency) = pool.timings();
            assert_eq!(
                service.count(),
                latency.count(),
                "a job was split between service and latency while workers were recording"
            );
            assert!(service.count() > first_service.count(), "the workers recorded jobs after the baseline snapshot");
        });
        let (service, latency) = pool.timings();
        assert!(service.count() > 0);
        assert_eq!(service.count(), latency.count());
    }

    #[test]
    fn clearing_timings_never_splits_a_job_between_service_and_latency() {
        let pool = Pool::new();
        let done = AtomicBool::new(false);
        std::thread::scope(|scope| {
            let _stop = Stop(&done);
            scope.spawn(|| {
                let mut job = 0_u64;
                while !done.load(Relaxed) {
                    pool.record_job_timings(
                        Some(Work::Mesh),
                        Some(Duration::from_micros(job % 97 + 1)),
                        Duration::from_micros(job % 131 + 1),
                    );
                    job += 1;
                }
            });
            while pool.jobs().latency.totals().count == 0 {
                std::hint::spin_loop();
            }
            for _ in 0..50 {
                pool.clear_timings();
                let (service, latency) = pool.timings();
                assert_eq!(service.count(), latency.count(), "a job was half-cleared between service and latency");
            }
        });
        let (service, latency) = pool.timings();
        assert_eq!(service.count(), latency.count());
    }

    #[test]
    fn an_unread_thread_cpu_leaves_service_short_of_latency() {
        let pool = Pool::new();
        pool.record_job_timings(Some(Work::Mesh), None, Duration::from_micros(50));
        let (service, latency) = pool.timings();
        assert_eq!(service.count(), 0);
        assert_eq!(pool.jobs().meshing.summary().count, 0);
        assert_eq!(latency.count(), 1);
    }

    #[test]
    fn cone_jobs_are_timed_apart_from_light_jobs() {
        let pool = Pool::new();
        pool.record_job_timings(Some(Work::Light), Some(Duration::from_micros(10)), Duration::from_micros(20));
        pool.record_job_timings(Some(Work::Shade), Some(Duration::from_micros(15)), Duration::from_micros(25));
        pool.record_job_timings(Some(Work::Cone), Some(Duration::from_micros(40)), Duration::from_micros(60));
        let jobs = pool.jobs();
        assert_eq!(jobs.service.summary().count, 3);
        assert_eq!(jobs.lighting.summary().count, 2);
        assert_eq!(jobs.coning.summary().count, 1);
        pool.clear_timings();
        assert_eq!(jobs.coning.summary().count, 0);
    }

    /// Installs slot 0 on a faceted session and stamps distinct sloped nodes into its `ChunkGround`
    /// so later `Edit` and seed-0 `Overlay` jobs can prove they preserve the source's nodes verbatim.
    #[allow(unsafe_code)]
    fn seed_faceted_slot(
        pool: &Pool,
        api: &ApiSide,
        inbox: &Inbox,
        pos: ChunkPos,
        stone: crate::world::block::MorkBlockId,
        ladder: crate::world::block::MorkBlockId,
        scratch: &mut Scratch<'_>,
    ) -> Box<crate::world::chunk::Blocks> {
        use crate::movement::facets::{ChunkGround, Mark, NODES};
        use crate::session::SlotState;

        let mut installed = air();
        installed[local_index(6, 6, 6)] = Voxel::new(stone, RampMode::Off).expect("fits");
        installed[local_index(6, 6, 7)] = Voxel::new(ladder, RampMode::Off).expect("fits");
        let mut encoded = Vec::new();
        codec::encode(&installed, &mut encoded);
        let parcel = inbox.put(&encoded).expect("parcel");
        let install_job = Job {
            kind: JobKind::Install,
            pos,
            seed: 7,
            version: 1,
            expected_hash: chunk_hash(installed.iter().copied()),
            source: parcel.buffer,
            input_len: parcel.len,
            record: 0,
        };
        assert!(api.ground(0).is_none(), "a free slot holds no ground");
        assert!(api.request_chunk(0, &install_job, 0) && pool.submit(Task::Chunk(0)));

        let task = pool.next_work().expect("install task");
        // SAFETY: `task` was popped from the pool, giving exclusive worker ownership of slot 0.
        let worker_side = unsafe { api.worker_side(task) };
        let out = build_chunk(&worker_side, api, 0, inbox, scratch);
        worker_side.finish(out);
        assert!(api.ground(0).is_none(), "built, its completion not delivered");
        api.delivered(task);
        assert_eq!(api.state(task), SlotState::Ready, "Install succeeded");
        assert_eq!(api.ground(0).expect("held").mark([6, 6, 6]), Some(Mark::Whole), "solid Off -> Whole");
        assert_eq!(api.ground(0).expect("held").mark([6, 6, 7]), Some(Mark::Nothing), "ladder Off -> Nothing");
        assert_eq!(api.ground(0).expect("held").mark([0, 0, 0]), None, "bare air -> unmarked");

        let mut sloped_nodes = [-128i16; NODES];
        sloped_nodes[0] = 200;
        sloped_nodes[1] = 150;
        let mut seeded_ground = ChunkGround::new(sloped_nodes);
        seeded_ground.set_mark([6, 6, 6], Some(Mark::Whole));
        seeded_ground.set_mark([6, 6, 7], Some(Mark::Nothing));
        // SAFETY: No other thread holds slot 0; the test runs single-threaded before spawning workers.
        let writer = unsafe { api.worker_side(Task::Chunk(0)) };
        // SAFETY: `writer` owns slot 0 exclusively for this write.
        unsafe { writer.write_ground(0, seeded_ground) };
        writer.finish(Outcome::Built);
        api.delivered(Task::Chunk(0));
        installed
    }

    /// Checks that fine mesh 0 emitted faceted triangles and separated ladders onto `PAGE_LADDERS`,
    /// and that coarse mesh 1 also produced quads.
    #[allow(unsafe_code)]
    fn assert_faceted_mesh_pages(api: &ApiSide) {
        use crate::session::{PAGE_LADDERS, page_count};

        let mesh0 = api.mesh(0);
        assert!(mesh0.quads > 0 && mesh0.first_page != NO_PAGE, "fine faceted mesh emitted quads");
        let (headers, stored) = api.page_regions();
        let mut saw_facet = false;
        let mut saw_ladder_page = false;
        for page in api.page_chain(mesh0.first_page) {
            // SAFETY: `page` is in the valid chain allocated inside the session's page headers.
            let header = unsafe { headers.add(page as usize).read() };
            let count = page_count(&header);
            if header[3].cast_unsigned() & PAGE_LADDERS != 0 {
                saw_ladder_page = true;
            } else {
                // SAFETY: `page * 64 .. page * 64 + count` is initialised within the page's quad slice.
                let quads = unsafe { std::slice::from_raw_parts(stored.add(page as usize * 64), count) };
                if quads.iter().any(|q| q.is_facet()) {
                    saw_facet = true;
                }
            }
        }
        assert!(saw_facet, "fine mesh emitted faceted natural ground triangles from slot's ChunkGround");
        assert!(saw_ladder_page, "ladder voxel separated onto PAGE_LADDERS");
        assert!(api.mesh(1).quads > 0, "coarse faceted mesh emitted quads");
    }

    /// On a faceted session, workers build `ChunkGround` on Generate/Install, preserve the source's
    /// nodes while updating marks via `voxel_mark` on Edit and seed-0 Overlay, mesh through
    /// `mesh_faceted` (separating ladders onto `PAGE_LADDERS`), and drop the squares on `detach`.
    #[allow(unsafe_code, clippy::too_many_lines)]
    #[test]
    fn faceted_worker_builds_and_updates_chunk_ground_across_edits_and_overlays() {
        use crate::movement::facets::Mark;
        use crate::session::{BLOCK_ALIGNMENT, footprint};
        use crate::world::block::AIR;
        use std::alloc::{Layout, alloc_zeroed, dealloc};
        use std::sync::Arc;

        clock::start();
        let spec = MorkSessionSpec {
            squares: 0,
            square_buildings: 0,
            square_doors: 0,
            resident_chunks: 4,
            spare_slots: 1,
            actors: 0,
            remote_actors: 0,
            columns: 9,
            mesh_pages: 512,
            predicted_builds: 4,
            predicted_slots: 1,
        };
        let world = crate::content::tests_support::base_shared();
        let (table, mut wg) = (world.table(), world.worldgen());
        wg.faceted = 1;
        let map = Arc::new(world.map().expect("base content has a map"));
        let spec = spec.with_squares_of(Some(&map));
        let size = footprint(&spec).expect("accepted");
        let memory = Layout::from_size_align(size, BLOCK_ALIGNMENT).expect("layout");
        // SAFETY: non-zero size, aligned, freed at end of test after worker stops.
        let block = unsafe { alloc_zeroed(memory) };
        // SAFETY: `block` has `size` bytes aligned to `BLOCK_ALIGNMENT` and lives past `api`.
        let session = unsafe { Session::init(block, size, &spec, &table, &wg) }.expect("fits");
        // SAFETY: `session` was just initialised and outlives `api`.
        let api = unsafe { ApiSide::new(session) };

        api.attach_squares(SquareSource { map: Arc::clone(&map), trim: Arc::default(), seed: 7 });
        for square in [[-1, -1], [-1, 0], [0, -1], [0, 0]] {
            api.make_square_here(square);
        }
        assert_eq!(Arc::strong_count(&map), 2);
        let (pool, inbox) = (Pool::new(), Inbox::new());
        pool.attach(&api);

        let pos = ChunkPos::new(0, 0, 0);
        let mut scratch_block = OwnedBlock::new(scratch_bytes());
        let mut scratch = Scratch::made_in(&scratch_block.arena()).expect("measured");
        let installed = seed_faceted_slot(&pool, &api, &inbox, pos, wg.slab, wg.ladder, &mut scratch);

        // 2. Edit slot 1 from slot 0: dig (2, 2, 2) -> (AIR, Off) and place (3, 3, 3) -> (slab, Off).
        let (dig_idx, place_idx) = (local_index(2, 2, 2), local_index(3, 3, 3));
        let mut edited = installed;
        edited[dig_idx] = Voxel::new(AIR, RampMode::Off).expect("fits");
        edited[place_idx] = Voxel::new(wg.slab, RampMode::Off).expect("fits");
        let edit_job = Job {
            kind: JobKind::Edit,
            pos,
            seed: 0,
            version: 2,
            expected_hash: u64::from(fold_check(chunk_hash(edited.iter().copied()))),
            source: 0,
            input_len: 0,
            record: 0,
        };
        let edits = [
            OverlayVoxel { index: u16::try_from(dig_idx).expect("fits"), voxel: edited[dig_idx] },
            OverlayVoxel { index: u16::try_from(place_idx).expect("fits"), voxel: edited[place_idx] },
        ];
        assert!(api.request_edit(1, &edit_job, &edits, 0) && pool.submit(Task::Chunk(1)));

        // 3. Overlay shown slot from slot 1 with seed == 0, clearing (3, 3, 3) back to (AIR, Off).
        let shown = spec.regular_slots().expect("regular");
        let overlay_job = Job { kind: JobKind::Overlay, source: 1, seed: 0, expected_hash: 0, ..edit_job };
        let overlay = [OverlayVoxel {
            index: u16::try_from(place_idx).expect("fits"),
            voxel: Voxel::new(AIR, RampMode::Off).expect("fits"),
        }];
        assert!(api.request_overlay(shown, &overlay_job, &overlay, 0) && pool.submit(Task::Chunk(shown)));

        // 4. Mesh slot 1 (fine level 0 + coarse level 1) with open columns.
        for c in 0..NEIGHBOUR_COLUMNS {
            let ([x, z], rec) = (neighbour_column_offset(c), u32::try_from(c).expect("fits"));
            let cjob = ColumnJob { seed: 7, x, z, mode: ColumnMode::Fresh };
            assert!(api.request_column(rec, &cjob, &[SEEDED; AREA], 0) && pool.submit(Task::Column(rec)));
        }
        let mut sources = [NO_SLOT; NEIGHBOURS];
        sources[neighbour(0, 0, 0)] = 1;
        let columns = std::array::from_fn(|c| u32::try_from(c).expect("fits"));
        for (slot, level) in [(0, 0), (1, 1)] {
            let job = MeshJob { pos, version: 2, level, sources, columns, ramp_cap: 0 };
            assert!(api.request_mesh(slot, &job, 0) && pool.submit(Task::Mesh(slot)));
        }
        pool.stop();

        let allocs = std::thread::scope(|scope| {
            scope
                .spawn(|| {
                    let before = thread_allocations();
                    work(&pool, &inbox, scratch);
                    thread_allocations() - before
                })
                .join()
                .expect("worker ends")
        });
        assert_eq!(allocs, 0, "warm faceted worker jobs allocate nothing");
        api.delivered(Task::Chunk(1));
        api.delivered(Task::Chunk(shown));
        assert_eq!(api.ground(1).expect("held").nodes()[0], 200, "Edit preserved source nodes");
        assert_eq!(api.ground(1).expect("held").mark([2, 2, 2]), Some(Mark::Nothing));
        assert_eq!(api.ground(1).expect("held").mark([3, 3, 3]), Some(Mark::Whole));
        assert_eq!(api.ground(1).expect("held").mark([6, 6, 7]), Some(Mark::Nothing));
        assert_eq!(api.ground(shown).expect("held").nodes()[0], 200, "seed-0 Overlay preserved source nodes");
        assert_eq!(api.ground(shown).expect("held").mark([3, 3, 3]), Some(Mark::Nothing));
        assert_faceted_mesh_pages(&api);
        assert!(api.release(Task::Chunk(1)) && api.ground(1).is_none(), "a released slot holds no ground");
        pool.detach();
        api.detach_squares();
        assert_eq!(Arc::strong_count(&map), 1, "the session let the map go");
        // SAFETY: All workers have stopped and `pool` has detached from `session`.
        unsafe { dealloc(block, memory) };
    }

    /// A tree of the map that stands well within its chunk, its chunk and its foot's voxel.
    fn a_tree_of(api: &ApiSide, rules: &PlantRules) -> (PlantId, ChunkPos, VoxelPos) {
        use crate::world::map::Q;

        let columns = (0..16).flat_map(|z| (0..16).map(move |x| ColumnPos::new(x, z)));
        let mut trees = columns.flat_map(|column| {
            let standing = read_square(api, square_of(column.key()), |built, source| {
                ColumnPlants::of(&source.map, rules, built, source.seed, column, 0)
            })
            .expect("made");
            standing.iter(column).collect::<Vec<_>>()
        });
        let middle = 5..12;
        trees
            .find_map(|(id, plant)| {
                let voxel = |q: i64| i32::try_from(q.div_euclid(Q)).expect("of the map");
                let foot = VoxelPos::new(voxel(plant.at[0]), voxel(plant.height) + 1, voxel(plant.at[1]));
                let pos = foot.chunk();
                let low = pos.voxel(0);
                let within = [foot.x - low.x, foot.y - low.y, foot.z - low.z].iter().all(|at| middle.contains(at));
                (rules.kind(plant.kind).tree && within).then_some((id, pos, foot))
            })
            .expect("a tree in the middle of a chunk")
    }

    /// Runs `task`, just asked for, on this thread as a worker would, to its end.
    #[allow(unsafe_code)]
    fn run_here(pool: &Pool, api: &ApiSide, inbox: &Inbox, scratch: &mut Scratch<'_>, task: Task) {
        use crate::session::SlotState;

        assert!(pool.submit(task));
        let task = pool.next_work().expect("the task");
        // SAFETY: popped from the pool, so the record is this thread's.
        let side = unsafe { api.worker_side(task) };
        let outcome = match task {
            Task::Chunk(slot) => build_chunk(&side, api, slot, inbox, scratch),
            Task::Column(column) => find_tops(&side, api, column, scratch),
            Task::Mesh(mesh) => mesh_chunk(pool, &side, api, mesh, scratch),
            _ => unreachable!("no test asks for another"),
        };
        side.finish(outcome);
        api.delivered(task);
        assert_eq!(api.state(task), SlotState::Ready, "{task:?}");
    }

    /// Installs `blocks` as the chunk at `to` in its slot, as received from a server of seed 7.
    fn install_here(
        pool: &Pool,
        api: &ApiSide,
        inbox: &Inbox,
        scratch: &mut Scratch<'_>,
        to: (u32, ChunkPos),
        blocks: &Blocks,
    ) {
        let mut encoded = Vec::new();
        codec::encode(blocks, &mut encoded);
        let parcel = inbox.put(&encoded).expect("a free buffer");
        let job = Job {
            kind: JobKind::Install,
            pos: to.1,
            seed: 7,
            version: 1,
            expected_hash: chunk_hash(blocks.iter().copied()),
            source: parcel.buffer,
            input_len: parcel.len,
            record: 0,
        };
        assert!(api.request_chunk(to.0, &job, 0));
        run_here(pool, api, inbox, scratch, Task::Chunk(to.0));
        inbox.free(parcel.buffer);
    }

    /// The mesh jobs of the two chunks a tree stands in, the upper one with no faces to mesh, say how a lamp lights it,
    /// and nothing of it once the lamp is gone, though the same mesh slots said it before.
    #[allow(unsafe_code)]
    #[test]
    fn a_mesh_job_finds_the_light_of_a_lamp_over_a_tree() {
        use crate::session::{BLOCK_ALIGNMENT, footprint};
        use crate::world::plants::glow::{CHUNK_GLOWS, GLOWS, Glow, glow_index};
        use std::alloc::{Layout, alloc_zeroed, dealloc};

        clock::start();
        let spec = MorkSessionSpec {
            squares: 0,
            square_buildings: 0,
            square_doors: 0,
            resident_chunks: 4,
            spare_slots: 1,
            actors: 0,
            remote_actors: 0,
            columns: 9,
            mesh_pages: 512,
            predicted_builds: 4,
            predicted_slots: 1,
        };
        let world = crate::content::SharedContent::load(&mork_test_support::content::compiled("new-ground"))
            .expect("the new ground's content loads");
        let (table, wg) = (world.table(), world.worldgen());
        let map = Arc::new(world.map().expect("the new ground has a map"));
        let spec = spec.with_squares_of(Some(&map));
        let size = footprint(&spec).expect("accepted");
        let memory = Layout::from_size_align(size, BLOCK_ALIGNMENT).expect("layout");
        // SAFETY: a non-zero size; freed below, once nothing reads the session.
        let block = unsafe { alloc_zeroed(memory) };
        // SAFETY: `block` has `size` zeroed bytes, aligned, and outlives the session.
        let session = unsafe { Session::init(block, size, &spec, &table, &wg) }.expect("fits");
        // SAFETY: the one handle, and the block outlives it.
        let api = unsafe { ApiSide::new(session) };
        api.attach_squares(SquareSource { map, trim: Arc::default(), seed: 7 });
        for square in [[-1, -1], [-1, 0], [0, -1], [0, 0]] {
            api.make_square_here(square);
        }
        let rules = Arc::new(world.plants().expect("the new ground has plants"));
        let (id, pos, foot) = a_tree_of(&api, &rules);
        let (pool, inbox) = (Pool::new(), Inbox::new());
        pool.attach(&api);
        pool.attach_plants(rules);
        let mut scratch_block = OwnedBlock::new(scratch_bytes());
        let mut scratch = Scratch::made_in(&scratch_block.arena()).expect("measured");

        let (lamp, gives) = (0..table.kinds)
            .map(|id| (u16::try_from(id).expect("an id"), table.blocks[id as usize].emission))
            .max_by_key(|&(_, emission)| emission)
            .expect("the content has a lamp");
        // High beside its trunk, so that its light falls into the chunk over it too, which is open air.
        let over = ChunkPos::new(pos.x, pos.y + 1, pos.z);
        let up = over.voxel(0).y;
        let lamp_at = VoxelPos::new(foot.x + 3, up - 2, foot.z);
        let mut glows_of = |lit: bool| {
            for (slot, chunk) in [(0, pos), (1, over)] {
                let mut blocks = air();
                read_square(&api, square_of(chunk), |built, source| {
                    ground::generate_map_chunk(&wg, &table, &source.map, built, source.seed, chunk, &mut blocks);
                })
                .expect("made");
                for (index, voxel) in blocks.iter_mut().enumerate() {
                    if lit && chunk.voxel(index) == lamp_at {
                        assert_eq!(voxel.block(), crate::world::block::AIR, "the lamp stands in the open");
                        *voxel = Voxel::new(lamp, RampMode::Off).expect("fits");
                    }
                }
                install_here(&pool, &api, &inbox, &mut scratch, (slot, chunk), &blocks);
            }
            let mut run = |task: Task| run_here(&pool, &api, &inbox, &mut scratch, task);
            for c in 0..NEIGHBOUR_COLUMNS {
                let ([dx, dz], record) = (neighbour_column_offset(c), u32::try_from(c).expect("small"));
                let job = ColumnJob { seed: 7, x: pos.x + dx, z: pos.z + dz, mode: ColumnMode::Fresh };
                assert!(api.request_column(record, &job, &[SEEDED; AREA], 0));
                run(Task::Column(record));
            }
            let columns = std::array::from_fn(|c| u32::try_from(c).expect("small"));
            for (mesh, chunk) in [(0, pos), (1, over)] {
                let mut sources = [NO_SLOT; NEIGHBOURS];
                sources[neighbour(0, pos.y - chunk.y, 0)] = 0;
                sources[neighbour(0, over.y - chunk.y, 0)] = 1;
                let job = MeshJob { pos: chunk, version: 1, level: 0, sources, columns, ramp_cap: 0 };
                assert!(api.request_mesh(mesh, &job, 0));
                run(Task::Mesh(mesh));
            }
            assert_eq!([api.mesh(0).quads > 0, api.mesh(1).quads > 0], [true, false], "only the lower has faces");
            let glows = [api.mesh_glows(0), api.mesh_glows(1)];
            let held = [Task::Mesh(0), Task::Mesh(1), Task::Chunk(0), Task::Chunk(1)];
            for task in held.into_iter().chain(columns.map(Task::Column)) {
                assert!(api.release(task), "{task:?}");
            }
            glows
        };
        let own = glow_index(ColumnPos::new(pos.x, pos.z), id).expect("it stands in the chunk");
        let dark = [[[0; GLOWS]; CHUNK_GLOWS]; 2];
        assert_eq!(glows_of(false), dark, "no lamp has been there");
        let lit = glows_of(true);
        // Three voxels from the trunk, and as far down to the foot, or two up into the chunk over it.
        let trunk = VoxelPos::new(foot.x, up, foot.z);
        for (chunk, words, v, steps) in [(pos, lit[0], foot, 3 + lamp_at.y - foot.y), (over, lit[1], trunk, 3 + 2)] {
            let glow = Glow::unpack(chunk, words[own][0]).expect("the lamp lights the tree");
            assert_eq!((glow.at, i32::from(glow.level(v))), (lamp_at, i32::from(gives) - steps), "{chunk:?}");
        }
        assert_eq!(glows_of(false), dark, "the lamp is gone");
        pool.stop();
        pool.detach();
        // SAFETY: nothing reads the session any more.
        unsafe { dealloc(block, memory) };
    }

    /// A session of the shaped palette on either ground, its slot 0 holding a chunk of air.
    #[allow(unsafe_code)]
    fn session_of_shapes(faceted: bool, block: *mut u8, size: usize, spec: &MorkSessionSpec) -> ApiSide {
        let (table, _) = crate::content::tests_support::shaped_blocks();
        let mut worldgen = crate::content::tests_support::test_shared().worldgen();
        worldgen.faceted = faceted.into();
        // SAFETY: the caller's block has `size` zeroed bytes, aligned, and outlives the session.
        let session = unsafe { Session::init(block, size, spec, &table, &worldgen) }.expect("fits");
        // SAFETY: the one handle, and the block outlives it.
        unsafe { ApiSide::new(session) }
    }

    /// Received, edited and foretold chunks: a word the ground cannot hold fails the job, whichever brings it.
    #[allow(unsafe_code)]
    #[test]
    fn no_job_makes_a_chunk_with_a_word_the_ground_cannot_hold() {
        use crate::content::tests_support::{base_shared, illegal_words, shaped_blocks};
        use crate::session::{BLOCK_ALIGNMENT, SlotState, footprint};
        use crate::world::block::Facing;
        use std::alloc::{Layout, alloc_zeroed, dealloc};

        clock::start();
        let spec = MorkSessionSpec {
            squares: 0,
            square_buildings: 0,
            square_doors: 0,
            resident_chunks: 4,
            spare_slots: 1,
            actors: 0,
            remote_actors: 0,
            columns: 1,
            mesh_pages: 64,
            predicted_builds: 4,
            predicted_slots: 1,
        };
        let map = std::sync::Arc::new(base_shared().map().expect("base content has a map"));
        let spec = spec.with_squares_of(Some(&map));
        let size = footprint(&spec).expect("accepted");
        let memory = Layout::from_size_align(size, BLOCK_ALIGNMENT).expect("layout");
        let (_, [slant, ..]) = shaped_blocks();
        let turned = Voxel::new(slant, RampMode::Faced(Facing::of_turns(2).expect("a quarter turn"))).expect("it fits");
        for faceted in [false, true] {
            // SAFETY: a non-zero size; freed below, once nothing reads the session.
            let block = unsafe { alloc_zeroed(memory) };
            let api = session_of_shapes(faceted, block, size, &spec);
            let (pool, inbox) = (Pool::new(), Inbox::new());
            pool.attach(&api);
            if faceted {
                api.attach_squares(SquareSource {
                    map: std::sync::Arc::clone(&map),
                    trim: std::sync::Arc::default(),
                    seed: 7,
                });
                api.make_square_here([0, 0]);
            }
            let mut scratch_block = OwnedBlock::new(scratch_bytes());
            let mut scratch = Scratch::made_in(&scratch_block.arena()).expect("measured");
            let mut run = |slot: u32| {
                assert!(pool.submit(Task::Chunk(slot)));
                let task = pool.next_work().expect("the task");
                // SAFETY: popped from the pool, so the slot is this thread's.
                let worker = unsafe { api.worker_side(task) };
                let outcome = build_chunk(&worker, &api, slot, &inbox, &mut scratch);
                worker.finish(outcome);
                api.delivered(task);
                api.state(task)
            };
            let install = |run: &mut dyn FnMut(u32) -> SlotState, slot: u32, blocks: &Blocks| {
                let mut encoded = Vec::new();
                codec::encode(blocks, &mut encoded);
                let parcel = inbox.put(&encoded).expect("a free buffer");
                let job = Job {
                    kind: JobKind::Install,
                    pos: ChunkPos::new(0, 0, 0),
                    seed: 7,
                    version: 1,
                    expected_hash: chunk_hash(blocks.iter().copied()),
                    source: parcel.buffer,
                    input_len: parcel.len,
                    record: 0,
                };
                assert!(api.request_chunk(slot, &job, 0));
                let state = run(slot);
                inbox.free(parcel.buffer);
                (state, job)
            };
            let (state, installed) = install(&mut run, 0, &air());
            assert_eq!(state, SlotState::Ready);
            let shown = spec.regular_slots().expect("regular");
            let legal = if faceted { SlotState::Ready } else { SlotState::Failed };
            let words = illegal_words(faceted).into_iter().map(|word| (word, SlotState::Failed));
            for (word, wanted) in words.chain([(turned, legal)]) {
                let index = local_index(3, 3, 3);
                let mut chunk = air();
                chunk[index] = word;
                assert_eq!(install(&mut run, 1, &chunk).0, wanted, "installed {word:?}, faceted {faceted}");
                assert!(api.release(Task::Chunk(1)));
                let edits = [OverlayVoxel { index: u16::try_from(index).expect("small"), voxel: word }];
                let check = u64::from(fold_check(chunk_hash(chunk.iter().copied())));
                let edit = Job { kind: JobKind::Edit, source: 0, input_len: 0, expected_hash: check, ..installed };
                assert!(api.request_edit(1, &edit, &edits, 0));
                assert_eq!(run(1), wanted, "edited {word:?}, faceted {faceted}");
                assert!(api.release(Task::Chunk(1)));
                let overlay = Job { kind: JobKind::Overlay, ..edit };
                assert!(api.request_overlay(shown, &overlay, &edits, 0));
                assert_eq!(run(shown), wanted, "foretold {word:?}, faceted {faceted}");
                assert!(api.release(Task::Chunk(shown)));
            }
            pool.stop();
            pool.detach();
            // SAFETY: allocated above with this layout, and nothing reads the session after.
            unsafe { dealloc(block, memory) };
        }
    }

    struct SlopeShadeCase<'a> {
        chunks: &'a [(ChunkPos, &'a chunk::Blocks, &'a crate::movement::facets::ChunkGround)],
        beam: crate::world::cone::Beam,
        actors: &'a [crate::world::cone::ShadeActorPose],
        middles: &'a [[f32; 3]],
        max_bones: usize,
    }

    /// Builds a natural faceted chunk at vertical chunk `chunk_y` whose surface height at world `z`
    /// is `surface_q(z) / 256.0` voxels, filling every naturally filled voxel with `stone`.
    fn faceted_slope_chunk_at(
        chunk_y: i32,
        surface_q: impl Fn(usize) -> i32,
        stone: crate::world::block::MorkBlockId,
    ) -> (Box<chunk::Blocks>, crate::movement::facets::ChunkGround) {
        use crate::movement::facets::{CELL_VOXELS, ChunkGround, NODES, NODES_A_SIDE};

        let mut nodes = [0_i16; NODES];
        let base_y = chunk_y << SHIFT;
        for iy in 0..NODES_A_SIDE {
            for iz in 0..NODES_A_SIDE {
                for ix in 0..NODES_A_SIDE {
                    let wy = base_y + i32::try_from(iy * CELL_VOXELS).expect("small");
                    let wz = iz * CELL_VOXELS;
                    let d = (surface_q(wz) - wy * 256).clamp(i32::from(i16::MIN), i32::from(i16::MAX));
                    nodes[ix + NODES_A_SIDE * (iz + NODES_A_SIDE * iy)] = i16::try_from(d).expect("clamped");
                }
            }
        }
        let ground = ChunkGround::new(nodes);
        let mut blocks = air();
        let solid = Voxel::bare(stone).expect("stone fits");
        for y in 0..EDGE {
            for z in 0..EDGE {
                for x in 0..EDGE {
                    if ground.filled([x, y, z]) {
                        blocks[local_index(x, y, z)] = solid;
                    }
                }
            }
        }
        (blocks, ground)
    }

    fn faceted_slope_chunk(
        surface_q: impl Fn(usize) -> i32,
        stone: crate::world::block::MorkBlockId,
    ) -> (Box<chunk::Blocks>, crate::movement::facets::ChunkGround) {
        faceted_slope_chunk_at(0, surface_q, stone)
    }

    /// Runs `Task::Cone(0)` followed by `Task::Shade(0)` on a real worker thread for `case.chunks`,
    /// asserting zero allocations and bit-for-bit agreement with direct in-step `shade_beam_snapshot`.
    /// Returns `(box_words, gens, shade_words)`.
    #[allow(unsafe_code, clippy::too_many_lines)]
    fn run_cone_and_shade_on_worker(
        table: &crate::world::block::MorkBlockTable,
        wg: &crate::world::worldgen::MorkWorldgen,
        case: &SlopeShadeCase<'_>,
    ) -> (Vec<u32>, Vec<u32>, Vec<u32>) {
        use crate::actors::position::MorkPosition;
        use crate::session::{BLOCK_ALIGNMENT, ShadeJob, ShadeSizing, footprint_with_shade};
        use crate::world::cone::{ShadeSnapshot, shade_words_for};
        use std::alloc::{Layout, alloc_zeroed, dealloc};

        let spec = MorkSessionSpec {
            squares: 0,
            square_buildings: 0,
            square_doors: 0,
            resident_chunks: u32::try_from(case.chunks.len().max(2)).expect("few chunks"),
            spare_slots: 1,
            actors: 0,
            remote_actors: 0,
            columns: 1,
            mesh_pages: 1,
            predicted_builds: 0,
            predicted_slots: 0,
        };
        let shade = ShadeSizing { actors: 2, max_bones: u32::try_from(case.max_bones).expect("few bones") };
        let size = footprint_with_shade(&spec, shade).expect("accepted");
        let memory = Layout::from_size_align(size, BLOCK_ALIGNMENT).expect("layout");
        // SAFETY: non-zero aligned layout, freed after the worker thread joins.
        let block = unsafe { alloc_zeroed(memory) };
        // SAFETY: `block` holds `size` bytes aligned to `BLOCK_ALIGNMENT` and lives past `api`.
        let session = unsafe { Session::init_with_shade(block, size, &spec, shade, table, wg) }.expect("fits");
        // SAFETY: `session` was just initialised and outlives `api`.
        let mut api = unsafe { ApiSide::new(session) };

        let centre = case.beam.eye_voxel();
        let first = beam_box_origin(centre).chunk();
        let mut sources = [NO_SLOT; BEAM_BOX_CHUNKS];
        for (i, &(pos, blocks, ground)) in case.chunks.iter().enumerate() {
            let slot = u32::try_from(i).expect("few chunks");
            // SAFETY: test installs chunk slots before spawning the worker thread.
            unsafe {
                let writer = api.worker_side(Task::Chunk(slot));
                chunk::store(blocks, writer.payload_mut(slot));
                writer.write_ground(slot, ground.clone());
                writer.finish(Outcome::Built);
            }
            api.delivered(Task::Chunk(slot));
            let n = beam_box_chunk(
                usize::try_from(pos.x - first.x).expect("chunk in box"),
                usize::try_from(pos.y - first.y).expect("chunk in box"),
                usize::try_from(pos.z - first.z).expect("chunk in box"),
            );
            sources[n] = slot;
        }
        // SAFETY: no shade job is in flight yet.
        unsafe {
            let (header, actors, middles) = api.shade_pose_snapshot_mut(0);
            header.origin = MorkPosition::default();
            header.count = u32::try_from(case.actors.len()).expect("few");
            actors[..case.actors.len()].copy_from_slice(case.actors);
            middles[..case.middles.len()].copy_from_slice(case.middles);
        }

        let cone_job = ConeJob { centre, light: 0, buffer: 0, sources, columns: [NO_SLOT; BEAM_BOX_COLUMNS] };
        let shade_job = ShadeJob { beam: case.beam, centre, box_buffer: 0, snapshot: 0, output: 0 };

        let (pool, inbox) = (Pool::new(), Inbox::new());
        pool.attach(&api);
        let mut scratch_block = OwnedBlock::new(scratch_bytes());
        let scratch = Scratch::made_in(&scratch_block.arena()).expect("measured");

        let allocations = std::thread::scope(|scope| {
            let worker = scope.spawn(|| {
                let before = thread_allocations();
                work(&pool, &inbox, scratch);
                thread_allocations() - before
            });
            assert!(api.request_cone(0, &cone_job, 0) && pool.submit(Task::Cone(0)));
            while pool.next_done().is_none() {
                std::thread::yield_now();
            }
            api.delivered(Task::Cone(0));
            assert!(api.request_shade(0, &shade_job, 0) && pool.submit_shade(0));
            while pool.next_shade_done().is_none() {
                std::thread::yield_now();
            }
            api.delivered(Task::Shade(0));
            pool.stop();
            worker.join().expect("worker ends")
        });
        assert_eq!(allocations, 0, "faceted cone and shade jobs allocated nothing");

        // SAFETY: worker joined; buffers are read-only now.
        let box_words = unsafe { std::slice::from_raw_parts(api.beam_buffer(0, 0), BEAM_BOX_WORDS) }.to_vec();
        // SAFETY: worker joined; shade output is read-only now.
        let (gens, words) = unsafe { api.shade_output(0, 0) };
        let (gens, words) = (gens.to_vec(), words.to_vec());

        // Direct in-step shading on the same published box must match worker shading bit-for-bit.
        let mut step_gens = vec![0_u32; shade.actors as usize];
        let mut step_words = vec![0_u32; shade.actors as usize * shade_words_for(case.max_bones)];
        let snap = ShadeSnapshot {
            origin: MorkPosition::default(),
            actors: case.actors,
            middles: case.middles,
            max_bones: case.max_bones,
        };
        shade_beam_snapshot(
            &OpacityBox { words: &box_words, centre },
            &case.beam,
            &snap,
            &mut step_gens,
            &mut step_words,
        );
        assert_eq!((&gens, &words), (&step_gens, &step_words), "worker and in-step shading agree bit-for-bit");

        pool.detach();
        // SAFETY: worker joined and pool detached.
        unsafe { dealloc(block, memory) };
        (box_words, gens, words)
    }

    /// On 30-degree and 45-degree faceted slopes, every zombie limb standing over the drawn ground
    /// (including feet/shins inside a naturally filled straddling voxel) stays lit from both in
    /// front and downhill; limbs behind a player wall starting on the slope's top filled voxel
    /// (both inside a chunk and with the wall's first block in the chunk above) or behind a natural
    /// ridge's solid core stay dark; with facets off the beam box matches plain
    /// `OpacityBoxWriter::lay` bit for bit.
    #[test]
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        clippy::too_many_lines
    )]
    fn zombie_limbs_on_faceted_slopes_stay_lit_and_shadow_behind_wall_foot_and_ridge_solid_core() {
        use crate::actors::manifest::Manifest;
        use crate::actors::position::MorkPosition;
        use crate::actors::rigs::{Figure, Rigs};
        use crate::actors::stamp::STAMP_FILE;
        use crate::actors::table::Table;
        use crate::movement::facets::Mark;
        use crate::world::cone::{Beam, ShadeActorPose, shade_words_for};
        use crate::world::coords::VOXELS_PER_METRE;
        use std::f32::consts::{FRAC_PI_2, PI};

        clock::start();
        let assets = mork_test_support::assets::unpacked(STAMP_FILE);
        let shared = crate::content::tests_support::base_shared();
        let manifest = Manifest::load(&assets).expect("manifest loads");
        let files = manifest.kind_files(&assets, &shared).expect("kind files");
        let mut rigs_block = OwnedBlock::new(Rigs::footprint(&files, &[]).expect("rigs footprint"));
        let rigs = Rigs::load(&rigs_block.arena(), &files, &[]).expect("rigs load");
        let mob_kind = rigs
            .kinds
            .iter()
            .position(|k| matches!(k.figure, Figure::Mob { .. }))
            .expect("base content has a zombie mob");
        let table_footprint = Table::footprint(2, &rigs).expect("table footprint");
        let table_blocks = shared.table();
        let mut wg_faceted = shared.worldgen();
        wg_faceted.faceted = 1;
        let stone = wg_faceted.rock;
        let voxels_per_m = VOXELS_PER_METRE as f32;
        let wpr = shade_words_for(rigs.max_bones);

        let beam_aimed = |eye: [f32; 3], target: [f32; 3]| {
            let to = [target[0] - eye[0], target[1] - eye[1], target[2] - eye[2]];
            let len = (to[0] * to[0] + to[1] * to[1] + to[2] * to[2]).sqrt();
            Beam {
                frame: ChunkPos::new(0, 0, 0),
                eye,
                look: to.map(|d| d / len),
                cos_half_angle: 30.0_f32.to_radians().cos(),
                range: 40.0,
                level: 15,
            }
        };
        let pose_mob = |x: f32, y_drawn: f32, z: f32, heading: f32| {
            let mut table_block = OwnedBlock::new(table_footprint);
            let mut actor_table = Table::new(&table_block.arena(), 2, &rigs, 1).expect("table");
            // Stand the told position half a voxel above the drawn slope and lower via
            // `set_render_y_offset`, matching how walkers sit on faceted slopes.
            let told_y = y_drawn + 0.5;
            let pos = MorkPosition::default()
                .moved([x / voxels_per_m, told_y / voxels_per_m, z / voxels_per_m])
                .expect("near");
            let handle =
                actor_table.spawn(&rigs, u32::try_from(mob_kind).expect("kind"), 1, pos, heading).expect("spawn");
            actor_table.set_render_y_offset(handle, (y_drawn - told_y) / voxels_per_m).expect("offset");
            actor_table.pump(&rigs, 0.0, MorkPosition::default(), None).expect("pump");
            let mut actors = vec![ShadeActorPose::default(); 2];
            let mut middles = vec![[f32::NAN; 3]; 2 * rigs.max_bones];
            let count = actor_table.write_shade_poses(&rigs, &mut actors, &mut middles);
            assert_eq!(count, 1);
            (handle, actors[..1].to_vec(), middles[..rigs.max_bones].to_vec())
        };

        // 1. 30-degree (148/256) and 45-degree (256/256) slopes, lit from in front and from downhill.
        let slopes: [(&str, i32, i32, f32); 2] =
            [("30 deg", 8 * 256 + 64, 148, 12.10), ("45 deg", 8 * 256 + 13, 256, 12.10)];
        let mut slope_45_blocks = None;
        let mut slope_45_ground = None;
        for (label, base_q, slope_q, z_mob) in slopes {
            let y_surf = |z: f32| (base_q as f32 + slope_q as f32 * (z - 12.0)) / 256.0;
            let (blocks, ground) =
                faceted_slope_chunk(|z| base_q + (i32::try_from(z).expect("z") - 12) * slope_q, stone);
            let y_mob = y_surf(z_mob);
            let target = [8.5, y_mob + 1.8, z_mob];
            let lights =
                [("front", [2.5, y_mob + 3.0, z_mob], -FRAC_PI_2), ("downhill", [8.5, y_surf(6.5) + 3.0, 6.5], PI)];
            for (dir, eye, heading) in lights {
                let (handle, actors, middles) = pose_mob(8.5, y_mob, z_mob, heading);
                let chunk0 = [(ChunkPos::new(0, 0, 0), &*blocks, &ground)];
                let case = SlopeShadeCase {
                    chunks: &chunk0,
                    beam: beam_aimed(eye, target),
                    actors: &actors,
                    middles: &middles,
                    max_bones: rigs.max_bones,
                };
                let (_, gens, words) = run_cone_and_shade_on_worker(&table_blocks, &wg_faceted, &case);
                let slot = handle.slot as usize;
                assert_eq!(gens[slot], handle.generation, "{label} {dir}: zombie in beam");
                let mut over_ground = 0_u32;
                let mut in_filled = 0_u32;
                for (b, &m) in middles[..actors[0].bones as usize].iter().enumerate() {
                    if !m[1].is_finite() {
                        continue;
                    }
                    let p = m.map(|c| c * voxels_per_m);
                    if p[1] > y_surf(p[2]) {
                        over_ground += 1;
                        let v = p.map(|c| c.floor() as usize);
                        if ground.filled(v) {
                            in_filled += 1;
                        }
                        let lit = (words[slot * wpr + b / 32] >> (b % 32)) & 1 != 0;
                        assert!(lit, "{label} {dir}: bone {b} at {p:?} above slope {} went dark", y_surf(p[2]));
                    }
                }
                assert!(over_ground > 0, "{label} {dir}: expected bones over drawn slope");
                assert!(in_filled > 0, "{label} {dir}: expected limb inside filled slope voxel (red without mending)");
            }
            if slope_q == 256 {
                slope_45_blocks = Some(blocks);
                slope_45_ground = Some(ground);
            }
        }

        // 2. Foot of a player wall built on a slope, its `Mark::Whole` blocks starting right on
        //    top of the ground's top filled voxel (`y = 7..=12` above unmarked natural `[x, 6, 10]`),
        //    lamp low and downhill: every limb behind it stays dark (no slit under the wall's foot).
        let wall_vox = Voxel::new(stone, RampMode::Off).expect("wall fits");
        let foot_surface = |base_y_q: i32, z: usize| base_y_q + (i32::try_from(z).expect("z") - 10) * 77;
        let (mut foot_blocks, mut foot_ground) = faceted_slope_chunk(|z| foot_surface(6 * 256 + 102, z), stone);
        assert!(
            foot_ground.filled([8, 6, 10]) && !foot_ground.wholly_ground([8, 6, 10]) && !foot_ground.filled([8, 7, 10]),
            "top filled voxel at z = 10 is unmarked straddling [8, 6, 10]"
        );
        for x in 4..=12 {
            for y in 7..=12 {
                foot_blocks[local_index(x, y, 10)] = wall_vox;
                foot_ground.set_mark([x, y, 10], Some(Mark::Whole));
            }
        }
        let y_foot_slope = |z: f32| ((6 * 256 + 102) as f32 + 77.0 * (z - 10.0)) / 256.0;
        let (handle, actors, middles) = pose_mob(8.5, y_foot_slope(11.2), 11.2, PI);
        assert!(
            middles[..actors[0].bones as usize].iter().any(|m| m[1].is_finite() && m[1] * voxels_per_m < 7.0),
            "at least one foot bone sits below the wall's first block y = 7"
        );
        let foot_chunks = [(ChunkPos::new(0, 0, 0), &*foot_blocks, &foot_ground)];
        let foot_case = SlopeShadeCase {
            chunks: &foot_chunks,
            beam: beam_aimed([8.5, 6.2, 6.0], [8.5, y_foot_slope(11.2) + 1.0, 11.2]),
            actors: &actors,
            middles: &middles,
            max_bones: rigs.max_bones,
        };
        let (_, gens, words) = run_cone_and_shade_on_worker(&table_blocks, &wg_faceted, &foot_case);
        assert_eq!(gens[handle.slot as usize], handle.generation, "zombie behind wall foot is in beam cone");
        assert!(
            words[handle.slot as usize * wpr..(handle.slot as usize + 1) * wpr].iter().all(|&w| w == 0),
            "every limb behind a wall starting on the slope's top filled voxel stays dark"
        );

        // 2b. Same wall foot across a chunk ceiling: top filled voxel is `[x, 15, 10]` in chunk
        //     `(0, 0, 0)` and the wall's first `Mark::Whole` block is `[x, 0, 10]` in `(0, 1, 0)`.
        let (bot_blocks, bot_ground) = faceted_slope_chunk_at(0, |z| foot_surface(15 * 256 + 102, z), stone);
        let (mut top_blocks, mut top_ground) = faceted_slope_chunk_at(1, |z| foot_surface(15 * 256 + 102, z), stone);
        assert!(
            bot_ground.filled([8, 15, 10]) && !bot_ground.wholly_ground([8, 15, 10]) && !top_ground.filled([8, 0, 10]),
            "top filled voxel at z = 10 is [8, 15, 10] in chunk (0, 0, 0)"
        );
        for x in 4..=12 {
            for y in 0..=5 {
                top_blocks[local_index(x, y, 10)] = wall_vox;
                top_ground.set_mark([x, y, 10], Some(Mark::Whole));
            }
        }
        let y_top_slope = |z: f32| ((15 * 256 + 102) as f32 + 77.0 * (z - 10.0)) / 256.0;
        let (handle, actors, middles) = pose_mob(8.5, y_top_slope(11.2), 11.2, PI);
        assert!(
            middles[..actors[0].bones as usize].iter().any(|m| m[1].is_finite() && m[1] * voxels_per_m < 16.0),
            "at least one foot bone sits below the wall's first block in chunk (0, 1, 0)"
        );
        let split_chunks =
            [(ChunkPos::new(0, 0, 0), &*bot_blocks, &bot_ground), (ChunkPos::new(0, 1, 0), &*top_blocks, &top_ground)];
        let split_case = SlopeShadeCase {
            chunks: &split_chunks,
            beam: beam_aimed([8.5, 15.2, 6.0], [8.5, y_top_slope(11.2) + 1.0, 11.2]),
            actors: &actors,
            middles: &middles,
            max_bones: rigs.max_bones,
        };
        let (_, gens, words) = run_cone_and_shade_on_worker(&table_blocks, &wg_faceted, &split_case);
        assert_eq!(gens[handle.slot as usize], handle.generation, "zombie behind cross-chunk wall foot is in cone");
        assert!(
            words[handle.slot as usize * wpr..(handle.slot as usize + 1) * wpr].iter().all(|&w| w == 0),
            "every limb behind a wall whose first block lies in the chunk above stays dark"
        );

        // 3. Behind a higher natural faceted ridge's solid core (peak y = 12.5 at z = 8,
        //    `wholly_ground` core to y = 11): no `Mark::Whole` blocks, yet every limb of the zombie
        //    standing behind the ridge's solid core stays dark.
        let (ridge_blocks, ridge_ground) =
            faceted_slope_chunk(|z| 12 * 256 + 128 - (i32::try_from(z).expect("z") - 8).abs() * 256, stone);
        let (handle, actors, middles) = pose_mob(8.5, 6.5, 14.0, PI);
        assert!(actors[0].bounds.high[1] * voxels_per_m < 11.0, "zombie stands behind the ridge's solid core");
        let ridge_chunks = [(ChunkPos::new(0, 0, 0), &*ridge_blocks, &ridge_ground)];
        let ridge_case = SlopeShadeCase {
            chunks: &ridge_chunks,
            beam: beam_aimed([8.5, 9.5, 2.5], [8.5, 9.5, 14.0]),
            actors: &actors,
            middles: &middles,
            max_bones: rigs.max_bones,
        };
        let (_, gens, words) = run_cone_and_shade_on_worker(&table_blocks, &wg_faceted, &ridge_case);
        assert_eq!(gens[handle.slot as usize], handle.generation, "zombie behind ridge's solid core is in beam cone");
        assert!(
            words[handle.slot as usize * wpr..(handle.slot as usize + 1) * wpr].iter().all(|&w| w == 0),
            "every limb behind a natural ridge's solid core stays dark"
        );

        // 4. With facets off, build_beam_box matches plain OpacityBoxWriter::lay bit-for-bit.
        let blocks_45 = slope_45_blocks.expect("45 deg blocks");
        let ground_45 = slope_45_ground.expect("45 deg ground");
        let y_45 = |z: f32| ((8 * 256 + 13) as f32 + 256.0 * (z - 12.0)) / 256.0;
        let mut wg_plain = wg_faceted;
        wg_plain.faceted = 0;
        let plain_beam = beam_aimed([8.5, y_45(6.5) + 3.0, 6.5], [8.5, y_45(12.30) + 1.8, 12.30]);
        let (_, actors, middles) = pose_mob(8.5, y_45(12.30), 12.30, PI);
        let plain_chunks = [(ChunkPos::new(0, 0, 0), &*blocks_45, &ground_45)];
        let plain_case = SlopeShadeCase {
            chunks: &plain_chunks,
            beam: plain_beam,
            actors: &actors,
            middles: &middles,
            max_bones: rigs.max_bones,
        };
        let (plain_words, _, _) = run_cone_and_shade_on_worker(&table_blocks, &wg_plain, &plain_case);
        let mut expected = vec![0_u32; BEAM_BOX_WORDS];
        let centre = plain_beam.eye_voxel();
        let first = beam_box_origin(centre).chunk();
        let n = beam_box_chunk(
            usize::try_from(-first.x).expect("in box"),
            usize::try_from(-first.y).expect("in box"),
            usize::try_from(-first.z).expect("in box"),
        );
        let mut writer = OpacityBoxWriter::begin(&mut expected, centre, [&OPEN_TOPS; BEAM_BOX_COLUMNS]);
        writer.lay(n, |i| blocks_45[i].bits(), &table_blocks);
        assert_eq!(writer.finish(), 0, "no slant lost");
        assert_eq!(plain_words, expected, "facets-off beam box matches plain OpacityBoxWriter::lay to the bit");
    }
}
