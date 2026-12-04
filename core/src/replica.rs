//! The client's copy of the world: which chunks it holds, and the work that keeps them equal to the
//! server's. The server's versioned state is the truth; edits and digests are hints about it. A
//! chunk is generated from the terrain seed when the server says it is unedited, built from an edit
//! when the edit follows the chunk held, and fetched whole otherwise, so every gap, whether a lost
//! datagram or a mismatched hash, ends in the same repair (D-X64KZJS6PXJEYSZI).
//!
//! A held chunk is drawn from a mesh of it lit by its neighbourhood (D-DN5S2O3ILYK6OQWP): it is
//! meshed once it and each of its 26 neighbours is held or not wanted, and the tops of its nine
//! chunk columns are known, and again whenever any of them changes, since light reaches across.
//! A mesh job reads its neighbours' slots, so a slot it reads is pinned: a chunk replaced under it
//! gives its slot back only when the last job reading it is done.
//!
//! Everything here runs on the API thread. The tables are sized when a session begins, which is
//! loading, not play: playing allocates nothing.

use std::collections::HashMap;

use crate::clock;
use crate::inbox::Parcel;
use crate::pages::{PageList, PagesView};
use crate::protocol::Refusal;
use crate::session::{ApiSide, ColumnJob, Job, JobKind, MeshJob, NO_SLOT, PageHeader, SlotState, Task};
use crate::shared::{Command, Event, Shared};
use crate::workers::Pool;
use crate::world::light::{NEIGHBOUR_COLUMNS, NEIGHBOURS, neighbour, neighbour_column_offset, neighbour_offset};
use crate::world::mesh::Quad;
use crate::world::store::{ChunkState, EditEvent};
use crate::world::{ChunkPos, VoxelWidth};

/// Completions taken per pump: bounded synchronous work.
const COMPLETIONS_PER_PUMP: usize = 64;
const NO_ENTRY: u32 = u32::MAX;
/// Edits of one chunk that may wait for the job in front of them. A chunk edited more often than
/// that between two jobs is fetched whole, which is the repair for any other gap too.
const QUEUED_EDITS: usize = 4;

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
    /// Chunks the server refused to serve.
    pub wants_refused: u32,
    /// Held chunks with a mesh drawn.
    pub chunks_meshed: u32,
    /// Mesh pages drawn.
    pub pages_live: u32,
}

/// The edits of one chunk that follow each other and wait for the job before them, in order.
#[derive(Clone, Copy, Default)]
struct EditQueue {
    edits: [Option<EditEvent>; QUEUED_EDITS],
    len: usize,
}

impl EditQueue {
    fn last_version(&self) -> Option<u32> {
        self.len.checked_sub(1).and_then(|last| self.edits[last]).map(|edit| edit.version)
    }

    /// False when the queue is full.
    fn push(&mut self, edit: EditEvent) -> bool {
        if self.len == QUEUED_EDITS {
            return false;
        }
        self.edits[self.len] = Some(edit);
        self.len += 1;
        true
    }

    fn first(&self) -> Option<EditEvent> {
        self.edits[0]
    }

    fn pop_first(&mut self) {
        self.edits.rotate_left(1);
        self.edits[QUEUED_EDITS - 1] = None;
        self.len = self.len.saturating_sub(1);
    }

    fn clear(&mut self) {
        *self = Self::default();
    }

