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
use std::sync::{Condvar, Mutex, RwLock};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::actors::arena::{Arena, Full};
use crate::fifo::Fifo;
use crate::inbox::{Inbox, Parcel};
use crate::metrics::{Distribution, Histogram};
use crate::protocol::fold_check;
use crate::session::{
    ColumnMode, JobKind, LIGHT_SLOTS, MAX_PAGES_PER_MESH, NO_SLOT, OPEN_TOPS, Outcome, Session, Task, TopsChanged,
    WorkerSide,
};
use crate::world::chunk::{self, Blocks};
use crate::world::codec::{self, chunk_hash};
use crate::world::cone::{OpacityBox, OpacityBoxWriter, shade_beam_snapshot};
use crate::world::coords::VOLUME;
use crate::world::light::{ActorBox, ColumnTops, Gather, LightVolume, List};
use crate::world::mesh::{MAX_QUADS, Mesher, Quad, Slopes};
use crate::world::sky::{Heights, SEEDED};
use crate::world::voxel::Voxel;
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
/// terrain work never starves under steady shading.
struct JobQueues {
    ordinary: Fifo<u32, MAX_QUEUED_TASKS>,
    shade: Fifo<u32, MAX_QUEUED_SHADES>,
    consecutive_shades: u32,
}

impl JobQueues {
    fn new() -> Self {
        Self { ordinary: Fifo::new(0), shade: Fifo::new(0), consecutive_shades: 0 }
    }

    fn pop(&mut self) -> Option<u32> {
        if self.consecutive_shades >= LIGHT_SLOTS
            && let Some(task) = self.ordinary.pop()
        {
            self.consecutive_shades = 0;
            return Some(task);
        }
        if let Some(task) = self.shade.pop() {
            self.consecutive_shades = self.consecutive_shades.saturating_add(1);
            return Some(task);
        }
        if let Some(task) = self.ordinary.pop() {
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
}

/// The workers' histograms (`Pool::jobs`), as `Pool` describes each.
pub struct JobHistograms<'a> {
    pub service: &'a Histogram,
    pub latency: &'a Histogram,
    pub meshing: &'a Histogram,
    pub topping: &'a Histogram,
    pub lighting: &'a Histogram,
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
            counters: Counters::default(),
            timing_gate: RwLock::new(()),
            service: Histogram::default(),
            latency: Histogram::default(),
            meshing: Histogram::default(),
            topping: Histogram::default(),
            lighting: Histogram::default(),
        }
    }

    /// Makes `session` the one the workers serve.
    pub fn attach(&self, session: &Session) {
        self.session.store(std::ptr::from_ref(session).cast_mut(), Release);
    }

    pub fn detach(&self) {
        self.session.store(std::ptr::null_mut(), Release);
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

    /// API thread: queues an ordinary task of the attached session; false when `MAX_QUEUED_TASKS`
    /// are out.
    pub fn submit(&self, task: Task) -> bool {
        assert!(!matches!(task, Task::Shade(_)), "use submit_shade for Task::Shade");
        if self.out.load(Relaxed) == MAX_QUEUED_TASKS {
            self.refused.store(self.refused.load(Relaxed) + 1, Relaxed);
            return false;
        }
        let mut jobs = self.jobs.lock().expect("a panic aborts, so the lock is never poisoned");
        assert!(jobs.ordinary.push(task.encode()), "the queued are some of the tasks out, so the queue has room");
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
        }
    }

    /// Forgets how long jobs have run so far, under the exclusive gate so no job is half-cleared
    /// between histograms (`Histogram::clear`). A live core clears its timings through
    /// `Timings::clear`, which takes the frames' running totals again with them.
    pub fn clear_timings(&self) {
        let _clear = self.timing_gate.write().expect("a panic aborts, so the lock is never poisoned");
        for histogram in [&self.service, &self.latency, &self.meshing, &self.topping, &self.lighting] {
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
                Some(Work::Light | Work::Cone | Work::Shade) => self.lighting.record(took),
                Some(Work::Chunk(_)) | None => {}
            }
        }
        self.latency.record(latency);
    }

    fn next_job(&self) -> Option<Task> {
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
    quads: List<Quad, Arena<'a>>,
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
            quads: List::made_in(arena, MAX_QUADS, Quad::default())?,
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
    /// A beam's box: light work, counted and timed with the light slots'.
    Cone,
    /// Limb-by-limb flashlight shading of actors for one beam: light work, timed with the light slots'.
    Shade,
}

