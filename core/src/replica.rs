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
//! The tops come from the server too: the heights its edits made of them are versioned state of
//! each chunk column, held and repaired like a chunk's, and laid over the seed's tops by a worker
//! (`world::sky`). A column's tops are found again only when no mesh job reads them, and what
//! changed in them, a range of heights, says which held chunks are lit differently and so due a
//! new mesh: a roof above everything the client holds darkens what lies below it.
//!
//! Everything here runs on the API thread. The tables are sized when a session begins, which is
//! loading, not play: playing allocates nothing.

use std::collections::HashMap;

use crate::clock;
use crate::inbox::Parcel;
use crate::pages::{PageList, PagesView};
use crate::protocol::Refusal;
use crate::session::{
    ApiSide, ColumnJob, ColumnMode, Job, JobKind, MeshJob, NO_SLOT, PageHeader, SlotState, Task, TopsChanged,
};
use crate::shared::{Command, Event, Shared};
use crate::workers::Pool;
use crate::world::coords::{AREA, SHIFT};
use crate::world::light::{
    MAX_LIGHT, NEIGHBOUR_COLUMNS, NEIGHBOURS, NO_TOP, neighbour, neighbour_column_offset, neighbour_offset,
};
use crate::world::mesh::Quad;
use crate::world::sky::{ColumnEdit, ColumnState, Heights, SEEDED, decode_heights, heights_hash};
use crate::world::store::{ChunkState, EditEvent};
use crate::world::{ChunkPos, ColumnPos, VoxelWidth};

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
    /// Chunk columns whose heights the client holds as the server told them.
    pub columns_held: u32,
    /// Changes of a height applied to a held column without fetching it again.
    pub column_edits_applied: u64,
    /// Columns asked for again after the first time: a gap in the changes, or a digest that differed.
    pub column_refetches: u64,
    /// Columns the server refused to serve.
    pub columns_refused: u32,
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

/// Where a column's heights are in being fetched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fetch {
    Idle,
    /// A `WantColumn` has been sent and not answered.
    Asked,
    /// The answer did not come out as the state it named: the next digest of the column says to ask
    /// again, so a server at fault is not asked in a tight loop.
    Failed,
    /// The server will not serve this column; its tops are the seed's.
    Refused,
}

/// A chunk column's record: its heights as the server has them, and where its tops are found.
struct Column {
    pos: ColumnPos,
    /// The newest state the server has told this client of.
    server: Option<ColumnState>,
    /// The state of the heights the client holds; `None` until the server's answer is taken.
    held: Option<ColumnState>,
    fetch: Fetch,
    /// The heights are not what the tops show, and how the tops are found anew.
    pending: Option<ColumnMode>,
    /// A job is finding the tops.
    inflight: bool,
    /// The tops have been found once, so a job may start from them.
    topped: bool,
    /// Mesh jobs reading the tops, which a job finding them anew must not overlap.
    pins: u16,
}

impl Column {
    fn new(pos: ColumnPos) -> Self {
        Self {
            pos,
            server: None,
            held: None,
            fetch: Fetch::Idle,
            pending: None,
            inflight: false,
            topped: false,
            pins: 0,
        }
    }

    /// The tops show the heights, so a chunk lit from them may be meshed.
    fn is_lit(&self) -> bool {
        self.topped && self.pending.is_none() && !self.inflight
    }

    /// Says the heights changed, and how the tops are found from them: a full answer may undo
    /// what the edits had set, an edit only sets a height.
    fn heights_changed(&mut self, mode: ColumnMode) {
        self.pending = Some(match (self.pending, mode) {
            (Some(ColumnMode::Fresh), _) | (_, ColumnMode::Fresh) => ColumnMode::Fresh,
            (Some(ColumnMode::Reseed), _) | (_, ColumnMode::Reseed) => ColumnMode::Reseed,
            _ => ColumnMode::Edit,
        });
    }