    /// Forgets the edits that a chunk at `version` has already got.
    fn drop_through(&mut self, version: u32) {
        while self.first().is_some_and(|edit| edit.version <= version) {
            self.pop_first();
        }
    }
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

/// A mesh drawn: its slot, and the version of the chunk it is of.
#[derive(Clone, Copy)]
struct Mesh {
    slot: u32,
    version: u32,
}

/// Where a chunk's mesh stands.
#[derive(Default)]
struct Drawing {
    /// The mesh drawn of it.
    mesh: Option<Mesh>,
    /// The mesh slot of the job meshing it.
    job: Option<u32>,
    /// What is drawn is not the chunk and its neighbours as held.
    due: bool,
    /// The entry is in the list to be meshed.
    listed: bool,
    /// The entry is in the list of those waiting for a column's tops.
    awaits_columns: bool,
}

/// A chunk column's record: where its tops are found.
struct Column {
    x: i32,
    z: i32,
    /// Its job is queued or done; false while it waits for room in the queue.
    requested: bool,
    ready: bool,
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
    /// Edits that follow what is under way, to be built when it is done.
    queued: EditQueue,
    /// The server will not serve this chunk.
    refused: Option<Refusal>,
    /// The entries of the neighbouring chunks, by `light::neighbour`, this one's own at the
    /// centre; `NO_ENTRY` for a chunk not wanted.
    neighbours: [u32; NEIGHBOURS],
    /// The column records of the neighbouring chunk columns, by `light::neighbour_column`.
    columns: [u32; NEIGHBOUR_COLUMNS],
    drawing: Drawing,
}

impl Entry {
    /// The version the chunk will be at once everything under way, waiting or queued is done.
    fn head(&self) -> Option<u32> {
        self.queued
            .last_version()
            .or_else(|| self.parcel.map(|(_, state)| state.version))
            .or_else(|| self.inflight.map(|job| job.target.version))
            .or_else(|| self.resident.map(|held| held.state.version))
    }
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
    /// The chunk lies outside the world.
    OutOfWorld,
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
    /// How many mesh jobs read each chunk slot.
    pins: Vec<u16>,
    /// Chunk slots whose chunk was replaced while pinned, given back when the last pin goes.
    retired: Vec<bool>,
    /// The entry each mesh slot is of, while it is.
    mesh_owner: Vec<u32>,
    free_meshes: Vec<u32>,
    /// Column records, by their index, which is their record's.
    columns: Vec<Column>,
    column_of: HashMap<(i32, i32), u32>,
    /// Entries that may be due a mesh, looked at by the next advance; each at most once.
    to_mesh: Vec<u32>,
    /// The entries an advance is looking at, which were `to_mesh` when it began.
    meshing: Vec<u32>,
    /// Entries waiting for a column's tops before they can be meshed; each at most once.
    waiting_for_columns: Vec<u32>,
    pages: PageList,
    /// Some work found no slot or queue room, and is tried again at the next pump.
    deferred: bool,
    /// The session is being given back: its jobs are cancelled and nothing new starts.
    ending: bool,
    stats: MorkWorldStats,
}

/// Why a chunk is not meshed now.
enum NotMeshed {
    /// Something it waits for will list it again when it comes.
    Waiting,
    /// No mesh slot or queue room: try again at the next pump.
    NoRoom,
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
        let columns = api.column_count() as usize;
        let pages = PageList::new(api.page_count());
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
            pins: vec![0; slot_count as usize],
            retired: vec![false; slot_count as usize],
            mesh_owner: vec![NO_ENTRY; slot_count as usize],
            free_meshes: (0..slot_count).rev().collect(),
            columns: Vec::with_capacity(columns),
            column_of: HashMap::with_capacity(columns),
            to_mesh: Vec::with_capacity(resident_chunks),
            meshing: Vec::with_capacity(resident_chunks),
            waiting_for_columns: Vec::with_capacity(resident_chunks),
            pages,
            deferred: false,
            ending: false,
            stats: MorkWorldStats::default(),
        }
    }

    pub fn stats(&self) -> MorkWorldStats {
        MorkWorldStats { pages_live: u32::try_from(self.pages.live_count()).expect("pages are u32"), ..self.stats }
    }

    pub fn want(&mut self, pos: ChunkPos) -> Result<(), WantError> {
        if !pos.in_world() {
            return Err(WantError::OutOfWorld);
        }
        if self.by_pos.contains_key(&pos) {
            return Ok(());
        }
        let column_at = |c: usize| {
            let [dx, dz] = neighbour_column_offset(c);
            (pos.x + dx, pos.z + dz)
        };
        let new_columns = (0..NEIGHBOUR_COLUMNS).filter(|&c| !self.column_of.contains_key(&column_at(c))).count();
        if self.entries.len() == self.capacity || self.columns.len() + new_columns > self.api.column_count() as usize {
            return Err(WantError::Full);
        }
        if !self.shared.send_command(Command::Want { pos, full: false }) {
            return Err(WantError::QueueFull);
        }
        let index = u32::try_from(self.entries.len()).expect("the window is small");
        let mut neighbours = [NO_ENTRY; NEIGHBOURS];
        for (n, slot) in neighbours.iter_mut().enumerate() {
            let [dx, dy, dz] = neighbour_offset(n);
            if let Some(&other) = self.by_pos.get(&ChunkPos::new(pos.x + dx, pos.y + dy, pos.z + dz)) {
                // The neighbour at the opposite offset of the other is this one.
                self.entries[other].neighbours[NEIGHBOURS - 1 - n] = index;
                *slot = u32::try_from(other).expect("the window is small");
            }
        }
        neighbours[neighbour(0, 0, 0)] = index;
        let columns = std::array::from_fn(|c| self.column(column_at(c)));
        self.by_pos.insert(pos, index as usize);
        self.entries.push(Entry {
            pos,
            server: None,
            resident: None,
            inflight: None,
            parcel: None,
            needs_full: false,
            asked_full: false,
            queued: EditQueue::default(),
            refused: None,
            neighbours,
            columns,
            drawing: Drawing::default(),
        });
        self.stats.chunks_wanted += 1;
        Ok(())
    }

    /// The record of the chunk column at (`x`, `z`), made and its tops asked for if it is new.
    fn column(&mut self, (x, z): (i32, i32)) -> u32 {
        if let Some(&column) = self.column_of.get(&(x, z)) {
            return column;
        }
        let column = u32::try_from(self.columns.len()).expect("columns are u32");
        self.columns.push(Column { x, z, requested: false, ready: false });
        self.column_of.insert((x, z), column);
        self.request_column(column);
        column
    }

    fn request_column(&mut self, column: u32) {
        let record = &self.columns[column as usize];
        let job = ColumnJob { seed: self.terrain_seed, x: record.x, z: record.z };
        let task = Task::Column(column);
        if self.api.request_column(column, &job, clock::now_ns()) && self.pool.submit(task) {
            self.columns[column as usize].requested = true;
        } else {
            self.api.unrequest(task);
            self.deferred = true;
        }
    }

    /// The version of the chunk the mesh drawn of it is of, if one is.
    pub fn mesh_version(&self, pos: ChunkPos) -> Option<u32> {
        self.entries[*self.by_pos.get(&pos)?].drawing.mesh.map(|mesh| mesh.version)
    }

    /// What the client must do to its copy of the mesh pages, until it says it has.
    pub fn pages(&mut self) -> PagesView<'_> {
        self.pages.view()
    }

    pub fn pages_taken(&mut self) {
        self.pages.taken();
    }

    pub fn page_count(&self) -> u32 {
        self.api.page_count()
    }

    /// The page headers and the pages' quads, each region whole: see `ApiSide::page_regions`.
    pub fn page_regions(&self) -> (*const PageHeader, *const Quad) {
        self.api.page_regions()
    }

    /// The chunk as held, if the client holds one.
    pub fn chunk(&self, pos: ChunkPos) -> Option<ChunkView> {
        if self.ending {
            return None;
        }
        let resident = self.entries[*self.by_pos.get(&pos)?].resident?;
        Some(ChunkView { state: resident.state, data: self.api.chunk_bytes(resident.slot), width: self.api.width() })
    }

    /// Takes one event of the session's stream; others are not the replica's.
    pub fn on_event(&mut self, event: Event) {
        if self.ending {
            if let Event::ChunkState { parcel: Some(parcel), .. } = event {
                self.shared.inbox.free(parcel.buffer);
            }
            return;
        }
        match event {
            Event::ChunkState { pos, state, parcel } => self.on_chunk_state(pos, state, parcel),
            Event::Edit(edit) => self.on_edit(&edit),
            Event::Digest { pos, state } => self.on_digest(pos, state),
            Event::Refused { pos, reason } => self.on_refused(pos, reason),
            Event::Connected { .. }
            | Event::ActorsFrame { .. }
            | Event::Actor(_)
            | Event::Declined(_)
            | Event::Closed
            | Event::Failed(_) => {}
        }
    }

    fn entry_of(&self, pos: ChunkPos) -> Option<usize> {
        self.by_pos.get(&pos).copied()
    }

    fn on_refused(&mut self, pos: ChunkPos, reason: Refusal) {
        let Some(index) = self.entry_of(pos) else { return };
        let entry = &mut self.entries[index];
        entry.asked_full = false;
        if entry.refused.replace(reason).is_none() {
            self.stats.wants_refused += 1;
            // Its neighbours waited for it to arrive; they are meshed without it now.
            self.touch(index);
        }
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
        // An answer older than what is held or under way would take the chunk back in time.
        let outdated = entry.head().is_some_and(|head| state.version < head);
        if let Some(parcel) = parcel {
            if outdated {
                self.shared.inbox.free(parcel.buffer);
            } else if let Some((older, _)) = entry.parcel.replace((parcel, state)) {
                self.shared.inbox.free(older.buffer);
            }
        }
        self.reconcile(index);
    }

    /// An edit that follows the chunk's newest version is queued behind whatever is under way, and
    /// built when that is done; any other is a gap, which the server's state turns into a refetch.
    fn on_edit(&mut self, edit: &EditEvent) {
        let Some(index) = self.entry_of(edit.pos) else { return };
        let entry = &mut self.entries[index];
        let target = ChunkState { version: edit.version, hash: edit.hash };
        // A digest may have told of this version before its edit arrived; the edit still applies.
        let unseen = entry.server.is_none_or(|known| known.version <= edit.version);
        let follows = entry.head().is_some_and(|head| head + 1 == edit.version);
        // A queue that is full leaves a gap, which the state set below turns into a refetch.
        if follows && unseen {
            entry.queued.push(*edit);
        }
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
        if entry.inflight.is_some() || entry.refused.is_some() {
            return;
        }
        if entry.parcel.is_none() && self.start_queued_edit(index) {
            return;
        }
        let entry = &self.entries[index];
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

    /// Builds the first queued edit from the chunk as held; true when that is under way, or the
    /// queue still waits for a slot.
    fn start_queued_edit(&mut self, index: usize) -> bool {
        let entry = &mut self.entries[index];
        let Some(held) = entry.resident else {
            entry.queued.clear();
            return false;
        };
        entry.queued.drop_through(held.state.version);
        let Some(edit) = entry.queued.first() else { return false };
        if held.state.version + 1 != edit.version {
            // Something between was missed; the server's state will bring the whole chunk.
            entry.queued.clear();
            return false;
        }
        let job = Job {
            kind: JobKind::Edit,
            pos: edit.pos,
            seed: self.terrain_seed,
            version: edit.version,
            expected_hash: edit.hash,
            source: held.slot,
            input_len: 0,
            edit_index: edit.index,
            edit_block: edit.block,
        };
        if self.request(index, &job) {
            self.entries[index].queued.pop_first();
        }
        true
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
        if !self.api.request_chunk(slot, job, clock::now_ns()) || !self.pool.submit(Task::Chunk(slot)) {
            self.api.unrequest(Task::Chunk(slot));
            self.free_slots.push(slot);
            self.deferred = true;
            return false;
        }
        self.owner[slot as usize] = u32::try_from(index).expect("the window is small");
        self.entries[index].inflight =
            Some(Inflight { target: ChunkState { version: job.version, hash: job.expected_hash } });
        true
    }

    /// Takes what the workers have finished, meshes what is due, and tries again what was
    /// deferred. Bounded.
    pub fn advance(&mut self) {
        for _ in 0..COMPLETIONS_PER_PUMP {
            let Some(task) = self.pool.next_done() else { break };
            match task {
                Task::Chunk(slot) => self.complete(slot),
                Task::Mesh(mesh) => self.complete_mesh(mesh),
                Task::Column(column) => self.complete_column(column),
            }
        }
        if std::mem::take(&mut self.deferred) {
            for column in 0..self.columns.len() {
                if !self.columns[column].requested {
                    self.request_column(u32::try_from(column).expect("columns are u32"));
                }
            }
            for index in 0..self.entries.len() {
                self.reconcile(index);
            }
        }
        // Entries listed again while this runs wait for the next pump: a mesh slot or queue room
        // freed by a completion is the only thing that changes their answer. The two lists trade
        // places, each keeping the capacity it was made with.
        std::mem::swap(&mut self.to_mesh, &mut self.meshing);
        for at in 0..self.meshing.len() {
            let index = self.meshing[at];
            self.entries[index as usize].drawing.listed = false;
            if let Err(NotMeshed::NoRoom) = self.mesh(index as usize) {
                self.list(index);
            }
        }
        self.meshing.clear();
    }

    /// Lists an entry to be looked at for a mesh by the next advance.
    fn list(&mut self, index: u32) {
        if !std::mem::replace(&mut self.entries[index as usize].drawing.listed, true) {
            self.to_mesh.push(index);
        }
    }

    /// The chunk at `index` changed: it and each neighbour held next to it are due a new mesh.
    fn touch(&mut self, index: usize) {
        for neighbour in self.entries[index].neighbours {
            if neighbour != NO_ENTRY {
                self.entries[neighbour as usize].drawing.due = true;
                self.list(neighbour);
            }
        }
    }

    /// Meshes the chunk if it is due one and all it is lit from is there.
    fn mesh(&mut self, index: usize) -> Result<(), NotMeshed> {
        let entry = &self.entries[index];
        let Some(held) = entry.resident.filter(|_| entry.drawing.due && entry.drawing.job.is_none()) else {
            return Err(NotMeshed::Waiting);
        };
        let arriving = entry.neighbours.iter().any(|&n| {
            n != NO_ENTRY && {
                let neighbour = &self.entries[n as usize];
                neighbour.resident.is_none() && neighbour.refused.is_none()
            }
        });
        if arriving {
            return Err(NotMeshed::Waiting);
        }
        if entry.columns.iter().any(|&column| !self.columns[column as usize].ready) {
            if !std::mem::replace(&mut self.entries[index].drawing.awaits_columns, true) {
                self.waiting_for_columns.push(u32::try_from(index).expect("the window is small"));
            }
            return Err(NotMeshed::Waiting);
        }
        let sources = entry.neighbours.map(|n| {
            (n != NO_ENTRY).then(|| self.entries[n as usize].resident).flatten().map_or(NO_SLOT, |held| held.slot)
        });
        let job = MeshJob { pos: entry.pos, version: held.state.version, sources, columns: entry.columns };
        let Some(mesh) = self.free_meshes.pop() else { return Err(NotMeshed::NoRoom) };
        if !self.api.request_mesh(mesh, &job, clock::now_ns()) || !self.pool.submit(Task::Mesh(mesh)) {
            self.api.unrequest(Task::Mesh(mesh));
            self.free_meshes.push(mesh);
            return Err(NotMeshed::NoRoom);
        }
        for source in sources.into_iter().filter(|&source| source != NO_SLOT) {
            self.pins[source as usize] += 1;
        }
        self.mesh_owner[mesh as usize] = u32::try_from(index).expect("the window is small");
        let drawing = &mut self.entries[index].drawing;
        (drawing.job, drawing.due) = (Some(mesh), false);
        Ok(())
    }

    fn complete_mesh(&mut self, mesh: u32) {
        let task = Task::Mesh(mesh);
        self.api.delivered(task);
        let index = std::mem::replace(&mut self.mesh_owner[mesh as usize], NO_ENTRY) as usize;
        let job = self.api.mesh_job(mesh);
        for source in job.sources.into_iter().filter(|&source| source != NO_SLOT) {
            self.pins[source as usize] -= 1;
            if self.pins[source as usize] == 0 && std::mem::take(&mut self.retired[source as usize]) {
                self.give_back(source);
            }
        }
        self.entries[index].drawing.job = None;
        if self.api.state(task) == SlotState::Ready {
            self.pages.show(self.api.page_chain(self.api.mesh(mesh).first_page));
            match self.entries[index].drawing.mesh.replace(Mesh { slot: mesh, version: job.version }) {
                Some(old) => self.retire_mesh(old.slot),
                None => self.stats.chunks_meshed += 1,
            }
        } else {
            // Out of pages, which the workers count: the chunk keeps what it had until it changes.
            assert!(self.api.release(task), "a mesh slot given back had its completion delivered");
            self.free_meshes.push(mesh);
        }
        if self.entries[index].drawing.due {
            self.list(u32::try_from(index).expect("the window is small"));
        }
    }

    fn retire_mesh(&mut self, mesh: u32) {
        let first_page = self.api.mesh(mesh).first_page;
        self.pages.hide(self.api.page_chain(first_page));
        self.api.free_pages(first_page);
        assert!(self.api.release(Task::Mesh(mesh)), "a mesh slot given back had its completion delivered");
        self.free_meshes.push(mesh);
    }

    fn complete_column(&mut self, column: u32) {
        let task = Task::Column(column);
        self.api.delivered(task);
        if self.api.state(task) == SlotState::Ready {
            self.columns[column as usize].ready = true;
            // Drained in place, keeping its capacity: listing an entry never adds to it.
            for at in 0..self.waiting_for_columns.len() {
                let index = self.waiting_for_columns[at];
                self.entries[index as usize].drawing.awaits_columns = false;
                self.list(index);
            }
            self.waiting_for_columns.clear();
        }
    }

    fn complete(&mut self, slot: u32) {
        self.api.delivered(Task::Chunk(slot));
        let index = self.owner[slot as usize] as usize;
        let job = self.api.job(slot);
        if job.kind == JobKind::Install {
            self.shared.inbox.free(job.source);
        }
        let inflight = self.entries[index].inflight.take().expect("a finished slot belonged to a job in flight");
        match self.api.state(Task::Chunk(slot)) {
            SlotState::Ready => {
                match self.entries[index].resident.replace(Resident { slot, state: inflight.target }) {
                    Some(old) => self.retire(old.slot),
                    None => self.stats.chunks_resident += 1,
                }
                if job.kind == JobKind::Edit {
                    self.stats.edits_applied += 1;
                }
                self.touch(index);
            }
            outcome => {
                self.give_back(slot);
                let entry = &mut self.entries[index];
                entry.queued.clear();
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

    /// Gives back the slot of a chunk replaced, once no mesh job reads it.
    fn retire(&mut self, slot: u32) {
        if self.pins[slot as usize] == 0 {
            self.give_back(slot);
        } else {
            self.retired[slot as usize] = true;
        }
    }

    fn give_back(&mut self, slot: u32) {
        assert!(self.api.release(Task::Chunk(slot)), "a slot given back had its completion delivered");
        self.owner[slot as usize] = NO_ENTRY;
        self.free_slots.push(slot);
    }

    /// Stops the session's work, without waiting for it: the workers cancel what they hold within
    /// a job, and `finish_end` says when they are done with the block (D-AHGQ7ATNXARUGNTS).
    pub fn begin_end(&mut self) {
        if !self.ending {
            self.ending = true;
            self.api.cancel_all();
        }
    }

    pub fn is_ending(&self) -> bool {
        self.ending
    }

    /// True once every worker is done with the session's block, which the client may then take
    /// back; the inbox buffers the session held are free again by then. Call until true.
    pub fn finish_end(&mut self) -> bool {
        if !self.pool.is_quiet() {
            return false;
        }
        for entry in &mut self.entries {
            if let Some((parcel, _)) = entry.parcel.take() {
                self.shared.inbox.free(parcel.buffer);
            }
        }
        // Parcels of jobs that finished are freed by taking their completions.
        while let Some(task) = self.pool.next_done() {
            if let Task::Chunk(slot) = task {
                let job = self.api.job(slot);
                if job.kind == JobKind::Install {
                    self.shared.inbox.free(job.source);
                }
            }
        }
        true
    }
}
