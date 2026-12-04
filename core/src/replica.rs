//! The client's copy of the world: which chunks it holds, and the work that keeps them equal to the
//! server's. The server's versioned state is the truth; edits and digests are hints about it. A
//! chunk is generated from the terrain seed when the server says it is unedited, built from an edit
//! when the edit follows the chunk held, and fetched whole otherwise, so every gap, whether a lost
//! datagram or a mismatched hash, ends in the same repair (D-X64KZJS6PXJEYSZI).
//!
//! Everything here runs on the API thread. The tables are sized when a session begins, which is
//! loading, not play: playing allocates nothing.

use std::collections::HashMap;

use crate::clock;
use crate::inbox::Parcel;
use crate::session::{ApiSide, Job, JobKind, SlotState};
use crate::shared::{Command, Event, Shared};
use crate::workers::Pool;
use crate::world::store::{ChunkState, EditEvent};
use crate::world::{ChunkPos, VoxelWidth};

/// Completions taken per pump: bounded synchronous work.
const COMPLETIONS_PER_PUMP: usize = 64;
const NO_ENTRY: u32 = u32::MAX;

/// What the replica has done, cumulative over the session.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MorkWorldStats {
    /// Chunks the client has asked for.
    pub chunks_wanted: u32,
    /// Chunks whose current state the client holds.
    pub chunks_resident: u32,
    /// Edits applied to a held chunk without fetching it again.
    pub edits_applied: u64,
    /// Whole chunks asked for again: a gap in the edits, or a build that did not come out right.
    pub refetches: u64,
    /// Digests that said a held chunk was not the server's.
    pub digests_differing: u64,
}

#[derive(Clone, Copy)]
struct Resident {
    slot: u32,
    state: ChunkState,
}

#[derive(Clone, Copy)]
struct Inflight {
    target: ChunkState,
}

struct Entry {
    pos: ChunkPos,
    /// The newest state the server has told this client of.
    server: Option<ChunkState>,
    resident: Option<Resident>,
    inflight: Option<Inflight>,
    /// A whole chunk the server sent, waiting for a slot and a worker.
    parcel: Option<(Parcel, ChunkState)>,
    /// What is held cannot be brought up to date by generating or by an edit.
    needs_full: bool,
    /// A whole chunk has been asked for and has not come yet.
    asked_full: bool,
}

/// A held chunk, as the client reads it. Valid until the next pump.
#[derive(Clone, Copy, Debug)]
pub struct ChunkView {
    pub state: ChunkState,
    pub data: *const u8,
    pub width: VoxelWidth,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WantError {
    /// The window already holds as many chunks as the session was sized for.
    Full,
    /// The runtime's queue is full; pump and try again.
    QueueFull,
}

pub struct Replica {
    shared: &'static Shared,
    pool: &'static Pool,
    api: ApiSide,
    terrain_seed: u64,
    capacity: usize,
    entries: Vec<Entry>,
    by_pos: HashMap<ChunkPos, usize>,
    /// The entry each slot belongs to, while it does.
    owner: Vec<u32>,
    free_slots: Vec<u32>,
    /// Some work found no slot or queue room, and is tried again at the next pump.
    deferred: bool,
    stats: MorkWorldStats,
}

impl Replica {
    pub fn new(
        shared: &'static Shared,
        pool: &'static Pool,
        api: ApiSide,
        terrain_seed: u64,
        resident_chunks: usize,
    ) -> Self {
        let slot_count = api.slot_count();
        Self {
            shared,
            pool,
            api,
            terrain_seed,
            capacity: resident_chunks,
            entries: Vec::with_capacity(resident_chunks),
            by_pos: HashMap::with_capacity(resident_chunks),
            owner: vec![NO_ENTRY; slot_count as usize],
            free_slots: (0..slot_count).rev().collect(),
            deferred: false,
            stats: MorkWorldStats::default(),
        }
    }

    pub fn stats(&self) -> MorkWorldStats {
        self.stats
    }