    /// The server's state is not what is held.
    fn is_behind(&self) -> bool {
        match (self.held, self.server) {
            (None, _) => self.fetch != Fetch::Refused,
            (Some(held), Some(server)) => {
                server.version > held.version || (server.version == held.version && server.hash != held.hash)
            }
            (Some(_), None) => false,
        }
    }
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
    column_of: HashMap<ColumnPos, u32>,
    /// The heights the server's edits made of each column's tops, by the column's index; the
    /// copy that is the replica's own, which a job is given a copy of when it is requested.
    heights: Vec<Heights>,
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
            heights: vec![[SEEDED; AREA]; columns],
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
            ColumnPos::new(pos.x + dx, pos.z + dz)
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

    /// The record of the chunk column at `pos`, made and its heights asked for if it is new.
    fn column(&mut self, pos: ColumnPos) -> u32 {
        if let Some(&column) = self.column_of.get(&pos) {
            return column;
        }
        let column = u32::try_from(self.columns.len()).expect("columns are u32");
        self.columns.push(Column::new(pos));
        self.column_of.insert(pos, column);
        self.reconcile_column(column as usize);
        column
    }

    /// Asks the server for the column again, or for the first time, when it is not as the server has it.
    fn reconcile_column(&mut self, index: usize) {
        let column = &self.columns[index];
        if column.fetch != Fetch::Idle || !column.is_behind() {
            return;
        }
        if self.shared.send_command(Command::WantColumn(column.pos)) {
            let column = &mut self.columns[index];
            column.fetch = Fetch::Asked;
            if column.held.is_some() {
                self.stats.column_refetches += 1;
            }
        } else {
            self.deferred = true;
        }
    }

    /// Starts finding the column's tops anew, if the heights changed and nothing reads or writes them.
    fn retop(&mut self, index: usize) {
        let column = &self.columns[index];
        let Some(pending) = column.pending.filter(|_| !column.inflight && column.pins == 0) else { return };
        let mode = if column.topped { pending } else { ColumnMode::Fresh };
        let job = ColumnJob { seed: self.terrain_seed, x: column.pos.x, z: column.pos.z, mode };
        let record = u32::try_from(index).expect("columns are u32");
        let task = Task::Column(record);
        if self.api.request_column(record, &job, &self.heights[index], clock::now_ns()) && self.pool.submit(task) {
            let column = &mut self.columns[index];
            (column.pending, column.inflight) = (None, true);
        } else {
            self.api.unrequest(task);
            self.deferred = true;
        }
    }