/// A worker thread's whole life.
fn work(pool: &Pool, inbox: &Inbox, mut scratch: Scratch<'_>) {
    while let Some(task) = pool.next_job() {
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
                    (Some(Work::Chunk(kind)), build_chunk(&side, session, slot, inbox, &mut scratch))
                }
                Task::Mesh(mesh) => (Some(Work::Mesh), mesh_chunk(&side, session, mesh, &mut scratch)),
                Task::Column(column) => (Some(Work::Column), find_tops(&side, session, column, &mut scratch)),
                Task::Light(light) => (Some(Work::Light), light_actor(&side, session, light, &mut scratch)),
                Task::Cone(cone) => (Some(Work::Cone), build_beam_box(&side, session, cone)),
                Task::Shade(light) => (Some(Work::Shade), shade_actors(&side, session, light)),
            }
        };
        // The job's own work on this thread's CPU; a job whose CPU the system will not tell is left
        // out of the job timings (`thread_cpu::since`), while its latency is counted all the same.
        let took = thread_cpu::since(started);
        let finished = clock::now_ns();
        let latency = Duration::from_nanos(finished.saturating_sub(session.requested_ns(task)));
        pool.record_job_timings(work, took, latency);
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
}

fn build_chunk(side: &WorkerSide, session: &Session, slot: u32, inbox: &Inbox, scratch: &mut Scratch) -> Outcome {
    let job = session.job(slot);
    match job.kind {
        JobKind::Generate => {
            scratch.generator.generate_chunk(session.worldgen(), job.seed, job.pos, scratch.blocks);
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
    // Ids the announcement does not name would mean nothing to the client.
    if scratch.blocks.iter().any(|&voxel| u32::from(voxel.block()) >= session.kinds()) {
        return Outcome::Failed;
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

fn mesh_chunk(side: &WorkerSide, session: &Session, mesh: u32, scratch: &mut Scratch) -> Outcome {
    let job = session.mesh_job(mesh);
    let table = session.table();
    // SAFETY: the API thread keeps the job's column records and chunk slots as they are until
    // its completion.
    let tops = job.columns.map(|column| unsafe { side.tops(column) });
    scratch.volume.begin(job.pos, tops);
    // Over the job's own sources, not the slots of its `JobGround`: that form made a whole job about a fifth
    // slower, and `mesh_job::bench`, which lays with a loop of its own, does not show it.
    for (n, source) in job.sources.into_iter().enumerate().filter(|(_, source)| *source != NO_SLOT) {
        // SAFETY: as above.
        scratch.volume.lay(n, chunk::blocks(unsafe { side.payload(source) }), table);
    }
    scratch.quads.clear();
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
    }
    if side.store_mesh(mesh, job.pos, &scratch.quads, scratch.pages) { Outcome::Built } else { Outcome::Failed }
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

fn build_beam_box(side: &WorkerSide, session: &Session, cone: u32) -> Outcome {
    let job = session.cone_job(cone);
    let table = session.table();
    // SAFETY: the record is Writing and this worker's alone, its job names the buffer, which the
    // API thread reads only once the job is delivered.
    let words = unsafe { side.beam_buffer_mut(job.light, job.buffer) };
    // SAFETY: the API thread keeps the job's column records and chunk slots as they are until its
    // completion.
    let tops = job.columns.map(|column| if column == NO_SLOT { &OPEN_TOPS } else { unsafe { side.tops(column) } });
    let mut writer = OpacityBoxWriter::begin(words, job.centre, tops);
    for (n, source) in job.sources.into_iter().enumerate().filter(|(_, source)| *source != NO_SLOT) {
        // SAFETY: as above.
        let bytes = unsafe { side.payload(source) };
        writer.lay(n, |index| chunk::voxel(bytes, index).block(), table);
    }
    writer.finish();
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
            scratch.generator.column_tops(worldgen, job.seed, job.x, job.z, table, scratch.blocks)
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
mod tests {
    use super::*;
    use crate::actors::arena::OwnedBlock;
    use crate::session::tests_support::session_of;
    use crate::session::{ApiSide, NO_PAGE};
    use crate::session::{ColumnJob, ConeJob, Job, LightJob, MeshJob, MorkSessionSpec, OverlayVoxel};
    use crate::world::chunk::air;
    use crate::world::cone::{BEAM_BOX_CHUNKS, BEAM_BOX_COLUMNS, BEAM_BOX_WORDS};
    use crate::world::coords::{AREA, EDGE, SHIFT, local_index};
    use crate::world::light::{
        ACTOR_BOX_CHUNKS, ACTOR_BOX_COLUMNS, Body, NEIGHBOUR_COLUMNS, NEIGHBOURS, NO_TOP, neighbour,
        neighbour_column_offset,
    };
    use crate::world::slope::Ramps;
    use crate::world::voxel::{RampMode, Voxel};
    use crate::world::{ChunkPos, VoxelPos};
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
            std::thread::Builder::new().spawn(move || assert_eq!(pool.next_job(), None))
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
            writer.finish();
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
        let pos = ChunkPos::new(0, crate::world::worldgen::surface_height(1, 8, 8) >> SHIFT, 0);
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
}