    pub fn want(&mut self, pos: ChunkPos) -> Result<(), WantError> {
        if self.by_pos.contains_key(&pos) {
            return Ok(());
        }
        if self.entries.len() == self.capacity {
            return Err(WantError::Full);
        }
        if !self.shared.send_command(Command::Want { pos, full: false }) {
            return Err(WantError::QueueFull);
        }
        self.by_pos.insert(pos, self.entries.len());
        self.entries.push(Entry {
            pos,
            server: None,
            resident: None,
            inflight: None,
            parcel: None,
            needs_full: false,
            asked_full: false,
        });
        self.stats.chunks_wanted += 1;
        Ok(())
    }

    /// The chunk as held, if the client holds one.
    pub fn chunk(&self, pos: ChunkPos) -> Option<ChunkView> {
        let resident = self.entries[*self.by_pos.get(&pos)?].resident?;
        Some(ChunkView { state: resident.state, data: self.api.chunk_bytes(resident.slot), width: self.api.width() })
    }

    /// Takes one event of the session's stream; others are not the replica's.
    pub fn on_event(&mut self, event: Event) {
        match event {
            Event::ChunkState { pos, state, parcel } => self.on_chunk_state(pos, state, parcel),
            Event::Edit(edit) => self.on_edit(&edit),
            Event::Digest { pos, state } => self.on_digest(pos, state),
            Event::Connected { .. } | Event::Closed | Event::Failed(_) => {}
        }
    }

    fn entry_of(&self, pos: ChunkPos) -> Option<usize> {
        self.by_pos.get(&pos).copied()
    }

    fn on_chunk_state(&mut self, pos: ChunkPos, state: ChunkState, parcel: Option<Parcel>) {
        let Some(index) = self.entry_of(pos) else {
            if let Some(parcel) = parcel {
                self.shared.inbox.free(parcel.buffer);
            }
            return;
        };
        let entry = &mut self.entries[index];
        entry.asked_full = false;
        if entry.server.is_none_or(|known| state.version >= known.version) {
            entry.server = Some(state);
        }
        if let Some((older, _)) = parcel.and_then(|parcel| entry.parcel.replace((parcel, state))) {
            self.shared.inbox.free(older.buffer);
        }
        self.reconcile(index);
    }

    fn on_edit(&mut self, edit: &EditEvent) {
        let Some(index) = self.entry_of(edit.pos) else { return };
        let entry = &self.entries[index];
        let follows = entry.resident.is_some_and(|held| held.state.version + 1 == edit.version);
        let target = ChunkState { version: edit.version, hash: edit.hash };
        // A digest may have told of this version before its edit arrived; the edit still applies.
        let unseen = entry.server.is_none_or(|known| known.version <= edit.version);
        if follows && unseen && entry.inflight.is_none() && entry.parcel.is_none() {
            let source = entry.resident.map(|held| held.slot).expect("`follows` needs a held chunk");
            let job = Job {
                kind: JobKind::Edit,
                pos: edit.pos,
                seed: self.terrain_seed,
                version: target.version,
                expected_hash: target.hash,
                source,
                input_len: 0,
                edit_index: edit.index,
                edit_block: edit.block,
            };
            self.entries[index].server = Some(target);
            if self.request(index, &job) {
                return;
            }
        }
        let entry = &mut self.entries[index];
        if entry.server.is_none_or(|known| target.version > known.version) {
            entry.server = Some(target);
        }
        self.reconcile(index);
    }

    fn on_digest(&mut self, pos: ChunkPos, state: ChunkState) {
        let Some(index) = self.entry_of(pos) else { return };
        let entry = &mut self.entries[index];
        if entry.server.is_none_or(|known| state.version > known.version) {
            entry.server = Some(state);
        }
        if let Some(held) = entry.resident.filter(|held| held.state != state && state.version >= held.state.version) {
            self.stats.digests_differing += 1;
            if held.state.version == state.version {
                // The same version with another hash: what is held is wrong, whatever the edits say.
                entry.server = Some(state);
                entry.needs_full = true;
            }
        }
        self.reconcile(index);
    }