    /// The state of the column's heights as held, once the server's answer for them is taken.
    pub fn column_state(&self, pos: ColumnPos) -> Option<ColumnState> {
        self.columns[self.column_index(pos)?].held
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
            if let Some(parcel) = event.parcel() {
                self.shared.inbox.free(parcel.buffer);
            }
            return;
        }
        match event {
            Event::ChunkState { pos, state, parcel } => self.on_chunk_state(pos, state, parcel),
            Event::Edit(edit) => self.on_edit(&edit),
            Event::Digest { pos, state } => self.on_digest(pos, state),
            Event::Refused { pos, reason } => self.on_refused(pos, reason),
            Event::ColumnState { column, state, parcel } => self.on_column_state(column, state, parcel),
            Event::ColumnEdit(edit) => self.on_column_edit(&edit),
            Event::ColumnDigest { column, state } => self.on_column_digest(column, state),
            Event::ColumnRefused { column, .. } => self.on_column_refused(column),
            Event::Connected { .. }
            | Event::ActorsFrame { .. }
            | Event::Actor(_)
            | Event::Declined(_)
            | Event::Closed
            | Event::Failed(_) => {}
        }
    }

    fn column_index(&self, pos: ColumnPos) -> Option<usize> {
        self.column_of.get(&pos).map(|&column| column as usize)
    }

    fn on_column_refused(&mut self, pos: ColumnPos) {
        let Some(index) = self.column_index(pos) else { return };
        let column = &mut self.columns[index];
        if std::mem::replace(&mut column.fetch, Fetch::Refused) != Fetch::Refused {
            self.stats.columns_refused += 1;
            // What the server will not say is taken as open sky: the seed's tops could be darker than
            // the sim's where edits lowered them, and a client never draws darker than the sim.
            self.heights[index] = [NO_TOP; AREA];
            column.heights_changed(ColumnMode::Reseed);
            self.retop(index);
        }
    }

    /// Takes the server's answer: the heights it sent, which replace what is held unless that is
    /// newer, and which must be the state it said they are.
    fn on_column_state(&mut self, pos: ColumnPos, state: ColumnState, parcel: Option<Parcel>) {
        let mut sent = [SEEDED; AREA];
        let decoded =
            parcel.map_or(Ok(()), |parcel| self.shared.inbox.consume(parcel, |bytes| decode_heights(bytes, &mut sent)));
        let Some(index) = self.column_index(pos) else { return };
        let column = &mut self.columns[index];
        let genuine = decoded.is_ok() && (state.version == 0 || heights_hash(&sent) == state.hash);
        column.fetch = if genuine { Fetch::Idle } else { Fetch::Failed };
        if genuine && column.server.is_none_or(|known| state.version >= known.version) {
            column.server = Some(state);
        }
        // An answer older than what is held would take the heights back in time; one of the same
        // version with another hash is the server's word against ours.
        if genuine && column.held.is_none_or(|held| state.version >= held.version && state != held) {
            if column.held.replace(state).is_none() {
                self.stats.columns_held += 1;
            }
            self.heights[index] = sent;
            column.heights_changed(ColumnMode::Reseed);
            self.retop(index);
        }
        self.reconcile_column(index);
    }

    /// A change that follows the heights held is applied at once; any other is a gap, which the
    /// server's state turns into a fetch of the column.
    fn on_column_edit(&mut self, edit: &ColumnEdit) {
        let Some(index) = self.column_index(edit.column) else { return };
        let column = &mut self.columns[index];
        let target = ColumnState { version: edit.version, hash: edit.hash };
        if column.server.is_none_or(|known| target.version > known.version) {
            column.server = Some(target);
        }
        if column.held.is_some_and(|held| held.version + 1 == edit.version) {
            let heights = &mut self.heights[index];
            let before = std::mem::replace(&mut heights[usize::from(edit.index)], edit.top);
            if heights_hash(heights) == edit.hash {
                column.held = Some(target);
                column.heights_changed(ColumnMode::Edit);
                self.stats.column_edits_applied += 1;
                self.retop(index);
            } else {
                heights[usize::from(edit.index)] = before;
            }
        }
        self.reconcile_column(index);
    }

    fn on_column_digest(&mut self, pos: ColumnPos, state: ColumnState) {
        let Some(index) = self.column_index(pos) else { return };
        let column = &mut self.columns[index];
        if column.fetch == Fetch::Failed {
            column.fetch = Fetch::Idle;
        }
        let same_version_apart =
            column.held.is_some_and(|held| held.version == state.version && held.hash != state.hash);
        if column.server.is_none_or(|known| state.version > known.version) || same_version_apart {
            column.server = Some(state);
        }
        self.reconcile_column(index);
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
                self.reconcile_column(column);
                self.retop(column);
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
        if entry.columns.iter().any(|&column| !self.columns[column as usize].is_lit()) {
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
        for column in job.columns {
            self.columns[column as usize].pins += 1;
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
        for column in job.columns {
            self.columns[column as usize].pins -= 1;
            // The heights may have changed while the tops were being read.
            self.retop(column as usize);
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
        let ready = self.api.state(task) == SlotState::Ready;
        let changed = self.api.column_changed(column);
        assert!(self.api.release(task), "a column record given back had its completion delivered");
        let record = &mut self.columns[column as usize];
        record.inflight = false;
        if !ready {
            // Cancelled with the session: nothing more is found.
            return;
        }
        record.topped = true;
        self.relight(column, changed);
        // Drained in place, keeping its capacity: listing an entry never adds to it.
        for at in 0..self.waiting_for_columns.len() {
            let index = self.waiting_for_columns[at];
            self.entries[index as usize].drawing.awaits_columns = false;
            self.list(index);
        }
        self.waiting_for_columns.clear();
        // More may have changed while the job ran.
        self.retop(column as usize);
    }

    /// The tops of a column moved among the heights `changed`: the held chunks it lights are due
    /// a new mesh if light from a moved top can reach them, which it does for as far as it floods.
    fn relight(&mut self, column: u32, changed: TopsChanged) {
        if changed.is_none() {
            return;
        }
        let reach = i32::from(MAX_LIGHT);
        let (low, high) = (changed.lowest.saturating_sub(reach), changed.highest.saturating_add(reach));
        for index in 0..self.entries.len() {
            let entry = &self.entries[index];
            let (bottom, top) = (entry.pos.y << SHIFT, (entry.pos.y << SHIFT) + ((1 << SHIFT) - 1));
            if entry.resident.is_some() && entry.columns.contains(&column) && top >= low && bottom <= high {
                self.entries[index].drawing.due = true;
                self.list(u32::try_from(index).expect("the window is small"));
            }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::announcement::MorkAnnouncement;
    use crate::session::{BLOCK_ALIGNMENT, MorkSessionSpec, Session, footprint};
    use crate::world::block::MorkBlockTable;
    use crate::world::sky::encode_heights;
    use std::alloc::{Layout, alloc_zeroed};

    const SPEC: MorkSessionSpec =
        MorkSessionSpec { resident_chunks: 12, spare_slots: 1, actors: 0, columns: 40, mesh_pages: 8 };
    const HOME: ColumnPos = ColumnPos::new(0, 0);

    /// A replica over a session of its own and no workers: what it asks for it is not given, so
    /// each test says what the server answered. The block and the shared state live for the process.
    #[allow(unsafe_code)]
    fn replica() -> Replica {
        let announcement = MorkAnnouncement { block_kinds: 9, ..MorkAnnouncement::default() };
        let size = footprint(&SPEC, &announcement).expect("accepted");
        let memory = Layout::from_size_align(size, BLOCK_ALIGNMENT).expect("a layout");
        // SAFETY: a non-zero size.
        let block = unsafe { alloc_zeroed(memory) };
        // SAFETY: the block is `size` bytes, aligned, and never freed.
        let session = unsafe { Session::init(block, size, &SPEC, &announcement, &MorkBlockTable::default()) };
        // SAFETY: the one handle, and the block outlives it.
        let api = unsafe { ApiSide::new(session.expect("fits")) };
        let (shared, pool) = (Box::leak(Box::new(Shared::new())), Box::leak(Box::new(Pool::new())));
        Replica::new(shared, pool, api, 1, SPEC.resident_chunks as usize)
    }

    /// A replica that wants the chunk at the home column's origin, and so every column around it.
    fn wanting() -> Replica {
        let mut replica = replica();
        replica.want(ChunkPos::new(0, 0, 0)).expect("room");
        replica
    }

    fn roofed(height: i32) -> Heights {
        let mut heights = [SEEDED; AREA];
        heights[5] = height;
        heights
    }

    fn state_of(version: u32, heights: &Heights) -> ColumnState {
        ColumnState { version, hash: heights_hash(heights) }
    }

    /// The server's answer for the home column holding `heights` at `version`.
    fn answer(replica: &mut Replica, version: u32, heights: &Heights) {
        let mut bytes = Vec::new();
        encode_heights(heights, &mut bytes);
        let parcel = replica.shared.inbox.put(&bytes).expect("a free buffer");
        replica.on_event(Event::ColumnState { column: HOME, state: state_of(version, heights), parcel: Some(parcel) });
    }

    /// The change that makes the home column's height at `index` what `heights` has it.
    fn edit(version: u32, heights: &Heights, index: u8) -> ColumnEdit {
        ColumnEdit { column: HOME, version, index, top: heights[usize::from(index)], hash: heights_hash(heights) }
    }

    fn home(replica: &Replica) -> &Column {
        &replica.columns[replica.column_index(HOME).expect("wanted")]
    }

    fn home_height(replica: &Replica) -> i32 {
        replica.heights[replica.column_index(HOME).expect("wanted")][5]
    }

    #[test]
    fn a_column_is_asked_for_once_it_is_wanted() {
        let replica = wanting();
        assert_eq!(replica.columns.len(), NEIGHBOUR_COLUMNS);
        assert!(replica.columns.iter().all(|column| column.fetch == Fetch::Asked));
    }

    #[test]
    fn a_change_that_follows_the_heights_held_is_applied_at_once() {
        let mut replica = wanting();
        answer(&mut replica, 1, &roofed(40));
        assert_eq!(home(&replica).held, Some(state_of(1, &roofed(40))));
        replica.on_column_edit(&edit(2, &roofed(60), 5));
        assert_eq!(replica.column_state(HOME), Some(state_of(2, &roofed(60))));
        assert_eq!(replica.stats().column_edits_applied, 1);
        assert_eq!(home(&replica).pending, Some(ColumnMode::Edit), "an edit only sets a height");
    }

    #[test]
    fn a_change_that_does_not_come_out_as_said_is_not_applied() {
        let mut replica = wanting();
        answer(&mut replica, 1, &roofed(40));
        replica.on_column_edit(&edit(2, &roofed(60), 6));
        assert_eq!(replica.stats().column_edits_applied, 0);
        assert_eq!(replica.column_state(HOME).map(|state| state.version), Some(1));
        assert_eq!(home(&replica).fetch, Fetch::Asked, "the server's state is ahead, so the column is fetched");
    }

    #[test]
    fn a_gap_in_the_changes_is_repaired_by_fetching_the_column() {
        let mut replica = wanting();
        answer(&mut replica, 1, &roofed(40));
        replica.on_column_edit(&edit(3, &roofed(60), 5));
        assert_eq!(replica.stats().column_edits_applied, 0);
        assert_eq!(replica.column_state(HOME).map(|state| state.version), Some(1));
        assert_eq!((home(&replica).fetch, replica.stats().column_refetches), (Fetch::Asked, 1));
        answer(&mut replica, 3, &roofed(60));
        assert_eq!(replica.column_state(HOME).map(|state| state.version), Some(3));
        assert_eq!(home(&replica).fetch, Fetch::Idle);
    }

    #[test]
    fn a_change_no_newer_than_what_is_held_is_dropped() {
        let mut replica = wanting();
        answer(&mut replica, 2, &roofed(60));
        replica.on_column_edit(&edit(2, &roofed(40), 5));
        replica.on_column_edit(&edit(1, &roofed(40), 5));
        assert_eq!(replica.stats().column_edits_applied, 0);
        assert_eq!(home_height(&replica), 60);
        assert_eq!(home(&replica).server.map(|state| state.version), Some(2));
    }

    #[test]
    fn an_answer_older_than_what_is_held_does_not_take_the_heights_back() {
        let mut replica = wanting();
        answer(&mut replica, 2, &roofed(60));
        answer(&mut replica, 1, &roofed(40));
        assert_eq!(replica.column_state(HOME).map(|state| state.version), Some(2));
        assert_eq!(home_height(&replica), 60);
    }

    #[test]
    fn an_answer_that_is_not_the_state_it_names_is_not_taken_and_waits_for_the_next_digest() {
        let mut replica = wanting();
        let mut bytes = Vec::new();
        encode_heights(&roofed(40), &mut bytes);
        let parcel = replica.shared.inbox.put(&bytes).expect("a free buffer");
        let state = ColumnState { version: 1, hash: 0 };
        replica.on_event(Event::ColumnState { column: HOME, state, parcel: Some(parcel) });
        assert_eq!(replica.column_state(HOME), None);
        assert_eq!(home(&replica).fetch, Fetch::Failed, "a server at fault is not asked in a tight loop");
        replica.on_event(Event::ColumnDigest { column: HOME, state: state_of(1, &roofed(40)) });
        assert_eq!(home(&replica).fetch, Fetch::Asked);
    }

    #[test]
    fn the_same_version_with_another_hash_is_the_servers_word_against_ours() {
        let mut replica = wanting();
        answer(&mut replica, 2, &roofed(60));
        replica.on_event(Event::ColumnDigest { column: HOME, state: state_of(2, &roofed(40)) });
        assert_eq!((home(&replica).fetch, replica.stats().column_refetches), (Fetch::Asked, 1));
        answer(&mut replica, 2, &roofed(40));
        assert_eq!(replica.column_state(HOME), Some(state_of(2, &roofed(40))));
        assert_eq!(home_height(&replica), 40);
    }

    #[test]
    fn a_refused_column_is_taken_as_open_sky() {
        let mut replica = wanting();
        replica.on_event(Event::ColumnRefused { column: HOME, reason: Refusal::TooManyFollowed });
        assert_eq!(replica.stats().columns_refused, 1);
        assert_eq!(home_height(&replica), NO_TOP);
        assert_eq!(home(&replica).fetch, Fetch::Refused);
    }

    /// Makes the chunks at (`x`, each of `ys`, `z`) held, with no mesh due.
    fn hold(replica: &mut Replica, x: i32, z: i32, ys: &[i32]) {
        for &y in ys {
            let pos = ChunkPos::new(x, y, z);
            replica.want(pos).expect("room");
            let index = replica.entry_of(pos).expect("wanted");
            replica.entries[index].resident = Some(Resident { slot: 0, state: ChunkState { version: 0, hash: 0 } });
            replica.entries[index].drawing.due = false;
        }
    }

    fn due(replica: &Replica) -> Vec<ChunkPos> {
        let mut due: Vec<_> = replica.entries.iter().filter(|e| e.drawing.due).map(|e| e.pos).collect();
        due.sort();
        due
    }

    #[test]
    fn only_the_chunks_light_can_reach_from_a_moved_top_are_meshed_again() {
        let mut replica = replica();
        hold(&mut replica, 0, 0, &[-1, 0, 1, 2, 3, 4]);
        hold(&mut replica, 5, 5, &[2]);
        let column = replica.column_of[&HOME];
        // A top at voxel 40 lights what lies within 15 voxels of it: voxels 25 to 55, which is chunks 1 to 3.
        replica.relight(column, TopsChanged { lowest: 40, highest: 40 });
        let expected: Vec<_> = (1..=3).map(|y| ChunkPos::new(0, y, 0)).collect();
        assert_eq!(due(&replica), expected);
    }

    #[test]
    fn the_chunks_of_the_columns_around_are_meshed_again_and_those_further_away_are_not() {
        let mut replica = replica();
        // Chunks read the tops of their own column and the eight around it.
        for (x, z) in [(0, 0), (1, 0), (-1, -1), (2, 0), (0, 2)] {
            hold(&mut replica, x, z, &[2]);
        }
        let column = replica.column_of[&HOME];
        replica.relight(column, TopsChanged { lowest: 40, highest: 40 });
        assert_eq!(due(&replica), [ChunkPos::new(-1, 2, -1), ChunkPos::new(0, 2, 0), ChunkPos::new(1, 2, 0)]);
    }

    #[test]
    fn a_range_of_moved_tops_reaches_as_far_either_way_as_light_floods() {
        let mut replica = replica();
        hold(&mut replica, 0, 0, &[-2, -1, 0, 1, 2, 3, 4, 5]);
        let column = replica.column_of[&HOME];
        // Voxels 15 to 48 moved: light from them reaches voxels 0 to 63, which is chunks 0 to 3.
        replica.relight(column, TopsChanged { lowest: 15, highest: 48 });
        let expected: Vec<_> = (0..=3).map(|y| ChunkPos::new(0, y, 0)).collect();
        assert_eq!(due(&replica), expected);
    }

    #[test]
    fn tops_that_did_not_move_remesh_nothing() {
        let mut replica = replica();
        hold(&mut replica, 0, 0, &[0, 1, 2]);
        let column = replica.column_of[&HOME];
        replica.relight(column, TopsChanged::NONE);
        assert_eq!(due(&replica), []);
    }
}
