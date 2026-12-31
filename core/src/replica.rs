//! The client's copy of the world: which chunks it holds, and the work that keeps them equal to the
//! server's. The server's versioned state is the truth; edits and digests are hints about it. A
//! chunk is generated from the terrain seed when the server says it is unedited, built from an edit
//! when the edit follows the chunk held, and fetched whole otherwise, so every gap, whether a lost
//! datagram or a mismatched hash, ends in the same repair (D-X64KZJS6PXJEYSZI).
//!
//! A held chunk is drawn from a mesh of it lit by its neighbourhood (D-DN5S2O3ILYK6OQWP): it is
//! meshed once it and each of its 26 neighbours is held, refused or not wanted, and the tops of its
//! nine chunk columns are known, and again whenever any of them changes, since light reaches across.
//! A mesh job reads its neighbours' slots, so a slot it reads is pinned: a chunk replaced under it
//! gives its slot back only when the last job reading it is done.
//!
//! The tops come from the server too: the heights its edits made of them are versioned state of
//! each chunk column, held and repaired like a chunk's, and laid over the seed's tops by a worker
//! (`world::sky`). A column's tops are found again only when no mesh job reads them, and what
//! changed in them, a range of heights, says which held chunks are lit differently and so due a
//! new mesh: a roof above everything the client holds darkens what lies below it.
//!
//! What the client holds of the world is its held volume, and no more: a chunk it lets go gives its
//! slot, its mesh pages and its part in the columns back, and the server is told, so that it
//! follows the chunk no longer. A job under way for something let go is an
//! orphan: it is told not to bother, and its completion only gives back what it held. The held
//! volume follows where the client looks from: the chunks around that are wanted nearest first, and
//! when there is no room for one, the chunk farthest outside the view distance is let go. Room
//! beyond the view distance is therefore chunks kept behind, which a client that turns back finds
//! still held.
//!
//! The light slots of the actors told of are lit from what the replica holds too (`lights`).
//!
//! Everything here runs on the API thread. The tables are laid in the session block when a
//! session begins (D-VJ4AJBXXRDPTBKNA), which is loading, not play: playing allocates nothing.

use std::ops::RangeInclusive;
use std::time::Duration;

mod beams;
mod check;
mod collision;
#[cfg(test)]
mod crack_tests;
mod glow;
mod lights;
mod queue;
mod shade;
mod shown;
#[cfg(test)]
mod square_waits;
mod squares;
pub use beams::{BeamBox, BeamLight, BeamView};
pub use check::{
    ACTOR_SAMPLE, BadSamples, COARSE_SAMPLE, GROUND_LEANS, LightCheck, MorkLightCheck, MorkLightFrame, MorkLightSample,
    PLANT_SAMPLE, SLANT_SAMPLE, SLOPE_SAMPLE, TRIM_FACING, TRIM_SAMPLE,
};
pub(crate) use collision::ChunkCollision;
pub use collision::{ChunkHeld, Collision};
pub use lights::{Carried, LightSlotView, LitActor};
use queue::{EditPool, EditQueue, LOOSE_EDITS, LooseEdits, POOLED_EDITS, Queued};
pub use shade::{MAX_SHADE_AGE_PUMPS, ShadeBufferTooSmall, ShadeMode, ShadePackInput};
#[cfg(any(test, feature = "test-hooks"))]
pub use shown::DrawnChecks;
use shown::{BuildingPhase, NO_SHOWN, ShownState};

use crate::actors::arena::{Arena, Full};
use crate::clock;
use crate::content::{MAX_HELD_CHANGES_PER_PUMP, MAX_PREDICTED_BUILDS, MorkPumpLimits, RAMPS_OPEN};
use crate::cracks::{AsOf, Crack, CrackTable};
use crate::inbox::Parcel;
use crate::metrics::Histogram;
use crate::pages::{PageList, PagesView};
use crate::predict::Builds;
use crate::protocol::{
    ChunkEntry, ChunkSection, ColumnSection, DamageWord, EditsRecord, MAX_SECTION_EDITS, PlantSection, PlantWord,
    Refusal, fold_check,
};
use crate::session::{
    ApiSide, ColumnJob, ColumnMode, EDIT_RECORDS, Job, JobKind, LIGHT_SLOTS, MAX_RUN_EDITS, MeshJob, MorkSessionSpec,
    NO_SLOT, OverlayVoxel, PageHeader, SlotState, SquareSource, Task, TopsChanged,
};
use crate::shared::{Command, Event, Shared};
use crate::stack::{Stack, Worklist};
use crate::workers::Pool;
use crate::world::block::AIR;
use crate::world::coords::{AREA, SHIFT};
use crate::world::light::{
    MAX_LIGHT, NEIGHBOUR_COLUMNS, NEIGHBOURS, NO_TOP, neighbour, neighbour_column_offset, neighbour_offset,
};
use crate::world::map::SQUARE;
use crate::world::mesh::{COARSE_LEVELS, Quad};
use crate::world::plants::PlantId;
#[cfg(test)]
use crate::world::sky::heights_hash;
use crate::world::sky::{ColumnState, Heights, SEEDED, column_hash, decode_column_payload};
use crate::world::store::ChunkState;
use crate::world::table::{self, PosTable};
use crate::world::voxel::Voxel;
use crate::world::{ChunkPos, ColumnPos, VoxelPos};

const NO_ENTRY: u32 = u32::MAX;
const DIRTY_PLANT_COLUMNS: usize = 64;
const _: () = assert!(MAX_SECTION_EDITS <= MAX_RUN_EDITS, "one job builds a whole section");

/// The server's word on a chunk or a column, as the replica keeps it: the version, and the hash
/// folded (`fold_check`), which is all an `Edits` says of it. Answers and digests carry the hash
/// whole, and are folded as they are taken into a word; the hash of a chunk nobody has edited is
/// kept beside it (`Entry::generated_hash`), since the chunk this client generates is held to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Word {
    version: u32,
    check: u32,
}

impl Word {
    const fn of(version: u32, hash: u64) -> Self {
        Self { version, check: fold_check(hash) }
    }

    /// The word of a digest of `hash` at the version held with `held`, the two hashes compared
    /// whole: where they differ the word matches nothing held, though the folds may collide.
    const fn against(version: u32, hash: u64, held: u64) -> Self {
        let word = Self::of(version, hash);
        if hash != held && word.check == fold_check(held) { Self { check: !word.check, ..word } } else { word }
    }
}

impl From<ChunkState> for Word {
    fn from(state: ChunkState) -> Self {
        Self::of(state.version, state.hash)
    }
}

/// The section of an `Edits` being heard: its head and the entries so far. It is acted on once it
/// has them all, so that no job, and nothing read, ever sees a part of one.
#[derive(Clone, Copy)]
enum Staged {
    Nothing,
    Chunk { section: ChunkSection, len: usize, entries: [(u16, Voxel); MAX_SECTION_EDITS] },
    Column { section: ColumnSection, len: usize, entries: [(u8, i32); MAX_SECTION_EDITS] },
}
/// What the replica holds now, and what it has done, cumulative over the session.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MorkWorldStats {
    /// Chunks the client wants now.
    pub chunks_wanted: u32,
    /// Chunks whose current state the client holds.
    pub chunks_resident: u32,
    /// Times a chunk not held has come to be held since the session began: it never falls, so it tells that
    /// chunks arrive while as many are let go. A newer version of a held chunk does not count.
    pub chunks_taken_in: u64,
    /// Chunks of the world within the view distance of the chunk the client looks from, how many
    /// of them it holds, and how many it has a mesh of as it holds them: all equal once all within
    /// the view distance is there to draw. Zero while it looks from nowhere.
    pub view_distance_chunks: u32,
    pub view_distance_resident: u32,
    pub view_distance_meshed: u32,
    /// The same for the chunks of the view distance meshed voxel by voxel, the nearest: the ground
    /// a player stands, walks and digs on, before the distance around it.
    pub near_chunks: u32,
    pub near_resident: u32,
    pub near_meshed: u32,
    /// Chunks the client has let go.
    pub chunks_let_go: u64,
    /// Jobs whose chunk or column was let go while they were under way: work the workers were
    /// told not to bother with, or had done already for nothing.
    pub jobs_orphaned: u64,
    /// Edits applied to a held chunk without fetching it again.
    pub edits_applied: u64,
    /// Whole chunks asked for again: a gap in the edits, or a build that did not come out right.
    pub refetches: u64,
    /// Edits that found the pool of waiting edits full, each a gap its chunk is asked for over.
    pub edit_pool_full: u64,
    /// Digests that said a held chunk was not the server's.
    pub digests_differing: u64,
    /// Chunks the server refused to serve.
    pub wants_refused: u32,
    /// Held chunks with a mesh drawn.
    pub chunks_meshed: u32,
    /// Mesh pages live, whether or not a frame draws them: the client draws runs of those it sees.
    pub pages_live: u32,
    /// Chunk columns whose heights the client holds now as the server told them.
    pub columns_held: u32,
    /// Changes of a height applied to a held column without fetching it again.
    pub column_edits_applied: u64,
    /// Columns asked for again after the first time: a gap in the changes, or a digest that differed.
    pub column_refetches: u64,
    /// Columns the server refused to serve.
    pub columns_refused: u32,
    /// Wants of chunks within the view distance that the server refused as lying far from this client's player
    /// and that wait for the next look or placement: the client looks from where the server does not have it.
    pub wants_far: u32,
    /// What the client's own map squares have done; all zero on old ground.
    pub squares: MorkSquareStats,
}

/// What a replica's four square slots have done since the session began, for a run that measures what squares cost
/// the frames. By slot where it says so, the slot of a square being its parity in x plus twice its parity in z.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MorkSquareStats {
    /// 1 while a worker makes a square.
    pub making: u32,
    /// Chunks let go because the view no longer touches their square.
    pub let_go: u64,
    /// By slot, the passes that listed what waited for its square, and the time the last one took.
    pub wakes: [u32; 4],
    pub wake_ns: [u32; 4],
    /// By slot, the squares to be made of which a chunk has been drawn, and the time the last one took from when
    /// the view distance itself, without the column more, first reached the square to that chunk. The design's
    /// limit is held against it.
    pub drawn: [u32; 4],
    pub drawn_us: [u32; 4],
    /// By slot, of the last of those, the time from the view's first touch of the square until it was whole.
    pub whole_us: [u32; 4],
}
const _: () = assert!(crate::session::SQUARE_SLOTS == 4, "the statistics hold one figure for each slot");

#[derive(Clone, Copy)]
struct Resident {
    slot: u32,
    state: ChunkState,
}

#[derive(Clone, Copy)]
struct Inflight {
    /// The slot the job builds in.
    slot: u32,
    target: Word,
    /// For the job of edits, the run it builds; empty for any other.
    run: EditQueue,
}

/// A mesh drawn: its slot, the version of the chunk it is of, and whether it was built from a shown slot.
#[derive(Clone, Copy)]
struct Mesh {
    slot: u32,
    version: u32,
    shown: bool,
}

/// Where a chunk's mesh stands.
#[derive(Clone, Copy, Default)]
#[allow(clippy::struct_excessive_bools, reason = "facts of one mesh that hold in any combination")]
struct Drawing {
    /// The mesh drawn of it.
    mesh: Option<Mesh>,
    /// The mesh slot of the job meshing it.
    job: Option<u32>,
    /// How coarse the mesh last asked for is, drawn or still being made.
    level: u8,
    /// What is drawn is not the chunk and its neighbours as held.
    due: bool,
    /// The entry is in the list to be meshed.
    listed: bool,
    /// The chunk waits for a column's tops, which list it when they are found.
    awaits_columns: bool,
    /// A chunk next to it was let go while the mesh under way was being made from it.
    lost_neighbour: bool,
}

/// What one chunk adds to the counts of what is within the view distance (`MorkWorldStats`), as
/// last counted.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Tally {
    view_distance_resident: u32,
    view_distance_meshed: u32,
    near_resident: u32,
    near_meshed: u32,
}

impl Tally {
    const NONE: Self = Self { view_distance_resident: 0, view_distance_meshed: 0, near_resident: 0, near_meshed: 0 };

    /// What the chunk at `pos` adds, held or not and meshed as it is held or not, to the counts of
    /// `within`.
    fn of(within: &Within, pos: ChunkPos, resident: bool, meshed: bool) -> Self {
        let (seen, near) = (within.holds(pos), within.level(pos) == 0);
        let count = |part: bool, of: bool| u32::from(part && of);
        Self {
            view_distance_resident: count(seen, resident),
            view_distance_meshed: count(seen, meshed),
            near_resident: count(seen && near, resident),
            near_meshed: count(seen && near, meshed),
        }
    }

    /// Takes `before` out of `stats` and puts this in.
    fn replace_in(self, before: Self, stats: &mut MorkWorldStats) {
        stats.view_distance_resident =
            stats.view_distance_resident - before.view_distance_resident + self.view_distance_resident;
        stats.view_distance_meshed =
            stats.view_distance_meshed - before.view_distance_meshed + self.view_distance_meshed;
        stats.near_resident = stats.near_resident - before.near_resident + self.near_resident;
        stats.near_meshed = stats.near_meshed - before.near_meshed + self.near_meshed;
    }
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
    /// The server will not serve this column; it is taken as open sky.
    Refused,
}

/// Where a column record is in its life.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Life {
    /// No column's: free to be one's.
    Free,
    /// Chunks the client wants are lit from the column.
    Wanted,
    /// No chunk is lit from it any more, and the server has yet to be told: until it is, the
    /// column is followed as before, and a chunk that wants it again finds it as it is.
    Leaving,
    /// The server was told. The record is free once no job reads or writes its tops.
    Dying,
}

/// A chunk column's record: its heights as the server has them, and where its tops are found.
#[derive(Clone, Copy)]
struct Column {
    pos: ColumnPos,
    life: Life,
    /// How many of the chunks wanted are lit from the column.
    wanted_by: u16,
    /// The lowest and highest chunk the record was wanted for since it was made: every chunk lit
    /// from it lies between, which bounds the chunks a change to its tops is looked for in.
    lit: (i32, i32),
    /// The newest state the server has told this client of.
    server: Option<Word>,
    /// The state of the heights and plant removals the client holds; `None` until the server's answer is taken.
    held: Option<ColumnState>,
    /// 4-bit mask of removed standing plants in this column (`0` on non-faceted worlds).
    plant_mask: u8,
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
    const FREE: Self = Self { life: Life::Free, wanted_by: 0, ..Self::new(ColumnPos::new(0, 0), 0) };

    /// The record of a column a first chunk, at height `y` in chunks, wants.
    const fn new(pos: ColumnPos, y: i32) -> Self {
        Self {
            pos,
            life: Life::Wanted,
            wanted_by: 1,
            lit: (y, y),
            server: None,
            held: None,
            plant_mask: 0,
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
                server.version > held.version
                    || (server.version == held.version && server.check != fold_check(held.hash))
            }
            (Some(_), None) => false,
        }
    }
}

/// Whether a whole chunk may be asked of the server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ask {
    Open,
    /// The server owes an answer: to the want that made the entry, or to one for a whole chunk.
    Owed,
    /// A whole chunk the server sent did not build: none is asked for until the server is heard of
    /// the chunk again, however old that word, so a server at fault is not asked in a tight loop.
    AwaitsWord,
}

#[derive(Clone, Copy)]
struct Entry {
    pos: ChunkPos,
    /// The newest state the server has told this client of, kept for as long as the chunk is wanted:
    /// an older word, come late, then never makes what is held current.
    server: Option<Word>,
    /// The last state heard as the server's word with its hash whole, as answers and digests say
    /// it and edits do not. A word's fold may match a chunk this has shown to be another, and the
    /// chunk this client generates, at version 0, is held to it.
    told_whole: Option<ChunkState>,
    resident: Option<Resident>,
    inflight: Option<Inflight>,
    /// A whole chunk the server sent, waiting for a slot and a worker.
    parcel: Option<(Parcel, ChunkState)>,
    /// What is held cannot be brought up to date by generating or by an edit.
    needs_full: bool,
    ask: Ask,
    /// The newest run of edits heard with none missing among them, to be built when what is under
    /// way is done. After a gap it need not follow that: a whole chunk on its way may bring what
    /// is between.
    queued: EditQueue,
    /// The edits heard that no run holds and the chunk held has not got.
    loose: LooseEdits,
    /// The server will not serve this chunk.
    refused: Option<Refusal>,
    /// The number of the look (`Replica::looks`) the last want of the chunk was sent in.
    asked_in: u32,
    /// The entries of the neighbouring chunks, by `light::neighbour`, this one's own at the
    /// centre; `NO_ENTRY` for a chunk not wanted.
    neighbours: [u32; NEIGHBOURS],
    /// The column records of the neighbouring chunk columns, by `light::neighbour_column`.
    columns: [u32; NEIGHBOUR_COLUMNS],
    drawing: Drawing,
    /// Index into `Tables::shown_states` while this chunk has writing entries; `NO_SHOWN` otherwise.
    shown: u32,
    /// Number of shown slots currently owned by this chunk (active, building, reserved, or retired
    /// and still pinned by in-flight meshes), at most 2.
    shown_slots: u8,
    /// True once a shown mesh was drawn for this chunk and we are waiting for a resident mesh
    /// `>= release_version` to replace it (survives reactivation in `set_overlay`).
    releasing: bool,
    /// Highest landed chunk version `V` seen for this chunk while active or releasing.
    release_version: u32,
    /// What the chunk adds to the counts of what is within the view distance, and after which
    /// recentring of the held volume it was counted: a count from before the last is in the counts
    /// no more.
    counted: Tally,
    counted_in: u32,
}

impl Entry {
    /// An entry that is no chunk's, which the tables' `places` say of it. What says whether the
    /// entry is listed to be meshed stays as it was: the list holds the entry, whichever chunk's it is.
    const fn vacant(drawing: Drawing) -> Self {
        Self {
            pos: ChunkPos::new(0, 0, 0),
            server: None,
            told_whole: None,
            resident: None,
            inflight: None,
            parcel: None,
            needs_full: false,
            ask: Ask::Open,
            queued: EditQueue::EMPTY,
            loose: LooseEdits::EMPTY,
            refused: None,
            asked_in: 0,
            neighbours: [NO_ENTRY; NEIGHBOURS],
            columns: [NO_ENTRY; NEIGHBOUR_COLUMNS],
            drawing: Drawing {
                mesh: None,
                job: None,
                level: 0,
                due: false,
                listed: drawing.listed,
                awaits_columns: false,
                lost_neighbour: false,
            },
            shown: NO_SHOWN,
            shown_slots: 0,
            releasing: false,
            release_version: 0,
            counted: Tally::NONE,
            counted_in: 0,
        }
    }

    /// Takes what an answer or a digest says of the chunk as the server's word.
    fn hear(&mut self, state: ChunkState) {
        self.server = Some(state.into());
        self.told_whole = Some(state);
    }

    /// Whether the server has told of `held`'s version with another whole hash.
    fn is_disproved(&self, held: ChunkState) -> bool {
        self.told_whole.is_some_and(|told| told.version == held.version && told.hash != held.hash)
    }

    /// The server was heard of the chunk again, by a word that is no answer.
    fn heard_again(&mut self) {
        if self.ask == Ask::AwaitsWord {
            self.ask = Ask::Open;
        }
    }

    /// The version of the chunk held; 0 where there is none, as of one never edited.
    fn held_version(&self) -> u32 {
        self.resident.map_or(0, |held| held.state.version)
    }

    /// The version the chunk will be at once what is under way or waiting to be installed is done.
    fn base(&self) -> Option<u32> {
        self.parcel
            .map(|(_, state)| state.version)
            .or_else(|| self.inflight.map(|job| job.target.version))
            .or_else(|| self.resident.map(|held| held.state.version))
    }

    /// Whether edits wait for the chunk, `loose` being the pool of its loose ones: queued, in the run of the job under
    /// way, or loose.
    fn has_edits(&self, loose: &EditPool<'_>) -> bool {
        self.queued.first_version().is_some()
            || self.inflight.is_some_and(|job| job.run.first_version().is_some())
            || loose.loose(self.loose).next().is_some()
    }

    /// The newest version heard of or under way, which an edit must be one past to follow.
    fn head(&self) -> Option<u32> {
        self.queued.last().map(|last| last.version).or_else(|| self.base())
    }

    /// Whether the queued edits, built on what is under way, stop short of `version`: some are
    /// missing before them or after.
    fn falls_short_of(&self, version: u32) -> bool {
        self.base().is_some_and(|base| self.queued.reach_from(base).is_none_or(|reach| version > reach))
    }

    /// Whether installing a whole chunk at `state` replaces a `needs_full` chunk with a valid
    /// state no older than what is held and consistent with the server's latest word.
    fn repairs(&self, state: Word) -> bool {
        self.resident.is_none_or(|held| state.version >= held.state.version && state != held.state.into())
            && self.server.is_none_or(|server| state.version < server.version || state == server)
    }

    /// The version a held or in-flight whole-chunk repair, plus any edits queued behind it, will
    /// reach; `None` where there is no repair, or edits are missing between it and those queued.
    fn repair_head(&self) -> Option<u32> {
        let base =
            self.parcel.map(|(_, state)| Word::from(state)).filter(|&state| self.repairs(state)).or_else(|| {
                self.inflight
                    .filter(|job| job.run.first_version().is_none() && self.repairs(job.target))
                    .map(|job| job.target)
            })?;
        self.queued.reach_from(base.version)
    }
}

/// A held chunk, as the client reads it. Valid until the next pump.
#[derive(Clone, Copy, Debug)]
pub struct ChunkView {
    pub state: ChunkState,
    /// `chunk::SLOT_BYTES` of them.
    pub data: *const u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WantError {
    /// The chunk lies outside the world.
    OutOfWorld,
    /// The session has no room for the chunk, or for the columns it is lit from.
    Full,
    /// The runtime's queue is full; pump and try again.
    QueueFull,
    /// On new ground, the chunk's own map square or one of its nine columns' is not among those the view touches,
    /// or the client has not said where it looks from.
    OutsideView,
}

/// The view distance asked for is more than the session was sized to hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooWide;

/// The chunks a map square's side holds.
const SQUARE_CHUNKS: i64 = SQUARE >> SHIFT;
/// A map square's side in chunks, for a client that tells which square its player stands in.
pub const MORK_SQUARE_CHUNKS: u32 = 128;
const _: () = assert!(MORK_SQUARE_CHUNKS as i64 == SQUARE_CHUNKS);

/// Whether a view distance of `horizontal` chunks, with one more each way for the columns that light it, is no wider
/// than a map square, so that it touches two squares a side at most.
fn fits_a_square(horizontal: u32) -> bool {
    2 * i64::from(horizontal) + 3 <= SQUARE_CHUNKS
}

/// `COARSE_LEVELS`, by the name the C API's header gives it.
pub const MORK_COARSE_LEVELS: usize = COARSE_LEVELS;
/// The levels of detail a mesh may be at, voxel by voxel and each step coarser: cbindgen sizes no array by a sum.
pub const MORK_MESH_LEVELS: usize = 3;
const _: () = assert!(MORK_MESH_LEVELS == COARSE_LEVELS + 1);

/// The view distance: how far a client sees, in chunks each way from the one it looks from: a box,
/// wider than it is tall, since the ground reaches farther than what lies above and below it
/// (D-CBCY4M2MH23FPM7A).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MorkViewDistance {
    pub horizontal: u32,
    pub vertical: u32,
    /// How many chunks out each step coarser begins, nearest first: a chunk farther than that
    /// from the one looked from is meshed that step coarser, or a later one.
    pub coarse_beyond: [u32; MORK_COARSE_LEVELS],
}

impl MorkViewDistance {
    /// A view distance that reaches `radius` chunks every way, all of it meshed voxel by voxel.
    pub const fn cube(radius: u32) -> Self {
        Self { horizontal: radius, vertical: radius, coarse_beyond: [u32::MAX; COARSE_LEVELS] }
    }

    /// The chunks and the columns a session must have room for to hold the view distance; `None`
    /// past what a count can say.
    fn room(self) -> Option<(u64, u64)> {
        let across = 2 * u64::from(self.horizontal) + 1;
        let tall = 2 * u64::from(self.vertical) + 1;
        Some((across.checked_pow(2)?.checked_mul(tall)?, (across + 2).checked_pow(2)?))
    }
}

/// The view distance as content states it, in metres, which a client says of itself (its join log and its
/// profile) where `MorkViewDistance` is the chunks it rounds up to.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MorkViewDistanceMetres {
    pub horizontal: u32,
    pub vertical: u32,
    /// Where each step coarser begins, nearest first.
    pub coarse_beyond: [u32; MORK_COARSE_LEVELS],
}

/// A box of chunks, its corners in it; one whose low corner passes its high one holds none.
#[derive(Clone, Copy)]
struct Span {
    low: ChunkPos,
    high: ChunkPos,
}

impl Span {
    const NONE: Self = Self { low: ChunkPos::new(1, 1, 1), high: ChunkPos::new(0, 0, 0) };

    /// The chunks `wide` each way on the ground and `tall` up and down from `centre`.
    fn around(centre: ChunkPos, wide: i32, tall: i32) -> Self {
        let ChunkPos { x, y, z } = centre;
        Self { low: ChunkPos::new(x - wide, y - tall, z - wide), high: ChunkPos::new(x + wide, y + tall, z + wide) }
    }

    /// The chunks in this box and in `other`.
    fn and(self, other: Self) -> Self {
        let (a, b, c, d) = (self.low, other.low, self.high, other.high);
        Self {
            low: ChunkPos::new(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z)),
            high: ChunkPos::new(c.x.min(d.x), c.y.min(d.y), c.z.min(d.z)),
        }
    }

    fn holds(&self, pos: ChunkPos) -> bool {
        let (low, high) = (self.low, self.high);
        (low.x..=high.x).contains(&pos.x) && (low.y..=high.y).contains(&pos.y) && (low.z..=high.z).contains(&pos.z)
    }

    fn count(&self) -> u64 {
        let along = |low: i32, high: i32| u64::try_from(i64::from(high) - i64::from(low) + 1).unwrap_or(0);
        along(self.low.x, self.high.x) * along(self.low.y, self.high.y) * along(self.low.z, self.high.z)
    }
}

/// The chunks within the view distance: the chunk the held volume is centred on, how many chunks
/// each way the view distance reaches from it, and how far the walk of its chunks has come.
#[derive(Clone, Copy)]
struct Within {
    centre: ChunkPos,
    /// How many chunks each way from the centre's the view distance reaches, on the ground and up
    /// and down.
    horizontal: i32,
    vertical: i32,
    coarse_beyond: [u32; COARSE_LEVELS],
    /// The chunks of the view distance that lie in the world, and those of them meshed voxel by
    /// voxel.
    chunks: u32,
    near: u32,
    /// The next chunk of the view distance to check: its ring around the centre, and its place
    /// in the part of the view distance that ring bounds.
    ring: i32,
    at: i32,
    /// Chunks of the view distance that a walk from a centre before this one was given, which are
    /// wanted still: the walk goes past them, so that one which starts anew at every chunk the
    /// centre moves still comes to the far rings.
    walked: Span,
}

impl Within {
    /// How many chunks `pos` is from the centre: the ring around the centre it lies on.
    fn distance(&self, pos: ChunkPos) -> i32 {
        let ChunkPos { x, y, z } = self.centre;
        (pos.x - x).abs().max((pos.y - y).abs()).max((pos.z - z).abs())
    }

    /// How coarse the chunk at `pos` is meshed: 0 is voxel by voxel.
    fn level(&self, pos: ChunkPos) -> u8 {
        self.level_at(self.distance(pos).unsigned_abs())
    }

    fn level_at(&self, distance: u32) -> u8 {
        self.coarse_beyond.iter().map(|&beyond| u8::from(distance > beyond)).sum()
    }

    /// How coarse the chunk at `pos`, drawn at `drawn`, is meshed from now on: it keeps its level
    /// until it is a whole chunk past the border of it, so a player pacing over a chunk's border
    /// does not have the chunks along each border of the levels meshed anew at every step.
    fn level_keeping(&self, pos: ChunkPos, drawn: u8) -> u8 {
        let distance = self.distance(pos).unsigned_abs();
        let (nearer, farther) = (self.level_at(distance.saturating_sub(1)), self.level_at(distance.saturating_add(1)));
        if (nearer..=farther).contains(&drawn) { drawn } else { self.level_at(distance) }
    }

    fn holds(&self, pos: ChunkPos) -> bool {
        Span::around(self.centre, self.horizontal, self.vertical).holds(pos)
    }

    /// Whether the view distance itself has a chunk of `square`.
    fn view_reaches(&self, square: crate::world::map::Square) -> bool {
        let reach = i64::from(self.horizontal);
        [self.centre.x, self.centre.z].into_iter().zip(square).all(|(centre, square)| {
            let low = square * SQUARE_CHUNKS;
            i64::from(centre) - reach < low + SQUARE_CHUNKS && i64::from(centre) + reach >= low
        })
    }

    /// The chunks a client on new ground may hold, by their x and their z: those whose own map square and nine
    /// columns' squares are all among the squares that the view distance and one chunk more each way touch. A mesh job
    /// waits for the squares of all nine (`squares::mesh_squares`), so its wait rests on that margin of one column.
    fn held_ground(&self) -> [RangeInclusive<i64>; 2] {
        let reach = i64::from(self.horizontal) + 1;
        [self.centre.x, self.centre.z].map(|centre| {
            let [low, high] = [-reach, reach].map(|by| (i64::from(centre) + by).div_euclid(SQUARE_CHUNKS));
            low * SQUARE_CHUNKS + 1..=(high + 1) * SQUARE_CHUNKS - 2
        })
    }

    /// The view distance's chunks not walked before, from where the walk of them stands, nearest
    /// ring first; it ends when the view distance has been walked whole.
    fn next(&mut self) -> Option<ChunkPos> {
        while self.ring <= self.horizontal.max(self.vertical) {
            // The ring's part of the view distance: no wider or taller than the view distance is.
            let (wide, tall) = (self.ring.min(self.horizontal), self.ring.min(self.vertical));
            let (across, up) = (2 * wide + 1, 2 * tall + 1);
            while self.at < across * across * up {
                let at = self.at;
                let (x, z, y) = (at % across - wide, at / across % across - wide, at / (across * across) - tall);
                if x.abs().max(y.abs()).max(z.abs()) == self.ring {
                    let pos = ChunkPos::new(self.centre.x + x, self.centre.y + y, self.centre.z + z);
                    if self.walked.holds(pos) {
                        // Past the far end of what is walked of this row.
                        self.at = at - x + (self.walked.high.x - self.centre.x).min(wide) + 1;
                        continue;
                    }
                    self.at += 1;
                    return Some(pos);
                }
                // Off the ring, the rest of the row meets it at its far end at most.
                let row_end = at - x + wide;
                self.at = if wide == self.ring { row_end } else { row_end + 1 };
            }
            (self.ring, self.at) = (self.ring + 1, 0);
        }
        None
    }

    /// The chunks walked that stay within the view distance looked at from `centre`, for the walk
    /// from there to go past. A box holds them, so it is the larger of the one walked before and
    /// the one the rings walked whole make; the rest of what was walked is walked once more.
    fn walked_from(&self, centre: ChunkPos) -> Span {
        let view = Span::around(centre, self.horizontal, self.vertical);
        let before = self.walked.and(view);
        // The ring the walk stands on is not walked whole, and the last chunk of it may be one
        // `back` went back to.
        let Some(ring) = self.ring.checked_sub(1).filter(|&ring| ring >= 0) else { return before };
        let rings = Span::around(self.centre, ring.min(self.horizontal), ring.min(self.vertical)).and(view);
        if rings.count() > before.count() { rings } else { before }
    }

    /// Makes the chunk `next` gave last the one it gives again.
    fn back(&mut self) {
        self.at -= 1;
    }
}

/// The farthest of the chunks offered, as many as it keeps, by their distance from the chunk looked
/// from, nearest of them first.
struct Farthest {
    chunks: [(i32, ChunkPos); MAX_HELD_CHANGES_PER_PUMP as usize],
    keeps: usize,
    len: usize,
}

impl Farthest {
    /// Keeping at least one, and no more than there is room for.
    fn keeping(keeps: u32) -> Self {
        let keeps = (keeps as usize).clamp(1, MAX_HELD_CHANGES_PER_PUMP as usize);
        Self { chunks: [(0, ChunkPos::new(0, 0, 0)); MAX_HELD_CHANGES_PER_PUMP as usize], keeps, len: 0 }
    }

    fn offer(&mut self, distance: i32, pos: ChunkPos) {
        if self.len == self.keeps {
            if distance <= self.chunks[0].0 {
                return;
            }
            self.chunks.copy_within(1..self.len, 0);
            self.len -= 1;
        }
        let at = self.chunks[..self.len].partition_point(|&(kept, _)| kept <= distance);
        self.chunks.copy_within(at..self.len, at + 1);
        self.chunks[at] = (distance, pos);
        self.len += 1;
    }

    /// The farthest chunk kept, which is kept no longer.
    fn pop(&mut self) -> Option<ChunkPos> {
        self.len = self.len.checked_sub(1)?;
        Some(self.chunks[self.len].1)
    }
}

type Index<'a> = PosTable<u32, &'a mut [table::Entry<u32>]>;

/// The replica's tables, laid in the session block: `bytes` measures them with the code that
/// lays them, so the block's footprint is theirs by construction.
pub struct Tables<'a> {
    entries: &'a mut [Entry],
    /// The chunk each entry is of, while it is one's: what a walk over every chunk wanted reads,
    /// which the entries themselves are too large to be read through for.
    places: &'a mut [Option<ChunkPos>],
    free_entries: Stack<'a, u32>,
    /// The entries that may have edits waiting, in ascending order, so that what reads the edits visits these and not
    /// every chunk held. An entry is put here as a section is heard for it (`on_chunk_section`), which is the only way
    /// an edit reaches one, and taken off by a pump that finds it with none.
    editing: Stack<'a, u32>,
    by_pos: Index<'a>,
    /// The entry each slot belongs to, while it does; `NO_ENTRY` for a slot whose job is an orphan.
    owner: &'a mut [u32],
    free_slots: Stack<'a, u32>,
    /// The edits waiting for their chunks, and those in jobs.
    edits: EditPool<'a>,
    /// The pool of the loose edits (`LooseEdits`).
    loose_edits: EditPool<'a>,
    /// The `EditRecord`s no job holds.
    free_records: Stack<'a, u32>,
    /// Free shown slots (`regular_slots..total_slots`) for drawing chunks with predicted builds.
    free_shown_slots: Stack<'a, u32>,
    /// Per-chunk shown-slot state, allocated only while a chunk has writing entries.
    shown_states: &'a mut [ShownState],
    free_shown_states: Stack<'a, u32>,
    active_shown: Stack<'a, u32>,
    /// How many jobs read each chunk slot.
    pins: &'a mut [u16],
    /// Chunk slots whose chunk was replaced or let go while pinned, given back when the last pin goes.
    retired: &'a mut [bool],
    /// The entry each mesh slot is of, while it is; `NO_ENTRY` for one whose job is an orphan.
    mesh_owner: &'a mut [u32],
    free_meshes: Stack<'a, u32>,
    columns: &'a mut [Column],
    free_columns: Stack<'a, u32>,
    /// The record of each column that is wanted or leaving, by the column's key.
    column_of: Index<'a>,
    /// The heights the server's edits made of each column's tops, by the column's record; the
    /// copy that is the replica's own, which a job is given a copy of when it is requested.
    heights: &'a mut [Heights],
    /// Entries that may be due a mesh, checked once those listed before them are; each at most once.
    to_mesh: Stack<'a, u32>,
    /// The entries being checked for a mesh, which were `to_mesh` when the check of them began.
    meshing: Stack<'a, u32>,
    /// Entries and column records whose work found no slot or no room in a queue, to be tried again.
    retry_entries: Worklist<'a>,
    /// Entries whose overlay build found no free shown slot, tried separately from `retry_entries`.
    retry_shown: Worklist<'a>,
    retry_columns: Worklist<'a>,
    /// Entries whose mesh found no free pages, to be meshed again once pages are given back.
    out_of_pages: Worklist<'a>,
    pages: PageList<'a>,
    lights: &'a mut [lights::LightSlot],
}

impl<'a> Tables<'a> {
    fn lay(arena: &Arena<'a>, spec: &MorkSessionSpec) -> Result<Self, Full> {
        let regular_slots = spec.regular_slots().ok_or(Full)? as usize;
        let (slots, chunks, columns) =
            (spec.slots().ok_or(Full)? as usize, spec.resident_chunks as usize, spec.columns as usize);
        let shown_capacity = if spec.predicted_slots > 0 { MAX_PREDICTED_BUILDS as usize } else { 0 };
        // The lowest number is on top of each, so records are taken from the lowest up.
        let numbers = |count: usize| (0..u32::try_from(count).expect("the spec's counts are u32")).rev();
        let shown_range = (u32::try_from(regular_slots).expect("regular slots fit u32")
            ..u32::try_from(slots).expect("total slots fit u32"))
            .rev();
        Ok(Self {
            entries: arena.slice(chunks, Entry::vacant(Drawing::default()))?,
            places: arena.slice(chunks, None)?,
            free_entries: Stack::of(arena, numbers(chunks), 0)?,
            editing: Stack::new(arena, chunks, 0)?,
            by_pos: PosTable::in_arena(arena, chunks)?,
            owner: arena.slice(slots, NO_ENTRY)?,
            free_slots: Stack::of(arena, numbers(regular_slots), 0)?,
            edits: EditPool::lay(arena, POOLED_EDITS)?,
            loose_edits: EditPool::lay(arena, LOOSE_EDITS)?,
            free_records: Stack::of(arena, numbers(EDIT_RECORDS as usize), 0)?,
            free_shown_slots: Stack::of(arena, shown_range, 0)?,
            shown_states: arena.slice(shown_capacity, ShownState::VACANT)?,
            free_shown_states: Stack::of(arena, numbers(shown_capacity), 0)?,
            active_shown: Stack::new(arena, shown_capacity, 0)?,
            pins: arena.slice(slots, 0)?,
            retired: arena.slice(slots, false)?,
            mesh_owner: arena.slice(slots, NO_ENTRY)?,
            free_meshes: Stack::of(arena, numbers(slots), 0)?,
            columns: arena.slice(columns, Column::FREE)?,
            free_columns: Stack::of(arena, numbers(columns), 0)?,
            column_of: PosTable::in_arena(arena, columns)?,
            heights: arena.slice(columns, [SEEDED; AREA])?,
            to_mesh: Stack::new(arena, chunks, 0)?,
            meshing: Stack::new(arena, chunks, 0)?,
            retry_entries: Worklist::new(arena, chunks)?,
            retry_shown: Worklist::new(arena, chunks)?,
            retry_columns: Worklist::new(arena, columns)?,
            out_of_pages: Worklist::new(arena, chunks)?,
            pages: PageList::new(arena, spec.mesh_pages, spec.resident_chunks)?,
            lights: arena.slice(LIGHT_SLOTS as usize, lights::LightSlot::default())?,
        })
    }

    /// The bytes the tables of a session of `spec` take; `None` for a spec that cannot work.
    pub fn bytes(spec: &MorkSessionSpec) -> Option<usize> {
        Arena::measure(|arena| Tables::lay(arena, spec).map(drop)).ok()
    }
}

/// What the server's welcome told of the world a replica holds a part of.
#[derive(Clone, Copy, Debug)]
pub struct Welcomed {
    pub terrain_seed: u64,
    /// The longest run a ramp has, in cells (`Message::Welcome`).
    pub ramp_cap: u8,
}

pub struct Replica {
    shared: &'static Shared,
    pool: &'static Pool,
    api: ApiSide,
    terrain_seed: u64,
    /// The longest run a mesh draws a slope with, in cells: the server's, and none while the gate
    /// is closed (`RAMPS_OPEN`).
    ramp_cap: u8,
    tables: Tables<'static>,
    limits: MorkPumpLimits,
    /// What is within the view distance, once the client has said where the held volume is
    /// centred.
    within: Option<Within>,
    /// How many times the held volume has been centred anew, which names the recentring after
    /// which each entry was last counted.
    recentrings: u32,
    /// The entry checked next once the held volume is centred anew, and how many are left to
    /// check: each is checked once after the last recentring, a bounded few each pump.
    next_held_check: usize,
    held_checks_left: usize,
    /// How many times the client has looked from elsewhere or its player was placed, which names the look a want was
    /// sent in.
    looks: u32,
    /// The entry `after_look` comes to next, and how many it has still to come to since the last of `looks`.
    next_after_look: usize,
    after_look_left: usize,
    /// The next of `meshing` to check.
    next_to_mesh: usize,
    /// Pages were given back since a mesh last found none.
    pages_freed: bool,
    /// Column records the server was told are let go, which jobs still read or write.
    dying_columns: usize,
    /// What the squares are made from, on new ground once `attach_map` has said it.
    map: Option<SquareSource>,
    squares: squares::SquareRecords,
    /// Column records whose heights wait for their tops (`Column::pending`): counted, as every
    /// pump asks whether the replica is at rest, which would otherwise scan every column.
    pending_columns: u32,
    /// The session is being given back: its jobs are cancelled and nothing new starts.
    ending: bool,
    /// First chunk slot index belonging to the shown-slot pool (`regular_slots`).
    shown_slot_base: u32,
    /// Number of shown slots in the session block (`MorkSessionSpec::predicted_slots`).
    predicted_slots: u32,
    /// Chunks currently holding an active `ShownState`.
    shown_entries: u32,
    /// Chunks that drew from a shown slot and await a resident mesh `>= release_version`.
    releasing_entries: u32,
    /// Currently drawn chunk meshes that read at least one shown slot (own or neighbour).
    shown_meshes: u32,
    shown_slots_high_water: u32,
    shown_slot_waits: u64,
    shown_slot_wait_ns_total: u64,
    shown_slot_wait_ns_max: u64,
    overlay_jobs: u64,
    shown_remeshes: u64,
    overlay_sync_gen: u32,
    #[cfg(any(test, feature = "test-hooks"))]
    drawn_checks: DrawnChecks,
    #[cfg(any(test, feature = "test-hooks"))]
    drawn_observer: shown::DrawnObserver,
    lights: lights::Lights,
    shade: shade::ShadeState,
    /// Raised by every change to what a frame draws from the replica: a chunk's or column's, an
    /// edit heard, a mesh, light or actor light published, a light slot's actor or box changed. A
    /// frame drawn while `settled` holds is the replica's state for as long as it does not move
    /// (D-XDQ52J3CWCCNGQVL), which the never-darker check judges against.
    settle_epoch: u64,
    /// Raised as `collision` first reads an edit that fills a voxel of a chunk held, and by nothing else: what may
    /// now stand where an actor was about to go. A chunk that arrives or is repaired whole raises nothing.
    placed_epoch: u64,
    stats: MorkWorldStats,
    /// The section being heard.
    staged: Staged,
    /// How long each edit took from its arrival to being held: how soon a build shows in what the
    /// player aims at, which a build aimed before it shows is judged against the old world by.
    edits_shown: &'static Histogram,
    /// The cracks in damaged blocks and plants the server has told of.
    cracks: CrackTable,
    /// Columns whose standing-plant removal mask changed since the client renderer last drained them.
    dirty_plant_columns: [ColumnPos; DIRTY_PLANT_COLUMNS],
    dirty_plant_len: usize,
    dirty_plant_overflow: bool,
    /// The entries `for_each_queued_edit` has visited, which a test counts to see that it visits the listed ones only.
    #[cfg(test)]
    walked: std::cell::Cell<usize>,
}

/// Why a chunk is not meshed now.
enum NotMeshed {
    /// Something it waits for will list it again when it comes.
    Waiting,
    /// No mesh slot or queue room: try again at the next pump.
    NoRoom,
}

impl Replica {
    /// The replica of the session `api` is the handle of, which was set up for `spec`, doing no
    /// more in a pump than `limits` say, counting how soon its edits show in `edits_shown`, and
    /// running flashlight limb shading in `shade_mode` (fixed for the session's life).
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        shared: &'static Shared,
        pool: &'static Pool,
        api: ApiSide,
        welcomed: Welcomed,
        spec: &MorkSessionSpec,
        limits: MorkPumpLimits,
        edits_shown: &'static Histogram,
        shade_mode: ShadeMode,
    ) -> Self {
        let tables = Tables::lay(&api.tables_arena(), spec).expect("the session's layout measured the tables");
        let Welcomed { terrain_seed, ramp_cap } = welcomed;
        Self {
            shared,
            pool,
            api,
            terrain_seed,
            ramp_cap: if RAMPS_OPEN { ramp_cap } else { 0 },
            tables,
            limits,
            within: None,
            recentrings: 0,
            next_held_check: 0,
            held_checks_left: 0,
            looks: 0,
            next_after_look: 0,
            after_look_left: 0,
            next_to_mesh: 0,
            pages_freed: false,
            dying_columns: 0,
            map: None,
            squares: Default::default(),
            pending_columns: 0,
            ending: false,
            shown_slot_base: spec.regular_slots().expect("the session's layout checked the spec"),
            predicted_slots: spec.predicted_slots,
            shown_entries: 0,
            releasing_entries: 0,
            shown_meshes: 0,
            shown_slots_high_water: 0,
            shown_slot_waits: 0,
            shown_slot_wait_ns_total: 0,
            shown_slot_wait_ns_max: 0,
            overlay_jobs: 0,
            shown_remeshes: 0,
            overlay_sync_gen: 0,
            #[cfg(any(test, feature = "test-hooks"))]
            drawn_checks: DrawnChecks::default(),
            #[cfg(any(test, feature = "test-hooks"))]
            drawn_observer: shown::DrawnObserver::default(),
            lights: lights::Lights::default(),
            shade: shade::ShadeState::new(shade_mode),
            settle_epoch: 0,
            placed_epoch: 0,
            stats: MorkWorldStats::default(),
            staged: Staged::Nothing,
            edits_shown,
            cracks: CrackTable::new(),
            dirty_plant_columns: [ColumnPos::new(0, 0); DIRTY_PLANT_COLUMNS],
            dirty_plant_len: 0,
            dirty_plant_overflow: false,
            #[cfg(test)]
            walked: std::cell::Cell::new(0),
        }
    }

    /// Takes a crack said as of `as_of`, for a player in the voxel `from`. One of a
    /// chunk not held as the server had it then is refused, whether the client is behind the server
    /// or ahead of the word, and one of a plant whose column is not followed.
    pub fn on_crack(&mut self, as_of: AsOf, word: DamageWord, from: VoxelPos) {
        let known = match word {
            DamageWord::Block(word) => self.is_current_at(word.at.chunk(), word.version),
            DamageWord::Plant(word) => self.column_is_followed(word.plant.column),
        };
        if known {
            self.with_cracks(|cracks, changed| cracks.take(word, as_of, from, changed));
        }
    }

    /// Lets `change` change the cracks, and has the columns drawn anew whose plants show something else
    /// for it.
    fn with_cracks(&mut self, change: impl FnOnce(&mut CrackTable, &mut dyn FnMut(ColumnPos))) {
        let mut cracks = std::mem::take(&mut self.cracks);
        change(&mut cracks, &mut |column| self.note_plant_column_dirty(column));
        self.cracks = cracks;
    }

    /// The damage the server has told of `plant`; `None` for one not known to have any.
    pub fn plant_damage(&self, plant: PlantId) -> Option<PlantWord> {
        self.cracks.plant(plant)
    }

    /// Drops the cracks the server has said no more of by its tick `now` for `CRACK_TICKS`.
    pub fn expire_cracks(&mut self, now: u64) {
        self.with_cracks(|cracks, changed| cracks.expire(now, changed));
    }

    /// The cracks to show: all held but those of blocks a predicted build of `builds` writes, which
    /// show again if the build is refused.
    pub fn cracks_shown<'a>(&'a self, builds: &'a Builds) -> impl Iterator<Item = Crack> + 'a {
        self.cracks.iter().filter(|crack| builds.written(crack.at, || self.heard_version(crack.at.chunk())).is_none())
    }

    /// What the replica holds and has done. What is within the view distance is counted as chunks
    /// change, and from none again over the pumps after the held volume is centred anew, as each
    /// chunk is checked: it is never more than what is within it.
    pub fn stats(&self) -> MorkWorldStats {
        let (view_distance_chunks, near_chunks) = self.within.map_or((0, 0), |within| (within.chunks, within.near));
        let making = self.squares.iter().any(|record| record.making.is_some());
        MorkWorldStats {
            squares: MorkSquareStats { making: making.into(), ..self.stats.squares },
            pages_live: u32::try_from(self.tables.pages.live_count()).expect("pages are u32"),
            view_distance_chunks,
            near_chunks,
            ..self.stats
        }
    }

    /// Counts the chunk of the entry at `index` anew in what is within the view distance: none for
    /// an entry that is no chunk's.
    fn recount(&mut self, index: usize) {
        let entry = &self.tables.entries[index];
        let now = match (self.within, self.tables.places[index]) {
            (Some(within), Some(pos)) => {
                let meshed = entry.resident.is_some_and(|held| {
                    entry.drawing.mesh.is_some_and(|mesh| !mesh.shown && mesh.version == held.state.version)
                });
                Tally::of(&within, pos, entry.resident.is_some(), meshed)
            }
            _ => Tally::NONE,
        };
        let entry = &mut self.tables.entries[index];
        let before = std::mem::replace(&mut entry.counted, now);
        let before = if std::mem::replace(&mut entry.counted_in, self.recentrings) == self.recentrings {
            before
        } else {
            Tally::NONE
        };
        now.replace_in(before, &mut self.stats);
    }

    /// Asks for the chunk and its edits from now on. A chunk already wanted is wanted still.
    pub fn want(&mut self, pos: ChunkPos) -> Result<(), WantError> {
        if !pos.in_world() {
            return Err(WantError::OutOfWorld);
        }
        if self.breaks_rule(pos) {
            return Err(WantError::OutsideView);
        }
        if self.entry_of(pos).is_some() {
            return Ok(());
        }
        let column_at = |c: usize| {
            let [dx, dz] = neighbour_column_offset(c);
            ColumnPos::new(pos.x + dx, pos.z + dz)
        };
        let new_columns =
            (0..NEIGHBOUR_COLUMNS).filter(|&c| self.tables.column_of.get(column_at(c).key()).is_none()).count();
        if self.tables.free_entries.is_empty() || new_columns > self.tables.free_columns.len() {
            return Err(WantError::Full);
        }
        if !self.shared.send_command(Command::Want { pos, full: false }) {
            return Err(WantError::QueueFull);
        }
        let index = self.tables.free_entries.pop().expect("an entry was seen to be free");
        let mut neighbours = [NO_ENTRY; NEIGHBOURS];
        for (n, slot) in neighbours.iter_mut().enumerate() {
            let [dx, dy, dz] = neighbour_offset(n);
            if let Some(other) = self.tables.by_pos.get(ChunkPos::new(pos.x + dx, pos.y + dy, pos.z + dz)) {
                // The neighbour at the opposite offset of the other is this one.
                self.tables.entries[other as usize].neighbours[NEIGHBOURS - 1 - n] = index;
                *slot = other;
            }
        }
        neighbours[neighbour(0, 0, 0)] = index;
        let columns = std::array::from_fn(|c| self.column(column_at(c), pos.y));
        self.tables.by_pos.insert(pos, index).expect("the index has room for every entry");
        self.tables.places[index as usize] = Some(pos);
        let entry = &mut self.tables.entries[index as usize];
        *entry =
            Entry { pos, neighbours, columns, ask: Ask::Owed, asked_in: self.looks, ..Entry::vacant(entry.drawing) };
        self.stats.chunks_wanted += 1;
        Ok(())
    }

    /// Lets the chunk go: what the session held for it is free for another, and the server is
    /// told to follow it no longer. A chunk not wanted is let go already.
    pub fn unwant(&mut self, pos: ChunkPos) -> Result<(), WantError> {
        let Some(index) = self.entry_of(pos) else { return Ok(()) };
        if !self.shared.send_command(Command::Unwant(pos)) {
            return Err(WantError::QueueFull);
        }
        self.tables.by_pos.remove(pos);
        self.tables.places[index] = None;
        self.cracks.drop_chunk(pos);
        // A chunk let go within the view distance is one a walk may have gone past: it starts over.
        if let Some(within) = &mut self.within
            && within.holds(pos)
        {
            (within.ring, within.at, within.walked) = (0, 0, Span::NONE);
        }
        self.recount(index);
        let entry = &mut self.tables.entries[index];
        let entry = std::mem::replace(entry, Entry::vacant(entry.drawing));
        if let Some((parcel, _)) = entry.parcel {
            self.shared.inbox.free(parcel.buffer);
        }
        // A job under way is an orphan from here: its completion gives back what it holds.
        if let Some(mut job) = entry.inflight {
            self.tables.owner[job.slot as usize] = NO_ENTRY;
            self.api.cancel(Task::Chunk(job.slot));
            self.tables.edits.clear(&mut job.run);
        }
        let (mut queued, mut loose) = (entry.queued, entry.loose);
        self.tables.edits.clear(&mut queued);
        self.tables.loose_edits.forget_loose(&mut loose, |_| true);
        if let Some(mesh) = entry.drawing.job {
            self.tables.mesh_owner[mesh as usize] = NO_ENTRY;
            self.api.cancel(Task::Mesh(mesh));
        }
        if let Some(held) = entry.resident {
            self.retire(held.slot);
            self.stats.chunks_resident -= 1;
        }
        if let Some(mesh) = entry.drawing.mesh {
            if mesh.shown {
                self.shown_meshes -= 1;
            }
            self.glows_changed(pos, Some(mesh.slot), None);
            self.retire_mesh(mesh.slot, pos);
            self.stats.chunks_meshed -= 1;
        }
        let own = u32::try_from(index).expect("the held volume is small");
        if entry.shown_slots > 0 {
            let shown_end = self.shown_slot_base + self.predicted_slots;
            for slot in self.shown_slot_base..shown_end {
                if self.tables.owner[slot as usize] == own {
                    self.tables.owner[slot as usize] = NO_ENTRY;
                }
            }
        }
        if entry.shown != NO_SHOWN {
            self.unwant_shown(entry.shown as usize);
        }
        if entry.releasing {
            self.releasing_entries -= 1;
        }
        #[cfg(any(test, feature = "test-hooks"))]
        self.drawn_observer.unwant(pos);
        for (n, other) in
            entry.neighbours.into_iter().enumerate().filter(|&(_, other)| other != NO_ENTRY && other != own)
        {
            let neighbour = &mut self.tables.entries[other as usize];
            neighbour.neighbours[NEIGHBOURS - 1 - n] = NO_ENTRY;
            // A neighbour drawn keeps the mesh it has, which was made of more than is held now,
            // unless it drew from a shown slot while this chunk held one, or holds a slope. A slope
            // is shaped by what is held: a neighbour meshed again keeps its side of their edge down,
            // and a slope left as it was would not meet it. One that waited for this chunk to arrive
            // waits no longer.
            if neighbour
                .drawing
                .mesh
                .is_some_and(|mesh| entry.shown != NO_SHOWN && mesh.shown || self.api.mesh(mesh.slot).sloped)
            {
                neighbour.drawing.due = true;
            }
            neighbour.drawing.lost_neighbour |= neighbour.drawing.job.is_some();
            if neighbour.drawing.due {
                self.list(other);
            }
        }
        for column in entry.columns {
            let record = &mut self.tables.columns[column as usize];
            record.wanted_by -= 1;
            if record.wanted_by == 0 {
                record.life = Life::Leaving;
                self.leave_column(column);
            }
        }
        self.tables.free_entries.push(own);
        self.stats.chunks_wanted -= 1;
        self.stats.chunks_let_go += 1;
        self.unsettle();
        self.light_chunk_changed(pos);
        Ok(())
    }

    /// Where the client last said it looks from; `None` before it has.
    #[must_use]
    pub fn looks_from(&self) -> Option<ChunkPos> {
        self.within.map(|within| within.centre)
    }

    /// Says where the client looks from, and how many chunks each way it sees: the held volume
    /// follows,
    /// a bounded part of the way each pump. A client that looks from somewhere leaves wanting and
    /// letting go to the replica. On new ground, a view distance wider than a map square is too wide, and the
    /// parcels of chunks whose squares the view no longer touches are freed at once.
    pub fn look_from(&mut self, centre: ChunkPos, view_distance: MorkViewDistance) -> Result<(), TooWide> {
        let fits = view_distance.room().is_some_and(|(chunks, columns)| {
            chunks <= self.tables.entries.len() as u64 && columns <= self.tables.columns.len() as u64
        }) && (!self.is_faceted() || fits_a_square(view_distance.horizontal));
        let reach = |chunks: u32| i32::try_from(chunks).ok().filter(|_| fits).ok_or(TooWide);
        let (horizontal, vertical) = (reach(view_distance.horizontal)?, reach(view_distance.vertical)?);
        let coarse_beyond = view_distance.coarse_beyond;
        if self.within.is_some_and(|from| {
            (from.centre, from.horizontal, from.vertical, from.coarse_beyond)
                == (centre, horizontal, vertical, coarse_beyond)
        }) {
            return Ok(());
        }
        // The level-0 part of the view distance is the box its first coarse distance bounds.
        let near = |reach: i32| reach.min(i32::try_from(coarse_beyond[0]).unwrap_or(i32::MAX));
        let chunks = centre.chunks_in_world_around(horizontal, vertical);
        let near = centre.chunks_in_world_around(near(horizontal), near(vertical));
        // What was walked stays walked while the view distance is the same and it stays within it.
        let walked = self
            .within
            .filter(|from| {
                (from.horizontal, from.vertical, from.coarse_beyond) == (horizontal, vertical, coarse_beyond)
            })
            .map_or(Span::NONE, |from| from.walked_from(centre));
        let ground = self.within.map(|from| from.held_ground());
        let within = Within { centre, horizontal, vertical, coarse_beyond, chunks, near, ring: 0, at: 0, walked };
        self.within = Some(within);
        self.want_squares();
        // With no look before this one, nothing is wanted on new ground.
        if self.is_faceted() && ground.is_some_and(|ground| ground != within.held_ground()) {
            self.free_parcels_off_the_views_squares();
        }
        // Each entry's count is of the centre before until it is checked.
        self.recentrings = self.recentrings.wrapping_add(1);
        let stats = &mut self.stats;
        (stats.view_distance_resident, stats.view_distance_meshed, stats.near_resident, stats.near_meshed) =
            (0, 0, 0, 0);
        self.held_checks_left = self.tables.entries.len();
        self.look_again();
        Ok(())
    }

    /// The server put the client's player somewhere: what it refused as far from the player may be judged otherwise
    /// now, by the same look.
    pub fn placed_anew(&mut self) {
        self.look_again();
    }

    /// Counts a new look for the wants sent, and starts `after_look` over every entry.
    fn look_again(&mut self) {
        self.looks = self.looks.wrapping_add(1);
        self.after_look_left = self.tables.entries.len();
    }

    /// Whether the chunk at `pos` may neither be asked for nor hold a parcel nor be built: on new ground, unless its
    /// own map square and its nine columns' squares are all among those the view touches.
    fn breaks_rule(&self, pos: ChunkPos) -> bool {
        self.is_faceted()
            && !self.within.is_some_and(|within| {
                let [x, z] = within.held_ground();
                x.contains(&i64::from(pos.x)) && z.contains(&i64::from(pos.z))
            })
    }

    /// Frees the server's parcels for chunks the rule no longer lets the client hold, as nothing is built on them.
    /// What was said of them was heard when they came.
    fn free_parcels_off_the_views_squares(&mut self) {
        for index in 0..self.tables.entries.len() {
            if self.tables.places[index].is_some_and(|pos| self.breaks_rule(pos))
                && let Some((parcel, _)) = self.tables.entries[index].parcel.take()
            {
                self.shared.inbox.free(parcel.buffer);
            }
        }
    }

    /// Checks the next of the chunks held since the held volume was centred anew, as many as a
    /// pump may: each is meshed at the level its distance from the centre keeps it at, and counted
    /// in what is within the view distance.
    fn check_again(&mut self) {
        let Some(within) = self.within else { return };
        let checks = self.held_checks_left.min(self.limits.held_checks as usize);
        for _ in 0..checks {
            let index = self.next_held_check;
            self.next_held_check = (index + 1) % self.tables.entries.len();
            if self.tables.places[index].is_some() {
                self.relevel(&within, index);
                self.recount(index);
            }
        }
        self.held_checks_left -= checks;
    }

    /// What a chunk the server refused as far from the player gets, by the look of now: it stays refused while it
    /// lies outside the view distance, or was asked for in this look; else it is asked for again. False where the
    /// want found no room among the commands, to be tried again.
    fn answer_refusal(&mut self, index: usize) -> bool {
        let entry = &self.tables.entries[index];
        if entry.refused != Some(Refusal::FarFromPlayer)
            || entry.asked_in == self.looks
            || !self.within.is_some_and(|within| within.holds(entry.pos))
        {
            return true;
        }
        let (pos, full) = (entry.pos, entry.needs_full || entry.server.is_some());
        if !self.shared.send_command(Command::Want { pos, full }) {
            return false;
        }
        let entry = &mut self.tables.entries[index];
        (entry.refused, entry.ask, entry.asked_in) = (None, Ask::Owed, self.looks);
        true
    }

    /// Looks at the next of the chunks since the last look or placement, as many as a pump may. One the rule no longer
    /// lets the client hold is let go; one refused as far from the player is asked for again where the look wants it;
    /// any other gets what it needs to be as the server said. It stops at one whose command finds no room, or that is
    /// to be let go when the pump's `held_changes` are spent, `spent` of them already, and goes on from there.
    fn after_look(&mut self, spent: u32) {
        if self.after_look_left == 0 {
            return;
        }
        let mut changes = spent;
        for _ in 0..self.after_look_left.min(self.limits.held_checks as usize) {
            let index = self.next_after_look;
            if let Some(pos) = self.tables.places[index] {
                if self.breaks_rule(pos) {
                    debug_assert!(self.tables.entries[index].parcel.is_none(), "{pos:?} is on its way out");
                    if changes == self.limits.held_changes || self.unwant(pos).is_err() {
                        break;
                    }
                    changes += 1;
                    self.stats.squares.let_go += 1;
                } else if self.tables.entries[index].refused == Some(Refusal::FarFromPlayer) {
                    if !self.answer_refusal(index) {
                        break;
                    }
                } else if !self.reconcile(index) {
                    break;
                }
            }
            self.next_after_look = (index + 1) % self.tables.entries.len();
            self.after_look_left -= 1;
        }
        debug_assert!(
            self.after_look_left > 0 || self.tables.places.iter().flatten().all(|&pos| !self.breaks_rule(pos)),
            "a chunk off the view's squares is wanted still"
        );
    }

    /// The chunk at `index` is due a mesh if its mesh is of another level than `within`
    /// keeps it at. Its neighbours keep theirs, as no mesh depends on how coarse the chunks around
    /// it are drawn.
    fn relevel(&mut self, within: &Within, index: usize) {
        let entry = &self.tables.entries[index];
        let drawing = entry.drawing;
        if entry.resident.is_none() || drawing.level == within.level_keeping(entry.pos, drawing.level) {
            return;
        }
        // A chunk none of whose voxels shows a face shows none coarser either.
        let shows_nothing = drawing.level == 0
            && drawing.job.is_none()
            && drawing.mesh.is_some_and(|mesh| self.api.mesh(mesh.slot).quads == 0);
        if (drawing.mesh.is_some() || drawing.job.is_some()) && !shows_nothing {
            self.tables.entries[index].drawing.due = true;
            self.list(u32::try_from(index).expect("the held volume is small"));
        }
    }

    /// Takes the held volume a bounded step towards the view distance: wants the nearest chunks of
    /// it not yet wanted, and makes room for them by letting go the chunk farthest outside it. Returns how many it
    /// wanted or let go.
    fn follow_view_distance(&mut self) -> u32 {
        let Some(mut within) = self.within else { return 0 };
        let (mut changes, mut checks) = (0, 0);
        let mut outside = None;
        while changes < self.limits.held_changes && checks < self.limits.view_distance_checks {
            let Some(pos) = within.next() else { break };
            checks += 1;
            if !pos.in_world() || self.entry_of(pos).is_some() {
                continue;
            }
            match self.want(pos) {
                Ok(()) => changes += 1,
                Err(WantError::Full) => {
                    within.back();
                    // Records on their way to being free make the room without another chunk let go.
                    let room_is_coming = !self.tables.free_entries.is_empty()
                        && self.tables.free_columns.len() + self.dying_columns >= NEIGHBOUR_COLUMNS;
                    if room_is_coming {
                        break;
                    }
                    // Nothing comes outside the view distance while it is followed, so one scan
                    // finds all the chunks this pump may let go.
                    let outside = outside.get_or_insert_with(|| self.farthest_outside(&within));
                    let Some(farthest) = outside.pop() else { break };
                    if self.unwant(farthest).is_err() {
                        break;
                    }
                    changes += 1;
                }
                Err(WantError::QueueFull | WantError::OutOfWorld | WantError::OutsideView) => {
                    within.back();
                    break;
                }
            }
        }
        self.within = Some(within);
        changes
    }

    /// The wanted chunks farthest outside the view distance, as many as a pump may let go.
    fn farthest_outside(&self, within: &Within) -> Farthest {
        let mut farthest = Farthest::keeping(self.limits.held_changes);
        for &pos in self.tables.places.iter().flatten().filter(|&&pos| !within.holds(pos)) {
            farthest.offer(within.distance(pos), pos);
        }
        farthest
    }

    /// The record of the chunk column at `pos`, for a chunk at height `y` in chunks lit from it,
    /// made and its heights asked for if it is new.
    fn column(&mut self, pos: ColumnPos, y: i32) -> u32 {
        if let Some(column) = self.tables.column_of.get(pos.key()) {
            let record = &mut self.tables.columns[column as usize];
            record.wanted_by += 1;
            record.life = Life::Wanted;
            record.lit = (record.lit.0.min(y), record.lit.1.max(y));
            return column;
        }
        let column = self.tables.free_columns.pop().expect("the chunk's new columns were seen to have records");
        self.tables.columns[column as usize] = Column::new(pos, y);
        self.tables.heights[column as usize] = [SEEDED; AREA];
        self.tables.column_of.insert(pos.key(), column).expect("the index has room for every record");
        self.reconcile_column(column as usize);
        column
    }

    /// Tells the server that a column no chunk is lit from is let go, and gives its record up
    /// once nothing reads or writes its tops. A server that cannot be told yet is told at a later pump.
    fn leave_column(&mut self, column: u32) {
        let record = &mut self.tables.columns[column as usize];
        if record.life != Life::Leaving {
            return;
        }
        let pos = record.pos;
        if !self.shared.send_command(Command::UnwantColumn(pos)) {
            self.tables.retry_columns.put(column);
            return;
        }
        // Nothing finds the tops of a column let go any more.
        record.life = Life::Dying;
        self.pending_columns -= u32::from(record.pending.take().is_some());
        self.dying_columns += 1;
        if record.held.is_some() {
            self.stats.columns_held -= 1;
        }
        if record.inflight {
            self.api.cancel(Task::Column(column));
        }
        self.tables.column_of.remove(pos.key());
        self.bury_column(column);
        self.cracks.drop_column(pos);
        if self.is_faceted() {
            self.note_plant_column_dirty(pos);
        }
    }

    /// Frees the record of a column let go, if no job reads or writes its tops any more.
    fn bury_column(&mut self, column: u32) {
        let record = &mut self.tables.columns[column as usize];
        if record.life == Life::Dying && !record.inflight && record.pins == 0 {
            record.life = Life::Free;
            self.dying_columns -= 1;
            self.tables.free_columns.push(column);
        }
    }

    /// Asks the server for the column again, or for the first time, when it is not as the server has it.
    fn reconcile_column(&mut self, index: usize) {
        let column = &self.tables.columns[index];
        if column.fetch != Fetch::Idle || !column.is_behind() {
            return;
        }
        if self.shared.send_command(Command::WantColumn(column.pos)) {
            let column = &mut self.tables.columns[index];
            column.fetch = Fetch::Asked;
            if column.held.is_some() {
                self.stats.column_refetches += 1;
            }
        } else {
            self.tables.retry_columns.put(u32::try_from(index).expect("columns are u32"));
        }
    }

    /// Starts finding the column's tops anew, if the heights changed and nothing reads or writes them.
    fn retop(&mut self, index: usize) {
        let column = &self.tables.columns[index];
        let followed = matches!(column.life, Life::Wanted | Life::Leaving);
        let Some(pending) = column.pending.filter(|_| followed && !column.inflight && column.pins == 0) else {
            return;
        };
        let mode = if column.topped { pending } else { ColumnMode::Fresh };
        let at = ChunkPos::new(column.pos.x, 0, column.pos.z);
        // An edit's tops are those held. Without its square a column waits as it is, for the square's waking.
        if mode != ColumnMode::Edit && !self.ground_there(at) {
            return;
        }
        let job = ColumnJob { seed: self.terrain_seed, x: column.pos.x, z: column.pos.z, mode };
        let record = u32::try_from(index).expect("columns are u32");
        let task = Task::Column(record);
        if self.api.request_column(record, &job, &self.tables.heights[index], clock::now_ns()) && self.pool.submit(task)
        {
            let column = &mut self.tables.columns[index];
            (column.pending, column.inflight) = (None, true);
            self.pending_columns -= 1;
            if mode != ColumnMode::Edit {
                self.read_begins(at);
            }
        } else {
            self.api.unrequest(task);
            self.tables.retry_columns.put(record);
        }
    }

    /// The state of the column's heights and plants as held, once the server's answer for them is taken.
    pub fn column_state(&self, pos: ColumnPos) -> Option<ColumnState> {
        self.tables.columns[self.column_index(pos)?].held
    }

    /// Whether `pos` is currently followed by this replica.
    pub fn column_is_followed(&self, pos: ColumnPos) -> bool {
        self.column_index(pos).is_some()
    }

    /// The held 4-bit standing-plant removal mask of `pos`, or `None` if `pos` is not followed or
    /// its initial `ColumnState` answer has not arrived yet.
    pub fn column_plant_mask(&self, pos: ColumnPos) -> Option<u8> {
        let column = &self.tables.columns[self.column_index(pos)?];
        column.held.map(|_| column.plant_mask)
    }

    /// Drains columns whose standing-plant removal mask changed since the last drain.
    /// Returns `(written, overflow)` where `overflow` means the caller should reset its whole
    /// plant column cache.
    pub fn drain_dirty_plant_columns(&mut self, out: &mut [ColumnPos]) -> (usize, bool) {
        let len = self.dirty_plant_len;
        let overflow = self.dirty_plant_overflow || len > out.len();
        let written = len.min(out.len());
        out[..written].copy_from_slice(&self.dirty_plant_columns[..written]);
        self.dirty_plant_len = 0;
        self.dirty_plant_overflow = false;
        (written, overflow)
    }

    pub fn note_plant_column_dirty(&mut self, pos: ColumnPos) {
        self.redraw_plants(pos);
        self.light_plant_column_changed(pos);
    }

    /// What the plants of `pos` are drawn by changed, and nothing else of them.
    fn redraw_plants(&mut self, pos: ColumnPos) {
        if !self.dirty_plant_columns[..self.dirty_plant_len].contains(&pos) {
            if self.dirty_plant_len < DIRTY_PLANT_COLUMNS {
                self.dirty_plant_columns[self.dirty_plant_len] = pos;
                self.dirty_plant_len += 1;
            } else {
                self.dirty_plant_overflow = true;
            }
        }
        self.unsettle();
    }

    /// The version of the chunk the resident mesh drawn of it is of, if one is (a mesh built from
    /// a predicted shown slot is not a resident version).
    pub fn mesh_version(&self, pos: ChunkPos) -> Option<u32> {
        self.tables.entries[self.entry_of(pos)?].drawing.mesh.filter(|mesh| !mesh.shown).map(|mesh| mesh.version)
    }

    /// Whether nothing is under way that would change what is drawn until the server tells of more:
    /// no task out with the workers, no chunk listed for a mesh, to check again or waiting to try
    /// again, and no column's heights waiting for their tops. What is drawn, its light with it, is
    /// then what the replica holds: a scenario that waits for this waits for an event, not for the
    /// drawing to look still for a while.
    pub fn is_at_rest(&self) -> bool {
        debug_assert_eq!(
            self.pending_columns as usize,
            self.tables.columns.iter().filter(|column| column.pending.is_some()).count(),
            "every column waiting for its tops is counted"
        );
        !self.pool.has_tasks_out()
            && self.squares_at_rest()
            && self.tables.to_mesh.is_empty()
            && self.next_to_mesh == self.tables.meshing.len()
            && self.held_checks_left == 0
            && self.after_look_left == 0
            && self.tables.retry_entries.is_empty()
            && self.tables.retry_shown.is_empty()
            && self.tables.retry_columns.is_empty()
            && self.tables.out_of_pages.is_empty()
            && self.pending_columns == 0
    }

    /// Whether a frame drawn now is the replica's state: at rest, no light slot due or being
    /// lit, no predicted shown slot in use, and no drawn mesh built from a shown slot. It stays so
    /// until `settle_epoch` moves.
    pub fn settled(&self) -> bool {
        self.is_at_rest()
            && self.lights_settled()
            && self.shown_entries == 0
            && self.releasing_entries == 0
            && self.shown_slots_in_use() == 0
            && self.shown_meshes == 0
    }

    /// Differs when a block has been put down since it was last read, in what `collision` reads.
    pub fn placed_epoch(&self) -> u64 {
        self.placed_epoch
    }

    pub fn settle_epoch(&self) -> u64 {
        self.settle_epoch
    }

    /// Something a frame draws from changed, or will once a job is done.
    fn unsettle(&mut self) {
        self.settle_epoch += 1;
    }

    /// What the client must do to its copy of the mesh pages, until it says it has.
    pub fn pages(&mut self) -> PagesView<'_> {
        self.tables.pages.view()
    }

    pub fn pages_taken(&mut self) {
        self.tables.pages.taken();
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
        let resident = self.tables.entries[self.entry_of(pos)?].resident?;
        Some(ChunkView { state: resident.state, data: self.api.chunk_bytes(resident.slot) })
    }

    /// Whether the current world uses map-driven faceted ground.
    pub fn is_faceted(&self) -> bool {
        self.api.worldgen().is_faceted()
    }

    /// The steepest ground that is walked up on the current world's faceted ground, `None` where it has none.
    pub fn walk_limit(&self) -> Option<crate::movement::facets::Limit> {
        let worldgen = self.api.worldgen();
        worldgen.walk_limit().filter(|_| worldgen.is_faceted())
    }

    /// What each block in the session's world is.
    pub fn table(&self) -> &crate::world::block::MorkBlockTable {
        self.api.table()
    }

    /// The faceted ground for resident chunk `at`, or `None` when not held, ending, or on
    /// non-faceted worlds.
    pub fn chunk_ground(&self, at: ChunkPos) -> Option<&crate::movement::facets::ChunkGround> {
        if self.ending || !self.api.worldgen().is_faceted() {
            return None;
        }
        let resident = self.tables.entries[self.entry_of(at)?].resident?;
        self.api.ground(resident.slot)
    }

    /// The faceted ground matching what is currently drawn for chunk `at`: the ready shown
    /// overlay slot once a mesh built from it has been drawn (so predicted digs and placements
    /// take effect at once under drawn actors), else the authoritative resident slot. `None` when
    /// not held, ending, or on non-faceted worlds.
    pub fn drawn_chunk_ground(&self, at: ChunkPos) -> Option<&crate::movement::facets::ChunkGround> {
        if self.ending || !self.api.worldgen().is_faceted() {
            return None;
        }
        let entry = &self.tables.entries[self.entry_of(at)?];
        if entry.shown != shown::NO_SHOWN {
            let state = &self.tables.shown_states[entry.shown as usize];
            if state.drawn
                && let Some(slot) = state.current
            {
                return self.api.ground(slot);
            }
        }
        let resident = entry.resident?;
        self.api.ground(resident.slot)
    }

    /// The voxel at `at` in the world as the server last said, which what the player aims at reads,
    /// as the server judges by it: the newest edit heard of the voxel ahead of the chunk held, which
    /// has it only once a job builds it in. `None` where the client holds no chunk.
    pub fn voxel(&self, at: VoxelPos) -> Option<Voxel> {
        if self.ending {
            return None;
        }
        let resident = self.tables.entries[self.entry_of(at.chunk())?].resident?;
        self.heard(at).or_else(|| self.api.chunk_voxel(resident.slot, at.index()))
    }

    /// The voxel the newest edit of the voxel at `at` makes it: of the runs (`of_runs`), or a loose
    /// one (`LooseEdits`) where that is newer; `None` where there is none. What the player aims at; a
    /// prediction stands on the runs alone (`collision`).
    fn heard(&self, at: VoxelPos) -> Option<Voxel> {
        let entry = &self.tables.entries[self.entry_of(at.chunk())?];
        let held = entry.resident.map(|held| held.state.version);
        let index = u16::try_from(at.index()).expect("a voxel index fits an edit's");
        let of_runs = self.of_runs(entry, at);
        self.tables
            .loose_edits
            .loose(entry.loose)
            .filter(|loose| loose.index == index && held.is_none_or(|held| loose.version > held))
            .max_by_key(|loose| loose.version)
            .filter(|loose| of_runs.is_none_or(|run| loose.version > run.version))
            .or(of_runs)
            .map(|queued| queued.voxel)
    }

    /// The newest edit of the voxel at `at` while it waits for the job that builds it into the chunk
    /// held or is in it. Each such edit counts that follows what is under way, whether or not it
    /// follows the chunk held one version at a time, as one behind a repair need not: the server has
    /// said the voxel became that, and what the versions between did to it is older. That is a word
    /// on this voxel alone, where `heard_version` is one on the whole chunk and stops at a gap.
    fn of_runs<'a>(&'a self, entry: &Entry, at: VoxelPos) -> Option<&'a Queued> {
        let held = entry.resident.map(|held| held.state.version);
        let index = u16::try_from(at.index()).expect("a voxel index fits an edit's");
        let newest = |run| {
            self.tables
                .edits
                .iter(run)
                .filter(|queued| queued.index == index && held.is_none_or(|held| queued.version > held))
                .last()
        };
        newest(entry.queued).or_else(|| newest(entry.inflight?.run))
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
            Event::Edits(record) => self.on_edits(record, |_| {}),
            Event::Digest { pos, state } => self.on_digest(pos, state),
            Event::Refused { pos, reason } => self.on_refused(pos, reason),
            Event::ColumnState { column, state, parcel } => self.on_column_state(column, state, parcel),
            Event::ColumnDigest { column, state } => self.on_column_digest(column, state),
            Event::ColumnRefused { column, .. } => self.on_column_refused(column),
            Event::Connected { .. }
            | Event::ActorsPart { .. }
            | Event::Actor(_)
            | Event::Departure(_)
            | Event::BuildOutcome(_)
            | Event::AwaitingContent
            | Event::Declined(_)
            | Event::Trust(_)
            | Event::Closed
            | Event::Replaced
            | Event::Forgotten
            | Event::Failed(_)
            // Whoever knows where the player stands says so with it (`on_crack`).
            | Event::Crack { .. } => {}
        }
    }

    fn column_index(&self, pos: ColumnPos) -> Option<usize> {
        self.tables.column_of.get(pos.key()).map(|column| column as usize)
    }

    /// The column's heights changed (`Column::heights_changed`), so it waits for its tops.
    fn heights_changed(&mut self, index: usize, mode: ColumnMode) {
        let column = &mut self.tables.columns[index];
        self.pending_columns += u32::from(column.pending.is_none());
        column.heights_changed(mode);
    }

    fn on_column_refused(&mut self, pos: ColumnPos) {
        let Some(index) = self.column_index(pos) else { return };
        let column = &mut self.tables.columns[index];
        if std::mem::replace(&mut column.fetch, Fetch::Refused) != Fetch::Refused {
            self.stats.columns_refused += 1;
            // What the server will not say is taken as open sky: the seed's tops could be darker than
            // the sim's where edits lowered them, and a client never draws darker than the sim.
            self.tables.heights[index] = [NO_TOP; AREA];
            self.heights_changed(index, ColumnMode::Reseed);
            self.retop(index);
        }
    }

    /// Takes the server's answer: the heights and plant removal mask it sent, which replace what
    /// is held unless that is newer, and which must be the state it said they are.
    fn on_column_state(&mut self, pos: ColumnPos, state: ColumnState, parcel: Option<Parcel>) {
        let mut sent = [SEEDED; AREA];
        let decoded = parcel.map_or(Ok(0_u8), |parcel| {
            self.shared.inbox.consume(parcel, |bytes| decode_column_payload(bytes, &mut sent))
        });
        let Some(index) = self.column_index(pos) else { return };
        let column = &mut self.tables.columns[index];
        let genuine = matches!(
            decoded,
            Ok(plant_mask) if (state.version == 0 && plant_mask == 0) || column_hash(&sent, plant_mask) == state.hash
        );
        column.fetch = if genuine { Fetch::Idle } else { Fetch::Failed };
        if genuine && column.server.is_none_or(|known| state.version >= known.version) {
            column.server = Some(Word::of(state.version, state.hash));
        }
        // An answer older than what is held would take the column back in time; one of the same
        // version with another hash is the server's word against ours.
        let mut plant_dirty = false;
        if genuine && column.held.is_none_or(|held| state.version >= held.version && state != held) {
            let new_mask = decoded.expect("genuine answer decoded");
            let was_none = column.held.replace(state).is_none();
            if was_none {
                self.stats.columns_held += 1;
            }
            let heights_changed = was_none || self.tables.heights[index] != sent;
            let mask_changed = column.plant_mask != new_mask;
            column.plant_mask = new_mask;
            if heights_changed {
                self.tables.heights[index] = sent;
                self.heights_changed(index, ColumnMode::Reseed);
                self.retop(index);
            }
            plant_dirty = mask_changed;
        }
        if plant_dirty {
            self.note_plant_column_dirty(pos);
        }
        self.reconcile_column(index);
    }

    /// Hears `edit` as an `Edits` of it alone says it, as records so that a test counting this
    /// thread's allocations counts none of them.
    #[cfg(test)]
    pub(crate) fn hear_edit(&mut self, edit: crate::world::store::EditEvent) {
        let crate::world::store::EditEvent { pos, version, index, voxel, hash } = edit;
        let section = ChunkSection { pos, count: 1, last: version, check: fold_check(hash) };
        self.on_event(Event::Edits(EditsRecord::Chunk(section)));
        self.on_event(Event::Edits(EditsRecord::Voxel(ChunkEntry { pos, version, index, voxel })));
    }

    /// Hears `change` as an `Edits` of it alone says it.
    #[cfg(test)]
    pub(crate) fn hear_change(&mut self, change: crate::world::sky::ColumnEdit) {
        let crate::world::sky::ColumnEdit { column, version, index, top, hash } = change;
        let section = ColumnSection { column, count: 1, last: version, check: fold_check(hash) };
        self.on_event(Event::Edits(EditsRecord::Column(section)));
        self.on_event(Event::Edits(EditsRecord::Top(crate::protocol::ColumnEntry { column, version, index, top })));
    }

    /// Hears the `Edits` `encoder` lays, as the session's stream brings one.
    #[cfg(test)]
    pub(crate) fn hear_datagram(&mut self, encoder: &mut crate::protocol::EditsEncoder) {
        let mut bytes = Vec::new();
        encoder.finish(&mut bytes);
        for record in crate::protocol::edits_in(&bytes).expect("an Edits") {
            self.on_event(Event::Edits(record));
        }
    }

    /// Stages a record of an `Edits`, and acts on its section once that is whole. An entry that is
    /// not of the section staged is dropped, which the session's stream never sends.
    ///
    /// `taken` is then told each edit of a chunk's section, whatever the replica made of it: what
    /// hears of an edit beside the replica must not do so before the replica reads it, and a pump
    /// may end with a section part heard. Of a section with a word the world cannot hold
    /// (`Voxel::legal`) nobody is told a thing: not of its other edits either, as none is applied.
    pub fn on_edits(&mut self, record: EditsRecord, mut taken: impl FnMut(&ChunkEntry)) {
        if self.ending {
            return;
        }
        match record {
            EditsRecord::Chunk(section) => {
                let entries = [(0, Voxel::default()); MAX_SECTION_EDITS];
                self.staged = Staged::Chunk { section, len: 0, entries };
            }
            EditsRecord::Column(section) => {
                self.staged = Staged::Column { section, len: 0, entries: [(0, 0); MAX_SECTION_EDITS] };
            }
            EditsRecord::Voxel(entry) => {
                let Staged::Chunk { section, len, entries } = &mut self.staged else { return };
                if section.pos != entry.pos {
                    return;
                }
                entries[*len] = (entry.index, entry.voxel);
                *len += 1;
                if *len == usize::from(section.count) {
                    let (section, len, entries) = (*section, *len, *entries);
                    self.staged = Staged::Nothing;
                    let (table, faceted) = (self.api.table(), self.api.worldgen().is_faceted());
                    let legal = entries[..len].iter().all(|(_, voxel)| voxel.legal(table, faceted));
                    self.on_chunk_section(section, &entries[..len], legal);
                    if !legal {
                        return;
                    }
                    let first = section.last - (u32::from(section.count) - 1);
                    for (&(index, voxel), version) in entries[..len].iter().zip(first..=section.last) {
                        self.cracks.drop_edited(section.pos.voxel(usize::from(index)), version);
                        taken(&ChunkEntry { pos: section.pos, version, index, voxel });
                    }
                }
            }
            EditsRecord::Top(entry) => {
                let Staged::Column { section, len, entries } = &mut self.staged else { return };
                if section.column != entry.column {
                    return;
                }
                entries[*len] = (entry.index, entry.top);
                *len += 1;
                if *len == usize::from(section.count) {
                    let (section, len, entries) = (*section, *len, *entries);
                    self.staged = Staged::Nothing;
                    self.on_column_section(section, &entries[..len]);
                }
            }
            EditsRecord::Plant(section) => {
                self.on_plant_section(section);
            }
        }
    }

    /// The changes of a section that follow the heights held are applied together and checked
    /// once, skipping those the heights have; where they do not come out as the server said, the
    /// heights are put back. Those, and any other gap, the server's state turns into a fetch of
    /// the column.
    fn on_column_section(&mut self, section: ColumnSection, changes: &[(u8, i32)]) {
        let Some(index) = self.column_index(section.column) else { return };
        let column = &mut self.tables.columns[index];
        if column.server.is_none_or(|known| section.last > known.version) {
            column.server = Some(Word { version: section.last, check: section.check });
        }
        let first = section.last - (u32::from(section.count) - 1);
        let follows = |held: &ColumnState| held.version < section.last && held.version >= first - 1;
        if let Some(held) = column.held.filter(follows) {
            let had = (held.version + 1 - first) as usize;
            let heights = &mut self.tables.heights[index];
            let before = *heights;
            for &(at, top) in &changes[had..] {
                heights[usize::from(at)] = top;
            }
            let hash = column_hash(heights, column.plant_mask);
            if fold_check(hash) == section.check {
                column.held = Some(ColumnState { version: section.last, hash });
                self.heights_changed(index, ColumnMode::Edit);
                self.stats.column_edits_applied += (changes.len() - had) as u64;
                self.retop(index);
            } else {
                *heights = before;
            }
        }
        self.reconcile_column(index);
    }

    /// Applies one live standing-plant removal run (`DESIGN-obstacles.md` §4) when it follows the
    /// unified column version held and matches `section.check`. Any gap or hash mismatch turns
    /// into a `WantColumn` refetch via `reconcile_column`. Skylight and terrain meshes are never
    /// dirtied (`D-DN5S2O3ILYK6OQWP`).
    fn on_plant_section(&mut self, section: PlantSection) {
        let Some(index) = self.column_index(section.column) else { return };
        let column = &mut self.tables.columns[index];
        if column.server.is_none_or(|known| section.last > known.version) {
            column.server = Some(Word { version: section.last, check: section.check });
        }
        let first = section.last - (u32::from(section.count) - 1);
        let follows = |held: &ColumnState| held.version < section.last && held.version >= first - 1;
        let mut plant_dirty = false;
        if let Some(held) = column.held.filter(follows) {
            let new_mask = column.plant_mask | section.mask;
            let hash = column_hash(&self.tables.heights[index], new_mask);
            if fold_check(hash) == section.check {
                plant_dirty = column.plant_mask != new_mask;
                column.plant_mask = new_mask;
                column.held = Some(ColumnState { version: section.last, hash });
                self.stats.column_edits_applied += u64::from(section.last - held.version);
            }
        }
        if plant_dirty {
            self.note_plant_column_dirty(section.column);
        }
        self.reconcile_column(index);
    }

    fn on_column_digest(&mut self, pos: ColumnPos, state: ColumnState) {
        let Some(index) = self.column_index(pos) else { return };
        let column = &mut self.tables.columns[index];
        if column.fetch == Fetch::Failed {
            column.fetch = Fetch::Idle;
        }
        // One older than the server's latest word says nothing of what is held.
        let current = column.server.is_none_or(|known| state.version >= known.version);
        let apart = column.held.filter(|held| current && held.version == state.version && held.hash != state.hash);
        if let Some(held) = apart {
            column.server = Some(Word::against(state.version, state.hash, held.hash));
        } else if column.server.is_none_or(|known| state.version > known.version) {
            column.server = Some(Word::of(state.version, state.hash));
        }
        self.reconcile_column(index);
    }

    fn entry_of(&self, pos: ChunkPos) -> Option<usize> {
        self.tables.by_pos.get(pos).map(|index| index as usize)
    }

    fn on_refused(&mut self, pos: ChunkPos, reason: Refusal) {
        let Some(index) = self.entry_of(pos) else { return };
        let entry = &mut self.tables.entries[index];
        entry.ask = Ask::Open;
        let first = entry.refused.replace(reason).is_none();
        // One refused as far is asked for again after a look, so it is no chunk the client goes without.
        let far = reason == Refusal::FarFromPlayer;
        if first {
            self.stats.wants_refused += u32::from(!far);
            // Its neighbours waited for it to arrive; they are meshed without it now.
            self.touch(index);
        }
        self.reconcile(index);
        if far {
            let entry = &self.tables.entries[index];
            let near = self.within.is_some_and(|within| within.holds(entry.pos));
            // Still refused though it was asked for from where the client looks now.
            if entry.refused.is_some() && near && entry.asked_in == self.looks {
                self.stats.wants_far += 1;
            }
        }
    }

    fn on_chunk_state(&mut self, pos: ChunkPos, state: ChunkState, parcel: Option<Parcel>) {
        let Some(index) = self.entry_of(pos) else {
            if let Some(parcel) = parcel {
                self.shared.inbox.free(parcel.buffer);
            }
            return;
        };
        let leaving = self.breaks_rule(pos);
        let entry = &mut self.tables.entries[index];
        entry.ask = Ask::Open;
        // A refusal the chunk had was of a want before the one this answers.
        entry.refused = None;
        if entry.server.is_none_or(|known| state.version >= known.version) {
            entry.hear(state);
        }
        // Nothing is built for a chunk on its way out: its parcel is not kept, and its queued edits stay as they are.
        // If the view turns back first, `after_look` finds it by what was heard here.
        if leaving {
            if let Some(parcel) = parcel {
                self.shared.inbox.free(parcel.buffer);
            }
            return;
        }
        // An answer older than what is held or under way would take the chunk back in time. One
        // older than the edits queued is no use either, unless the chunk needs a whole one to reach
        // them or to be repaired: they are built on top of it. With nothing held or under way, one
        // the edits go on from, or newer than they are, is of use, whatever has been heard since.
        let outdated = match entry.base() {
            None => entry.queued.reach_from(state.version).is_none(),
            Some(base) => {
                let server = entry.server.map_or(state.version, |server| server.version);
                let needed = entry.needs_full || entry.falls_short_of(server);
                state.version < if needed { base } else { entry.head().unwrap_or(base) }
            }
        };
        // The answer for a chunk never edited carries no parcel; edits of it can overtake it, and
        // are built on the generated chunk.
        let overtaken = parcel.is_none()
            && state.version == 0
            && entry.base().is_none()
            && entry.queued.first_version().is_some()
            && !outdated;
        if let Some(parcel) = parcel {
            if outdated {
                self.shared.inbox.free(parcel.buffer);
            } else {
                if let Some((older, _)) = entry.parcel.replace((parcel, state)) {
                    self.shared.inbox.free(older.buffer);
                }
                // What the chunk has of the run is read until it is installed.
                let held = entry.held_version();
                self.tables.edits.let_go_through(
                    &mut entry.queued,
                    state.version,
                    &mut self.tables.loose_edits,
                    &mut entry.loose,
                    held,
                );
            }
        }
        if overtaken && self.generate(index, state.hash) {
            return;
        }
        self.reconcile(index);
    }

    /// Gives the chunk as the seed makes it, which the server said hashes to `hash`, to a worker;
    /// false where that waits for room.
    fn generate(&mut self, index: usize, hash: u64) -> bool {
        let job = Job {
            kind: JobKind::Generate,
            pos: self.tables.entries[index].pos,
            seed: self.terrain_seed,
            version: 0,
            expected_hash: hash,
            source: 0,
            input_len: 0,
            record: 0,
        };
        self.request(index, &job, Word::of(0, hash), &[])
    }

    /// A section that follows the newest version heard of or under way is queued behind it, the
    /// edits it holds of versions already there skipped. One past a gap starts the queue over:
    /// what the server's state then brings, a whole chunk, may reach it, and it is built on top of
    /// that. A section that is not `legal`, for a word of it that the world cannot hold, is neither
    /// queued nor kept loose, since what waits there is read as the world, and one the full pool has no room for is dropped with what was queued
    /// before it: either leaves a gap, which the server's state turns into a refetch. A run let go
    /// for a gap, and what of a section is not queued for being no newer than the head, is kept
    /// loose.
    fn on_chunk_section(&mut self, section: ChunkSection, edits: &[(u16, Voxel)], legal: bool) {
        let Some(index) = self.entry_of(section.pos) else { return };
        // What the player aims at reads it at once (`voxel`), before a job builds it in.
        self.unsettle();
        // Before any of it is kept. An entry listed and given nothing is taken off by the next pump.
        self.tables.editing.insert_ascending(u32::try_from(index).expect("the held volume is small"));
        let entry = &mut self.tables.entries[index];
        entry.heard_again();
        let target = Word { version: section.last, check: section.check };
        // A digest may have told of this version before its edits arrived; they still apply.
        let unseen = entry.server.is_none_or(|known| known.version <= section.last);
        let first = section.last - (u32::from(section.count) - 1);
        let head = entry.head();
        let held_version = entry.held_version();
        let mut filled = false;
        if unseen && legal && head.is_none_or(|head| section.last > head) {
            // Ahead of the head by more than one: what is between was missed.
            if head.is_some_and(|head| head + 1 < first) {
                self.tables.edits.let_go(
                    &mut entry.queued,
                    &mut self.tables.loose_edits,
                    &mut entry.loose,
                    held_version,
                );
            }
            let skipped = head.map_or(0, |head| (head + 1).saturating_sub(first)) as usize;
            let arrived_ns = clock::now_ns();
            // The range ends at the section's last: one that did not would pass the last version there is.
            for (at, (&(voxel_index, voxel), version)) in
                edits.iter().zip(first..=section.last).enumerate().skip(skipped)
            {
                let check = (version == section.last).then_some(section.check);
                let queued = Queued { version, index: voxel_index, voxel, check, arrived_ns };
                // One heard before and kept loose is of the run from here: an edit stands once.
                self.tables.loose_edits.forget_loose(&mut entry.loose, |loose| loose == version);
                if !self.tables.edits.push(&mut entry.queued, queued) {
                    self.tables.edits.clear(&mut entry.queued);
                    self.tables.loose_edits.go_without(&mut entry.loose, held_version, section.last);
                    self.stats.edit_pool_full += (edits.len() - at) as u64;
                    break;
                }
                filled |= voxel.block() != AIR;
            }
        }
        if entry.server.is_none_or(|known| target.version > known.version) {
            entry.server = Some(target);
        }
        // A section queued is the server's newest word, so `collision` reads it from here on where the chunk is current:
        // one that is not waits to be repaired whole.
        if filled && entry.is_current() {
            self.placed_epoch += 1;
        }
        if legal {
            self.keep_unqueued(index, section, edits);
        } else {
            self.tables.loose_edits.go_without(&mut entry.loose, held_version, section.last);
        }
        self.reconcile(index);
    }

    /// Keeps loose, for the aim to read, those of a section's edits that neither the chunk held has
    /// nor a run holds: a newer edit took the run past them.
    fn keep_unqueued(&mut self, index: usize, section: ChunkSection, edits: &[(u16, Voxel)]) {
        let entry = &mut self.tables.entries[index];
        let held = entry.held_version();
        let first = section.last - (u32::from(section.count) - 1);
        let arrived_ns = clock::now_ns();
        for (&(voxel_index, voxel), version) in edits.iter().zip(first..=section.last) {
            if version <= held
                || entry.queued.holds(version)
                || entry.inflight.is_some_and(|job| job.run.holds(version))
                || self.tables.loose_edits.loose(entry.loose).any(|loose| loose.version == version)
            {
                continue;
            }
            let loose = Queued { version, index: voxel_index, voxel, check: None, arrived_ns };
            self.tables.loose_edits.keep_loose(&mut entry.loose, held, loose);
        }
    }

    fn on_digest(&mut self, pos: ChunkPos, state: ChunkState) {
        let Some(index) = self.entry_of(pos) else { return };
        let entry = &mut self.tables.entries[index];
        entry.heard_again();
        // One of what is held, at the version of the word, takes back a word against it.
        let confirms = entry.resident.is_some_and(|held| held.state == state);
        if entry
            .server
            .is_none_or(|known| state.version > known.version || (confirms && state.version == known.version))
        {
            entry.hear(state);
        }
        if let Some(held) = entry.resident.filter(|held| held.state != state && state.version >= held.state.version) {
            self.stats.digests_differing += 1;
            if held.state.version == state.version {
                // The same version with another hash: what is held is wrong, whatever the edits say.
                if entry.server.is_none_or(|known| state.version >= known.version) {
                    entry.server = Some(Word::against(state.version, state.hash, held.state.hash));
                }
                entry.needs_full = true;
            }
        }
        self.reconcile(index);
    }

    /// Gives up what a refused chunk was still to be built from, the server's parcel and the edits heard: the
    /// server follows it no longer, so none of it is built, and it holds a buffer of the inbox and places in
    /// pools that other chunks share. What is resident stays, and what is under way gives its own back when done.
    /// The edits count as heard and not kept, so that an older one that comes late does not stand for them.
    fn give_up_waiting(&mut self, index: usize) {
        let entry = &mut self.tables.entries[index];
        let loose = self.tables.loose_edits.loose(entry.loose).map(|queued| queued.version);
        let newest = loose.chain(entry.queued.last().map(|last| last.version)).max();
        if let Some((parcel, _)) = entry.parcel.take() {
            self.shared.inbox.free(parcel.buffer);
        }
        self.tables.edits.clear(&mut entry.queued);
        if let Some(newest) = newest {
            let held = entry.held_version();
            self.tables.loose_edits.go_without(&mut entry.loose, held, newest);
            self.tables.loose_edits.forget_loose(&mut entry.loose, |_| true);
            // What the aim reads of the chunk may have changed.
            self.unsettle();
        }
    }

    /// Does the next thing a chunk needs to be what the server says, if it is idle. A chunk whose
    /// server state is ahead of its contiguous chain (a missed edit, a full edit pool or a
    /// mismatched hash) lets go of the queued edits from before the gap and asks for a whole chunk at
    /// once, without waiting for an in-flight job. Those heard past the gap stay queued for what it
    /// brings. False where a want it had to send found no room among the commands; the entry is then listed to be
    /// tried again.
    fn reconcile(&mut self, index: usize) -> bool {
        if self.breaks_rule(self.tables.entries[index].pos) {
            return true;
        }
        if self.tables.entries[index].refused.is_some() {
            self.give_up_waiting(index);
            let told = self.answer_refusal(index);
            if !told {
                self.retry(index);
            }
            return told;
        }
        let mut told = true;
        let entry = &mut self.tables.entries[index];
        if let Some(server) = entry.server {
            if let Some(held) = entry.resident.filter(|held| Word::from(held.state) == server) {
                // Where the whole hashes are known to differ, only a chunk installed, or the held
                // hash told again, makes this one current.
                if !entry.is_disproved(held.state) {
                    entry.needs_full = false;
                }
            } else {
                let gapped = if entry.needs_full {
                    entry.repair_head().is_none_or(|head| server.version > head)
                } else {
                    entry.falls_short_of(server.version)
                };
                if gapped {
                    // Edits from before a gap are no use to build on: the chunk that answers has them.
                    if entry.queued.last().is_some_and(|last| server.version > last.version) {
                        let held = entry.held_version();
                        self.tables.edits.let_go(
                            &mut entry.queued,
                            &mut self.tables.loose_edits,
                            &mut entry.loose,
                            held,
                        );
                    }
                    if entry.ask == Ask::Open {
                        told = self.ask_full(index);
                    }
                    if self.tables.entries[index].parcel.is_none() {
                        return told;
                    }
                }
            }
        }
        let entry = &self.tables.entries[index];
        if entry.inflight.is_some() {
            return told;
        }
        if entry.parcel.is_none() && self.start_queued_edit(index) {
            return told;
        }
        let entry = &self.tables.entries[index];
        if let Some((parcel, state)) = entry.parcel {
            let job = Job {
                kind: JobKind::Install,
                pos: entry.pos,
                seed: self.terrain_seed,
                version: state.version,
                expected_hash: state.hash,
                source: parcel.buffer,
                input_len: parcel.len,
                record: 0,
            };
            if self.request(index, &job, state.into(), &[]) {
                self.tables.entries[index].parcel = None;
            }
            return told;
        }
        let Some(server) = entry.server else { return told };
        if entry.resident.is_some_and(|held| Word::from(held.state) == server) {
            return told;
        }
        if server.version == 0 && !entry.needs_full {
            let hash = entry.told_whole.expect("only an answer or a digest says version 0").hash;
            self.generate(index, hash);
        } else if entry.ask == Ask::Open {
            told = self.ask_full(index);
        }
        told
    }

    /// Builds the run of queued edits that follows the chunk as held, as many as one job takes;
    /// true when that is under way, or waits for a slot or a record.
    fn start_queued_edit(&mut self, index: usize) -> bool {
        let entry = &mut self.tables.entries[index];
        // What waits for a repair stays queued for it.
        let Some(held) = entry.resident.filter(|_| !entry.needs_full) else { return false };
        self.tables.edits.drop_through(&mut entry.queued, held.state.version);
        // Something between was missed; the server's state will bring the whole chunk.
        // A first version is at least 1, so the one before it is a number whatever is held.
        if entry.queued.first_version().map(|first| first - 1) != Some(held.state.version) {
            return false;
        }
        let (pos, queued) = (entry.pos, entry.queued);
        let mut run = [OverlayVoxel::default(); MAX_RUN_EDITS];
        // The run ends where a section does, which is where the server said what the chunk is.
        let mut end = None;
        for (at, (slot, queued)) in run.iter_mut().zip(self.tables.edits.iter(queued)).enumerate() {
            *slot = OverlayVoxel { index: queued.index, voxel: queued.voxel };
            if let Some(check) = queued.check {
                end = Some((at + 1, Word { version: queued.version, check }));
            }
        }
        let (count, last) = end.expect("a queue ends a section within a job's edits of its head");
        let Some(record) = self.tables.free_records.pop() else {
            self.retry(index);
            return true;
        };
        let job = Job {
            kind: JobKind::Edit,
            pos,
            seed: self.terrain_seed,
            version: last.version,
            expected_hash: u64::from(last.check),
            source: held.slot,
            input_len: 0,
            record,
        };
        if self.request(index, &job, last, &run[..count]) {
            let taken = self.tables.edits.split(&mut self.tables.entries[index].queued, count);
            self.tables.entries[index].inflight.as_mut().expect("just requested").run = taken;
        } else {
            self.tables.free_records.push(record);
        }
        true
    }

    /// Asks for the whole chunk; false, with the entry listed to be tried again, where the want found no room.
    fn ask_full(&mut self, index: usize) -> bool {
        let pos = self.tables.entries[index].pos;
        // What is held of the chunk is in doubt, and so is what was said of its blocks.
        self.cracks.drop_chunk(pos);
        let sent = self.shared.send_command(Command::Want { pos, full: true });
        if sent {
            let entry = &mut self.tables.entries[index];
            (entry.ask, entry.asked_in) = (Ask::Owed, self.looks);
            self.stats.refetches += 1;
        } else {
            self.retry(index);
        }
        sent
    }

    /// Lists the entry's work, which found no room, to be tried again.
    fn retry(&mut self, index: usize) {
        self.tables.retry_entries.put(u32::try_from(index).expect("the held volume is small"));
    }

    /// Lists an entry whose overlay build found no free shown slot, to be tried again.
    pub(super) fn retry_shown(&mut self, index: usize) {
        self.tables.retry_shown.put(u32::try_from(index).expect("the held volume is small"));
    }

    /// Gives `job`, which makes the chunk `target`, a free slot and a worker; false, with the
    /// work listed to be tried again, when there is no slot or the queue is full. `run` is the
    /// edits of an edit job, empty for others.
    fn request(&mut self, index: usize, job: &Job, target: Word, run: &[OverlayVoxel]) -> bool {
        let reads = matches!(job.kind, JobKind::Generate | JobKind::Install);
        // Not listed to be tried again: the parcel or the word waits as it is, for the square's waking.
        if reads && !self.ground_there(job.pos) {
            return false;
        }
        let Some(slot) = self.tables.free_slots.pop() else {
            self.retry(index);
            return false;
        };
        let requested = if job.kind == JobKind::Edit {
            self.api.request_edit(slot, job, run, clock::now_ns())
        } else {
            self.api.request_chunk(slot, job, clock::now_ns())
        };
        if !requested || !self.pool.submit(Task::Chunk(slot)) {
            self.api.unrequest(Task::Chunk(slot));
            self.tables.free_slots.push(slot);
            self.retry(index);
            return false;
        }
        if reads {
            self.read_begins(job.pos);
        }
        if job.kind == JobKind::Edit {
            // The job reads the chunk it edits, which may be let go before it is done.
            self.tables.pins[job.source as usize] += 1;
        }
        self.tables.owner[slot as usize] = u32::try_from(index).expect("the held volume is small");
        self.tables.entries[index].inflight = Some(Inflight { slot, target, run: EditQueue::EMPTY });
        true
    }

    /// Takes what the workers have finished, tries again what found no room, follows the view
    /// distance and meshes what is due, each as far as a pump may.
    pub fn advance(&mut self) {
        self.advance_at(clock::now_ns());
    }

    /// `advance` with the time given that the beams' boxes wait by.
    fn advance_at(&mut self, now: u64) {
        while let Some(light) = self.pool.next_shade_done() {
            self.complete_shade(light);
        }
        for _ in 0..self.limits.completions {
            let Some(task) = self.pool.next_done() else { break };
            match task {
                Task::Chunk(slot) => self.complete(slot),
                Task::Mesh(mesh) => self.complete_mesh(mesh),
                Task::Column(column) => self.complete_column(column),
                Task::Light(light) => self.complete_light(light),
                Task::Cone(cone) => self.complete_cone(cone),
                Task::Shade(light) => self.complete_shade(light),
                Task::Square(slot) => self.complete_square(slot),
            }
        }
        self.follow_squares();
        self.try_again();
        self.wake_out_of_pages();
        let spent = self.follow_view_distance();
        self.after_look(spent);
        self.check_again();
        self.mesh_listed();
        self.light_due();
        self.beam_due(now);
        self.merge_lights();
        match self.shade.mode() {
            ShadeMode::InStep => self.shade_in_step_due(),
            ShadeMode::Workers => self.shade_due(),
        }
        self.unlist_edited();
        #[cfg(debug_assertions)]
        self.check_readers();
    }

    /// Takes off the list of entries with edits those that have none left: built in, given up or let go. It costs by
    /// what is listed.
    fn unlist_edited(&mut self) {
        let Tables { editing, entries, loose_edits, .. } = &mut self.tables;
        editing.retain(|index| entries[index as usize].has_edits(loose_edits));
    }

    /// Tries again the work that found no slot or no room in a queue. Work that finds none again
    /// is listed again and ends the tries, as the rest would find none either.
    fn try_again(&mut self) {
        for _ in 0..self.limits.retries {
            let Some(column) = self.tables.retry_columns.take() else { break };
            match self.tables.columns[column as usize].life {
                Life::Wanted => {
                    self.reconcile_column(column as usize);
                    self.retop(column as usize);
                }
                Life::Leaving => self.leave_column(column),
                Life::Dying | Life::Free => {}
            }
            if self.tables.retry_columns.contains(column) {
                break;
            }
        }
        for _ in 0..self.limits.retries {
            let Some(index) = self.tables.retry_entries.take() else { break };
            if self.tables.places[index as usize].is_some() {
                self.reconcile(index as usize);
                self.try_start_overlay(index as usize);
            }
            if self.tables.retry_entries.contains(index) {
                break;
            }
        }
        for _ in 0..self.limits.retries {
            let Some(index) = self.tables.retry_shown.take() else { break };
            if self.tables.places[index as usize].is_some() {
                self.try_start_overlay(index as usize);
            }
            if self.tables.retry_shown.contains(index) {
                break;
            }
        }
    }

    /// Checks the entries listed for a mesh, as many as a pump may, oldest list first. Those
    /// listed while a list is checked wait for it to end, so none waits behind later ones.
    fn mesh_listed(&mut self) {
        if self.next_to_mesh == self.tables.meshing.len() {
            // The two lists trade places, each keeping the capacity it was made with.
            self.tables.meshing.clear();
            std::mem::swap(&mut self.tables.to_mesh, &mut self.tables.meshing);
            self.next_to_mesh = 0;
        }
        for _ in 0..self.limits.mesh_checks {
            // In the order listed, which is nearest first as the held volume fills.
            let Some(&index) = self.tables.meshing.as_slice().get(self.next_to_mesh) else { break };
            self.next_to_mesh += 1;
            self.tables.entries[index as usize].drawing.listed = false;
            if let Err(NotMeshed::NoRoom) = self.mesh(index as usize) {
                // A mesh slot or queue room freed by a completion is what changes the answer, for
                // this entry and the rest alike.
                self.list(index);
                break;
            }
        }
    }

    /// Lists an entry to be checked for a mesh.
    fn list(&mut self, index: u32) {
        if !std::mem::replace(&mut self.tables.entries[index as usize].drawing.listed, true) {
            self.tables.to_mesh.push(index);
        }
    }

    /// The chunk at `index` changed its drawn appearance (e.g. a shown overlay): unsettle and mark
    /// it and each neighbour held next to it due a new mesh without invalidating resident-only
    /// actor lights or beam cones.
    pub(super) fn touch_meshes(&mut self, index: usize) {
        self.unsettle();
        for neighbour in self.tables.entries[index].neighbours {
            if neighbour != NO_ENTRY {
                self.tables.entries[neighbour as usize].drawing.due = true;
                self.list(neighbour);
            }
        }
    }

    /// The resident chunk or refusal at `index` changed: invalidate actor lights and beam cones
    /// that read `entry.resident`, then mark it and each neighbour held next to it due a new mesh.
    fn touch(&mut self, index: usize) {
        self.light_chunk_changed(self.tables.entries[index].pos);
        self.touch_meshes(index);
    }

    /// Meshes the chunk if it is due one and all it is lit from is there.
    fn mesh(&mut self, index: usize) -> Result<(), NotMeshed> {
        let entry = &self.tables.entries[index];
        let Some(held) = entry.resident.filter(|_| entry.drawing.due && entry.drawing.job.is_none()) else {
            return Err(NotMeshed::Waiting);
        };
        // It stays due, for the square's waking to list it.
        if !self.mesh_ground_there(entry.pos) {
            return Err(NotMeshed::Waiting);
        }
        let mut sources = [NO_SLOT; NEIGHBOURS];
        for (n, &neighbour_idx) in entry.neighbours.iter().enumerate() {
            if neighbour_idx == NO_ENTRY {
                continue;
            }
            let neighbour = &self.tables.entries[neighbour_idx as usize];
            let Some(neighbour_held) = neighbour.resident else {
                if neighbour.refused.is_none() {
                    return Err(NotMeshed::Waiting);
                }
                continue;
            };
            if neighbour.shown != NO_SHOWN {
                let shown = &self.tables.shown_states[neighbour.shown as usize];
                if let Some(slot) = shown.current
                    && shown.building == BuildingPhase::None
                    && !shown.dirty
                    && shown.resident_version == neighbour_held.state.version
                {
                    sources[n] = slot;
                } else {
                    return Err(NotMeshed::Waiting);
                }
            } else if neighbour.releasing && neighbour_held.state.version < neighbour.release_version {
                return Err(NotMeshed::Waiting);
            } else {
                sources[n] = neighbour_held.slot;
            }
        }
        if entry.columns.iter().any(|&column| !self.tables.columns[column as usize].is_lit()) {
            self.tables.entries[index].drawing.awaits_columns = true;
            return Err(NotMeshed::Waiting);
        }
        #[cfg(any(test, feature = "test-hooks"))]
        for (n, &neighbour_idx) in entry.neighbours.iter().enumerate() {
            if neighbour_idx != NO_ENTRY {
                let neighbour = &self.tables.entries[neighbour_idx as usize];
                if self.drawn_observer.is_writing(neighbour.pos)
                    && neighbour.resident.is_some_and(|r| sources[n] == r.slot)
                {
                    self.drawn_checks.resident_source_while_writing += 1;
                }
            }
        }
        let level = self.within.map_or(0, |within| match entry.drawing.mesh {
            Some(_) => within.level_keeping(entry.pos, entry.drawing.level),
            None => within.level(entry.pos),
        });
        let job = MeshJob {
            pos: entry.pos,
            version: held.state.version,
            level: u32::from(level),
            sources,
            columns: entry.columns,
            ramp_cap: self.ramp_cap,
        };
        let Some(mesh) = self.tables.free_meshes.pop() else { return Err(NotMeshed::NoRoom) };
        if !self.api.request_mesh(mesh, &job, clock::now_ns()) || !self.pool.submit(Task::Mesh(mesh)) {
            self.api.unrequest(Task::Mesh(mesh));
            self.tables.free_meshes.push(mesh);
            return Err(NotMeshed::NoRoom);
        }
        for source in sources.into_iter().filter(|&source| source != NO_SLOT) {
            self.tables.pins[source as usize] += 1;
        }
        for column in job.columns {
            self.tables.columns[column as usize].pins += 1;
        }
        self.mesh_read_begins(job.pos);
        self.tables.mesh_owner[mesh as usize] = u32::try_from(index).expect("the held volume is small");
        let drawing = &mut self.tables.entries[index].drawing;
        (drawing.job, drawing.due, drawing.level, drawing.lost_neighbour) = (Some(mesh), false, level, false);
        Ok(())
    }

    /// Returns `(any_from_shown, stale_shown)` across all sources of a completing mesh job: whether
    /// any source was a shown slot, and whether any shown source is no longer that neighbour's
    /// active `current` slot.
    fn mesh_shown_sources(&self, index: usize, sources: &[u32; NEIGHBOURS]) -> (bool, bool) {
        let mut any_from_shown = false;
        let mut stale_shown = false;
        for (k, &source) in sources.iter().enumerate() {
            if source != NO_SLOT && self.is_shown_slot(source) {
                any_from_shown = true;
                let nb_idx = self.tables.entries[index].neighbours[k];
                if nb_idx == NO_ENTRY {
                    stale_shown = true;
                } else {
                    let nb_shown = self.tables.entries[nb_idx as usize].shown;
                    if nb_shown == NO_SHOWN || self.tables.shown_states[nb_shown as usize].current != Some(source) {
                        stale_shown = true;
                    }
                }
            }
        }
        (any_from_shown, stale_shown)
    }

    fn complete_mesh(&mut self, mesh: u32) {
        let task = Task::Mesh(mesh);
        self.api.delivered(task);
        self.unsettle();
        let owner = std::mem::replace(&mut self.tables.mesh_owner[mesh as usize], NO_ENTRY);
        let job = self.api.mesh_job(mesh);
        self.mesh_read_ends(job.pos);
        for source in job.sources.into_iter().filter(|&source| source != NO_SLOT) {
            self.unpin(source);
        }
        for column in job.columns {
            self.tables.columns[column as usize].pins -= 1;
            // The heights may have changed while the tops were being read, or the column been let go.
            self.retop(column as usize);
            self.bury_column(column);
        }
        let outcome = self.api.state(task);
        let ready = outcome == SlotState::Ready;
        if ready && job.sources.iter().any(|&slot| slot != NO_SLOT && self.is_shown_slot(slot)) {
            self.shown_remeshes = self.shown_remeshes.saturating_add(1);
        }
        if owner == NO_ENTRY {
            // The chunk was let go while it was meshed: the pages its mesh took were never drawn.
            self.stats.jobs_orphaned += 1;
            if ready {
                self.free_pages(mesh);
            }
            assert!(self.api.release(task), "a mesh slot given back had its completion delivered");
            self.tables.free_meshes.push(mesh);
            return;
        }
        let index = owner as usize;
        self.tables.entries[index].drawing.job = None;
        if ready {
            let own_source = job.sources[neighbour(0, 0, 0)];
            let own_from_shown = own_source != NO_SLOT && self.is_shown_slot(own_source);
            let (any_from_shown, stale_shown) = self.mesh_shown_sources(index, &job.sources);
            let state_idx = self.tables.entries[index].shown;
            let own_stale_resident = !own_from_shown && {
                let entry = &self.tables.entries[index];
                let drawn =
                    entry.releasing || (state_idx != NO_SHOWN && self.tables.shown_states[state_idx as usize].drawn);
                drawn && (state_idx != NO_SHOWN || job.version < entry.release_version)
            };
            if stale_shown || own_stale_resident {
                // Discard a stale mesh so a denied/released/superseded shown slot never flashes
                // (on its own chunk or any neighbour) and an already-drawn shown slot never
                // flickers back to an older resident mesh.
                self.free_pages(mesh);
                assert!(self.api.release(task), "a mesh slot given back had its completion delivered");
                self.tables.free_meshes.push(mesh);
                self.tables.entries[index].drawing.due = true;
                self.list(u32::try_from(index).expect("the held volume is small"));
                return;
            }
            #[cfg(any(test, feature = "test-hooks"))]
            {
                let pos = self.tables.entries[index].pos;
                if own_from_shown {
                    self.drawn_checks.shown_meshes_drawn += 1;
                    self.drawn_observer.on_shown_drawn(pos);
                } else if self.drawn_observer.on_resident_drawn(pos, job.version) {
                    self.drawn_checks.resident_drawn_below_landed += 1;
                }
            }
            self.draw(index, Mesh { slot: mesh, version: job.version, shown: any_from_shown });
            if own_from_shown {
                self.tables.shown_states[state_idx as usize].drawn = true;
            } else {
                let entry = &mut self.tables.entries[index];
                if entry.releasing && job.version >= entry.release_version {
                    entry.releasing = false;
                    entry.release_version = 0;
                    self.releasing_entries -= 1;
                }
            }
            self.recount(index);
        } else {
            assert!(self.api.release(task), "a mesh slot given back had its completion delivered");
            self.tables.free_meshes.push(mesh);
            if outcome == SlotState::Failed {
                // Out of pages, which the workers count: the chunk keeps what it had, and is meshed
                // again once pages are given back.
                self.tables.entries[index].drawing.due = true;
                self.tables.out_of_pages.put(owner);
                self.pages_freed = false;
                return;
            }
        }
        if self.tables.entries[index].drawing.due {
            self.list(u32::try_from(index).expect("the held volume is small"));
        }
    }

    /// Draws `mesh`, just made for the chunk at `index`, in place of the one drawn of it.
    fn draw(&mut self, index: usize, mesh: Mesh) {
        let pos = self.tables.entries[index].pos;
        let made = self.api.mesh(mesh.slot);
        self.tables.pages.show(pos, self.api.page_chain(made.first_page), made.trim_pages);
        if mesh.shown {
            self.shown_meshes += 1;
        }
        self.glows_changed(pos, self.tables.entries[index].drawing.mesh.map(|old| old.slot), Some(mesh.slot));
        if made.quads > 0 {
            self.square_drawn(pos);
        }
        let drawing = &mut self.tables.entries[index].drawing;
        // As `unwant` marks a mesh drawn: this one was still being made then.
        drawing.due |= drawing.lost_neighbour && made.sloped;
        match drawing.mesh.replace(mesh) {
            Some(old) => {
                if old.shown {
                    self.shown_meshes -= 1;
                }
                self.retire_mesh(old.slot, pos);
            }
            None => self.stats.chunks_meshed += 1,
        }
    }

    /// Stops drawing the mesh of the chunk at `pos` and gives back what it holds.
    fn retire_mesh(&mut self, mesh: u32, pos: ChunkPos) {
        let shown = self.api.mesh(mesh);
        self.tables.pages.hide(pos, self.api.page_chain(shown.first_page), shown.trim_pages);
        self.free_pages(mesh);
        assert!(self.api.release(Task::Mesh(mesh)), "a mesh slot given back had its completion delivered");
        self.tables.free_meshes.push(mesh);
    }

    fn free_pages(&mut self, mesh: u32) {
        self.api.free_pages(self.api.mesh(mesh).first_page);
        self.pages_freed = true;
    }

    /// Lists again, as many as a pump may, the chunks whose meshes found no pages, while pages
    /// given back since the last such mesh may be enough for them.
    fn wake_out_of_pages(&mut self) {
        if !self.pages_freed {
            return;
        }
        for _ in 0..self.limits.retries {
            let Some(index) = self.tables.out_of_pages.take() else { break };
            if self.tables.places[index as usize].is_some() {
                self.list(index);
            }
        }
    }

    fn complete_column(&mut self, column: u32) {
        let task = Task::Column(column);
        self.api.delivered(task);
        let ready = self.api.state(task) == SlotState::Ready;
        let changed = self.api.column_changed(column);
        let job = self.api.column_job(column);
        if job.mode != ColumnMode::Edit {
            self.read_ends(ChunkPos::new(job.x, 0, job.z));
        }
        assert!(self.api.release(task), "a column record given back had its completion delivered");
        let record = &mut self.tables.columns[column as usize];
        record.inflight = false;
        if record.life == Life::Dying {
            self.stats.jobs_orphaned += 1;
            self.bury_column(column);
            return;
        }
        if !ready {
            // Cancelled with the session: nothing more is found.
            return;
        }
        record.topped = true;
        self.relight(column, changed);
        // More may have changed while the job ran.
        self.retop(column as usize);
    }

    /// The tops of a column were found, and moved among the heights `changed`: the held chunks it
    /// lights are due a new mesh if light from a moved top can reach them, which it does for as
    /// far as it floods, and those that waited for tops are checked again.
    fn relight(&mut self, column: u32, changed: TopsChanged) {
        let reach = i32::from(MAX_LIGHT);
        let relit = (!changed.is_none())
            .then(|| (changed.lowest.saturating_sub(reach) >> SHIFT, changed.highest.saturating_add(reach) >> SHIFT));
        // Looked up where they can be rather than looked for among all the entries, which is the
        // whole view distance: a join tops every column of it.
        let Column { pos, lit, .. } = self.tables.columns[column as usize];
        if !changed.is_none() {
            self.unsettle();
            self.light_column_changed(pos, changed.lowest, changed.highest);
        }
        for c in 0..NEIGHBOUR_COLUMNS {
            let [dx, dz] = neighbour_column_offset(c);
            for y in lit.0..=lit.1 {
                let Some(index) = self.entry_of(ChunkPos::new(pos.x + dx, y, pos.z + dz)) else { continue };
                let entry = &mut self.tables.entries[index];
                let due = entry.resident.is_some() && relit.is_some_and(|(low, high)| (low..=high).contains(&y));
                entry.drawing.due |= due;
                if std::mem::take(&mut entry.drawing.awaits_columns) || due {
                    self.list(u32::try_from(index).expect("the held volume is small"));
                }
            }
        }
    }

    fn complete(&mut self, slot: u32) {
        self.api.delivered(Task::Chunk(slot));
        let owner = self.tables.owner[slot as usize];
        let job = self.api.job(slot);
        if matches!(job.kind, JobKind::Generate | JobKind::Install) {
            self.read_ends(job.pos);
        }
        match job.kind {
            JobKind::Install => self.shared.inbox.free(job.source),
            JobKind::Edit => {
                self.tables.free_records.push(job.record);
                self.unpin(job.source);
            }
            JobKind::Overlay => self.unpin(job.source),
            JobKind::Generate => {}
        }
        if owner == NO_ENTRY {
            // The chunk was let go while it was built; still count completed overlay worker work.
            self.stats.jobs_orphaned += 1;
            if job.kind == JobKind::Overlay && self.api.state(Task::Chunk(slot)) == SlotState::Ready {
                self.overlay_jobs = self.overlay_jobs.saturating_add(1);
            }
            self.give_back(slot);
            return;
        }
        if job.kind == JobKind::Overlay {
            self.complete_overlay(owner as usize, slot);
            return;
        }
        let index = owner as usize;
        let mut inflight =
            self.tables.entries[index].inflight.take().expect("a finished slot belonged to a job in flight");
        match self.api.state(Task::Chunk(slot)) {
            SlotState::Ready => {
                if inflight.run.first_version().is_none() && self.tables.entries[index].repairs(inflight.target) {
                    self.tables.entries[index].needs_full = false;
                }
                // The word says the hash folded; the job has it whole.
                let state = ChunkState { version: inflight.target.version, hash: self.api.hash(slot) };
                if let Some(old) = self.tables.entries[index].resident.replace(Resident { slot, state }) {
                    self.retire(old.slot);
                } else {
                    self.stats.chunks_resident += 1;
                    self.stats.chunks_taken_in += 1;
                }
                let loose = &mut self.tables.entries[index].loose;
                self.tables.loose_edits.forget_loose(loose, |version| version <= state.version);
                if matches!(job.kind, JobKind::Install | JobKind::Generate) {
                    self.cracks.drop_chunk(job.pos);
                }
                self.recount(index);
                let now = clock::now_ns();
                for queued in self.tables.edits.iter(inflight.run) {
                    self.stats.edits_applied += 1;
                    self.edits_shown.record(Duration::from_nanos(now.saturating_sub(queued.arrived_ns)));
                }
                self.touch(index);
            }
            outcome => {
                self.give_back(slot);
                let entry = &mut self.tables.entries[index];
                let held = entry.held_version();
                for run in [&mut entry.queued, &mut inflight.run] {
                    self.tables.edits.let_go(run, &mut self.tables.loose_edits, &mut entry.loose, held);
                }
                if outcome != SlotState::Cancelled {
                    entry.needs_full = true;
                    if job.kind == JobKind::Install {
                        // An answer still owed is waited for as it is.
                        if entry.ask == Ask::Open {
                            entry.ask = Ask::AwaitsWord;
                        }
                    }
                }
            }
        }
        self.tables.edits.clear(&mut inflight.run);
        self.reconcile(index);
    }

    /// A job that read the slot is done with it.
    fn unpin(&mut self, slot: u32) {
        self.tables.pins[slot as usize] -= 1;
        if self.tables.pins[slot as usize] == 0 {
            if std::mem::take(&mut self.tables.retired[slot as usize]) {
                self.give_back(slot);
            } else if self.is_shown_slot(slot) {
                let owner = self.tables.owner[slot as usize];
                if owner != NO_ENTRY && self.tables.places[owner as usize].is_some() {
                    self.try_start_overlay(owner as usize);
                }
            }
        }
    }

    /// Gives back the slot of a chunk replaced or let go, once no job reads it.
    fn retire(&mut self, slot: u32) {
        if self.tables.pins[slot as usize] == 0 {
            self.give_back(slot);
        } else {
            self.tables.retired[slot as usize] = true;
        }
    }

    fn give_back(&mut self, slot: u32) {
        assert!(self.api.release(Task::Chunk(slot)), "a slot given back had its completion delivered");
        let owner = std::mem::replace(&mut self.tables.owner[slot as usize], NO_ENTRY);
        if self.is_shown_slot(slot) {
            self.tables.free_shown_slots.push(slot);
            if owner != NO_ENTRY && self.tables.places[owner as usize].is_some() {
                let entry = &mut self.tables.entries[owner as usize];
                debug_assert!(entry.shown_slots > 0);
                entry.shown_slots -= 1;
                if entry.shown != NO_SHOWN {
                    self.try_start_overlay(owner as usize);
                }
            }
        } else {
            self.tables.free_slots.push(slot);
        }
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
        for entry in self.tables.entries.iter_mut() {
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
        while let Some(light) = self.pool.next_shade_done() {
            self.retire_shade(light);
        }
        self.detach_map();
        true
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use mork_test_support::wall::HangGuard;

    use super::check::LEVEL_TOLERANCE;
    use super::*;
    use crate::content::tests_support::base_pump;
    use crate::session::{
        BLOCK_ALIGNMENT, MorkSessionSpec, OverlayVoxel, PAGE_QUADS, PageKind, Session, footprint, page_count,
        page_header,
    };
    use crate::world::block::{AIR, MorkBlockId, MorkBlockTable};
    use crate::world::chunk::Blocks;
    use crate::world::coords::{VOLUME, local_index, local_xyz};
    use crate::world::light::{MAX_LIGHT, SkyLevels, carried_corner};
    use crate::world::mesh::{Corner, JobGround};
    use crate::world::sky::ColumnEdit;
    use crate::world::sky::encode_heights;
    use crate::world::slope::{Diagonal, Ramps, Slope};
    use crate::world::store::EditEvent;
    use crate::world::voxel::{PLAYER_WORK, RampMode};
    use mork_test_support::thread_allocations;
    use std::alloc::{Layout, alloc_zeroed};
    use std::collections::BTreeSet;

    pub(crate) const SPEC: MorkSessionSpec = MorkSessionSpec {
        squares: 0,
        square_buildings: 0,
        square_doors: 0,
        resident_chunks: 12,
        spare_slots: 1,
        actors: 0,
        remote_actors: 0,
        columns: 40,
        mesh_pages: 8,
        predicted_builds: 0,
        predicted_slots: 0,
    };
    const HOME: ColumnPos = ColumnPos::new(0, 0);

    /// A replica over a session of its own and no workers: what it asks for it is not given, so
    /// each test says what the server answered. The block and the shared state live for the process.
    fn replica() -> Replica {
        replica_of(&SPEC)
    }

    /// Room for a held volume that reaches one chunk each way, with three chunks kept behind it.
    const VIEW_DISTANCE_SPEC: MorkSessionSpec = MorkSessionSpec {
        squares: 0,
        square_buildings: 0,
        square_doors: 0,
        resident_chunks: 30,
        spare_slots: 1,
        actors: 0,
        remote_actors: 0,
        columns: 30,
        mesh_pages: 8,
        predicted_builds: 0,
        predicted_slots: 0,
    };

    pub(super) fn replica_of(spec: &MorkSessionSpec) -> Replica {
        replica_and_pool(spec).0
    }

    pub(super) fn bare(block: MorkBlockId) -> Voxel {
        Voxel::bare(block).expect("it fits")
    }

    fn override_of(index: u16, block: MorkBlockId) -> OverlayVoxel {
        OverlayVoxel { index, voxel: bare(block) }
    }

    /// A voxel of another block than `voxel`'s.
    fn other(voxel: Voxel) -> Voxel {
        bare(if voxel.block() == 1 { 2 } else { 1 })
    }

    /// The chunk at `ORIGIN` as the test world's seed 1 makes it: the state the server tells of one
    /// never edited.
    pub(crate) fn generated_at_origin() -> Box<Blocks> {
        let mut blocks = crate::world::chunk::air();
        let worldgen = crate::content::tests_support::test_shared().worldgen();
        crate::world::worldgen::Generator::new().generate_chunk(&worldgen, 1, ORIGIN, &mut blocks);
        blocks
    }

    /// The job of a fine mesh of `ORIGIN` as first held, read from `sources`.
    fn job_at_origin(columns: [u32; NEIGHBOUR_COLUMNS], sources: [u32; NEIGHBOURS]) -> MeshJob {
        MeshJob { pos: ORIGIN, version: 0, level: 0, sources, columns, ramp_cap: 0 }
    }

    /// The longest run the server of these replicas has told of.
    const SERVER_CAP: u8 = 5;

    pub(crate) fn replica_and_pool(spec: &MorkSessionSpec) -> (Replica, &'static Pool) {
        let world = crate::content::tests_support::test_shared();
        replica_and_pool_of(spec, &world.table(), &world.worldgen())
    }

    /// `replica_and_pool` in a world of `table`'s blocks, made by `worldgen`.
    pub(super) fn replica_and_pool_of(
        spec: &MorkSessionSpec,
        table: &MorkBlockTable,
        worldgen: &crate::world::worldgen::MorkWorldgen,
    ) -> (Replica, &'static Pool) {
        let (shared, pool) = (Box::leak(Box::new(Shared::new())), Box::leak(Box::new(Pool::new())));
        (replica_on(shared, pool, spec, table, worldgen), pool)
    }

    /// A session of its own on `shared` and `pool`, as a client that joins again has.
    // The session lives in a block the test allocates, as the client lends it one.
    #[allow(unsafe_code)]
    pub(super) fn replica_on(
        shared: &'static Shared,
        pool: &'static Pool,
        spec: &MorkSessionSpec,
        table: &MorkBlockTable,
        worldgen: &crate::world::worldgen::MorkWorldgen,
    ) -> Replica {
        let map = (worldgen.faceted != 0).then(new_ground_map);
        let spec = &spec.with_squares_of(map.as_deref());
        let size = footprint(spec).expect("accepted");
        let memory = Layout::from_size_align(size, BLOCK_ALIGNMENT).expect("a layout");
        // SAFETY: a non-zero size.
        let block = unsafe { alloc_zeroed(memory) };
        // SAFETY: the block is `size` bytes, aligned, and never freed.
        let session = unsafe { Session::init(block, size, spec, table, worldgen) };
        let session = session.expect("fits");
        // SAFETY: the one handle, and the block outlives it.
        let api = unsafe { ApiSide::new(session) };
        // SAFETY: the session is never freed. No worker serves it unless a test starts one.
        pool.attach(unsafe { session.as_ref() });
        let edits_shown = Box::leak(Box::new(Histogram::default()));
        let welcomed = Welcomed { terrain_seed: 1, ramp_cap: SERVER_CAP };
        let mut replica = Replica::new(shared, pool, api, welcomed, spec, base_pump(), edits_shown, ShadeMode::Workers);
        if let Some(map) = map {
            replica.attach_map(map, std::sync::Arc::default());
        }
        replica
    }

    /// The base content's map, which the replicas on new ground make their squares of.
    pub(super) fn new_ground_map() -> std::sync::Arc<crate::world::map::Map> {
        std::sync::Arc::new(crate::content::tests_support::base_shared().map().expect("base map"))
    }

    /// A replica that wants the chunk at the home column's origin, and so every column around it.
    pub(super) fn wanting() -> Replica {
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
        &replica.tables.columns[replica.column_index(HOME).expect("wanted")]
    }

    fn home_height(replica: &Replica) -> i32 {
        replica.tables.heights[replica.column_index(HOME).expect("wanted")][5]
    }

    #[test]
    fn a_column_is_asked_for_once_it_is_wanted() {
        let replica = wanting();
        let wanted: Vec<_> = replica.tables.columns.iter().filter(|column| column.life == Life::Wanted).collect();
        assert_eq!(wanted.len(), NEIGHBOUR_COLUMNS);
        assert!(wanted.iter().all(|column| column.fetch == Fetch::Asked));
    }

    #[test]
    fn a_change_that_follows_the_heights_held_is_applied_at_once() {
        let mut replica = wanting();
        answer(&mut replica, 1, &roofed(40));
        assert_eq!(home(&replica).held, Some(state_of(1, &roofed(40))));
        replica.hear_change(edit(2, &roofed(60), 5));
        assert_eq!(replica.column_state(HOME), Some(state_of(2, &roofed(60))));
        assert_eq!(replica.stats().column_edits_applied, 1);
        assert_eq!(home(&replica).pending, Some(ColumnMode::Edit), "an edit only sets a height");
    }

    #[test]
    fn a_change_that_does_not_come_out_as_said_is_not_applied() {
        let mut replica = wanting();
        answer(&mut replica, 1, &roofed(40));
        replica.hear_change(edit(2, &roofed(60), 6));
        assert_eq!(replica.stats().column_edits_applied, 0);
        assert_eq!(replica.column_state(HOME).map(|state| state.version), Some(1));
        assert_eq!(home(&replica).fetch, Fetch::Asked, "the server's state is ahead, so the column is fetched");
    }

    #[test]
    fn a_gap_in_the_changes_is_repaired_by_fetching_the_column() {
        let mut replica = wanting();
        answer(&mut replica, 1, &roofed(40));
        replica.hear_change(edit(3, &roofed(60), 5));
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
        replica.hear_change(edit(2, &roofed(40), 5));
        replica.hear_change(edit(1, &roofed(40), 5));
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

    /// A digest carries the hash whole: where it differs from what is held at the same version, the
    /// column is fetched again, though the two folded come out the same.
    #[test]
    fn a_digest_that_differs_only_in_what_the_fold_loses_still_fetches() {
        let mut replica = wanting();
        answer(&mut replica, 2, &roofed(60));
        let held = state_of(2, &roofed(60));
        let state = ColumnState { hash: held.hash ^ 0x0000_0001_0000_0001, ..held };
        assert_eq!(fold_check(state.hash), fold_check(held.hash));
        replica.on_event(Event::ColumnDigest { column: HOME, state });
        assert_eq!((home(&replica).fetch, replica.stats().column_refetches), (Fetch::Asked, 1));
    }

    /// A digest older than what the server has since told does not take its word back.
    #[test]
    fn a_late_digest_does_not_move_the_column_s_word_back() {
        let mut replica = wanting();
        answer(&mut replica, 2, &roofed(60));
        replica.hear_change(edit(3, &roofed(40), 6));
        assert_eq!(home(&replica).server.map(|state| state.version), Some(3));
        replica.on_event(Event::ColumnDigest { column: HOME, state: state_of(2, &roofed(40)) });
        assert_eq!(home(&replica).server.map(|state| state.version), Some(3));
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
    pub(super) fn hold(replica: &mut Replica, x: i32, z: i32, ys: &[i32]) {
        for &y in ys {
            let pos = ChunkPos::new(x, y, z);
            replica.want(pos).expect("room");
            let index = replica.entry_of(pos).expect("wanted");
            replica.tables.entries[index].resident =
                Some(Resident { slot: 0, state: ChunkState { version: 0, hash: 0 } });
            replica.tables.entries[index].drawing.due = false;
        }
    }

    fn due(replica: &Replica) -> Vec<ChunkPos> {
        let mut due: Vec<_> = replica.tables.entries.iter().filter(|e| e.drawing.due).map(|e| e.pos).collect();
        due.sort();
        due
    }

    /// Asks a mesh of the chunk at `pos`.
    pub(super) fn ask_mesh(replica: &mut Replica, pos: ChunkPos) -> u32 {
        let index = replica.entry_of(pos).expect("held");
        replica.tables.entries[index].drawing.due = true;
        assert!(replica.mesh(index).is_ok(), "a mesh of {pos:?}");
        replica.tables.entries[index].drawing.job.expect("asked")
    }

    /// The worker's part of the job `mesh`, which makes one quad, a slope's or a square one.
    #[allow(unsafe_code)]
    pub(super) fn make_mesh(replica: &mut Replica, mesh: u32, sloped: bool) {
        let slope = Slope { rises: [64, 64, 0, 0], diagonal: Diagonal::Main };
        let quad = if sloped { Quad::top([0; 3], 1, slope, [Corner { light: 0, ao: 3 }; 4]) } else { Quad::default() };
        let pos = replica.api.mesh_job(mesh).pos;
        // SAFETY: no worker thread started in `replica_of`.
        let worker = unsafe { replica.api.worker_side(Task::Mesh(mesh)) };
        assert!(worker.store_mesh(mesh, pos, &[quad], &[], &mut [0]), "a page");
        worker.finish(crate::session::Outcome::Built);
        replica.complete_mesh(mesh);
    }

    #[test]
    fn letting_a_chunk_go_makes_its_sloped_neighbours_due() {
        clock::start();
        let mut replica = replica_of(&MorkSessionSpec { mesh_pages: 64, ..SPEC });
        let [drawn_sloped, drawn_flat, made_sloped, made_flat, asked_after, apart] = [
            ChunkPos::new(1, 0, 0),
            ChunkPos::new(-1, 0, 0),
            ChunkPos::new(0, 0, 1),
            ChunkPos::new(0, 0, -1),
            ChunkPos::new(0, 1, 0),
            ChunkPos::new(3, 0, 0),
        ];
        for pos in [ORIGIN, drawn_sloped, drawn_flat, made_sloped, made_flat, asked_after, apart] {
            hold(&mut replica, pos.x, pos.z, &[pos.y]);
        }
        for column in replica.tables.columns.iter_mut() {
            column.topped = true;
        }
        for (pos, sloped) in [(drawn_sloped, true), (drawn_flat, false), (apart, true)] {
            let mesh = ask_mesh(&mut replica, pos);
            make_mesh(&mut replica, mesh, sloped);
        }
        let [sloped_job, flat_job] = [made_sloped, made_flat].map(|pos| ask_mesh(&mut replica, pos));
        assert_eq!(due(&replica), []);

        // `hold` made up its resident slot, which there is nothing to retire.
        let index = replica.entry_of(ORIGIN).expect("held");
        replica.tables.entries[index].resident = None;
        replica.unwant(ORIGIN).expect("room");
        assert_eq!(due(&replica), [drawn_sloped], "a slope drawn may not meet what is now meshed beside it");

        make_mesh(&mut replica, sloped_job, true);
        make_mesh(&mut replica, flat_job, false);
        let mesh = ask_mesh(&mut replica, asked_after);
        make_mesh(&mut replica, mesh, true);
        let mut expected = [drawn_sloped, made_sloped];
        expected.sort();
        assert_eq!(due(&replica), expected, "one being made then is asked again, and one asked since is not");

        let mesh = ask_mesh(&mut replica, made_sloped);
        make_mesh(&mut replica, mesh, true);
        assert_eq!(due(&replica), [drawn_sloped], "asked again once, not for ever");
    }

    #[test]
    fn only_the_chunks_light_can_reach_from_a_moved_top_are_meshed_again() {
        let mut replica = replica();
        hold(&mut replica, 0, 0, &[-1, 0, 1, 2, 3, 4]);
        hold(&mut replica, 5, 5, &[2]);
        let column = replica.tables.column_of.get(HOME.key()).expect("wanted");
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
        let column = replica.tables.column_of.get(HOME.key()).expect("wanted");
        replica.relight(column, TopsChanged { lowest: 40, highest: 40 });
        assert_eq!(due(&replica), [ChunkPos::new(-1, 2, -1), ChunkPos::new(0, 2, 0), ChunkPos::new(1, 2, 0)]);
    }

    #[test]
    fn a_range_of_moved_tops_reaches_as_far_either_way_as_light_floods() {
        let mut replica = replica();
        hold(&mut replica, 0, 0, &[-2, -1, 0, 1, 2, 3, 4, 5]);
        let column = replica.tables.column_of.get(HOME.key()).expect("wanted");
        // Voxels 15 to 48 moved: light from them reaches voxels 0 to 63, which is chunks 0 to 3.
        replica.relight(column, TopsChanged { lowest: 15, highest: 48 });
        let expected: Vec<_> = (0..=3).map(|y| ChunkPos::new(0, y, 0)).collect();
        assert_eq!(due(&replica), expected);
    }

    #[test]
    fn tops_that_did_not_move_remesh_nothing() {
        let mut replica = replica();
        hold(&mut replica, 0, 0, &[0, 1, 2]);
        let column = replica.tables.column_of.get(HOME.key()).expect("wanted");
        replica.relight(column, TopsChanged::NONE);
        assert_eq!(due(&replica), []);
    }

    #[test]
    fn a_chunk_that_waited_for_tops_is_checked_once_its_column_has_them() {
        let mut replica = replica();
        hold(&mut replica, 0, 0, &[0, 1]);
        let waiting = replica.entry_of(ORIGIN).expect("held");
        replica.tables.entries[waiting].drawing.awaits_columns = true;
        let column = replica.tables.column_of.get(HOME.key()).expect("wanted");
        replica.relight(column, TopsChanged::NONE);
        let index = u32::try_from(waiting).expect("small");
        assert_eq!(replica.tables.to_mesh.as_slice(), [index], "only the chunk that waited");
        assert!(!replica.tables.entries[waiting].drawing.awaits_columns);
    }

    /// Room for a view distance that reaches six chunks on the ground and two up and down, the ring
    /// kept around it, and the columns of both.
    const WALKED_SPEC: MorkSessionSpec = MorkSessionSpec {
        squares: 0,
        square_buildings: 0,
        square_doors: 0,
        resident_chunks: 15 * 15 * 5,
        spare_slots: 1,
        actors: 0,
        remote_actors: 0,
        columns: 17 * 17,
        mesh_pages: 8,
        predicted_builds: 0,
        predicted_slots: 0,
    };

    /// The chunks of the view distance around `centre` that are not wanted, by their ring, nearest first.
    fn unwanted(replica: &Replica, centre: ChunkPos, view_distance: MorkViewDistance) -> Vec<i32> {
        let (wide, tall) = (view_distance.horizontal.cast_signed(), view_distance.vertical.cast_signed());
        let mut rings: Vec<i32> = (-wide..=wide)
            .flat_map(|x| (-tall..=tall).flat_map(move |y| (-wide..=wide).map(move |z| [x, y, z])))
            .filter(|&[x, y, z]| replica.entry_of(ChunkPos::new(centre.x + x, centre.y + y, centre.z + z)).is_none())
            .map(|[x, y, z]| x.abs().max(y.abs()).max(z.abs()))
            .collect();
        rings.sort_unstable();
        rings
    }

    /// A pump, its commands taken as the network would take them, held to what it may change.
    fn pump_walking(replica: &mut Replica) {
        let before = replica.stats();
        replica.advance();
        let after = replica.stats();
        let let_go = after.chunks_let_go - before.chunks_let_go;
        let wanted = u64::from(after.chunks_wanted) + let_go - u64::from(before.chunks_wanted);
        assert!(wanted + let_go <= u64::from(replica.limits.held_changes), "{wanted} wanted, {let_go} let go");
        while replica.shared.try_next_command().is_some() {}
    }

    #[test]
    fn a_leap_to_other_squares_changes_no_more_a_pump_than_a_pump_may() {
        let mut replica = on_new_ground(&TALL_SPEC);
        replica.limits.held_changes = 4;
        let view_distance = MorkViewDistance { horizontal: 1, ..MorkViewDistance::cube(0) };
        replica.look_from(ChunkPos::new(64, 0, 64), view_distance).expect("the view distance fits");
        for _ in 0..3 {
            pump_walking(&mut replica);
        }
        assert_eq!(replica.stats().chunks_wanted, 9);
        // Both the following of the view and the letting go of what left its squares have work from here.
        replica.look_from(ChunkPos::new(1000, 0, 1000), view_distance).expect("the view distance fits");
        for _ in 0..8 {
            pump_walking(&mut replica);
        }
        assert!(!replica.tables.places.iter().flatten().any(|&pos| replica.breaks_rule(pos)), "all are let go");
    }

    #[test]
    fn a_view_distance_that_keeps_moving_has_every_ring_of_it_wanted_in_time() {
        let view_distance = MorkViewDistance { horizontal: 6, vertical: 2, ..MorkViewDistance::cube(0) };
        let mut replica = replica_of(&WALKED_SPEC);
        // A walk of the whole view distance takes more pumps than a step is given here, and the
        // chunks a step brings in take fewer: at most 13 by 13 of them, a let go and a want each.
        (replica.limits.view_distance_checks, replica.limits.held_changes) = (128, 128);
        let pumps_a_step = 4;
        assert!(replica.limits.view_distance_checks * pumps_a_step < 13 * 13 * 5);
        let mut centre = ORIGIN;
        replica.look_from(centre, view_distance).expect("the view distance fits");
        while !unwanted(&replica, centre, view_distance).is_empty() {
            pump_walking(&mut replica);
        }
        let straight = |step: [i32; 3]| std::iter::repeat_n(step, 8);
        // Along the ground, over a corner of it, up, down, and to and fro over one border.
        let steps = straight([1, 0, 0])
            .chain(straight([1, 0, 1]))
            .chain(straight([0, 1, 0]))
            .chain(straight([0, -1, 0]))
            .chain([[1, 0, 0], [-1, 0, 0]].into_iter().cycle().take(16));
        for (at, [x, y, z]) in steps.enumerate() {
            centre = ChunkPos::new(centre.x + x, centre.y + y, centre.z + z);
            replica.look_from(centre, view_distance).expect("the view distance fits");
            for _ in 0..pumps_a_step {
                pump_walking(&mut replica);
            }
            let rings = unwanted(&replica, centre, view_distance);
            assert!(
                rings.is_empty(),
                "step {at}: {} chunks not wanted {pumps_a_step} pumps on, on rings {:?} to {:?}",
                rings.len(),
                rings.first(),
                rings.last()
            );
        }
        // A chunk let go within the view distance is wanted again without the centre moving.
        replica.unwant(centre).expect("queue room");
        for _ in 0..pumps_a_step {
            pump_walking(&mut replica);
        }
        assert!(unwanted(&replica, centre, view_distance).is_empty(), "the walk started over");
    }

    /// Takes the commands queued as the network would, keeping `kept` the chunks asked for and not
    /// let go since.
    fn take_commands(replica: &Replica, kept: &mut BTreeSet<ChunkPos>) {
        while let Some(command) = replica.shared.try_next_command() {
            match command {
                Command::Want { pos, .. } => {
                    kept.insert(pos);
                }
                Command::Unwant(pos) => {
                    kept.remove(&pos);
                }
                _ => {}
            }
        }
    }

    #[test]
    fn a_walk_recentred_part_way_round_a_ring_still_gives_every_chunk_not_given_and_kept() {
        let view_distance = MorkViewDistance { horizontal: 6, vertical: 2, ..MorkViewDistance::cube(0) };
        let mut replica = replica_of(&WALKED_SPEC);
        let mut kept = BTreeSet::new();
        let mut centre = ORIGIN;
        replica.look_from(centre, view_distance).expect("the view distance fits");
        let mut gone_past = 0;
        // One pump a step, too few for the first fill to end: every move finds a ring part walked.
        // Every other pump has a command queue with little room, so its walk ends on a put-off want;
        // the rest end at what a pump may change.
        for step in 0..48 {
            let pressed = step % 2 == 1;
            if pressed {
                while replica.shared.send_command(Command::Disconnect) {}
                for _ in 0..7 + step % 5 {
                    replica.shared.try_next_command().expect("the queue is full");
                }
            }
            replica.limits.held_changes = if pressed { 128 } else { 40 };
            replica.advance();
            if pressed {
                assert!(!replica.shared.send_command(Command::Disconnect), "step {step}: the queue filled");
            }
            take_commands(&replica, &mut kept);
            let [x, y, z] = [[1, 0, 0], [0, 0, 1], [1, 1, 0], [-1, 0, 0], [0, -1, 1], [1, 0, 1]][step / 2 % 6];
            centre = ChunkPos::new(centre.x + x, centre.y + y, centre.z + z);
            replica.look_from(centre, view_distance).expect("the view distance fits");
            let mut walk = replica.within.expect("it was looked from");
            let left: BTreeSet<_> = std::iter::from_fn(|| walk.next()).collect();
            let view: Vec<_> = cube(centre, 6).into_iter().filter(|&pos| walk.holds(pos)).collect();
            let lost: Vec<_> = view.iter().filter(|&pos| !kept.contains(pos) && !left.contains(pos)).collect();
            assert!(
                lost.is_empty(),
                "step {step}: {} chunks neither wanted nor to come, {:?}",
                lost.len(),
                lost.first()
            );
            gone_past += view.len() - left.len();
        }
        assert!(gone_past > 0, "the walk went past what it had given");
    }

    #[test]
    fn the_view_distance_counts_what_it_holds_a_bounded_few_chunks_a_pump_after_it_moves() {
        let mut replica = replica_of(&VIEW_DISTANCE_SPEC);
        replica.limits.held_checks = 2;
        hold(&mut replica, 0, 0, &[-1, 0, 1]);
        replica.look_from(ORIGIN, MorkViewDistance::cube(1)).expect("the view distance fits");
        assert_eq!(replica.stats().view_distance_resident, 0, "moving the view distance checks no chunk");
        let mut pumps = 0;
        while replica.stats().view_distance_resident < 3 {
            replica.advance();
            pumps += 1;
        }
        assert!(pumps > 1, "two entries a pump are checked");
        let rest = replica.tables.entries.len().div_ceil(2);
        for _ in 0..rest {
            replica.advance();
        }
        assert_eq!(replica.held_checks_left, 0, "each entry is checked once after the recentring");
        assert_eq!((replica.stats().view_distance_resident, replica.stats().near_resident), (3, 3));
        // A placement is no new centre: a chunk counted anew after it, as a mesh of it has it counted, is not
        // counted twice.
        replica.placed_anew();
        replica.recount(0);
        assert_eq!((replica.stats().view_distance_resident, replica.stats().near_resident), (3, 3));
    }

    pub(crate) const ORIGIN: ChunkPos = ChunkPos::new(0, 0, 0);

    fn free(replica: &Replica) -> (usize, usize) {
        (replica.tables.free_entries.len(), replica.tables.free_columns.len())
    }

    #[test]
    fn a_chunk_let_go_gives_its_entry_and_its_columns_back() {
        let mut replica = replica();
        let before = free(&replica);
        replica.want(ORIGIN).expect("room");
        replica.want(ChunkPos::new(1, 0, 0)).expect("room");
        replica.unwant(ChunkPos::new(1, 0, 0)).expect("queue room");
        assert_eq!(free(&replica), (before.0 - 1, before.1 - NEIGHBOUR_COLUMNS), "the columns of the origin stay");
        assert_eq!(replica.tables.entries[0].neighbours.iter().filter(|&&n| n != NO_ENTRY).count(), 1, "its own");
        replica.unwant(ORIGIN).expect("queue room");
        replica.unwant(ORIGIN).expect("a chunk not wanted is let go already");
        assert_eq!(free(&replica), before);
        assert_eq!((replica.stats().chunks_wanted, replica.stats().chunks_let_go), (0, 2));
        assert_eq!(replica.dying_columns, 0, "no job held a record back");
    }

    #[test]
    fn a_column_let_go_takes_its_answer_no_more_and_its_record_starts_anew() {
        let mut replica = wanting();
        answer(&mut replica, 1, &roofed(40));
        assert_eq!(replica.stats().columns_held, 1);
        replica.unwant(ORIGIN).expect("queue room");
        assert_eq!(replica.stats().columns_held, 0);
        answer(&mut replica, 2, &roofed(60));
        assert_eq!(replica.column_state(HOME), None, "an answer for a column let go is nobody's");
        replica.want(ORIGIN).expect("room");
        assert_eq!((home(&replica).held, home(&replica).fetch), (None, Fetch::Asked));
        assert_eq!(home_height(&replica), SEEDED, "what the record held before is not this column's");
    }

    #[test]
    fn a_column_let_go_with_its_tops_still_to_find_leaves_none_to_find() {
        let mut replica = wanting();
        answer(&mut replica, 1, &roofed(40));
        replica.hear_change(edit(2, &roofed(60), 5));
        let index = replica.column_index(HOME).expect("wanted");
        assert!(replica.tables.columns[index].pending.is_some(), "the edit's tops are still to find");
        replica.unwant(ORIGIN).expect("queue room");
        let record = &replica.tables.columns[index];
        assert_ne!(record.life, Life::Wanted, "the column is let go");
        assert_eq!(record.pending, None, "the tops of a column let go are not found, so is_at_rest can hold");
    }

    #[test]
    fn a_chunk_that_waited_for_one_let_go_is_checked_again() {
        let mut replica = replica();
        hold(&mut replica, 0, 0, &[0]);
        replica.tables.entries[0].drawing.due = true;
        replica.want(ChunkPos::new(1, 0, 0)).expect("room");
        assert!(matches!(replica.mesh(0), Err(NotMeshed::Waiting)), "its neighbour is on its way");
        replica.unwant(ChunkPos::new(1, 0, 0)).expect("queue room");
        assert_eq!(replica.tables.to_mesh.as_slice(), [0]);
    }

    #[test]
    fn an_entry_taken_again_while_listed_is_not_listed_twice() {
        let mut replica = replica();
        replica.want(ORIGIN).expect("room");
        replica.list(0);
        replica.unwant(ORIGIN).expect("queue room");
        replica.want(ORIGIN).expect("room");
        replica.list(0);
        assert_eq!(replica.tables.to_mesh.as_slice(), [0], "the lists have room for each entry once");
    }

    #[test]
    fn an_answer_ends_a_refusal_of_an_earlier_want() {
        let mut replica = wanting();
        replica.on_event(Event::Refused { pos: ORIGIN, reason: Refusal::TooManyFollowed });
        assert_eq!(replica.stats().wants_refused, 1);
        // Let go and wanted again, the server follows it: the refusal was the first want's.
        replica.on_event(Event::ChunkState { pos: ORIGIN, state: ChunkState { version: 0, hash: 0 }, parcel: None });
        let entry = &replica.tables.entries[replica.entry_of(ORIGIN).expect("wanted")];
        assert!(entry.refused.is_none() && entry.inflight.is_some(), "the chunk is being built");
    }

    /// Takes the commands queued and counts the wants of `ORIGIN` among them.
    fn asked_for_origin(replica: &Replica) -> usize {
        std::iter::from_fn(|| replica.shared.try_next_command())
            .filter(|command| matches!(command, Command::Want { pos: ORIGIN, .. }))
            .count()
    }

    /// Room for twenty chunks above one another, which share their columns.
    const TALL_SPEC: MorkSessionSpec = MorkSessionSpec { resident_chunks: 24, ..SPEC };

    fn refuse_as_far(replica: &mut Replica, pos: ChunkPos) {
        replica.on_event(Event::Refused { pos, reason: Refusal::FarFromPlayer });
    }

    #[test]
    fn a_refused_chunk_keeps_no_parcel_that_waits_behind_a_job() {
        let mut replica = replica_of(&TALL_SPEC);
        let mut bytes = Vec::new();
        crate::world::codec::encode(&crate::world::chunk::air(), &mut bytes);
        for y in 0..i32::try_from(crate::inbox::INBOX_BUFFERS).expect("a handful") + 4 {
            let pos = ChunkPos::new(0, y, 0);
            replica.want(pos).expect("room");
            // Never edited: it is generated, by a job no worker here ever finishes.
            replica.on_event(Event::ChunkState { pos, state: ChunkState { version: 0, hash: 0 }, parcel: None });
            let parcel = replica.shared.inbox.put(&bytes).expect("every buffer of a refused chunk is free again");
            let state = ChunkState { version: 1, hash: 1 };
            replica.on_event(Event::ChunkState { pos, state, parcel: Some(parcel) });
            let entry = &replica.tables.entries[replica.entry_of(pos).expect("wanted")];
            assert!(entry.inflight.is_some() && entry.parcel.is_some(), "the parcel waits behind the job");
            refuse_as_far(&mut replica, pos);
        }
    }

    #[test]
    fn a_refused_chunk_gives_up_what_waits_for_it_and_comes_back_whole() {
        clock::start();
        let (mut replica, pool) = replica_and_pool(&VIEW_DISTANCE_SPEC);
        let worker = serve(&replica, pool);
        let mut blocks = generated_at_origin();
        replica.want(ORIGIN).expect("room");
        send_chunk(&mut replica, chunk_at(0, &blocks), &blocks);
        advance_until(&mut replica, "the chunk to be held", |replica| held_at(replica, chunk_at(0, &blocks)));
        let pools = |replica: &Replica| (free_nodes(replica), free_loose(replica), replica.tables.free_records.len());
        let whole = pools(&replica);

        // A job under way when the refusal comes gives back what it holds when it is done.
        replica.hear_edit(next_edit(&mut blocks, 1, along_x(1)));
        refuse_as_far(&mut replica, ORIGIN);
        advance_until(&mut replica, "the job under way", |replica| pools(replica) == whole);

        // Heard while nothing can start: queued edits, loose ones behind a gap, and a whole chunk.
        replica.on_event(Event::ChunkState { pos: ORIGIN, state: chunk_at(1, &blocks), parcel: None });
        advance_until(&mut replica, "the edit to be held", |replica| held_at(replica, chunk_at(1, &blocks)));
        let resident = chunk_at(1, &blocks);
        let held = hold_jobs(&mut replica);
        replica.hear_edit(next_edit(&mut blocks, 2, along_x(2)));
        replica.hear_edit(next_edit(&mut blocks, 3, along_x(3)));
        replica.hear_edit(next_edit(&mut blocks, 5, along_x(5)));
        let parcel = replica.shared.inbox.put(&[0]).expect("a free buffer");
        replica.on_event(Event::ChunkState { pos: ORIGIN, state: chunk_at(4, &blocks), parcel: Some(parcel) });
        let (queued, loose, _) = pools(&replica);
        assert!(queued < whole.0 && loose < whole.1, "both pools hold edits of the chunk");
        replica.hear_edit(next_edit(&mut blocks, 7, along_x(7)));
        refuse_as_far(&mut replica, ORIGIN);
        assert_eq!(pools(&replica), whole, "nothing waits for a refused chunk");
        // One that comes after the refusal is not kept either.
        replica.hear_edit(next_edit(&mut blocks, 8, along_x(8)));
        assert_eq!(pools(&replica), whole);
        release_jobs(&mut replica, held);
        assert!(held_at(&replica, resident), "what is resident stays");
        while replica.shared.try_next_command().is_some() {}

        replica.look_from(ORIGIN, MorkViewDistance::cube(1)).expect("the view distance fits");
        advance_until(&mut replica, "the walk", |replica| replica.after_look_left == 0);
        let asked = std::iter::from_fn(|| replica.shared.try_next_command())
            .filter(|command| matches!(command, Command::Want { pos: ORIGIN, full: true }))
            .count();
        assert_eq!(asked, 1, "asked for whole, once");
        // One older than those given up, of a voxel a newer of them changed, comes late.
        let late = next_edit(&mut blocks.clone(), 6, along_x(7));
        replica.hear_edit(late);
        assert_eq!(replica.heard(along_x(7)), None, "it does not stand for the newer one given up");
        send_chunk(&mut replica, chunk_at(8, &blocks), &blocks);
        advance_until(&mut replica, "the chunk again", |replica| held_at(replica, chunk_at(8, &blocks)));
        assert_eq!(replica.voxel(along_x(7)), Some(blocks[along_x(7).index()]));
        assert_eq!(pools(&replica), whole);
        pool.stop();
        worker.join().expect("the worker ends");
    }

    #[test]
    fn a_refusal_is_judged_by_the_look_of_now() {
        // With the command queue full, a want that is due waits for room.
        for pressed in [false, true] {
            let mut replica = replica_of(&VIEW_DISTANCE_SPEC);
            let look = |replica: &mut Replica, x| {
                let centre = ChunkPos::new(x, 0, 0);
                replica.look_from(centre, MorkViewDistance::cube(1)).expect("the view distance fits");
            };
            let refuse = |replica: &mut Replica| {
                replica.on_event(Event::Refused { pos: ORIGIN, reason: Refusal::FarFromPlayer });
            };
            // How often the chunk is asked for once `what` happened and the replica had its pumps.
            let after = |replica: &mut Replica, what: &dyn Fn(&mut Replica)| {
                if pressed {
                    while replica.shared.send_command(Command::Disconnect) {}
                }
                what(replica);
                replica.try_again();
                replica.after_look(0);
                let early = if pressed { asked_for_origin(replica) } else { 0 };
                assert_eq!(early, 0, "nothing fits a full queue");
                replica.try_again();
                while replica.after_look_left > 0 {
                    replica.after_look(0);
                }
                asked_for_origin(replica)
            };
            let said = |replica: &Replica| (replica.stats().wants_far, replica.stats().wants_refused);
            look(&mut replica, 0);
            replica.want(ORIGIN).expect("room");
            assert_eq!(asked_for_origin(&replica), 1);

            assert_eq!(after(&mut replica, &refuse), 0, "refused in the look it was asked in");
            assert_eq!(said(&replica), (1, 0));
            assert_eq!(after(&mut replica, &|r| look(r, 1)), 1, "asked again at the next look");
            assert_eq!(after(&mut replica, &refuse), 0, "refused twice");
            assert_eq!(said(&replica), (2, 0));
            assert_eq!(after(&mut replica, &|r| look(r, 5)), 0, "outside the view it stays refused");
            assert_eq!(after(&mut replica, &|r| look(r, 0)), 1, "and is asked for once inside");
            assert_eq!(after(&mut replica, &|r| look(r, 1)), 0, "its want is on its way");
            assert_eq!(after(&mut replica, &refuse), 1, "the client came back since: asked at once");
            assert_eq!(after(&mut replica, &|r| look(r, 5)), 0);
            assert_eq!(after(&mut replica, &refuse), 0, "refused outside the view");
            assert_eq!(after(&mut replica, &|r| look(r, 0)), 1);
            assert_eq!(said(&replica), (2, 0), "counted only where refused for the look of now");

            // Placed anew with the look as it was, as after a leap away and back: asked for again, once.
            assert_eq!(after(&mut replica, &refuse), 0);
            assert_eq!(after(&mut replica, &Replica::placed_anew), 1, "a placement asks again");
            assert_eq!(after(&mut replica, &refuse), 0, "refused again, it is asked for no third time");
            assert_eq!(said(&replica), (4, 0), "and is counted");
            // A first want and one for the whole chunk, sent since the placement, are of this look too.
            replica.unwant(ORIGIN).expect("queue room");
            replica.want(ORIGIN).expect("room");
            assert_eq!(asked_for_origin(&replica), 1);
            assert_eq!(after(&mut replica, &refuse), 0, "a first want since the placement");
            let state = ChunkState { version: 1, hash: 1 };
            replica.on_event(Event::ChunkState { pos: ORIGIN, state, parcel: None });
            assert_eq!(asked_for_origin(&replica), 1, "asked for whole");
            assert_eq!(after(&mut replica, &refuse), 0, "a whole chunk asked for since the placement");
        }
    }

    /// A replica on new ground, whose map squares bound what it may hold.
    fn on_new_ground(spec: &MorkSessionSpec) -> Replica {
        let world = crate::content::tests_support::test_shared();
        let mut worldgen = world.worldgen();
        worldgen.faceted = 1;
        replica_and_pool_of(spec, &world.table(), &worldgen).0
    }

    /// The prediction and the drawing walk up what the session's world says, where it is faceted.
    #[test]
    fn a_replica_names_the_walk_slope_of_faceted_ground_alone() {
        let world = crate::content::tests_support::test_shared();
        let mut worldgen = world.worldgen();
        worldgen.walk_slope_sq = 21_846;
        for (faceted, walk) in [(0, None), (1, crate::movement::facets::Limit::new(21_846))] {
            worldgen.faceted = faceted;
            let replica = replica_and_pool_of(&TALL_SPEC, &world.table(), &worldgen).0;
            assert_eq!(replica.walk_limit(), walk);
        }
    }

    /// Looks from the chunk at `(x, 0, z)`, one chunk far: from 0 on an axis the view touches the two squares that
    /// meet there, from 64 the one at its side, and from 1000 one far off. The view's squares are there after it.
    fn look_at(replica: &mut Replica, x: i32, z: i32) {
        replica.look_from(ChunkPos::new(x, 0, z), MorkViewDistance::cube(0)).expect("the view distance fits");
        make_squares(replica);
    }

    /// Makes on this thread each square the pump hands out, until all the view's are there. Other jobs stay queued.
    #[allow(unsafe_code)]
    fn make_squares(replica: &mut Replica) {
        loop {
            replica.follow_squares();
            let (mut others, mut made) = (Vec::new(), false);
            while let Some(task) = replica.pool.pop_work_for_test() {
                let Task::Square(slot) = task else {
                    others.push(task);
                    continue;
                };
                // SAFETY: popped from the pool, so the slot is this thread's.
                let side = unsafe { replica.api.worker_side(task) };
                let outcome = side.make_square();
                side.finish(outcome);
                replica.complete_square(slot);
                made = true;
            }
            for task in others.into_iter().rev() {
                assert!(replica.pool.submit(task), "it was queued before");
            }
            if !made {
                return;
            }
        }
    }

    /// The inbox's buffers no one holds.
    fn free_buffers(replica: &Replica) -> usize {
        let taken: Vec<_> = std::iter::from_fn(|| replica.shared.inbox.put(&[0])).collect();
        for parcel in &taken {
            replica.shared.inbox.free(parcel.buffer);
        }
        taken.len()
    }

    /// The chunk at `pos` answered at `version` with a hash of 1, with a parcel where it was ever edited.
    fn answer_chunk(replica: &mut Replica, pos: ChunkPos, version: u32) {
        let parcel = (version > 0).then(|| replica.shared.inbox.put(&[0]).expect("a free buffer"));
        replica.on_event(Event::ChunkState { pos, state: ChunkState { version, hash: 1 }, parcel });
    }

    /// Takes the commands queued: the chunks wanted, and whether whole.
    pub(super) fn asked(replica: &Replica) -> Vec<(ChunkPos, bool)> {
        let mut asked: Vec<_> = std::iter::from_fn(|| replica.shared.try_next_command())
            .filter_map(|command| match command {
                Command::Want { pos, full } => Some((pos, full)),
                _ => None,
            })
            .collect();
        asked.sort_by_key(|&(pos, _)| (pos.x, pos.y, pos.z));
        asked
    }

    fn walk_after_look(replica: &mut Replica) {
        while replica.after_look_left > 0 {
            replica.after_look(0);
        }
    }

    #[test]
    fn a_chunk_outside_the_views_squares_is_refused_at_the_call() {
        let mut replica = on_new_ground(&SPEC);
        assert_eq!(replica.want(ORIGIN), Err(WantError::OutsideView), "nothing is looked from yet");
        // The squares are -1 and 0 on both axes, chunks -128 to 127: a chunk at their border is lit from columns
        // past it.
        look_at(&mut replica, 0, 0);
        for (x, z) in [(126, 126), (-127, -127)] {
            assert_eq!(replica.want(ChunkPos::new(x, 0, z)), Ok(()), "({x}, {z})");
        }
        for (x, z) in [(127, 0), (0, 127), (-128, 0), (0, -128)] {
            assert_eq!(replica.want(ChunkPos::new(x, 0, z)), Err(WantError::OutsideView), "({x}, {z})");
        }
        assert!(fits_a_square(62) && !fits_a_square(63), "a view of 127 chunks with its margin fits a square of 128");
    }

    #[test]
    fn what_leaves_the_views_squares_is_let_go_without_need_of_room() {
        let mut replica = on_new_ground(&TALL_SPEC);
        look_at(&mut replica, 128, 0);
        hold_jobs(&mut replica);
        // Sixteen parcels, as many as the inbox has, of three squares: none can be installed, so all wait.
        for (x, z, chunks) in [(10, -10, 6), (200, -10, 5), (10, 10, 5)] {
            for y in 0..chunks {
                let pos = ChunkPos::new(x, y, z);
                replica.want(pos).expect("room");
                answer_chunk(&mut replica, pos, 1);
            }
        }
        // And a chunk of the square at 0 that is lit from columns of the one past it.
        replica.want(ChunkPos::new(127, 0, 10)).expect("room");
        assert_eq!(free_buffers(&replica), 0);

        // One square is left in view. The parcels of the others are freed at the look, before any pump.
        look_at(&mut replica, 64, 64);
        assert_eq!(free_buffers(&replica), 11);
        while replica.shared.send_command(Command::Disconnect) {}
        replica.after_look(0);
        assert_eq!(replica.stats().chunks_wanted, 17, "the server cannot be told, so nothing is let go yet");
        while replica.shared.try_next_command().is_some() {}
        replica.limits.held_changes = 5;
        for left in [12, 7, 5] {
            replica.after_look(0);
            assert_eq!(replica.stats().chunks_wanted, left, "five a pump");
        }
        assert!(replica.entry_of(ChunkPos::new(127, 0, 10)).is_none(), "its columns' squares left the view");

        look_at(&mut replica, 1000, 1000);
        assert_eq!(free_buffers(&replica), crate::inbox::INBOX_BUFFERS);
        walk_after_look(&mut replica);
        assert_eq!(replica.stats().chunks_wanted, 0);
        assert_eq!(replica.stats().squares.let_go, 17, "each chunk let go for its square is counted");
    }

    /// Also: a chunk still owed an answer at the return, a parcel freed by the look, a chunk that stayed held and
    /// one at version 0.
    #[test]
    fn an_answer_that_came_while_its_chunk_was_on_its_way_out_is_asked_for_again() {
        let mut replica = on_new_ground(&TALL_SPEC);
        look_at(&mut replica, 0, 0);
        let at = |y| ChunkPos::new(10, y, 10);
        let [edited, owed, unedited, parcelled, held] = [0, 1, 2, 3, 4].map(at);
        for pos in [edited, owed, unedited, parcelled] {
            replica.want(pos).expect("room");
        }
        hold(&mut replica, 10, 10, &[held.y]);
        answer_chunk(&mut replica, held, 0);
        let entry = &mut replica.tables.entries[replica.tables.by_pos.get(held).expect("wanted") as usize];
        (entry.server, entry.told_whole) = (Some(Word::of(0, 0)), None);
        let slots = hold_jobs(&mut replica);
        answer_chunk(&mut replica, parcelled, 1);
        asked(&replica);

        look_at(&mut replica, 1000, 1000);
        assert_eq!(free_buffers(&replica), crate::inbox::INBOX_BUFFERS, "the parcel that waited");
        // Jobs could start now, were one asked for.
        for slot in slots {
            replica.tables.free_slots.push(slot);
        }
        answer_chunk(&mut replica, edited, 1);
        answer_chunk(&mut replica, unedited, 0);
        replica.hear_edit(EditEvent { pos: edited, version: 2, index: 0, voxel: bare(1), hash: 2 });
        let building =
            |replica: &Replica, pos| replica.tables.entries[replica.entry_of(pos).expect("wanted")].inflight.is_some();
        assert_eq!(free_buffers(&replica), crate::inbox::INBOX_BUFFERS, "the answer's parcel is not kept");
        assert_eq!(asked(&replica), [], "nothing is asked for a chunk on its way out");
        assert!(!building(&replica, unedited), "nor built");

        look_at(&mut replica, 0, 0);
        while replica.shared.send_command(Command::Disconnect) {}
        replica.after_look(0);
        assert!(replica.after_look_left > 0, "the walk stops where the server cannot be told");
        asked(&replica);
        walk_after_look(&mut replica);
        assert_eq!(asked(&replica), [(edited, true), (parcelled, true)]);
        replica.try_again();
        assert_eq!(asked(&replica), [], "each is asked for once");
        assert!(building(&replica, unedited), "generated");
        answer_chunk(&mut replica, owed, 1);
        assert!(building(&replica, owed), "the answer on its way is taken");
        assert_eq!(asked(&replica), []);
    }

    #[test]
    fn a_version_0_answer_overtaken_by_edits_builds_nothing_on_its_way_out() {
        let mut replica = on_new_ground(&SPEC);
        look_at(&mut replica, 0, 0);
        replica.want(ORIGIN).expect("room");
        replica.hear_edit(EditEvent { pos: ORIGIN, version: 1, index: 0, voxel: bare(1), hash: 1 });
        look_at(&mut replica, 1000, 1000);
        answer_chunk(&mut replica, ORIGIN, 0);
        let entry = &replica.tables.entries[replica.entry_of(ORIGIN).expect("wanted")];
        assert!(entry.inflight.is_none(), "nothing is built for a chunk on its way out");
        assert_eq!(entry.queued.first_version(), Some(1), "its edits are left alone");
    }

    /// A view distance from (5, 0, -5) that has not been walked.
    fn within_of(chunks: MorkViewDistance) -> Within {
        Within {
            centre: ChunkPos::new(5, 0, -5),
            horizontal: chunks.horizontal.cast_signed(),
            vertical: chunks.vertical.cast_signed(),
            coarse_beyond: chunks.coarse_beyond,
            chunks: 0,
            near: 0,
            ring: 0,
            at: 0,
            walked: Span::NONE,
        }
    }

    #[test]
    fn a_chunk_is_meshed_coarser_the_farther_it_is_from_the_view() {
        let within = within_of(MorkViewDistance { horizontal: 8, vertical: 2, coarse_beyond: [2, 5] });
        let level = |x: i32, y: i32, z: i32| within.level(ChunkPos::new(5 + x, y, z - 5));
        assert_eq!(
            (level(0, 0, 0), level(2, -2, 2), level(-3, 0, 0), level(0, 0, 5), level(1, 0, -6)),
            (0, 0, 1, 1, 2)
        );
        let fine = within_of(MorkViewDistance::cube(8));
        assert_eq!(
            fine.level(ChunkPos::new(13, 8, 3)),
            0,
            "a view distance that names no distance is meshed voxel by voxel"
        );
    }

    #[test]
    fn a_chunk_keeps_its_level_until_it_is_a_whole_chunk_past_the_border() {
        let within = within_of(MorkViewDistance { horizontal: 8, vertical: 2, coarse_beyond: [2, 5] });
        let keeping = |x: i32, drawn: u8| within.level_keeping(ChunkPos::new(5 + x, 0, -5), drawn);
        assert_eq!((keeping(3, 0), keeping(4, 0)), (0, 1), "the first ring coarser keeps a fine mesh, the next not");
        assert_eq!((keeping(2, 1), keeping(1, 1)), (1, 0), "and the last ring finer a coarse one");
        assert_eq!((keeping(0, 2), keeping(6, 0), keeping(6, 2)), (0, 2, 2), "a level two away is never kept");
    }

    #[test]
    fn a_view_is_walked_from_its_centre_out() {
        let mut within = within_of(MorkViewDistance::cube(1));
        assert_eq!(within.next(), Some(within.centre));
        let first = within.next();
        within.back();
        assert_eq!(within.next(), first, "the chunk gone back to is given again");
        let ring: Vec<_> = first.into_iter().chain(std::iter::from_fn(|| within.next())).collect();
        assert_eq!(ring.len(), 26);
        assert!(ring.iter().all(|&pos| within.distance(pos) == 1));
        assert_eq!(within.next(), None, "the walk stays ended");
    }

    #[test]
    fn a_view_of_any_shape_is_walked_whole_and_no_further() {
        for (horizontal, vertical) in [(3, 1), (1, 3), (4, 4)] {
            let mut within = within_of(MorkViewDistance { horizontal, vertical, ..MorkViewDistance::cube(0) });
            let walked: Vec<_> = std::iter::from_fn(|| within.next()).collect();
            let (across, up) = (2 * horizontal as usize + 1, 2 * vertical as usize + 1);
            assert_eq!(walked.len(), across * across * up);
            assert!(walked.iter().all(|&pos| within.holds(pos)));
            assert!(walked.is_sorted_by_key(|&pos| within.distance(pos)), "nearest ring first");
            let mut once = walked.clone();
            once.sort();
            once.dedup();
            assert_eq!(once.len(), walked.len(), "no chunk is walked twice");
        }
        let within = within_of(MorkViewDistance { horizontal: 3, vertical: 1, ..MorkViewDistance::cube(0) });
        assert!(!within.holds(ChunkPos::new(5, 2, -5)) && within.holds(ChunkPos::new(8, 1, -8)));
    }

    #[test]
    fn a_walk_goes_past_what_was_walked_and_gives_the_rest_nearest_first() {
        let mut within = within_of(MorkViewDistance { horizontal: 3, vertical: 2, ..MorkViewDistance::cube(0) });
        let all: Vec<_> = std::iter::from_fn(|| within.next()).collect();
        assert_eq!(within.walked_from(within.centre).count(), all.len() as u64, "all walked stays walked");
        // The centre moves along, up and across: what is new of it is what the walk gives.
        let mut moved = within_of(MorkViewDistance { horizontal: 3, vertical: 2, ..MorkViewDistance::cube(0) });
        moved.centre = ChunkPos::new(6, 1, -7);
        moved.walked = within.walked_from(moved.centre);
        let new: Vec<_> = std::iter::from_fn(|| moved.next()).collect();
        let mut expected: Vec<_> =
            cube(moved.centre, 3).into_iter().filter(|&pos| moved.holds(pos) && !within.holds(pos)).collect();
        assert!(new.is_sorted_by_key(|&pos| moved.distance(pos)), "nearest ring first");
        let mut given = new.clone();
        given.sort();
        expected.sort();
        assert_eq!(given, expected);
    }

    fn wanted(replica: &Replica) -> Vec<ChunkPos> {
        let mut wanted: Vec<_> = replica.tables.places.iter().flatten().copied().collect();
        wanted.sort();
        wanted
    }

    fn cube(centre: ChunkPos, radius: i32) -> Vec<ChunkPos> {
        let reach = -radius..=radius;
        let mut cube: Vec<_> = reach
            .clone()
            .flat_map(|x| reach.clone().flat_map(move |y| (-radius..=radius).map(move |z| (x, y, z))))
            .map(|(x, y, z)| ChunkPos::new(centre.x + x, centre.y + y, centre.z + z))
            .collect();
        cube.sort();
        cube
    }

    #[test]
    fn the_held_volume_follows_the_view_distance_and_lets_go_the_farthest_when_it_is_out_of_room() {
        let mut replica = replica_of(&VIEW_DISTANCE_SPEC);
        replica.look_from(ORIGIN, MorkViewDistance::cube(1)).expect("the view distance fits");
        replica.advance();
        assert_eq!(wanted(&replica), cube(ORIGIN, 1));
        assert_eq!(replica.stats().view_distance_chunks, 27);

        // A step along x: nine chunks come into the view distance, and three entries are free for
        // them.
        let stepped = ChunkPos::new(1, 0, 0);
        replica.look_from(stepped, MorkViewDistance::cube(1)).expect("the view distance fits");
        replica.advance();
        let held = wanted(&replica);
        assert!(cube(stepped, 1).iter().all(|pos| held.contains(pos)), "the view distance is wanted whole");
        assert_eq!(
            held.len(),
            VIEW_DISTANCE_SPEC.resident_chunks as usize,
            "what room there is beyond it is chunks kept"
        );
        assert_eq!(replica.stats().chunks_let_go, 6);
        assert!(held.iter().all(|pos| (-1..=2).contains(&pos.x)));

        // Back again: the chunks kept are still there, and only what the room needs is let go.
        replica.look_from(ORIGIN, MorkViewDistance::cube(1)).expect("the view distance fits");
        replica.advance();
        assert!(cube(ORIGIN, 1).iter().all(|pos| wanted(&replica).contains(pos)));
        assert_eq!(replica.stats().chunks_let_go, 12);
    }

    #[test]
    fn a_view_distance_at_the_worlds_floor_wants_only_what_is_in_the_world() {
        let mut replica = replica_of(&VIEW_DISTANCE_SPEC);
        replica
            .look_from(
                crate::world::VoxelPos::new(0, crate::world::coords::MIN_Y, 0).chunk(),
                MorkViewDistance::cube(1),
            )
            .expect("the view distance fits");
        replica.advance();
        assert_eq!((replica.stats().view_distance_chunks, replica.stats().chunks_wanted), (18, 18));
    }

    #[test]
    fn the_near_part_of_the_view_distance_is_meshed_voxel_by_voxel() {
        let mut replica = replica_of(&VIEW_DISTANCE_SPEC);
        let near_one = MorkViewDistance { coarse_beyond: [0, 1], ..MorkViewDistance::cube(1) };
        replica.look_from(ORIGIN, near_one).expect("the view distance fits");
        assert_eq!((replica.stats().view_distance_chunks, replica.stats().near_chunks), (27, 1));
        replica.look_from(ORIGIN, MorkViewDistance::cube(1)).expect("the view distance fits");
        assert_eq!(replica.stats().near_chunks, 27, "a view distance that names no distance is near throughout");
    }

    #[test]
    fn a_view_distance_wider_than_the_session_is_refused() {
        let mut replica = replica();
        assert_eq!(replica.look_from(ORIGIN, MorkViewDistance::cube(1)), Err(TooWide), "27 chunks do not fit 12");
        assert_eq!(replica.look_from(ORIGIN, MorkViewDistance::cube(0)), Ok(()));
        let mut flat = replica_of(&MorkSessionSpec { resident_chunks: 9, ..VIEW_DISTANCE_SPEC });
        let flat_view_distance = MorkViewDistance { horizontal: 1, vertical: 0, ..MorkViewDistance::cube(0) };
        assert_eq!(flat.look_from(ORIGIN, flat_view_distance), Ok(()), "9 chunks fit 9");
        assert_eq!(flat.look_from(ORIGIN, MorkViewDistance::cube(u32::MAX)), Err(TooWide));
        let mut narrow = replica_of(&MorkSessionSpec { columns: 24, ..VIEW_DISTANCE_SPEC });
        assert_eq!(
            narrow.look_from(ORIGIN, MorkViewDistance::cube(1)),
            Err(TooWide),
            "the held volume is lit from 25 columns"
        );
    }

    /// A worker serving the replica's jobs, until the pool is stopped.
    pub(crate) fn serve(replica: &Replica, pool: &'static Pool) -> std::thread::JoinHandle<()> {
        crate::workers::spawn(0, pool, &replica.shared.inbox)
    }

    /// Delivers the server's whole chunk of `blocks` at `state` for `ORIGIN`.
    pub(crate) fn send_chunk(replica: &mut Replica, state: ChunkState, blocks: &Blocks) {
        let mut bytes = Vec::new();
        crate::world::codec::encode(blocks, &mut bytes);
        let parcel = replica.shared.inbox.put(&bytes).expect("a free buffer");
        replica.on_event(Event::ChunkState { pos: ORIGIN, state, parcel: Some(parcel) });
    }

    /// Advances until `done`, while a worker serves the replica's jobs.
    pub(crate) fn advance_until(replica: &mut Replica, what: &str, done: impl Fn(&Replica) -> bool) {
        let guard = HangGuard::start();
        while !done(replica) {
            guard.check(what);
            std::thread::sleep(std::time::Duration::from_millis(1)); // wall: pace
            replica.advance();
        }
    }

    #[test]
    fn an_edit_heard_is_what_its_voxel_holds_until_the_chunk_held_has_it() {
        clock::start();
        let (mut replica, pool) = replica_and_pool(&SPEC);
        let worker = crate::workers::spawn(0, pool, &replica.shared.inbox);
        let mut blocks = generated_at_origin();
        let untouched = ChunkState { version: 0, hash: crate::world::codec::chunk_hash(blocks.iter().copied()) };
        replica.want(ORIGIN).expect("room");
        replica.on_event(Event::ChunkState { pos: ORIGIN, state: untouched, parcel: None });
        advance_until(&mut replica, "the chunk to be held", |replica| replica.chunk(ORIGIN).is_some());

        let (at, beside) = (VoxelPos::new(0, 0, 0), VoxelPos::new(1, 0, 0));
        let (was, by) = (blocks[at.index()], blocks[beside.index()]);
        let voxel = other(was);
        blocks[at.index()] = voxel;
        let hash = crate::world::codec::chunk_hash(blocks.iter().copied());
        assert_eq!(replica.voxel(at), Some(was));
        replica.hear_edit(EditEvent { pos: ORIGIN, version: 1, index: 0, voxel, hash });
        assert_eq!((replica.heard(at), replica.voxel(at)), (Some(voxel), Some(voxel)), "heard before its job is done");
        assert_eq!(replica.voxel(beside), Some(by), "only the voxel edited");
        advance_until(&mut replica, "the edit to be held", |replica| replica.stats().edits_applied == 1);
        assert_eq!((replica.heard(at), replica.voxel(at)), (None, Some(voxel)), "the chunk held has it");
        assert_eq!(replica.voxel(VoxelPos::new(0, 0, -1)), None, "a chunk not held");
        assert_eq!(replica.edits_shown.summary().count, 1);

        pool.stop();
        worker.join().expect("the worker ends");
    }

    #[test]
    fn only_a_block_put_down_is_counted_as_one() {
        use crate::world::block::AIR;

        clock::start();
        let (mut replica, pool) = replica_and_pool(&SPEC);
        let worker = crate::workers::spawn(0, pool, &replica.shared.inbox);
        let mut blocks = generated_at_origin();
        let hash = |blocks: &Blocks| crate::world::codec::chunk_hash(blocks.iter().copied());
        let untouched = ChunkState { version: 0, hash: hash(&blocks) };
        replica.want(ORIGIN).expect("room");
        let placed = replica.placed_epoch();
        replica.on_event(Event::ChunkState { pos: ORIGIN, state: untouched, parcel: None });
        advance_until(&mut replica, "the chunk to be held", |replica| replica.chunk(ORIGIN).is_some());
        assert_eq!(replica.placed_epoch(), placed, "a chunk that arrives");

        let mut edit = |replica: &mut Replica, version, block| {
            blocks[0] = bare(block);
            let hash = hash(&blocks);
            replica.hear_edit(EditEvent { pos: ORIGIN, version, index: 0, voxel: blocks[0], hash });
        };
        edit(&mut replica, 1, AIR);
        assert_eq!(replica.placed_epoch(), placed, "a block that goes");
        edit(&mut replica, 2, 1);
        assert_eq!(replica.placed_epoch(), placed + 1, "a block put down, read before its job is done");
        advance_until(&mut replica, "the edits to be held", |replica| replica.stats().edits_applied == 2);
        assert_eq!(replica.placed_epoch(), placed + 1, "building it in adds nothing");

        pool.stop();
        worker.join().expect("the worker ends");
    }

    #[test]
    fn a_chunk_taken_in_is_counted_though_as_many_are_let_go() {
        clock::start();
        let (mut replica, pool) = replica_and_pool(&SPEC);
        let worker = serve(&replica, pool);
        let counts = |replica: &Replica| (replica.stats().chunks_resident, replica.stats().chunks_taken_in);
        let generated = generated_at_origin();
        let hash = |blocks: &Blocks| crate::world::codec::chunk_hash(blocks.iter().copied());
        replica.want(ORIGIN).expect("room");
        let untouched = ChunkState { version: 0, hash: hash(&generated) };
        replica.on_event(Event::ChunkState { pos: ORIGIN, state: untouched, parcel: None });
        advance_until(&mut replica, "the chunk to be held", |replica| replica.chunk(ORIGIN).is_some());
        assert_eq!(counts(&replica), (1, 1));

        let mut blocks = generated.clone();
        blocks[0] = other(blocks[0]);
        replica.hear_edit(EditEvent { pos: ORIGIN, version: 1, index: 0, voxel: blocks[0], hash: hash(&blocks) });
        advance_until(&mut replica, "the edit to be held", |replica| replica.stats().edits_applied == 1);
        assert_eq!(counts(&replica), (1, 1), "a newer version of a held chunk");

        // One let go and another taken in with no look at the counts between.
        let beside = ChunkPos::new(1, 0, 0);
        replica.want(beside).expect("room");
        replica.unwant(ORIGIN).expect("queue room");
        let worldgen = crate::content::tests_support::test_shared().worldgen();
        let mut blocks = crate::world::chunk::air();
        crate::world::worldgen::Generator::new().generate_chunk(&worldgen, 1, beside, &mut blocks);
        let state = ChunkState { version: 0, hash: hash(&blocks) };
        replica.on_event(Event::ChunkState { pos: beside, state, parcel: None });
        advance_until(&mut replica, "the other chunk to be held", |replica| replica.chunk(beside).is_some());
        assert_eq!(counts(&replica), (1, 2));

        pool.stop();
        worker.join().expect("the worker ends");
    }

    fn marked(voxel: Voxel, mode: RampMode) -> Voxel {
        Voxel::new(voxel.block(), mode).expect("it fits")
    }

    #[test]
    fn an_edit_heard_shows_its_mode_before_and_after_it_is_built_in() {
        use super::Collision::Voxel as Block;
        clock::start();
        let (mut replica, pool) = replica_and_pool(&SPEC);
        let worker = crate::workers::spawn(0, pool, &replica.shared.inbox);
        let mut blocks = generated_at_origin();
        let hash = |blocks: &Blocks| crate::world::codec::chunk_hash(blocks.iter().copied());
        let untouched = ChunkState { version: 0, hash: hash(&blocks) };
        replica.want(ORIGIN).expect("room");
        replica.on_event(Event::ChunkState { pos: ORIGIN, state: untouched, parcel: None });
        advance_until(&mut replica, "the chunk to be held", |replica| replica.chunk(ORIGIN).is_some());

        // Edits of the mode alone: the first goes to a job at once, and the second waits in the queue.
        let edits = [(VoxelPos::new(0, 0, 0), RampMode::On(3)), (VoxelPos::new(1, 0, 0), RampMode::Off)];
        for (version, (at, mode)) in (1..).zip(edits) {
            let voxel = marked(blocks[at.index()], mode);
            blocks[at.index()] = voxel;
            let index = u16::try_from(at.index()).expect("a voxel index");
            replica.hear_edit(EditEvent { pos: ORIGIN, version, index, voxel, hash: hash(&blocks) });
        }
        let shows = |replica: &Replica| {
            for (at, _) in edits {
                let voxel = blocks[at.index()];
                assert_eq!((replica.voxel(at), replica.collision(at)), (Some(voxel), Block(voxel)), "{at:?}");
            }
        };
        shows(&replica);
        advance_until(&mut replica, "the edits to be held", |replica| replica.stats().edits_applied == 2);
        assert!(edits.iter().all(|&(at, _)| replica.heard(at).is_none()), "read from the chunk held");
        // The hash covers the marks, so a chunk that lost one in being built is not read.
        shows(&replica);

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// An unknown block reads as nothing to stand on, so one that was shown while it waited for a
    /// job to refuse it would open the ground.
    #[test]
    fn an_edit_of_a_block_past_the_palette_is_never_shown() {
        clock::start();
        let (mut replica, pool) = replica_and_pool(&SPEC);
        let worker = crate::workers::spawn(0, pool, &replica.shared.inbox);
        let blocks = generated_at_origin();
        let hash = crate::world::codec::chunk_hash(blocks.iter().copied());
        replica.want(ORIGIN).expect("room");
        replica.on_event(Event::ChunkState { pos: ORIGIN, state: ChunkState { version: 0, hash }, parcel: None });
        advance_until(&mut replica, "the chunk to be held", |replica| replica.chunk(ORIGIN).is_some());
        // No job can run from here, so what is read is what hearing the edit alone did.
        pool.stop();
        worker.join().expect("the worker ends");

        let table = replica.api.table();
        let index = blocks.iter().position(|voxel| table.solid(voxel.block())).expect("ground to open");
        let past = MorkBlockId::try_from(table.kinds).expect("the palette is small");
        let (x, y, z) = local_xyz(index);
        let [x, y, z] = [x, y, z].map(|c| i32::try_from(c).expect("within a chunk"));
        let at = VoxelPos::new(x, y, z);
        let voxel = Voxel::bare(past).expect("it fits the word");
        let index = u16::try_from(index).expect("a voxel index");
        replica.hear_edit(EditEvent { pos: ORIGIN, version: 1, index, voxel, hash });
        // The aim still reads the ground held; the chunk, now behind, is not ready to be stood on.
        assert_eq!(replica.voxel(at), Some(blocks[usize::from(index)]));
        assert!(matches!(replica.collision(at), Collision::Unready));
    }

    /// The section of `edits`, the last of which makes the chunk's version `last`; what `taken` is told of it.
    fn told_of_section(replica: &mut Replica, last: u32, edits: &[(usize, Voxel)]) -> Vec<(u32, u16, Voxel)> {
        let count = u8::try_from(edits.len()).expect("a section is short");
        let mut told = Vec::new();
        let section = ChunkSection { pos: ORIGIN, count, last, check: last };
        replica.on_edits(EditsRecord::Chunk(section), |_| panic!("no edit yet"));
        for (version, &(index, voxel)) in (last + 1 - u32::from(count)..).zip(edits) {
            let index = u16::try_from(index).expect("a voxel index");
            let entry = ChunkEntry { pos: ORIGIN, version, index, voxel };
            replica.on_edits(EditsRecord::Voxel(entry), |edit| told.push((edit.version, edit.index, edit.voxel)));
        }
        told
    }

    /// A word that the ground cannot hold is read by nobody, for no moment: it is not in the queue and not among the
    /// loose edits, and the prediction does not hear of it, nor of the section's other edits.
    #[test]
    fn no_word_the_ground_cannot_hold_is_read_or_told_before_a_worker_judges_it() {
        use crate::content::tests_support::{illegal_words, shaped_blocks};
        use crate::world::block::Facing;
        clock::start();
        let (table, [slant, ..]) = shaped_blocks();
        let turned = Voxel::new(slant, RampMode::Faced(Facing::of_turns(1).expect("a quarter turn"))).expect("it fits");
        let stone = Voxel::new(crate::content::tests_support::test_block("stone"), RampMode::Off).expect("it fits");
        let past = Voxel::bare(MorkBlockId::try_from(table.kinds).expect("small")).expect("it fits");
        for faceted in [false, true] {
            let mut worldgen = crate::content::tests_support::test_shared().worldgen();
            worldgen.faceted = faceted.into();
            let (mut replica, pool) = replica_and_pool_of(&SPEC, &table, &worldgen);
            let worker = serve(&replica, pool);
            replica.look_from(ORIGIN, MorkViewDistance::cube(0)).expect("fits");
            replica.want(ORIGIN).expect("room");
            let blocks = crate::world::chunk::air();
            let held = ChunkState { version: 1, hash: crate::world::codec::chunk_hash(blocks.iter().copied()) };
            send_chunk(&mut replica, held, &blocks);
            advance_until(&mut replica, "the chunk to be held", |replica| replica.chunk(ORIGIN).is_some());
            // No job can run from here, so what is read is what hearing the edits alone did.
            pool.stop();
            worker.join().expect("the worker ends");

            let [bad, beside, far] = [[3, 4, 5], [4, 4, 5], [9, 9, 9]].map(|[x, y, z]| VoxelPos::new(x, y, z));
            let mut version = 1;
            let mut illegal = illegal_words(faceted);
            illegal.push(past);
            for (nth, word) in illegal.into_iter().enumerate() {
                let what = format!("{word:?}, faceted {faceted}");
                // Newer than all that was heard, amid a section whose other edits are legal.
                version += 3;
                let section = [(beside.index(), stone), (bad.index(), word), (beside.index(), stone)];
                assert_eq!(told_of_section(&mut replica, version, &section), [], "{what}");
                let read = |replica: &Replica| [bad, beside].map(|at| (replica.voxel(at), replica.heard(at)));
                assert_eq!(read(&replica), [(Some(blocks[0]), None); 2], "{what}, queued");
                assert_eq!(replica.collision(bad), Collision::Unready, "{what}: the chunk is behind");
                if nth == 0 {
                    assert_eq!(replica.stats().refetches, 1, "{what}: a gap, for which the chunk is asked whole");
                }
                // Older than what is heard next, where a legal section is kept loose.
                version += 2;
                let _ = told_of_section(&mut replica, version, &[(far.index(), stone)]);
                assert_eq!(replica.voxel(far), Some(stone), "{what}: a legal edit is read at once");
                assert_eq!(told_of_section(&mut replica, version - 1, &[(bad.index(), word)]), [], "{what}");
                assert_eq!(read(&replica), [(Some(blocks[0]), None); 2], "{what}, loose");
            }
            // A legal edit of the same voxel after it is read and told, and does not make the chunk current.
            version += 1;
            let index = u16::try_from(bad.index()).expect("a voxel index");
            assert_eq!(told_of_section(&mut replica, version, &[(bad.index(), stone)]), [(version, index, stone)]);
            assert_eq!((replica.voxel(bad), replica.collision(bad)), (Some(stone), Collision::Unready));
            // A slant that lies as it says is a word like another where the ground holds it. Where it does not, what
            // was heard before the gap is let go too, and the chunk held is read until the whole one comes.
            version += 1;
            let told = told_of_section(&mut replica, version, &[(bad.index(), turned)]);
            assert_eq!(
                (told.len(), replica.voxel(bad)),
                if faceted { (1, Some(turned)) } else { (0, Some(blocks[0])) }
            );
        }
    }

    #[test]
    fn a_guess_that_changes_only_the_mode_is_laid_over() {
        clock::start();
        let spec = MorkSessionSpec { mesh_pages: 64, predicted_slots: 1, ..SPEC };
        let (mut replica, pool) = replica_and_pool(&spec);
        let worker = crate::workers::spawn(0, pool, &replica.shared.inbox);
        let blocks = generated_at_origin();
        let untouched = ChunkState { version: 0, hash: crate::world::codec::chunk_hash(blocks.iter().copied()) };
        replica.want(ORIGIN).expect("room");
        replica.on_event(Event::ChunkState { pos: ORIGIN, state: untouched, parcel: None });
        advance_until(&mut replica, "the chunk to be held", |replica| replica.chunk(ORIGIN).is_some());
        let entry = replica.entry_of(ORIGIN).expect("held");

        let guess = marked(blocks[1], RampMode::Off);
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[OverlayVoxel { index: 1, voxel: guess }], 0);
        replica.finish_overlay_sync();
        let shown = replica.tables.entries[entry].shown as usize;
        advance_until(&mut replica, "the guess to be built", |replica| {
            let state = &replica.tables.shown_states[shown];
            state.current.is_some() && state.building == BuildingPhase::None
        });
        let slot = replica.tables.shown_states[shown].current.expect("built");
        assert_eq!(replica.api.chunk_voxel(slot, 1), Some(guess));

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// What a prediction reads is the server's word, or nothing: the chunk stays held through every
    /// state it is in, and answers only where it is exactly what the server last told.
    #[test]
    fn a_prediction_reads_a_chunk_only_where_it_is_what_the_server_told() {
        use super::ChunkHeld::{Absent, Loading, Resident};
        use super::Collision::{Outside, Unready, Voxel as Block};
        clock::start();
        let (mut replica, pool) = replica_and_pool(&SPEC);
        let worker = crate::workers::spawn(0, pool, &replica.shared.inbox);
        let mut blocks = generated_at_origin();
        let hash = |blocks: &Blocks| crate::world::codec::chunk_hash(blocks.iter().copied());
        let (at, beside) = (VoxelPos::new(0, 0, 0), VoxelPos::new(1, 0, 0));
        let (was, by) = (blocks[at.index()], blocks[beside.index()]);
        let edit = |version, at: VoxelPos, voxel, blocks: &Blocks| EditEvent {
            pos: ORIGIN,
            version,
            index: u16::try_from(at.index()).expect("a voxel index"),
            voxel,
            hash: hash(blocks),
        };
        let held = |replica: &Replica| replica.chunk(ORIGIN).is_some();
        let tracked = |replica: &Replica| (replica.chunk_held(ORIGIN), replica.heard_version(ORIGIN));

        assert_eq!(tracked(&replica), (Absent, None), "never wanted");
        replica.want(ORIGIN).expect("room");
        assert_eq!(replica.collision(at), Unready, "a chunk not yet held");
        assert_eq!(tracked(&replica), (Loading, None), "wanted, not resident");
        replica.on_event(Event::ChunkState {
            pos: ORIGIN,
            state: ChunkState { version: 0, hash: hash(&blocks) },
            parcel: None,
        });
        advance_until(&mut replica, "the chunk to be held", |replica| held(replica));
        assert_eq!(tracked(&replica), (Resident(0), Some(0)));
        assert_eq!(replica.collision(at), Block(was), "a chunk the server told is read");
        assert_eq!(replica.collision(VoxelPos::new(0, 0, -1)), Unready, "a chunk not held is not ground");
        let below = VoxelPos::new(0, crate::world::coords::MIN_Y - 1, 0);
        assert_eq!(replica.collision(below), Outside, "past the world's floor, as the server's residency says");

        // Edits that follow each other are read at once, in flight, queued or built in.
        blocks[at.index()] = other(was);
        replica.hear_edit(edit(1, at, other(was), &blocks));
        blocks[beside.index()] = other(by);
        replica.hear_edit(edit(2, beside, other(by), &blocks));
        assert_eq!((replica.collision(at), replica.collision(beside)), (Block(other(was)), Block(other(by))));
        assert_eq!(replica.heard_version(ORIGIN), Some(2), "contiguous across inflight and queued edits");
        advance_until(&mut replica, "both edits to be held", |replica| replica.stats().edits_applied == 2);
        assert_eq!((replica.collision(at), tracked(&replica)), (Block(other(was)), (Resident(2), Some(2))));

        // A gap: the edit between is missed, so nothing the edits say is what the server judges by.
        blocks[at.index()] = was;
        replica.hear_edit(edit(4, at, was, &blocks));
        assert_eq!((replica.collision(at), replica.collision(beside)), (Unready, Unready), "behind the server's word");
        assert_eq!(replica.heard_version(ORIGIN), Some(2), "a non-contiguous edit does not advance heard_version");
        assert!(held(&replica), "the chunk is not let go while it waits for its repair");
        // The repair is the whole chunk, read once it is installed and not before.
        let mut bytes = Vec::new();
        crate::world::codec::encode(&blocks, &mut bytes);
        let state = ChunkState { version: 4, hash: hash(&blocks) };
        let parcel = replica.shared.inbox.put(&bytes).expect("a free buffer");
        replica.on_event(Event::ChunkState { pos: ORIGIN, state, parcel: Some(parcel) });
        assert_eq!(replica.collision(at), Unready, "a chunk sent and not yet installed is not what is held");
        advance_until(&mut replica, "the repair to be installed", |replica| {
            replica.chunk(ORIGIN).is_some_and(|chunk| chunk.state == state)
        });
        assert_eq!((replica.collision(at), replica.collision(beside)), (Block(was), Block(other(by))));

        // A hash that does not match what the server tells: the chunk is wrong, whatever its edits say.
        replica.on_event(Event::Digest { pos: ORIGIN, state: ChunkState { version: 4, hash: !state.hash } });
        assert_eq!(replica.collision(at), Unready, "a failed hash is not read");
        assert!(held(&replica), "and the chunk is kept");
        // A chunk sent that does not build is no repair, and says nothing either.
        let wrong = ChunkState { version: 5, hash: 1 };
        let parcel = replica.shared.inbox.put(&bytes).expect("a free buffer");
        replica.on_event(Event::ChunkState { pos: ORIGIN, state: wrong, parcel: Some(parcel) });
        let entry = |replica: &Replica| replica.tables.entries[replica.entry_of(ORIGIN).expect("wanted")];
        advance_until(&mut replica, "the failed install", |replica| {
            let entry = entry(replica);
            entry.inflight.is_none() && entry.parcel.is_none() && entry.ask == super::Ask::AwaitsWord
        });
        assert!(held(&replica), "the chunk is kept through a failed install");
        assert_eq!(replica.collision(at), Unready);
        // The repair that verifies, and the chunk is read again, with no unloading between.
        blocks[beside.index()] = by;
        bytes.clear();
        crate::world::codec::encode(&blocks, &mut bytes);
        let state = ChunkState { version: 6, hash: hash(&blocks) };
        let parcel = replica.shared.inbox.put(&bytes).expect("a free buffer");
        replica.on_event(Event::ChunkState { pos: ORIGIN, state, parcel: Some(parcel) });
        advance_until(&mut replica, "the verified repair", |replica| {
            replica.chunk(ORIGIN).is_some_and(|chunk| chunk.state == state)
        });
        assert_eq!((replica.collision(at), replica.collision(beside)), (Block(was), Block(by)));

        // The chunk sent again as it is held, as a want made twice brings it: what is held is the server's word
        // already, so it is read through the install that replaces it with itself, and not only before and after.
        let again = replica.shared.inbox.put(&bytes).expect("a free buffer");
        replica.on_event(Event::ChunkState { pos: ORIGIN, state, parcel: Some(again) });
        assert!(entry(&replica).inflight.is_some(), "the install is under way");
        assert_eq!((replica.collision(at), replica.collision(beside)), (Block(was), Block(by)));
        advance_until(&mut replica, "the install of what was held", |replica| entry(replica).inflight.is_none());
        assert_eq!((replica.collision(at), replica.collision(beside)), (Block(was), Block(by)));
        assert_eq!(replica.stats().chunks_resident, 1, "never unloaded");
        assert_eq!(tracked(&replica), (Resident(6), Some(6)));
        replica.unwant(ORIGIN).expect("unwant fits");
        assert_eq!(tracked(&replica), (Absent, None), "let go");
        replica.want(ORIGIN).expect("room");
        assert_eq!(tracked(&replica), (Loading, None));
        replica.begin_end();
        assert_eq!(tracked(&replica), (Absent, None), "ending drops all");

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// The server's next edit of the chunk at `ORIGIN`, of the voxel at `at`, taken by `blocks`.
    pub(super) fn next_edit(blocks: &mut Blocks, version: u32, at: VoxelPos) -> EditEvent {
        let voxel = other(blocks[at.index()]);
        blocks[at.index()] = voxel;
        let hash = crate::world::codec::chunk_hash(blocks.iter().copied());
        let index = u16::try_from(at.index()).expect("a voxel index");
        EditEvent { pos: ORIGIN, version, index, voxel, hash }
    }

    /// A hash other than `hash` that folds to the same check, as a chunk the server generated
    /// differently might have.
    fn alike_folded(hash: u64) -> u64 {
        let alike = hash ^ 0x0000_0001_0000_0001;
        assert!(alike != hash && fold_check(alike) == fold_check(hash));
        alike
    }

    /// The server's answer for `ORIGIN` as the seed makes it, but for what the fold loses.
    fn answer_alike_the_generated(replica: &mut Replica) {
        let hash = alike_folded(crate::world::codec::chunk_hash(generated_at_origin().iter().copied()));
        replica.on_event(Event::ChunkState { pos: ORIGIN, state: ChunkState { version: 0, hash }, parcel: None });
    }

    /// Waits for the chunk built at `ORIGIN` to be found wrong and asked for whole, not held, then
    /// answers with `theirs` at `version` and waits for it.
    fn assert_refetched_and_repaired(replica: &mut Replica, version: u32, theirs: &Blocks) {
        advance_until(replica, "the chunk to be built", |replica| {
            replica.stats().refetches > 0 || replica.chunk(ORIGIN).is_some()
        });
        assert!(replica.chunk(ORIGIN).is_none(), "the generated chunk is not taken for the server's");
        assert_eq!(replica.stats().refetches, 1);
        let mut bytes = Vec::new();
        crate::world::codec::encode(theirs, &mut bytes);
        let parcel = replica.shared.inbox.put(&bytes).expect("a free buffer");
        let state = ChunkState { version, hash: crate::world::codec::chunk_hash(theirs.iter().copied()) };
        replica.on_event(Event::ChunkState { pos: ORIGIN, state, parcel: Some(parcel) });
        advance_until(replica, "the server's chunk to be held", |replica| replica.chunk(ORIGIN).is_some());
        assert_eq!(replica.chunk(ORIGIN).map(|chunk| chunk.state), Some(state));
        let at = VoxelPos::new(2, 0, 0);
        assert_eq!(replica.voxel(at), Some(theirs[at.index()]));
    }

    /// The chunk the server holds in these tests: not the one the seed makes here.
    fn server_s_own() -> Box<Blocks> {
        let mut theirs = generated_at_origin();
        let at = VoxelPos::new(2, 0, 0).index();
        theirs[at] = other(theirs[at]);
        theirs
    }

    #[test]
    fn a_generated_chunk_is_held_to_the_whole_hash() {
        clock::start();
        let (mut replica, pool) = replica_and_pool(&SPEC);
        let worker = serve(&replica, pool);
        replica.want(ORIGIN).expect("room");
        answer_alike_the_generated(&mut replica);
        assert_refetched_and_repaired(&mut replica, 0, &server_s_own());
        pool.stop();
        worker.join().expect("the worker ends");
    }

    #[test]
    fn a_generated_chunk_edits_are_built_on_is_held_to_the_whole_hash() {
        clock::start();
        let (mut replica, pool) = replica_and_pool(&SPEC);
        let worker = serve(&replica, pool);
        replica.want(ORIGIN).expect("room");
        // The edit overtakes the answer. Its own check is of the edit on the chunk generated here,
        // so only the base can be found wrong.
        let mut blocks = generated_at_origin();
        let at = VoxelPos::new(0, 0, 0);
        replica.hear_edit(next_edit(&mut blocks, 1, at));
        answer_alike_the_generated(&mut replica);
        let mut theirs = server_s_own();
        theirs[at.index()] = blocks[at.index()];
        assert_refetched_and_repaired(&mut replica, 1, &theirs);
        assert_eq!(replica.stats().edits_applied, 0, "nothing was built on the wrong chunk");
        pool.stop();
        worker.join().expect("the worker ends");
    }

    #[test]
    fn a_generation_that_waited_for_room_is_held_to_the_whole_hash() {
        clock::start();
        let (mut replica, pool) = replica_and_pool(&SPEC);
        let worker = serve(&replica, pool);
        // The server's own hash first: what waits keeps the hash it was told, not merely one that differs.
        replica.want(ORIGIN).expect("room");
        let held = hold_jobs(&mut replica);
        let hash = crate::world::codec::chunk_hash(generated_at_origin().iter().copied());
        replica.on_event(Event::ChunkState { pos: ORIGIN, state: ChunkState { version: 0, hash }, parcel: None });
        release_jobs(&mut replica, held);
        advance_until(&mut replica, "the chunk to be held", |replica| replica.chunk(ORIGIN).is_some());
        assert_eq!(replica.stats().refetches, 0);
        replica.unwant(ORIGIN).expect("queue room");

        replica.want(ORIGIN).expect("room");
        let held = hold_jobs(&mut replica);
        answer_alike_the_generated(&mut replica);
        assert!(replica.tables.entries[replica.entry_of(ORIGIN).expect("wanted")].inflight.is_none());
        release_jobs(&mut replica, held);
        assert_refetched_and_repaired(&mut replica, 0, &server_s_own());
        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// Takes every free node of the edit pool, so that the next edit finds it full.
    pub(crate) fn exhaust_edit_pool(replica: &mut Replica) -> Vec<u32> {
        std::iter::from_fn(|| replica.tables.edits.free.pop()).collect()
    }

    /// Takes every free slot, so that no job starts and what is heard waits.
    pub(crate) fn hold_jobs(replica: &mut Replica) -> Vec<u32> {
        std::iter::from_fn(|| replica.tables.free_slots.pop()).collect()
    }

    /// Gives the slots back and starts what waited for them.
    pub(crate) fn release_jobs(replica: &mut Replica, slots: Vec<u32>) {
        for slot in slots {
            replica.tables.free_slots.push(slot);
        }
        replica.advance();
    }

    /// A replica holding the generated chunk at `ORIGIN`, the chunk's voxels, and the worker.
    fn holding_origin() -> (Replica, Box<Blocks>, &'static Pool, std::thread::JoinHandle<()>) {
        clock::start();
        let (mut replica, pool) = replica_and_pool(&SPEC);
        let worker = serve(&replica, pool);
        let blocks = generated_at_origin();
        let hash = crate::world::codec::chunk_hash(blocks.iter().copied());
        replica.want(ORIGIN).expect("room");
        replica.on_event(Event::ChunkState { pos: ORIGIN, state: ChunkState { version: 0, hash }, parcel: None });
        advance_until(&mut replica, "the chunk to be held", |replica| replica.chunk(ORIGIN).is_some());
        (replica, blocks, pool, worker)
    }

    fn chunk_at(version: u32, blocks: &Blocks) -> ChunkState {
        ChunkState { version, hash: crate::world::codec::chunk_hash(blocks.iter().copied()) }
    }

    fn held_at(replica: &Replica, state: ChunkState) -> bool {
        replica.chunk(ORIGIN).is_some_and(|chunk| chunk.state == state)
    }

    pub(super) fn along_x(x: u32) -> VoxelPos {
        VoxelPos::new(i32::try_from(x % 8).expect("small"), i32::try_from(x / 8).expect("small"), 0)
    }

    /// Hears `run`, edits of one chunk, as one section of an `Edits`.
    fn hear_section(replica: &mut Replica, run: &[EditEvent]) {
        let mut encoder = crate::protocol::EditsEncoder::new();
        assert!(encoder.chunk_run(run));
        replica.hear_datagram(&mut encoder);
    }

    /// The server's next `count` edits of the chunk at `ORIGIN` after version `after`, along x.
    fn next_edits(blocks: &mut Blocks, after: u32, count: u32) -> Vec<EditEvent> {
        (after + 1..=after + count).map(|version| next_edit(blocks, version, along_x(version))).collect()
    }

    /// A chunk wanted and not yet answered takes the sections heard meanwhile: the answer is of use
    /// where they go on from it, and nothing more is asked for.
    #[test]
    fn sections_heard_before_the_answer_are_built_on_it() {
        clock::start();
        let (mut replica, pool) = replica_and_pool(&SPEC);
        let worker = serve(&replica, pool);
        let mut blocks = generated_at_origin();
        replica.want(ORIGIN).expect("room");
        while replica.shared.try_next_command().is_some() {}
        next_edits(&mut blocks, 0, 2);
        let sent = blocks.clone();
        hear_section(&mut replica, &next_edits(&mut blocks, 2, 2));
        hear_section(&mut replica, &next_edits(&mut blocks, 4, 2));
        send_chunk(&mut replica, chunk_at(2, &sent), &sent);
        hear_section(&mut replica, &next_edits(&mut blocks, 6, 2));
        let state = chunk_at(8, &blocks);
        advance_until(&mut replica, "the answer and the sections", |replica| held_at(replica, state));
        assert_eq!((replica.stats().refetches, replica.stats().edits_applied), (0, 6));
        assert!(replica.shared.try_next_command().is_none(), "no further want");

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// An answer the sections heard before it do not go on from is of no use: one more is asked for.
    #[test]
    fn a_gap_after_an_answer_not_yet_come_asks_for_the_chunk_once() {
        clock::start();
        let (mut replica, pool) = replica_and_pool(&SPEC);
        let worker = serve(&replica, pool);
        let mut blocks = generated_at_origin();
        replica.want(ORIGIN).expect("room");
        next_edits(&mut blocks, 0, 2);
        let sent = blocks.clone();
        hear_section(&mut replica, &next_edits(&mut blocks, 2, 2));
        next_edits(&mut blocks, 4, 2);
        hear_section(&mut replica, &next_edits(&mut blocks, 6, 2));
        send_chunk(&mut replica, chunk_at(2, &sent), &sent);
        assert_eq!((replica.stats().refetches, replica.chunk(ORIGIN).is_some()), (1, false));
        send_chunk(&mut replica, chunk_at(8, &blocks), &blocks);
        let state = chunk_at(8, &blocks);
        advance_until(&mut replica, "the second answer", |replica| held_at(replica, state));
        assert_eq!(replica.stats().refetches, 1);

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// The first edit of a chunk can overtake the answer that says it was never edited: it is built
    /// on the generated chunk.
    #[test]
    fn a_section_that_overtakes_the_answer_of_a_chunk_never_edited_is_built_on_it() {
        clock::start();
        let (mut replica, pool) = replica_and_pool(&SPEC);
        let worker = serve(&replica, pool);
        let mut blocks = generated_at_origin();
        let seeded = chunk_at(0, &blocks);
        replica.want(ORIGIN).expect("room");
        hear_section(&mut replica, &next_edits(&mut blocks, 0, 2));
        replica.on_event(Event::ChunkState { pos: ORIGIN, state: seeded, parcel: None });
        let state = chunk_at(2, &blocks);
        advance_until(&mut replica, "the chunk and the section", |replica| held_at(replica, state));
        assert_eq!((replica.stats().refetches, replica.stats().edits_applied), (0, 2));

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// What the player aims at reads an edit heard past a lost one, while the chunk is asked for and
    /// once it has come.
    #[test]
    fn an_edit_past_a_lost_one_is_what_its_voxel_holds() {
        let (mut replica, mut blocks, pool, worker) = holding_origin();
        let solid = blocks.iter().position(|&voxel| voxel != Voxel::default()).expect("ground in the chunk");
        let (x, y, z) = crate::world::coords::local_xyz(solid);
        let [x, y, z] = [x, y, z].map(|at| i32::try_from(at).expect("small"));
        let at = VoxelPos::new(x, y, z);
        next_edit(&mut blocks, 1, VoxelPos::new(i32::from(at.x == 0), at.y, at.z));
        let lost = blocks.clone();
        blocks[solid] = Voxel::default();
        let hash = crate::world::codec::chunk_hash(blocks.iter().copied());
        let index = u16::try_from(solid).expect("a voxel index");
        replica.hear_edit(EditEvent { pos: ORIGIN, version: 2, index, voxel: Voxel::default(), hash });
        assert_eq!(replica.stats().refetches, 1, "the first edit was lost");
        assert_eq!(replica.voxel(at), Some(Voxel::default()), "before the repair");

        send_chunk(&mut replica, chunk_at(1, &lost), &lost);
        assert_eq!(replica.voxel(at), Some(Voxel::default()), "with the repair on its way");
        let state = chunk_at(2, &blocks);
        advance_until(&mut replica, "the repair and the edit after it", |replica| held_at(replica, state));
        assert_eq!(replica.voxel(at), Some(Voxel::default()), "after the repair");

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// The last version a chunk can have: it installs, and takes a section that ends there.
    #[test]
    fn a_chunk_at_the_last_version_is_held() {
        clock::start();
        for at in [u32::MAX, u32::MAX - 2] {
            let (mut replica, pool) = replica_and_pool(&SPEC);
            let worker = serve(&replica, pool);
            let mut blocks = generated_at_origin();
            replica.want(ORIGIN).expect("room");
            send_chunk(&mut replica, chunk_at(at, &blocks), &blocks);
            let state = chunk_at(at, &blocks);
            advance_until(&mut replica, "the chunk", |replica| held_at(replica, state));
            if at < u32::MAX {
                hear_section(&mut replica, &next_edits(&mut blocks, at, 2));
                let state = chunk_at(u32::MAX, &blocks);
                advance_until(&mut replica, "the section", |replica| held_at(replica, state));
                assert_eq!(replica.stats().edits_applied, 2);
            }
            assert_eq!(replica.stats().refetches, 0);

            pool.stop();
            worker.join().expect("the worker ends");
        }
    }

    /// A section is acted on once it is whole: an idle chunk starts one job that builds all of it.
    #[test]
    fn a_section_is_built_by_one_job() {
        let (mut replica, mut blocks, pool, worker) = holding_origin();
        let entry = |replica: &Replica| replica.tables.entries[replica.entry_of(ORIGIN).expect("wanted")];
        hear_section(&mut replica, &next_edits(&mut blocks, 0, 8));
        assert_eq!((entry(&replica).inflight.expect("a job").run.len(), entry(&replica).queued.len()), (8, 0));
        let state = chunk_at(8, &blocks);
        advance_until(&mut replica, "the section to be held", |replica| held_at(replica, state));
        assert_eq!((replica.stats().edits_applied, replica.stats().refetches), (8, 0));

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// A section heard twice, and one that begins before what is held: what is held already is
    /// skipped, the rest is applied and checked at the section's end, and nothing is asked for.
    #[test]
    fn a_section_heard_again_or_over_what_is_held_applies_only_what_is_new() {
        let (mut replica, mut blocks, pool, worker) = holding_origin();
        let first = next_edits(&mut blocks, 0, 2);
        let second = blocks.clone();
        let mut over = first.clone();
        over.extend(next_edits(&mut blocks, 2, 2));
        hear_section(&mut replica, &first);
        let state = chunk_at(2, &second);
        advance_until(&mut replica, "the first section to be held", |replica| held_at(replica, state));
        hear_section(&mut replica, &first);
        assert!(replica.tables.entries[replica.entry_of(ORIGIN).expect("wanted")].inflight.is_none());

        hear_section(&mut replica, &over);
        let state = chunk_at(4, &blocks);
        advance_until(&mut replica, "the rest to be held", |replica| held_at(replica, state));
        assert_eq!((replica.stats().edits_applied, replica.stats().refetches), (4, 0));

        // Over what still waits for a job.
        let held = hold_jobs(&mut replica);
        let waiting = next_edits(&mut blocks, 4, 2);
        let mut over = waiting.clone();
        over.extend(next_edits(&mut blocks, 6, 2));
        hear_section(&mut replica, &waiting);
        hear_section(&mut replica, &over);
        release_jobs(&mut replica, held);
        let state = chunk_at(8, &blocks);
        advance_until(&mut replica, "what waited and the rest to be held", |replica| held_at(replica, state));
        assert_eq!((replica.stats().edits_applied, replica.stats().refetches), (8, 0));

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// A lost datagram shows in the next section of the chunk as a gap, which the chunk is asked for
    /// over; the sections heard meanwhile are built on the answer.
    #[test]
    fn a_lost_section_asks_for_the_chunk_and_keeps_the_ones_after_it() {
        use super::Collision::Unready;
        let (mut replica, mut blocks, pool, worker) = holding_origin();
        next_edits(&mut blocks, 0, 3);
        let lost = blocks.clone();
        hear_section(&mut replica, &next_edits(&mut blocks, 3, 3));
        assert_eq!((replica.collision(along_x(4)), replica.stats().refetches), (Unready, 1));
        send_chunk(&mut replica, chunk_at(3, &lost), &lost);
        let state = chunk_at(6, &blocks);
        advance_until(&mut replica, "the chunk and the section after it", |replica| held_at(replica, state));
        assert_eq!((replica.stats().refetches, replica.stats().edits_applied), (1, 3));

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// A replica holding the chunk at version 1, and the worker.
    pub(super) fn holding_one() -> (Replica, Box<Blocks>, &'static Pool, std::thread::JoinHandle<()>) {
        let (mut replica, mut blocks, pool, worker) = holding_origin();
        replica.hear_edit(next_edit(&mut blocks, 1, along_x(1)));
        let state = chunk_at(1, &blocks);
        advance_until(&mut replica, "the first edit to be held", |replica| held_at(replica, state));
        (replica, blocks, pool, worker)
    }

    fn free_nodes(replica: &Replica) -> usize {
        replica.tables.edits.free.len()
    }

    fn free_loose(replica: &Replica) -> usize {
        replica.tables.loose_edits.free.len()
    }

    /// Takes every node of the loose edits' pool but `left`, to be given back with
    /// `give_back_loose`.
    pub(super) fn drain_loose(replica: &mut Replica, left: usize) -> Vec<u32> {
        let free = &mut replica.tables.loose_edits.free;
        std::iter::from_fn(|| (free.len() > left).then(|| free.pop()).flatten()).collect()
    }

    pub(super) fn give_back_loose(replica: &mut Replica, nodes: Vec<u32>) {
        for node in nodes {
            replica.tables.loose_edits.free.push(node);
        }
    }

    /// Versions 2 to 4, 2 and 3 of one voxel and 4 of another, in each order the last is heard first:
    /// each voxel reads as the newest heard of it, which no run has.
    #[test]
    fn an_edit_heard_late_is_read_unless_a_newer_one_of_its_voxel_was_heard() {
        let (at, beside) = (along_x(2), along_x(3));
        for late in [[0, 1], [1, 0]] {
            let (mut replica, mut blocks, pool, worker) = holding_one();
            let two = next_edit(&mut blocks, 2, at);
            let three = next_edit(&mut blocks, 3, at);
            let four = next_edit(&mut blocks, 4, beside);
            replica.hear_edit(four);
            for edit in late.map(|which| [two, three][which]) {
                replica.hear_edit(edit);
            }
            assert_eq!((replica.voxel(at), replica.voxel(beside)), (Some(three.voxel), Some(four.voxel)), "{late:?}");
            assert_eq!((replica.heard_version(ORIGIN), replica.stats().refetches), (Some(1), 1), "no run has them");
            pool.stop();
            worker.join().expect("the worker ends");
        }
    }

    #[test]
    fn an_edit_heard_late_takes_room_once_and_none_where_the_chunk_held_has_it() {
        let (mut replica, mut blocks, pool, worker) = holding_one();
        let one = EditEvent { pos: ORIGIN, version: 1, index: 0, voxel: bare(1), hash: 0 };
        let two = next_edit(&mut blocks, 2, along_x(2));
        replica.hear_edit(next_edit(&mut blocks, 3, along_x(3)));
        replica.hear_edit(two);
        replica.hear_edit(two);
        let taken =
            |replica: &Replica| (queue::POOLED_EDITS - free_nodes(replica), queue::LOOSE_EDITS - free_loose(replica));
        assert_eq!(taken(&replica), (1, 1), "the run's edit, and the late one once");
        replica.hear_edit(one);
        assert_eq!(taken(&replica), (1, 1), "the chunk held has version 1");
        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// Sends the whole chunk at `version` and waits for it to be held.
    pub(super) fn repair(replica: &mut Replica, version: u32, blocks: &Blocks) {
        let state = chunk_at(version, blocks);
        send_chunk(replica, state, blocks);
        advance_until(replica, "the repair", |replica| held_at(replica, state));
    }

    /// Repairs to `version`, the newest there is, past all the aim went without: the loose edits'
    /// pool is whole, as the runs' is, and a late edit is read again.
    fn assert_open_once_held(replica: &mut Replica, blocks: &mut Blocks, version: u32) {
        repair(replica, version, blocks);
        assert_eq!((free_nodes(replica), free_loose(replica)), (queue::POOLED_EDITS, queue::LOOSE_EDITS));
        let late = next_edit(blocks, version + 1, along_x(6));
        replica.hear_edit(next_edit(blocks, version + 2, along_x(7)));
        replica.hear_edit(late);
        assert_eq!(replica.voxel(along_x(6)), Some(late.voxel));
    }

    /// A section that loses its newer edit of a voxel keeps no older one, though the loss itself
    /// frees a node.
    #[test]
    fn a_late_section_the_loose_pool_cannot_take_closes_the_chunk() {
        let (at, beside) = (along_x(2), along_x(3));
        let (mut replica, mut blocks, pool, worker) = holding_one();
        let was = (replica.voxel(at), replica.voxel(beside));
        let two = next_edit(&mut blocks, 2, beside);
        let three = next_edit(&mut blocks, 3, at);
        let four = next_edit(&mut blocks, 4, at);
        replica.hear_edit(next_edit(&mut blocks, 5, along_x(4)));
        let drained = drain_loose(&mut replica, 1);
        replica.hear_edit(two);
        assert_eq!(replica.voxel(beside), Some(two.voxel));
        hear_section(&mut replica, &[three, four]);
        assert_eq!((replica.voxel(at), replica.voxel(beside)), was);
        assert_eq!(replica.stats().edit_pool_full, 0, "the runs' pool was not full");
        give_back_loose(&mut replica, drained);
        assert_open_once_held(&mut replica, &mut blocks, 5);
        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// A run let go while the chunk is closed is not kept.
    #[test]
    fn a_run_let_go_after_a_loss_is_not_kept() {
        let at = along_x(2);
        let (mut replica, mut blocks, pool, worker) = holding_one();
        let was = replica.voxel(at);
        let two = next_edit(&mut blocks, 2, at);
        let three = next_edit(&mut blocks, 3, at);
        let drained = exhaust_edit_pool(&mut replica);
        replica.hear_edit(three);
        assert_eq!(replica.stats().edit_pool_full, 1);
        for node in drained {
            replica.tables.edits.free.push(node);
        }
        fail_install(&mut replica, 3, &blocks);
        replica.hear_edit(two);
        replica.hear_edit(next_edit(&mut blocks, 4, along_x(4)));
        assert_eq!(replica.voxel(at), was);
        assert_open_once_held(&mut replica, &mut blocks, 4);
        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// An edit lost and heard again while the chunk is closed is not kept either.
    #[test]
    fn nothing_is_kept_of_a_closed_chunk() {
        let (at, beside) = (along_x(2), along_x(3));
        let (mut replica, mut blocks, pool, worker) = holding_one();
        let was = (replica.voxel(at), replica.voxel(beside));
        next_edit(&mut blocks, 2, along_x(4));
        let three = next_edit(&mut blocks, 3, at);
        let four = next_edit(&mut blocks, 4, beside);
        replica.hear_edit(next_edit(&mut blocks, 5, along_x(5)));
        let drained = drain_loose(&mut replica, 0);
        replica.hear_edit(three);
        replica.hear_edit(four);
        give_back_loose(&mut replica, drained);
        replica.hear_edit(four);
        replica.hear_edit(three);
        assert_eq!((replica.voxel(at), replica.voxel(beside)), was);
        assert_open_once_held(&mut replica, &mut blocks, 5);
        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// An edit a closed chunk turns away, or one it drops on closing, keeps it closed past the one
    /// that found no room: no older one is read over it.
    #[test]
    fn a_chunk_stays_closed_until_it_holds_the_newest_edit_gone_without() {
        let at = along_x(2);
        for heard_before_the_loss in [false, true] {
            let (mut replica, mut blocks, pool, worker) = holding_one();
            next_edit(&mut blocks, 2, along_x(3));
            let three = next_edit(&mut blocks, 3, along_x(4));
            let at_three = blocks.clone();
            next_edit(&mut blocks, 4, along_x(5));
            let was = replica.voxel(at);
            let five = next_edit(&mut blocks, 5, at);
            let six = next_edit(&mut blocks, 6, at);
            replica.hear_edit(next_edit(&mut blocks, 7, along_x(6)));
            if heard_before_the_loss {
                replica.hear_edit(six);
            }
            let drained = drain_loose(&mut replica, 0);
            replica.hear_edit(three);
            give_back_loose(&mut replica, drained);
            if !heard_before_the_loss {
                replica.hear_edit(six);
            }
            repair(&mut replica, 3, &at_three);
            replica.hear_edit(five);
            assert_eq!(replica.voxel(at), was, "{heard_before_the_loss}");
            assert_open_once_held(&mut replica, &mut blocks, 7);
            pool.stop();
            worker.join().expect("the worker ends");
        }
    }

    /// A failed job whose queued run is kept and whose own run does not fit after it closes the
    /// chunk past the queued one, which is dropped with it.
    #[test]
    fn a_failed_job_that_loses_its_run_drops_the_queued_one_and_stays_closed_past_it() {
        let at = along_x(2);
        let (mut replica, mut blocks, pool, worker) = holding_one();
        let was = replica.voxel(at);
        let two = next_edit(&mut blocks, 2, along_x(3));
        let at_two = blocks.clone();
        let three = next_edit(&mut blocks, 3, at);
        let four = next_edit(&mut blocks, 4, at);
        let held = hold_jobs(&mut replica);
        replica.hear_edit(EditEvent { hash: two.hash ^ 1, ..two });
        release_jobs(&mut replica, held);
        hear_section(&mut replica, &[three, four]);
        let drained = drain_loose(&mut replica, 2);
        advance_until(&mut replica, "the run to fail", |replica| replica.stats().refetches == 1);
        give_back_loose(&mut replica, drained);
        assert_eq!(free_loose(&replica), queue::LOOSE_EDITS);
        repair(&mut replica, 2, &at_two);
        replica.hear_edit(three);
        assert_eq!(replica.voxel(at), was);
        assert_open_once_held(&mut replica, &mut blocks, 4);
        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// The loose edits of many chunks, let go at gaps, take none of the runs' room.
    #[test]
    fn loose_edits_of_many_chunks_leave_the_runs_all_their_room() {
        let (mut replica, mut blocks, pool, worker) = holding_one();
        let edit = next_edit(&mut blocks, 2, along_x(2));
        let others = (1..=8).map(|x| ChunkPos::new(x, 0, 0));
        for pos in others.clone() {
            replica.want(pos).expect("room");
            // Every second version: each gap lets the run before it go, sixteen of them.
            for version in (1..=33).step_by(2) {
                replica.hear_edit(EditEvent { pos, version, ..edit });
            }
        }
        assert_eq!(free_loose(&replica), 0);
        assert_eq!(free_nodes(&replica), queue::POOLED_EDITS - others.count(), "a run of one each");
        replica.hear_edit(edit);
        advance_until(&mut replica, "the run of another chunk", |replica| held_at(replica, chunk_at(2, &blocks)));
        assert_eq!((replica.voxel(along_x(2)), replica.stats().edit_pool_full), (Some(edit.voxel), 0));
        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// splitmix64: a seed is an order of events, the same on every run.
    pub(super) struct Orders(pub(super) u64);

    impl Orders {
        pub(super) fn below(&mut self, bound: u32) -> u32 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            u32::try_from((z ^ (z >> 31)) % u64::from(bound)).expect("below a u32")
        }
    }

    const VERSIONS: u32 = 24;

    /// The server's edits of one chunk, the chunk after each of them, which were heard, and the
    /// newest version any word told.
    struct Told {
        edits: Vec<EditEvent>,
        chunks: Vec<Box<Blocks>>,
        heard: BTreeSet<u32>,
        newest: u32,
    }

    impl Told {
        /// Checks what the replica keeps of the edits and what the aim reads against all it heard,
        /// and that a prediction reads nothing older than all it was told.
        fn check(&self, replica: &Replica, what: &str) {
            let entry = &replica.tables.entries[replica.entry_of(ORIGIN).expect("wanted")];
            let resident = entry.resident.expect("held");
            let held = resident.state.version;
            if replica.collision(along_x(0)) != super::Collision::Unready {
                let read = replica.heard_version(ORIGIN);
                assert!(read >= Some(self.newest), "{what}: read at {read:?}, told {}", self.newest);
            }
            let loose: Vec<u32> = replica
                .tables
                .loose_edits
                .loose(entry.loose)
                .map(|loose| loose.version)
                .filter(|&v| v > held)
                .collect();
            let runs = [Some(entry.queued), entry.inflight.map(|job| job.run)];
            let in_runs: BTreeSet<u32> = runs
                .into_iter()
                .flatten()
                .flat_map(|run| replica.tables.edits.iter(run).map(|queued| queued.version))
                .collect();
            let not_kept =
                self.heard.iter().copied().filter(|v| *v > held && !in_runs.contains(v) && !loose.contains(v)).max();
            assert!(
                loose.iter().all(|&kept| not_kept.is_none_or(|newest| kept > newest)),
                "{what}: kept loose {loose:?} with {not_kept:?} heard and not kept, held {held}"
            );
            for x in 0..4 {
                let at = along_x(x);
                let shown = replica.voxel(at);
                let mains = replica
                    .of_runs(entry, at)
                    .map(|queued| queued.voxel)
                    .or_else(|| replica.api.chunk_voxel(resident.slot, at.index()));
                if shown != mains {
                    let newest = self.heard.iter().rev().map(|&v| self.edits[v as usize - 1]);
                    let newest = newest.into_iter().find(|edit| usize::from(edit.index) == at.index());
                    assert_eq!(shown, newest.map(|edit| edit.voxel), "{what}: voxel {x}, held {held}");
                }
            }
        }
    }

    /// Whatever was told and failed before, a digest of the last version and an answer to what it
    /// has asked bring the chunk there.
    fn assert_heals(replica: &mut Replica, told: &mut Told, what: &str) {
        let blocks = &told.chunks[VERSIONS as usize];
        let state = chunk_at(VERSIONS, blocks);
        let idle = |replica: &Replica| {
            let entry = &replica.tables.entries[replica.entry_of(ORIGIN).expect("wanted")];
            entry.inflight.is_none() && entry.parcel.is_none()
        };
        // A whole chunk still on its way may fail, and the word after it is the one that counts.
        advance_until(replica, "what was under way", idle);
        replica.on_event(Event::Digest { pos: ORIGIN, state });
        told.newest = VERSIONS;
        advance_until(replica, "the jobs", idle);
        if replica.collision(along_x(0)) == super::Collision::Unready {
            let entry = &replica.tables.entries[replica.entry_of(ORIGIN).expect("wanted")];
            assert_eq!(entry.ask, super::Ask::Owed, "{what}: behind, and nobody asks");
            send_chunk(replica, state, blocks);
            advance_until(replica, "the last repair", |replica| held_at(replica, state));
        }
        assert_ne!(replica.collision(along_x(0)), super::Collision::Unready, "{what}: not healed");
        assert!(held_at(replica, state), "{what}: read, and not at the last version");
        told.check(replica, what);
    }

    /// Orders of hearing, pools running short, gaps, digests come late, and installs and jobs that
    /// fail or not.
    #[test]
    fn no_edit_is_kept_loose_that_is_older_than_one_heard_and_not_kept() {
        let (mut replica, _, pool, worker) = holding_origin();
        let (mut with_loose, mut closings) = (0, 0);
        for seed in 0..40 {
            let mut orders = Orders(seed);
            let mut blocks = generated_at_origin();
            // No server takes what the replica asks for.
            while replica.shared.try_next_command().is_some() {}
            replica.unwant(ORIGIN).expect("unwant fits");
            assert_eq!((free_nodes(&replica), free_loose(&replica)), (queue::POOLED_EDITS, queue::LOOSE_EDITS));
            replica.want(ORIGIN).expect("room");
            let state = chunk_at(0, &blocks);
            replica.on_event(Event::ChunkState { pos: ORIGIN, state, parcel: None });
            advance_until(&mut replica, "the chunk to be held", |replica| replica.chunk(ORIGIN).is_some());
            let mut told = Told { edits: Vec::new(), chunks: vec![blocks.clone()], heard: BTreeSet::new(), newest: 0 };
            for version in 1..=VERSIONS {
                told.edits.push(next_edit(&mut blocks, version, along_x(orders.below(4))));
                told.chunks.push(blocks.clone());
            }
            let (mut jobs, mut runs, mut loose) = (Vec::new(), Vec::new(), Vec::new());
            for step in 0..80 {
                let newest = told.heard.last().copied().unwrap_or(0);
                match orders.below(11) {
                    // A section heard near the newest: in turn, late, again or past a gap.
                    0..=4 => {
                        let first = (newest + orders.below(9)).saturating_sub(5).clamp(1, VERSIONS);
                        let last = (first + orders.below(3)).min(VERSIONS);
                        let mut section = told.edits[first as usize - 1..last as usize].to_vec();
                        if orders.below(12) == 0 {
                            section.last_mut().expect("an edit").hash ^= 1;
                        }
                        told.heard.extend(first..=last);
                        told.newest = told.newest.max(last);
                        hear_section(&mut replica, &section);
                    }
                    5 => {
                        give_back_loose(&mut replica, std::mem::take(&mut loose));
                        let left = orders.below(5) as usize;
                        loose = drain_loose(&mut replica, left);
                    }
                    6 => {
                        for node in runs.drain(..) {
                            replica.tables.edits.free.push(node);
                        }
                        if orders.below(3) == 0 {
                            runs = exhaust_edit_pool(&mut replica);
                        }
                    }
                    7 if jobs.is_empty() => jobs = hold_jobs(&mut replica),
                    7 => release_jobs(&mut replica, std::mem::take(&mut jobs)),
                    // A whole chunk, one in three of them not coming out as said.
                    8 => {
                        let held = replica.chunk(ORIGIN).expect("held").state.version;
                        let busy = |replica: &Replica| {
                            let entry = &replica.tables.entries[replica.entry_of(ORIGIN).expect("wanted")];
                            entry.inflight.is_some() || entry.parcel.is_some()
                        };
                        if newest > held && !busy(&replica) {
                            let version = held + 1 + orders.below(newest - held);
                            let blocks = &told.chunks[version as usize];
                            let mut state = chunk_at(version, blocks);
                            state.hash ^= u64::from(orders.below(3) == 0);
                            told.newest = told.newest.max(version);
                            send_chunk(&mut replica, state, blocks);
                        }
                    }
                    // A digest of any version up to a little past the newest told, late or not.
                    9 => {
                        let held = replica.chunk(ORIGIN).expect("held").state.version;
                        let any = orders.below((told.newest + 3).min(VERSIONS) + 1);
                        let version = if orders.below(2) == 0 { held } else { any };
                        told.newest = told.newest.max(version);
                        let state = chunk_at(version, &told.chunks[version as usize]);
                        replica.on_event(Event::Digest { pos: ORIGIN, state });
                    }
                    _ => {
                        if jobs.is_empty() {
                            advance_until(&mut replica, "the jobs", |replica| {
                                let entry = &replica.tables.entries[replica.entry_of(ORIGIN).expect("wanted")];
                                entry.inflight.is_none() && entry.parcel.is_none()
                            });
                        }
                    }
                }
                told.check(&replica, &format!("seed {seed} step {step}"));
                let entry = &replica.tables.entries[replica.entry_of(ORIGIN).expect("wanted")];
                let held = replica.chunk(ORIGIN).expect("held").state.version;
                with_loose += usize::from(replica.tables.loose_edits.loose(entry.loose).next().is_some());
                closings += usize::from(entry.loose.is_closed(held));
            }
            for node in runs {
                replica.tables.edits.free.push(node);
            }
            give_back_loose(&mut replica, loose);
            release_jobs(&mut replica, jobs);
            assert_heals(&mut replica, &mut told, &format!("seed {seed} at its end"));
        }
        assert!(with_loose > 100 && closings > 100, "both states are met: {with_loose}, {closings}");
        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// The run a second gap ends is let go, not forgotten: it is read, over an older edit of its voxel
    /// heard after it.
    #[test]
    fn a_run_let_go_at_a_gap_is_still_read() {
        let (at, beside) = (along_x(2), along_x(3));
        let (mut replica, mut blocks, pool, worker) = holding_one();
        let two = next_edit(&mut blocks, 2, at);
        let three = next_edit(&mut blocks, 3, at);
        next_edit(&mut blocks, 4, beside);
        let five = next_edit(&mut blocks, 5, beside);
        replica.hear_edit(three);
        replica.hear_edit(five);
        assert_eq!((replica.voxel(at), replica.voxel(beside)), (Some(three.voxel), Some(five.voxel)));
        replica.hear_edit(two);
        assert_eq!(replica.voxel(at), Some(three.voxel), "older than what the gap let go");
        assert_eq!((free_nodes(&replica), free_loose(&replica)), (queue::POOLED_EDITS - 1, queue::LOOSE_EDITS - 2));
        let state = chunk_at(5, &blocks);
        send_chunk(&mut replica, state, &blocks);
        advance_until(&mut replica, "the repair", |replica| held_at(replica, state));
        assert_eq!((free_nodes(&replica), free_loose(&replica)), (queue::POOLED_EDITS, queue::LOOSE_EDITS));
        pool.stop();
        worker.join().expect("the worker ends");
    }

    #[test]
    fn the_room_of_late_edits_is_given_back_when_the_repair_lands() {
        let (mut replica, mut blocks, pool, worker) = holding_one();
        let two = next_edit(&mut blocks, 2, along_x(2));
        let three = next_edit(&mut blocks, 3, along_x(3));
        let repaired = blocks.clone();
        replica.hear_edit(next_edit(&mut blocks, 4, along_x(4)));
        replica.hear_edit(two);
        replica.hear_edit(three);
        let held = hold_jobs(&mut replica);
        send_chunk(&mut replica, chunk_at(3, &repaired), &repaired);
        assert_eq!(replica.voxel(along_x(2)), Some(two.voxel), "read while the repair waits");
        release_jobs(&mut replica, held);
        let state = chunk_at(4, &blocks);
        advance_until(&mut replica, "the repair and the run", |replica| held_at(replica, state));
        assert_eq!((free_nodes(&replica), free_loose(&replica)), (queue::POOLED_EDITS, queue::LOOSE_EDITS));
        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// A repair that covers the run takes it out of the run at once and installs later: meanwhile what
    /// was heard is read, late or not, and no older edit over a newer.
    #[test]
    fn what_a_repair_covers_is_read_until_it_is_installed() {
        let (at, beside) = (along_x(2), along_x(3));
        let (mut replica, mut blocks, pool, worker) = holding_one();
        let two = next_edit(&mut blocks, 2, beside);
        let three = next_edit(&mut blocks, 3, at);
        replica.hear_edit(three);
        replica.hear_edit(two);
        let held = hold_jobs(&mut replica);
        let state = chunk_at(3, &blocks);
        send_chunk(&mut replica, state, &blocks);
        let shows = |replica: &Replica| (replica.voxel(at), replica.voxel(beside));
        assert_eq!(shows(&replica), (Some(three.voxel), Some(two.voxel)), "the repair waits");
        release_jobs(&mut replica, held);
        advance_until(&mut replica, "the repair", |replica| held_at(replica, state));
        assert_eq!(shows(&replica), (Some(three.voxel), Some(two.voxel)));
        assert_eq!(free_nodes(&replica), queue::POOLED_EDITS);
        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// Sends the whole chunk at `version` with a hash it does not come out as, and waits for its
    /// install to fail.
    fn fail_install(replica: &mut Replica, version: u32, blocks: &Blocks) {
        let state = chunk_at(version, blocks);
        send_chunk(replica, ChunkState { hash: state.hash ^ 1, ..state }, blocks);
        advance_until(replica, "the install to fail", |replica| {
            let entry = &replica.tables.entries[replica.entry_of(ORIGIN).expect("wanted")];
            entry.needs_full && entry.parcel.is_none() && entry.inflight.is_none()
        });
    }

    /// An older edit of a voxel heard after a repair failed to install: what the repair covered is
    /// still read over it.
    #[test]
    fn an_edit_older_than_what_a_failed_repair_covered_is_not_read_over_it() {
        let at = along_x(2);
        let (mut replica, mut blocks, pool, worker) = holding_one();
        let two = next_edit(&mut blocks, 2, at);
        let three = next_edit(&mut blocks, 3, at);
        replica.hear_edit(three);
        fail_install(&mut replica, 3, &blocks);
        replica.hear_edit(two);
        assert_eq!(replica.voxel(at), Some(three.voxel));
        let state = chunk_at(3, &blocks);
        send_chunk(&mut replica, state, &blocks);
        advance_until(&mut replica, "the repair", |replica| held_at(replica, state));
        assert_eq!((replica.voxel(at), free_nodes(&replica)), (Some(three.voxel), queue::POOLED_EDITS));
        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// A digest of the version held, come late after a failed repair, leaves the chunk behind with a
    /// loose edit kept: the aim reads it, and a prediction stands on nothing there until the repair.
    #[test]
    fn a_prediction_never_reads_a_loose_edit() {
        use super::Collision::{Unready, Voxel as Block};
        let at = along_x(2);
        let (mut replica, mut blocks, pool, worker) = holding_one();
        let held = chunk_at(1, &blocks);
        next_edit(&mut blocks, 2, along_x(3));
        let three = next_edit(&mut blocks, 3, at);
        next_edit(&mut blocks, 4, along_x(4));
        replica.on_event(Event::Digest { pos: ORIGIN, state: chunk_at(4, &blocks) });
        replica.hear_edit(three);
        fail_install(&mut replica, 4, &blocks);
        replica.on_event(Event::Digest { pos: ORIGIN, state: held });
        assert_eq!((replica.collision(at), replica.voxel(at)), (Unready, Some(three.voxel)));
        let state = chunk_at(4, &blocks);
        send_chunk(&mut replica, state, &blocks);
        advance_until(&mut replica, "the repair", |replica| held_at(replica, state));
        assert_eq!((replica.collision(at), free_loose(&replica)), (Block(three.voxel), queue::LOOSE_EDITS));
        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// What the server says of a chunk after a whole one of it did not build.
    #[derive(Clone, Copy, Debug)]
    enum Then {
        Digest(u32),
        Edit,
    }

    /// A chunk held at 1 and told to be at 4, whose install of 4 fails, stays behind whatever is then
    /// heard of it, asked for once per word and healed by the answer.
    #[test]
    fn a_word_after_a_failed_install_asks_again_and_never_makes_an_older_chunk_current() {
        use super::Collision::{Unready, Voxel as Block};
        let cases: [(&[u32], Then); 4] =
            [(&[4], Then::Digest(1)), (&[1, 4], Then::Digest(4)), (&[4], Then::Digest(5)), (&[4], Then::Edit)];
        let at = along_x(2);
        for (before, then) in cases {
            let what = format!("{before:?} then {then:?}");
            let (mut replica, mut blocks, pool, worker) = holding_one();
            let mut chunks = vec![blocks.clone(); 2];
            let mut edits = Vec::new();
            for version in 2..=5 {
                edits.push(next_edit(&mut blocks, version, along_x(version)));
                chunks.push(blocks.clone());
            }
            let digest = |replica: &mut Replica, version: u32| {
                let state = chunk_at(version, &chunks[version as usize]);
                replica.on_event(Event::Digest { pos: ORIGIN, state });
            };
            for &version in before {
                digest(&mut replica, version);
            }
            fail_install(&mut replica, 4, &chunks[4]);
            assert_eq!((replica.collision(at), replica.stats().refetches), (Unready, 1), "{what}: not asked at once");
            let newest = match then {
                Then::Digest(version) => {
                    digest(&mut replica, version);
                    version.max(4)
                }
                Then::Edit => {
                    replica.hear_edit(edits[3]);
                    5
                }
            };
            assert_eq!((replica.collision(at), replica.stats().refetches), (Unready, 2), "{what}: behind, and asked");
            let state = chunk_at(newest, &chunks[newest as usize]);
            send_chunk(&mut replica, state, &chunks[newest as usize]);
            advance_until(&mut replica, "the repair", |replica| held_at(replica, state));
            let healed = chunks[newest as usize][at.index()];
            assert_eq!((replica.collision(at), replica.stats().refetches), (Block(healed), 2), "{what}");
            pool.stop();
            worker.join().expect("the worker ends");
        }
    }

    /// A chunk a digest has shown to be another, by a hash that folds as its own does, is not made
    /// current by a repair of that hash that fails to install, only by the server's word of what is
    /// held.
    #[test]
    fn a_chunk_known_to_differ_stays_so_through_a_failed_repair_of_a_like_fold() {
        use super::Collision::{Unready, Voxel as Block};
        let at = along_x(2);
        for answered in [false, true] {
            let (mut replica, blocks, pool, worker) = holding_one();
            let held = chunk_at(1, &blocks);
            let other = ChunkState { hash: alike_folded(held.hash), ..held };
            replica.on_event(Event::Digest { pos: ORIGIN, state: other });
            send_chunk(&mut replica, other, &blocks);
            assert_eq!(replica.collision(at), Unready, "while the repair installs");
            advance_until(&mut replica, "the install to fail", |replica| {
                let entry = &replica.tables.entries[replica.entry_of(ORIGIN).expect("wanted")];
                entry.ask == super::Ask::AwaitsWord
            });
            assert_eq!((replica.collision(at), replica.stats().refetches), (Unready, 1), "after it failed");
            replica.on_event(Event::Digest { pos: ORIGIN, state: other });
            assert_eq!((replica.collision(at), replica.stats().refetches), (Unready, 2), "told again, and asked");
            if answered {
                send_chunk(&mut replica, held, &blocks);
                advance_until(&mut replica, "the repair", |replica| {
                    replica.tables.entries[replica.entry_of(ORIGIN).expect("wanted")].inflight.is_none()
                });
            } else {
                replica.on_event(Event::Digest { pos: ORIGIN, state: held });
            }
            assert_eq!(replica.collision(at), Block(blocks[at.index()]), "answered: {answered}");
            pool.stop();
            worker.join().expect("the worker ends");
        }
    }

    /// An answer still owed when an install fails is what is waited for: no word asks again before
    /// it, and where it leaves the chunk behind, the chunk is asked for at once.
    #[test]
    fn an_answer_owed_at_a_failed_install_is_waited_for() {
        use super::Collision::Unready;
        let (mut replica, mut blocks, pool, worker) = holding_one();
        next_edit(&mut blocks, 2, along_x(2));
        let two = blocks.clone();
        next_edit(&mut blocks, 3, along_x(3));
        let state = chunk_at(2, &two);
        send_chunk(&mut replica, ChunkState { hash: state.hash ^ 1, ..state }, &two);
        replica.on_event(Event::Digest { pos: ORIGIN, state: chunk_at(3, &blocks) });
        advance_until(&mut replica, "the install to fail", |replica| {
            let entry = &replica.tables.entries[replica.entry_of(ORIGIN).expect("wanted")];
            entry.needs_full && entry.inflight.is_none()
        });
        replica.on_event(Event::Digest { pos: ORIGIN, state: chunk_at(3, &blocks) });
        assert_eq!(replica.stats().refetches, 1, "the answer to the first digest's ask is owed");
        send_chunk(&mut replica, state, &two);
        assert_eq!(replica.stats().refetches, 2);
        advance_until(&mut replica, "the older repair", |replica| held_at(replica, state));
        assert_eq!(replica.collision(along_x(2)), Unready);
        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// An edit kept loose that a section then brings into the run stands once.
    #[test]
    fn a_loose_edit_that_joins_the_run_leaves_the_loose_ones() {
        let (at, beside) = (along_x(2), along_x(3));
        let (mut replica, mut blocks, pool, worker) = holding_one();
        let two = next_edit(&mut blocks, 2, at);
        let three = next_edit(&mut blocks, 3, beside);
        let held = hold_jobs(&mut replica);
        replica.on_event(Event::Digest { pos: ORIGIN, state: chunk_at(3, &blocks) });
        replica.hear_edit(two);
        assert_eq!(free_loose(&replica), queue::LOOSE_EDITS - 1);
        hear_section(&mut replica, &[two, three]);
        assert_eq!((free_nodes(&replica), free_loose(&replica)), (queue::POOLED_EDITS - 2, queue::LOOSE_EDITS));
        release_jobs(&mut replica, held);
        let state = chunk_at(3, &blocks);
        advance_until(&mut replica, "the run", |replica| held_at(replica, state));
        pool.stop();
        worker.join().expect("the worker ends");
    }

    #[test]
    fn a_chunk_let_go_gives_back_the_room_of_its_late_edits() {
        let (mut replica, mut blocks, pool, worker) = holding_one();
        let two = next_edit(&mut blocks, 2, along_x(2));
        replica.hear_edit(next_edit(&mut blocks, 3, along_x(3)));
        replica.hear_edit(two);
        replica.unwant(ORIGIN).expect("unwant fits");
        assert_eq!((free_nodes(&replica), free_loose(&replica)), (queue::POOLED_EDITS, queue::LOOSE_EDITS));
        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// A run whose build comes out wrong is let go: it is still read, and an edit of it sent again is
    /// not read over what the later ones of the run made of the voxel.
    #[test]
    fn a_run_that_failed_to_build_is_still_read() {
        let at = along_x(2);
        let (mut replica, mut blocks, pool, worker) = holding_one();
        let two = next_edit(&mut blocks, 2, at);
        let three = next_edit(&mut blocks, 3, at);
        let held = hold_jobs(&mut replica);
        replica.hear_edit(two);
        replica.hear_edit(EditEvent { hash: three.hash ^ 1, ..three });
        release_jobs(&mut replica, held);
        advance_until(&mut replica, "the run to fail", |replica| replica.stats().refetches == 1);
        replica.hear_edit(two);
        assert_eq!(replica.voxel(at), Some(three.voxel));
        assert_eq!((free_nodes(&replica), free_loose(&replica)), (queue::POOLED_EDITS, queue::LOOSE_EDITS - 2));
        let state = chunk_at(3, &blocks);
        send_chunk(&mut replica, state, &blocks);
        advance_until(&mut replica, "the repair", |replica| held_at(replica, state));
        assert_eq!((replica.voxel(at), free_loose(&replica)), (Some(three.voxel), queue::LOOSE_EDITS));
        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// A section with a block past the palette is not kept, so an older edit heard after it is not
    /// read either.
    #[test]
    fn an_edit_older_than_one_of_a_block_past_the_palette_is_not_read() {
        let at = along_x(2);
        let (mut replica, mut blocks, pool, worker) = holding_one();
        let was = replica.voxel(at);
        let two = next_edit(&mut blocks, 2, at);
        let past = MorkBlockId::try_from(replica.api.table().kinds).expect("the palette is small");
        replica.hear_edit(EditEvent { version: 3, voxel: Voxel::bare(past).expect("it fits"), ..two });
        replica.hear_edit(two);
        assert_eq!(replica.voxel(at), was);
        assert_eq!((free_nodes(&replica), free_loose(&replica)), (queue::POOLED_EDITS, queue::LOOSE_EDITS));
        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// A section the pool has not room for is dropped whole, each edit of it left out counted.
    #[test]
    fn a_section_the_edit_pool_has_no_room_for_is_dropped_whole() {
        let (mut replica, mut blocks, pool, worker) = holding_origin();
        let held = hold_jobs(&mut replica);
        hear_section(&mut replica, &next_edits(&mut blocks, 0, 2));
        let mut drained = exhaust_edit_pool(&mut replica);
        replica.tables.edits.free.push(drained.pop().expect("a node"));
        hear_section(&mut replica, &next_edits(&mut blocks, 2, 3));
        let entry = replica.tables.entries[replica.entry_of(ORIGIN).expect("wanted")];
        assert_eq!(entry.queued.len(), 0, "neither a part of it nor what it would have followed is kept");
        assert_eq!((replica.stats().edit_pool_full, replica.stats().refetches), (2, 1));
        release_jobs(&mut replica, held);

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// The changes of a column's section are applied together and checked once; where they do not
    /// come out as said, the heights are as they were and the column is asked for.
    #[test]
    fn a_column_section_is_applied_together_and_checked_once() {
        let mut heights = roofed(40);
        heights[5] = 60;
        heights[6] = 30;
        let section = |replica: &mut Replica, first: u32, said: &Heights| {
            let changes = [5, 6].map(|index| edit(first + u32::from(index - 5), said, index));
            let mut encoder = crate::protocol::EditsEncoder::new();
            assert!(encoder.column_run(&changes));
            replica.hear_datagram(&mut encoder);
        };

        let mut replica = wanting();
        answer(&mut replica, 1, &roofed(40));
        section(&mut replica, 2, &heights);
        assert_eq!(replica.column_state(HOME), Some(state_of(3, &heights)));
        assert_eq!((replica.stats().column_edits_applied, replica.stats().column_refetches), (2, 0));

        // Over what is held: the first change is skipped, the second applied.
        let mut replica = wanting();
        let mut held = roofed(40);
        held[5] = 60;
        answer(&mut replica, 2, &held);
        section(&mut replica, 2, &heights);
        assert_eq!(replica.column_state(HOME), Some(state_of(3, &heights)));
        assert_eq!((replica.stats().column_edits_applied, replica.stats().column_refetches), (1, 0));

        // Heights other than the server's: put back.
        let mut replica = wanting();
        let mut other = roofed(40);
        other[7] = 10;
        answer(&mut replica, 1, &other);
        section(&mut replica, 2, &heights);
        assert_eq!(replica.column_state(HOME), Some(state_of(1, &other)));
        let index = replica.column_index(HOME).expect("wanted");
        assert_eq!(replica.tables.heights[index], other);
        assert_eq!((replica.stats().column_edits_applied, replica.stats().column_refetches), (0, 1));
    }

    /// Must fail without unified column version+hash and `PlantSection` handling (`DESIGN-obstacles.md`
    /// §4, commit 4a): `ColumnAnswer` carries `[mask]` and `[mask, heights]`, interleaved
    /// `ColumnSection` + `PlantSection` stay in step with zero refetches, a gap/mismatch triggers
    /// refetch, and dirty plant columns drain cleanly.
    #[test]
    fn plant_column_answers_and_interleaved_sections_stay_in_step() {
        use crate::protocol::{EditsEncoder, PlantSection, fold_check};
        use crate::world::sky::{SEEDED, column_hash, encode_column_payload};

        let send_answer = |replica: &mut Replica, version: u32, heights: Option<&Heights>, mask: u8| {
            let mut bytes = Vec::new();
            encode_column_payload(heights, mask, &mut bytes);
            let h = heights.copied().unwrap_or([SEEDED; AREA]);
            let state = ColumnState { version, hash: column_hash(&h, mask) };
            let parcel = (!bytes.is_empty()).then(|| replica.shared.inbox.put(&bytes).expect("free buffer"));
            replica.on_event(Event::ColumnState { column: HOME, state, parcel });
        };

        // 1. Plants-only ColumnAnswer (`[mask]`) sets plant mask and marks column dirty.
        let mut replica = wanting();
        assert!(replica.column_is_followed(HOME));
        assert_eq!(replica.column_plant_mask(HOME), None, "unanswered followed column is cold");
        send_answer(&mut replica, 1, None, 0b0001);
        assert_eq!(replica.column_plant_mask(HOME), Some(0b0001));
        let mut dirty = [ColumnPos::new(0, 0); 8];
        let (n, overflow) = replica.drain_dirty_plant_columns(&mut dirty);
        assert_eq!((n, overflow, dirty[0]), (1, false, HOME));

        // 2. Interleaved sky + plant edits in one datagram (`ColumnSection` v=2 then `PlantSection` v=3).
        let mut h2 = [SEEDED; AREA];
        h2[5] = 40;
        let hash2 = column_hash(&h2, 0b0001);
        let hash3 = column_hash(&h2, 0b0101);
        let mut enc = EditsEncoder::new();
        assert!(enc.column_run(&[ColumnEdit { column: HOME, version: 2, index: 5, top: 40, hash: hash2 }]));
        assert!(enc.plant(PlantSection { column: HOME, count: 1, last: 3, check: fold_check(hash3), mask: 0b0101 }));
        replica.hear_datagram(&mut enc);
        assert_eq!(replica.column_state(HOME), Some(ColumnState { version: 3, hash: hash3 }));
        assert_eq!(replica.column_plant_mask(HOME), Some(0b0101));
        assert_eq!(replica.stats().column_refetches, 0);
        let (n, overflow) = replica.drain_dirty_plant_columns(&mut dirty);
        assert_eq!((n, overflow, dirty[0]), (1, false, HOME));

        // 3. Reverse order across two datagrams (`PlantSection` v=4, then `ColumnSection` v=5).
        let hash4 = column_hash(&h2, 0b1101);
        let mut enc_p = EditsEncoder::new();
        assert!(enc_p.plant(PlantSection { column: HOME, count: 1, last: 4, check: fold_check(hash4), mask: 0b1101 }));
        replica.hear_datagram(&mut enc_p);
        let mut h5 = h2;
        h5[6] = 25;
        let hash5 = column_hash(&h5, 0b1101);
        let mut enc_c = EditsEncoder::new();
        assert!(enc_c.column_run(&[ColumnEdit { column: HOME, version: 5, index: 6, top: 25, hash: hash5 }]));
        replica.hear_datagram(&mut enc_c);
        assert_eq!(replica.column_state(HOME), Some(ColumnState { version: 5, hash: hash5 }));
        assert_eq!(replica.column_plant_mask(HOME), Some(0b1101));
        assert_eq!(replica.stats().column_refetches, 0);

        // 4. Gap in PlantSection triggers WantColumn refetch and combined `[mask, heights]` repairs it.
        let hash7 = column_hash(&h5, 0b1111);
        let mut enc_gap = EditsEncoder::new();
        assert!(enc_gap.plant(PlantSection {
            column: HOME,
            count: 1,
            last: 7,
            check: fold_check(hash7),
            mask: 0b1111,
        }));
        replica.hear_datagram(&mut enc_gap);
        assert_eq!(replica.stats().column_refetches, 1, "version gap triggers refetch");
        assert_eq!(replica.column_plant_mask(HOME), Some(0b1101), "gap did not partially apply");
        send_answer(&mut replica, 7, Some(&h5), 0b1111);
        assert_eq!(replica.column_state(HOME), Some(ColumnState { version: 7, hash: hash7 }));
        assert_eq!(replica.column_plant_mask(HOME), Some(0b1111));
    }

    /// The last felling in a column has no section after it that would show the gap: once every copy of it is lost, only
    /// the digest of the column tells the client that a tree it draws is gone.
    #[test]
    fn a_felling_whose_every_copy_was_lost_is_repaired_by_the_columns_digest() {
        let answer_with = |replica: &mut Replica, version: u32, mask: u8| {
            let mut bytes = Vec::new();
            crate::world::sky::encode_column_payload(None, mask, &mut bytes);
            let state = ColumnState { version, hash: column_hash(&[SEEDED; AREA], mask) };
            let parcel = Some(replica.shared.inbox.put(&bytes).expect("free buffer"));
            replica.on_event(Event::ColumnState { column: HOME, state, parcel });
            state
        };
        let mut replica = wanting();
        let held = answer_with(&mut replica, 1, 0b0001);
        replica.on_event(Event::ColumnDigest { column: HOME, state: held });
        assert_eq!(replica.stats().column_refetches, 0, "a digest of what is held asks for nothing");

        let felled = ColumnState { version: 2, hash: column_hash(&[SEEDED; AREA], 0b0011) };
        replica.on_event(Event::ColumnDigest { column: HOME, state: felled });
        assert_eq!(replica.stats().column_refetches, 1);
        assert_eq!(replica.column_plant_mask(HOME), Some(0b0001), "what is held stands until the answer");
        let mut dirty = [ColumnPos::new(0, 0); 8];
        replica.drain_dirty_plant_columns(&mut dirty);

        assert_eq!(answer_with(&mut replica, 2, 0b0011), felled);
        assert_eq!((replica.column_state(HOME), replica.column_plant_mask(HOME)), (Some(felled), Some(0b0011)));
        let (count, overflow) = replica.drain_dirty_plant_columns(&mut dirty);
        assert_eq!((count, overflow, dirty[0]), (1, false, HOME), "the tree is drawn anew, as gone");
    }

    /// Edits that pile up while a chunk has no slot to be built in are built by one job, as many as
    /// it takes, and the rest by the next.
    #[test]
    fn a_run_of_edits_is_built_by_one_job() {
        let (mut replica, mut blocks, pool, worker) = holding_origin();
        let entry = |replica: &Replica| replica.tables.entries[replica.entry_of(ORIGIN).expect("wanted")];
        let held = hold_jobs(&mut replica);
        let edits = u32::try_from(MAX_RUN_EDITS).expect("small") + 8;
        for version in 1..=edits {
            replica.hear_edit(next_edit(&mut blocks, version, along_x(version)));
        }
        assert_eq!((entry(&replica).queued.len(), replica.heard_version(ORIGIN)), (edits as usize, Some(edits)));
        release_jobs(&mut replica, held);
        let run = entry(&replica).inflight.expect("a job").run;
        assert_eq!((run.len(), entry(&replica).queued.len()), (MAX_RUN_EDITS, 8), "one job takes a run");
        // With the run in its job, what the chunk was told is still all read.
        let last = along_x(edits);
        assert_eq!(replica.heard_version(ORIGIN), Some(edits));
        assert_eq!(replica.collision(last), Collision::Voxel(blocks[last.index()]));
        assert_eq!(replica.voxel(along_x(1)), Some(blocks[along_x(1).index()]), "of the run in the job");

        let state = chunk_at(edits, &blocks);
        advance_until(&mut replica, "the edits to be held", |replica| held_at(replica, state));
        assert_eq!((replica.stats().edits_applied, replica.stats().refetches), (u64::from(edits), 0));
        assert_eq!(replica.edits_shown.summary().count, u64::from(edits), "each is timed");
        assert_eq!(replica.tables.edits.free.len(), queue::POOLED_EDITS, "every node is given back");

        pool.stop();
        worker.join().expect("the worker ends");
    }

    #[test]
    fn a_run_waits_for_an_edit_record_as_for_a_slot() {
        let (mut replica, mut blocks, pool, worker) = holding_origin();
        let drained: Vec<u32> = std::iter::from_fn(|| replica.tables.free_records.pop()).collect();
        assert_eq!(drained.len(), EDIT_RECORDS as usize);
        replica.hear_edit(next_edit(&mut blocks, 1, along_x(1)));
        replica.advance();
        let entry = replica.tables.entries[replica.entry_of(ORIGIN).expect("wanted")];
        assert!(entry.inflight.is_none() && entry.queued.len() == 1, "it waits");
        for record in drained {
            replica.tables.free_records.push(record);
        }
        let state = chunk_at(1, &blocks);
        advance_until(&mut replica, "the edit to be held", |replica| held_at(replica, state));
        assert_eq!((replica.stats().refetches, replica.tables.free_records.len()), (0, EDIT_RECORDS as usize));

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// The edits heard after a lost one, while the whole chunk asked for is on its way, are built on
    /// it: it is not asked for again.
    #[test]
    fn edits_heard_while_a_chunk_is_fetched_are_built_on_it() {
        let (mut replica, mut blocks, pool, worker) = holding_origin();
        next_edit(&mut blocks, 1, along_x(1));
        replica.hear_edit(next_edit(&mut blocks, 2, along_x(2)));
        assert_eq!(replica.stats().refetches, 1, "the first edit was lost");
        let sent = blocks.clone();
        for version in 3..=4 {
            replica.hear_edit(next_edit(&mut blocks, version, along_x(version)));
        }
        send_chunk(&mut replica, chunk_at(2, &sent), &sent);
        let state = chunk_at(4, &blocks);
        advance_until(&mut replica, "the chunk and the edits after it", |replica| held_at(replica, state));
        assert_eq!((replica.stats().refetches, replica.stats().edits_applied), (1, 2));
        assert_eq!(replica.collision(along_x(4)), Collision::Voxel(blocks[along_x(4).index()]));

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// A second loss among the edits kept: those before it are dropped, and a chunk that does not
    /// reach past it is asked for once more, which the newest edits then follow.
    #[test]
    fn a_gap_among_the_edits_kept_asks_for_the_chunk_once_more() {
        let (mut replica, mut blocks, pool, worker) = holding_origin();
        next_edit(&mut blocks, 1, along_x(1));
        replica.hear_edit(next_edit(&mut blocks, 2, along_x(2)));
        replica.hear_edit(next_edit(&mut blocks, 3, along_x(3)));
        let third = blocks.clone();
        next_edit(&mut blocks, 4, along_x(4));
        let fourth = blocks.clone();
        replica.hear_edit(next_edit(&mut blocks, 5, along_x(5)));
        replica.hear_edit(next_edit(&mut blocks, 6, along_x(6)));
        assert_eq!(replica.stats().refetches, 1, "one is on its way already");

        send_chunk(&mut replica, chunk_at(3, &third), &third);
        assert_eq!(replica.stats().refetches, 2, "the fourth edit is in neither the chunk nor the queue");
        send_chunk(&mut replica, chunk_at(4, &fourth), &fourth);
        let state = chunk_at(6, &blocks);
        advance_until(&mut replica, "the second chunk and the edits after it", |replica| held_at(replica, state));
        assert_eq!(replica.stats().refetches, 2);

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// A full edit pool drops the chunk's queue, which marks its collision `Unready`, is counted, and
    /// asks for the whole chunk at once, as any gap does.
    #[test]
    fn a_full_edit_pool_counts_the_edit_and_refetches_the_chunk_at_once() {
        use super::Collision::{Unready, Voxel as Block};
        let (mut replica, mut blocks, pool, worker) = holding_origin();
        let hash = |blocks: &Blocks| crate::world::codec::chunk_hash(blocks.iter().copied());
        let entry = |replica: &Replica| replica.tables.entries[replica.entry_of(ORIGIN).expect("wanted")];

        let drained = exhaust_edit_pool(&mut replica);
        let overflow_version = 1;
        let overflow_at = along_x(1);
        replica.hear_edit(next_edit(&mut blocks, overflow_version, overflow_at));
        let overflow_block = blocks[overflow_at.index()];
        assert_eq!(replica.collision(overflow_at), Unready, "the chunk is left behind the server's word");
        assert_eq!((replica.stats().edit_pool_full, replica.stats().refetches), (1, 1));
        assert_eq!(entry(&replica).ask, super::Ask::Owed, "full chunk want is in flight at once");
        for node in drained {
            replica.tables.edits.free.push(node);
        }

        // Installing the whole-chunk repair restores collision readiness without re-asking.
        let mut bytes = Vec::new();
        crate::world::codec::encode(&blocks, &mut bytes);
        let repaired = ChunkState { version: overflow_version, hash: hash(&blocks) };
        let parcel = replica.shared.inbox.put(&bytes).expect("a free buffer");
        replica.on_event(Event::ChunkState { pos: ORIGIN, state: repaired, parcel: Some(parcel) });
        assert_eq!(replica.stats().refetches, 1, "receiving the repair parcel asks no second refetch");
        advance_until(&mut replica, "the repair to install", |replica| held_at(replica, repaired));
        assert_eq!(replica.collision(overflow_at), Block(overflow_block));
        assert_eq!(replica.heard_version(ORIGIN), Some(overflow_version));

        // A hash mismatch at the same version (`needs_full`) also asks once and does not re-ask when
        // its repair parcel arrives while `needs_full` is still set. A contiguous edit arriving while
        // the repair installs stays queued, triggers no second refetch, and applies once the verified
        // whole chunk clears `needs_full`.
        let mutated_at = VoxelPos::new(0, 0, 0);
        let mutated_block = other(blocks[mutated_at.index()]);
        blocks[mutated_at.index()] = mutated_block;
        let mismatch = ChunkState { version: overflow_version, hash: hash(&blocks) };
        replica.on_event(Event::Digest { pos: ORIGIN, state: mismatch });
        assert_eq!(replica.collision(mutated_at), Unready);
        assert_eq!(replica.stats().refetches, 2);
        bytes.clear();
        crate::world::codec::encode(&blocks, &mut bytes);
        let parcel = replica.shared.inbox.put(&bytes).expect("a free buffer");
        replica.on_event(Event::ChunkState { pos: ORIGIN, state: mismatch, parcel: Some(parcel) });
        assert!(entry(&replica).inflight.is_some(), "the hash repair install is in flight");
        assert_eq!(replica.stats().refetches, 2, "repair arrival for needs_full asks no duplicate refetch");
        let after_install_version = overflow_version + 1;
        let after_install_at = VoxelPos::new(0, 1, 0);
        let after_install_block = other(blocks[after_install_at.index()]);
        blocks[after_install_at.index()] = after_install_block;
        let after_install = ChunkState { version: after_install_version, hash: hash(&blocks) };
        replica.hear_edit(EditEvent {
            pos: ORIGIN,
            version: after_install_version,
            index: u16::try_from(after_install_at.index()).expect("a voxel index"),
            voxel: after_install_block,
            hash: after_install.hash,
        });
        assert_eq!(replica.stats().refetches, 2, "contiguous edit during needs_full install asks no second refetch");
        assert_eq!(entry(&replica).queued.len(), 1, "contiguous edit during needs_full install stays queued");
        replica.on_event(Event::Digest { pos: ORIGIN, state: mismatch });
        assert_eq!(replica.stats().refetches, 2, "stale mismatch digest during repair asks no refetch");
        advance_until(&mut replica, "the hash repair and queued edit to install", |replica| {
            replica.chunk(ORIGIN).is_some_and(|chunk| chunk.state == after_install)
        });
        assert!(!entry(&replica).needs_full, "verified whole-chunk install clears needs_full");
        assert_eq!(replica.stats().refetches, 2, "stale mismatch digest left server state at the queued edit");
        assert_eq!(replica.stats().edits_applied, 1, "queued edit behind repair install applied");
        assert_eq!(replica.collision(mutated_at), Block(mutated_block));
        assert_eq!(replica.collision(after_install_at), Block(after_install_block));

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// A contiguous edit arriving while a `needs_full` repair parcel is still held waiting for a
    /// free slot stays queued, triggers no second refetch, and applies once the repair installs.
    #[test]
    fn a_contiguous_edit_behind_a_held_needs_full_repair_parcel_waits_and_applies() {
        use super::Collision::{Unready, Voxel as Block};
        clock::start();
        let (mut replica, pool) = replica_and_pool(&SPEC);
        let worker = crate::workers::spawn(0, pool, &replica.shared.inbox);
        let mut blocks = generated_at_origin();
        let hash = |blocks: &Blocks| crate::world::codec::chunk_hash(blocks.iter().copied());
        let entry = |replica: &Replica| replica.tables.entries[replica.entry_of(ORIGIN).expect("wanted")];

        replica.want(ORIGIN).expect("room");
        replica.on_event(Event::ChunkState {
            pos: ORIGIN,
            state: ChunkState { version: 0, hash: hash(&blocks) },
            parcel: None,
        });
        advance_until(&mut replica, "the chunk to be held", |replica| replica.chunk(ORIGIN).is_some());

        let mutated_at = VoxelPos::new(0, 2, 0);
        let mutated_block = other(blocks[mutated_at.index()]);
        blocks[mutated_at.index()] = mutated_block;
        let mismatch = ChunkState { version: 0, hash: hash(&blocks) };
        replica.on_event(Event::Digest { pos: ORIGIN, state: mismatch });
        assert_eq!(replica.collision(mutated_at), Unready);
        assert_eq!(replica.stats().refetches, 1);

        // `start_queued_edit` refuses to build on a `needs_full` resident even if called directly.
        let index = replica.entry_of(ORIGIN).expect("wanted");
        let queued = Queued { version: 1, index: 0, voxel: bare(1), check: Some(0), arrived_ns: 0 };
        let tables = &mut replica.tables;
        assert!(tables.edits.push(&mut tables.entries[index].queued, queued));
        assert!(!replica.start_queued_edit(index), "start_queued_edit refuses a needs_full resident");
        assert_eq!(entry(&replica).queued.len(), 1, "a queued edit waits for the repair");
        let tables = &mut replica.tables;
        tables.edits.clear(&mut tables.entries[index].queued);

        let mut drained = Vec::new();
        while let Some(slot) = replica.tables.free_slots.pop() {
            drained.push(slot);
        }
        let mut bytes = Vec::new();
        crate::world::codec::encode(&blocks, &mut bytes);
        let parcel = replica.shared.inbox.put(&bytes).expect("a free buffer");
        replica.on_event(Event::ChunkState { pos: ORIGIN, state: mismatch, parcel: Some(parcel) });
        assert!(entry(&replica).parcel.is_some(), "repair parcel is held while no slot is free");
        assert_eq!(replica.stats().refetches, 1, "holding repair parcel asks no second refetch");

        let next_at = VoxelPos::new(0, 3, 0);
        let next_block = other(blocks[next_at.index()]);
        blocks[next_at.index()] = next_block;
        let after_held = ChunkState { version: 1, hash: hash(&blocks) };
        replica.hear_edit(EditEvent {
            pos: ORIGIN,
            version: 1,
            index: u16::try_from(next_at.index()).expect("a voxel index"),
            voxel: next_block,
            hash: after_held.hash,
        });
        assert_eq!(replica.stats().refetches, 1, "contiguous edit during held repair asks no second refetch");
        assert_eq!(entry(&replica).queued.len(), 1, "contiguous edit stays queued behind held repair parcel");
        replica.on_event(Event::Digest { pos: ORIGIN, state: mismatch });
        assert_eq!(replica.stats().refetches, 1, "stale mismatch digest during held repair asks no refetch");

        for slot in drained {
            replica.tables.free_slots.push(slot);
        }
        advance_until(&mut replica, "the held repair and queued edit to install", |replica| {
            replica.chunk(ORIGIN).is_some_and(|chunk| chunk.state == after_held)
        });
        assert!(!entry(&replica).needs_full, "verified held repair clears needs_full");
        assert_eq!(replica.stats().refetches, 1, "stale mismatch digest left server state at the queued edit");
        assert_eq!(replica.stats().edits_applied, 1, "queued edit behind held repair applied");
        assert_eq!(replica.collision(mutated_at), Block(mutated_block));
        assert_eq!(replica.collision(next_at), Block(next_block));

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// Storing a newer whole-chunk parcel in `on_chunk_state` drops superseded queued edits so
    /// `Entry::head` reflects the parcel's version and a following contiguous edit queues without
    /// triggering an unnecessary refetch.
    #[test]
    fn a_newer_chunk_parcel_drops_superseded_queued_edits_and_accepts_following_edits() {
        use super::Collision::Voxel as Block;
        clock::start();
        let (mut replica, pool) = replica_and_pool(&SPEC);
        let worker = crate::workers::spawn(0, pool, &replica.shared.inbox);
        let mut blocks = generated_at_origin();
        let hash = |blocks: &Blocks| crate::world::codec::chunk_hash(blocks.iter().copied());
        let entry = |replica: &Replica| replica.tables.entries[replica.entry_of(ORIGIN).expect("wanted")];

        replica.want(ORIGIN).expect("room");
        replica.on_event(Event::ChunkState {
            pos: ORIGIN,
            state: ChunkState { version: 0, hash: hash(&blocks) },
            parcel: None,
        });
        advance_until(&mut replica, "the chunk to be held", |replica| replica.chunk(ORIGIN).is_some());

        // Edit 1 starts in flight; edit 2 sits in `queued` behind it until `advance` runs.
        for step in 1..=2_u32 {
            let at = VoxelPos::new(i32::try_from(step).expect("small"), 0, 0);
            let next = other(blocks[at.index()]);
            blocks[at.index()] = next;
            replica.hear_edit(EditEvent {
                pos: ORIGIN,
                version: step,
                index: u16::try_from(at.index()).expect("a voxel index"),
                voxel: next,
                hash: hash(&blocks),
            });
        }
        assert!(entry(&replica).inflight.is_some(), "edit 1 is in flight");
        assert_eq!(entry(&replica).queued.len(), 1, "edit 2 is queued behind edit 1");

        // A whole-chunk parcel at version 3 arrives while edit 1 is still in flight: it supersedes
        // queued edit 2 and advances `head()` to 3 without refetching.
        let at_v3 = VoxelPos::new(3, 0, 0);
        let block_v3 = other(blocks[at_v3.index()]);
        blocks[at_v3.index()] = block_v3;
        let state_v3 = ChunkState { version: 3, hash: hash(&blocks) };
        let mut bytes = Vec::new();
        crate::world::codec::encode(&blocks, &mut bytes);
        let parcel = replica.shared.inbox.put(&bytes).expect("a free buffer");
        replica.on_event(Event::ChunkState { pos: ORIGIN, state: state_v3, parcel: Some(parcel) });
        assert_eq!(entry(&replica).queued.len(), 0, "newer parcel drops superseded queued edits");
        assert!(entry(&replica).parcel.is_some(), "parcel waits behind the in-flight edit");
        assert_eq!(replica.stats().refetches, 0, "newer parcel triggers no refetch");

        // A contiguous edit at version 4 follows the held parcel without refetching.
        let at_v4 = VoxelPos::new(4, 0, 0);
        let block_v4 = other(blocks[at_v4.index()]);
        blocks[at_v4.index()] = block_v4;
        let state_v4 = ChunkState { version: 4, hash: hash(&blocks) };
        replica.hear_edit(EditEvent {
            pos: ORIGIN,
            version: 4,
            index: u16::try_from(at_v4.index()).expect("a voxel index"),
            voxel: block_v4,
            hash: state_v4.hash,
        });
        assert_eq!(entry(&replica).queued.len(), 1, "edit following the held parcel is queued");
        assert_eq!(replica.stats().refetches, 0, "contiguous edit after newer parcel triggers no refetch");

        advance_until(&mut replica, "parcel v3 and edit v4 to install", |replica| {
            replica.chunk(ORIGIN).is_some_and(|chunk| chunk.state == state_v4)
        });
        assert_eq!(replica.stats().refetches, 0);
        assert_eq!(replica.stats().edits_applied, 2, "only edit 1 and post-parcel edit 4 ran");
        assert_eq!(replica.collision(at_v3), Block(block_v3));
        assert_eq!(replica.collision(at_v4), Block(block_v4));

        pool.stop();
        worker.join().expect("the worker ends");
    }

    #[test]
    fn a_replica_at_rest_draws_what_it_holds() {
        clock::start();
        let (mut replica, pool) = replica_and_pool(&MorkSessionSpec { mesh_pages: 256, ..SPEC });
        let worker = crate::workers::spawn(0, pool, &replica.shared.inbox);
        let mut blocks = generated_at_origin();
        let untouched = ChunkState { version: 0, hash: crate::world::codec::chunk_hash(blocks.iter().copied()) };
        assert!(replica.is_at_rest(), "nothing is held or under way");

        replica.want(ORIGIN).expect("room");
        replica.on_event(Event::ChunkState { pos: ORIGIN, state: untouched, parcel: None });
        for c in 0..NEIGHBOUR_COLUMNS {
            let [x, z] = neighbour_column_offset(c);
            let state = ColumnState { version: 0, hash: 0 };
            replica.on_event(Event::ColumnState { column: ColumnPos::new(x, z), state, parcel: None });
        }
        assert!(!replica.is_at_rest(), "the chunk is being built");
        advance_until(&mut replica, "the replica to rest", Replica::is_at_rest);
        assert_eq!(replica.mesh_version(ORIGIN), Some(0), "at rest, the chunk held is drawn");

        let at = VoxelPos::new(0, 0, 0);
        blocks[at.index()] = other(blocks[at.index()]);
        let hash = crate::world::codec::chunk_hash(blocks.iter().copied());
        replica.hear_edit(EditEvent { pos: ORIGIN, version: 1, index: 0, voxel: blocks[at.index()], hash });
        assert!(!replica.is_at_rest(), "the edit is being applied");
        advance_until(&mut replica, "the replica to rest", Replica::is_at_rest);
        assert_eq!(replica.mesh_version(ORIGIN), Some(1), "at rest, the edit held is drawn");

        pool.stop();
        worker.join().expect("the worker ends");
    }

    #[test]
    fn jobs_under_way_for_what_is_let_go_give_back_all_they_held() {
        // The workers time a job's latency by the core's clock, which a core starts when it is
        // made; its own work, on their thread's CPU.
        clock::start();
        // Pages enough for the mesh of a chunk of the ground.
        let (mut replica, pool) = replica_and_pool(&MorkSessionSpec { mesh_pages: 256, ..SPEC });
        let worker = crate::workers::spawn(0, pool, &replica.shared.inbox);
        // The chunk as the seed makes it, which is the state the server tells of one never edited.
        let generated = generated_at_origin();
        let untouched = ChunkState { version: 0, hash: crate::world::codec::chunk_hash(generated.iter().copied()) };
        let all_free = (free(&replica), replica.tables.free_slots.len(), replica.tables.free_meshes.len());
        let free_of =
            |replica: &Replica| (free(replica), replica.tables.free_slots.len(), replica.tables.free_meshes.len());

        // Let go while its first job is under way: the completion is taken only by an advance, so
        // the job is an orphan whether or not the worker was done with it.
        replica.want(ORIGIN).expect("room");
        replica.on_event(Event::ChunkState { pos: ORIGIN, state: untouched, parcel: None });
        assert_eq!(replica.tables.free_slots.len(), all_free.1 - 1, "the chunk is being built");
        replica.unwant(ORIGIN).expect("queue room");
        advance_until(&mut replica, "the orphaned chunk job", |replica| replica.stats().jobs_orphaned == 1);
        assert_eq!(free_of(&replica), all_free);

        // Held and drawn, then let go while it is meshed again.
        let drawn = |replica: &mut Replica| {
            replica.want(ORIGIN).expect("room");
            replica.on_event(Event::ChunkState { pos: ORIGIN, state: untouched, parcel: None });
            for c in 0..NEIGHBOUR_COLUMNS {
                let [x, z] = neighbour_column_offset(c);
                let state = ColumnState { version: 0, hash: 0 };
                replica.on_event(Event::ColumnState { column: ColumnPos::new(x, z), state, parcel: None });
            }
            advance_until(replica, "the chunk's mesh", |replica| replica.mesh_version(ORIGIN) == Some(0));
            assert!(replica.stats().pages_live > 0, "the ground has faces to draw");
        };
        let settled = |replica: &mut Replica, orphaned: u64| {
            advance_until(replica, "the orphaned job", |replica| replica.stats().jobs_orphaned == orphaned);
            advance_until(replica, "the records to come back", |replica| replica.dying_columns == 0);
            assert_eq!(free_of(replica), all_free);
            assert_eq!(replica.stats().pages_live, 0, "no page of a chunk let go is live");
            assert!(replica.tables.pins.iter().all(|&pins| pins == 0) && !replica.tables.retired.contains(&true));
            assert!(replica.tables.columns.iter().all(|column| column.life == Life::Free && column.pins == 0));
        };
        drawn(&mut replica);
        let index = u32::try_from(replica.entry_of(ORIGIN).expect("wanted")).expect("small");
        replica.tables.entries[index as usize].drawing.due = true;
        replica.list(index);
        replica.advance();
        assert!(replica.tables.entries[index as usize].drawing.job.is_some(), "the chunk is being meshed again");
        replica.unwant(ORIGIN).expect("queue room");
        settled(&mut replica, 2);

        // And while the tops of a column it is lit from are found anew.
        drawn(&mut replica);
        answer(&mut replica, 1, &roofed(40));
        assert!(home(&replica).inflight, "the column's tops are being found");
        replica.unwant(ORIGIN).expect("queue room");
        settled(&mut replica, 3);

        // And while an edit of it is built from the chunk held, which the job reads until it is done.
        drawn(&mut replica);
        let source = replica.tables.entries[replica.entry_of(ORIGIN).expect("wanted")].resident.expect("held").slot;
        // The job is an orphan before its result is looked at, so the edit's hash is never compared.
        replica.hear_edit(EditEvent { pos: ORIGIN, version: 1, index: 0, voxel: bare(1), hash: 0 });
        assert_eq!(replica.tables.pins[source as usize], 1, "the edit reads the chunk held");
        replica.unwant(ORIGIN).expect("queue room");
        assert!(replica.tables.retired[source as usize], "what the job reads is kept until it is done");
        settled(&mut replica, 4);

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// A replica served by a worker, with `mesh_pages`, that holds the chunk of the ground at the
    /// origin as the seed makes it, and has drawn it.
    fn drawing_the_ground(mesh_pages: u32) -> (Replica, &'static Pool, std::thread::JoinHandle<()>) {
        clock::start();
        let (mut replica, pool) = replica_and_pool(&MorkSessionSpec { mesh_pages, ..SPEC });
        let worker = crate::workers::spawn(0, pool, &replica.shared.inbox);
        let generated = generated_at_origin();
        let untouched = ChunkState { version: 0, hash: crate::world::codec::chunk_hash(generated.iter().copied()) };
        replica.want(ORIGIN).expect("room");
        replica.on_event(Event::ChunkState { pos: ORIGIN, state: untouched, parcel: None });
        for c in 0..NEIGHBOUR_COLUMNS {
            let [x, z] = neighbour_column_offset(c);
            let state = ColumnState { version: 0, hash: 0 };
            replica.on_event(Event::ColumnState { column: ColumnPos::new(x, z), state, parcel: None });
        }
        advance_until(&mut replica, "the chunk's mesh", |replica| replica.mesh_version(ORIGIN) == Some(0));
        (replica, pool, worker)
    }

    /// Stone to y 8, raised by one block where `x` is below 10, the player's mode on every voxel of
    /// it, meshed by a worker under a server whose cap would let the marks ease it.
    #[test]
    fn marked_ground_meshes_square_while_the_gate_is_closed() {
        clock::start();
        let (mut replica, pool) = replica_and_pool(&MorkSessionSpec { mesh_pages: 256, ..SPEC });
        let worker = crate::workers::spawn(0, pool, &replica.shared.inbox);
        let marked =
            Voxel::new(crate::content::tests_support::test_block("stone"), RampMode::On(SERVER_CAP)).expect("a mode");
        let mut blocks = crate::world::chunk::air();
        for x in 0..16 {
            for z in 0..16 {
                for y in 0..=8 + usize::from(x < 10) {
                    blocks[local_index(x, y, z)] = marked;
                }
            }
        }
        let mut bytes = Vec::new();
        crate::world::codec::encode(&blocks, &mut bytes);
        let state = ChunkState { version: 0, hash: crate::world::codec::chunk_hash(blocks.iter().copied()) };
        let parcel = replica.shared.inbox.put(&bytes).expect("a free buffer");
        replica.want(ORIGIN).expect("room");
        replica.on_event(Event::ChunkState { pos: ORIGIN, state, parcel: Some(parcel) });
        for c in 0..NEIGHBOUR_COLUMNS {
            let [x, z] = neighbour_column_offset(c);
            let state = ColumnState { version: 0, hash: 0 };
            replica.on_event(Event::ColumnState { column: ColumnPos::new(x, z), state, parcel: None });
        }
        advance_until(&mut replica, "the chunk's mesh", |replica| replica.mesh_version(ORIGIN) == Some(0));
        pool.stop();
        worker.join().expect("the worker ends");

        let (_, _, quads) = drawn_quads(&replica).expect("drawn");
        assert!(!quads.is_empty() && quads.iter().all(|quad| !quad.is_sloped()));
        let mesh = replica.tables.entries[replica.entry_of(ORIGIN).expect("wanted")].drawing.mesh.expect("drawn");
        assert!(!replica.api.mesh(mesh.slot).sloped);
        // The job's ground holds the marks, and it is the cap alone that keeps them square.
        let job = replica.api.mesh_job(mesh.slot);
        let slots =
            job.sources.map(|slot| (slot != NO_SLOT).then(|| replica.api.held_chunk(slot).expect("a source held")));
        let ground = JobGround::new(job.pos, slots);
        let table = replica.api.table();
        let slope = |cap| Ramps::new(&ground, table, cap).slope_by_corner(VoxelPos::new(10, 8, 8));
        assert!(slope(SERVER_CAP).is_some());
        assert_eq!((job.ramp_cap, slope(job.ramp_cap)), (0, None));
    }

    #[test]
    fn a_mesh_that_finds_no_pages_is_made_again_once_pages_are_given_back() {
        let (replica, pool, worker) = drawing_the_ground(256);
        let ground = replica.stats().pages_live;
        pool.stop();
        worker.join().expect("the worker ends");
        // Room for one mesh of the ground and not for a second beside it.
        let (mut replica, pool, worker) = drawing_the_ground(ground + ground / 2);
        let index = replica.entry_of(ORIGIN).expect("wanted");

        replica.tables.entries[index].drawing.due = true;
        replica.list(u32::try_from(index).expect("small"));
        advance_until(&mut replica, "the mesh to find no pages", |_| pool.stats().out_of_pages == 1);
        advance_until(&mut replica, "the failure to be taken", |replica| {
            replica.tables.entries[index].drawing.job.is_none()
        });
        for _ in 0..3 {
            replica.advance();
        }
        assert!(replica.tables.entries[index].drawing.job.is_none(), "nothing is tried while no page comes back");
        assert!(replica.tables.entries[index].drawing.due, "the chunk is due the mesh it did not get");

        // The pages of what is drawn of it are given back, as another chunk's would be.
        let drawn = replica.tables.entries[index].drawing.mesh.take().expect("drawn");
        replica.retire_mesh(drawn.slot, ORIGIN);
        advance_until(&mut replica, "the mesh made again", |replica| replica.mesh_version(ORIGIN) == Some(0));
        assert_eq!(pool.stats().out_of_pages, 1);

        pool.stop();
        worker.join().expect("the worker ends");
    }

    #[test]
    fn a_chunk_is_meshed_again_when_the_view_distance_gives_it_another_level() {
        clock::start();
        let (mut replica, pool) = replica_and_pool(&MorkSessionSpec { mesh_pages: 256, ..SPEC });
        let worker = crate::workers::spawn(0, pool, &replica.shared.inbox);
        let generated = generated_at_origin();
        let untouched = ChunkState { version: 0, hash: crate::world::codec::chunk_hash(generated.iter().copied()) };
        replica.want(ORIGIN).expect("room");
        replica.on_event(Event::ChunkState { pos: ORIGIN, state: untouched, parcel: None });
        for c in 0..NEIGHBOUR_COLUMNS {
            let [x, z] = neighbour_column_offset(c);
            let state = ColumnState { version: 0, hash: 0 };
            replica.on_event(Event::ColumnState { column: ColumnPos::new(x, z), state, parcel: None });
        }
        // The level the chunk is drawn at and its quads, once no mesh of it is being made.
        let drawn = |replica: &Replica| {
            let drawing = replica.tables.entries[replica.entry_of(ORIGIN).expect("wanted")].drawing;
            drawing
                .mesh
                .filter(|_| drawing.job.is_none() && !drawing.due)
                .map(|mesh| (drawing.level, replica.api.mesh(mesh.slot).quads))
        };
        let drawn_at = |replica: &mut Replica, level: u8| {
            advance_until(replica, "the chunk's mesh", |replica| drawn(replica).is_some_and(|(at, _)| at == level));
            drawn(replica).expect("drawn").1
        };
        let fine = drawn_at(&mut replica, 0);

        // View distances of one chunk, away from the one held, which there is room to keep. None is
        // of a chunk next to it, which it would wait for before it is meshed.
        let far = MorkViewDistance { coarse_beyond: [1, 3], ..MorkViewDistance::cube(0) };
        replica.look_from(ChunkPos::new(4, 0, 0), far).expect("the view distance fits");
        let coarsest = drawn_at(&mut replica, 2);
        replica.look_from(ChunkPos::new(2, 0, 0), far).expect("the view distance fits");
        let coarse = drawn_at(&mut replica, 1);
        assert!(0 < coarsest && coarsest < coarse && coarse < fine, "{coarsest} {coarse} {fine} quads");
        replica.look_from(ORIGIN, far).expect("the view distance fits");
        assert_eq!(drawn_at(&mut replica, 0), fine, "looked from again, it is drawn voxel by voxel");

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// The quads of the chunk at `ORIGIN` as its drawn mesh's pages hold them, once no mesh of it
    /// is being made, with the level it is drawn at; each page's header is checked against them.
    // The pages are raw memory in the session block, read as the client's GPU mirror reads them.
    #[allow(unsafe_code)]
    fn drawn_quads(replica: &Replica) -> Option<(u8, u32, Vec<Quad>)> {
        let drawing = replica.tables.entries[replica.entry_of(ORIGIN)?].drawing;
        let mesh = drawing.mesh.filter(|_| drawing.job.is_none() && !drawing.due)?;
        let (headers, pages) = replica.api.page_regions();
        let output = replica.api.mesh(mesh.slot);
        let mut quads = Vec::new();
        for page in replica.api.page_chain(output.first_page) {
            let page = page as usize;
            // SAFETY: the page is of a delivered mesh, which its worker wrote whole before then.
            let header = unsafe { headers.add(page).read() };
            let count = page_count(&header);
            // SAFETY: as above; a page holds `PAGE_QUADS` quads, its header's count of them its own.
            let held = unsafe { std::slice::from_raw_parts(pages.add(page * PAGE_QUADS), count) };
            assert_eq!(
                header,
                page_header(ORIGIN, PageKind::of(held), held),
                "a page's header tells of the quads it holds"
            );
            quads.extend_from_slice(held);
        }
        assert_eq!(quads.len(), output.quads as usize);
        Some((drawing.level, mesh.version, quads))
    }

    #[test]
    fn an_edit_is_meshed_at_the_level_its_chunk_is_drawn_at_as_that_level_would_draw_it_anew() {
        clock::start();
        let (mut replica, pool) = replica_and_pool(&MorkSessionSpec { mesh_pages: 256, ..SPEC });
        let worker = crate::workers::spawn(0, pool, &replica.shared.inbox);
        let mut blocks = generated_at_origin();
        let untouched = ChunkState { version: 0, hash: crate::world::codec::chunk_hash(blocks.iter().copied()) };
        replica.want(ORIGIN).expect("room");
        replica.on_event(Event::ChunkState { pos: ORIGIN, state: untouched, parcel: None });
        for c in 0..NEIGHBOUR_COLUMNS {
            let [x, z] = neighbour_column_offset(c);
            let state = ColumnState { version: 0, hash: 0 };
            replica.on_event(Event::ColumnState { column: ColumnPos::new(x, z), state, parcel: None });
        }
        let drawn_at = |replica: &mut Replica, level: u8, version: u32| {
            let at =
                |drawn: &Option<(u8, u32, Vec<Quad>)>| drawn.as_ref().is_some_and(|d| (d.0, d.1) == (level, version));
            advance_until(replica, "the chunk's mesh", |replica| at(&drawn_quads(replica)));
            drawn_quads(replica).expect("drawn").2
        };
        // Places a block in the air at the first voxel `fits` takes, as a player would.
        let mut place = |replica: &mut Replica, version: u32, fits: &dyn Fn(&Blocks, usize) -> bool| {
            let index = (0..VOLUME).find(|&index| fits(&blocks, index)).expect("the ground has such a voxel");
            blocks[index] = bare(1);
            let hash = crate::world::codec::chunk_hash(blocks.iter().copied());
            let index = u16::try_from(index).expect("a chunk's voxel");
            replica.hear_edit(EditEvent { pos: ORIGIN, version, index, voxel: bare(1), hash });
        };
        // Drawn at each level in turn, from view distances of one chunk away from the one held.
        let far = MorkViewDistance { coarse_beyond: [1, 3], ..MorkViewDistance::cube(0) };
        let anew = |replica: &mut Replica, level: u8, version: u32| {
            let (other, centre) = if level == 0 { (2, ChunkPos::new(4, 0, 0)) } else { (0, ORIGIN) };
            replica.look_from(centre, far).expect("the view distance fits");
            drawn_at(replica, other, version);
            replica
                .look_from(if level == 0 { ORIGIN } else { ChunkPos::new(4, 0, 0) }, far)
                .expect("the view distance fits");
            drawn_at(replica, level, version)
        };
        let fine = drawn_at(&mut replica, 0, 0);

        // At the border of the first coarse level, where a chunk drawn voxel by voxel stays so.
        replica.look_from(ChunkPos::new(2, 0, 0), far).expect("the view distance fits");
        place(&mut replica, 1, &|blocks, index| {
            let (x, y, z) = local_xyz(index);
            blocks[index].block() == AIR && y > 0 && blocks[local_index(x, y - 1, z)].block() != AIR
        });
        let edited = drawn_at(&mut replica, 0, 1);
        assert_ne!(edited, fine, "the block placed is drawn");
        assert_eq!(edited, anew(&mut replica, 0, 1), "at the border");

        // In a chunk drawn at the coarsest level, in a cell that was all air.
        replica.look_from(ChunkPos::new(4, 0, 0), far).expect("the view distance fits");
        let coarsest = drawn_at(&mut replica, 2, 1);
        let cell = 1 << 2;
        place(&mut replica, 2, &|blocks, index| {
            let (x, y, z) = local_xyz(index);
            let corner = [x, y, z].map(|c| c / cell * cell);
            (0..cell * cell * cell).all(|i| {
                let [dx, dy, dz] = [i % cell, i / cell / cell, i / cell % cell];
                blocks[local_index(corner[0] + dx, corner[1] + dy, corner[2] + dz)].block() == AIR
            })
        });
        let coarse = drawn_at(&mut replica, 2, 2);
        assert_ne!(coarse, coarsest, "the cell the block fills is drawn");
        assert_eq!(coarse, anew(&mut replica, 2, 2), "coarse");

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// The carrier the light tests tell of: a body one voxel across and `tall` high from `feet`,
    /// its eye at its top, carrying a light of `level`.
    fn carrier(id: u16, incarnation: u8, feet: VoxelPos, level: u8) -> LitActor {
        use crate::world::light::Body;
        let eye = VoxelPos::new(feet.x, feet.y + 3, feet.z);
        LitActor {
            id,
            incarnation,
            body: Body { low: feet, high: eye },
            eye,
            level,
            colour: [255, 200, 120],
            beam: None,
        }
    }

    /// An actor's body is the voxels its habitus's box meets where it stands, its eye the voxel its
    /// eyes are in, and its light the item's; one whose box would leave the world is no actor to light.
    #[test]
    fn an_actor_is_lit_over_the_voxels_its_habitus_spans() {
        use crate::actors::position::MorkPosition;
        use crate::content::{ConeContent, LightContent, LightShape};
        use crate::movement::ActorState;
        use crate::world::cone::Beam;
        use crate::world::light::Body;
        let habitus = crate::content::tests_support::test_habitus();
        let feet = MorkPosition { chunk: [0, 1, -1], offset: [3.1, 0.0, 15.9] };
        let glow = LightContent { shape: LightShape::Point, level: 8, colour: [128, 255, 64] };
        let state = |position| ActorState { position, yaw: 900, pitch: -300, ..ActorState::default() };
        let lit = LitActor::of(4, 2, &habitus, &state(feet), 30, Some(glow)).expect("inside the world");
        assert_eq!(lit.beam, None, "a point light is no beam");
        // A cone light is a beam from the eyes along the look, and floods no grid.
        let cone = ConeContent { half_angle_degrees: 30, range_m: 20 };
        let torch = LightContent { shape: LightShape::Cone(cone), level: 15, colour: [255, 241, 216] };
        let beamed = LitActor::of(4, 2, &habitus, &state(feet), 30, Some(torch)).expect("inside the world");
        let eyes = feet.moved([0.0, habitus.eye_height, 0.0]).expect("near");
        let beam = beamed.beam.expect("a beam");
        assert_eq!((beam.beam, beam.colour), (Beam::new(cone, 15, &eyes, 900, -300), [255, 241, 216]));
        assert_eq!(beam.beam.eye_voxel(), beamed.eye, "from the eye's voxel");
        assert_eq!((beamed.level, beamed.colour), (0, [0; 3]));
        let feet = state(feet).position;
        let voxel = |dx: f32, dy: f32, dz: f32| {
            let [x, y, z] = feet.moved([dx, dy, dz]).expect("near").voxel();
            VoxelPos::new(x, y, z)
        };
        let (r, h) = (habitus.radius, habitus.height);
        assert_eq!(lit.body, Body { low: voxel(-r, 0.0, -r), high: voxel(r, h, r) });
        assert_eq!(lit.eye, voxel(0.0, habitus.eye_height, 0.0));
        assert!(lit.body.fits() && lit.body.holds(lit.eye));
        assert_eq!((lit.id, lit.incarnation, lit.level, lit.colour), (4, 2, 8, [128, 255, 64]));
        let unlit = LitActor::of(4, 2, &habitus, &state(feet), 30, None);
        assert_eq!(unlit.map(|lit| (lit.level, lit.colour)), Some((0, [0; 3])));
        let edge = MorkPosition { chunk: [0, i32::MAX, 0], offset: [1.0, 15.9, 1.0] };
        assert_eq!(LitActor::of(4, 2, &habitus, &state(edge), 30, None), None, "its head past the world's last chunk");
    }

    /// The told set is `actors`, whole: those the replica held that it does not name are gone. No allocation, as the
    /// tests that count them tell through it.
    fn frame(replica: &mut Replica, actors: &[LitActor]) {
        replica.light_told(actors.iter().copied());
    }

    fn published(replica: &Replica) -> Vec<(u16, u8, Carried)> {
        replica.light_slots().map(|view| (view.id, view.incarnation, view.carried)).collect()
    }

    /// The level a published carried light gives the voxel `at`, 0 outside its grid.
    #[allow(unsafe_code)]
    fn grid_at(view: &LightSlotView, at: VoxelPos) -> u8 {
        use crate::world::light::{CARRIED_LIGHT_BYTES, carried_level};
        // SAFETY: a published light's bytes are whole until the next pump.
        let bytes = unsafe { std::slice::from_raw_parts(view.bytes, CARRIED_LIGHT_BYTES) };
        carried_level(bytes, view.carried.corner, at)
    }

    /// A voxel of the chunk at the origin with open air four voxels up from it, and beside it on +x
    /// for two voxels: where a carrier stands and steps, and a wall goes beside its eye.
    fn standing_place() -> VoxelPos {
        let blocks = generated_at_origin();
        let open = |x: usize, y: usize, z: usize| blocks[local_index(x, y, z)].block() == AIR;
        (0..VOLUME)
            .find(|&index| {
                let (x, y, z) = local_xyz(index);
                x + 2 < 16 && y + 4 <= 16 && (0..4).all(|up| (0..3).all(|dx| open(x + dx, y + up, z)))
            })
            .map(|index| ORIGIN.voxel(index))
            .expect("the ground at the origin has open air above it somewhere")
    }

    #[test]
    fn a_carried_light_is_published_whole_and_follows_its_carrier() {
        let (mut replica, pool, worker) = drawing_the_ground(256);
        let feet = standing_place();
        let walker = carrier(3, 1, feet, 8);
        frame(&mut replica, &[walker]);
        advance_until(&mut replica, "the light published", |replica| !published(replica).is_empty());
        let view = replica.light_slots().next().expect("published");
        assert_eq!((view.id, view.carried.level, view.carried.corner), (3, 8, carried_corner(walker.eye)));
        assert_eq!(grid_at(&view, walker.eye), 8, "full at the eye");
        assert_eq!(grid_at(&view, VoxelPos::new(walker.eye.x + 1, walker.eye.y, walker.eye.z)), 7);
        assert!(replica.actor_light(3, 1).is_some(), "the actor light found with it");
        assert_eq!(replica.light_changes(), (1, 1));
        assert!(!replica.light_slots_taken(2), "a change not yet made cannot be taken");
        assert!(replica.light_slots_taken(1));
        assert_eq!(replica.light_changes(), (1, 0));

        // Steps along +x: published anew, in the other buffer, around where it is now.
        let first = view.carried;
        let stepped = carrier(3, 1, VoxelPos::new(feet.x + 1, feet.y, feet.z), 8);
        frame(&mut replica, &[stepped]);
        assert_eq!(published(&replica), [(3, 1, first)], "what is published stays until the next is done");
        advance_until(&mut replica, "the step published", |replica| {
            published(replica).first().is_some_and(|(_, _, carried)| carried.corner == carried_corner(stepped.eye))
        });
        let view = replica.light_slots().next().expect("published");
        assert_ne!(view.carried.buffer, first.buffer, "written beside the one published");
        assert_eq!(grid_at(&view, stepped.eye), 8);
        assert_eq!(replica.light_changes(), (2, 1));

        // Put away: withdrawn at once, while the actor keeps its slot and the light it stands in.
        frame(&mut replica, &[LitActor { level: 0, ..stepped }]);
        assert_eq!(published(&replica), []);
        assert_eq!(replica.light_changes(), (3, 1));
        assert!(replica.actor_light(3, 1).is_some());
        advance_until(&mut replica, "nothing under way", |replica| {
            replica.tables.lights.iter().all(|slot| slot.job.is_none())
        });
        assert_eq!(published(&replica), [], "a job done after it was put away brings it back no more");
        assert!(replica.tables.pins.iter().all(|&pins| pins == 0), "the jobs read the chunk held and are done with it");
        assert!(replica.tables.columns.iter().all(|column| column.pins == 0));

        pool.stop();
        worker.join().expect("the worker ends");
    }

    #[test]
    fn a_block_placed_beside_a_carried_light_casts_its_shadow() {
        let (mut replica, pool, worker) = drawing_the_ground(256);
        let feet = standing_place();
        let walker = carrier(3, 1, feet, 8);
        frame(&mut replica, &[walker]);
        advance_until(&mut replica, "the light published", |replica| !published(replica).is_empty());
        let wall = VoxelPos::new(walker.eye.x + 1, walker.eye.y, walker.eye.z);
        let beyond = VoxelPos::new(wall.x + 1, wall.y, wall.z);
        let view = replica.light_slots().next().expect("published");
        assert_eq!((grid_at(&view, wall), grid_at(&view, beyond)), (7, 6));

        let mut blocks = generated_at_origin();
        let stone = crate::content::tests_support::test_block("stone");
        blocks[wall.index()] = bare(stone);
        let hash = crate::world::codec::chunk_hash(blocks.iter().copied());
        let index = u16::try_from(wall.index()).expect("a chunk's voxel");
        replica.hear_edit(EditEvent { pos: ORIGIN, version: 1, index, voxel: bare(stone), hash });
        advance_until(&mut replica, "the shadow published", |replica| {
            replica.light_slots().next().is_some_and(|view| grid_at(&view, wall) == 0)
        });
        let view = replica.light_slots().next().expect("published");
        assert!(grid_at(&view, beyond) < 6, "lit around the wall, from farther");

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// A check run's pixel showing the middle of voxel `at`, seen from `eye`, drawn at `level` under
    /// a light curve of `CURVE`.
    fn pixel(eye: &crate::actors::position::MorkPosition, at: VoxelPos, level: f32) -> MorkLightSample {
        pixel_at(eye, [at.x, at.y, at.z].map(|at| f64::from(at) + 0.5), level)
    }

    /// A check run's pixel showing the point `at`, in voxels, seen from `eye`, drawn at `level`.
    fn pixel_at(eye: &crate::actors::position::MorkPosition, at: [f64; 3], level: f32) -> MorkLightSample {
        use crate::world::coords::{CHUNK_EDGE_METRES, VOXELS_PER_METRE};
        let metres = |chunk: i32, offset: f32| f64::from(chunk) * f64::from(CHUNK_EDGE_METRES) + f64::from(offset);
        let seen = std::array::from_fn(|axis| {
            #[allow(clippy::cast_possible_truncation)] // near the eye
            let seen = (at[axis] / f64::from(VOXELS_PER_METRE) - metres(eye.chunk[axis], eye.offset[axis])) as f32;
            seen
        });
        MorkLightSample { brightness: (level / f32::from(MAX_LIGHT)).powf(CURVE), seen, ..MorkLightSample::default() }
    }

    /// A check run's pixel showing an actor's surface at `at`, in voxels, as `pixel_at` shows terrain's,
    /// naming drawn row `row` and bone `bone`.
    fn actor_part_pixel(
        eye: &crate::actors::position::MorkPosition,
        at: [f64; 3],
        level: f32,
        row: u32,
        bone: u32,
    ) -> MorkLightSample {
        let sample = pixel_at(eye, at, level);
        MorkLightSample { surface: ACTOR_SAMPLE, actor_row: row, actor_bone: bone, ..sample }
    }

    /// A check run's pixel showing an actor's surface at `at`, in voxels, on row 0, bone 0.
    fn actor_pixel(eye: &crate::actors::position::MorkPosition, at: [f64; 3], level: f32) -> MorkLightSample {
        actor_part_pixel(eye, at, level, 0, 0)
    }

    const CURVE: f32 = 1.6;
    /// Midnight: no sky light, so only the carried light lights what the check judges.
    const MIDNIGHT: SkyLevels = SkyLevels { level: 0, floor: 0 };

    /// A carrier's light, settled, and the frame a check run would draw of it: its eye, and the
    /// voxel beside it that its light reaches at 7.
    fn settled_carrier() -> (Replica, &'static Pool, std::thread::JoinHandle<()>, LitActor, MorkLightFrame, VoxelPos) {
        let (mut replica, pool, worker) = drawing_the_ground(256);
        let walker = carrier(3, 1, standing_place(), 8);
        frame(&mut replica, &[walker]);
        advance_until(&mut replica, "the light settled", Replica::settled);
        let eye = crate::actors::position::MorkPosition::of_voxel_centre([walker.eye.x, walker.eye.y, walker.eye.z]);
        let drawn = MorkLightFrame { eye, settle_epoch: replica.settle_epoch(), clock_tick: 0, width: 0 };
        (replica, pool, worker, walker, drawn, VoxelPos::new(walker.eye.x + 1, walker.eye.y, walker.eye.z))
    }

    /// A check for `pixels` a frame, laid in a block of its own, as the core lays it in the process block.
    fn light_check(pixels: u32) -> crate::actors::arena::OwnedBlock {
        crate::actors::arena::OwnedBlock::new(LightCheck::bytes(pixels))
    }

    fn laid(block: &mut crate::actors::arena::OwnedBlock, pixels: u32) -> LightCheck<'_> {
        LightCheck::in_arena(&block.arena(), pixels).expect("the block is the check's size")
    }

    /// `samples` judged at midnight under `CURVE`.
    fn judged_at_midnight(
        replica: &Replica,
        check: &mut LightCheck,
        frame: &MorkLightFrame,
        samples: &[MorkLightSample],
    ) -> Result<MorkLightCheck, BadSamples> {
        replica.check_light(check, frame, samples, MIDNIGHT, CURVE)
    }

    /// A step in the light between two pixels side by side is found where they show one surface of the ground, past the level
    /// a voxel that light loses, and nowhere else.
    #[test]
    fn a_step_in_the_light_of_the_ground_is_found_between_neighbouring_pixels() {
        let (replica, pool, worker, _, drawn, beside) = settled_carrier();
        let mut block = light_check(4);
        let mut check = laid(&mut block, 4);
        // Out of the carrier's light, in a picture two pixels wide.
        let far = [f64::from(beside.x) + 20.5, f64::from(beside.y) + 0.5, f64::from(beside.z) + 0.5];
        let picture = MorkLightFrame { width: 2, ..drawn };
        let on = |place: u32, along: f64, level: f32| MorkLightSample {
            surface: SLOPE_SAMPLE,
            ground: 3,
            place,
            ..pixel_at(&drawn.eye, [far[0] + along, far[1], far[2]], level)
        };
        let mut steps = |samples: &[MorkLightSample]| {
            let out = judged_at_midnight(&replica, &mut check, &picture, samples).expect("a picture the core can read");
            (out.ground_pairs, out.edges, (out.most_step * 100.0).round())
        };
        assert_eq!(steps(&[on(0, 0.0, 9.0), on(1, 0.25, 6.0)]), (1, 1, 275.0), "side by side");
        assert_eq!(steps(&[on(0, 0.0, 6.0), on(2, 0.25, 9.0)]), (1, 1, 275.0), "one under the other");
        assert_eq!(steps(&[on(0, 0.0, 9.0), on(1, 0.0, 9.0), on(2, 0.0, 9.0), on(3, 0.0, 7.0)]), (4, 2, 200.0));
        assert_eq!(steps(&[on(0, 0.0, 9.0), on(1, 0.5, 8.5)]), (1, 0, 0.0), "as light falls");
        assert_eq!(
            steps(&[on(1, 0.0, 9.0), on(2, 0.0, 6.0)]),
            (0, 0, 0.0),
            "the end of a row and the start of the next"
        );
        assert_eq!(steps(&[on(0, 0.0, 9.0), on(1, 1.5, 6.0)]), (0, 0, 0.0), "past an edge of the shape");
        let other = MorkLightSample { ground: 4, ..on(1, 0.0, 6.0) };
        assert_eq!(steps(&[on(0, 0.0, 9.0), other]), (0, 0, 0.0), "of another block");
        let wall = MorkLightSample { ground: 0, ..on(1, 0.0, 6.0) };
        assert_eq!(steps(&[on(0, 0.0, 9.0), wall]), (0, 0, 0.0), "no ground");
        assert_eq!(steps(&[on(0, -20.5, 9.0), on(1, -20.5, 6.0)]), (0, 0, 0.0), "in a carried light");
        // The carrier's light is 8, so its last lit voxel is six past `beside`: the next takes a blend of it.
        assert_eq!(steps(&[on(0, -13.5, 9.0), on(1, -13.5, 6.0)]), (0, 0, 0.0), "beside a carried light");
        assert_eq!(steps(&[on(0, -12.5, 9.0), on(1, -12.5, 6.0)]), (1, 1, 300.0), "a voxel farther");
        let last = [MorkLightSample { place: u32::MAX, ..on(0, 0.0, 9.0) }];
        assert_eq!(judged_at_midnight(&replica, &mut check, &picture, &last), Err(BadSamples), "no place under it");
        let turned = [on(1, 0.0, 9.0), on(0, 0.0, 9.0)];
        assert_eq!(judged_at_midnight(&replica, &mut check, &picture, &turned), Err(BadSamples), "out of order");
        let face = MorkLightSample { ground: 3, place: 0, ..pixel_at(&drawn.eye, far, 9.0) };
        assert_eq!(judged_at_midnight(&replica, &mut check, &picture, &[face]), Err(BadSamples), "a face is no ground");

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// The check judges a pixel against the sim's light found afresh, the carried light's grid
    /// flooded again: drawn at the sim's level it passes, a hair darker it fails, naming the voxel.
    #[test]
    fn a_settled_frame_is_judged_against_the_sims_light_found_afresh() {
        let (replica, pool, worker, walker, drawn, beside) = settled_carrier();
        let mut block = light_check(16);
        let mut check = laid(&mut block, 16);
        let judged = |check: &mut LightCheck, samples: &[MorkLightSample]| {
            judged_at_midnight(&replica, check, &drawn, samples).expect("pixels the core can read")
        };
        let in_voxel =
            |at: VoxelPos, level: f32| actor_pixel(&drawn.eye, [at.x, at.y, at.z].map(|at| f64::from(at) + 0.5), level);
        let at_level = judged(&mut check, &[pixel(&drawn.eye, beside, 7.0), in_voxel(walker.eye, 8.0)]);
        assert_eq!((at_level.settled, at_level.judged, at_level.lit, at_level.darker), (1, 2, 2, 0));
        assert_eq!((at_level.carried, at_level.actors), (2, 1), "lit by the carried light, one an actor's surface");
        assert!(at_level.worst <= LEVEL_TOLERANCE, "float noise at most: {}", at_level.worst);

        let darker = judged(&mut check, &[pixel(&drawn.eye, beside, 6.9), in_voxel(walker.eye, 8.0)]);
        assert_eq!((darker.judged, darker.darker), (2, 1));
        assert_eq!(darker.worst_voxel, [beside.x, beside.y, beside.z]);
        assert!((darker.worst - 0.1).abs() < 0.01, "a tenth of a level short: {}", darker.worst);

        let mut on_side = pixel(&drawn.eye, beside, 0.0);
        on_side.seen[0] -= 0.25; // on the side between the eye's voxel and the one beside it
        let mut on_edge = on_side;
        on_edge.seen[1] -= 0.25;
        let far = pixel(&drawn.eye, VoxelPos::new(beside.x + 64, beside.y, beside.z), 0.0);
        let sorted = judged(&mut check, &[on_side, on_edge, far]);
        assert_eq!((sorted.judged, sorted.skipped, sorted.outside, sorted.darker, sorted.actors), (1, 1, 1, 1, 0));
        assert!((sorted.worst - 8.0).abs() < 0.01, "a side judged by the voxel in front of it");
        assert_eq!(sorted.coarse, 0, "a fine face is not a coarse one, though open voxels lie on both its sides");
        // A face meshed coarse is drawn from the brightest of the cells on both sides: drawn at the dimmer
        // of the two voxels, level 7 beside the carrier's 8, it is darker than the sim; at the brighter it is not.
        let coarse_at = |level: f32| {
            let drawn = pixel(&drawn.eye, beside, level);
            MorkLightSample { brightness: drawn.brightness, surface: COARSE_SAMPLE, ..on_side }
        };
        let dimmer = judged(&mut check, &[coarse_at(7.0), coarse_at(8.0)]);
        assert_eq!((dimmer.judged, dimmer.darker, dimmer.coarse), (2, 1, 2));
        assert!((dimmer.worst - 1.0).abs() < 0.01, "a level short: {}", dimmer.worst);

        // From an eye on the side between its voxel and the one beside it, that side is seen edge-on.
        let mut on_plane = drawn;
        on_plane.eye.offset[0] += 0.25;
        let mut edge_on = pixel(&on_plane.eye, VoxelPos::new(beside.x, beside.y + 1, beside.z), 0.0);
        edge_on.seen[0] = 0.0;
        let unseen =
            judged_at_midnight(&replica, &mut check, &on_plane, &[edge_on]).expect("a pixel the core can read");
        assert_eq!((unseen.judged, unseen.skipped, unseen.darker), (0, 1, 0));

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// A beam's light is judged on terrain sides against a walk through a box built afresh; on an
    /// actor's pixel, it is judged against the sim's light at the pixel's point where the fresh walk
    /// to its part's middle is clear (or where no snapshot holds the actor), and asks nothing where
    /// that walk is blocked (D-3X5JCTHQJTKKMLS6). Published limb-shade records are checked apart into
    /// `bad_records` so pixel shortfalls and record failures stay separate.
    #[test]
    #[allow(unsafe_code, clippy::too_many_lines)]
    fn a_pixel_a_beam_lights_is_judged_against_the_walk_found_afresh() {
        use crate::actors::position::MorkPosition;
        use crate::actors::table::MorkActorHandle;
        use crate::session::ShadeSizing;
        use crate::world::cone::{MorkBounds, ShadeActorPose};
        use crate::world::coords::VOXELS_PER_METRE;
        clock::start();
        let shade = ShadeSizing { actors: 4, max_bones: 8 };
        let spec = MorkSessionSpec { mesh_pages: 64, ..SPEC };
        let (mut replica, pool) = replica_and_pool_with_shade(&spec, shade, ShadeMode::InStep);
        let worker = crate::workers::spawn(0, pool, &replica.shared.inbox);
        install_wall_chunk(&mut replica);
        let walker = beam_carrier(3, VoxelPos::new(5, 5, 2), [0.0; 3], 0);
        frame(&mut replica, &[walker]);
        advance_until(&mut replica, "the beam settled", |replica| replica.settled() && !beams(replica).is_empty());
        let beam = beams(&replica)[0].pose.beam;
        let eye = MorkPosition::of_voxel_centre([walker.eye.x, walker.eye.y, walker.eye.z]);
        let cam = MorkPosition { chunk: [0; 3], offset: [0.0; 3] };

        // Wall at (5, 5..=8, 6); beam eye at [5.5, 8.5, 2.5] looking along +z.
        // Bone 0's middle lies in open air inside the beam; bone 1's middle lies behind the wall,
        // while a surface point of bone 1 reaches out into the same open beam.
        let clear_at = [7.0_f64, 7.5, 10.5];
        let blocked_mid = [5.5_f64, 7.5, 10.5];
        #[allow(clippy::cast_possible_truncation)]
        let clear_level = beam.light_at(clear_at.map(|v| v as f32), |_| false);
        assert!(clear_level > 0, "the open-air point is lit by the beam");
        let clear_sim = f32::from(clear_level);

        let drawn = MorkLightFrame { eye, settle_epoch: replica.settle_epoch(), clock_tick: 0, width: 0 };
        let mut storage = light_check(4);
        let mut check = laid(&mut storage, 4);

        // Before any pose snapshot holds the actor, it is drawn by per-pixel walk, so the whole rule
        // holds for it: a black pixel in the beam fails and a lit one passes.
        let no_snap_dark =
            judged_at_midnight(&replica, &mut check, &drawn, &[actor_part_pixel(&drawn.eye, clear_at, 0.0, 0, 0)])
                .expect("ok");
        assert_eq!((no_snap_dark.settled, no_snap_dark.judged, no_snap_dark.actors, no_snap_dark.beamed), (1, 1, 1, 1));
        assert_eq!((no_snap_dark.darker, no_snap_dark.bad_records), (1, 0));
        let no_snap_lit = judged_at_midnight(
            &replica,
            &mut check,
            &drawn,
            &[actor_part_pixel(&drawn.eye, clear_at, clear_sim, 0, 0)],
        )
        .expect("ok");
        assert_eq!((no_snap_lit.darker, no_snap_lit.bad_records), (0, 0));

        // Pose the actor with bone 0 clear, bone 1 behind the wall and bone 2 vertexless, so in-step
        // shading publishes a valid record (bit 0 = 1, bit 1 = 0, bit 2 = 0).
        let to_metres = |v: [f64; 3]| {
            #[allow(clippy::cast_possible_truncation)]
            let out: [f32; 3] = std::array::from_fn(|axis| (v[axis] / f64::from(VOXELS_PER_METRE)) as f32);
            out
        };
        let clear_m = to_metres(clear_at);
        let blocked_m = to_metres(blocked_mid);
        let actor = ShadeActorPose {
            handle: MorkActorHandle { slot: 0, generation: 1 },
            bounds: MorkBounds {
                low: [blocked_m[0] - 0.1, blocked_m[1] - 0.1, blocked_m[2] - 0.1],
                high: [clear_m[0] + 0.1, clear_m[1] + 0.1, clear_m[2] + 0.1],
            },
            bones: 3,
        };
        let mut middles = [[f32::NAN; 3]; 8];
        middles[0] = clear_m;
        middles[1] = blocked_m;
        replica.update_shade_poses_test(1, cam, &[actor], &middles);

        let pub_out = replica.tables.lights[0].shade.published.expect("shaded in step").output;
        // SAFETY: in-step mode has no shade workers reading or writing `pub_out`.
        let (gens, rec_words) = unsafe { replica.api.shade_output_mut(0, pub_out) };
        assert_eq!(gens[0], 1, "actor has a valid shade record");
        assert_eq!(rec_words[0] & 0b111, 0b001, "bone 0 clear, bone 1 blocked, bone 2 vertexless");

        // A terrain side in open air ahead of the beam is judged against the fresh beam walk.
        let side_at = [7.5_f64, 5.0, 10.5];
        #[allow(clippy::cast_possible_truncation)]
        let side_level = beam.light_at([7.5, 5.0 + 1.0 / 256.0, 10.5], |_| false);
        assert!(side_level > 0, "the terrain side is in the cone, in the open air");
        let sim = f32::from(side_level);
        let as_drawn =
            judged_at_midnight(&replica, &mut check, &drawn, &[pixel_at(&drawn.eye, side_at, sim)]).expect("ok");
        assert_eq!((as_drawn.settled, as_drawn.judged, as_drawn.lit, as_drawn.beamed), (1, 1, 1, 1));
        assert_eq!((as_drawn.actors, as_drawn.carried, as_drawn.darker, as_drawn.bad_records), (0, 0, 0, 0));
        let darker =
            judged_at_midnight(&replica, &mut check, &drawn, &[pixel_at(&drawn.eye, side_at, sim - 0.1)]).expect("ok");
        assert_eq!((darker.judged, darker.darker, darker.bad_records), (1, 1, 0));
        assert!((darker.worst - 0.1).abs() < 0.01, "a tenth of a level short: {}", darker.worst);

        // A lit pixel on bone 0 (clear middle) passes; a black pixel on bone 0 fails, with the
        // published record completely right.
        let clear_lit = judged_at_midnight(
            &replica,
            &mut check,
            &drawn,
            &[actor_part_pixel(&drawn.eye, clear_at, clear_sim, 0, 0)],
        )
        .expect("ok");
        assert_eq!((clear_lit.judged, clear_lit.actors, clear_lit.beamed, clear_lit.darker), (1, 1, 1, 0));
        assert_eq!(clear_lit.bad_records, 0);

        let clear_black =
            judged_at_midnight(&replica, &mut check, &drawn, &[actor_part_pixel(&drawn.eye, clear_at, 0.0, 0, 0)])
                .expect("ok");
        assert_eq!((clear_black.judged, clear_black.actors, clear_black.beamed), (1, 1, 1));
        assert_eq!((clear_black.darker, clear_black.bad_records), (1, 0), "black pixel on clear limb fails");
        assert!((clear_black.worst - clear_sim).abs() < 0.01, "shortfall: {}", clear_black.worst);
        assert_eq!(clear_black.worst_voxel, [7, 7, 10]);

        // A pixel dark by the flashlight on bone 1 (middle behind the wall) passes, though its own
        // point lies in the open beam.
        let blocked_dark =
            judged_at_midnight(&replica, &mut check, &drawn, &[actor_part_pixel(&drawn.eye, clear_at, 0.0, 0, 1)])
                .expect("ok");
        assert_eq!((blocked_dark.judged, blocked_dark.actors, blocked_dark.beamed), (1, 1, 0));
        assert_eq!((blocked_dark.darker, blocked_dark.bad_records), (0, 0), "blocked limb dark pixel passes");

        // A legitimately dark pixel on blocked bone 1 does not excuse a black pixel on clear bone 0
        // (e.g. a shader reading the wrong part's bit while the published record itself is right).
        let mixed = judged_at_midnight(
            &replica,
            &mut check,
            &drawn,
            &[actor_part_pixel(&drawn.eye, clear_at, 0.0, 0, 1), actor_part_pixel(&drawn.eye, clear_at, 0.0, 0, 0)],
        )
        .expect("ok");
        assert_eq!((mixed.judged, mixed.actors, mixed.beamed), (2, 2, 1));
        assert_eq!((mixed.darker, mixed.bad_records), (1, 0), "blocked part never excuses a clear part drawn black");
        assert!((mixed.worst - clear_sim).abs() < 0.01, "shortfall: {}", mixed.worst);

        // Samples naming a nonexistent row, a nonexistent bone, or a vertexless bone are refused.
        assert_eq!(
            judged_at_midnight(
                &replica,
                &mut check,
                &drawn,
                &[actor_part_pixel(&drawn.eye, clear_at, clear_sim, 1, 0)]
            ),
            Err(BadSamples)
        );
        assert_eq!(
            judged_at_midnight(
                &replica,
                &mut check,
                &drawn,
                &[actor_part_pixel(&drawn.eye, clear_at, clear_sim, 0, 3)]
            ),
            Err(BadSamples)
        );
        assert_eq!(
            judged_at_midnight(
                &replica,
                &mut check,
                &drawn,
                &[actor_part_pixel(&drawn.eye, clear_at, clear_sim, 0, 2)]
            ),
            Err(BadSamples)
        );

        // Corrupting the published shade record's clear bone bit to 0 is counted in `bad_records`,
        // not `darker`, leaving pixel metrics untouched.
        // SAFETY: in-step mode has no shade workers reading or writing `pub_out`.
        let (_, rec_words) = unsafe { replica.api.shade_output_mut(0, pub_out) };
        rec_words[0] = 0;
        let bad_record = judged_at_midnight(
            &replica,
            &mut check,
            &drawn,
            &[actor_part_pixel(&drawn.eye, clear_at, clear_sim, 0, 0)],
        )
        .expect("ok");
        assert_eq!((bad_record.darker, bad_record.bad_records), (0, 1), "corrupted record counted apart from pixels");
        assert!(bad_record.worst <= LEVEL_TOLERANCE, "pixel worst untouched: {}", bad_record.worst);

        // A side at the farthest a sample may lie, on a plane between two voxels: the point on its far
        // side, nudged off the plane, is farther than the eye's position can move, and is refused, not
        // judged, where a point a little nearer is read.
        let mut on_plane = drawn;
        on_plane.eye.offset[0] += 0.25;
        let at_limit =
            |metres: f32| MorkLightSample { brightness: 0.0, seen: [metres, 0.0, 0.0], ..MorkLightSample::default() };
        let limit = crate::actors::position::MAX_MOVE_METRES;
        assert_eq!(judged_at_midnight(&replica, &mut check, &on_plane, &[at_limit(limit)]), Err(BadSamples));
        assert!(judged_at_midnight(&replica, &mut check, &on_plane, &[at_limit(limit - 1.0)]).is_ok());

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// A published shade record's 0 bit is wrong wherever the straight walk from the lamp to the
    /// bone's middle is clear in the rebuilt box, even when that middle lies outside the cone while
    /// the limb's surface reaches into it; a bone blocked by a wall keeps bit 0 cleanly.
    #[test]
    #[allow(unsafe_code)]
    fn a_shade_record_check_reports_a_clear_bone_whose_middle_lies_outside_the_cone() {
        use crate::actors::position::MorkPosition;
        use crate::actors::table::MorkActorHandle;
        use crate::session::ShadeSizing;
        use crate::world::cone::{MorkBounds, ShadeActorPose, shade_words_for};

        clock::start();
        let shade = ShadeSizing { actors: 4, max_bones: 8 };
        let spec = MorkSessionSpec { mesh_pages: 64, ..SPEC };
        let (mut replica, pool) = replica_and_pool_with_shade(&spec, shade, ShadeMode::InStep);
        let worker = crate::workers::spawn(0, pool, &replica.shared.inbox);
        install_wall_chunk(&mut replica);
        let carrier = beam_carrier(3, VoxelPos::new(5, 5, 2), [0.0; 3], 0);
        frame(&mut replica, &[carrier]);
        advance_until(&mut replica, "the beam settled", |r| r.settled() && !beams(r).is_empty());
        let beam = beams(&replica)[0].pose.beam;
        let eye = MorkPosition::of_voxel_centre([carrier.eye.x, carrier.eye.y, carrier.eye.z]);
        let cam = MorkPosition { chunk: [0; 3], offset: [0.0; 3] };

        // Beam eye is [5.5, 8.5, 2.5], looking along +z with 30-degree half-angle. At z = 6.5 the
        // cone edge is at x = 5.5 + 4 * tan(30 deg) ~= 7.81: a limb spanning x = 7.2..8.8 reaches
        // into the illuminated cone while its middle at [8.5, 8.5, 6.5] lies outside the cone with
        // a clear walk through open air.
        let surface_in_cone = [7.2_f32, 8.5, 6.5];
        let middle_outside_cone = [8.5_f32, 8.5, 6.5];
        let surface_level = beam.light_at(surface_in_cone, |_| false);
        assert!(surface_level > 0, "the limb's surface reaches into the cone");
        assert!(beam.reach(middle_outside_cone).is_none(), "the limb's middle lies outside the cone");
        assert_eq!(beam.light_at(middle_outside_cone, |_| false), 0);

        let straddling = ShadeActorPose {
            handle: MorkActorHandle { slot: 0, generation: 1 },
            bounds: MorkBounds { low: [3.6, 4.0, 3.0], high: [4.4, 4.5, 3.5] },
            bones: 1,
        };
        // A second actor behind the wall at (5, 5..=8, 6): its bone bit is legitimately 0.
        let behind_wall = ShadeActorPose {
            handle: MorkActorHandle { slot: 1, generation: 1 },
            bounds: MorkBounds { low: [2.5, 2.5, 5.0], high: [3.0, 4.0, 5.5] },
            bones: 1,
        };
        let mut middles = [[f32::NAN; 3]; 16];
        middles[0] = middle_outside_cone.map(|v| v / 2.0);
        middles[8] = [2.75, 3.25, 5.25];
        replica.update_shade_poses_test(1, cam, &[straddling, behind_wall], &middles);

        let pub_out = replica.tables.lights[0].shade.published.expect("shaded in step").output;
        let wpr = shade_words_for(8);
        // SAFETY: in-step mode has no shade workers reading or writing `pub_out`.
        let (gens, rec_words) = unsafe { replica.api.shade_output_mut(0, pub_out) };
        assert_eq!(gens[0], 1, "straddling actor has a shade record");
        assert_eq!(rec_words[0] & 1, 1, "clear outside-cone bone is lit in the valid record");
        assert_eq!(gens[1], 1, "behind-wall actor has a shade record");
        assert_eq!(rec_words[wpr] & 1, 0, "wall-shadowed bone is legitimately 0");

        let drawn = MorkLightFrame { eye, settle_epoch: replica.settle_epoch(), clock_tick: 0, width: 0 };
        let mut storage = light_check(4);
        let mut check = laid(&mut storage, 4);
        // The straddling bone's middle is clear, so a black surface pixel in the cone fails, while
        // a lit surface pixel passes; on the behind-wall actor a dark pixel at the same point passes.
        let surface_lit =
            [actor_part_pixel(&drawn.eye, surface_in_cone.map(f64::from), f32::from(surface_level), 0, 0)];
        let clean = judged_at_midnight(&replica, &mut check, &drawn, &surface_lit).expect("ok");
        assert_eq!(
            (clean.settled, clean.judged, clean.actors, clean.beamed, clean.darker, clean.bad_records),
            (1, 1, 1, 1, 0, 0)
        );
        let surface_black = [actor_part_pixel(&drawn.eye, surface_in_cone.map(f64::from), 0.0, 0, 0)];
        let dark_clear = judged_at_midnight(&replica, &mut check, &drawn, &surface_black).expect("ok");
        assert_eq!((dark_clear.darker, dark_clear.bad_records), (1, 0), "black pixel on clear straddling bone fails");
        let behind_dark = [actor_part_pixel(&drawn.eye, surface_in_cone.map(f64::from), 0.0, 1, 0)];
        let shadowed = judged_at_midnight(&replica, &mut check, &drawn, &behind_dark).expect("ok");
        assert_eq!((shadowed.darker, shadowed.bad_records), (0, 0), "dark pixel on behind-wall actor passes");

        // Corrupt the outside-cone clear bone's bit to 0: the check asks for the walk, not the
        // middle's brightness, so it must count the cleared bit in `bad_records`, apart from pixels.
        // SAFETY: in-step mode has no shade workers reading or writing `pub_out`.
        let (_, rec_words) = unsafe { replica.api.shade_output_mut(0, pub_out) };
        rec_words[0] = 0;
        let bad = judged_at_midnight(&replica, &mut check, &drawn, &surface_lit).expect("ok");
        assert_eq!(
            (bad.settled, bad.darker, bad.bad_records),
            (1, 0, 1),
            "cleared bit on clear outside-cone bone reported as a record"
        );
        assert!(bad.worst <= LEVEL_TOLERANCE, "pixel worst untouched: {}", bad.worst);

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// A check run's pixel showing a plant's surface at `at`, in voxels. It names a row and a bone no picture has: they
    /// are whatever was drawn there before the plant, which writes neither.
    fn plant_pixel(eye: &crate::actors::position::MorkPosition, at: [f64; 3], level: f32) -> MorkLightSample {
        let sample = pixel_at(eye, at, level);
        MorkLightSample { surface: PLANT_SAMPLE, actor_row: u32::MAX, actor_bone: u32::MAX, ..sample }
    }

    /// The replica of the wall's chunk alone, a lamp at `lamp` in it, settled with `actors`.
    fn settled_wall_chunk(
        actors: &[LitActor],
        lamp: Option<VoxelPos>,
    ) -> (Replica, &'static Pool, std::thread::JoinHandle<()>) {
        clock::start();
        let (mut replica, pool) = replica_and_pool(&MorkSessionSpec { mesh_pages: 64, ..SPEC });
        let worker = crate::workers::spawn(0, pool, &replica.shared.inbox);
        install_wall_chunk(&mut replica);
        if let Some(lamp) = lamp {
            let mut blocks = wall_chunk_blocks();
            blocks[lamp.index()] = bare(crate::content::tests_support::test_block("lamp"));
            let hash = crate::world::codec::chunk_hash(blocks.iter().copied());
            let index = u16::try_from(lamp.index()).expect("a chunk's voxel");
            replica.hear_edit(EditEvent { pos: ORIGIN, version: 1, index, voxel: blocks[lamp.index()], hash });
        }
        frame(&mut replica, actors);
        let lit = |replica: &Replica| published(replica).len() + beams(replica).len() == actors.len();
        advance_until(&mut replica, "the chunk settled", |replica| replica.settled() && lit(replica));
        (replica, pool, worker)
    }

    /// Has `replica` see `horizontal` chunks each way on the ground from `centre`, none of them asked for.
    fn sees_from(replica: &mut Replica, centre: ChunkPos, horizontal: u32) {
        let view = MorkViewDistance { horizontal, vertical: 0, coarse_beyond: [u32::MAX; COARSE_LEVELS] };
        replica.within = Some(Within { centre, ..within_of(view) });
    }

    /// The frame a check run would draw of `replica` from the middle of voxel `eye`.
    fn drawn_from(replica: &Replica, eye: [i32; 3]) -> MorkLightFrame {
        let eye = crate::actors::position::MorkPosition::of_voxel_centre(eye);
        MorkLightFrame { eye, settle_epoch: replica.settle_epoch(), clock_tick: 0, width: 0 }
    }

    /// Past the view distance, where nothing is held, a crown is held to what is known without the chunk: the sky as
    /// open as it can be, a carried light and a beam.
    #[test]
    fn a_crown_past_the_held_land_is_held_to_the_open_sky_carried_lights_and_beams() {
        // Over all ground: what isn't held is ground up to its column's top.
        let carried = carrier(3, 1, VoxelPos::new(13, 20, 8), 10);
        let beamed = beam_carrier(4, VoxelPos::new(9, 20, 8), [0.0; 3], 0);
        let (mut replica, pool, worker) = settled_wall_chunk(&[carried, beamed], None);
        sees_from(&mut replica, ORIGIN, 0);
        let drawn = drawn_from(&replica, [8, 10, 8]);
        let mut storage = light_check(4);
        let mut check = laid(&mut storage, 4);
        let mut judged = |at: [f64; 3], level: f32, sky: SkyLevels| {
            replica.check_light(&mut check, &drawn, &[plant_pixel(&drawn.eye, at, level)], sky, CURVE).expect("a pixel")
        };

        let far = [30.5, 40.5, 30.5];
        let noon = SkyLevels { level: 15, floor: 4 };
        let open = judged(far, 15.0, noon);
        assert_eq!((open.judged, open.plants, open.plants_unheld, open.outside), (1, 1, 1, 0));
        assert_eq!((open.lit, open.actors, open.darker), (1, 0, 0));
        assert_eq!(judged(far, 14.9, noon).darker, 1, "darker than the open sky");
        assert_eq!(judged(far, 0.0, MIDNIGHT).darker, 0, "nothing known lights it");

        // Four voxels from the carrier's eye, in the next chunk, and out of the beam.
        let beside = [17.5, 23.5, 8.5];
        let by_carried = judged(beside, 6.0, MIDNIGHT);
        assert_eq!((by_carried.plants_unheld, by_carried.carried, by_carried.darker), (1, 1, 0));
        assert_eq!(judged(beside, 5.9, MIDNIGHT).darker, 1, "darker than the carried light");

        let ahead = [9.5, 23.5, 18.5];
        let beam = beams(&replica)[0].pose.beam;
        let there = crate::actors::position::MorkPosition::of_voxel_centre([9, 23, 18]);
        let level = f32::from(beam.light_at(beam.point(&there), |_| false));
        assert!(level > 0.0, "the beam reaches the next chunk");
        let by_beam = judged(ahead, level, MIDNIGHT);
        assert_eq!((by_beam.plants_unheld, by_beam.plants_beamed, by_beam.beamed, by_beam.darker), (1, 1, 1, 0));
        let darker = judged(ahead, level - 0.1, MIDNIGHT);
        assert_eq!((darker.darker, darker.darker_plants_beamed), (1, 1), "darker than the beam");

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// The crown that first made a frame unreadable (B-X5YOHU53PHIWSSTY): 187 m off on the ground, under the measured
    /// view distance of 128 m, two chunks past it one way.
    #[test]
    fn a_crown_187_m_off_is_judged_under_the_measured_view() {
        let (mut replica, pool, worker) = settled_wall_chunk(&[], None);
        sees_from(&mut replica, ORIGIN, 128 / crate::world::coords::CHUNK_EDGE_METRES);
        let drawn = drawn_from(&replica, [8, 10, 8]);
        let mut storage = light_check(4);
        let mut check = laid(&mut storage, 4);
        let crown = |level: f32| plant_pixel(&drawn.eye, [289.0, 60.5, 255.9], level);
        let [x, _, z] = crown(15.0).seen;
        assert!((x.hypot(z) - 187.0).abs() < 0.1, "{} m off", x.hypot(z));
        let noon = SkyLevels { level: 15, floor: 4 };
        let mut judged = |level: f32| {
            let out = replica.check_light(&mut check, &drawn, &[crown(level)], noon, CURVE).expect("a pixel it reads");
            (out.judged, out.plants_unheld, out.outside, out.darker_plants)
        };
        assert_eq!(judged(15.0), (1, 1, 0, 0));
        assert_eq!(judged(14.9), (1, 1, 0, 1), "darker than the open sky");
        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// Near by, a plant is judged by the sim's light at its own point and by the beam walked there, whatever figure was
    /// drawn behind it: one a broken flashlight leaves dark fails, and one behind a wall is asked nothing.
    #[test]
    fn a_plant_in_a_beam_is_judged_at_its_own_point() {
        let beamed = beam_carrier(4, VoxelPos::new(5, 5, 2), [0.0; 3], 0);
        let (replica, pool, worker) = settled_wall_chunk(&[beamed], None);
        let drawn = drawn_from(&replica, [8, 10, 8]);
        let mut storage = light_check(4);
        let mut check = laid(&mut storage, 4);
        let mut judged = |sample| judged_at_midnight(&replica, &mut check, &drawn, &[sample]).expect("a pixel");

        let open = [7.5, 7.5, 10.5];
        let beam = beams(&replica)[0].pose.beam;
        let there = crate::actors::position::MorkPosition::of_voxel_centre([7, 7, 10]);
        let level = f32::from(beam.light_at(beam.point(&there), |_| false));
        assert!(level > 0.0, "the point is in the beam");
        let lit = judged(plant_pixel(&drawn.eye, open, level));
        assert_eq!((lit.judged, lit.plants, lit.plants_beamed, lit.plants_unheld, lit.actors), (1, 1, 1, 0, 0));
        assert_eq!(lit.darker, 0);
        let broken = plant_pixel(&drawn.eye, open, 0.0);
        let dark = judged(broken);
        assert_eq!((dark.darker, dark.darker_plants, dark.darker_plants_beamed), (1, 1, 1));
        for (actor_row, actor_bone) in [(0, 0), (7, 3)] {
            assert_eq!(judged(MorkLightSample { actor_row, actor_bone, ..broken }), judged(broken));
        }
        assert_eq!(judged(plant_pixel(&drawn.eye, [5.5, 8.5, 7.5], 0.0)).darker, 0, "behind the wall");

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// A chunk kept past the view distance is asked for its light like any other, a lamp's in it too; one missing within
    /// the view distance is a fault, a plant's pixel or not.
    #[test]
    fn a_plant_is_judged_by_what_is_held_and_never_excused_within_the_view() {
        let lamp = VoxelPos::new(8, 5, 8);
        let (mut replica, pool, worker) = settled_wall_chunk(&[], Some(lamp));
        let mut storage = light_check(4);
        let mut check = laid(&mut storage, 4);

        sees_from(&mut replica, ChunkPos::new(3, 0, 0), 1);
        assert!(!replica.within.expect("seen from there").holds(ORIGIN), "kept, though past the view distance");
        let drawn = drawn_from(&replica, [40, 10, 8]);
        let over = [8.5, 7.5, 8.5];
        let dark = judged_at_midnight(&replica, &mut check, &drawn, &[plant_pixel(&drawn.eye, over, 0.0)]).expect("ok");
        assert_eq!((dark.judged, dark.plants, dark.plants_unheld, dark.outside, dark.darker), (1, 1, 0, 0, 1));
        assert!(dark.worst > 5.0, "the lamp's light is asked of it: {}", dark.worst);
        let lit =
            judged_at_midnight(&replica, &mut check, &drawn, &[plant_pixel(&drawn.eye, over, dark.worst)]).expect("ok");
        assert_eq!((lit.plants, lit.darker), (1, 0));

        sees_from(&mut replica, ORIGIN, 1);
        let drawn = drawn_from(&replica, [8, 10, 8]);
        let missing = plant_pixel(&drawn.eye, [24.5, 8.5, 8.5], 15.0);
        let missed = judged_at_midnight(&replica, &mut check, &drawn, &[missing]).expect("ok");
        assert_eq!((missed.outside, missed.judged, missed.plants_unheld), (1, 0, 0));

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// A chunk within the view distance that the server refused as far from the player is no missing chunk, and no land
    /// past the view either: a plant's pixel in it is held to what is known without the chunk and counted by itself.
    /// Terrain's there is a fault still, as is a plant's in a chunk refused for another reason or one not answered yet.
    #[test]
    fn a_plant_in_a_chunk_refused_as_far_is_held_to_the_open_sky_and_counted_by_itself() {
        let (mut replica, pool, worker) = settled_wall_chunk(&[], None);
        sees_from(&mut replica, ORIGIN, 1);
        let beside = ChunkPos::new(1, 0, 0);
        replica.want(beside).expect("room");
        let mut storage = light_check(4);
        let mut check = laid(&mut storage, 4);
        let noon = SkyLevels { level: 15, floor: 4 };
        let mut judged = |replica: &Replica, plant: bool, level: f32| {
            let drawn = drawn_from(replica, [8, 10, 8]);
            let at = [24.5, 8.5, 8.5];
            let sample = if plant { plant_pixel(&drawn.eye, at, level) } else { pixel_at(&drawn.eye, at, level) };
            let out = replica.check_light(&mut check, &drawn, &[sample], noon, CURVE).expect("a pixel it reads");
            assert_eq!(out.settled, 1);
            assert_eq!(out.plants_unheld, 0, "it is no land past the view");
            (out.plants_refused, out.judged, out.outside, out.darker_plants)
        };
        let settled = |replica: &mut Replica, reason: Option<Refusal>| {
            if let Some(reason) = reason {
                replica.on_event(Event::Refused { pos: beside, reason });
            }
            advance_until(replica, "the refusal is answered", Replica::settled);
        };

        settled(&mut replica, None);
        assert_eq!(judged(&replica, true, 15.0), (0, 0, 1, 0), "not answered yet");
        settled(&mut replica, Some(Refusal::FarFromPlayer));
        assert_eq!(judged(&replica, true, 15.0), (1, 1, 0, 0));
        assert_eq!(judged(&replica, true, 14.9), (1, 1, 0, 1), "darker than the open sky");
        assert_eq!(judged(&replica, false, 15.0), (0, 0, 1, 0), "terrain is drawn of held chunks alone");
        settled(&mut replica, Some(Refusal::TooManyFollowed));
        assert_eq!(judged(&replica, true, 15.0), (0, 0, 1, 0), "the client goes without it for good");

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// How far out a pixel is read is counted from the eye's chunk, which is a chunk from the centre the replica follows
    /// while a border is crossed: a plant's to two chunks past the view distance and at any height, terrain's to one.
    #[test]
    fn a_plant_s_pixel_reaches_two_chunks_past_the_view_from_the_eye_s_chunk() {
        let (mut replica, pool, worker) = settled_wall_chunk(&[], None);
        sees_from(&mut replica, ORIGIN, 1);
        let mut storage = light_check(4);
        let mut check = laid(&mut storage, 4);
        let middle = |chunk: i32| f64::from(chunk * 16 + 8) + 0.5;
        for (eye, toward) in [(0, 1), (1, 1), (-1, -1)] {
            let drawn = drawn_from(&replica, [eye * 16 + 8, 10, 8]);
            let mut at = |past: i32, up: i32, plant: bool| {
                let point = [middle(eye + toward * (1 + past)), middle(up), 8.5];
                let sample = if plant { plant_pixel(&drawn.eye, point, 0.0) } else { pixel_at(&drawn.eye, point, 0.0) };
                judged_at_midnight(&replica, &mut check, &drawn, &[sample]).map(|out| (out.plants_unheld, out.outside))
            };
            assert_eq!(at(2, 0, true), Ok((1, 0)), "a crown over the chunk past the last column");
            assert_eq!(at(2, 3, true), Ok((1, 0)), "at any height");
            assert_eq!(at(3, 0, true), Err(BadSamples));
            assert_eq!(at(1, 0, false), Ok((0, 1)), "terrain is drawn of held chunks alone");
            assert_eq!(at(2, 0, false), Err(BadSamples));
        }

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// What is drawn is the replica's only while it is settled at the frame's epoch: an edit, or a
    /// carrier's step, between drawing and readback leaves the frame unjudged, never passed.
    #[test]
    fn an_edit_or_a_carriers_step_after_drawing_leaves_the_frame_unsettled() {
        let (mut replica, pool, worker, walker, drawn, beside) = settled_carrier();
        let mut storage = light_check(4);
        let mut check = laid(&mut storage, 4);
        let black = [pixel(&drawn.eye, beside, 0.0)];
        assert_eq!(judged_at_midnight(&replica, &mut check, &drawn, &black).map(|out| out.darker), Ok(1));

        let mut blocks = generated_at_origin();
        let stone = crate::content::tests_support::test_block("stone");
        let wall = VoxelPos::new(beside.x + 1, beside.y, beside.z);
        blocks[wall.index()] = bare(stone);
        let hash = crate::world::codec::chunk_hash(blocks.iter().copied());
        let index = u16::try_from(wall.index()).expect("a chunk's voxel");
        replica.hear_edit(EditEvent { pos: ORIGIN, version: 1, index, voxel: bare(stone), hash });
        assert_eq!(judged_at_midnight(&replica, &mut check, &drawn, &black), Ok(MorkLightCheck::default()));
        advance_until(&mut replica, "the edit settled", Replica::settled);
        assert_eq!(
            judged_at_midnight(&replica, &mut check, &drawn, &black),
            Ok(MorkLightCheck::default()),
            "settled again, but not as drawn"
        );

        let drawn = MorkLightFrame { settle_epoch: replica.settle_epoch(), ..drawn };
        assert_eq!(judged_at_midnight(&replica, &mut check, &drawn, &black).map(|out| out.settled), Ok(1));
        frame(
            &mut replica,
            &[carrier(3, 1, VoxelPos::new(walker.body.low.x, walker.body.low.y, walker.body.low.z + 1), 8)],
        );
        assert_eq!(judged_at_midnight(&replica, &mut check, &drawn, &black), Ok(MorkLightCheck::default()));

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// A pixel the core cannot read, or more than the check was made for, is refused.
    #[test]
    fn the_check_refuses_what_is_no_pixel_of_a_picture() {
        let (replica, pool, worker, _, drawn, beside) = settled_carrier();
        let (mut one, mut two) = (light_check(1), light_check(2));
        let (mut check, mut roomy) = (laid(&mut one, 1), laid(&mut two, 2));
        let good = pixel(&drawn.eye, beside, 7.0);
        let mut refused =
            |samples: &[MorkLightSample]| judged_at_midnight(&replica, &mut roomy, &drawn, samples) == Err(BadSamples);
        assert!(refused(&[MorkLightSample { brightness: 1.5, ..good }]));
        assert!(refused(&[MorkLightSample { brightness: -0.1, ..good }]));
        for surface in
            [0, ACTOR_SAMPLE, COARSE_SAMPLE, SLOPE_SAMPLE, SLANT_SAMPLE, SLANT_SAMPLE + 6, PLANT_SAMPLE, TRIM_SAMPLE]
        {
            assert!(refused(&[MorkLightSample { surface, brightness: 1.5, ..good }]), "{surface}");
            // Trim tells the way it faces where an actor tells its row and bone.
            let facing = if surface == TRIM_SAMPLE { [TRIM_FACING, 2 * TRIM_FACING] } else { [0; 2] };
            let sample = MorkLightSample { surface, actor_row: facing[0], actor_bone: facing[1], ..good };
            assert!(!refused(&[sample]), "{surface}");
        }
        for [actor_row, actor_bone] in [[0, 0], [2 * TRIM_FACING, 4 * TRIM_FACING], [u32::MAX; 2]] {
            let sample = MorkLightSample { surface: TRIM_SAMPLE, actor_row, actor_bone, ..good };
            assert!(refused(&[sample]), "[{actor_row}, {actor_bone}] is no direction");
        }
        for surface in
            [1, 3, SLANT_SAMPLE + 1, SLANT_SAMPLE + 7, PLANT_SAMPLE + 1, TRIM_SAMPLE + 1, TRIM_SAMPLE + 2, u32::MAX]
        {
            assert!(refused(&[MorkLightSample { surface, ..good }]), "{surface} is no stage's mark");
        }
        assert!(refused(&[MorkLightSample { brightness: f32::NAN, ..good }]));
        assert!(refused(&[MorkLightSample { seen: [f32::INFINITY, 0.0, 0.0], ..good }]));
        assert!(!refused(&[good]));
        assert!(judged_at_midnight(&replica, &mut check, &drawn, &[good, good]) == Err(BadSamples), "past its pixels");

        pool.stop();
        worker.join().expect("the worker ends");
    }

    #[test]
    fn a_light_job_done_late_is_published_only_for_the_actor_it_was_for() {
        clock::start();
        // No chunk held and no worker yet: the jobs wait in the queue, lighting open air.
        let (mut replica, pool) = replica_and_pool(&SPEC);
        let far = VoxelPos::new(100, 20, -100);
        let (a, b) = (carrier(1, 1, far, 8), carrier(2, 1, VoxelPos::new(far.x + 40, far.y, far.z), 12));
        frame(&mut replica, &[a, b]);
        replica.advance();
        assert!(replica.tables.lights[..2].iter().all(|slot| slot.job.is_some()), "both are being lit");
        // A moves on and is replaced by another given its id, and B moves on, all before a job is done.
        let moved_b = carrier(2, 1, VoxelPos::new(far.x + 41, far.y, far.z), 12);
        let a2 = carrier(1, 2, VoxelPos::new(far.x, far.y + 2, far.z), 5);
        frame(&mut replica, &[moved_b, a2]);
        replica.advance();
        assert_eq!(published(&replica), [], "nothing is published before its job is done");

        let worker = crate::workers::spawn(0, pool, &replica.shared.inbox);
        advance_until(&mut replica, "the jobs done", |replica| {
            let got = published(replica);
            got.len() == 2
                && got.iter().all(|&(id, _, carried)| {
                    carried.corner == carried_corner(if id == 1 { a2.eye } else { moved_b.eye })
                })
        });
        assert_eq!(replica.stats().jobs_orphaned, 1, "the job for the A replaced is dropped");
        let levels: Vec<_> =
            published(&replica).iter().map(|&(id, incarnation, carried)| (id, incarnation, carried.level)).collect();
        assert_eq!(levels, [(1, 2, 5), (2, 1, 12)]);
        assert_eq!(replica.actor_light(2, 1).map(|lit| lit.sky), Some(15), "open air under open sky");

        // B leaves the frame: withdrawn at once.
        frame(&mut replica, &[a2]);
        assert_eq!(published(&replica).len(), 1);
        assert_eq!(replica.actor_light(2, 1), None);

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// An item swapped while its slot's job runs is published first as the job was asked for, its
    /// level and its colour together, and then as the swap made it, by the job the swap made due.
    #[test]
    fn a_light_swapped_while_its_job_runs_is_published_as_the_job_was_asked_for() {
        clock::start();
        let (mut replica, pool) = replica_and_pool(&SPEC);
        let far = VoxelPos::new(100, 20, -100);
        let glowstick = carrier(1, 1, far, 8);
        frame(&mut replica, &[glowstick]);
        replica.advance();
        assert!(replica.tables.lights[0].job.is_some(), "being lit");
        let lamp = LitActor { level: 12, colour: [90, 160, 255], ..glowstick };
        frame(&mut replica, &[lamp]);
        replica.advance();

        let worker = crate::workers::spawn(0, pool, &replica.shared.inbox);
        let as_published =
            |replica: &Replica| published(replica).first().map(|(_, _, carried)| (carried.level, carried.colour));
        advance_until(&mut replica, "the first job done", |replica| as_published(replica).is_some());
        assert_eq!(as_published(&replica), Some((8, glowstick.colour)), "one moment's light, level and colour");
        advance_until(&mut replica, "the swap published", |replica| as_published(replica) == Some((12, lamp.colour)));

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// A carrier as `carrier` makes, wielding a cone light from the middle of its eye's voxel, or
    /// `offset` metres from there, looking at `yaw`.
    fn beam_carrier(id: u16, feet: VoxelPos, offset: [f32; 3], yaw: u16) -> LitActor {
        use crate::actors::position::MorkPosition;
        use crate::content::ConeContent;
        use crate::world::cone::Beam;
        let actor = carrier(id, 1, feet, 0);
        let eyes = MorkPosition::of_voxel_centre([actor.eye.x, actor.eye.y, actor.eye.z]).moved(offset).expect("near");
        let cone = ConeContent { half_angle_degrees: 30, range_m: 20 };
        let beam = Beam::new(cone, 15, &eyes, yaw, 0);
        LitActor { beam: Some(BeamLight { beam, colour: [255, 241, 216] }), ..actor }
    }

    fn beams(replica: &Replica) -> Vec<BeamView> {
        replica.beams().collect()
    }

    /// The beam's pose moves with its carrier's look and eye in the pump the frame is read, while its
    /// box, built by a cone job around the eye's voxel, is built anew only when the eye enters
    /// another voxel: until then the beam keeps the last eye inside the box's centre.
    #[test]
    #[allow(unsafe_code)]
    fn a_beam_turns_in_the_pump_its_frame_is_read_and_its_box_follows_the_eyes_voxel() {
        use crate::world::cone::{BEAM_BOX_WORDS, OpacityBox};
        let (mut replica, pool, worker) = drawing_the_ground(256);
        let feet = standing_place();
        let walker = beam_carrier(3, feet, [0.0; 3], 0);
        frame(&mut replica, &[walker]);
        advance_until(&mut replica, "the beam published", |replica| !beams(replica).is_empty());
        let first = beams(&replica)[0];
        assert_eq!((first.id, first.held.centre), (3, walker.eye));
        assert_eq!(first.pose, walker.beam.expect("a beam"));
        assert_eq!(published(&replica), [], "a cone light floods no grid");
        // SAFETY: a published box is whole until the next pump.
        let words = unsafe { std::slice::from_raw_parts(first.words, BEAM_BOX_WORDS) };
        let held = OpacityBox { words, centre: first.held.centre };
        // Every voxel of the chunk held, which holds the eye, is lit from the box as from the chunk.
        let beam = first.pose.beam;
        let table = crate::content::tests_support::test_shared().table();
        let slot = replica.entry_of(ORIGIN).and_then(|index| replica.tables.entries[index].resident);
        let slot = slot.expect("the chunk is held").slot;
        let opaque = |v: VoxelPos| table.opaque(replica.api.chunk_voxel(slot, v.index()).expect("held").block());
        let mut lit = 0;
        for index in 0..VOLUME {
            let v = ORIGIN.voxel(index);
            let point = beam.point(&crate::actors::position::MorkPosition::of_voxel_centre([v.x, v.y, v.z]));
            let level = beam.light_at(point, opaque);
            assert_eq!(held.light_at(&beam, point), level, "at {v:?}");
            lit += usize::from(level > 0);
        }
        assert!(lit > 0, "the beam lights some of the chunk");

        // Turning in place and moving within the voxel move the beam at once, in the same box.
        let quarter = u16::try_from(crate::movement::YAW_STEPS / 4).expect("a yaw");
        let turned = beam_carrier(3, feet, [0.1, 0.0, -0.1], quarter);
        frame(&mut replica, &[turned]);
        let now = beams(&replica)[0];
        assert_eq!((now.pose, now.held), (turned.beam.expect("a beam"), first.held));
        assert!(replica.tables.lights[0].beam.asked.is_none(), "no job was asked for");

        // A point in the open air ahead of the beam is lit; one behind is not.
        let from = crate::actors::position::MorkPosition::of_voxel_centre([walker.eye.x, walker.eye.y, walker.eye.z]);
        let ahead = from.moved(now.pose.beam.look.map(|look| look * 2.0)).expect("near");
        let behind = from.moved(now.pose.beam.look.map(|look| look * -2.0)).expect("near");
        assert!(replica.beam_lit(&ahead) && !replica.beam_lit(&behind));

        // A step into the next voxel keeps the eye inside the box until the new box is published.
        let stepped = beam_carrier(3, VoxelPos::new(feet.x + 1, feet.y, feet.z), [0.0; 3], quarter);
        frame(&mut replica, &[stepped]);
        let kept = beams(&replica)[0];
        assert_eq!(kept.held, first.held, "the box stays until the next is built");
        assert_eq!(kept.pose.beam.eye, turned.beam.expect("a beam").beam.eye, "and the last eye inside it");
        assert_eq!(kept.pose.beam.look, stepped.beam.expect("a beam").beam.look, "with the newest look");
        advance_until(&mut replica, "the step's box", |replica| beams(replica)[0].held.centre == stepped.eye);
        let moved = beams(&replica)[0];
        assert_ne!(moved.held.buffer, first.held.buffer, "built beside the one published");
        assert_eq!(moved.pose, stepped.beam.expect("a beam"), "the new box and the new eye together");

        // A step back and forth again while the back step's box is built: the beam keeps the box
        // its eye is in, never the one it left.
        frame(&mut replica, &[turned]);
        replica.advance();
        assert!(replica.tables.lights[0].beam.asked.is_some(), "the back step's box is asked for");
        frame(&mut replica, &[stepped]);
        advance_until(&mut replica, "back and settled", |replica| {
            let now = beams(replica)[0];
            assert_eq!((now.held.centre, now.pose), (stepped.eye, stepped.beam.expect("a beam")));
            replica.lights_settled()
        });

        // Put away: withdrawn at once.
        frame(&mut replica, &[LitActor { beam: None, ..stepped }]);
        assert_eq!(beams(&replica), []);
        assert!(!replica.beam_lit(&ahead), "no beam, nothing lit");
        advance_until(&mut replica, "nothing under way", Replica::lights_settled);
        assert!(replica.tables.pins.iter().all(|&pins| pins == 0), "the cone jobs are done with the chunks");
        assert!(replica.tables.columns.iter().all(|column| column.pins == 0));

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// An eye crossing a chunk's face is an eye entering another voxel like any: the beam keeps the
    /// box of the chunk's side it left, with the last eye inside it and the newest look, until the box
    /// for the chunk it entered is built, and the two are published together; the chunks the old box
    /// pinned are let go.
    #[test]
    fn a_beam_whose_eye_crosses_a_chunks_face_keeps_its_box_until_the_next_is_built() {
        let (mut replica, pool, worker) = drawing_the_ground(256);
        let feet = standing_place();
        let edge = i32::try_from(crate::world::coords::EDGE).expect("a chunk's edge is a few voxels");
        let last = VoxelPos::new(ORIGIN.voxel(0).x + edge - 1, feet.y, feet.z);
        let next = VoxelPos::new(last.x + 1, last.y, last.z);
        let (inside, across) = (beam_carrier(3, last, [0.0; 3], 0), beam_carrier(3, next, [0.0; 3], 1000));
        assert_ne!(inside.eye.chunk(), across.eye.chunk(), "the step crosses the chunk's face");
        frame(&mut replica, &[inside]);
        advance_until(&mut replica, "the beam published", |replica| !beams(replica).is_empty());
        let before = beams(&replica)[0];

        frame(&mut replica, &[across]);
        let kept = beams(&replica)[0];
        assert_eq!(kept.held, before.held, "the box stays until the next is built");
        assert_eq!(kept.pose.beam.frame, before.pose.beam.frame, "in the chunk frame it was in");
        assert_eq!(kept.pose.beam.eye, before.pose.beam.eye, "and the last eye inside it");
        assert_eq!(kept.pose.beam.look, across.beam.expect("a beam").beam.look, "with the newest look");
        advance_until(&mut replica, "the box across the face", |replica| beams(replica)[0].held.centre == across.eye);
        assert_eq!(beams(&replica)[0].pose, across.beam.expect("a beam"), "the new box and the new eye together");
        advance_until(&mut replica, "nothing under way", Replica::lights_settled);
        assert!(replica.tables.pins.iter().all(|&pins| pins == 0), "the cone jobs are done with the chunks");

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// At most `MAX_CONE_JOBS_OUT` boxes are built at once, own first even with earlier slots
    /// in the same chunk; a beam due past them waits, and a box done for an actor gone is dropped.
    #[test]
    fn a_third_beam_due_waits_while_two_cone_jobs_are_out_and_a_late_box_is_dropped() {
        use crate::session::MAX_CONE_JOBS_OUT;
        clock::start();
        // No worker yet: the jobs wait in the queue.
        let (mut replica, pool) = replica_and_pool(&SPEC);
        let far = VoxelPos::new(100, 20, -100);
        let beamers = [1, 2, 3].map(|id| beam_carrier(id, far, [0.0; 3], 0));
        replica.light_own(3);
        // The own actor is told after the other two, which hold the earlier slots.
        frame(&mut replica, &beamers[..2]);
        frame(&mut replica, &beamers);
        replica.advance();
        let out: Vec<_> = replica.lights.cones.iter().flatten().map(|out| out.light).collect();
        assert_eq!(out.len(), MAX_CONE_JOBS_OUT as usize, "{out:?}");
        assert_eq!(out, [2, 0], "the own beam beats both earlier slots");
        // The first leaves before its job is done; the light job finding the light it stood in, if
        // one was out, is dropped alike.
        let lit = u64::from(replica.tables.lights[0].job.is_some());
        frame(&mut replica, &beamers[1..]);
        let worker = crate::workers::spawn(0, pool, &replica.shared.inbox);
        advance_until(&mut replica, "the two left published", |replica| beams(replica).len() == 2);
        let ids: Vec<_> = beams(&replica).iter().map(|view| view.id).collect();
        assert_eq!(ids, [2, 3]);
        assert_eq!(replica.stats().jobs_orphaned, 1 + lit, "the box of the one gone is dropped");
        advance_until(&mut replica, "settled", Replica::lights_settled);

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// Two others' boxes hold every job there is while a long queue of meshes waits. The own box, asked for only once
    /// one of them is done, comes within a few turns all the same.
    #[test]
    fn the_own_beams_box_comes_soon_though_others_were_asked_for_first_and_many_meshes_wait() {
        clock::start();
        // No worker: the test takes the jobs. The meshes are none of the replica's, and go nowhere.
        let (mut replica, pool) = replica_and_pool(&SPEC);
        for _ in 0..500 {
            assert!(pool.submit(Task::Mesh(0)));
        }
        let far = VoxelPos::new(100, 20, -100);
        let beamers = [1, 2, 3].map(|id| beam_carrier(id, far, [0.0; 3], 0));
        replica.light_own(3);
        frame(&mut replica, &beamers[..2]);
        replica.advance();
        let asked: Vec<_> = replica.lights.cones.iter().flatten().map(|out| out.light).collect();
        assert_eq!(asked, [0, 1], "every job there is");
        frame(&mut replica, &beamers);
        replica.advance();
        let mut taken = Vec::new();
        crate::workers::by_hand(|work| {
            while !beams(&replica).iter().any(|view| view.id == 3) {
                let task = pool.take_for_test().expect("work waits");
                taken.push(task);
                assert!(taken.len() <= 5, "{taken:?}");
                if !matches!(task, Task::Mesh(_)) {
                    work(pool, &replica.shared.inbox, task);
                }
                replica.advance();
            }
        });
    }

    /// Past the own, the boxes are asked for by turns, so that a beam always due keeps none waiting.
    #[test]
    fn the_beam_whose_box_was_asked_for_longest_ago_goes_first() {
        clock::start();
        let (mut replica, pool) = replica_and_pool(&SPEC);
        let far = VoxelPos::new(100, 20, -100);
        let told = |replica: &mut Replica, step: i32| {
            let at = VoxelPos::new(far.x + step, far.y, far.z);
            frame(replica, &[1, 2, 3, 4].map(|id| beam_carrier(id, at, [0.0; 3], 0)));
            replica.advance();
            replica.lights.cones.map(|out| out.expect("both jobs are out").light)
        };
        crate::workers::by_hand(|work| {
            let mut asked = Vec::new();
            for step in 0..4 {
                asked.push(told(&mut replica, step));
                while let Some(task) = pool.take_for_test() {
                    work(pool, &replica.shared.inbox, task);
                }
            }
            assert_eq!(asked, [[0, 1], [2, 3], [0, 1], [2, 3]]);
        });
    }

    /// Lights switched on and off by turns, each new when it is asked for, keep out neither a beam that has
    /// been due longer nor one another.
    #[test]
    fn beams_just_switched_on_wait_behind_one_already_due() {
        clock::start();
        let (mut replica, pool) = replica_and_pool(&SPEC);
        let far = VoxelPos::new(100, 20, -100);
        crate::workers::by_hand(|work| {
            let mut asked = Vec::new();
            for step in 0..4 {
                let at = VoxelPos::new(far.x + step, far.y, far.z);
                // The one always due has the last slot, which no tie favours.
                let told = [1, 2, 3, 4, 5].map(|id| {
                    let actor = beam_carrier(id, at, [0.0; 3], 0);
                    let lit = id == 5 || (id <= 2) == (step % 2 == 0);
                    if lit { actor } else { LitActor { beam: None, ..actor } }
                });
                frame(&mut replica, &told);
                replica.advance();
                asked.push(replica.lights.cones.map(|out| out.expect("both jobs are out").light));
                while let Some(task) = pool.take_for_test() {
                    work(pool, &replica.shared.inbox, task);
                }
            }
            assert_eq!(asked, [[0, 1], [4, 2], [4, 0], [4, 2]]);
        });
    }

    /// Beams told by hand, on a pool without workers, at times the test gives in ms.
    struct BeamsByTheMs {
        replica: Replica,
        pool: &'static Pool,
    }

    const NONE: [u8; 0] = [];

    impl BeamsByTheMs {
        fn new() -> Self {
            clock::start();
            let (replica, pool) = replica_and_pool(&SPEC);
            Self { replica, pool }
        }

        /// The slots boxes are out for once beams `ids` are told, `step` voxels on, and a pump runs at `ms`.
        fn asked(&mut self, ids: std::ops::RangeInclusive<u16>, step: i32, ms: u64) -> Vec<u8> {
            let at = VoxelPos::new(100 + step, 20, -100);
            self.replica.light_told(ids.map(|id| beam_carrier(id, at, [0.0; 3], 0)));
            self.replica.advance_at(ms * 1_000_000);
            self.replica.lights.cones.iter().flatten().map(|out| out.light).collect()
        }

        /// Much ordinary work, none of it the replica's.
        fn queue_meshes(&self) {
            for _ in 0..beams::MUCH_WAITS {
                assert!(self.pool.submit(Task::Mesh(0)));
            }
        }

        /// Does all that is queued but the meshes, which go nowhere.
        fn work_off(&mut self) {
            crate::workers::by_hand(|work| {
                while let Some(task) = self.pool.take_for_test() {
                    if !matches!(task, Task::Mesh(_)) {
                        work(self.pool, &self.replica.shared.inbox, task);
                    }
                }
            });
        }
    }

    /// While much waits, another's drawn beam is asked for a quarter of a second after its last box and no sooner;
    /// the own at once, and a light's first box. With nothing waiting all are at once.
    #[test]
    fn anothers_beam_waits_a_quarter_second_for_its_next_box_only_while_much_work_waits() {
        let mut beams = BeamsByTheMs::new();
        beams.replica.light_own(1);
        assert_eq!(beams.asked(1..=2, 0, 1000), [0, 1], "each its first");
        beams.work_off();
        assert_eq!(beams.asked(1..=2, 0, 1001), NONE, "both drawn");

        beams.queue_meshes();
        assert_eq!(beams.asked(1..=2, 1, 1249), [0], "the own alone");
        assert_eq!(beams.asked(1..=2, 1, 1250), [0, 1]);
        beams.work_off();
        assert_eq!(beams.asked(1..=2, 1, 1251), NONE);

        assert_eq!(beams.asked(1..=2, 2, 1252), [0, 1], "nothing waits");
        beams.work_off();
        assert_eq!(beams.asked(1..=2, 2, 1253), NONE);

        beams.queue_meshes();
        assert_eq!(beams.asked(1..=3, 2, 1254), [2], "a light just switched on");
    }

    /// A beam held back is as old as it was: it comes a quarter of a second after its last box, and before one whose
    /// last is later.
    #[test]
    fn a_beam_held_back_keeps_its_place() {
        let mut beams = BeamsByTheMs::new();
        assert_eq!(beams.asked(1..=3, 0, 1000), [0, 1]);
        beams.work_off();
        assert_eq!(beams.asked(1..=3, 0, 1010), [2]);
        beams.work_off();
        beams.queue_meshes();
        assert_eq!(beams.asked(1..=3, 1, 1249), NONE);
        assert_eq!(beams.asked(1..=3, 1, 1250), [0, 1]);
        beams.work_off();
        beams.queue_meshes();
        assert_eq!(beams.asked(1..=3, 1, 1259), NONE);
        assert_eq!(beams.asked(1..=3, 1, 1260), [2]);
        beams.work_off();
        beams.queue_meshes();
        assert_eq!(beams.asked(1..=3, 2, 1300), NONE, "all three due and held back");
        assert_eq!(beams.asked(1..=3, 2, 1500), [0, 1]);
        beams.work_off();
        beams.queue_meshes();
        assert_eq!(beams.asked(1..=3, 3, 1800), [2, 0], "all three may go, the longest without a new box first");
    }

    /// What a cone job's box is given of the chunks and columns it meets: a chunk
    /// the client does not want is what the tops make it and a column it does not follow is open
    /// air, both left out; a chunk on its way, or a column followed whose tops are not yet known,
    /// keeps the job unasked; a chunk the server refused is left out like one not wanted.
    #[test]
    fn a_cone_job_waits_for_a_chunk_on_its_way_and_the_tops_of_a_followed_column_and_leaves_out_the_rest() {
        let centre = VoxelPos::new(8, 8, 8);
        let given = |replica: &Replica| {
            replica.cone_job_for(0, centre, None).map(|job| {
                let slots = |list: &[u32]| list.iter().filter(|&&slot| slot != NO_SLOT).count();
                (slots(&job.sources), slots(&job.columns))
            })
        };
        let light_every_column = |replica: &mut Replica| {
            for column in replica.tables.columns.iter_mut().filter(|column| column.life == Life::Wanted) {
                (column.topped, column.pending, column.inflight) = (true, None, false);
            }
        };

        // Nothing wanted around the eye: every chunk is what the tops make it, every column open air.
        let mut replica = replica();
        assert_eq!(given(&replica), Some((0, 0)));

        // Its columns are followed, their tops unknown; then known, with the chunk on its way; then
        // the server refuses the chunk.
        replica.want(ORIGIN).expect("room");
        assert_eq!(given(&replica), None, "the columns' tops are not yet known");
        light_every_column(&mut replica);
        assert_eq!(given(&replica), None, "the chunk is on its way");
        replica.on_event(Event::Refused { pos: ORIGIN, reason: Refusal::TooManyFollowed });
        assert_eq!(given(&replica), Some((0, NEIGHBOUR_COLUMNS)), "a chunk refused is left out, its columns are read");

        // The chunk held is read from its slot.
        let mut replica = self::replica();
        hold(&mut replica, 0, 0, &[0]);
        assert_eq!(given(&replica), None, "a followed column's tops are not yet known");
        light_every_column(&mut replica);
        assert_eq!(given(&replica), Some((1, NEIGHBOUR_COLUMNS)));
    }

    /// A chunk let go under a cone job keeps its slot until the job is done, and the session's
    /// reserve (`CONE_SLOT_RESERVE`) means streaming still has all the slots it was given: a cone
    /// job never takes a slot streaming needs.
    #[test]
    fn a_chunk_let_go_under_a_cone_job_keeps_its_slot_but_re_wielding_cannot_keep_the_stale_box() {
        use crate::session::CONE_SLOT_RESERVE;
        let (mut replica, pool, worker) = drawing_the_ground(256);
        let streaming = (SPEC.resident_chunks + SPEC.spare_slots) as usize;
        assert_eq!(replica.tables.free_slots.len() + 1, streaming + CONE_SLOT_RESERVE as usize, "one chunk held");
        let slot = replica.entry_of(ORIGIN).and_then(|index| replica.tables.entries[index].resident);
        let slot = slot.expect("the chunk is held").slot;
        let before = replica.tables.pins[slot as usize];
        let actor = beam_carrier(3, standing_place(), [0.0; 3], 0);
        frame(&mut replica, &[actor]);
        // The job is out until a pump takes its completion, whatever the worker does meanwhile.
        advance_until(&mut replica, "a cone job asked for", |replica| replica.cone_out(0).is_some());
        // The actor's own light job may read it too: the cone job's is the pin beyond that one.
        let light_job = u16::from(replica.tables.lights[0].job.is_some());
        assert_eq!(replica.tables.pins[slot as usize], before + 1 + light_job, "the cone job reads the chunk");

        // The chunk leaves while the beam is away. Re-wield in the same voxel before delivery.
        frame(&mut replica, &[LitActor { beam: None, ..actor }]);
        replica.unwant(ORIGIN).expect("queue room");
        frame(&mut replica, &[actor]);
        assert!(replica.tables.retired[slot as usize], "the slot is kept until the job is done");
        assert!(replica.tables.free_slots.len() >= streaming, "and streaming has the slots it was given");
        advance_until(&mut replica, "the old box dropped", |replica| {
            assert_eq!(beams(replica), [], "never publish the box that still sees the chunk");
            assert!(!replica.beams_settled());
            replica.stats().jobs_orphaned != 0
        });
        advance_until(&mut replica, "the replacement box", Replica::lights_settled);
        assert_eq!(beams(&replica)[0].held.centre, actor.eye);
        advance_until(&mut replica, "the slot given back", |replica| replica.tables.pins[slot as usize] == 0);
        assert!(!replica.tables.retired[slot as usize]);
        assert_eq!(replica.tables.free_slots.len(), streaming + CONE_SLOT_RESERVE as usize, "given back");

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// The worst case the reserve is declared for: every cone job that may be out reads a whole box of
    /// chunks, streaming lets all of them go and wants as many others, and each of those finds a slot,
    /// the ones under the jobs staying taken until the jobs are done.
    #[test]
    fn streaming_replacing_every_chunk_under_every_cone_job_still_finds_its_slots() {
        use crate::session::{CONE_SLOT_RESERVE, MAX_CONE_JOBS_OUT};
        use crate::world::cone::BEAM_BOX_CHUNKS;
        let under_jobs = (MAX_CONE_JOBS_OUT as usize) * BEAM_BOX_CHUNKS;
        let spec = MorkSessionSpec { resident_chunks: 800, spare_slots: 1, columns: 100, ..SPEC };
        assert!(spec.resident_chunks as usize >= under_jobs, "streaming holds every chunk under the jobs");
        let (mut replica, pool) = replica_and_pool(&spec);
        let streaming = (spec.resident_chunks + spec.spare_slots) as usize;
        let held: Vec<u32> = (0..streaming).map(|_| replica.tables.free_slots.pop().expect("a slot")).collect();
        assert_eq!(replica.tables.free_slots.len(), CONE_SLOT_RESERVE as usize, "only the reserve is left");
        for &slot in &held[..under_jobs] {
            replica.tables.pins[slot as usize] += 1; // a cone job reads it
            replica.retire(slot);
            assert!(replica.tables.retired[slot as usize], "the slot is kept until the job is done");
        }
        let wanted = (0..under_jobs).filter_map(|_| replica.tables.free_slots.pop()).count();
        assert_eq!(wanted, under_jobs, "every chunk that replaces one under a job finds a slot");
        pool.stop();
    }

    /// `count` carriers spread along x from `far`, with ids from `first`.
    fn crowd(first: u16, count: u32, far: VoxelPos) -> Vec<LitActor> {
        (0..count)
            .map(|n| {
                let n = i32::try_from(n).expect("few");
                carrier(first + u16::try_from(n).expect("few"), 1, VoxelPos::new(far.x + 3 * n, far.y, far.z), 8)
            })
            .collect()
    }

    #[test]
    fn jobs_done_out_of_order_each_publish_their_own_actor_s_light() {
        clock::start();
        let (mut replica, pool) = replica_and_pool(&SPEC);
        let far = VoxelPos::new(100, 20, -100);
        let (a, b) = (carrier(1, 1, far, 8), carrier(2, 1, VoxelPos::new(far.x + 40, far.y, far.z), 12));
        frame(&mut replica, &[a, b]);
        replica.advance();
        let worker = crate::workers::spawn(0, pool, &replica.shared.inbox);
        let guard = HangGuard::start();
        while !pool.is_quiet() {
            guard.check("the jobs to be done");
            std::thread::sleep(std::time::Duration::from_millis(1)); // wall: pace
        }
        // Taken back as a pump would, but the later first.
        let done: Vec<_> = std::iter::from_fn(|| pool.next_done()).collect();
        let [Task::Light(first), Task::Light(second)] = done[..] else { panic!("two light jobs, not {done:?}") };
        replica.complete_light(second);
        assert_eq!(replica.light_changes().0, 1, "one change a job");
        assert_eq!(published(&replica).len(), 1);
        replica.complete_light(first);
        let got: Vec<_> =
            published(&replica).iter().map(|&(id, _, carried)| (id, carried.level, carried.corner)).collect();
        assert_eq!(got, [(1, 8, carried_corner(a.eye)), (2, 12, carried_corner(b.eye))]);
        assert_eq!(replica.light_changes(), (2, 0b11));
        assert!(replica.tables.columns.iter().all(|column| column.pins == 0), "both gave back what they pinned");

        pool.stop();
        worker.join().expect("the worker ends");
    }

    #[test]
    fn a_full_frame_lights_every_actor_and_the_next_full_frame_takes_the_slots_of_those_gone() {
        clock::start();
        let (mut replica, pool) = replica_and_pool(&SPEC);
        let worker = crate::workers::spawn(0, pool, &replica.shared.inbox);
        let far = VoxelPos::new(100, 20, -100);
        let everyone = |replica: &Replica, first: u16| {
            let got = published(replica);
            got.len() == LIGHT_SLOTS as usize && got.iter().all(|&(id, _, _)| (first..first + 40).contains(&id))
        };

        // As many actors as a frame can tell of, each with a slot; one past the count is not told of.
        let full = crowd(10, LIGHT_SLOTS, far);
        frame(&mut replica, &full);
        advance_until(&mut replica, "every slot lit", |replica| everyone(replica, 10));
        drawn_merged(&replica, Some(7));
        // A row as walkers stand, 4 voxels apart, one gone 2 further: two grids, grown from its ends,
        // each centred on what it lights; a light of another colour among them, and a dark one, alone.
        let glow = |x: i32, level: u8, colour: [u8; 3]| {
            Some(Carried { buffer: 0, corner: VoxelPos::new(x, 0, 0), level, colour })
        };
        let green = [0, 255, 0];
        let mut row = [None; LIGHT_SLOTS as usize];
        row[..9].copy_from_slice(&[
            glow(20, 8, green),
            glow(0, 8, green),
            glow(4, 8, green),
            glow(8, 8, green),
            glow(12, 8, green),
            glow(16, 8, green),
            glow(26, 8, green),
            glow(2, 8, [255, 128, 0]),
            glow(3, 0, green),
        ]);
        let groups = lights::merged_groups(&row);
        assert_eq!((groups.merges[6], groups.corners[6]), (0b11_0001, Some(VoxelPos::new(19, 0, 0))));
        assert_eq!((groups.merges[3], groups.corners[3]), (0b110, Some(VoxelPos::new(4, 0, 0))));
        assert_eq!(groups.merges.iter().filter(|&&merges| merges != 0).count(), 2, "{groups:?}");
        assert_eq!(&groups.drawn_by[..9], &[Some(6), Some(3), Some(3), None, Some(6), Some(6), None, None, None]);
        // One more actor than the slots, the nearest the eye holds a slot or none: the others take the fallback.
        let over: Vec<_> = full.iter().copied().chain([carrier(99, 1, far, 8)]).collect();
        frame(&mut replica, &over);
        assert!(
            replica.tables.lights.iter().all(|slot| slot.actor.is_some_and(|held| held.id != 99)),
            "an actor no nearer than those that hold the slots takes none"
        );

        // The next frame is as full, of others: each takes the slot of one gone.
        let others = crowd(100, LIGHT_SLOTS, VoxelPos::new(far.x, far.y + 3, far.z));
        frame(&mut replica, &others);
        assert!(
            full.iter().all(|actor| replica.actor_light(actor.id, actor.incarnation).is_none()),
            "those gone are withdrawn"
        );
        advance_until(&mut replica, "every slot lit anew", |replica| everyone(replica, 100));
        drawn_merged(&replica, None);

        // The session ends with jobs under way: it is given back once they are done.
        let moved: Vec<_> = others.iter().map(|&actor| LitActor { level: 9, ..actor }).collect();
        frame(&mut replica, &moved);
        replica.advance();
        replica.begin_end();
        advance_until(&mut replica, "the session given back", |replica| replica.pool.is_quiet());
        assert!(replica.finish_end());

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// What the client draws of a crowd of one colour three voxels apart, as `crowd` spreads them, once
    /// all are published (D-DM4OXZNMGQ7R2LQA): each light is drawn once, alone or in
    /// the one merged grid that holds it, and a merged grid is the brightest of its lights' grids voxel
    /// by voxel and their pooled copies: at each voxel what the lights drawn apart give, though not
    /// what a face interpolates between voxels, which B-63OB62Q6TRLYZ7JJ's test is to sample.
    /// A grid holds at most five of the row's lights, whose lit voxels span 12 + 15 of its 29, and so
    /// `grids`, when said, is how many are drawn: the row in slot order is drawn as six of five and
    /// the last alone.
    #[allow(unsafe_code)]
    fn drawn_merged(replica: &Replica, grids: Option<usize>) {
        use crate::world::light::{CARRIED_LIGHT_BYTES, pack};
        let apart: Vec<_> = replica.light_slots().collect();
        let drawn: Vec<_> = replica.drawn_lights().collect();
        assert!(drawn.len() < apart.len(), "lights drawn merged");
        if let Some(grids) = grids {
            assert_eq!(drawn.len(), grids, "the row drawn five lights to a grid, and the last alone: {drawn:?}");
        }
        let mut held = 0u64;
        for view in &drawn {
            let members = view.merges | 1 << view.slot;
            assert_eq!(held & members, 0, "a light drawn twice: {drawn:?}");
            held |= members;
            if view.merges == 0 {
                assert_eq!(view.bytes, apart.iter().find(|own| own.slot == view.slot).expect("published").bytes);
                continue;
            }
            assert_eq!(view.carried.buffer, crate::session::MERGED_BUFFER);
            let corner = view.carried.corner;
            let mut expected = vec![0u8; CARRIED_LIGHT_BYTES];
            let brightest = |x: usize, y: usize, z: usize| {
                let [x, y, z] = [x, y, z].map(|c| i32::try_from(c).expect("a few voxels"));
                let at = VoxelPos::new(corner.x + x, corner.y + y, corner.z + z);
                let members = apart.iter().filter(|own| members & 1 << own.slot != 0);
                members.map(|own| grid_at(own, at)).max().expect("members")
            };
            pack(corner, brightest, &mut expected);
            // SAFETY: a published light's bytes are whole until the next pump.
            let bytes = unsafe { std::slice::from_raw_parts(view.bytes, CARRIED_LIGHT_BYTES) };
            assert!(bytes == expected.as_slice(), "slot {}'s merged grid is the brightest of its lights'", view.slot);
        }
        assert_eq!(held, apart.iter().fold(0, |mask, own| mask | 1 << own.slot), "every light drawn");
    }

    /// Two lights drawn as one: the merged bytes hold the brighter of theirs at every voxel, however the
    /// merged grid's corner and theirs lie to the world's blocks. Every light is dark past the merged
    /// grid, as `Lit::with` has it.
    #[test]
    fn a_merged_grid_is_the_brightest_of_its_lights_voxel_by_voxel() {
        use crate::replica::lights::merge_grid;
        use crate::world::light::{CARRIED_GRID_SIDE, CARRIED_LIGHT_BYTES, carried_level, pack, pool};
        let side = i32::try_from(CARRIED_GRID_SIDE).expect("a few voxels");
        let offset = |a: VoxelPos, by: [i32; 3]| VoxelPos::new(a.x + by[0], a.y + by[1], a.z + by[2]);
        let within = |a: VoxelPos, by: [usize; 3]| offset(a, by.map(|c| i32::try_from(c).expect("a few voxels")));
        let corners = [VoxelPos::new(-9, 4, 17), VoxelPos::new(6, -11, -20)];
        let offsets = [[0, 0, 0], [1, -2, 3], [-3, 5, -4], [-8, 7, 1], [2, 2, -6], [-28, 0, 9]];
        for corner in corners {
            // The level light `n` gives voxel `at`: any, but nothing past the merged grid.
            let level = |salt: i32, at: VoxelPos| {
                let inside = |c: i32, low: i32| (low..low + side).contains(&c);
                let shown = inside(at.x, corner.x) && inside(at.y, corner.y) && inside(at.z, corner.z);
                let hash = (at.x ^ (at.y << 5) ^ (at.z << 10) ^ salt).wrapping_mul(0x1e37_79b1).cast_unsigned();
                if shown { (hash >> 20 & 15) as u8 } else { 0 }
            };
            let lights: Vec<_> = (0..)
                .step_by(77)
                .zip(offsets)
                .map(|(salt, by)| {
                    let at = offset(corner, by);
                    let mut bytes = vec![0; CARRIED_LIGHT_BYTES];
                    let of = |x: usize, y: usize, z: usize| level(salt, within(at, [x, y, z]));
                    pack(at, of, &mut bytes);
                    (at, bytes)
                })
                .collect();
            for (a, b) in (0..lights.len()).flat_map(|a| (0..a).map(move |b| (a, b))) {
                let mut merged = vec![0; CARRIED_LIGHT_BYTES];
                for (at, bytes) in [&lights[a], &lights[b]] {
                    merge_grid(&mut merged, corner, bytes, *at);
                }
                pool(corner, &mut merged);
                let mut expected = vec![0; CARRIED_LIGHT_BYTES];
                let brightest = |x: usize, y: usize, z: usize| {
                    let at = within(corner, [x, y, z]);
                    carried_level(&lights[a].1, lights[a].0, at).max(carried_level(&lights[b].1, lights[b].0, at))
                };
                pack(corner, brightest, &mut expected);
                assert!(merged == expected, "lights {a} and {b} merged at {corner:?}");
            }
        }
    }

    /// How many slots have a job under way.
    fn jobs_out(replica: &Replica) -> usize {
        replica.tables.lights.iter().filter(|slot| slot.job.is_some()).count()
    }

    /// The ids of the actors that hold a light slot, ascending.
    fn holders(replica: &Replica) -> Vec<u16> {
        let mut ids: Vec<u16> =
            replica.tables.lights.iter().filter_map(|slot| slot.actor.map(|actor| actor.id)).collect();
        ids.sort_unstable();
        ids
    }

    /// A told set's light slots, with no worker: only who holds a slot is asked.
    fn membership_replica() -> (Replica, &'static crate::workers::Pool) {
        clock::start();
        replica_and_pool(&SPEC)
    }

    /// The id each slot is held by, by slot.
    fn slot_ids(replica: &Replica) -> Vec<Option<u16>> {
        replica.tables.lights.iter().map(|slot| slot.actor.map(|actor| actor.id)).collect()
    }

    /// The held actor of `id`, if one.
    fn held_of(replica: &Replica, id: u16) -> Option<LitActor> {
        replica.tables.lights.iter().filter_map(|slot| slot.actor).find(|held| held.id == id)
    }

    #[test]
    fn a_light_is_held_while_the_told_set_names_the_actor_and_not_longer() {
        let (mut replica, pool) = membership_replica();
        let far = VoxelPos::new(100, 20, -100);
        let [a, b] = [1, 2].map(|id| carrier(id, 1, VoxelPos::new(far.x + 3 * i32::from(id), far.y, far.z), 8));
        frame(&mut replica, &[a, b]);
        let slot_of_b = slot_ids(&replica).iter().position(|&held| held == Some(2));
        // The set goes on without a: it is withdrawn, and b, said nothing of anew, keeps its slot.
        frame(&mut replica, &[b]);
        assert_eq!(holders(&replica), [2], "a left the set");
        assert_eq!(slot_ids(&replica).iter().position(|&held| held == Some(2)), slot_of_b);
        // The set as the parts of its ticks make it, in whatever order: the same holders.
        frame(&mut replica, &[a, b]);
        frame(&mut replica, &[b, a]);
        assert_eq!(holders(&replica), [1, 2]);
        // Replacement: another actor of the id takes the slot of the one let go.
        frame(&mut replica, &[carrier(5, 1, far, 8)]);
        frame(&mut replica, &[carrier(5, 2, far, 6)]);
        assert_eq!(held_of(&replica, 5).map(|held| (held.incarnation, held.level)), Some((2, 6)));
        // An actor the client cannot light is no candidate, and withdraws what it held.
        frame(&mut replica, &[carrier(5, 2, far, MAX_LIGHT + 1)]);
        assert!(holders(&replica).is_empty(), "a level past the brightest is not lit");
        frame(&mut replica, &[]);
        assert_eq!(holders(&replica), Vec::<u16>::new(), "nothing told, nothing held");
        pool.stop();
    }

    /// The actors of `ids`, three voxels apart along a row from `far`, by id.
    fn row(far: VoxelPos, ids: impl IntoIterator<Item = u16>) -> Vec<LitActor> {
        ids.into_iter().map(|id| carrier(id, 1, VoxelPos::new(far.x + 3 * i32::from(id), far.y, far.z), 8)).collect()
    }

    #[test]
    fn slot_pressure_gives_the_slots_to_the_nearest_the_eye_and_never_panics() {
        let (mut replica, pool) = membership_replica();
        let far = VoxelPos::new(100, 20, -100);
        let slots = u16::try_from(LIGHT_SLOTS).expect("few");
        // Twice the slots' worth of actors told, the farthest first, and the player's own, 0, nearest the row's start.
        let told_but = |gone: &[u16]| row(far, (0..=2 * slots).rev().filter(|id| !gone.contains(id)));
        replica.light_own(0);
        frame(&mut replica, &told_but(&[]));
        assert_eq!(holders(&replica), (0..slots).collect::<Vec<_>>(), "the nearest the eye hold every slot, own first");

        // A departure: the nearest actor of the set without a slot, said nothing of since, takes it; none other moves.
        let kept = slot_ids(&replica);
        frame(&mut replica, &told_but(&[2]));
        let expected: Vec<u16> = (0..=slots).filter(|&id| id != 2).collect();
        assert_eq!(holders(&replica), expected, "{slots} fills the slot of 2");
        let after = slot_ids(&replica);
        assert!(
            (0..kept.len()).all(|slot| kept[slot] == after[slot] || kept[slot] == Some(2)),
            "the others keep their slots: {kept:?} became {after:?}"
        );

        // A holder moves away: a silent actor takes its slot, and none other moves.
        frame(&mut replica, &told_but(&[]));
        let kept = slot_ids(&replica);
        let mut moved = told_but(&[]);
        moved.retain(|actor| actor.id != 5);
        moved.extend(row(VoxelPos::new(far.x + 9_000, far.y, far.z), [5]));
        frame(&mut replica, &moved);
        let expected: Vec<u16> = (0..=slots).filter(|&id| id != 5).collect();
        assert_eq!(holders(&replica), expected, "{slots} fills the slot of 5, moved away");
        let after = slot_ids(&replica);
        assert!((0..kept.len()).all(|slot| kept[slot] == after[slot] || kept[slot] == Some(5)));

        // The eye moves, to the far end of the row: the nearest to it hold the slots, and the player's own first.
        let mut turned = row(far, (1..=2 * slots).rev());
        turned.extend(row(far, [2 * slots]).into_iter().map(|actor| LitActor { id: 0, ..actor }));
        frame(&mut replica, &turned);
        let expected: Vec<u16> = std::iter::once(0).chain(slots + 2..=2 * slots).collect();
        assert_eq!(holders(&replica), expected, "own, and those nearest its new eye");
        pool.stop();
    }

    #[test]
    fn equals_are_told_apart_by_actor_id_whatever_the_order_the_set_came_in() {
        let far = VoxelPos::new(100, 20, -100);
        let slots = u16::try_from(LIGHT_SLOTS).expect("few");
        // The player, and the slots' worth but two nearer, then two equally far on either side of the eye.
        let mut set = row(far, 0..slots - 1);
        set.extend([101, 100].map(|id| {
            let side = if id == 100 { -1 } else { 1 };
            carrier(id, 1, VoxelPos::new(far.x + side * 1_000, far.y, far.z), 8)
        }));
        let holders_with = |set: &[LitActor]| {
            let (mut replica, pool) = membership_replica();
            replica.light_own(0);
            frame(&mut replica, set);
            pool.stop();
            (holders(&replica), slot_ids(&replica))
        };
        let (ids, slot_ids_asc) = holders_with(&set);
        assert!(ids.contains(&100) && !ids.contains(&101), "{ids:?}: the lower id wins the last slot");
        let reversed: Vec<_> = set.iter().rev().copied().collect();
        assert_eq!(holders_with(&reversed), (ids, slot_ids_asc), "the same slots, whichever way the parts came");
    }

    #[test]
    fn a_distance_across_the_world_is_measured_without_overflow() {
        let far =
            |x: i32| LitActor { eye: VoxelPos::new(x, i32::MAX, i32::MAX), ..carrier(1, 1, VoxelPos::new(0, 0, 0), 8) };
        let eye = Some(VoxelPos::new(i32::MIN, i32::MIN, i32::MIN));
        let (across, near) = (lights::Rank::of(&far(i32::MAX), 0, eye), lights::Rank::of(&far(i32::MIN), 0, eye));
        assert!(near < across, "opposite edges of the world are the farthest apart");
        assert!(across.distance > u128::from(u64::MAX), "and past what 64 bits hold of the squares");
    }

    #[test]
    fn a_carried_light_put_away_and_taken_out_in_later_parts_is_withdrawn_and_published_again() {
        let (mut replica, pool, worker) = drawing_the_ground(256);
        let walker = carrier(3, 1, standing_place(), 8);
        frame(&mut replica, &[walker]);
        advance_until(&mut replica, "the light published", |replica| !published(replica).is_empty());
        // A tick of the set that says the same of the carrier leaves its light be.
        frame(&mut replica, &[walker]);
        assert_eq!(published(&replica).len(), 1, "a tick silent of the carrier keeps its light");
        // Put away in one tick, taken out in the next.
        frame(&mut replica, &[LitActor { level: 0, ..walker }]);
        assert_eq!(published(&replica), [], "put away: withdrawn at once");
        assert!(replica.actor_light(3, 1).is_some(), "the actor keeps its slot and the light it stands in");
        frame(&mut replica, &[walker]);
        advance_until(&mut replica, "the light published again", |replica| published(replica).len() == 1);
        pool.stop();
        worker.join().expect("the worker ends");
    }

    #[test]
    fn an_actor_new_to_a_full_frame_takes_the_slot_of_the_one_gone_and_moves_no_other() {
        clock::start();
        let (mut replica, pool) = replica_and_pool(&SPEC);
        let worker = crate::workers::spawn(0, pool, &replica.shared.inbox);
        let far = VoxelPos::new(100, 20, -100);
        let full = crowd(10, LIGHT_SLOTS, far);
        frame(&mut replica, &full);
        advance_until(&mut replica, "every slot lit", |replica| {
            published(replica).len() == LIGHT_SLOTS as usize && jobs_out(replica) == 0
        });
        let before = published(&replica);
        let (changes, _) = replica.light_changes();

        // The same frame but for the last, gone, and one new at its front.
        let newcomer = carrier(99, 1, VoxelPos::new(far.x, far.y + 3, far.z), 8);
        let mut next = vec![newcomer];
        next.extend_from_slice(&full[..full.len() - 1]);
        frame(&mut replica, &next);
        let last = full[full.len() - 1].id;
        let after = published(&replica);
        assert_eq!(
            after,
            before.iter().copied().filter(|&(id, _, _)| id != last).collect::<Vec<_>>(),
            "none other moved"
        );
        assert_eq!(replica.light_changes().0, changes + 1, "the one gone withdrawn, and no other");
        replica.advance();
        assert_eq!(jobs_out(&replica), 1, "one job, for the new actor");
        advance_until(&mut replica, "the new actor lit", |replica| {
            published(replica).iter().any(|&(id, _, _)| id == 99)
        });
        assert_eq!(published(&replica).len(), LIGHT_SLOTS as usize);

        // A level past the brightest is no actor to light: a worker would refuse its light.
        let too_bright = next.iter().copied().chain([carrier(98, 1, far, MAX_LIGHT + 1)]).collect::<Vec<_>>();
        frame(&mut replica, &too_bright);
        assert!(replica.actor_light(98, 1).is_none(), "level {} is not lit", MAX_LIGHT + 1);
        assert_eq!(published(&replica).len(), LIGHT_SLOTS as usize, "a word of one actor withdraws no other");

        pool.stop();
        worker.join().expect("the worker ends");
    }

    #[test]
    fn a_job_done_for_an_actor_that_left_and_came_back_is_not_published() {
        clock::start();
        let (mut replica, pool) = replica_and_pool(&SPEC);
        let worker = crate::workers::spawn(0, pool, &replica.shared.inbox);
        let walker = carrier(5, 1, VoxelPos::new(100, 20, -100), 8);
        frame(&mut replica, &[walker]);
        replica.advance();
        assert_eq!(jobs_out(&replica), 1);
        // Done by the worker, its completion not yet taken.
        let guard = HangGuard::start();
        while !pool.is_quiet() {
            guard.check("the job to be done");
            std::thread::sleep(std::time::Duration::from_millis(1)); // wall: pace
        }
        // Gone and back, into the same slot, before the completion is taken.
        frame(&mut replica, &[]);
        let back = LitActor { eye: VoxelPos::new(walker.eye.x, walker.eye.y - 1, walker.eye.z), ..walker };
        frame(&mut replica, &[back]);
        let orphaned = replica.stats().jobs_orphaned;
        replica.advance();
        assert_eq!(replica.stats().jobs_orphaned, orphaned + 1, "the job was for its stay before");
        advance_until(&mut replica, "lit for its stay now", |replica| !published(replica).is_empty());
        let view = replica.light_slots().next().expect("published");
        assert_eq!(view.carried.corner, carried_corner(back.eye), "lit where it is now");

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// What a light job costs a worker, on its thread's CPU (the `lighting` histogram), over a
    /// carrier stepping to and fro on the ground at the origin: with its light, then with none,
    /// which lights the box for the actor light alone. A local figure: the reference machine's is
    /// glow-draw's perf line. `cargo test --release -p mork-core --lib -- --ignored light_job_cost`.
    #[test]
    #[ignore = "a measurement, run by name"]
    fn light_job_cost() {
        const STEPS: usize = 400;
        let (mut replica, pool, worker) = drawing_the_ground(256);
        let feet = standing_place();
        for level in [8, 0] {
            pool.clear_timings();
            for step in 0..STEPS {
                let walker = carrier(3, 1, VoxelPos::new(feet.x + [0, 1, 2, 1][step % 4], feet.y, feet.z), level);
                frame(&mut replica, &[walker]);
                let changes = replica.light_changes().0;
                advance_until(&mut replica, "the step lit", |replica| {
                    replica.tables.lights[0].job.is_none() && !replica.tables.lights[0].due
                });
                assert!(level == 0 || replica.light_changes().0 > changes, "published");
            }
            println!("light job, level {level}, {STEPS} steps [thread cpu]: {}", pool.jobs().lighting.summary());
        }
        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// The API thread's side of the light slots allocates nothing (D-PSG42SGCEEZ762OS): a carrier
    /// stepping to and fro relit at every step, a chunk loaded into its box and let go, the
    /// carrier leaving, and the session's release, with every worker's completion taken back.
    /// What the job itself does on the worker is `world::light`'s test of the box.
    #[test]
    fn the_light_slots_allocate_nothing_across_steady_pumps_a_load_and_a_release() {
        let (mut replica, pool, worker) = drawing_the_ground(256);
        let feet = standing_place();
        let at = |dx: i32| carrier(3, 1, VoxelPos::new(feet.x + dx, feet.y, feet.z), 8);
        frame(&mut replica, &[at(0)]);
        advance_until(&mut replica, "the light published", |replica| replica.light_slots().next().is_some());
        let above = ChunkPos::new(ORIGIN.x, ORIGIN.y + 1, ORIGIN.z);
        let mut blocks = crate::world::chunk::air();
        let worldgen = crate::content::tests_support::test_shared().worldgen();
        crate::world::worldgen::Generator::new().generate_chunk(&worldgen, 1, above, &mut blocks);
        let untouched = ChunkState { version: 0, hash: crate::world::codec::chunk_hash(blocks.iter().copied()) };

        let before = thread_allocations();
        let lit_at = |replica: &Replica, eye: VoxelPos| {
            replica.light_slots().next().is_some_and(|view| view.carried.corner == carried_corner(eye))
        };
        let relit = replica.light_changes().0;
        for step in 1..=12 {
            let walker = at([0, 1, 2, 1][step % 4]);
            frame(&mut replica, &[walker]);
            advance_until(&mut replica, "the step published", |replica| lit_at(replica, walker.eye));
            assert!(replica.light_slots_taken(replica.light_changes().0));
        }
        assert!(replica.light_changes().0 >= relit + 12, "relit at every step");

        // A chunk loaded in its box, then let go: relit at each, as it steps on.
        replica.want(above).expect("room");
        replica.on_event(Event::ChunkState { pos: above, state: untouched, parcel: None });
        advance_until(&mut replica, "the chunk above meshed", |replica| replica.mesh_version(above) == Some(0));
        let loaded = replica.light_changes().0;
        frame(&mut replica, &[at(1)]);
        advance_until(&mut replica, "relit with it", |replica| replica.light_changes().0 > loaded);
        replica.unwant(above).expect("held");
        frame(&mut replica, &[at(2)]);
        advance_until(&mut replica, "relit without it", |replica| lit_at(replica, at(2).eye));

        // The carrier leaves, and the session ends with a job under way.
        frame(&mut replica, &[at(0)]);
        frame(&mut replica, &[]);
        replica.advance();
        replica.begin_end();
        advance_until(&mut replica, "the session given back", |replica| replica.pool.is_quiet());
        assert!(replica.finish_end());
        let allocations = thread_allocations() - before;
        assert_eq!(allocations, 0, "the API thread allocated");

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// A chunk with predicted entries builds one shown slot via `JobKind::Overlay`, its own mesh
    /// and its neighbour's mesh read that shown slot (never the resident slot), `Replica::settled`
    /// stays false while it is in use, collision keeps reading the resident slot, and once entries
    /// clear with landed version V the shown slot is released only after a resident mesh at >= V
    /// is drawn (with zero API-thread heap allocations).
    #[test]
    fn a_shown_slot_is_built_read_by_chunk_and_neighbour_meshes_keeps_settled_false_and_releases_after_landed_mesh() {
        clock::start();
        let spec = MorkSessionSpec { mesh_pages: 256, predicted_slots: 2, ..SPEC };
        let (mut replica, pool) = replica_and_pool(&spec);
        let worker = crate::workers::spawn(0, pool, &replica.shared.inbox);

        let neighbour_pos = ChunkPos::new(1, 0, 0);
        let mut origin_blocks = generated_at_origin();
        let mut neighbour_blocks = crate::world::chunk::air();
        let worldgen = crate::content::tests_support::test_shared().worldgen();
        crate::world::worldgen::Generator::new().generate_chunk(&worldgen, 1, neighbour_pos, &mut neighbour_blocks);
        let hash = |blocks: &Blocks| crate::world::codec::chunk_hash(blocks.iter().copied());
        let origin_state = ChunkState { version: 0, hash: hash(&origin_blocks) };
        let neighbour_state = ChunkState { version: 0, hash: hash(&neighbour_blocks) };

        replica.want(ORIGIN).expect("room");
        replica.want(neighbour_pos).expect("room");
        replica.on_event(Event::ChunkState { pos: ORIGIN, state: origin_state, parcel: None });
        replica.on_event(Event::ChunkState { pos: neighbour_pos, state: neighbour_state, parcel: None });
        for x in -1..=2 {
            for z in -1..=1 {
                let col = ColumnPos::new(x, z);
                if replica.column_index(col).is_some() {
                    let heights = [SEEDED; AREA];
                    let mut bytes = Vec::new();
                    encode_heights(&heights, &mut bytes);
                    let parcel = replica.shared.inbox.put(&bytes).expect("a free buffer");
                    replica.on_event(Event::ColumnState {
                        column: col,
                        state: state_of(0, &heights),
                        parcel: Some(parcel),
                    });
                }
            }
        }
        advance_until(&mut replica, "both chunks meshed and settled", |r| {
            r.mesh_version(ORIGIN) == Some(0) && r.mesh_version(neighbour_pos) == Some(0) && r.settled()
        });

        let target = VoxelPos::new(15, 4, 4);
        let old_block = origin_blocks[target.index()];
        let new_block = other(old_block);
        let voxel = OverlayVoxel { index: u16::try_from(target.index()).expect("u16"), voxel: new_block };

        let before_allocs = thread_allocations();
        // Sync predicted overlay on ORIGIN: allocates 1 shown slot and starts JobKind::Overlay.
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[voxel], 0);
        replica.finish_overlay_sync();
        assert_eq!(replica.shown_slots_in_use(), 1, "shown slot taken at send");
        assert_eq!(replica.shown_slots_high_water(), 1);
        assert!(!replica.settled(), "settled is false while shown slot is in use");

        // Wait until the shown mesh is drawn for ORIGIN and its neighbour.
        advance_until(&mut replica, "shown slot built and meshed", |r| {
            let checks = r.drawn_checks();
            checks.shown_meshes_drawn >= 1 && r.is_at_rest()
        });
        assert!(!replica.settled(), "settled stays false even at rest while shown slot is drawn");
        assert_eq!(replica.mesh_version(ORIGIN), None, "shown-slot mesh is not a resident version");
        assert_eq!(replica.collision(target), Collision::Voxel(old_block), "collision keeps reading the resident slot");
        // Verify the drawn mesh of both ORIGIN and neighbour_pos read ORIGIN's shown slot as source.
        let origin_idx = replica.entry_of(ORIGIN).expect("held");
        let neighbour_idx = replica.entry_of(neighbour_pos).expect("held");
        let state_idx = replica.tables.entries[origin_idx].shown as usize;
        let shown_slot = replica.tables.shown_states[state_idx].current.expect("shown slot");
        let origin_mesh_slot = replica.tables.entries[origin_idx].drawing.mesh.expect("origin mesh").slot;
        let neighbour_mesh_slot = replica.tables.entries[neighbour_idx].drawing.mesh.expect("neighbour mesh").slot;
        assert_eq!(
            replica.api.mesh_job(origin_mesh_slot).sources[neighbour(0, 0, 0)],
            shown_slot,
            "chunk mesh reads shown slot"
        );
        assert_eq!(
            replica.api.mesh_job(neighbour_mesh_slot).sources[neighbour(-1, 0, 0)],
            shown_slot,
            "neighbour mesh reads shown slot"
        );
        assert!(pool.stats().overlaid == 1 && replica.overlay_jobs() == 1 && replica.shown_remeshes() >= 2);

        // Now the build lands at V = 1 and the Edit arrives.
        replica.note_landed(ORIGIN, 1);
        origin_blocks[target.index()] = new_block;
        let v1_hash = hash(&origin_blocks);
        replica.hear_edit(EditEvent { pos: ORIGIN, version: 1, index: voxel.index, voxel: new_block, hash: v1_hash });
        advance_until(&mut replica, "resident advances to v1", |r| {
            r.chunk(ORIGIN).is_some_and(|c| c.state.version == 1)
        });
        // Entries leave now that resident >= V = 1: sync with empty overlay -> Releasing.
        replica.begin_overlay_sync();
        replica.finish_overlay_sync();
        assert_eq!((replica.shown_entries, replica.releasing_entries), (0, 1));
        assert_eq!(replica.shown_slots_in_use(), 0, "unpinned shown slot returned to pool on entering releasing");
        assert!(!replica.settled(), "settled stays false while releasing");

        advance_until(&mut replica, "resident mesh v1 drawn and shown slot released", |r| {
            r.mesh_version(ORIGIN) == Some(1) && r.settled()
        });
        let checks = replica.drawn_checks();
        assert_eq!(checks.resident_source_while_writing, 0);
        assert_eq!(checks.resident_drawn_below_landed, 0);
        assert_eq!(checks.shown_slots_in_use, 0, "no shown slot left");
        assert_eq!(checks.shown_slots_high_water, 1);
        assert_eq!(thread_allocations() - before_allocs, 0, "zero API-thread heap allocations");

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// With one shown slot per chunk, a change while the slot is pinned waits (counted in
    /// `shown_slot_waits`), rebuilds once unpinned, and `can_show_chunk` allows a chunk that
    /// already holds a slot even when the pool is empty while refusing a new chunk.
    #[test]
    #[allow(unsafe_code, reason = "test completes worker-side handoffs directly with no worker thread")]
    fn a_pinned_shown_slot_waits_and_rebuilds_when_unpinned_and_pool_exhaustion_is_per_chunk() {
        use crate::session::Outcome;

        clock::start();
        let spec = MorkSessionSpec { mesh_pages: 64, predicted_slots: 1, ..SPEC };
        let mut replica = replica_of(&spec);
        let other = ChunkPos::new(1, 0, 0);
        hold(&mut replica, 0, 0, &[0]);
        hold(&mut replica, 1, 0, &[0]);
        assert!(replica.can_show_chunk(ORIGIN));
        assert!(replica.can_show_chunk(other));

        let v1 = override_of(1, 2);
        let v2 = override_of(2, 2);
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v1], 0);
        replica.finish_overlay_sync();
        assert_eq!(replica.shown_slots_in_use(), 1);
        // Pool is now empty (predicted_slots == 1): ORIGIN can still show, `other` cannot.
        assert!(replica.can_show_chunk(ORIGIN), "chunk already holding a shown slot can still predict");
        assert!(!replica.can_show_chunk(other), "chunk with no shown slot when pool is empty goes unpredicted");

        // Changing ORIGIN's written set while its single slot is still building waits and is counted.
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v1, v2], 0);
        replica.finish_overlay_sync();
        assert_eq!(replica.shown_slot_waits(), 1, "wait while building is counted");

        // Complete the first overlay job manually: it sees `dirty == true` and immediately starts rebuild!
        let origin_idx = replica.entry_of(ORIGIN).expect("held");
        let state_idx = replica.tables.entries[origin_idx].shown as usize;
        let BuildingPhase::InFlight(slot) = replica.tables.shown_states[state_idx].building else {
            panic!("expected building shown slot");
        };
        // SAFETY: no worker thread started in `replica_of`, so test owns the queued job.
        unsafe { replica.api.worker_side(Task::Chunk(slot)) }.finish(Outcome::Built);
        replica.complete(slot);
        assert_eq!(
            replica.tables.shown_states[state_idx].building,
            BuildingPhase::InFlight(slot),
            "rebuild started immediately after completion"
        );
        assert_eq!(replica.tables.shown_states[state_idx].built_len, 2, "rebuilt with latest desired set");

        // Finish the rebuild, pin the slot as if a mesh job is reading it, and change the set again.
        // SAFETY: as above.
        unsafe { replica.api.worker_side(Task::Chunk(slot)) }.finish(Outcome::Built);
        replica.complete(slot);
        assert_eq!(replica.tables.shown_states[state_idx].current, Some(slot));
        assert_eq!(replica.tables.shown_states[state_idx].building, BuildingPhase::None);
        replica.tables.pins[slot as usize] += 1;
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v2], 0);
        replica.finish_overlay_sync();
        assert_eq!(replica.shown_slot_waits(), 2, "wait while pinned is counted");
        assert!(replica.tables.shown_states[state_idx].dirty);
        assert_eq!(replica.tables.shown_states[state_idx].building, BuildingPhase::None);

        // Unpinning starts the pending rebuild immediately.
        replica.unpin(slot);
        assert_eq!(
            replica.tables.shown_states[state_idx].building,
            BuildingPhase::InFlight(slot),
            "unpin started rebuild"
        );
        assert_eq!(replica.tables.shown_states[state_idx].built_len, 1);

        // A stale resident mesh below V = 5 finishing while Releasing (after shown was drawn) is discarded.
        // SAFETY: as above.
        unsafe { replica.api.worker_side(Task::Chunk(slot)) }.finish(Outcome::Built);
        replica.complete(slot);
        replica.tables.shown_states[state_idx].drawn = true;
        replica.drawn_observer.on_shown_drawn(ORIGIN);
        replica.note_landed(ORIGIN, 5);
        replica.begin_overlay_sync();
        replica.finish_overlay_sync();
        assert!(replica.tables.entries[origin_idx].releasing);
        assert_eq!(replica.tables.entries[origin_idx].shown, NO_SHOWN);
        // Simulate a stale resident mesh at version 4 completing.
        let mesh_slot = replica.tables.free_meshes.pop().expect("mesh slot");
        let stale_job = MeshJob {
            pos: ORIGIN,
            version: 4,
            level: 0,
            sources: [NO_SLOT; NEIGHBOURS],
            columns: replica.tables.entries[origin_idx].columns,
            ramp_cap: 0,
        };
        assert!(replica.api.request_mesh(mesh_slot, &stale_job, 0));
        for col in stale_job.columns {
            replica.tables.columns[col as usize].pins += 1;
        }
        replica.tables.mesh_owner[mesh_slot as usize] = u32::try_from(origin_idx).expect("small");
        replica.tables.entries[origin_idx].drawing.job = Some(mesh_slot);
        // SAFETY: test owns the mesh job.
        unsafe { replica.api.worker_side(Task::Mesh(mesh_slot)) }.finish(Outcome::Built);
        replica.complete_mesh(mesh_slot);
        assert!(
            replica.tables.entries[origin_idx].releasing,
            "stale resident mesh below V=5 was discarded and did not clear releasing"
        );
        assert_eq!(replica.drawn_checks().resident_drawn_below_landed, 0);
    }

    /// Must 2: Place(p, rock) followed by Break(p) while resident still lags at marked air yields
    /// `filtered_len == 0`, yet must keep the chunk's `ShownState` active with a 0-override copy so
    /// the chunk never meshes from the resident rock when Place's Edit arrives. The air is marked
    /// before the place, as a break's is, or the break could not repeat the resident word.
    #[test]
    fn place_then_break_matching_resident_keeps_shown_slot_and_blocks_resident_flicker() {
        use crate::world::block::AIR;

        clock::start();
        let spec = MorkSessionSpec { mesh_pages: 128, predicted_slots: 4, ..SPEC };
        let (mut replica, pool) = replica_and_pool(&spec);
        let worker = crate::workers::spawn(0, pool, &replica.shared.inbox);

        let mut origin_blocks = generated_at_origin();
        let target = origin_blocks.iter().position(|b| b.block() == AIR).expect("an air voxel in ORIGIN");
        let [placed, broken] = [1, AIR].map(|block| marked(bare(block), PLAYER_WORK));
        let hash = |blocks: &Blocks| crate::world::codec::chunk_hash(blocks.iter().copied());
        let origin_state = ChunkState { version: 0, hash: hash(&origin_blocks) };
        let shown_word = |replica: &Replica| {
            let entry = replica.entry_of(ORIGIN).expect("held");
            let state = &replica.tables.shown_states[replica.tables.entries[entry].shown as usize];
            replica.api.chunk_voxel(state.current.expect("built"), target)
        };

        replica.want(ORIGIN).expect("room");
        replica.on_event(Event::ChunkState { pos: ORIGIN, state: origin_state, parcel: None });
        for x in -1..=1 {
            for z in -1..=1 {
                let col = ColumnPos::new(x, z);
                if replica.column_index(col).is_some() {
                    let heights = [SEEDED; AREA];
                    let mut bytes = Vec::new();
                    encode_heights(&heights, &mut bytes);
                    let parcel = replica.shared.inbox.put(&bytes).expect("a free buffer");
                    replica.on_event(Event::ColumnState {
                        column: col,
                        state: state_of(0, &heights),
                        parcel: Some(parcel),
                    });
                }
            }
        }
        advance_until(&mut replica, "ORIGIN meshed and settled", |r| r.mesh_version(ORIGIN) == Some(0) && r.settled());

        // The air to build in was broken before, so it is marked.
        let idx = u16::try_from(target).expect("u16");
        let mut edit = |replica: &mut Replica, version, voxel| {
            origin_blocks[target] = voxel;
            let hash = hash(&origin_blocks);
            replica.hear_edit(EditEvent { pos: ORIGIN, version, index: idx, voxel, hash });
        };
        edit(&mut replica, 1, broken);
        advance_until(&mut replica, "the marked air meshed and settled", |r| {
            r.mesh_version(ORIGIN) == Some(1) && r.settled()
        });

        // Step 1: Place(target, rock) -> shown slot built and drawn.
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[OverlayVoxel { index: idx, voxel: placed }], 1);
        replica.finish_overlay_sync();
        advance_until(&mut replica, "Place shown mesh drawn", |r| {
            r.drawn_checks().shown_meshes_drawn >= 1 && r.is_at_rest()
        });

        // Step 2: Break(target) while resident is still v1 (marked air) -> net override equals resident.
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[OverlayVoxel { index: idx, voxel: broken }], 1);
        replica.finish_overlay_sync();
        let origin_idx = replica.entry_of(ORIGIN).expect("held");
        let state_idx = replica.tables.entries[origin_idx].shown;
        assert_ne!(
            state_idx, NO_SHOWN,
            "ShownState stays active while writing entries exist even when filtered_len == 0"
        );
        assert!(
            !replica.tables.entries[origin_idx].releasing,
            "entry must not enter releasing while writing entries exist"
        );
        assert_eq!(replica.shown_slots_in_use(), 1, "shown slot stays held on 0-override rebuild");
        advance_until(&mut replica, "0-override shown mesh drawn", |r| {
            r.drawn_checks().shown_meshes_drawn >= 2 && r.is_at_rest()
        });

        assert_eq!(shown_word(&replica), Some(broken));

        // Step 3: Place's Edit(v2, rock) arrives while Break is still in flight.
        edit(&mut replica, 2, placed);
        advance_until(&mut replica, "resident reaches v2", |r| r.chunk(ORIGIN).is_some_and(|c| c.state.version == 2));
        assert_eq!(replica.mesh_version(ORIGIN), None, "resident v2 (rock) must not be drawn while Break writes AIR");
        assert_eq!(replica.drawn_checks().resident_source_while_writing, 0);
        assert_eq!(replica.drawn_checks().resident_drawn_below_landed, 0);

        // Sync after v2: rebuilds overlay from v2 with the broken word.
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[OverlayVoxel { index: idx, voxel: broken }], 2);
        replica.finish_overlay_sync();
        advance_until(&mut replica, "shown mesh over v2 drawn", Replica::is_at_rest);
        assert_eq!(replica.mesh_version(ORIGIN), None);
        assert_eq!(shown_word(&replica), Some(broken));

        // Step 4: Break's Edit(v3, AIR) arrives and entries leave -> releases cleanly at v3.
        replica.note_landed(ORIGIN, 3);
        edit(&mut replica, 3, broken);
        advance_until(&mut replica, "resident reaches v3", |r| r.chunk(ORIGIN).is_some_and(|c| c.state.version == 3));
        replica.begin_overlay_sync();
        replica.finish_overlay_sync();
        advance_until(&mut replica, "resident v3 drawn and settled", |r| {
            r.mesh_version(ORIGIN) == Some(3) && r.settled()
        });
        assert_eq!(replica.drawn_checks().resident_source_while_writing, 0);
        assert_eq!(replica.drawn_checks().resident_drawn_below_landed, 0);

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// Must 3: A reordered `BuildOutcome::Landed { version: 11 }` arriving after `resident` has
    /// already reached version 12 must not submit an overlay job that reverts v12 back to v11.
    #[test]
    fn stale_landed_overlay_at_or_below_resident_version_is_not_applied() {
        use crate::build::{Build, Look};
        use crate::predict::{Predictor, Sent};

        clock::start();
        let spec = MorkSessionSpec { mesh_pages: 64, predicted_slots: 2, ..SPEC };
        let mut replica = replica_of(&spec);
        hold(&mut replica, 0, 0, &[0]);
        let origin_idx = replica.entry_of(ORIGIN).expect("held");
        let resident = replica.tables.entries[origin_idx].resident.as_mut().expect("resident");
        resident.state.version = 12;

        let mut predictor = Predictor::new();
        predictor.begin_world(8, &MorkBlockTable::default());
        let build =
            Build::Place { at: VoxelPos::new(1, 2, 3), block: 2, look: Look::along([0.0, -1.0, 0.0]).expect("unit") };
        predictor.record(Sent { seq: 1, stamp: 1, input: crate::movement::MoveInput::default(), build: Some(build) });
        assert!(predictor.land(1, 11));

        // Even before `leave` prunes it, `sync_overlays` must not apply Landed v11 over resident v12.
        predictor.sync_overlays(&mut replica);
        assert_eq!(replica.shown_slots_in_use(), 0, "stale Landed v11 must not take a shown slot over v12");
        assert_eq!(replica.tables.entries[origin_idx].shown, NO_SHOWN);
    }

    /// Must 4: At pool exhaustion (`predicted_slots == 1`), a releasing chunk `X` adjacent to an
    /// idle chunk `Y` waiting for a free shown slot must not deadlock: `X` frees its shown slot on
    /// entering `releasing`, allowing `Y` to build and both to make progress to rest.
    #[test]
    fn a_releasing_chunk_with_an_idle_neighbour_at_pool_exhaustion_makes_progress() {
        clock::start();
        let spec = MorkSessionSpec { mesh_pages: 128, predicted_slots: 1, ..SPEC };
        let (mut replica, pool) = replica_and_pool(&spec);
        let worker = crate::workers::spawn(0, pool, &replica.shared.inbox);

        let x_pos = ORIGIN;
        let y_pos = ChunkPos::new(1, 0, 0);
        let mut x_blocks = generated_at_origin();
        let mut y_blocks = crate::world::chunk::air();
        let worldgen = crate::content::tests_support::test_shared().worldgen();
        crate::world::worldgen::Generator::new().generate_chunk(&worldgen, 1, y_pos, &mut y_blocks);
        let hash = |blocks: &Blocks| crate::world::codec::chunk_hash(blocks.iter().copied());

        replica.want(x_pos).expect("room");
        replica.want(y_pos).expect("room");
        replica.on_event(Event::ChunkState {
            pos: x_pos,
            state: ChunkState { version: 0, hash: hash(&x_blocks) },
            parcel: None,
        });
        replica.on_event(Event::ChunkState {
            pos: y_pos,
            state: ChunkState { version: 0, hash: hash(&y_blocks) },
            parcel: None,
        });
        for x in -1..=2 {
            for z in -1..=1 {
                let col = ColumnPos::new(x, z);
                if replica.column_index(col).is_some() {
                    let heights = [SEEDED; AREA];
                    let mut bytes = Vec::new();
                    encode_heights(&heights, &mut bytes);
                    let parcel = replica.shared.inbox.put(&bytes).expect("a free buffer");
                    replica.on_event(Event::ColumnState {
                        column: col,
                        state: state_of(0, &heights),
                        parcel: Some(parcel),
                    });
                }
            }
        }
        advance_until(&mut replica, "X and Y meshed and settled", |r| {
            r.mesh_version(x_pos) == Some(0) && r.mesh_version(y_pos) == Some(0) && r.settled()
        });

        let vx = OverlayVoxel { index: 5, voxel: other(x_blocks[5]) };
        let vy = OverlayVoxel { index: 5, voxel: other(y_blocks[5]) };

        // X takes the only shown slot and draws from it.
        replica.begin_overlay_sync();
        replica.set_overlay(x_pos, &[vx], 0);
        replica.finish_overlay_sync();
        advance_until(&mut replica, "X shown mesh drawn", |r| {
            r.drawn_checks().shown_meshes_drawn >= 1 && r.is_at_rest()
        });

        // Y also gets a writing overlay while the pool is full (Y has ShownState with slot == None).
        replica.begin_overlay_sync();
        replica.set_overlay(x_pos, &[vx], 0);
        replica.set_overlay(y_pos, &[vy], 0);
        replica.finish_overlay_sync();

        // X's build lands at v1 and Edit(X, v1) arrives; X's entries leave -> X enters releasing.
        replica.note_landed(x_pos, 1);
        x_blocks[5] = vx.voxel;
        replica.hear_edit(EditEvent {
            pos: x_pos,
            version: 1,
            index: vx.index,
            voxel: vx.voxel,
            hash: hash(&x_blocks),
        });
        advance_until(&mut replica, "X resident reaches v1", |r| r.chunk(x_pos).is_some_and(|c| c.state.version == 1));
        replica.begin_overlay_sync();
        replica.set_overlay(y_pos, &[vy], 0);
        replica.finish_overlay_sync();

        // Must not deadlock: X finishes releasing (draws resident v1 + Y's shown slot) and Y acquires the freed slot.
        let x_idx = replica.entry_of(x_pos).expect("X held");
        advance_until(&mut replica, "X releases and Y builds without deadlock", |r| {
            !r.tables.entries[x_idx].releasing && r.shown_slots_in_use() == 1 && r.is_at_rest()
        });
        assert_eq!(
            replica.mesh_version(x_pos),
            None,
            "X's mesh read Y's shown slot so mesh_version stays None until Y releases"
        );
        assert_eq!(replica.drawn_checks().resident_source_while_writing, 0);
        assert_eq!(replica.drawn_checks().resident_drawn_below_landed, 0);

        // Now Y releases too -> X remeshes from Y's resident slot and replica settles cleanly.
        replica.begin_overlay_sync();
        replica.finish_overlay_sync();
        advance_until(&mut replica, "Y releases and replica settles", |r| {
            r.mesh_version(x_pos) == Some(1) && r.settled()
        });

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// Should 1: An in-flight `from_shown` mesh completing after rollback (`NO_SHOWN`) or after
    /// entering `releasing` is discarded rather than published to `pages.show`.
    #[test]
    #[allow(unsafe_code, reason = "test completes worker-side handoffs directly with no worker thread")]
    fn an_in_flight_shown_mesh_is_discarded_after_rollback_or_release() {
        use crate::session::Outcome;

        clock::start();
        let spec = MorkSessionSpec { mesh_pages: 64, predicted_slots: 2, ..SPEC };
        let mut replica = replica_of(&spec);
        hold(&mut replica, 0, 0, &[0]);
        let origin_idx = replica.entry_of(ORIGIN).expect("held");

        // Build a ready shown slot.
        let v1 = override_of(1, 2);
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v1], 0);
        replica.finish_overlay_sync();
        let state_idx = replica.tables.entries[origin_idx].shown as usize;
        let BuildingPhase::InFlight(slot) = replica.tables.shown_states[state_idx].building else {
            panic!("shown slot");
        };
        // SAFETY: no worker thread started in `replica_of`.
        unsafe { replica.api.worker_side(Task::Chunk(slot)) }.finish(Outcome::Built);
        replica.complete(slot);
        assert_eq!(replica.tables.shown_states[state_idx].current, Some(slot));

        // Helper to fabricate an in-flight `from_shown` mesh job reading `slot`.
        let submit_shown_mesh = |r: &mut Replica, shown_slot: u32| -> u32 {
            let mesh_slot = r.tables.free_meshes.pop().expect("mesh slot");
            let mut sources = [NO_SLOT; NEIGHBOURS];
            sources[neighbour(0, 0, 0)] = shown_slot;
            let job = MeshJob {
                pos: ORIGIN,
                version: 0,
                level: 0,
                sources,
                columns: r.tables.entries[origin_idx].columns,
                ramp_cap: 0,
            };
            assert!(r.api.request_mesh(mesh_slot, &job, 0));
            r.tables.pins[shown_slot as usize] += 1;
            for col in job.columns {
                r.tables.columns[col as usize].pins += 1;
            }
            r.tables.mesh_owner[mesh_slot as usize] = u32::try_from(origin_idx).expect("small");
            r.tables.entries[origin_idx].drawing.job = Some(mesh_slot);
            r.tables.entries[origin_idx].drawing.due = false;
            mesh_slot
        };

        // Case A: rollback before any shown mesh was drawn -> ShownState dropped to NO_SHOWN.
        let mesh_a = submit_shown_mesh(&mut replica, slot);
        replica.begin_overlay_sync();
        replica.finish_overlay_sync();
        assert_eq!(replica.tables.entries[origin_idx].shown, NO_SHOWN);
        // SAFETY: test owns the mesh job.
        unsafe { replica.api.worker_side(Task::Mesh(mesh_a)) }.finish(Outcome::Built);
        replica.complete_mesh(mesh_a);
        assert!(
            replica.tables.entries[origin_idx].drawing.mesh.is_none(),
            "in-flight from_shown mesh after rollback must be discarded, not published"
        );
        assert!(replica.tables.entries[origin_idx].drawing.due, "discarded mesh re-lists chunk for resident mesh");
        assert_eq!(replica.drawn_checks().shown_meshes_drawn, 0);

        // Case B: already drawn from shown, then enters releasing while a second from_shown mesh is in flight.
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v1], 0);
        replica.finish_overlay_sync();
        let state_idx = replica.tables.entries[origin_idx].shown as usize;
        let BuildingPhase::InFlight(slot) = replica.tables.shown_states[state_idx].building else {
            panic!("shown slot");
        };
        // SAFETY: no worker thread started.
        unsafe { replica.api.worker_side(Task::Chunk(slot)) }.finish(Outcome::Built);
        replica.complete(slot);
        replica.tables.shown_states[state_idx].drawn = true;
        let mesh_b = submit_shown_mesh(&mut replica, slot);
        replica.note_landed(ORIGIN, 1);
        replica.begin_overlay_sync();
        replica.finish_overlay_sync();
        assert!(replica.tables.entries[origin_idx].releasing);
        assert_eq!(replica.tables.entries[origin_idx].shown, NO_SHOWN);
        // SAFETY: test owns the mesh job.
        unsafe { replica.api.worker_side(Task::Mesh(mesh_b)) }.finish(Outcome::Built);
        replica.complete_mesh(mesh_b);
        assert!(
            replica.tables.entries[origin_idx].drawing.mesh.is_none(),
            "in-flight from_shown mesh after entering releasing must be discarded"
        );
        assert!(replica.tables.entries[origin_idx].drawing.due);
        assert_eq!(replica.drawn_checks().shown_meshes_drawn, 0);
    }

    /// Should 3: Completing a resident edit in `Replica::complete` must not set `shown.dirty` before
    /// `leave`/sync, so unpinning does not start a stale rebuild and `set_overlay` still counts
    /// `shown_slot_waits` when the slot is pinned.
    #[test]
    #[allow(unsafe_code, reason = "test completes worker-side handoffs directly with no worker thread")]
    fn resident_edit_completion_does_not_dirty_shown_or_drop_wait_count() {
        use crate::session::Outcome;

        clock::start();
        let spec = MorkSessionSpec { mesh_pages: 64, predicted_slots: 1, ..SPEC };
        let mut replica = replica_of(&spec);
        hold(&mut replica, 0, 0, &[0]);
        let origin_idx = replica.entry_of(ORIGIN).expect("held");

        let v1 = override_of(1, 2);
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v1], 0);
        replica.finish_overlay_sync();
        let state_idx = replica.tables.entries[origin_idx].shown as usize;
        let BuildingPhase::InFlight(shown_slot) = replica.tables.shown_states[state_idx].building else {
            panic!("shown slot");
        };
        // SAFETY: no worker thread started.
        unsafe { replica.api.worker_side(Task::Chunk(shown_slot)) }.finish(Outcome::Built);
        replica.complete(shown_slot);
        assert_eq!(replica.tables.shown_states[state_idx].current, Some(shown_slot));
        assert!(!replica.tables.shown_states[state_idx].dirty);

        // Pin the shown slot (as an in-flight mesh would), then complete a resident Edit(v1).
        replica.tables.pins[shown_slot as usize] += 1;
        replica.hear_edit(EditEvent { pos: ORIGIN, version: 1, index: 2, voxel: bare(1), hash: 0 });
        let edit_slot = replica.tables.entries[origin_idx].inflight.expect("edit inflight").slot;
        // SAFETY: no worker thread started.
        unsafe { replica.api.worker_side(Task::Chunk(edit_slot)) }.finish(Outcome::Ready { hash: 0 });
        replica.complete(edit_slot);

        assert!(
            !replica.tables.shown_states[state_idx].dirty,
            "Replica::complete must not set shown.dirty before leave/sync"
        );
        // `set_overlay` sees resident_version (0) != resident (1) while pinned and pool empty, and counts the wait.
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v1], 0);
        replica.finish_overlay_sync();
        assert_eq!(replica.shown_slot_waits(), 1, "set_overlay counts the wait when pinned");
        assert!(replica.tables.shown_states[state_idx].dirty);

        // Unpin starts the rebuild.
        replica.unpin(shown_slot);
        assert_eq!(replica.tables.shown_states[state_idx].building, BuildingPhase::InFlight(shown_slot));
    }

    /// Should 4: If `pool.submit` fails when rebuilding a `Ready` shown slot, the chunk keeps its
    /// existing slot reserved in `BuildingPhase::Reserved` rather than returning it to `free_shown_slots`.
    #[test]
    #[allow(unsafe_code, reason = "test completes worker-side handoffs directly with no worker thread")]
    fn failed_overlay_submit_on_rebuild_keeps_existing_slot_reserved() {
        use crate::session::Outcome;

        clock::start();
        let spec = MorkSessionSpec { mesh_pages: 64, predicted_slots: 1, ..SPEC };
        let mut replica = replica_of(&spec);
        hold(&mut replica, 0, 0, &[0]);
        let origin_idx = replica.entry_of(ORIGIN).expect("held");

        let v1 = override_of(1, 2);
        let v2 = override_of(2, 2);
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v1], 0);
        replica.finish_overlay_sync();
        let state_idx = replica.tables.entries[origin_idx].shown as usize;
        let BuildingPhase::InFlight(slot) = replica.tables.shown_states[state_idx].building else {
            panic!("shown slot");
        };
        // Drain the first overlay job from the pool queue and complete it.
        assert_eq!(replica.pool.pop_work_for_test(), Some(Task::Chunk(slot)));
        // SAFETY: no worker thread started.
        unsafe { replica.api.worker_side(Task::Chunk(slot)) }.finish(Outcome::Built);
        replica.complete(slot);
        assert_eq!(replica.tables.shown_states[state_idx].current, Some(slot));

        // Fill the worker pool queue so the next `pool.submit` fails.
        while replica.pool.submit(Task::Mesh(0)) {}

        // Trigger a rebuild of ORIGIN's Ready shown slot.
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v1, v2], 0);
        replica.finish_overlay_sync();

        assert_eq!(
            replica.tables.shown_states[state_idx].building,
            BuildingPhase::Reserved(slot),
            "existing shown slot stays reserved on failed submit"
        );
        assert_eq!(replica.tables.shown_states[state_idx].current, None);
        assert_eq!(replica.shown_slots_in_use(), 1, "slot was not returned to free_shown_slots");
        assert!(replica.tables.shown_states[state_idx].dirty);

        // Drain the queue and retry: the chunk rebuilds in its reserved slot.
        while replica.pool.pop_work_for_test().is_some() {}
        replica.try_start_overlay(origin_idx);
        assert_eq!(replica.tables.shown_states[state_idx].building, BuildingPhase::InFlight(slot));
    }

    /// Second review Must: At `predicted_slots == 1`, a chunk `Y` waiting on `free_shown_slots`
    /// must not bury chunk `X`'s queued `reconcile` in the LIFO `retry_entries` worklist.
    #[test]
    fn lifo_starved_shown_slot_does_not_bury_reconcile_in_retry_entries() {
        clock::start();
        let spec = MorkSessionSpec { mesh_pages: 128, predicted_slots: 1, ..SPEC };
        let (mut replica, pool) = replica_and_pool(&spec);
        let worker = crate::workers::spawn(0, pool, &replica.shared.inbox);

        let x_pos = ORIGIN;
        let y_pos = ChunkPos::new(1, 0, 0);
        let mut x_blocks = generated_at_origin();
        let mut y_blocks = crate::world::chunk::air();
        let worldgen = crate::content::tests_support::test_shared().worldgen();
        crate::world::worldgen::Generator::new().generate_chunk(&worldgen, 1, y_pos, &mut y_blocks);
        let hash = |blocks: &Blocks| crate::world::codec::chunk_hash(blocks.iter().copied());

        replica.want(x_pos).expect("room");
        replica.want(y_pos).expect("room");
        replica.on_event(Event::ChunkState {
            pos: x_pos,
            state: ChunkState { version: 0, hash: hash(&x_blocks) },
            parcel: None,
        });
        replica.on_event(Event::ChunkState {
            pos: y_pos,
            state: ChunkState { version: 0, hash: hash(&y_blocks) },
            parcel: None,
        });
        for x in -1..=2 {
            for z in -1..=1 {
                let col = ColumnPos::new(x, z);
                if replica.column_index(col).is_some() {
                    let heights = [SEEDED; AREA];
                    let mut bytes = Vec::new();
                    encode_heights(&heights, &mut bytes);
                    let parcel = replica.shared.inbox.put(&bytes).expect("a free buffer");
                    replica.on_event(Event::ColumnState {
                        column: col,
                        state: state_of(0, &heights),
                        parcel: Some(parcel),
                    });
                }
            }
        }
        advance_until(&mut replica, "X and Y meshed and settled", |r| {
            r.mesh_version(x_pos) == Some(0) && r.mesh_version(y_pos) == Some(0) && r.settled()
        });

        let x_idx = replica.entry_of(x_pos).expect("X held");
        let vx = OverlayVoxel { index: 5, voxel: other(x_blocks[5]) };
        let vy = OverlayVoxel { index: 5, voxel: other(y_blocks[5]) };

        // X takes the only shown slot and draws from it.
        replica.begin_overlay_sync();
        replica.set_overlay(x_pos, &[vx], 0);
        replica.finish_overlay_sync();
        advance_until(&mut replica, "X shown mesh drawn", |r| {
            r.drawn_checks().shown_meshes_drawn >= 1 && r.is_at_rest()
        });

        // Temporarily exhaust regular `free_slots` so `reconcile(X)` for Edit(X, v1) queues X in `retry_entries`.
        let mut drained_slots = Vec::new();
        while let Some(s) = replica.tables.free_slots.pop() {
            drained_slots.push(s);
        }
        replica.note_landed(x_pos, 1);
        x_blocks[5] = vx.voxel;
        replica.hear_edit(EditEvent {
            pos: x_pos,
            version: 1,
            index: vx.index,
            voxel: vx.voxel,
            hash: hash(&x_blocks),
        });
        assert!(replica.tables.entries[x_idx].inflight.is_none(), "X edit queued while regular slots empty");
        assert!(replica.tables.retry_entries.contains(u32::try_from(x_idx).expect("small")));
        for s in drained_slots.into_iter().rev() {
            replica.tables.free_slots.push(s);
        }

        // Now Y tries to acquire a shown slot while X holds the only one -> Y is starved on `free_shown_slots`.
        replica.begin_overlay_sync();
        replica.set_overlay(x_pos, &[vx], 1);
        replica.set_overlay(y_pos, &[vy], 0);
        replica.finish_overlay_sync();

        // With workers and regular slots idle, `try_again` must still run `reconcile(X)` despite Y waiting.
        replica.try_again();
        assert!(
            replica.tables.entries[x_idx].inflight.is_some(),
            "starved shown-slot wait for Y must not bury X's reconcile in retry_entries"
        );

        // X reaches v1, leaves overlay (releasing its shown slot), Y acquires it and builds, both reach rest.
        advance_until(&mut replica, "X resident reaches v1", |r| r.chunk(x_pos).is_some_and(|c| c.state.version == 1));
        replica.begin_overlay_sync();
        replica.set_overlay(y_pos, &[vy], 0);
        replica.finish_overlay_sync();
        advance_until(&mut replica, "X releases and Y builds to rest", |r| {
            !r.tables.entries[x_idx].releasing && r.shown_slots_in_use() == 1 && r.is_at_rest()
        });
        assert_eq!(
            replica.mesh_version(x_pos),
            None,
            "X's mesh read Y's shown slot so mesh_version stays None until Y releases"
        );

        replica.begin_overlay_sync();
        replica.finish_overlay_sync();
        advance_until(&mut replica, "replica settles", |r| r.mesh_version(x_pos) == Some(1) && r.settled());

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// Second review Should 1: `set_overlay` counts `SlotPhase::Idle` as needing a build (even when
    /// `filtered_len == 0`) and clears `dirty` (touching if `Ready`) when desired voxels revert.
    #[test]
    #[allow(unsafe_code, reason = "test completes worker-side handoffs directly with no worker thread")]
    fn set_overlay_rebuilds_idle_slot_on_empty_filter_and_clears_dirty_on_revert() {
        use crate::session::Outcome;

        clock::start();
        let spec = MorkSessionSpec { mesh_pages: 64, predicted_slots: 1, ..SPEC };
        let mut replica = replica_of(&spec);
        replica.want(ORIGIN).expect("room");
        replica.on_event(Event::ChunkState { pos: ORIGIN, state: ChunkState { version: 0, hash: 0 }, parcel: None });
        let origin_idx = replica.entry_of(ORIGIN).expect("held");
        let resident_slot = replica.tables.entries[origin_idx].inflight.expect("inflight").slot;
        assert_eq!(replica.pool.pop_work_for_test(), Some(Task::Chunk(resident_slot)));
        // SAFETY: no worker thread started.
        unsafe { replica.api.worker_side(Task::Chunk(resident_slot)) }.finish(Outcome::Ready { hash: 0 });
        replica.complete(resident_slot);
        let resident_block = replica.api.chunk_voxel(resident_slot, 1).expect("block");
        let other_block = other(resident_block);

        let v1 = OverlayVoxel { index: 1, voxel: other_block };
        let v2 = OverlayVoxel { index: 2, voxel: other_block };
        let v_same = OverlayVoxel { index: 1, voxel: resident_block };

        // Part A: build Ready slot, fail submit on rebuild -> BuildingPhase::Reserved with built_len == 0.
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v1], 0);
        replica.finish_overlay_sync();
        let state_idx = replica.tables.entries[origin_idx].shown as usize;
        let BuildingPhase::InFlight(slot) = replica.tables.shown_states[state_idx].building else {
            panic!("shown slot");
        };
        assert_eq!(replica.pool.pop_work_for_test(), Some(Task::Chunk(slot)));
        // SAFETY: no worker thread started.
        unsafe { replica.api.worker_side(Task::Chunk(slot)) }.finish(Outcome::Built);
        replica.complete(slot);
        assert_eq!(replica.tables.shown_states[state_idx].current, Some(slot));

        while replica.pool.submit(Task::Mesh(0)) {}
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v1, v2], 0);
        replica.finish_overlay_sync();
        assert_eq!(replica.tables.shown_states[state_idx].building, BuildingPhase::Reserved(slot));
        assert_eq!(replica.tables.shown_states[state_idx].built_len, 0);

        // Drain the queue and call `set_overlay` with a voxel matching resident (`filtered_len == 0`).
        while replica.pool.pop_work_for_test().is_some() {}
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v_same], 0);
        replica.finish_overlay_sync();
        assert_eq!(
            replica.tables.shown_states[state_idx].building,
            BuildingPhase::InFlight(slot),
            "a Reserved slot must still be built even when filtered_len == 0"
        );

        // Part B1: while Building `[v1]`, change to `[v1, v2]` (dirty), then revert to `[v1]` -> dirty clears.
        assert_eq!(replica.pool.pop_work_for_test(), Some(Task::Chunk(slot)));
        // SAFETY: no worker thread started.
        unsafe { replica.api.worker_side(Task::Chunk(slot)) }.finish(Outcome::Built);
        replica.complete(slot);
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v1], 0);
        replica.finish_overlay_sync();
        assert_eq!(replica.tables.shown_states[state_idx].building, BuildingPhase::InFlight(slot));

        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v1, v2], 0);
        replica.finish_overlay_sync();
        assert!(replica.tables.shown_states[state_idx].dirty);

        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v1], 0);
        replica.finish_overlay_sync();
        assert!(!replica.tables.shown_states[state_idx].dirty, "reverting desired while Building clears dirty");

        // Completing the in-flight build must settle in current without starting a redundant rebuild.
        assert_eq!(replica.pool.pop_work_for_test(), Some(Task::Chunk(slot)));
        // SAFETY: no worker thread started.
        unsafe { replica.api.worker_side(Task::Chunk(slot)) }.finish(Outcome::Built);
        replica.complete(slot);
        assert_eq!(replica.tables.shown_states[state_idx].current, Some(slot));
        assert_eq!(replica.tables.shown_states[state_idx].building, BuildingPhase::None);

        // Part B2: while Ready and pinned, change to `[v1, v2]` (dirty), then revert to `[v1]` -> clears dirty and touches.
        replica.tables.pins[slot as usize] += 1;
        replica.tables.to_mesh.clear();
        replica.tables.entries[origin_idx].drawing.due = false;
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v1, v2], 0);
        replica.finish_overlay_sync();
        assert!(replica.tables.shown_states[state_idx].dirty);
        assert!(!replica.tables.entries[origin_idx].drawing.due);

        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v1], 0);
        replica.finish_overlay_sync();
        assert!(!replica.tables.shown_states[state_idx].dirty, "reverting desired while Ready clears dirty");
        assert!(replica.tables.entries[origin_idx].drawing.due, "clearing dirty on a Ready slot touches the chunk");

        replica.unpin(slot);
        assert_eq!(
            replica.tables.shown_states[state_idx].building,
            BuildingPhase::None,
            "unpinning after revert starts no redundant rebuild"
        );
    }

    /// Third review Should: `ShownState`s are freed on entering releasing (bounded by
    /// `MAX_PREDICTED_BUILDS`), so cycling more than `2 * predicted_slots + 2 * MAX_PREDICTED_BUILDS`
    /// chunks through releasing while their resident remesh is held back must not exhaust
    /// `free_shown_states` or drop a subsequent landed outcome's overlay. Also verifies that
    /// `Entry::releasing` and `release_version` survive reactivation in `set_overlay`, keep
    /// `settled()` false, reject stale resident meshes `< release_version`, and clear on a
    /// resident mesh `>= release_version` or `unwant`.
    #[test]
    #[allow(unsafe_code, reason = "test completes worker-side handoffs directly with no worker thread")]
    fn releasing_chunks_past_old_state_capacity_do_not_starve_landed_overlay() {
        use crate::content::MAX_PREDICTED_BUILDS;
        use crate::session::Outcome;

        clock::start();
        let predicted_slots = 1u32;
        let releasing_count = 2 * predicted_slots as usize + 2 * MAX_PREDICTED_BUILDS as usize + 4;
        let side = 12i32;
        let spec = MorkSessionSpec {
            resident_chunks: u32::try_from(releasing_count + 5).expect("fits u32"),
            columns: u32::try_from((side + 2) * (side + 2) + 8).expect("fits u32"),
            mesh_pages: 64,
            predicted_slots,
            ..SPEC
        };
        let mut replica = replica_of(&spec);
        assert_eq!(replica.tables.shown_states.len(), MAX_PREDICTED_BUILDS as usize);
        let pos_of = |i: usize| {
            ChunkPos::new(i32::try_from(i).expect("fits i32") % side, 0, i32::try_from(i).expect("fits i32") / side)
        };
        for i in 0..=releasing_count {
            let pos = pos_of(i);
            hold(&mut replica, pos.x, pos.z, &[pos.y]);
            while replica.shared.try_next_command().is_some() {}
        }

        let v1 = override_of(1, 2);
        for i in 0..releasing_count {
            let pos = pos_of(i);
            let idx = replica.entry_of(pos).expect("chunk held");
            replica.begin_overlay_sync();
            replica.set_overlay(pos, &[v1], 5);
            replica.finish_overlay_sync();
            let state_idx = replica.tables.entries[idx].shown;
            assert_ne!(state_idx, NO_SHOWN, "chunk {i} must get a ShownState while writing");
            let BuildingPhase::InFlight(slot) = replica.tables.shown_states[state_idx as usize].building else {
                panic!("shown slot acquired");
            };
            // SAFETY: no worker thread started in `replica_of`.
            unsafe { replica.api.worker_side(Task::Chunk(slot)) }.finish(Outcome::Built);
            replica.complete(slot);
            replica.tables.shown_states[state_idx as usize].drawn = true;
            replica.begin_overlay_sync();
            replica.finish_overlay_sync();
            assert_eq!(replica.tables.entries[idx].shown, NO_SHOWN, "clear_overlay frees ShownState at once");
            assert!(replica.tables.entries[idx].releasing);
            assert_eq!(replica.tables.free_shown_slots.len(), 1);
        }
        assert_eq!(
            (replica.shown_entries, replica.releasing_entries),
            (0, u32::try_from(releasing_count).expect("u32"))
        );
        assert_eq!(replica.tables.free_shown_states.len(), MAX_PREDICTED_BUILDS as usize);
        assert!(!replica.settled(), "settled stays false while releasing_entries > 0");

        // A landed outcome in one more chunk still gets its overlay while all `releasing_count` wait.
        let final_pos = pos_of(releasing_count);
        let final_idx = replica.entry_of(final_pos).expect("final chunk held");
        assert!(replica.can_show_chunk(final_pos));
        replica.begin_overlay_sync();
        replica.set_overlay(final_pos, &[v1], 1);
        replica.finish_overlay_sync();
        assert_ne!(replica.tables.entries[final_idx].shown, NO_SHOWN, "landed outcome gets its overlay");
        replica.begin_overlay_sync();
        replica.finish_overlay_sync();
        assert!(!replica.tables.entries[final_idx].releasing && replica.tables.entries[final_idx].shown == NO_SHOWN);

        // Reactivating a releasing chunk and clearing without redrawing keeps `releasing` and `release_version`.
        let (first_pos, before_releasing) = (pos_of(0), replica.releasing_entries);
        let first_idx = replica.entry_of(first_pos).expect("first chunk held");
        replica.begin_overlay_sync();
        replica.set_overlay(first_pos, &[v1], 0);
        replica.finish_overlay_sync();
        assert_ne!(replica.tables.entries[first_idx].shown, NO_SHOWN);
        assert!(replica.tables.entries[first_idx].releasing && replica.tables.entries[first_idx].release_version == 5);
        replica.begin_overlay_sync();
        replica.finish_overlay_sync();
        assert_eq!(replica.tables.entries[first_idx].shown, NO_SHOWN);
        assert!(replica.tables.entries[first_idx].releasing && replica.tables.entries[first_idx].release_version == 5);
        assert_eq!(replica.releasing_entries, before_releasing);

        // Stale resident mesh v4 is discarded; resident mesh v5 clears releasing.
        for (version, expect_releasing) in [(4u32, true), (5u32, false)] {
            let mesh_slot = replica.tables.free_meshes.pop().expect("mesh slot");
            let job = MeshJob {
                pos: first_pos,
                version,
                level: 0,
                sources: [NO_SLOT; NEIGHBOURS],
                columns: replica.tables.entries[first_idx].columns,
                ramp_cap: 0,
            };
            assert!(replica.api.request_mesh(mesh_slot, &job, 0));
            for col in job.columns {
                replica.tables.columns[col as usize].pins += 1;
            }
            replica.tables.mesh_owner[mesh_slot as usize] = u32::try_from(first_idx).expect("small");
            replica.tables.entries[first_idx].drawing.job = Some(mesh_slot);
            // SAFETY: test owns the mesh job.
            unsafe { replica.api.worker_side(Task::Mesh(mesh_slot)) }.finish(Outcome::Built);
            replica.complete_mesh(mesh_slot);
            assert_eq!(replica.tables.entries[first_idx].releasing, expect_releasing);
        }
        assert_eq!(replica.releasing_entries, before_releasing - 1);

        // `unwant` on a releasing chunk decrements `releasing_entries`.
        let second_pos = pos_of(1);
        let second_idx = replica.entry_of(second_pos).expect("second chunk held");
        replica.tables.entries[second_idx].resident = None;
        replica.unwant(second_pos).expect("unwant releasing chunk");
        assert_eq!(replica.releasing_entries, before_releasing - 2);
    }

    /// Fourth review Should: an in-flight `from_shown` mesh of a retired shown slot must be
    /// discarded (without publishing or latching `drawn`) if the chunk is reactivated before that
    /// mesh completes, both after rollback (`!releasing`) and after entering `releasing`.
    #[test]
    #[allow(unsafe_code, reason = "test completes worker-side handoffs directly with no worker thread")]
    fn an_in_flight_shown_mesh_of_retired_slot_is_discarded_after_reactivation() {
        use crate::session::Outcome;

        clock::start();
        let spec = MorkSessionSpec { mesh_pages: 64, predicted_slots: 2, ..SPEC };
        let mut replica = replica_of(&spec);
        hold(&mut replica, 0, 0, &[0]);
        let origin_idx = replica.entry_of(ORIGIN).expect("held");

        let submit_shown_mesh = |r: &mut Replica, shown_slot: u32| -> u32 {
            let mesh_slot = r.tables.free_meshes.pop().expect("mesh slot");
            let mut sources = [NO_SLOT; NEIGHBOURS];
            sources[neighbour(0, 0, 0)] = shown_slot;
            let job = job_at_origin(r.tables.entries[origin_idx].columns, sources);
            assert!(r.api.request_mesh(mesh_slot, &job, 0));
            r.tables.pins[shown_slot as usize] += 1;
            for col in job.columns {
                r.tables.columns[col as usize].pins += 1;
            }
            r.tables.mesh_owner[mesh_slot as usize] = u32::try_from(origin_idx).expect("small");
            r.tables.entries[origin_idx].drawing.job = Some(mesh_slot);
            r.tables.entries[origin_idx].drawing.due = false;
            mesh_slot
        };

        let build_ready_shown = |r: &mut Replica, voxel: OverlayVoxel| -> (usize, u32) {
            r.begin_overlay_sync();
            r.set_overlay(ORIGIN, &[voxel], 0);
            r.finish_overlay_sync();
            let state = r.tables.entries[origin_idx].shown as usize;
            let BuildingPhase::InFlight(slot) = r.tables.shown_states[state].building else {
                panic!("shown slot allocated");
            };
            // SAFETY: no worker thread started in `replica_of`.
            unsafe { r.api.worker_side(Task::Chunk(slot)) }.finish(Outcome::Built);
            r.complete(slot);
            assert_eq!(r.tables.shown_states[state].current, Some(slot));
            (state, slot)
        };

        let v1 = override_of(1, 2);
        let v2 = override_of(2, 2);

        // Case A: B1 meshes from S1; B1 is denied and S1 retired while M1 is pinned; B2 reactivates X;
        // M1 completes and must be discarded with `drawn` not latched on B2's ShownState.
        let (_, s1) = build_ready_shown(&mut replica, v1);
        let m1 = submit_shown_mesh(&mut replica, s1);
        replica.begin_overlay_sync();
        replica.finish_overlay_sync();
        assert_eq!(replica.tables.entries[origin_idx].shown, NO_SHOWN);
        assert!(replica.tables.retired[s1 as usize]);

        // B2 reactivates X before M1 completes.
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v2], 0);
        replica.finish_overlay_sync();
        let state_b2 = replica.tables.entries[origin_idx].shown as usize;
        assert_ne!(replica.tables.entries[origin_idx].shown, NO_SHOWN);
        assert_ne!(replica.tables.shown_states[state_b2].current, Some(s1));
        assert!(!replica.tables.shown_states[state_b2].drawn);

        // SAFETY: test owns the mesh job.
        unsafe { replica.api.worker_side(Task::Mesh(m1)) }.finish(Outcome::Built);
        replica.complete_mesh(m1);
        assert!(
            replica.tables.entries[origin_idx].drawing.mesh.is_none(),
            "retired S1's in-flight mesh must be discarded after B2 reactivation"
        );
        assert!(
            !replica.tables.shown_states[state_b2].drawn,
            "retired S1's mesh must not latch drawn onto B2's ShownState"
        );
        assert!(replica.tables.entries[origin_idx].drawing.due);
        assert_eq!(replica.drawn_checks().shown_meshes_drawn, 0);
        assert!(!replica.tables.retired[s1 as usize] && replica.tables.pins[s1 as usize] == 0);

        // Rolling back B2 before it draws must not enter `releasing` (since `drawn` was not latched).
        let BuildingPhase::InFlight(s2) = replica.tables.shown_states[state_b2].building else {
            panic!("S2 allocated");
        };
        // SAFETY: no worker thread started.
        unsafe { replica.api.worker_side(Task::Chunk(s2)) }.finish(Outcome::Built);
        replica.complete(s2);
        replica.begin_overlay_sync();
        replica.finish_overlay_sync();
        assert!(!replica.tables.entries[origin_idx].releasing && replica.releasing_entries == 0);

        // Case B: X enters `releasing` with an in-flight `from_shown` mesh, then is reactivated
        // before that mesh completes.
        let (state_rel, s_rel) = build_ready_shown(&mut replica, v1);
        replica.tables.shown_states[state_rel].drawn = true;
        let m_rel = submit_shown_mesh(&mut replica, s_rel);
        replica.note_landed(ORIGIN, 1);
        replica.begin_overlay_sync();
        replica.finish_overlay_sync();
        assert!(replica.tables.entries[origin_idx].releasing && replica.tables.entries[origin_idx].shown == NO_SHOWN);
        assert!(replica.tables.retired[s_rel as usize]);

        // Reactivate X while releasing, before `m_rel` completes.
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v2], 0);
        replica.finish_overlay_sync();
        let state_b3 = replica.tables.entries[origin_idx].shown as usize;
        assert_ne!(replica.tables.entries[origin_idx].shown, NO_SHOWN);
        assert!(replica.tables.entries[origin_idx].releasing);
        assert_ne!(replica.tables.shown_states[state_b3].current, Some(s_rel));
        assert!(!replica.tables.shown_states[state_b3].drawn);

        // SAFETY: test owns the mesh job.
        unsafe { replica.api.worker_side(Task::Mesh(m_rel)) }.finish(Outcome::Built);
        replica.complete_mesh(m_rel);
        assert!(
            replica.tables.entries[origin_idx].drawing.mesh.is_none(),
            "retired slot's in-flight mesh must be discarded after reactivation while releasing"
        );
        assert!(
            !replica.tables.shown_states[state_b3].drawn,
            "retired slot's mesh must not latch drawn onto reactivated ShownState while releasing"
        );
        assert!(replica.tables.entries[origin_idx].drawing.due && replica.tables.entries[origin_idx].releasing);
        assert_eq!((replica.releasing_entries, replica.drawn_checks().shown_meshes_drawn), (1, 0));
    }

    /// Task 2: Rebuilding on resident advance takes a fresh second shown slot while meshes pin the
    /// first, discards the superseded slot's in-flight mesh, and remeshes from the new slot.
    #[test]
    #[allow(unsafe_code, reason = "test completes worker-side handoffs directly with no worker thread")]
    fn rebuild_on_resident_advance_uses_second_slot_while_first_is_pinned_and_remeshes() {
        use crate::session::Outcome;

        clock::start();
        let spec = MorkSessionSpec { mesh_pages: 64, predicted_slots: 4, ..SPEC };
        let mut replica = replica_of(&spec);
        let neighbour_pos = ChunkPos::new(1, 0, 0);
        hold(&mut replica, 0, 0, &[0]);
        hold(&mut replica, 1, 0, &[0]);
        let origin_idx = replica.entry_of(ORIGIN).expect("held");
        let neighbour_idx = replica.entry_of(neighbour_pos).expect("held");

        // Build S1 at resident v0 and pin it with an in-flight own mesh M1.
        let v1 = override_of(1, 2);
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v1], 0);
        replica.finish_overlay_sync();
        let state_idx = replica.tables.entries[origin_idx].shown as usize;
        let BuildingPhase::InFlight(s1) = replica.tables.shown_states[state_idx].building else {
            panic!("S1 building");
        };
        // SAFETY: no worker thread started in `replica_of`.
        unsafe { replica.api.worker_side(Task::Chunk(s1)) }.finish(Outcome::Built);
        replica.complete(s1);
        assert_eq!(replica.tables.shown_states[state_idx].current, Some(s1));
        assert_eq!(replica.tables.entries[origin_idx].shown_slots, 1);

        let m1 = replica.tables.free_meshes.pop().expect("mesh slot");
        let mut sources = [NO_SLOT; NEIGHBOURS];
        sources[neighbour(0, 0, 0)] = s1;
        let job = MeshJob {
            pos: ORIGIN,
            version: 0,
            level: 0,
            sources,
            columns: replica.tables.entries[origin_idx].columns,
            ramp_cap: 0,
        };
        assert!(replica.api.request_mesh(m1, &job, 0));
        replica.tables.pins[s1 as usize] += 1;
        for col in job.columns {
            replica.tables.columns[col as usize].pins += 1;
        }
        replica.tables.mesh_owner[m1 as usize] = u32::try_from(origin_idx).expect("small");
        replica.tables.entries[origin_idx].drawing.job = Some(m1);
        replica.tables.entries[origin_idx].drawing.due = false;

        // Resident advances to v1 (another player's edit on voxel 2).
        replica.hear_edit(EditEvent { pos: ORIGIN, version: 1, index: 2, voxel: bare(1), hash: 0 });
        let edit_slot = replica.tables.entries[origin_idx].inflight.expect("edit inflight").slot;
        // SAFETY: no worker thread started.
        unsafe { replica.api.worker_side(Task::Chunk(edit_slot)) }.finish(Outcome::Ready { hash: 0 });
        replica.complete(edit_slot);

        // Sync overlays: sees resident v1 != S1's v0 while S1 is pinned -> takes fresh second slot S2 with 0 waits.
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v1], 0);
        replica.finish_overlay_sync();
        let BuildingPhase::InFlight(s2) = replica.tables.shown_states[state_idx].building else {
            panic!("rebuild on resident advance must acquire a fresh second slot while S1 is pinned");
        };
        assert_ne!(s2, s1);
        assert_eq!(replica.tables.shown_states[state_idx].current, Some(s1));
        assert_eq!(replica.tables.entries[origin_idx].shown_slots, 2);
        assert_eq!(replica.shown_slots_high_water(), 2);
        assert_eq!(replica.shown_slot_waits(), 0, "second slot available means no wait");

        // S2 completes: becomes current, retires S1 (still pinned), touches ORIGIN and neighbour.
        replica.tables.entries[neighbour_idx].drawing.due = false;
        // SAFETY: no worker thread started.
        unsafe { replica.api.worker_side(Task::Chunk(s2)) }.finish(Outcome::Built);
        replica.complete(s2);
        assert_eq!(replica.tables.shown_states[state_idx].current, Some(s2));
        assert_eq!(replica.tables.shown_states[state_idx].resident_version, 1);
        assert!(replica.tables.retired[s1 as usize], "S1 retired while still pinned by M1");
        assert!(replica.tables.entries[origin_idx].drawing.due);
        assert!(replica.tables.entries[neighbour_idx].drawing.due);

        // M1 (of superseded S1) completes: discarded, S1 returned to pool, ORIGIN stays due for S2.
        // SAFETY: test owns M1.
        unsafe { replica.api.worker_side(Task::Mesh(m1)) }.finish(Outcome::Built);
        replica.complete_mesh(m1);
        assert!(replica.tables.entries[origin_idx].drawing.mesh.is_none(), "superseded S1 mesh discarded");
        assert_eq!(replica.tables.entries[origin_idx].shown_slots, 1, "S1 freed on unpin");
        assert_eq!(replica.shown_slots_in_use(), 1);
        assert!(replica.tables.entries[origin_idx].drawing.due);
    }

    /// Task 2: Releasing after drawing across two shown slots never flickers back to a resident
    /// mesh below the landed version `V`, and settles cleanly once resident `>= V` is drawn.
    #[test]
    #[allow(unsafe_code, reason = "test completes worker-side handoffs directly with no worker thread")]
    fn release_without_flicker_across_two_slots_waits_for_landed_resident_mesh() {
        use crate::session::Outcome;

        clock::start();
        let spec = MorkSessionSpec { mesh_pages: 64, predicted_slots: 4, ..SPEC };
        let mut replica = replica_of(&spec);
        hold(&mut replica, 0, 0, &[0]);
        let origin_idx = replica.entry_of(ORIGIN).expect("held");

        // Build S1, pin it, rebuild into S2, complete S2, mark drawn, and land at V = 2.
        let v1 = override_of(1, 2);
        let v2 = override_of(2, 2);
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v1], 0);
        replica.finish_overlay_sync();
        let state_idx = replica.tables.entries[origin_idx].shown as usize;
        let BuildingPhase::InFlight(s1) = replica.tables.shown_states[state_idx].building else { panic!("S1") };
        assert_eq!(replica.pool.pop_work_for_test(), Some(Task::Chunk(s1)));
        // SAFETY: no worker thread started.
        unsafe { replica.api.worker_side(Task::Chunk(s1)) }.finish(Outcome::Built);
        replica.complete(s1);
        replica.tables.pins[s1 as usize] += 1;

        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v1, v2], 0);
        replica.finish_overlay_sync();
        let BuildingPhase::InFlight(s2) = replica.tables.shown_states[state_idx].building else { panic!("S2") };
        assert_ne!(s2, s1);
        // SAFETY: no worker thread started.
        unsafe { replica.api.worker_side(Task::Chunk(s2)) }.finish(Outcome::Built);
        replica.complete(s2);
        replica.tables.shown_states[state_idx].drawn = true;
        replica.drawn_observer.on_shown_drawn(ORIGIN);

        // Land at V = 2 and clear entries -> releasing with release_version = 2.
        replica.note_landed(ORIGIN, 2);
        replica.begin_overlay_sync();
        replica.finish_overlay_sync();
        assert!(replica.tables.entries[origin_idx].releasing);
        assert_eq!(replica.tables.entries[origin_idx].release_version, 2);
        assert_eq!(replica.tables.entries[origin_idx].shown, NO_SHOWN);
        assert_eq!(replica.shown_slots_in_use(), 1, "only pinned S1 remains in use");

        // Unpin S1 -> returns to pool; resident is still v0 < 2, so meshing waits and v1 mesh is discarded.
        replica.unpin(s1);
        assert_eq!(replica.shown_slots_in_use(), 0);
        assert!(!replica.settled(), "settled stays false while releasing");
        // Top ORIGIN's columns so `mesh(origin_idx)` can only wait on the releasing-version guard.
        for col in replica.tables.entries[origin_idx].columns {
            replica.tables.columns[col as usize].topped = true;
        }
        replica.tables.entries[origin_idx].drawing.due = true;
        assert!(matches!(replica.mesh(origin_idx), Err(NotMeshed::Waiting)));

        // Stale resident mesh at v1 (< 2) completing is discarded.
        let m_stale = replica.tables.free_meshes.pop().expect("mesh slot");
        let stale_job = MeshJob {
            pos: ORIGIN,
            version: 1,
            level: 0,
            sources: [NO_SLOT; NEIGHBOURS],
            columns: replica.tables.entries[origin_idx].columns,
            ramp_cap: 0,
        };
        assert!(replica.api.request_mesh(m_stale, &stale_job, 0));
        for col in stale_job.columns {
            replica.tables.columns[col as usize].pins += 1;
        }
        replica.tables.mesh_owner[m_stale as usize] = u32::try_from(origin_idx).expect("small");
        replica.tables.entries[origin_idx].drawing.job = Some(m_stale);
        // SAFETY: test owns m_stale.
        unsafe { replica.api.worker_side(Task::Mesh(m_stale)) }.finish(Outcome::Built);
        replica.complete_mesh(m_stale);
        assert!(replica.tables.entries[origin_idx].releasing);
        assert_eq!(replica.drawn_checks().resident_drawn_below_landed, 0);

        // Resident mesh at v2 (>= 2) completes and clears releasing.
        let m_landed = replica.tables.free_meshes.pop().expect("mesh slot");
        let landed_job = MeshJob { version: 2, ..stale_job };
        assert!(replica.api.request_mesh(m_landed, &landed_job, 0));
        for col in landed_job.columns {
            replica.tables.columns[col as usize].pins += 1;
        }
        replica.tables.mesh_owner[m_landed as usize] = u32::try_from(origin_idx).expect("small");
        replica.tables.entries[origin_idx].drawing.job = Some(m_landed);
        // SAFETY: test owns m_landed.
        unsafe { replica.api.worker_side(Task::Mesh(m_landed)) }.finish(Outcome::Built);
        replica.complete_mesh(m_landed);
        assert!(!replica.tables.entries[origin_idx].releasing);
        assert_eq!(replica.releasing_entries, 0);
        assert_eq!(replica.shown_slots_in_use(), 0);
        assert_eq!(replica.drawn_checks().resident_drawn_below_landed, 0);
    }

    /// Task 2: Rolling back a drawn prediction (`release_version == 0`) retires both shown slots,
    /// touches the chunk and its neighbours, and remeshes them from the resident slot.
    #[test]
    fn rollback_remesh_reverts_chunk_and_neighbour_to_resident_and_frees_both_slots() {
        clock::start();
        let spec = MorkSessionSpec { mesh_pages: 256, predicted_slots: 4, ..SPEC };
        let (mut replica, pool) = replica_and_pool(&spec);
        let worker = crate::workers::spawn(0, pool, &replica.shared.inbox);
        let neighbour_pos = ChunkPos::new(1, 0, 0);
        let origin_blocks = generated_at_origin();
        let mut neighbour_blocks = crate::world::chunk::air();
        let worldgen = crate::content::tests_support::test_shared().worldgen();
        crate::world::worldgen::Generator::new().generate_chunk(&worldgen, 1, neighbour_pos, &mut neighbour_blocks);
        let hash = |blocks: &Blocks| crate::world::codec::chunk_hash(blocks.iter().copied());
        replica.want(ORIGIN).expect("room");
        replica.want(neighbour_pos).expect("room");
        replica.on_event(Event::ChunkState {
            pos: ORIGIN,
            state: ChunkState { version: 0, hash: hash(&origin_blocks) },
            parcel: None,
        });
        replica.on_event(Event::ChunkState {
            pos: neighbour_pos,
            state: ChunkState { version: 0, hash: hash(&neighbour_blocks) },
            parcel: None,
        });
        for x in -1..=2 {
            for z in -1..=1 {
                let col = ColumnPos::new(x, z);
                if replica.column_index(col).is_some() {
                    let heights = [SEEDED; AREA];
                    let mut bytes = Vec::new();
                    encode_heights(&heights, &mut bytes);
                    let parcel = replica.shared.inbox.put(&bytes).expect("a free buffer");
                    replica.on_event(Event::ColumnState {
                        column: col,
                        state: ColumnState { version: 1, hash: crate::world::sky::heights_hash(&heights) },
                        parcel: Some(parcel),
                    });
                }
            }
        }
        advance_until(&mut replica, "initial meshes settled", Replica::settled);

        // Predict a first build into S1 and wait until both ORIGIN and neighbour draw from it.
        let target1 = VoxelPos::new(3, 3, 3);
        let target2 = VoxelPos::new(4, 3, 3);
        let new_block1 = other(origin_blocks[target1.index()]);
        let new_block2 = other(origin_blocks[target2.index()]);
        let v1 = OverlayVoxel { index: u16::try_from(target1.index()).expect("u16"), voxel: new_block1 };
        let v2 = OverlayVoxel { index: u16::try_from(target2.index()).expect("u16"), voxel: new_block2 };
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v1], 0);
        replica.finish_overlay_sync();
        advance_until(&mut replica, "S1 mesh drawn on ORIGIN and neighbour", |r| {
            r.drawn_checks().shown_meshes_drawn >= 1
                && r.mesh_version(ORIGIN).is_none()
                && r.mesh_version(neighbour_pos).is_none()
                && r.is_at_rest()
        });

        // Pin S1 (as if a mesh is still reading it) and issue a second overlay so ORIGIN acquires S2.
        let origin_idx = replica.entry_of(ORIGIN).expect("held");
        let neighbour_idx = replica.entry_of(neighbour_pos).expect("held");
        let state_idx = replica.tables.entries[origin_idx].shown as usize;
        let s1 = replica.tables.shown_states[state_idx].current.expect("S1 current");
        replica.tables.pins[s1 as usize] += 1;

        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v1, v2], 0);
        replica.finish_overlay_sync();
        advance_until(&mut replica, "S2 built and drawn while S1 stays pinned", |r| {
            r.shown_slots_high_water() == 2 && r.shown_slots_in_use() == 2 && r.is_at_rest()
        });
        assert_eq!(replica.tables.entries[origin_idx].shown_slots, 2);
        assert_eq!(replica.mesh_version(ORIGIN), None, "ORIGIN drawn from S2");
        assert_eq!(replica.mesh_version(neighbour_pos), None, "neighbour drawn from S2");

        // Rollback (denied: no note_landed, entries cleared) -> retires both S1 (pinned) and S2,
        // remeshes ORIGIN and neighbour from resident v0.
        replica.begin_overlay_sync();
        replica.finish_overlay_sync();
        assert!(replica.tables.entries[origin_idx].releasing);
        assert_eq!(replica.tables.entries[origin_idx].release_version, 0);
        assert!(replica.tables.entries[origin_idx].drawing.due);
        assert!(replica.tables.entries[neighbour_idx].drawing.due);
        assert!(replica.tables.retired[s1 as usize], "pinned S1 retired on rollback");
        assert_eq!(replica.shown_slots_in_use(), 1, "S2 freed immediately; only pinned S1 remains");

        replica.unpin(s1);
        advance_until(&mut replica, "rollback remesh settled", |r| {
            r.mesh_version(ORIGIN) == Some(0) && r.mesh_version(neighbour_pos) == Some(0) && r.settled()
        });
        assert_eq!(replica.shown_slots_in_use(), 0);
        assert_eq!(replica.shown_slots_high_water(), 2);
        assert_eq!(replica.drawn_checks().resident_source_while_writing, 0);
        assert_eq!(replica.drawn_checks().resident_drawn_below_landed, 0);

        pool.stop();
        worker.join().expect("worker ends");
    }

    /// Task 2: When both of a chunk's shown slots are pinned, further changes wait (counted once
    /// with wait length), never take a third slot, and run one rebuild from the entries of the
    /// moment when a pinned slot frees. Also verifies Item 3: a neighbour mesh of a superseded slot
    /// is re-listed via `due`/`listed` on completion.
    #[test]
    #[allow(unsafe_code, reason = "test completes worker-side handoffs directly with no worker thread")]
    fn pinned_old_slots_wait_at_two_and_run_one_rebuild_from_latest_entries_with_wait_length() {
        use crate::session::Outcome;

        clock::start();
        let spec = MorkSessionSpec { mesh_pages: 64, predicted_slots: 4, ..SPEC };
        let mut replica = replica_of(&spec);
        let neighbour_pos = ChunkPos::new(1, 0, 0);
        hold(&mut replica, 0, 0, &[0]);
        hold(&mut replica, 1, 0, &[0]);
        let origin_idx = replica.entry_of(ORIGIN).expect("held");
        let neighbour_idx = replica.entry_of(neighbour_pos).expect("held");

        let v1 = override_of(1, 2);
        let v2 = override_of(2, 2);
        let v3 = override_of(3, 2);
        let v4 = override_of(4, 2);

        // Build S1 and pin it with a neighbour mesh M_N.
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v1], 0);
        replica.finish_overlay_sync();
        let state_idx = replica.tables.entries[origin_idx].shown as usize;
        let BuildingPhase::InFlight(s1) = replica.tables.shown_states[state_idx].building else { panic!("S1") };
        assert_eq!(replica.pool.pop_work_for_test(), Some(Task::Chunk(s1)));
        // SAFETY: no worker thread started.
        unsafe { replica.api.worker_side(Task::Chunk(s1)) }.finish(Outcome::Built);
        replica.complete(s1);

        let m_n = replica.tables.free_meshes.pop().expect("mesh slot");
        let mut n_sources = [NO_SLOT; NEIGHBOURS];
        n_sources[neighbour(0, 0, 0)] = replica.tables.entries[neighbour_idx].resident.expect("res").slot;
        n_sources[neighbour(-1, 0, 0)] = s1;
        let n_job = MeshJob {
            pos: neighbour_pos,
            version: 0,
            level: 0,
            sources: n_sources,
            columns: replica.tables.entries[neighbour_idx].columns,
            ramp_cap: 0,
        };
        assert!(replica.api.request_mesh(m_n, &n_job, 0));
        replica.tables.pins[n_sources[neighbour(0, 0, 0)] as usize] += 1;
        replica.tables.pins[s1 as usize] += 1;
        for col in n_job.columns {
            replica.tables.columns[col as usize].pins += 1;
        }
        replica.tables.mesh_owner[m_n as usize] = u32::try_from(neighbour_idx).expect("small");
        replica.tables.entries[neighbour_idx].drawing.job = Some(m_n);
        replica.tables.entries[neighbour_idx].drawing.due = false;

        // Rebuild into S2 while S1 is pinned by M_N; complete S2 (retires S1, marks neighbour due) and pin S2.
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v1, v2], 0);
        replica.finish_overlay_sync();
        let BuildingPhase::InFlight(s2) = replica.tables.shown_states[state_idx].building else { panic!("S2") };
        // SAFETY: no worker thread started.
        unsafe { replica.api.worker_side(Task::Chunk(s2)) }.finish(Outcome::Built);
        replica.complete(s2);
        assert!(replica.tables.retired[s1 as usize]);
        assert!(replica.tables.entries[neighbour_idx].drawing.due, "touch marked neighbour due for S2");
        replica.tables.pins[s2 as usize] += 1;
        assert_eq!(replica.tables.entries[origin_idx].shown_slots, 2);

        // Two more changes arrive while BOTH S1 and S2 are pinned (pool still has 2 free slots).
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v1, v2, v3], 0);
        replica.finish_overlay_sync();
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v4], 0);
        replica.finish_overlay_sync();

        assert_eq!(replica.tables.entries[origin_idx].shown_slots, 2, "chunk never takes a third shown slot");
        assert_eq!(replica.shown_slots_in_use(), 2);
        assert_eq!(replica.shown_slot_waits(), 1, "one wait across multiple changes while both slots are pinned");
        assert_eq!(replica.tables.shown_states[state_idx].building, BuildingPhase::None);
        assert!(replica.tables.shown_states[state_idx].dirty);

        // Backdate wait_started_ns to 1 (deterministic, no sleep) to verify wait-length accounting
        // even in a fresh test process whose monotonic clock just started.
        replica.tables.shown_states[state_idx].wait_started_ns = 1;
        let expected_min_wait_ns = clock::now_ns().saturating_sub(1); // wall: synthetic

        // Complete M_N: unpins & frees S1, starts ONE rebuild from the latest entries `[v4]`,
        // records the wait duration, and re-lists neighbour_pos via `due` to remesh with S2.
        replica.tables.to_mesh.clear();
        replica.tables.entries[neighbour_idx].drawing.listed = false;
        // SAFETY: test owns M_N.
        unsafe { replica.api.worker_side(Task::Mesh(m_n)) }.finish(Outcome::Built);
        replica.complete_mesh(m_n);

        assert!(
            matches!(replica.tables.shown_states[state_idx].building, BuildingPhase::InFlight(_)),
            "freeing pinned S1 immediately starts one rebuild"
        );
        assert_eq!(replica.tables.shown_states[state_idx].built_len, 1, "built from entries of the moment");
        assert_eq!(replica.tables.shown_states[state_idx].built[0], v4);
        assert!(
            replica.shown_slot_wait_ns_total() >= expected_min_wait_ns
                && replica.shown_slot_wait_ns_total() > 0
                && replica.shown_slot_wait_ns_max() == replica.shown_slot_wait_ns_total(),
            "wait length recorded: total={} max={} expected>={expected_min_wait_ns}",
            replica.shown_slot_wait_ns_total(),
            replica.shown_slot_wait_ns_max()
        );
        assert!(
            replica.tables.entries[neighbour_idx].drawing.due && replica.tables.entries[neighbour_idx].drawing.listed,
            "neighbour mesh of superseded S1 is re-listed via due/listed on completion"
        );

        // `clear_shown_peaks` resets high-water to slots in use and zeroes max wait while keeping cumulative waits.
        assert_eq!(replica.shown_slots_high_water(), 2);
        assert!(replica.shown_slot_wait_ns_max() > 0);
        let in_use_before = replica.shown_slots_in_use();
        let waits_before = replica.shown_slot_waits();
        replica.clear_shown_peaks();
        assert_eq!(replica.shown_slots_high_water(), in_use_before);
        assert_eq!(replica.shown_slot_wait_ns_max(), 0);
        assert_eq!(replica.shown_slot_waits(), waits_before);
    }

    /// Task 2: A new build in a chunk whose slots were released (`shown == NO_SHOWN`) while both
    /// are still pinned keeps its landed judgement (`can_show_chunk == true`), waits without
    /// taking a third slot or falling back to resident, and draws late once a pinned slot frees.
    #[test]
    #[allow(unsafe_code, reason = "test completes worker-side handoffs directly with no worker thread")]
    fn a_landed_guess_when_both_released_slots_are_still_pinned_is_drawn_late() {
        use crate::session::Outcome;

        clock::start();
        let spec = MorkSessionSpec { mesh_pages: 64, predicted_slots: 4, ..SPEC };
        let mut replica = replica_of(&spec);
        hold(&mut replica, 0, 0, &[0]);
        let origin_idx = replica.entry_of(ORIGIN).expect("held");

        let v1 = override_of(1, 2);
        let v2 = override_of(2, 2);
        let v3 = override_of(3, 2);

        // Acquire S1 (pinned) and S2 (pinned), then clear_overlay so both are retired & pinned.
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v1], 0);
        replica.finish_overlay_sync();
        let state_idx = replica.tables.entries[origin_idx].shown as usize;
        let BuildingPhase::InFlight(s1) = replica.tables.shown_states[state_idx].building else { panic!("S1") };
        assert_eq!(replica.pool.pop_work_for_test(), Some(Task::Chunk(s1)));
        // SAFETY: no worker thread started.
        unsafe { replica.api.worker_side(Task::Chunk(s1)) }.finish(Outcome::Built);
        replica.complete(s1);
        replica.tables.pins[s1 as usize] += 1;

        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v1, v2], 0);
        replica.finish_overlay_sync();
        let BuildingPhase::InFlight(s2) = replica.tables.shown_states[state_idx].building else { panic!("S2") };
        // SAFETY: no worker thread started.
        unsafe { replica.api.worker_side(Task::Chunk(s2)) }.finish(Outcome::Built);
        replica.complete(s2);
        replica.tables.pins[s2 as usize] += 1;

        // Release both slots while both remain pinned.
        replica.begin_overlay_sync();
        replica.finish_overlay_sync();
        assert_eq!(replica.tables.entries[origin_idx].shown, NO_SHOWN);
        assert_eq!(replica.tables.entries[origin_idx].shown_slots, 2);
        assert!(replica.tables.retired[s1 as usize] && replica.tables.retired[s2 as usize]);

        // A new build arrives while both released slots are still pinned: still allowed to predict
        // (empty-pool `can_show_chunk` via `shown_slots > 0` is pinned in
        // `unpredicted_only_when_chunk_has_no_shown_slot_and_pool_is_empty`; here the pool has 2
        // free slots so we also pin that ORIGIN does not take a 3rd slot).
        assert!(replica.can_show_chunk(ORIGIN), "landed guess allowed while both released slots are pinned");
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v3], 0);
        replica.finish_overlay_sync();
        let new_state = replica.tables.entries[origin_idx].shown as usize;
        assert_eq!(replica.tables.entries[origin_idx].shown_slots, 2, "must not take a third slot");
        assert_eq!(replica.tables.shown_states[new_state].building, BuildingPhase::None);
        assert!(replica.tables.shown_states[new_state].dirty);
        assert_eq!(replica.shown_slot_waits(), 1);
        // Light ORIGIN's columns so `mesh(origin_idx)` can only return `Waiting` due to the shown slot.
        for col in replica.tables.entries[origin_idx].columns {
            replica.tables.columns[col as usize].topped = true;
        }
        // Must not fall back to meshing resident while waiting.
        replica.tables.entries[origin_idx].drawing.due = true;
        assert!(matches!(replica.mesh(origin_idx), Err(NotMeshed::Waiting)));
        assert_eq!(replica.drawn_checks().resident_source_while_writing, 0);

        // Once S1 unpins and frees, the late guess immediately starts building, completes, and draws.
        while replica.pool.pop_work_for_test().is_some() {}
        replica.unpin(s1);
        assert_eq!(replica.tables.shown_states[new_state].building, BuildingPhase::InFlight(s1));
        assert_eq!(replica.tables.shown_states[new_state].built_len, 1);
        assert_eq!(replica.tables.shown_states[new_state].built[0], v3);
        assert_eq!(replica.pool.pop_work_for_test(), Some(Task::Chunk(s1)));
        replica.tables.entries[origin_idx].drawing.due = false;
        // SAFETY: no worker thread started.
        unsafe { replica.api.worker_side(Task::Chunk(s1)) }.finish(Outcome::Built);
        replica.complete(s1);
        assert_eq!(replica.tables.shown_states[new_state].current, Some(s1));
        assert!(replica.tables.entries[origin_idx].drawing.due, "completing late S1 marks ORIGIN due");

        assert!(replica.mesh(origin_idx).is_ok(), "late guess meshes once S1 completes");
        let m_late = replica.tables.entries[origin_idx].drawing.job.expect("late mesh job");
        assert_eq!(replica.api.mesh_job(m_late).sources[neighbour(0, 0, 0)], s1, "late mesh reads S1");
        assert_eq!(replica.pool.pop_work_for_test(), Some(Task::Mesh(m_late)));
        // SAFETY: no worker thread started.
        unsafe { replica.api.worker_side(Task::Mesh(m_late)) }.finish(Outcome::Built);
        replica.complete_mesh(m_late);
        assert!(replica.tables.shown_states[new_state].drawn, "late guess is drawn");
        assert!(replica.tables.entries[origin_idx].drawing.mesh.expect("late mesh published").shown);
        assert_eq!(replica.drawn_checks().shown_meshes_drawn, 1);
        assert_eq!(replica.drawn_checks().resident_source_while_writing, 0);
    }

    /// Task 2: A chunk already drawing from a shown slot waits on it when the pool is empty, never
    /// falls back to its resident slot, and rebuilds in place once unpinned.
    #[test]
    #[allow(unsafe_code, reason = "test completes worker-side handoffs directly with no worker thread")]
    fn a_chunk_drawing_from_a_shown_slot_waits_with_pool_empty_and_never_falls_back_to_resident() {
        use crate::session::Outcome;

        clock::start();
        let spec = MorkSessionSpec { mesh_pages: 64, predicted_slots: 1, ..SPEC };
        let mut replica = replica_of(&spec);
        hold(&mut replica, 0, 0, &[0]);
        let origin_idx = replica.entry_of(ORIGIN).expect("held");

        let v1 = override_of(1, 2);
        let v2 = override_of(2, 2);
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v1], 0);
        replica.finish_overlay_sync();
        let state_idx = replica.tables.entries[origin_idx].shown as usize;
        let BuildingPhase::InFlight(s1) = replica.tables.shown_states[state_idx].building else { panic!("S1") };
        assert_eq!(replica.pool.pop_work_for_test(), Some(Task::Chunk(s1)));
        // SAFETY: no worker thread started.
        unsafe { replica.api.worker_side(Task::Chunk(s1)) }.finish(Outcome::Built);
        replica.complete(s1);
        replica.tables.shown_states[state_idx].drawn = true;
        replica.drawn_observer.on_shown_drawn(ORIGIN);
        replica.tables.pins[s1 as usize] += 1;
        assert!(replica.tables.free_shown_slots.is_empty());

        // Light ORIGIN's columns so `mesh(origin_idx)` can only return `Waiting` due to the shown slot.
        for col in replica.tables.entries[origin_idx].columns {
            replica.tables.columns[col as usize].topped = true;
        }
        // New build in ORIGIN while pool is empty: predicted (can_show_chunk == true), waits on S1.
        assert!(replica.can_show_chunk(ORIGIN));
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v1, v2], 0);
        replica.finish_overlay_sync();
        assert_eq!(replica.shown_slot_waits(), 1);
        assert!(replica.tables.shown_states[state_idx].dirty);
        replica.tables.entries[origin_idx].drawing.due = true;
        assert!(matches!(replica.mesh(origin_idx), Err(NotMeshed::Waiting)));
        assert_eq!(replica.drawn_checks().resident_source_while_writing, 0);

        // Pool stays empty, yet unpinning S1 reuses S1 in place and rebuilds.
        replica.unpin(s1);
        assert_eq!(replica.tables.shown_states[state_idx].building, BuildingPhase::InFlight(s1));
        assert_eq!(replica.tables.shown_states[state_idx].built_len, 2);
    }

    /// Task 2: A build is sent unpredicted (`can_show_chunk == false`) only when its chunk has no
    /// shown slot (neither active nor still pinned after release) and the pool has none free.
    #[test]
    #[allow(unsafe_code, reason = "test completes worker-side handoffs directly with no worker thread")]
    fn unpredicted_only_when_chunk_has_no_shown_slot_and_pool_is_empty() {
        use crate::session::Outcome;

        clock::start();
        let spec = MorkSessionSpec { mesh_pages: 64, predicted_slots: 2, ..SPEC };
        let mut replica = replica_of(&spec);
        let other = ChunkPos::new(1, 0, 0);
        hold(&mut replica, 0, 0, &[0]);
        hold(&mut replica, 1, 0, &[0]);
        let origin_idx = replica.entry_of(ORIGIN).expect("held");

        let v1 = override_of(1, 2);
        let v2 = override_of(2, 2);

        // Fill the 2-slot pool with ORIGIN's two slots (both pinned), then release ORIGIN's ShownState.
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v1], 0);
        replica.finish_overlay_sync();
        let state_idx = replica.tables.entries[origin_idx].shown as usize;
        let BuildingPhase::InFlight(s1) = replica.tables.shown_states[state_idx].building else { panic!("S1") };
        assert_eq!(replica.pool.pop_work_for_test(), Some(Task::Chunk(s1)));
        // SAFETY: no worker thread started.
        unsafe { replica.api.worker_side(Task::Chunk(s1)) }.finish(Outcome::Built);
        replica.complete(s1);
        replica.tables.pins[s1 as usize] += 1;

        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v1, v2], 0);
        replica.finish_overlay_sync();
        let BuildingPhase::InFlight(s2) = replica.tables.shown_states[state_idx].building else { panic!("S2") };
        // SAFETY: no worker thread started.
        unsafe { replica.api.worker_side(Task::Chunk(s2)) }.finish(Outcome::Built);
        replica.complete(s2);
        replica.tables.pins[s2 as usize] += 1;

        // Release ORIGIN: shown == NO_SHOWN, yet ORIGIN still has 2 pinned shown slots while pool is empty.
        replica.begin_overlay_sync();
        replica.finish_overlay_sync();
        assert!(replica.tables.free_shown_slots.is_empty());
        assert_eq!(replica.tables.entries[origin_idx].shown, NO_SHOWN);
        assert!(
            replica.can_show_chunk(ORIGIN),
            "chunk with released-but-pinned shown slots is still predicted even with pool empty"
        );
        assert!(!replica.can_show_chunk(other), "chunk with no shown slot when pool is empty must go unpredicted");

        // Once one slot frees, `other` can predict again.
        replica.unpin(s1);
        assert!(replica.can_show_chunk(other), "once a slot frees, another chunk can predict again");
    }

    /// Overarching review 49 Finding 2: `complete_overlay` and `clear_overlay` only change shown
    /// meshes, not `entry.resident`, so they must not schedule redundant actor-light jobs or bump
    /// `light_changes` while `resident` is unchanged.
    #[test]
    fn overlay_completion_and_release_do_not_relight_unchanged_resident() {
        clock::start();
        let spec = MorkSessionSpec { mesh_pages: 256, predicted_slots: 4, ..SPEC };
        let (mut replica, pool) = replica_and_pool(&spec);
        let worker = crate::workers::spawn(0, pool, &replica.shared.inbox);
        let origin_blocks = generated_at_origin();
        let origin_hash = crate::world::codec::chunk_hash(origin_blocks.iter().copied());
        replica.want(ORIGIN).expect("room");
        replica.on_event(Event::ChunkState {
            pos: ORIGIN,
            state: ChunkState { version: 0, hash: origin_hash },
            parcel: None,
        });
        for x in -1..=1 {
            for z in -1..=1 {
                let col = ColumnPos::new(x, z);
                if replica.column_index(col).is_some() {
                    let heights = [SEEDED; AREA];
                    let mut bytes = Vec::new();
                    encode_heights(&heights, &mut bytes);
                    let parcel = replica.shared.inbox.put(&bytes).expect("a free buffer");
                    replica.on_event(Event::ColumnState {
                        column: col,
                        state: ColumnState { version: 1, hash: crate::world::sky::heights_hash(&heights) },
                        parcel: Some(parcel),
                    });
                }
            }
        }
        let feet = standing_place();
        frame(&mut replica, &[carrier(3, 1, feet, 8)]);
        advance_until(&mut replica, "initial ground and carried light settled", |r| {
            r.settled() && r.light_slots().next().is_some()
        });

        let lit_before = pool.stats().lit;
        let changes_before = replica.light_changes();

        // Build and draw a shown overlay over ORIGIN while resident is unchanged.
        let target = VoxelPos::new(3, 3, 3);
        let new_block = other(origin_blocks[target.index()]);
        let v1 = OverlayVoxel { index: u16::try_from(target.index()).expect("u16"), voxel: new_block };
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v1], 0);
        replica.finish_overlay_sync();
        advance_until(&mut replica, "overlay mesh drawn", |r| {
            r.drawn_checks().shown_meshes_drawn >= 1 && r.is_at_rest()
        });
        assert_eq!(pool.stats().lit, lit_before, "complete_overlay must not schedule light jobs");
        assert_eq!(replica.light_changes(), changes_before, "complete_overlay must not bump light_changes");

        // Clear the overlay (rollback) and settle back to the unchanged resident chunk.
        replica.begin_overlay_sync();
        replica.finish_overlay_sync();
        advance_until(&mut replica, "rollback mesh settled", Replica::settled);
        assert_eq!(pool.stats().lit, lit_before, "clear_overlay must not schedule light jobs");
        assert_eq!(replica.light_changes(), changes_before, "clear_overlay must not bump light_changes");

        pool.stop();
        worker.join().expect("worker ends");
    }

    /// Task 2 review Must 1: An in-flight neighbour mesh that read an adjacent chunk's shown slot
    /// must be discarded (never published) if that neighbour's shown slot was superseded (`S1 -> S2`)
    /// or rolled back (`shown == NO_SHOWN`) before the mesh completes.
    #[test]
    #[allow(unsafe_code, reason = "test completes worker-side handoffs directly with no worker thread")]
    fn an_in_flight_neighbour_mesh_of_retired_or_superseded_shown_slot_is_discarded() {
        use crate::session::Outcome;

        clock::start();
        let spec = MorkSessionSpec { mesh_pages: 64, predicted_slots: 4, ..SPEC };
        let mut replica = replica_of(&spec);
        let neighbour_pos = ChunkPos::new(1, 0, 0);
        hold(&mut replica, 0, 0, &[0]);
        hold(&mut replica, 1, 0, &[0]);
        let origin_idx = replica.entry_of(ORIGIN).expect("held");
        let neighbour_idx = replica.entry_of(neighbour_pos).expect("held");

        let v1 = override_of(1, 2);
        let v2 = override_of(2, 2);

        // Case A: ORIGIN builds S1, neighbour starts M1 reading S1, ORIGIN supersedes S1 with S2.
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v1], 0);
        replica.finish_overlay_sync();
        let state_idx = replica.tables.entries[origin_idx].shown as usize;
        let BuildingPhase::InFlight(s1) = replica.tables.shown_states[state_idx].building else { panic!("S1") };
        assert_eq!(replica.pool.pop_work_for_test(), Some(Task::Chunk(s1)));
        // SAFETY: no worker thread started.
        unsafe { replica.api.worker_side(Task::Chunk(s1)) }.finish(Outcome::Built);
        replica.complete(s1);

        let m1 = replica.tables.free_meshes.pop().expect("mesh slot");
        let mut sources1 = [NO_SLOT; NEIGHBOURS];
        sources1[neighbour(0, 0, 0)] = replica.tables.entries[neighbour_idx].resident.expect("res").slot;
        sources1[neighbour(-1, 0, 0)] = s1;
        let job1 = MeshJob {
            pos: neighbour_pos,
            version: 0,
            level: 0,
            sources: sources1,
            columns: replica.tables.entries[neighbour_idx].columns,
            ramp_cap: 0,
        };
        assert!(replica.api.request_mesh(m1, &job1, 0));
        replica.tables.pins[sources1[neighbour(0, 0, 0)] as usize] += 1;
        replica.tables.pins[s1 as usize] += 1;
        for col in job1.columns {
            replica.tables.columns[col as usize].pins += 1;
        }
        replica.tables.mesh_owner[m1 as usize] = u32::try_from(neighbour_idx).expect("small");
        replica.tables.entries[neighbour_idx].drawing.job = Some(m1);
        replica.tables.entries[neighbour_idx].drawing.due = false;

        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v1, v2], 0);
        replica.finish_overlay_sync();
        let BuildingPhase::InFlight(s2) = replica.tables.shown_states[state_idx].building else { panic!("S2") };
        // SAFETY: no worker thread started.
        unsafe { replica.api.worker_side(Task::Chunk(s2)) }.finish(Outcome::Built);
        replica.complete(s2);
        assert_eq!(replica.tables.shown_states[state_idx].current, Some(s2));

        replica.tables.to_mesh.clear();
        replica.tables.entries[neighbour_idx].drawing.listed = false;
        // SAFETY: test owns m1.
        unsafe { replica.api.worker_side(Task::Mesh(m1)) }.finish(Outcome::Built);
        replica.complete_mesh(m1);
        assert!(
            replica.tables.entries[neighbour_idx].drawing.mesh.is_none(),
            "superseded neighbour shown mesh must be discarded, not published"
        );
        assert!(
            replica.tables.entries[neighbour_idx].drawing.due && replica.tables.entries[neighbour_idx].drawing.listed,
            "discarded neighbour mesh must re-list neighbour for remesh"
        );

        // Case B: neighbour starts M2 reading S2, ORIGIN rolls back (`shown == NO_SHOWN`).
        let m2 = replica.tables.free_meshes.pop().expect("mesh slot");
        let mut sources2 = [NO_SLOT; NEIGHBOURS];
        sources2[neighbour(0, 0, 0)] = replica.tables.entries[neighbour_idx].resident.expect("res").slot;
        sources2[neighbour(-1, 0, 0)] = s2;
        let job2 = MeshJob {
            pos: neighbour_pos,
            version: 0,
            level: 0,
            sources: sources2,
            columns: replica.tables.entries[neighbour_idx].columns,
            ramp_cap: 0,
        };
        assert!(replica.api.request_mesh(m2, &job2, 0));
        replica.tables.pins[sources2[neighbour(0, 0, 0)] as usize] += 1;
        replica.tables.pins[s2 as usize] += 1;
        for col in job2.columns {
            replica.tables.columns[col as usize].pins += 1;
        }
        replica.tables.mesh_owner[m2 as usize] = u32::try_from(neighbour_idx).expect("small");
        replica.tables.entries[neighbour_idx].drawing.job = Some(m2);
        replica.tables.entries[neighbour_idx].drawing.due = false;

        replica.begin_overlay_sync();
        replica.finish_overlay_sync();
        assert_eq!(replica.tables.entries[origin_idx].shown, NO_SHOWN);

        replica.tables.to_mesh.clear();
        replica.tables.entries[neighbour_idx].drawing.listed = false;
        // SAFETY: test owns m2.
        unsafe { replica.api.worker_side(Task::Mesh(m2)) }.finish(Outcome::Built);
        replica.complete_mesh(m2);
        assert!(
            replica.tables.entries[neighbour_idx].drawing.mesh.is_none(),
            "rolled-back neighbour shown mesh must be discarded, not published"
        );
        assert!(
            replica.tables.entries[neighbour_idx].drawing.due && replica.tables.entries[neighbour_idx].drawing.listed,
            "discarded neighbour mesh must re-list neighbour for remesh"
        );
    }

    /// Task 2 review Must 1: A neighbour mesh built from an adjacent chunk's shown slot sets
    /// `Mesh::shown = true` (so `mesh_version` is `None`) and holds `Replica::settled()` false
    /// until replaced by a resident-only mesh or `unwant`ed.
    #[test]
    #[allow(unsafe_code, reason = "test completes worker-side handoffs directly with no worker thread")]
    fn neighbour_mesh_from_shown_slot_marks_mesh_shown_and_holds_settled_false() {
        use crate::session::Outcome;

        clock::start();
        let spec = MorkSessionSpec { mesh_pages: 64, predicted_slots: 4, ..SPEC };
        let mut replica = replica_of(&spec);
        let neighbour_pos = ChunkPos::new(1, 0, 0);
        hold(&mut replica, 0, 0, &[0]);
        hold(&mut replica, 1, 0, &[0]);
        let origin_idx = replica.entry_of(ORIGIN).expect("held");
        let neighbour_idx = replica.entry_of(neighbour_pos).expect("held");

        // Clear any initial worklists so only our explicit jobs affect `is_at_rest()`.
        replica.tables.to_mesh.clear();
        for idx in [origin_idx, neighbour_idx] {
            replica.tables.entries[idx].drawing.listed = false;
            replica.tables.entries[idx].drawing.due = false;
        }
        assert!(replica.settled(), "baseline replica is settled");

        let v1 = override_of(1, 2);
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v1], 0);
        replica.finish_overlay_sync();
        let state_idx = replica.tables.entries[origin_idx].shown as usize;
        let BuildingPhase::InFlight(s1) = replica.tables.shown_states[state_idx].building else { panic!("S1") };
        assert_eq!(replica.pool.pop_work_for_test(), Some(Task::Chunk(s1)));
        // SAFETY: no worker thread started.
        unsafe { replica.api.worker_side(Task::Chunk(s1)) }.finish(Outcome::Built);
        replica.complete(s1);

        let complete_neighbour_mesh = |replica: &mut Replica, origin_source: u32| {
            let mesh = replica.tables.free_meshes.pop().expect("mesh slot");
            let mut sources = [NO_SLOT; NEIGHBOURS];
            sources[neighbour(0, 0, 0)] = replica.tables.entries[neighbour_idx].resident.expect("res").slot;
            sources[neighbour(-1, 0, 0)] = origin_source;
            let job = MeshJob {
                pos: neighbour_pos,
                version: 0,
                level: 0,
                sources,
                columns: replica.tables.entries[neighbour_idx].columns,
                ramp_cap: 0,
            };
            assert!(replica.api.request_mesh(mesh, &job, 0));
            replica.tables.pins[sources[neighbour(0, 0, 0)] as usize] += 1;
            replica.tables.pins[origin_source as usize] += 1;
            for col in job.columns {
                replica.tables.columns[col as usize].pins += 1;
            }
            replica.tables.mesh_owner[mesh as usize] = u32::try_from(neighbour_idx).expect("small");
            replica.tables.entries[neighbour_idx].drawing.job = Some(mesh);
            // SAFETY: test owns `mesh`.
            unsafe { replica.api.worker_side(Task::Mesh(mesh)) }.finish(Outcome::Built);
            replica.complete_mesh(mesh);
        };

        // Publish a neighbour mesh reading neighbour's resident + ORIGIN's current shown slot S1.
        complete_neighbour_mesh(&mut replica, s1);

        assert!(
            replica.tables.entries[neighbour_idx].drawing.mesh.expect("published").shown,
            "neighbour mesh reading a shown slot must set Mesh::shown = true"
        );
        assert_eq!(
            replica.mesh_version(neighbour_pos),
            None,
            "shown-sourced neighbour mesh must not report a resident mesh_version"
        );

        // Roll back ORIGIN so shown_entries == 0, releasing_entries == 0, shown_slots_in_use == 0,
        // and drain to_mesh so is_at_rest() == true while neighbour still draws its shown-sourced mesh.
        replica.begin_overlay_sync();
        replica.finish_overlay_sync();
        replica.tables.to_mesh.clear();
        for idx in [origin_idx, neighbour_idx] {
            replica.tables.entries[idx].drawing.listed = false;
            replica.tables.entries[idx].drawing.due = false;
        }
        assert!(replica.is_at_rest() && replica.lights_settled());
        assert_eq!((replica.shown_entries, replica.releasing_entries, replica.shown_slots_in_use()), (0, 0, 0));
        assert!(!replica.settled(), "settled must stay false while a drawn mesh is shown-sourced");

        // Replace neighbour's shown-sourced mesh with a resident-only mesh -> settled becomes true.
        let origin_res = replica.tables.entries[origin_idx].resident.expect("res").slot;
        complete_neighbour_mesh(&mut replica, origin_res);

        assert_eq!(replica.mesh_version(neighbour_pos), Some(0));
        assert!(replica.settled(), "replacing shown-sourced mesh with resident mesh restores settled");

        // Also verify `unwant` decrements the shown-mesh counter.
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v1], 0);
        replica.finish_overlay_sync();
        let state_idx2 = replica.tables.entries[origin_idx].shown as usize;
        let BuildingPhase::InFlight(s2) = replica.tables.shown_states[state_idx2].building else { panic!("S2") };
        assert_eq!(replica.pool.pop_work_for_test(), Some(Task::Chunk(s2)));
        // SAFETY: no worker thread started.
        unsafe { replica.api.worker_side(Task::Chunk(s2)) }.finish(Outcome::Built);
        replica.complete(s2);

        complete_neighbour_mesh(&mut replica, s2);

        replica.begin_overlay_sync();
        replica.finish_overlay_sync();
        replica.tables.to_mesh.clear();
        for idx in [origin_idx, neighbour_idx] {
            replica.tables.entries[idx].drawing.listed = false;
            replica.tables.entries[idx].drawing.due = false;
        }
        assert!(!replica.settled(), "shown-sourced mesh still holds settled false before unwant");
        replica.tables.entries[neighbour_idx].resident = None;
        replica.unwant(neighbour_pos).expect("held");
        assert!(replica.settled(), "unwanting a shown-sourced mesh restores settled");
    }

    /// Task 2 verify Must 1: `unwant`ing a chunk that holds a shown slot must mark every surviving
    /// neighbour that drew a shown-sourced mesh as due and list it, so the neighbour remeshes to
    /// resident, `shown_meshes` returns to 0, and `Replica::settled()` turns true again.
    #[test]
    #[allow(unsafe_code, reason = "test completes worker-side handoffs directly with no worker thread")]
    fn unwanting_shown_slot_owner_remeshes_shown_sourced_neighbour_and_settles() {
        use crate::session::Outcome;

        clock::start();
        let spec = MorkSessionSpec { mesh_pages: 64, predicted_slots: 4, ..SPEC };
        let mut replica = replica_of(&spec);
        let neighbour_pos = ChunkPos::new(1, 0, 0);
        hold(&mut replica, 0, 0, &[0]);
        hold(&mut replica, 1, 0, &[0]);
        let origin_idx = replica.entry_of(ORIGIN).expect("held");
        let neighbour_idx = replica.entry_of(neighbour_pos).expect("held");
        for idx in [origin_idx, neighbour_idx] {
            for col in replica.tables.entries[idx].columns {
                replica.tables.columns[col as usize].topped = true;
            }
        }
        replica.tables.to_mesh.clear();
        for idx in [origin_idx, neighbour_idx] {
            replica.tables.entries[idx].drawing.listed = false;
            replica.tables.entries[idx].drawing.due = false;
        }
        assert!(replica.settled(), "baseline replica is settled");

        // Build shown slot S1 on ORIGIN.
        let v1 = override_of(1, 2);
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[v1], 0);
        replica.finish_overlay_sync();
        let state_idx = replica.tables.entries[origin_idx].shown as usize;
        let BuildingPhase::InFlight(s1) = replica.tables.shown_states[state_idx].building else { panic!("S1") };
        assert_eq!(replica.pool.pop_work_for_test(), Some(Task::Chunk(s1)));
        // SAFETY: no worker thread started.
        unsafe { replica.api.worker_side(Task::Chunk(s1)) }.finish(Outcome::Built);
        replica.complete(s1);

        // Advance and complete the shown-sourced meshes for ORIGIN and neighbour.
        replica.advance();
        while let Some(task) = replica.pool.pop_work_for_test() {
            // SAFETY: no worker thread started.
            unsafe { replica.api.worker_side(task) }.finish(Outcome::Built);
            let Task::Mesh(m) = task else { panic!("expected mesh task, got {task:?}") };
            replica.complete_mesh(m);
        }

        assert_ne!(replica.tables.entries[origin_idx].shown, NO_SHOWN);
        assert!(
            replica.tables.entries[neighbour_idx].drawing.mesh.expect("neighbour meshed").shown,
            "neighbour mesh read ORIGIN's shown slot"
        );
        assert!(!replica.tables.entries[neighbour_idx].drawing.due);
        assert!(replica.tables.entries[neighbour_idx].drawing.job.is_none());
        assert_eq!(replica.mesh_version(neighbour_pos), None);
        assert!(!replica.settled());

        // Unwant ORIGIN while it still holds its shown slot (`hold` seeded a synthetic resident
        // slot with no delivered worker completion, so clear it before `unwant`).
        replica.tables.entries[origin_idx].resident = None;
        replica.unwant(ORIGIN).expect("held");
        assert!(
            replica.tables.entries[neighbour_idx].drawing.due,
            "surviving shown-sourced neighbour must be marked due when shown-slot owner is unwanted"
        );
        assert!(
            replica.tables.entries[neighbour_idx].drawing.listed,
            "surviving shown-sourced neighbour must be listed to remesh"
        );

        // Advance and complete the neighbour's remesh to resident.
        replica.advance();
        let Task::Mesh(remesh) = replica.pool.pop_work_for_test().expect("neighbour remesh submitted") else {
            panic!("expected neighbour mesh task");
        };
        // SAFETY: no worker thread started.
        unsafe { replica.api.worker_side(Task::Mesh(remesh)) }.finish(Outcome::Built);
        replica.complete_mesh(remesh);

        assert!(
            !replica.tables.entries[neighbour_idx].drawing.mesh.expect("remeshed").shown,
            "remeshed neighbour must be resident-only"
        );
        assert_eq!(replica.mesh_version(neighbour_pos), Some(0));
        assert_eq!(replica.shown_meshes, 0);
        assert_eq!(replica.shown_slots_in_use(), 0);
        assert!(replica.settled(), "replica must settle after shown-slot owner is unwanted and neighbour remeshes");
    }

    /// Another player's edit arriving for a chunk that holds a predicted overlay advances resident
    /// from V=0 to V=1 and triggers a shown-slot rebuild over V=1 so both edits appear in the shown slot.
    #[test]
    fn another_players_edit_into_a_predicted_chunk_rebuilds_shown_slot_over_new_resident() {
        let spec = MorkSessionSpec {
            squares: 0,
            square_buildings: 0,
            square_doors: 0,
            resident_chunks: 4,
            spare_slots: 2,
            actors: 0,
            remote_actors: 0,
            columns: 9,
            mesh_pages: 32,
            predicted_builds: 8,
            predicted_slots: 4,
        };
        let (mut replica, pool) = replica_and_pool(&spec);
        let worker = crate::workers::spawn(0, pool, &replica.shared.inbox);
        let stone = crate::content::tests_support::test_block("stone");
        let mut origin_blocks = generated_at_origin();
        let hash = |blocks: &Blocks| crate::world::codec::chunk_hash(blocks.iter().copied());
        let origin_state = ChunkState { version: 0, hash: hash(&origin_blocks) };

        replica.want(ORIGIN).expect("fits");
        replica.on_event(Event::ChunkState { pos: ORIGIN, state: origin_state, parcel: None });
        advance_until(&mut replica, "ORIGIN resident at V=0", |r| {
            r.chunk(ORIGIN).is_some_and(|c| c.state.version == 0)
        });

        // Player A predicts a stone block at voxel X = (2, 2, 2).
        let x = VoxelPos::new(2, 2, 2);
        let x_block = bare(if origin_blocks[x.index()].block() == stone { AIR } else { stone });
        let overlay = [OverlayVoxel { index: u16::try_from(x.index()).expect("u16"), voxel: x_block }];
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &overlay, 0);
        replica.finish_overlay_sync();
        advance_until(&mut replica, "initial shown slot built at V=0", |r| r.overlay_jobs() == 1 && r.is_at_rest());

        // Player B edits voxel Z = (4, 4, 4) in ORIGIN, advancing resident to V=1.
        let z = VoxelPos::new(4, 4, 4);
        let z_block = bare(if origin_blocks[z.index()].block() == stone { AIR } else { stone });
        origin_blocks[z.index()] = z_block;
        let v1_hash = hash(&origin_blocks);
        replica.hear_edit(EditEvent {
            pos: ORIGIN,
            version: 1,
            index: u16::try_from(z.index()).expect("u16"),
            voxel: z_block,
            hash: v1_hash,
        });
        advance_until(&mut replica, "resident edit to V=1 applied", |r| {
            r.chunk(ORIGIN).is_some_and(|c| c.state.version == 1)
        });

        // Next pump's sync_overlays sees resident_version (0) != 1 and rebuilds the shown slot over V=1.
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &overlay, 0);
        replica.finish_overlay_sync();
        advance_until(&mut replica, "shown slot rebuilt over V=1", |r| r.overlay_jobs() == 2 && r.is_at_rest());

        let idx = replica.entry_of(ORIGIN).expect("held");
        let state_idx = replica.tables.entries[idx].shown as usize;
        let shown = &replica.tables.shown_states[state_idx];
        assert_eq!(shown.resident_version, 1, "shown slot rebuilt against resident V=1");
        let slot = shown.current.expect("shown slot ready");
        assert_eq!(
            replica.api.chunk_voxel(slot, x.index()),
            Some(x_block),
            "predicted voxel X still present in rebuilt shown slot"
        );
        assert_eq!(
            replica.api.chunk_voxel(slot, z.index()),
            Some(z_block),
            "other player's voxel Z present in rebuilt shown slot"
        );
        pool.stop();
        worker.join().expect("worker stops");
    }

    /// `Replica::chunk_ground` returns `None` on non-faceted worlds, `Some(&ChunkGround)` for a
    /// resident chunk on a faceted world (reflecting edits), and `None` once `begin_end` runs.
    #[allow(unsafe_code)]
    #[test]
    fn replica_chunk_ground_returns_ground_only_on_faceted_worlds() {
        use crate::movement::facets::Mark;
        use std::sync::Arc;

        let spec = MorkSessionSpec {
            squares: 0,
            square_buildings: 0,
            square_doors: 0,
            resident_chunks: 2,
            spare_slots: 1,
            actors: 0,
            remote_actors: 0,
            columns: 9,
            mesh_pages: 32,
            predicted_builds: 0,
            predicted_slots: 0,
        };
        // Non-faceted world always returns None even when ORIGIN is resident.
        let (mut plain, plain_pool) = replica_and_pool(&spec);
        let plain_worker = crate::workers::spawn(0, plain_pool, &plain.shared.inbox);
        let plain_blocks = generated_at_origin();
        let plain_state =
            ChunkState { version: 0, hash: crate::world::codec::chunk_hash(plain_blocks.iter().copied()) };
        plain.want(ORIGIN).expect("fits");
        plain.on_event(Event::ChunkState { pos: ORIGIN, state: plain_state, parcel: None });
        advance_until(&mut plain, "plain resident", |r| r.chunk(ORIGIN).is_some());
        assert!(plain.chunk_ground(ORIGIN).is_none(), "non-faceted world returns None");
        plain_pool.stop();
        plain_worker.join().expect("plain worker stops");

        // Faceted world exposes resident slot's ChunkGround, reflects edits, and hides it on begin_end.
        let world = crate::content::tests_support::base_shared();
        let table = world.table();
        let mut wg = world.worldgen();
        wg.faceted = 1;
        let map = Arc::new(world.map().expect("base map"));
        let spec = spec.with_squares_of(Some(&map));
        let size = footprint(&spec).expect("accepted");
        let memory = Layout::from_size_align(size, BLOCK_ALIGNMENT).expect("layout");
        // SAFETY: Non-zero aligned layout; leaked intentionally for the duration of the unit test
        // alongside the static-lifetime `Shared`/`Pool` handles, matching sibling replica tests.
        let block = unsafe { alloc_zeroed(memory) };
        // SAFETY: `block` holds `size` zeroed bytes aligned to `BLOCK_ALIGNMENT`.
        let session = unsafe { Session::init(block, size, &spec, &table, &wg) }.expect("fits");
        // SAFETY: `session` was initialised above and lives for the duration of the test.
        let api = unsafe { ApiSide::new(session) };
        let (shared, pool) = (Box::leak(Box::new(Shared::new())), Box::leak(Box::new(Pool::new())));
        // SAFETY: `session` is initialised and remains pinned at `block` while `pool` is attached.
        pool.attach(unsafe { session.as_ref() });
        let edits_shown = Box::leak(Box::new(Histogram::default()));
        let welcomed = Welcomed { terrain_seed: 1, ramp_cap: 0 };
        let mut replica =
            Replica::new(shared, pool, api, welcomed, &spec, base_pump(), edits_shown, ShadeMode::Workers);
        replica.attach_map(map, std::sync::Arc::default());
        let worker = crate::workers::spawn(0, pool, &replica.shared.inbox);

        assert!(replica.chunk_ground(ORIGIN).is_none(), "not held yet");
        let mut blocks = crate::world::chunk::air();
        let wall_pos = VoxelPos::new(4, 4, 4);
        let wall = Voxel::new(wg.slab, crate::world::voxel::RampMode::Off).expect("fits");
        blocks[wall_pos.index()] = wall;
        let mut encoded = Vec::new();
        crate::world::codec::encode(&blocks, &mut encoded);
        let parcel = replica.shared.inbox.put(&encoded).expect("parcel");
        let state = ChunkState { version: 1, hash: crate::world::codec::chunk_hash(blocks.iter().copied()) };
        replica.look_from(ORIGIN, MorkViewDistance::cube(0)).expect("fits");
        replica.want(ORIGIN).expect("fits");
        replica.on_event(Event::ChunkState { pos: ORIGIN, state, parcel: Some(parcel) });
        advance_until(&mut replica, "faceted resident", |r| r.chunk(ORIGIN).is_some());

        let ground = replica.chunk_ground(ORIGIN).expect("faceted resident exposes ChunkGround");
        assert_eq!(ground.mark([4, 4, 4]), Some(Mark::Whole));
        assert_eq!(ground.mark([0, 0, 0]), None);

        replica.begin_end();
        assert!(replica.chunk_ground(ORIGIN).is_none(), "ending replica returns None");
        assert!(replica.drawn_chunk_ground(ORIGIN).is_none(), "ending replica drawn_chunk_ground returns None");
        pool.stop();
        worker.join().expect("faceted worker stops");
    }

    /// `Replica::drawn_chunk_ground` serves the ready shown overlay slot's `ChunkGround` once its
    /// mesh is drawn (so a predicted floor dug a moment ago takes effect immediately under remote
    /// actors' drawn feet), while `chunk_ground` keeps the authoritative resident slot, and reverts
    /// once the overlay is released.
    #[allow(unsafe_code)]
    #[test]
    fn replica_drawn_chunk_ground_reflects_drawn_shown_overlay_and_reverts() {
        use crate::movement::facets::Mark;
        use crate::session::OverlayVoxel;
        use std::sync::Arc;

        clock::start();
        let spec = MorkSessionSpec {
            squares: 0,
            square_buildings: 0,
            square_doors: 0,
            resident_chunks: 2,
            spare_slots: 2,
            actors: 0,
            remote_actors: 0,
            columns: 9,
            mesh_pages: 64,
            predicted_builds: 2,
            predicted_slots: 2,
        };
        let world = crate::content::tests_support::base_shared();
        let table = world.table();
        let mut wg = world.worldgen();
        wg.faceted = 1;
        let map = Arc::new(world.map().expect("base map"));
        let spec = spec.with_squares_of(Some(&map));
        let size = footprint(&spec).expect("accepted");
        let memory = Layout::from_size_align(size, BLOCK_ALIGNMENT).expect("layout");
        // SAFETY: Non-zero aligned layout; leaked intentionally for the duration of the unit test
        // alongside the static-lifetime `Shared`/`Pool` handles, matching sibling replica tests.
        let block = unsafe { alloc_zeroed(memory) };
        // SAFETY: `block` holds `size` zeroed bytes aligned to `BLOCK_ALIGNMENT`.
        let session = unsafe { Session::init(block, size, &spec, &table, &wg) }.expect("fits");
        // SAFETY: `session` was initialised above and lives for the duration of the test.
        let api = unsafe { ApiSide::new(session) };
        let (shared, pool) = (Box::leak(Box::new(Shared::new())), Box::leak(Box::new(Pool::new())));
        // SAFETY: `session` is initialised and remains pinned at `block` while `pool` is attached.
        pool.attach(unsafe { session.as_ref() });
        let edits_shown = Box::leak(Box::new(Histogram::default()));
        let welcomed = Welcomed { terrain_seed: 1, ramp_cap: 0 };
        let mut replica =
            Replica::new(shared, pool, api, welcomed, &spec, base_pump(), edits_shown, ShadeMode::Workers);
        replica.attach_map(map, std::sync::Arc::default());
        let worker = crate::workers::spawn(0, pool, &replica.shared.inbox);

        let mut blocks = crate::world::chunk::air();
        let floor_pos = VoxelPos::new(4, 4, 4);
        blocks[floor_pos.index()] = Voxel::new(wg.slab, crate::world::voxel::RampMode::Off).expect("fits");
        let mut encoded = Vec::new();
        crate::world::codec::encode(&blocks, &mut encoded);
        let parcel = replica.shared.inbox.put(&encoded).expect("parcel");
        let state = ChunkState { version: 1, hash: crate::world::codec::chunk_hash(blocks.iter().copied()) };
        replica.look_from(ORIGIN, MorkViewDistance::cube(0)).expect("fits");
        replica.want(ORIGIN).expect("fits");
        replica.on_event(Event::ChunkState { pos: ORIGIN, state, parcel: Some(parcel) });
        for cx in -1..=1 {
            for cz in -1..=1 {
                let col = ColumnPos::new(cx, cz);
                if replica.column_index(col).is_some() {
                    let heights = [SEEDED; AREA];
                    let mut bytes = Vec::new();
                    encode_heights(&heights, &mut bytes);
                    let p = replica.shared.inbox.put(&bytes).expect("column buffer");
                    replica.on_event(Event::ColumnState {
                        column: col,
                        state: ColumnState { version: 0, hash: heights_hash(&heights) },
                        parcel: Some(p),
                    });
                }
            }
        }
        advance_until(&mut replica, "resident meshed", |r| r.mesh_version(ORIGIN) == Some(1));
        assert_eq!(replica.chunk_ground(ORIGIN).expect("resident").mark([4, 4, 4]), Some(Mark::Whole));
        assert_eq!(replica.drawn_chunk_ground(ORIGIN).expect("drawn").mark([4, 4, 4]), Some(Mark::Whole));

        // Predict digging the floor voxel: once the shown mesh is drawn, `drawn_chunk_ground`
        // reflects `Mark::Nothing` while authoritative `chunk_ground` stays `Mark::Whole`.
        let dug = OverlayVoxel {
            index: u16::try_from(floor_pos.index()).expect("index"),
            voxel: Voxel::new(AIR, crate::world::voxel::RampMode::Off).expect("dug air"),
        };
        replica.begin_overlay_sync();
        replica.set_overlay(ORIGIN, &[dug], 0);
        replica.finish_overlay_sync();
        advance_until(&mut replica, "shown mesh drawn", |r| r.drawn_checks().shown_meshes_drawn >= 1);

        assert_eq!(
            replica.chunk_ground(ORIGIN).expect("resident").mark([4, 4, 4]),
            Some(Mark::Whole),
            "authoritative resident ground stays untouched",
        );
        assert_eq!(
            replica.drawn_chunk_ground(ORIGIN).expect("drawn").mark([4, 4, 4]),
            Some(Mark::Nothing),
            "drawn_chunk_ground reflects the predicted dug floor at once",
        );

        // Clearing the overlay reverts `drawn_chunk_ground` once the resident mesh is redrawn.
        replica.begin_overlay_sync();
        replica.clear_unwritten_overlays(|_, _| false);
        replica.finish_overlay_sync();
        advance_until(&mut replica, "shown slot released", |r| r.shown_slots_in_use() == 0);
        assert_eq!(
            replica.drawn_chunk_ground(ORIGIN).expect("reverted").mark([4, 4, 4]),
            Some(Mark::Whole),
            "drawn_chunk_ground reverts to resident once shown slot releases",
        );

        pool.stop();
        worker.join().expect("worker stops");
    }

    #[allow(unsafe_code)]
    fn replica_and_pool_with_shade(
        spec: &MorkSessionSpec,
        shade: crate::session::ShadeSizing,
        shade_mode: ShadeMode,
    ) -> (Replica, &'static Pool) {
        let world = crate::content::tests_support::test_shared();
        let table = world.table();
        let size = crate::session::footprint_with_shade(spec, shade).expect("accepted");
        let memory = Layout::from_size_align(size, BLOCK_ALIGNMENT).expect("a layout");
        // SAFETY: a non-zero size.
        let block = unsafe { alloc_zeroed(memory) };
        // SAFETY: the block is `size` bytes, aligned, and never freed.
        let session = unsafe { Session::init_with_shade(block, size, spec, shade, &table, &world.worldgen()) };
        let session = session.expect("fits");
        // SAFETY: the one handle, and the block outlives it.
        let api = unsafe { ApiSide::new(session) };
        let (shared, pool) = (Box::leak(Box::new(Shared::new())), Box::leak(Box::new(Pool::new())));
        // SAFETY: the session is never freed. No worker serves it unless a test starts one.
        pool.attach(unsafe { session.as_ref() });
        let edits_shown = Box::leak(Box::new(Histogram::default()));
        let welcomed = Welcomed { terrain_seed: 1, ramp_cap: SERVER_CAP };
        let replica = Replica::new(shared, pool, api, welcomed, spec, base_pump(), edits_shown, shade_mode);
        (replica, &*pool)
    }

    fn drawing_the_ground_with_shade(
        mesh_pages: u32,
        shade: crate::session::ShadeSizing,
        shade_mode: ShadeMode,
    ) -> (Replica, &'static Pool, std::thread::JoinHandle<()>) {
        clock::start();
        let (mut replica, pool) =
            replica_and_pool_with_shade(&MorkSessionSpec { mesh_pages, ..SPEC }, shade, shade_mode);
        let worker = crate::workers::spawn(0, pool, &replica.shared.inbox);
        let generated = generated_at_origin();
        let untouched = ChunkState { version: 0, hash: crate::world::codec::chunk_hash(generated.iter().copied()) };
        replica.want(ORIGIN).expect("room");
        replica.on_event(Event::ChunkState { pos: ORIGIN, state: untouched, parcel: None });
        for c in 0..NEIGHBOUR_COLUMNS {
            let [x, z] = neighbour_column_offset(c);
            let state = ColumnState { version: 0, hash: 0 };
            replica.on_event(Event::ColumnState { column: ColumnPos::new(x, z), state, parcel: None });
        }
        advance_until(&mut replica, "the chunk's mesh", |replica| replica.mesh_version(ORIGIN) == Some(0));
        (replica, pool, worker)
    }

    /// The voxels of `install_wall_chunk`'s chunk: a flat stone floor at `y <= 4` and a stone wall at
    /// `x = 5, z = 6, y = 5..=8`.
    fn wall_chunk_blocks() -> Box<[Voxel; VOLUME]> {
        let stone = bare(crate::content::tests_support::test_block("stone"));
        let mut blocks = crate::world::chunk::air();
        for x in 0..16 {
            for z in 0..16 {
                for y in 0..=4 {
                    blocks[local_index(x, y, z)] = stone;
                }
            }
        }
        for y in 5..=8 {
            blocks[local_index(5, y, 6)] = stone;
        }
        blocks
    }

    /// Installs `wall_chunk_blocks` at the origin.
    fn install_wall_chunk(replica: &mut Replica) {
        let blocks = wall_chunk_blocks();
        let mut bytes = Vec::new();
        crate::world::codec::encode(&blocks, &mut bytes);
        let state = ChunkState { version: 0, hash: crate::world::codec::chunk_hash(blocks.iter().copied()) };
        let parcel = replica.shared.inbox.put(&bytes).expect("a free buffer");
        replica.want(ORIGIN).expect("room");
        replica.on_event(Event::ChunkState { pos: ORIGIN, state, parcel: Some(parcel) });
        for c in 0..NEIGHBOUR_COLUMNS {
            let [x, z] = neighbour_column_offset(c);
            let state = ColumnState { version: 0, hash: 0 };
            replica.on_event(Event::ColumnState { column: ColumnPos::new(x, z), state, parcel: None });
        }
        advance_until(replica, "the wall chunk meshed", |r| r.mesh_version(ORIGIN) == Some(0));
    }

    /// Worker shading and in-step shading agree bit-for-bit on wall, beside-wall, open, and
    /// vertexless bones across non-64 bone capacities (5 and 50), and queued shade jobs never hold
    /// `is_at_rest` or `settled`.
    #[test]
    #[allow(clippy::too_many_lines)]
    fn shade_worker_and_in_step_agree_on_wall_beside_wall_open_vertexless_and_non_64_bones() {
        use crate::actors::position::MorkPosition;
        use crate::actors::table::MorkActorHandle;
        use crate::session::ShadeSizing;
        use crate::world::cone::{MorkBounds, ShadeActorPose, shade_words_for};

        clock::start();
        let origin_cam = MorkPosition { chunk: [0; 3], offset: [0.0; 3] };
        let carrier = beam_carrier(3, VoxelPos::new(5, 5, 2), [0.0; 3], 0);
        for max_bones in [5usize, 50usize] {
            let wpr = shade_words_for(max_bones);
            let shade = ShadeSizing { actors: 4, max_bones: u32::try_from(max_bones).expect("few") };
            let spec = MorkSessionSpec { mesh_pages: 64, ..SPEC };
            let (mut async_r, async_pool) = replica_and_pool_with_shade(&spec, shade, ShadeMode::Workers);
            let async_worker = crate::workers::spawn(0, async_pool, &async_r.shared.inbox);
            install_wall_chunk(&mut async_r);
            frame(&mut async_r, &[carrier]);
            advance_until(&mut async_r, "async beam published", |r| !beams(r).is_empty() && r.is_at_rest());

            let (mut step_r, step_pool) = replica_and_pool_with_shade(&spec, shade, ShadeMode::InStep);
            let step_worker = crate::workers::spawn(0, step_pool, &step_r.shared.inbox);
            install_wall_chunk(&mut step_r);
            frame(&mut step_r, &[carrier]);
            advance_until(&mut step_r, "step beam published", |r| !beams(r).is_empty() && r.is_at_rest());

            // 0: behind wall (low bones dark, last bone above wall lit, bone 1 vertexless)
            // 1: beside wall (all bones lit)
            // 2: open ahead of wall (feet-up proved, bone 1 vertexless stays 0)
            let actors = [
                ShadeActorPose {
                    handle: MorkActorHandle { slot: 0, generation: 1 },
                    bounds: MorkBounds { low: [2.5, 2.5, 5.0], high: [3.0, 5.5, 5.5] },
                    bones: u32::try_from(max_bones).expect("few"),
                },
                ShadeActorPose {
                    handle: MorkActorHandle { slot: 1, generation: 1 },
                    bounds: MorkBounds { low: [3.75, 2.5, 5.0], high: [4.25, 4.5, 5.5] },
                    bones: u32::try_from(max_bones).expect("few"),
                },
                ShadeActorPose {
                    handle: MorkActorHandle { slot: 2, generation: 1 },
                    bounds: MorkBounds { low: [2.6, 3.6, 2.1], high: [2.9, 4.4, 2.4] },
                    bones: u32::try_from(max_bones).expect("few"),
                },
            ];
            let mut middles = vec![[f32::NAN; 3]; 3 * max_bones];
            for b in 0..max_bones {
                middles[b] = if b == 1 {
                    [f32::NAN; 3]
                } else if b == max_bones - 1 {
                    [2.75, 5.25, 5.25] // over wall: lit
                } else {
                    [2.75, 3.25, 5.25] // behind wall: dark
                };
                middles[max_bones + b] = [4.0, 3.75, 5.25]; // beside wall: lit
                middles[2 * max_bones + b] = if b == 1 { [f32::NAN; 3] } else { [2.75, 4.0, 2.25] };
            }

            let lit_before_step = step_pool.stats().lit;
            step_r.update_shade_poses_test(1, origin_cam, &actors, &middles);
            assert_eq!(step_pool.stats().lit, lit_before_step, "in-step submits no shade jobs");
            assert!(!step_pool.has_shade_out());

            async_r.update_shade_poses_test(1, origin_cam, &actors, &middles);
            advance_until(&mut async_r, "async shade finished", |r| r.tables.lights[0].shade.published.is_some());

            let handles: Vec<_> = actors.iter().map(|a| a.handle).collect();
            let bounds: Vec<_> = actors.iter().map(|a| a.bounds).collect();
            let submitted = [1_u32; 3];
            let input = ShadePackInput {
                camera: &origin_cam,
                handles: &handles,
                bounds: &bounds,
                placements: None,
                submitted: &submitted,
                drawn_pump: 1,
            };
            let mut async_words = vec![0_u32; 3 * (2 + wpr)];
            let mut step_words = vec![0_u32; 3 * (2 + wpr)];
            let async_res = async_r.pack_shades(&input, &mut async_words).expect("fits");
            let step_res = step_r.pack_shades(&input, &mut step_words).expect("fits");
            assert_eq!(async_res, step_res, "max_bones={max_bones}: packed counts agree");
            assert_eq!(async_res.1, 0, "no actor walked");
            assert_eq!(async_words, step_words, "max_bones={max_bones}: bit-for-bit identical");

            // A buffer one word short must be refused without writing a single word; one word
            // longer is accepted with identical words.
            let pattern = 0xa5a5_5a5a_u32;
            let mut short = vec![pattern; step_res.0 as usize - 1];
            assert_eq!(step_r.pack_shades(&input, &mut short), Err(ShadeBufferTooSmall));
            assert!(
                short.iter().all(|&word| word == pattern),
                "max_bones={max_bones}: refused pack_shades left words untouched: {short:#x?}"
            );
            let mut exact = vec![pattern; step_res.0 as usize];
            assert_eq!(step_r.pack_shades(&input, &mut exact), Ok(step_res));
            assert_eq!(exact, step_words);

            let bit = |row: usize, bone: usize| -> bool {
                let first = (async_words[2 * row + 1] & 0x00ff_ffff) as usize;
                ((async_words[first + bone / 32] >> (bone % 32)) & 1) != 0
            };
            assert!(!bit(0, 0), "behind wall low bone is dark");
            assert!(!bit(0, 1), "vertexless bone bit is 0");
            assert!(bit(0, max_bones - 1), "high bone over wall is lit (bone {})", max_bones - 1);
            assert!(bit(1, 0) && bit(1, max_bones - 1), "beside wall is lit");
            assert!(bit(2, 0) && !bit(2, 1) && bit(2, max_bones - 1), "open feet-up clears all finite bones");

            // Stop worker and submit another shade job: `is_at_rest` and `settled` stay true.
            async_pool.stop();
            async_worker.join().expect("worker ends");
            middles[0][0] += 0.01;
            async_r.update_shade_poses_test(2, origin_cam, &actors, &middles);
            assert!(async_pool.has_shade_out(), "shade job is queued while no worker runs");
            assert!(async_r.is_at_rest() && async_r.settled(), "shade jobs do not block is_at_rest or settled");

            step_pool.stop();
            step_worker.join().expect("worker ends");
        }
    }

    /// With no flashlight nothing is shaded or packed; with all eight light slots wielding beams,
    /// all eight pack together cleanly and unsubmitted rows take no record words.
    #[test]
    fn shade_with_no_flashlight_does_nothing_and_eight_flashlights_pack_together() {
        use crate::actors::position::MorkPosition;
        use crate::actors::table::MorkActorHandle;
        use crate::session::ShadeSizing;
        use crate::world::cone::{MorkBounds, ShadeActorPose, shade_words_for};

        clock::start();
        let max_bones = 12;
        let wpr = shade_words_for(max_bones);
        let (mut replica, pool, worker) = drawing_the_ground_with_shade(
            256,
            ShadeSizing { actors: 4, max_bones: u32::try_from(max_bones).expect("few") },
            ShadeMode::Workers,
        );
        let feet = standing_place();
        let cam = MorkPosition::of_voxel_centre([feet.x, feet.y + 3, feet.z]);
        let actor0 = ShadeActorPose {
            handle: MorkActorHandle { slot: 0, generation: 1 },
            bounds: MorkBounds { low: [-0.2, -0.2, 1.0], high: [0.2, 0.4, 1.4] },
            bones: 4,
        };
        let actor1 = ShadeActorPose {
            handle: MorkActorHandle { slot: 1, generation: 1 },
            bounds: MorkBounds { low: [-0.2, -0.2, 1.5], high: [0.2, 0.4, 1.9] },
            bones: 4,
        };
        let mut middles = vec![[f32::NAN; 3]; 2 * max_bones];
        for b in 0..4 {
            middles[b] = [0.0, 0.0, 1.2];
            middles[max_bones + b] = [0.0, 0.0, 1.7];
        }

        // No flashlight: zero shade work, zero packed words.
        assert!(!replica.has_live_beam());
        let mut words = vec![0_u32; 2 * (2 + LIGHT_SLOTS as usize * wpr)];
        let input = ShadePackInput {
            camera: &cam,
            handles: &[actor0.handle, actor1.handle],
            bounds: &[actor0.bounds, actor1.bounds],
            placements: None,
            submitted: &[1, 0],
            drawn_pump: 1,
        };
        assert_eq!(replica.pack_shades(&input, &mut words), Ok((0, 0)));
        assert!(!pool.has_shade_out());

        // Eight flashlights live at once.
        let eight: Vec<_> =
            (0..LIGHT_SLOTS).map(|i| beam_carrier(u16::try_from(i + 1).expect("few"), feet, [0.0; 3], 0)).collect();
        frame(&mut replica, &eight);
        advance_until(&mut replica, "all eight beams published", |r| beams(r).len() == LIGHT_SLOTS as usize);
        replica.update_shade_poses_test(2, cam, &[actor0, actor1], &middles);
        advance_until(&mut replica, "all eight beams shaded", |r| {
            r.tables.lights.iter().all(|slot| slot.shade.published.is_some())
        });
        let input = ShadePackInput { drawn_pump: 2, ..input };
        let (used, walked) = replica.pack_shades(&input, &mut words).expect("fits");
        assert_eq!(walked, 0);
        // Row 0 is submitted (8 records), row 1 is unsubmitted (0 records).
        assert_eq!(used as usize, 2 * 2 + LIGHT_SLOTS as usize * wpr);
        assert_eq!(words[0], (1_u32 << LIGHT_SLOTS) - 1, "all eight beam slots present for submitted row");
        assert_eq!(words[2], 0, "unsubmitted row has mask 0");

        pool.stop();
        worker.join().expect("worker ends");
    }

    /// A changed actor slot generation never reuses the last holder's shadow (fragments walk), and a
    /// withdrawn/reused light slot drops a late shade job and releases its pins.
    #[test]
    fn changed_actor_slot_never_shows_last_holders_shadow_and_changed_light_slot_drops_late_job() {
        use crate::actors::position::MorkPosition;
        use crate::actors::table::MorkActorHandle;
        use crate::session::ShadeSizing;
        use crate::world::cone::{MorkBounds, ShadeActorPose};

        clock::start();
        let shade = ShadeSizing { actors: 4, max_bones: 8 };
        let (mut replica, pool) =
            replica_and_pool_with_shade(&MorkSessionSpec { mesh_pages: 64, ..SPEC }, shade, ShadeMode::Workers);
        let worker = crate::workers::spawn(0, pool, &replica.shared.inbox);
        install_wall_chunk(&mut replica);
        let cam = MorkPosition { chunk: [0; 3], offset: [0.0; 3] };
        let carrier1 = beam_carrier(1, VoxelPos::new(5, 5, 2), [0.0; 3], 0);
        frame(&mut replica, &[carrier1]);
        advance_until(&mut replica, "beam published", |r| !beams(r).is_empty());

        let old_actor = ShadeActorPose {
            handle: MorkActorHandle { slot: 0, generation: 1 },
            bounds: MorkBounds { low: [2.5, 2.5, 5.0], high: [3.0, 4.0, 5.5] },
            bones: 2,
        };
        let mut middles = [[f32::NAN; 3]; 8];
        middles[0] = [2.75, 3.25, 5.25];
        middles[1] = [2.75, 3.25, 5.25];
        replica.update_shade_poses_test(1, cam, &[old_actor], &middles);
        advance_until(&mut replica, "shaded", |r| r.tables.lights[0].shade.published.is_some());

        // Slot 0 changes hands from generation 1 to generation 2 before poses re-shade.
        let new_handle = MorkActorHandle { slot: 0, generation: 2 };
        let mut words = [0_u32; 16];
        let (used, walked) = replica
            .pack_shades(
                &ShadePackInput {
                    camera: &cam,
                    handles: &[new_handle],
                    bounds: &[old_actor.bounds],
                    placements: None,
                    submitted: &[1],
                    drawn_pump: 1,
                },
                &mut words,
            )
            .expect("fits");
        assert_eq!((used, words[0], walked), (2, 0, 1), "new holder in slot 0 never sees old holder's shadow");

        // Now pause workers, queue a shade job, withdraw and reuse the light slot with a new actor.
        pool.stop();
        worker.join().expect("worker stops");
        middles[0][1] += 0.05;
        replica.update_shade_poses_test(2, cam, &[old_actor], &middles);
        assert!(replica.tables.lights[0].shade.in_flight.is_some());
        let carrier2 = beam_carrier(2, VoxelPos::new(5, 5, 2), [0.0; 3], 0);
        frame(&mut replica, &[carrier2]);
        assert!(replica.tables.lights[0].shade.published.is_none(), "withdrawn slot dropped published shade");
        assert_eq!(replica.tables.lights[0].beam_pins.iter().sum::<u16>(), 1, "pin held while job is in flight");
        let orphaned_before = replica.stats().jobs_orphaned;
        let Task::Shade(light) = pool.pop_work_for_test().expect("shade job queued") else {
            panic!("expected shade job");
        };
        assert_eq!(light, 0);
        // SAFETY: no worker thread is running.
        #[allow(unsafe_code)]
        unsafe {
            replica.api.worker_side(Task::Shade(0)).finish(crate::session::Outcome::Built);
        }
        replica.complete_shade(0);
        assert_eq!(replica.tables.lights[0].beam_pins, [0, 0], "pins released even on withdrawn slot");
        assert_eq!(replica.shade.snap_pins, [0, 0], "snapshot pin released");
        assert!(replica.tables.lights[0].shade.published.is_none(), "late job for withdrawn holder was dropped");
        assert_eq!(replica.stats().jobs_orphaned, orphaned_before + 1);
    }

    /// Completes any `Task::Light` ahead of the next `Task::Cone` in the ordinary queue so tests
    /// can drive cone and shade ordering deterministically without a worker thread.
    #[allow(unsafe_code)]
    fn pop_cone_for_test(replica: &mut Replica, pool: &Pool) -> u32 {
        loop {
            match pool.pop_work_for_test().expect("cone job queued") {
                Task::Cone(cone) => return cone,
                Task::Light(light) => {
                    // SAFETY: no worker thread is running.
                    unsafe { replica.api.worker_side(Task::Light(light)) }.finish(crate::session::Outcome::Built);
                    replica.complete_light(light);
                }
                other => panic!("unexpected task {other:?} while waiting for cone"),
            }
        }
    }

    /// Putting a beam away and taking it up again while its shade job is out publishes the new
    /// beam's box first, then delivers the old result and rejects it by `beam_life`, leaving
    /// nothing published and no pin held; the new beam then shades cleanly.
    #[test]
    #[allow(unsafe_code)]
    fn beam_put_away_and_taken_up_again_while_shade_job_is_out() {
        use crate::actors::position::MorkPosition;
        use crate::actors::table::MorkActorHandle;
        use crate::session::{Outcome, ShadeSizing};
        use crate::world::cone::{MorkBounds, ShadeActorPose};

        clock::start();
        let shade = ShadeSizing { actors: 4, max_bones: 8 };
        let (mut replica, pool) = replica_and_pool_with_shade(&SPEC, shade, ShadeMode::Workers);
        let far = VoxelPos::new(100, 20, -100);
        let cam = MorkPosition::of_voxel_centre([far.x, far.y + 3, far.z]);
        let with_beam = beam_carrier(1, far, [0.0; 3], 0);
        frame(&mut replica, &[with_beam]);
        replica.advance();
        let cone = pop_cone_for_test(&mut replica, pool);
        // SAFETY: no worker running.
        unsafe { replica.api.worker_side(Task::Cone(cone)) }.finish(Outcome::Built);
        replica.complete_cone(cone);
        assert_eq!(beams(&replica).len(), 1);

        let actor = ShadeActorPose {
            handle: MorkActorHandle { slot: 0, generation: 1 },
            bounds: MorkBounds { low: [-0.2, -0.2, 1.0], high: [0.2, 0.4, 1.4] },
            bones: 2,
        };
        let mut middles = [[f32::NAN; 3]; 8];
        middles[0] = [0.0, 0.0, 1.2];
        replica.update_shade_poses_test(1, cam, &[actor], &middles);
        let first_life = replica.tables.lights[0].beam_life;
        let first_tenancy = replica.tables.lights[0].tenancy;
        assert!(replica.tables.lights[0].shade.in_flight.is_some());
        // Take the old shade job off the queue as a worker running it before the beam is put away.
        let Task::Shade(0) = pool.pop_work_for_test().expect("old shade job") else {
            panic!("expected old shade job");
        };

        // Put beam away without withdrawing the light slot, then take beam up again and publish
        // the replacement beam's box before the old shade job returns.
        frame(&mut replica, &[LitActor { beam: None, ..with_beam }]);
        assert_eq!(replica.tables.lights[0].tenancy, first_tenancy, "light slot was not withdrawn");
        assert_ne!(replica.tables.lights[0].beam_life, first_life, "putting beam away bumps beam_life");
        frame(&mut replica, &[with_beam]);
        replica.advance();
        let new_cone = pop_cone_for_test(&mut replica, pool);
        assert_ne!(replica.api.cone_job(new_cone).buffer, 0, "replacement cone leaves pinned buffer untouched");
        // SAFETY: no worker running.
        unsafe { replica.api.worker_side(Task::Cone(new_cone)) }.finish(Outcome::Built);
        replica.complete_cone(new_cone);
        assert!(replica.tables.lights[0].beam.published.is_some(), "replacement beam box is published");
        assert!(replica.tables.lights[0].shade.published.is_none());

        // Deliver the old shade job now that the replacement beam is live and published: only
        // `slot.beam_life == out.beam_life` rejects it.
        let orphaned_before = replica.stats().jobs_orphaned;
        // SAFETY: no worker running.
        unsafe { replica.api.worker_side(Task::Shade(0)) }.finish(Outcome::Built);
        replica.complete_shade(0);
        assert_eq!(replica.tables.lights[0].beam_pins, [0, 0], "beam pins released");
        assert_eq!(replica.shade.snap_pins, [0, 0], "snapshot pins released");
        assert!(replica.tables.lights[0].shade.published.is_none(), "old beam_life result rejected");
        assert_eq!(replica.stats().jobs_orphaned, orphaned_before + 1);

        // Start a worker, refresh poses, and verify the new beam shades under its own life.
        let worker = crate::workers::spawn(0, pool, &replica.shared.inbox);
        replica.update_shade_poses_test(2, cam, &[actor], &middles);
        advance_until(&mut replica, "new beam shaded", |r| r.tables.lights[0].shade.published.is_some());
        assert_eq!(
            replica.tables.lights[0].shade.published.expect("shaded").beam_life,
            replica.tables.lights[0].beam_life
        );
        pool.stop();
        worker.join().expect("worker ends");
    }

    /// A published shade record stays valid indefinitely while inputs are unchanged, counts as
    /// missing once drawn more than `MAX_SHADE_AGE_PUMPS` pumps after inputs changed, and a late
    /// job returning after inputs moved stamps its submission pump rather than the current pump.
    #[test]
    #[allow(unsafe_code)]
    fn shade_record_ages_out_after_two_pumps_when_changed_but_not_when_still() {
        use crate::actors::position::MorkPosition;
        use crate::actors::table::MorkActorHandle;
        use crate::session::{Outcome, ShadeSizing};
        use crate::world::cone::{MorkBounds, ShadeActorPose};

        clock::start();
        let shade = ShadeSizing { actors: 4, max_bones: 8 };
        let (mut replica, pool) = replica_and_pool_with_shade(&SPEC, shade, ShadeMode::Workers);
        let far = VoxelPos::new(100, 20, -100);
        let cam = MorkPosition::of_voxel_centre([far.x, far.y + 3, far.z]);
        frame(&mut replica, &[beam_carrier(1, far, [0.0; 3], 0)]);
        replica.advance();
        let cone = pop_cone_for_test(&mut replica, pool);
        // SAFETY: no worker running.
        unsafe { replica.api.worker_side(Task::Cone(cone)) }.finish(Outcome::Built);
        replica.complete_cone(cone);

        let run_shade = |r: &Replica, light: u32| {
            let job = r.api.shade_job(light);
            // SAFETY: no worker running.
            let side = unsafe { r.api.worker_side(Task::Shade(light)) };
            // SAFETY: no worker running; buffers are disjoint.
            let (words, snapshot, (gens_out, words_out)) = unsafe {
                (
                    side.beam_buffer(light, job.box_buffer),
                    side.shade_pose_snapshot(job.snapshot),
                    side.shade_output_mut(light, job.output),
                )
            };
            let box_ = crate::world::cone::OpacityBox { words, centre: job.centre };
            crate::world::cone::shade_beam_snapshot(&box_, &job.beam, &snapshot, gens_out, words_out);
            side.finish(Outcome::Built);
        };

        let actor = ShadeActorPose {
            handle: MorkActorHandle { slot: 0, generation: 1 },
            bounds: MorkBounds { low: [-0.2, -0.2, 1.0], high: [0.2, 0.4, 1.4] },
            bones: 2,
        };
        let mut middles = [[f32::NAN; 3]; 8];
        middles[0] = [0.0, 0.0, 1.2];
        replica.update_shade_poses_test(10, cam, &[actor], &middles);
        let Task::Shade(0) = pool.pop_work_for_test().expect("shade") else { panic!("expected shade") };
        run_shade(&replica, 0);
        replica.complete_shade(0);

        let pack_at = |r: &Replica, pump: u64| {
            let mut words = [0_u32; 16];
            let (_, walked) = r
                .pack_shades(
                    &ShadePackInput {
                        camera: &cam,
                        handles: &[actor.handle],
                        bounds: &[actor.bounds],
                        placements: None,
                        submitted: &[1],
                        drawn_pump: pump,
                    },
                    &mut words,
                )
                .expect("fits");
            (words[0], walked)
        };

        // Still for 5 pumps: valid_pump advances and the record never expires.
        for pump in 11..=15 {
            replica.update_shade_poses_test(pump, cam, &[actor], &middles);
            assert_eq!(pack_at(&replica, pump), (1, 0), "still at pump {pump}");
        }

        // Poses change at pump 16; new shade job waits uncompleted.
        middles[0][0] = 0.05;
        replica.update_shade_poses_test(16, cam, &[actor], &middles);
        assert_eq!(pack_at(&replica, 16), (1, 0), "1 pump behind is valid");
        assert_eq!(pack_at(&replica, 15 + MAX_SHADE_AGE_PUMPS), (1, 0), "2 pumps behind is valid");
        assert_eq!(pack_at(&replica, 15 + MAX_SHADE_AGE_PUMPS + 1), (0, 1), "3 pumps behind expires and walks");

        // Advance poses again at pump 20, then let the pump-16 job finish late: its valid_pump is 16,
        // so at drawn_pump 20 it is immediately past MAX_SHADE_AGE_PUMPS and marked due again.
        middles[0][0] = 0.1;
        replica.update_shade_poses_test(20, cam, &[actor], &middles);
        let Task::Shade(0) = pool.pop_work_for_test().expect("pump 16 shade") else { panic!("expected shade") };
        run_shade(&replica, 0);
        replica.complete_shade(0);
        assert!(replica.tables.lights[0].shade.due, "late job leaves slot due for newer poses");
        assert_eq!(pack_at(&replica, 20), (0, 1), "late pump-16 record is already past age at pump 20");
    }

    /// When both pose snapshots are pinned by in-flight shade jobs and poses change, `snap_dirty`
    /// blocks new shade submissions until a pin drops and `refresh_dirty_shade_poses` writes the
    /// newest poses.
    #[test]
    #[allow(unsafe_code)]
    fn both_pose_snapshots_pinned_while_poses_change_defers_until_unpin() {
        use crate::actors::position::MorkPosition;
        use crate::actors::table::MorkActorHandle;
        use crate::session::{Outcome, ShadeSizing};
        use crate::world::cone::{MorkBounds, ShadeActorPose};

        clock::start();
        let shade = ShadeSizing { actors: 4, max_bones: 8 };
        let (mut replica, pool) = replica_and_pool_with_shade(&SPEC, shade, ShadeMode::Workers);
        let far = VoxelPos::new(100, 20, -100);
        let cam = MorkPosition::of_voxel_centre([far.x, far.y + 3, far.z]);
        let b0 = beam_carrier(1, far, [0.0; 3], 0);
        let b1 = beam_carrier(2, far, [0.0; 3], 0);
        frame(&mut replica, &[b0]);
        replica.advance();
        let c0 = pop_cone_for_test(&mut replica, pool);
        // SAFETY: no worker running.
        unsafe { replica.api.worker_side(Task::Cone(c0)) }.finish(Outcome::Built);
        replica.complete_cone(c0);

        let actor = ShadeActorPose {
            handle: MorkActorHandle { slot: 0, generation: 1 },
            bounds: MorkBounds { low: [-0.2, -0.2, 1.0], high: [0.2, 0.4, 1.4] },
            bones: 2,
        };
        let mut middles = [[f32::NAN; 3]; 8];
        middles[0] = [0.0, 0.0, 1.2];
        // Beam 0 pins snapshot 0.
        replica.update_shade_poses_test(1, cam, &[actor], &middles);
        assert_eq!(replica.shade.snap_pins, [1, 0]);

        // Add beam 1, build its box, then change poses -> writes snapshot 1 and beam 1 pins it.
        frame(&mut replica, &[b0, b1]);
        replica.advance();
        let Task::Shade(0) = pool.pop_work_for_test().expect("shade 0") else { panic!("expected shade 0") };
        let c1 = pop_cone_for_test(&mut replica, pool);
        // SAFETY: no worker running.
        unsafe { replica.api.worker_side(Task::Cone(c1)) }.finish(Outcome::Built);
        replica.complete_cone(c1);
        middles[0][0] = 0.05;
        replica.update_shade_poses_test(2, cam, &[actor], &middles);
        assert_eq!(replica.shade.snap_pins, [1, 1], "both pose snapshots are now pinned");
        let Task::Shade(1) = pool.pop_work_for_test().expect("shade 1") else { panic!("expected shade 1") };

        // Change poses a third time while both snapshots are pinned: marked dirty, nothing free yet.
        middles[0][0] = 0.25;
        replica.update_shade_poses_test(3, cam, &[actor], &middles);
        assert!(replica.shade.snap_dirty);
        assert!(!replica.needs_pose_snapshot(), "both snapshots still pinned");

        // Finish beam 0's shade job: snapshot 0 unpins, `needs_pose_snapshot` turns true, and
        // `advance()` does not submit stale snapshot 1 before refresh.
        // SAFETY: no worker running.
        unsafe { replica.api.worker_side(Task::Shade(0)) }.finish(Outcome::Built);
        replica.complete_shade(0);
        replica.advance();
        assert!(replica.tables.lights[0].shade.in_flight.is_none(), "blocked while snap_dirty");
        assert!(replica.needs_pose_snapshot());

        replica.refresh_dirty_shade_poses_test(3, cam, &[actor], &middles);
        assert!(!replica.shade.snap_dirty);
        let out = replica.tables.lights[0].shade.in_flight.expect("beam 0 submitted on refreshed snapshot");
        assert_eq!(out.snapshot, 0);
        assert_eq!(replica.api.shade_pose_snapshot(0).middles[0][0].to_bits(), 0.25_f32.to_bits());
    }

    /// When a beam's non-published opacity-box buffer is pinned by a shade job, moving to a new
    /// voxel keeps the published box and eye without overwriting the pinned buffer, and retries
    /// the newest eye once the shade pin drops.
    #[test]
    #[allow(unsafe_code)]
    fn both_beam_box_buffers_occupied_waits_for_shade_pin_then_retries_newest_eye() {
        use crate::actors::position::MorkPosition;
        use crate::actors::table::MorkActorHandle;
        use crate::session::{Outcome, ShadeSizing};
        use crate::world::cone::{MorkBounds, ShadeActorPose};

        clock::start();
        let shade = ShadeSizing { actors: 4, max_bones: 8 };
        let (mut replica, pool) = replica_and_pool_with_shade(&SPEC, shade, ShadeMode::Workers);
        let a = VoxelPos::new(100, 20, -100);
        let b = VoxelPos::new(101, 20, -100);
        let c = VoxelPos::new(102, 20, -100);
        let d = VoxelPos::new(103, 20, -100);
        let cam = MorkPosition::of_voxel_centre([a.x, a.y + 3, a.z]);

        // Publish buffer 0 at eye A and pin buffer 0 with a shade job.
        frame(&mut replica, &[beam_carrier(1, a, [0.0; 3], 0)]);
        replica.advance();
        let cone = pop_cone_for_test(&mut replica, pool);
        // SAFETY: no worker running.
        unsafe { replica.api.worker_side(Task::Cone(cone)) }.finish(Outcome::Built);
        replica.complete_cone(cone);
        let buf_a = beams(&replica)[0].held.buffer;

        let actor = ShadeActorPose {
            handle: MorkActorHandle { slot: 0, generation: 1 },
            bounds: MorkBounds { low: [-0.2, -0.2, 1.0], high: [0.2, 0.4, 1.4] },
            bones: 1,
        };
        let mut middles = [[f32::NAN; 3]; 8];
        middles[0] = [0.0, 0.0, 1.2];
        replica.update_shade_poses_test(1, cam, &[actor], &middles);
        assert_eq!(replica.tables.lights[0].beam_pins[buf_a as usize], 1);
        let Task::Shade(0) = pool.pop_work_for_test().expect("shade on buf A") else { panic!("expected shade") };

        // Step to B: builds into the other buffer (1 - buf_a) and publishes it.
        frame(&mut replica, &[beam_carrier(1, b, [0.0; 3], 0)]);
        replica.advance();
        let cone = pop_cone_for_test(&mut replica, pool);
        // SAFETY: no worker running.
        unsafe { replica.api.worker_side(Task::Cone(cone)) }.finish(Outcome::Built);
        replica.complete_cone(cone);
        let held_b = beams(&replica)[0].held;
        assert_ne!(held_b.buffer, buf_a);

        // Step to C, then D while buf_a is still pinned: neither buffer is free, so no cone job starts
        // and the beam keeps buffer B and its eye in B.
        frame(&mut replica, &[beam_carrier(1, c, [0.0; 3], 0)]);
        replica.advance();
        assert!(replica.tables.lights[0].beam.asked.is_none(), "no free buffer for C");
        frame(&mut replica, &[beam_carrier(1, d, [0.0; 3], 0)]);
        replica.advance();
        assert!(replica.tables.lights[0].beam.asked.is_none(), "no free buffer for D");
        assert_eq!(beams(&replica)[0].held, held_b);

        // Drop the shade pin on buf_a: next advance builds the newest eye (D) into buf_a.
        // SAFETY: no worker running.
        unsafe { replica.api.worker_side(Task::Shade(0)) }.finish(Outcome::Built);
        replica.complete_shade(0);
        assert_eq!(replica.tables.lights[0].beam_pins, [0, 0]);
        replica.advance();
        let asked = replica.tables.lights[0].beam.asked.expect("cone D asked once pin dropped");
        assert_eq!(asked.beam.eye_voxel(), VoxelPos::new(d.x, d.y + 3, d.z), "retried newest eye D");
        let Task::Shade(0) = pool.pop_work_for_test().expect("fresh shade for buf B") else {
            panic!("expected shade job for buf B");
        };
        let cone = pop_cone_for_test(&mut replica, pool);
        assert_eq!(replica.api.cone_job(cone).buffer, buf_a, "reused unpinned buffer");
    }

    /// Ending a session with both an in-flight shade job and a finished shade job waiting in
    /// `shade_done` waits until workers are quiet, then retires every waiting completion's ticket,
    /// `in_flight` record and pins without publishing or asking again.
    #[test]
    fn session_ending_with_shade_jobs_out_and_finished_ones_waiting_drains_cleanly() {
        use crate::actors::position::MorkPosition;
        use crate::actors::table::MorkActorHandle;
        use crate::session::ShadeSizing;
        use crate::world::cone::{MorkBounds, ShadeActorPose};

        clock::start();
        let shade = ShadeSizing { actors: 4, max_bones: 8 };
        let (mut replica, pool) = replica_and_pool_with_shade(&SPEC, shade, ShadeMode::Workers);
        let far = VoxelPos::new(100, 20, -100);
        let cam = MorkPosition::of_voxel_centre([far.x, far.y + 3, far.z]);
        let b0 = beam_carrier(1, far, [0.0; 3], 0);
        let b1 = beam_carrier(2, far, [0.0; 3], 0);
        frame(&mut replica, &[b0, b1]);
        let worker = crate::workers::spawn(0, pool, &replica.shared.inbox);
        advance_until(&mut replica, "both beams published", |r| beams(r).len() == 2);

        let actor = ShadeActorPose {
            handle: MorkActorHandle { slot: 0, generation: 1 },
            bounds: MorkBounds { low: [-0.2, -0.2, 1.0], high: [0.2, 0.4, 1.4] },
            bones: 2,
        };
        let mut middles = [[f32::NAN; 3]; 8];
        middles[0] = [0.0, 0.0, 1.2];
        // Let the worker finish both shade jobs into `shade_done`, without calling `advance()` so
        // they stay waiting in `shade_done`, then stop the worker.
        replica.update_shade_poses_test(1, cam, &[actor], &middles);
        let guard = HangGuard::start();
        while !pool.is_quiet() {
            guard.check("worker finishes shade jobs into shade_done");
            std::thread::sleep(Duration::from_millis(1)); // wall: pace
        }
        pool.stop();
        worker.join().expect("worker stops");
        assert!(pool.has_shade_out(), "finished shade jobs wait in shade_done");

        // Drain one finished job so its slot is free for a new queued job while the other stays
        // waiting in `shade_done` (holding its ticket, in_flight and both pins).
        let one = pool.next_shade_done().expect("one finished shade job");
        let other = 1 - one;
        replica.complete_shade(one);
        let published_one = replica.tables.lights[one as usize].shade.published;
        assert!(published_one.is_some());
        assert!(replica.tables.lights[other as usize].shade.published.is_none());
        assert!(pool.has_shade_out(), "other finished shade job still waiting in shade_done");

        middles[0][0] = 0.1;
        replica.update_shade_poses_test(2, cam, &[actor], &middles);
        assert!(!pool.is_quiet(), "new shade job is in flight");
        assert!(replica.tables.lights[one as usize].shade.in_flight.is_some());
        assert!(replica.tables.lights[other as usize].shade.in_flight.is_some());

        replica.begin_end();
        assert!(!replica.finish_end(), "cannot finish while shade job is in flight");
        // Complete the remaining queued shade job through a real worker (which drains pending work
        // before observing `stop`, finishing it as cancelled into `shade_done`).
        let drainer = crate::workers::spawn(1, pool, &replica.shared.inbox);
        drainer.join().expect("drainer finishes queued shade job and stops");
        assert!(pool.is_quiet());
        assert!(replica.finish_end(), "finishes once quiet");
        assert_eq!(pool.next_shade_done(), None, "finish_end drained waiting shade completions");
        assert!(!pool.has_shade_out());
        for light in [0_u32, 1_u32] {
            assert_eq!(replica.api.state(Task::Shade(light)), SlotState::Free, "ticket {light} released");
            assert!(replica.tables.lights[light as usize].shade.in_flight.is_none(), "in_flight {light} cleared");
            assert_eq!(replica.tables.lights[light as usize].beam_pins, [0, 0], "beam pins {light} released");
        }
        assert_eq!(replica.shade.snap_pins, [0, 0], "snapshot pins released");
        assert_eq!(replica.tables.lights[one as usize].shade.published, published_one, "shutdown does not republish");
        assert!(
            replica.tables.lights[other as usize].shade.published.is_none(),
            "shutdown does not publish waiting job"
        );
    }

    /// What the tests of shading on faceted ground hold.
    const FACETED_SHADE: crate::session::ShadeSizing = crate::session::ShadeSizing { actors: 4, max_bones: 8 };

    /// A replica on the faceted ground of `map` that holds `blocks` at the origin, meshed and settled.
    #[allow(unsafe_code)]
    fn faceted_origin(
        table: &MorkBlockTable,
        wg: &crate::world::worldgen::MorkWorldgen,
        map: &std::sync::Arc<crate::world::map::Map>,
        shade_mode: ShadeMode,
        blocks: &Blocks,
    ) -> (Replica, &'static Pool, std::thread::JoinHandle<()>) {
        let spec = MorkSessionSpec { mesh_pages: 64, ..SPEC }.with_squares_of(Some(map));
        let size = crate::session::footprint_with_shade(&spec, FACETED_SHADE).expect("accepted");
        let memory = Layout::from_size_align(size, BLOCK_ALIGNMENT).expect("layout");
        // SAFETY: non-zero aligned layout leaked for the unit test alongside static handles.
        let block = unsafe { alloc_zeroed(memory) };
        // SAFETY: `block` holds `size` zeroed bytes aligned to `BLOCK_ALIGNMENT`.
        let session = unsafe { Session::init_with_shade(block, size, &spec, FACETED_SHADE, table, wg) }.expect("fits");
        // SAFETY: `session` was initialised above and lives for the test.
        let api = unsafe { ApiSide::new(session) };
        let (shared, pool) = (Box::leak(Box::new(Shared::new())), Box::leak(Box::new(Pool::new())));
        // SAFETY: `session` stays pinned at `block` while `pool` is attached.
        pool.attach(unsafe { session.as_ref() });
        let edits_shown = Box::leak(Box::new(Histogram::default()));
        let welcomed = Welcomed { terrain_seed: 1, ramp_cap: 0 };
        let mut replica = Replica::new(shared, pool, api, welcomed, &spec, base_pump(), edits_shown, shade_mode);
        replica.attach_map(std::sync::Arc::clone(map), std::sync::Arc::default());
        let worker = crate::workers::spawn(0, pool, &replica.shared.inbox);

        let mut encoded = Vec::new();
        crate::world::codec::encode(blocks, &mut encoded);
        let parcel = replica.shared.inbox.put(&encoded).expect("parcel");
        let state = ChunkState { version: 1, hash: crate::world::codec::chunk_hash(blocks.iter().copied()) };
        replica.look_from(ORIGIN, MorkViewDistance::cube(0)).expect("fits");
        replica.want(ORIGIN).expect("fits");
        replica.on_event(Event::ChunkState { pos: ORIGIN, state, parcel: Some(parcel) });
        for cx in -1..=1 {
            for cz in -1..=1 {
                let col = ColumnPos::new(cx, cz);
                if replica.column_index(col).is_some() {
                    let heights = [SEEDED; AREA];
                    let mut bytes = Vec::new();
                    encode_heights(&heights, &mut bytes);
                    let p = replica.shared.inbox.put(&bytes).expect("column buffer");
                    replica.on_event(Event::ColumnState {
                        column: col,
                        state: ColumnState { version: 0, hash: heights_hash(&heights) },
                        parcel: Some(p),
                    });
                }
            }
        }
        advance_until(&mut replica, "faceted origin meshed", |r| r.mesh_version(ORIGIN) == Some(1) && r.settled());
        (replica, pool, worker)
    }

    /// A snapshot is shaded with a foot on a slant, lit over its slope; then the slant is made a cube under that foot
    /// and the shade is asked again of the snapshot as it was, no pose having changed: the foot is dark, and a limb past
    /// it that the walk reaches clear of the voxel stays lit. In step and by workers.
    #[test]
    fn a_foot_on_a_slant_goes_dark_when_the_slant_is_made_a_cube() {
        use crate::actors::position::MorkPosition;
        use crate::actors::table::MorkActorHandle;
        use crate::world::block::Facing;
        use crate::world::cone::{MorkBounds, ShadeActorPose};

        clock::start();
        let world = crate::content::tests_support::base_shared();
        let (table, [slant, ..]) = crate::content::tests_support::with_shapes(world.table());
        let mut wg = world.worldgen();
        wg.faceted = 1;
        let map = std::sync::Arc::new(world.map().expect("base map"));
        // The lamp is at [8.5, 8.5, 4.5] and looks along z. The slant rises away from it.
        let foot = VoxelPos::new(8, 7, 10);
        let mut blocks = crate::world::chunk::air();
        blocks[foot.index()] =
            Voxel::new(slant, RampMode::Faced(Facing::of_turns(0).expect("a quarter"))).expect("a word");
        let carrier = beam_carrier(3, VoxelPos::new(8, 5, 4), [0.0; 3], 0);

        let cam = MorkPosition { chunk: [0; 3], offset: [0.0; 3] };
        let mut middles = [[f32::NAN; 3]; 8];
        // Voxels by half metres: just over the slope, and over the voxel.
        middles[0] = [4.25, 3.9, 5.2];
        middles[1] = [4.25, 4.4, 5.2];
        let limbs = |bounds| [ShadeActorPose { handle: MorkActorHandle { slot: 0, generation: 1 }, bounds, bones: 2 }];
        let actors = limbs(MorkBounds { low: [4.0, 3.8, 5.0], high: [4.5, 4.6, 5.4] });

        for mode in [ShadeMode::InStep, ShadeMode::Workers] {
            let (mut replica, pool, worker) = faceted_origin(&table, &wg, &map, mode, &blocks);
            frame(&mut replica, &[carrier]);
            advance_until(&mut replica, "the beam's box", |r| !beams(r).is_empty() && r.settled());
            replica.update_shade_poses_test(1, cam, &actors, &middles);
            // Whether the shade of the box as it is now says the foot and the limb over it lit.
            let lit = |replica: &mut Replica| {
                advance_until(replica, "the shade of the newest box", |r| {
                    let light = &r.tables.lights[0];
                    r.settled() && light.shade.published.is_some_and(|shade| shade.box_rev == light.beam.box_rev)
                });
                let input = ShadePackInput {
                    camera: &cam,
                    handles: &actors.map(|actor| actor.handle),
                    bounds: &actors.map(|actor| actor.bounds),
                    placements: None,
                    submitted: &[1],
                    drawn_pump: 1,
                };
                let mut words = [0; 4];
                replica.pack_shades(&input, &mut words).expect("room");
                assert_eq!(words[0], 1, "one beam's record");
                let bits = words[(words[1] & 0x00ff_ffff) as usize];
                (bits & 1 != 0, bits & 2 != 0)
            };
            assert_eq!(lit(&mut replica), (true, true), "{mode:?}: over the slope");
            let mut now = blocks.clone();
            let cube = Voxel::new(wg.slab, RampMode::Off).expect("a word");
            let poses = replica.shade.pose_rev;
            // Three in turn over the two buffers of a beam, so that each box is also built where another one lay.
            let turn = [cube, Voxel::default(), blocks[foot.index()]];
            for (version, voxel) in (2..).zip(turn.into_iter().cycle().take(7)) {
                let before = replica.tables.lights[0].beam.box_rev;
                now[foot.index()] = voxel;
                replica.hear_edit(EditEvent {
                    pos: ORIGIN,
                    version,
                    index: u16::try_from(foot.index()).expect("a voxel index"),
                    voxel,
                    hash: crate::world::codec::chunk_hash(now.iter().copied()),
                });
                advance_until(&mut replica, "the box after the edit", |r| r.tables.lights[0].beam.box_rev > before);
                assert_eq!(lit(&mut replica), (voxel != cube, true), "{mode:?}: version {version}");
            }
            assert_eq!(replica.shade.pose_rev, poses, "no pose changed");
            pool.stop();
            worker.join().expect("the worker ends");
        }
    }

    /// Trim that lies on a slant's slope in a beam, its point a hair inside the slant, is held to the beam's light, no
    /// brighter and no darker: the shader walks to it from off its face. Deeper in the slant the beam does not reach.
    #[test]
    fn trim_on_a_slope_in_a_beam_is_held_to_its_light_and_none_inside_the_slant() {
        clock::start();
        let world = crate::content::tests_support::base_shared();
        let (table, [slant, ..]) = crate::content::tests_support::with_shapes(world.table());
        let mut wg = world.worldgen();
        wg.faceted = 1;
        let map = std::sync::Arc::new(world.map().expect("base map"));
        // The lamp is at [8.5, 8.5, 4.5] and looks along z. The slant rises away from it.
        let mut blocks = crate::world::chunk::air();
        blocks[VoxelPos::new(8, 7, 10).index()] =
            Voxel::new(slant, RampMode::Faced(crate::world::block::Facing::of_turns(0).expect("a quarter")))
                .expect("a word");
        let (mut replica, pool, worker) = faceted_origin(&table, &wg, &map, ShadeMode::InStep, &blocks);
        frame(&mut replica, &[beam_carrier(3, VoxelPos::new(8, 5, 4), [0.0; 3], 0)]);
        advance_until(&mut replica, "the beam's box", |r| !beams(r).is_empty() && r.settled());

        let drawn = drawn_from(&replica, [8, 10, 8]);
        let mut storage = light_check(4);
        let mut check = laid(&mut storage, 4);
        let beam = beams(&replica)[0].pose.beam;
        let wrong = [-1.0 / 1024.0, 1.0 / 1024.0, 0.006, 1.0 / 16.0].map(|deep| {
            let at = [8.5, 7.5 - deep, 10.5];
            #[allow(clippy::cast_possible_truncation)] // near the frame
            let level = f32::from(beam.light_at(at.map(|v| v as f32), |_| false));
            assert!(level > 2.0, "the beam would reach it but for the slant");
            // It faces up and back along z, as the slope does: a 256th of a voxel out along that is 0.0055 of one down.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // whole, and above nought
            let actor_bone = 2 * (f64::from(TRIM_FACING) * (1.0 - std::f64::consts::FRAC_1_SQRT_2)).round() as u32;
            let [lit, dark] = [level, 0.0].map(|level| {
                let trim = MorkLightSample {
                    surface: TRIM_SAMPLE,
                    actor_row: TRIM_FACING,
                    actor_bone,
                    ..pixel_at(&drawn.eye, at, level)
                };
                let out = judged_at_midnight(&replica, &mut check, &drawn, &[trim]).expect("a pixel");
                assert_eq!(out.bounded, 1, "judged");
                (out.brighter, out.darker_trims)
            });
            (lit, dark)
        });
        let [reached, shut] = [((0, 0), (0, 1)), ((1, 0), (0, 0))];
        assert_eq!(wrong, [reached, reached, shut, shut], "drawn in the beam's light, and dark");

        pool.stop();
        worker.join().expect("the worker ends");
    }

    /// On faceted ground, worker shading and in-step shading agree bit-for-bit on a limb inside a
    /// naturally filled straddling slope voxel (lit) and a limb behind a `Mark::Whole` wall (dark),
    /// and `Replica::check_light` rebuilds the same faceted box in `light_beams` and still judges
    /// each bone by the walk to its own middle.
    #[test]
    #[allow(unsafe_code, clippy::too_many_lines)]
    fn faceted_replica_check_light_and_in_step_agree_with_worker_shading() {
        use crate::actors::position::MorkPosition;
        use crate::actors::table::MorkActorHandle;
        use crate::movement::facets::{CELL_VOXELS, ChunkGround, Mark, NODES, NODES_A_SIDE};
        use crate::session::Outcome;
        use crate::world::cone::{MorkBounds, ShadeActorPose, shade_words_for};
        use crate::world::coords::EDGE;
        use std::sync::Arc;

        clock::start();
        let world = crate::content::tests_support::base_shared();
        let table = world.table();
        let mut wg = world.worldgen();
        wg.faceted = 1;
        let map = Arc::new(world.map().expect("base map"));

        // 45-degree natural slope `y_surf(z) = 4.3 + (z - 8)` plus a `Mark::Whole` stone wall at
        // `x = 5..=7, y = 6..=10, z = 9`. Voxel `[8, 7, 11]` is naturally filled and straddling
        // over solid earth `[8, 6, 11]`.
        let mut nodes = [0_i16; NODES];
        for iy in 0..NODES_A_SIDE {
            for iz in 0..NODES_A_SIDE {
                for ix in 0..NODES_A_SIDE {
                    let wy = i32::try_from(iy * CELL_VOXELS).expect("small");
                    let wz = i32::try_from(iz * CELL_VOXELS).expect("small");
                    let d = (4 * 256 + 77 + (wz - 8) * 256 - wy * 256).clamp(i32::from(i16::MIN), i32::from(i16::MAX));
                    nodes[ix + NODES_A_SIDE * (iz + NODES_A_SIDE * iy)] = i16::try_from(d).expect("clamped");
                }
            }
        }
        let mut ground = ChunkGround::new(nodes);
        let mut blocks = crate::world::chunk::air();
        let natural_rock = bare(wg.rock);
        for y in 0..EDGE {
            for z in 0..EDGE {
                for x in 0..EDGE {
                    if ground.filled([x, y, z]) {
                        blocks[local_index(x, y, z)] = natural_rock;
                    }
                }
            }
        }
        let wall_vox = Voxel::new(wg.slab, RampMode::Off).expect("wall fits");
        for y in 6..=10 {
            for x in 5..=7 {
                blocks[local_index(x, y, 9)] = wall_vox;
                ground.set_mark([x, y, 9], Some(Mark::Whole));
            }
        }
        assert!(ground.filled([8, 7, 11]) && !ground.wholly_ground([8, 7, 11]) && ground.wholly_ground([8, 6, 11]));

        let max_bones = FACETED_SHADE.max_bones as usize;
        let wpr = shade_words_for(max_bones);
        let carrier = beam_carrier(3, VoxelPos::new(8, 5, 4), [0.0; 3], 0);
        let make_faceted = |shade_mode: ShadeMode| {
            let (mut replica, pool, worker) = faceted_origin(&table, &wg, &map, shade_mode, &blocks);
            let slot = replica.tables.entries[replica.entry_of(ORIGIN).expect("origin")].resident.expect("held").slot;
            // SAFETY: replica is settled and no job reads `slot` before the beam frame below.
            unsafe {
                let writer = replica.api.worker_side(Task::Chunk(slot));
                crate::world::chunk::store(&blocks, writer.payload_mut(slot));
                writer.write_ground(slot, ground.clone());
                writer.finish(Outcome::Built);
            }
            replica.api.delivered(Task::Chunk(slot));
            frame(&mut replica, &[carrier]);
            advance_until(&mut replica, "faceted beam settled", |r| !beams(r).is_empty() && r.settled());
            (replica, pool, worker)
        };

        let (mut async_r, async_pool, async_worker) = make_faceted(ShadeMode::Workers);
        let (mut step_r, step_pool, step_worker) = make_faceted(ShadeMode::InStep);

        let cam = MorkPosition { chunk: [0; 3], offset: [0.0; 3] };
        let actors = [
            ShadeActorPose {
                handle: MorkActorHandle { slot: 0, generation: 1 },
                bounds: MorkBounds { low: [4.0, 3.7, 5.3], high: [4.5, 4.7, 5.8] },
                bones: 2,
            },
            ShadeActorPose {
                handle: MorkActorHandle { slot: 1, generation: 1 },
                bounds: MorkBounds { low: [3.0, 3.7, 5.3], high: [3.5, 4.7, 5.8] },
                bones: 2,
            },
        ];
        let mut middles = [[f32::NAN; 3]; 16];
        // Actor 0 bone 0 sits at `[8.5, 7.75, 11.1]` voxels (inside naturally filled straddling
        // `[8, 7, 11]`, above `y_surf(11.1) = 7.40`); actor 1 bone 0 sits behind the stone wall.
        middles[0] = [4.25, 3.875, 5.55];
        middles[max_bones] = [3.25, 3.875, 5.55];

        step_r.update_shade_poses_test(1, cam, &actors, &middles);
        assert!(!step_pool.has_shade_out(), "in-step submits no shade jobs");
        async_r.update_shade_poses_test(1, cam, &actors, &middles);
        advance_until(&mut async_r, "async shade finished", |r| r.tables.lights[0].shade.published.is_some());

        let handles = [actors[0].handle, actors[1].handle];
        let bounds = [actors[0].bounds, actors[1].bounds];
        let submitted = [1_u32; 2];
        let input = ShadePackInput {
            camera: &cam,
            handles: &handles,
            bounds: &bounds,
            placements: None,
            submitted: &submitted,
            drawn_pump: 1,
        };
        let mut async_words = vec![0_u32; 2 * (2 + wpr)];
        let mut step_words = vec![0_u32; 2 * (2 + wpr)];
        assert_eq!(async_r.pack_shades(&input, &mut async_words), step_r.pack_shades(&input, &mut step_words));
        assert_eq!(async_words, step_words, "worker and in-step faceted shading match bit-for-bit");
        let bit = |row: usize, bone: usize| -> bool {
            let first = (step_words[2 * row + 1] & 0x00ff_ffff) as usize;
            ((step_words[first + bone / 32] >> (bone % 32)) & 1) != 0
        };
        assert!(bit(0, 0), "limb inside straddling slope voxel above drawn ground is lit");
        assert!(!bit(1, 0), "limb behind Mark::Whole stone wall stays dark");

        // `check_light` rebuilds the faceted box in `light_beams` and judges each actor pixel by
        // the walk to its part's middle while checking published records apart in `bad_records`:
        // actor 0 bone 0 (middle in cleared straddling slope voxel `[8, 7, 11]`) requires beam
        // light, actor 1 bone 0 (behind the stone wall) passes dark, and clearing actor 0's
        // published bit reports `bad_records = 1` apart from pixel `darker`.
        let eye = MorkPosition::of_voxel_centre([carrier.eye.x, carrier.eye.y, carrier.eye.z]);
        let drawn = MorkLightFrame { eye, settle_epoch: step_r.settle_epoch(), clock_tick: 0, width: 0 };
        let beam = beams(&step_r)[0].pose.beam;
        let sample_at = [8.5, 8.5, 6.5];
        let sim = f32::from(beam.light_at([8.5, 8.5, 6.5], |_| false));
        assert!(sim > 0.0, "sample point lies in the open beam");
        let mut storage = light_check(4);
        let mut check = laid(&mut storage, 4);

        let lit_slope = [actor_part_pixel(&drawn.eye, sample_at, sim, 0, 0)];
        let clean = judged_at_midnight(&step_r, &mut check, &drawn, &lit_slope).expect("ok");
        assert_eq!(
            (clean.settled, clean.judged, clean.actors, clean.beamed, clean.darker, clean.bad_records),
            (1, 1, 1, 1, 0, 0)
        );
        let dark_slope =
            judged_at_midnight(&step_r, &mut check, &drawn, &[actor_part_pixel(&drawn.eye, sample_at, 0.0, 0, 0)])
                .expect("ok");
        assert_eq!(
            (dark_slope.settled, dark_slope.judged, dark_slope.actors, dark_slope.beamed, dark_slope.darker),
            (1, 1, 1, 1, 1),
            "black pixel on clear limb in straddling slope voxel fails"
        );
        assert_eq!(dark_slope.bad_records, 0);
        let blocked_dark =
            judged_at_midnight(&step_r, &mut check, &drawn, &[actor_part_pixel(&drawn.eye, sample_at, 0.0, 1, 0)])
                .expect("ok");
        assert_eq!(
            (blocked_dark.settled, blocked_dark.judged, blocked_dark.actors, blocked_dark.beamed, blocked_dark.darker),
            (1, 1, 1, 0, 0),
            "dark pixel on wall-blocked limb on slope passes"
        );
        assert_eq!(blocked_dark.bad_records, 0);

        let pub_out = step_r.tables.lights[0].shade.published.expect("shaded in step").output;
        // SAFETY: in-step mode has no shade workers touching `pub_out`.
        let (_, rec_words) = unsafe { step_r.api.shade_output_mut(0, pub_out) };
        rec_words[0] = 0;
        let bad = judged_at_midnight(&step_r, &mut check, &drawn, &lit_slope).expect("ok");
        assert_eq!(
            (bad.settled, bad.darker, bad.bad_records),
            (1, 0, 1),
            "check_light catches cleared lit bone in straddling voxel as a bad record"
        );

        async_pool.stop();
        async_worker.join().expect("async worker stops");
        step_pool.stop();
        step_worker.join().expect("step worker stops");
    }
}