    /// Does the next thing a chunk needs to be what the server says, if it is idle.
    fn reconcile(&mut self, index: usize) {
        let entry = &self.entries[index];
        if entry.inflight.is_some() {
            return;
        }
        if let Some((parcel, state)) = entry.parcel {
            let job = Job {
                kind: JobKind::Install,
                pos: entry.pos,
                seed: self.terrain_seed,
                version: state.version,
                expected_hash: state.hash,
                source: parcel.buffer,
                input_len: parcel.len,
                edit_index: 0,
                edit_block: 0,
            };
            if self.request(index, &job) {
                self.entries[index].parcel = None;
            }
            return;
        }
        let Some(server) = entry.server else { return };
        if entry.resident.is_some_and(|held| held.state == server) {
            self.entries[index].needs_full = false;
            return;
        }
        if server.version == 0 && !entry.needs_full {
            let job = Job {
                kind: JobKind::Generate,
                pos: entry.pos,
                seed: self.terrain_seed,
                version: 0,
                expected_hash: server.hash,
                source: 0,
                input_len: 0,
                edit_index: 0,
                edit_block: 0,
            };
            self.request(index, &job);
        } else if !entry.asked_full {
            self.ask_full(index);
        }
    }

    fn ask_full(&mut self, index: usize) {
        let pos = self.entries[index].pos;
        if self.shared.send_command(Command::Want { pos, full: true }) {
            self.entries[index].asked_full = true;
            self.stats.refetches += 1;
        } else {
            self.deferred = true;
        }
    }

    /// Gives `job` a free slot and a worker; false, with the work marked to be tried again, when
    /// there is no slot or the queue is full.
    fn request(&mut self, index: usize, job: &Job) -> bool {
        let Some(slot) = self.free_slots.pop() else {
            self.deferred = true;
            return false;
        };
        if !self.api.request(slot, job, clock::now_ns()) || !self.pool.submit(slot) {
            self.api.unrequest(slot);
            self.free_slots.push(slot);
            self.deferred = true;
            return false;
        }
        self.owner[slot as usize] = u32::try_from(index).expect("the window is small");
        self.entries[index].inflight =
            Some(Inflight { target: ChunkState { version: job.version, hash: job.expected_hash } });
        true
    }

    /// Takes what the workers have finished and tries again what was deferred. Bounded.
    pub fn advance(&mut self) {
        for _ in 0..COMPLETIONS_PER_PUMP {
            let Some(slot) = self.pool.next_done() else { break };
            self.complete(slot);
        }
        if std::mem::take(&mut self.deferred) {
            for index in 0..self.entries.len() {
                self.reconcile(index);
            }
        }
    }

    fn complete(&mut self, slot: u32) {
        self.api.delivered(slot);
        let index = self.owner[slot as usize] as usize;
        let job = self.api.job(slot);
        if job.kind == JobKind::Install {
            self.shared.inbox.free(job.source);
        }
        let inflight = self.entries[index].inflight.take().expect("a finished slot belonged to a job in flight");
        match self.api.state(slot) {
            SlotState::Ready => {
                match self.entries[index].resident.replace(Resident { slot, state: inflight.target }) {
                    Some(old) => self.give_back(old.slot),
                    None => self.stats.chunks_resident += 1,
                }
                if job.kind == JobKind::Edit {
                    self.stats.edits_applied += 1;
                }
            }
            outcome => {
                self.give_back(slot);
                let entry = &mut self.entries[index];
                if outcome != SlotState::Cancelled {
                    entry.needs_full = true;
                    if job.kind == JobKind::Install {
                        // What the server sent did not build: wait for its next digest to ask again,
                        // so a server at fault is not asked in a tight loop.
                        entry.server = None;
                    }
                }
            }
        }
        self.reconcile(index);
    }

    fn give_back(&mut self, slot: u32) {
        assert!(self.api.release(slot), "a slot given back had its completion delivered");
        self.owner[slot as usize] = NO_ENTRY;
        self.free_slots.push(slot);
    }

    /// Stops the session's work and waits for the workers to be done with the block, so the client
    /// may take it back. A job runs for milliseconds at most.
    pub fn end(mut self) {
        self.api.cancel_all();
        while !self.pool.is_quiet() {
            std::thread::yield_now();
        }
        for entry in &mut self.entries {
            if let Some((parcel, _)) = entry.parcel.take() {
                self.shared.inbox.free(parcel.buffer);
            }
        }
        // Parcels of jobs that finished cancelled are freed by taking their completions.
        while let Some(slot) = self.pool.next_done() {
            let job = self.api.job(slot);
            if job.kind == JobKind::Install {
                self.shared.inbox.free(job.source);
            }
        }
    }
}
