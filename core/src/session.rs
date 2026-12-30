//! A session's world, living in the session block the client lends (D-AHGQ7ATNXARUGNTS). Layout,
//! each region 64-byte aligned:
//! - the `Session` header;
//! - one `SlotHeader` per chunk slot, then one chunk payload per slot, `chunk::SLOT_BYTES` long;
//! - one `ColumnHeader` per column record, then each one's `ColumnTops`, then each one's
//!   `Heights`, which its job reads;
//! - one `MeshHeader` per mesh slot, as many as chunk slots;
//! - the mesh pages: a `[i32; 4]` header each (the chunk's position and how many of the page's
//!   quads are its), a link each to the next page of the same mesh, the free page stack, and the
//!   pages' quads, `PAGE_QUADS` each. The client mirrors headers and quads on the GPU one to one,
//!   so a page is drawn from where it is;
//! - one `LightHeader` per light slot, `LIGHT_SLOTS` of them, then three carried lights' bytes per
//!   slot (`world::light::CARRIED_LIGHT_BYTES`): the one published and the one its next job writes,
//!   and the one the API thread merges the lights of others into when the slot draws them too
//!   (`MERGED_BUFFER`, `replica::lights`);
//! - one `ConeHeader` per cone job out at once (`MAX_CONE_JOBS_OUT`), then two beam boxes per light
//!   slot (`world::cone::BEAM_BOX_WORDS`): the published one and the one its next cone job writes;
//! - one `OverlayRecord` per shown chunk slot (`predicted_slots`), holding the voxel list a
//!   `JobKind::Overlay` worker applies over its resident source chunk;
//! - one `EditRecord` per edit job out at once (`EDIT_RECORDS`), holding the run of edits it makes;
//! - when actors and bones are sized (`ShadeSizing`), the flashlight-shading records: one
//!   `ShadeHeader` per light slot, `SHADE_SNAPSHOTS` pose snapshots (headers, actor bounds, bone
//!   middles) and `SHADE_OUTPUTS` per light slot of generation arrays and bone-bit words;
//! - the replica's tables, which only the API thread touches (`replica::Tables`).
//!
//! Who touches what, which is the whole synchronisation story:
//! - A task's record (a chunk slot, a column record, a mesh slot, a light slot or a cone job's) is the API thread's while
//!   Free or delivered, and one worker's from Queued until it publishes a terminal state with a
//!   release store. The API thread may ask the worker to skip the task, but the worker may
//!   already have checked for cancellation and finish normally.
//! - Its output (a payload, the tops, the pages a mesh took) is plain memory: a worker writes it
//!   before that store; the client reads it only after the pump that delivered the completion,
//!   which took it from the completion queue's lock.
//! - A job's inputs are its record's own header, written before the job is queued (the queue's
//!   lock orders them for the worker), and the outputs of the records it names as its sources,
//!   which the API thread leaves untouched until the job completes.
//! - The free page stack is under its own lock: workers take pages from it, the API thread gives a
//!   retired mesh's pages back.
//! - The thread roles are types: `ApiSide` for the one API thread, `WorkerSide` for the workers.

// Slot payloads are raw memory in the session block, shared with the workers.
#![allow(unsafe_code)]

use std::mem::size_of;
use std::ptr::NonNull;
use std::sync::Mutex;
use std::sync::atomic::{
    AtomicI32, AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use crate::actors::arena::Arena;
use crate::actors::position::MorkPosition;
use crate::content::{MAX_PREDICTED_BUILDS, MAX_SLOTS};
use crate::movement::facets::ChunkGround;
use crate::replica::Tables;
use crate::world::ChunkPos;
use crate::world::block::MorkBlockTable;
use crate::world::buildings::trim::{MAX_PLAN_TRIM, MAX_TRIMMED_IN_CHUNK};
use crate::world::chunk::{self, SLOT_BYTES};
use crate::world::cone::{
    BEAM_BOX_CHUNKS, BEAM_BOX_COLUMNS, BEAM_BOX_WORDS, Beam, ShadeActorPose, ShadeSnapshot, shade_words_for,
};
use crate::world::coords::{AREA, CHUNK_EDGE_METRES, VOXEL_METRES, VoxelPos};
use crate::world::light::{
    ACTOR_BOX_CHUNKS, ACTOR_BOX_COLUMNS, ActorLight, Body, CARRIED_LIGHT_BYTES, ColumnTops, NEIGHBOUR_COLUMNS,
    NEIGHBOURS, NO_TOP,
};
use crate::world::mesh::trim::TrimTriangle;
use crate::world::mesh::{JobGround, MAX_QUADS, Quad};
use crate::world::plants::glow::{CHUNK_GLOWS, ChunkGlows, GLOWS};
use crate::world::sky::Heights;
use crate::world::voxel::Voxel;
use crate::world::worldgen::MorkWorldgen;

mod squares;
use squares::SquareRoom;
pub use squares::{SQUARE_SLOTS, SquareSource, square_slot};

/// Block alignment the client must provide; the cache-line size covers every field.
pub const BLOCK_ALIGNMENT: usize = 64;

/// The quads of one mesh page: a page is what the GPU copy is updated by, so it is small enough
/// that a chunk wastes little of its last one, and large enough that a mesh is a few.
pub const PAGE_QUADS: usize = 64;
/// The quads of a run, the part of a page the client lists for drawing on its own: every slot
/// listed costs the GPU alike, filled or not, and a run whose faces all point away from the eye
/// need not be listed. Smaller runs leave less of each unlisted, at more CPU work a frame.
pub const RUN_QUADS: usize = 16;
pub const PAGE_RUNS: usize = PAGE_QUADS / RUN_QUADS;
/// The chunks along each edge of a sector, the cube of chunks the live pages are grouped in so the
/// client's cull rejects a sector's pages with one test (`pages::PageList`). Larger sectors are
/// fewer tests a frame but more pages examined at the frustum's edges; at 4 the two cost the
/// least together (D-DHZVLWI4XB3733HL).
pub const SECTOR_CHUNKS: i32 = 4;
/// The facings a quad can have, `world::mesh::Quad::face`.
pub const FACES: usize = 6;
/// The bits of a page header's last word below its runs' faces: one less than its quads, which are 1 to
/// `PAGE_QUADS` (`page_count`).
pub const PAGE_COUNT_BITS: u32 = 6;
/// The bit of a page header's last word, above its runs' faces, that says the page holds ladders'
/// faces (`paged`).
pub const PAGE_LADDERS: u32 = 1 << 31;
/// The bit of a page's word that says it holds a building's trim, triangles of a form of their own
/// (`world::mesh::trim`).
pub const PAGE_TRIM: u32 = 1 << 30;
const _: () = {
    assert!(PAGE_QUADS.is_multiple_of(RUN_QUADS));
    assert!(PAGE_QUADS <= 1 << PAGE_COUNT_BITS);
    assert!(
        PAGE_COUNT_BITS as usize + PAGE_RUNS * FACES <= PAGE_TRIM.trailing_zeros() as usize,
        "the header's word holds the count, the faces and the ladders' bit"
    );
};
/// The most mesh pages a session holds; page and quad numbers stay well inside what the client's
/// shader indexes with.
pub const MAX_MESH_PAGES: u32 = 1 << 18;
/// The end of a mesh's chain of pages, and a mesh that has none.
pub const NO_PAGE: u32 = u32::MAX;
/// A neighbour a mesh job has no chunk of: its voxels are what the column tops make of them. Also a
/// column a light job has no record of, which it takes as open sky (`OPEN_TOPS`).
pub const NO_SLOT: u32 = u32::MAX;
/// The light slots a session holds, for the lit actors nearest the eye of the told set, whether or not the client
/// draws them (D-KVS3DS6QHWFJRKUP). The count is the client's budget of carried lights, apart from how many actors a
/// tick tells of; a slot is a bit of the ABI's 64-bit masks.
pub const LIGHT_SLOTS: u32 = 31;
const _: () = assert!(LIGHT_SLOTS <= u64::BITS, "a slot is a bit of the ABI's masks");
/// The bytes of one of a light slot's buffers: a carried light's, at the block's alignment.
pub const LIGHT_BUFFER_BYTES: usize = CARRIED_LIGHT_BYTES.next_multiple_of(BLOCK_ALIGNMENT);
/// A light slot's buffers: the two its jobs write in turn, and the merged one.
pub const LIGHT_BUFFERS: u32 = 3;
/// The buffer the API thread merges a slot's light and the lights it draws with it into; no job
/// writes it.
pub const MERGED_BUFFER: u32 = 2;
/// The cone jobs out at once, each with a record of its own holding the chunk slots and columns of
/// a beam's box, which it pins; a beam due past them waits its turn.
pub const MAX_CONE_JOBS_OUT: u32 = 2;
/// The chunk slots held apart for the cone jobs out: a chunk replaced or let go under a pinned job
/// keeps its slot until the job is done, so streaming never finds the slots it needs taken.
#[allow(clippy::cast_possible_truncation)] // a box's chunk count is a few hundred
pub const CONE_SLOT_RESERVE: u32 = MAX_CONE_JOBS_OUT * BEAM_BOX_CHUNKS as u32;
/// The bytes of one of a light slot's beam buffers: a beam's box, at the block's alignment.
pub const BEAM_BUFFER_BYTES: usize = (BEAM_BOX_WORDS * size_of::<u32>()).next_multiple_of(BLOCK_ALIGNMENT);
/// A light slot's beam buffers: the published box and the one its next cone job writes.
pub const BEAM_BUFFERS: u32 = 2;
/// Pose snapshots kept for flashlight shading: one workers read while the main thread writes the
/// other.
pub const SHADE_SNAPSHOTS: u32 = 2;
/// Shade output buffers per light slot: one drawn from while a worker writes the other.
pub const SHADE_OUTPUTS: u32 = 2;

/// Sizes the session block's flashlight-shading buffers from the declared actor slots and the
/// largest loaded rig's bones (D-PSG42SGCEEZ762OS). Zero on either reserves nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShadeSizing {
    pub actors: u32,
    pub max_bones: u32,
}

impl ShadeSizing {
    pub const NONE: Self = Self { actors: 0, max_bones: 0 };

    pub const fn active(self) -> bool {
        self.actors > 0 && self.max_bones > 0
    }
}
/// The tops of a column no chunk the client wants is lit from, which a light job reads as open sky:
/// the brightest it can be, so a light near the held volume's edge is never darker for want of it.
pub static OPEN_TOPS: ColumnTops = [NO_TOP; AREA];

/// What the client asks of a session: how many chunks it holds resident, the spare slots in which
/// a chunk's next version is built while its current one is in use, how many actors it draws, the
/// chunk columns whose tops the sky light starts from, the pages its meshes fill, and how many builds
/// of the player's own it predicts.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MorkSessionSpec {
    pub resident_chunks: u32,
    pub spare_slots: u32,
    /// The client's own crowd, which a bench or trial stands and play does not; 0 for none. The actor table follows the
    /// world in the same block, which the C API lays out, holding the crowd and the server's actors it draws.
    pub actors: u32,
    /// The most of the server's actors the client draws, the player's own among them; 0 for a client that draws none.
    /// The table holds the announced slots up to it, and a server announcing more is declined before the session.
    pub remote_actors: u32,
    pub columns: u32,
    pub mesh_pages: u32,
    /// How many builds the player's own predictor keeps an account of (`predict`), which the session's
    /// block does not hold: it travels with the spec the content makes, so that the client states
    /// what it keeps of the world in one place. At most `MAX_PREDICTED_BUILDS`; 0 for none.
    pub predicted_builds: u32,
    /// Shown slots in the session block for drawing chunks with predicted builds, each with its
    /// own overlay record (`OverlayRecord`); 0 for none.
    pub predicted_slots: u32,
    /// The slots for the map's squares: `SQUARE_SLOTS` on new ground, 0 on old.
    pub squares: u32,
    /// The room of each slot for the buildings of a square and for their doors, the most the map's content can
    /// place in one (`world::ground::Room`); `with_squares_of` says all three.
    pub square_buildings: u32,
    pub square_doors: u32,
}

/// The box bound on how many chunks a player's reach sphere of `reach` metres can touch:
/// `(ceil((2 * reach + voxel) / edge) + 1)^3`, bounding the chunks a player can edit without
/// moving.
pub fn reach_chunk_bound(reach: f32) -> u32 {
    #[allow(clippy::cast_precision_loss, reason = "CHUNK_EDGE_METRES is 8, exact in f32")]
    let edge = CHUNK_EDGE_METRES as f32;
    let span = ((2.0 * reach.max(0.0) + VOXEL_METRES) / edge).ceil();
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "span is non-negative and small for any valid reach"
    )]
    let side = (span as u32).saturating_add(1);
    side.saturating_pow(3)
}

/// The derived `2 * C` shown-slot count for a player with `reach` metres: two shown slots per
/// chunk the reach sphere can touch (one drawn and one rebuilding or pinned).
pub fn derived_predicted_slots(reach: f32) -> u32 {
    reach_chunk_bound(reach).saturating_mul(2)
}

impl MorkSessionSpec {
    /// The chunk slots held for resident chunks, spares and the cone jobs' reserve, before any
    /// shown slots for predicted builds.
    pub fn regular_slots(&self) -> Option<u32> {
        let terrain = (1..=MAX_SLOTS).contains(&self.columns) && (1..=MAX_MESH_PAGES).contains(&self.mesh_pages);
        (terrain && self.resident_chunks >= 1 && self.spare_slots >= 1 && self.predicted_builds <= MAX_PREDICTED_BUILDS)
            .then(|| self.resident_chunks.checked_add(self.spare_slots)?.checked_add(CONE_SLOT_RESERVE))
            .flatten()
            .filter(|slots| *slots <= MAX_SLOTS)
    }

    /// The chunk slots the block holds, and as many mesh slots; `None` for a spec that cannot
    /// work. An edit is built in a spare slot while the chunk's current version stays readable,
    /// so without one no edit can land. The cone jobs' reserve (`CONE_SLOT_RESERVE`) and any
    /// shown slots (`predicted_slots`) come on top of the resident chunks and the spares.
    pub fn slots(&self) -> Option<u32> {
        self.regular_slots()?.checked_add(self.predicted_slots).filter(|slots| *slots <= MAX_SLOTS)
    }
}

/// Why a session block was not set up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InitError {
    /// The spec, the announcement, the block table or the worldgen cannot work.
    BadSpec,
    /// The block is too small or not aligned.
    BadBlock,
}

/// What a worker is asked to do, and the record it is done in: a chunk slot, a mesh slot, a
/// column record or a light slot. It travels the queues as one word, its kind in the top bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    Chunk(u32),
    Mesh(u32),
    Column(u32),
    Light(u32),
    /// A cone job's record, one of `MAX_CONE_JOBS_OUT`.
    Cone(u32),
    /// A light slot's flashlight-shading job, one of `LIGHT_SLOTS`.
    Shade(u32),
    /// The making of a map square in a slot, one of `SQUARE_SLOTS`, one at a time.
    Square(u32),
}

const TASK_KIND_SHIFT: u32 = 29;
const TASK_INDEX: u32 = (1 << TASK_KIND_SHIFT) - 1;
const _: () = assert!(MAX_SLOTS <= TASK_INDEX, "a record's index fits below the task's kind");

impl Task {
    pub fn encode(self) -> u32 {
        match self {
            Self::Chunk(index) => index,
            Self::Mesh(index) => 1 << TASK_KIND_SHIFT | index,
            Self::Column(index) => 2 << TASK_KIND_SHIFT | index,
            Self::Light(index) => 3 << TASK_KIND_SHIFT | index,
            Self::Cone(index) => 4 << TASK_KIND_SHIFT | index,
            Self::Shade(index) => 5 << TASK_KIND_SHIFT | index,
            Self::Square(index) => 6 << TASK_KIND_SHIFT | index,
        }
    }

    pub fn decode(word: u32) -> Self {
        let index = word & TASK_INDEX;
        match word >> TASK_KIND_SHIFT {
            0 => Self::Chunk(index),
            1 => Self::Mesh(index),
            2 => Self::Column(index),
            3 => Self::Light(index),
            4 => Self::Cone(index),
            5 => Self::Shade(index),
            6 => Self::Square(index),
            _ => unreachable!("a task word is one `encode` made"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum JobKind {
    /// The terrain seed's chunk.
    Generate = 1,
    /// A chunk the server sent whole, which the client's inbox holds.
    Install = 2,
    /// Another slot's chunk with a run of edits made to it (`EditRecord`).
    Edit = 3,
    /// Another slot's chunk with a list of predicted voxels laid over it (`OverlayRecord`), no expected hash.
    Overlay = 4,
}

impl JobKind {
    fn from_raw(raw: u32) -> Self {
        [Self::Generate, Self::Install, Self::Edit, Self::Overlay]
            .into_iter()
            .find(|kind| *kind as u32 == raw)
            .expect("a slot header holds a kind a job was given")
    }
}

/// The most edits one `JobKind::Edit` job builds (matching `MAX_SECTION_EDITS`). How many edits a
/// tick can make to a chunk follows from the content's desk, its player count and what hunters may
/// break in a tick, so one tick can fill more than one job.
pub const MAX_RUN_EDITS: usize = 32;
/// The edit jobs out at once, each with an `EditRecord` of its own; a chunk whose run finds none free
/// waits, as one that finds no free slot does.
pub const EDIT_RECORDS: u32 = 64;

/// One voxel a job writes over the chunk it copies (`JobKind::Edit` and `JobKind::Overlay`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OverlayVoxel {
    pub index: u16,
    pub voxel: Voxel,
}

/// The most voxels a single `JobKind::Overlay` job may write: up to `MAX_EDIT_VOXELS` per
/// predicted build across `MAX_PREDICTED_BUILDS` entries (`plan-review.md` point 7).
pub const MAX_OVERLAY_VOXELS: usize = MAX_PREDICTED_BUILDS as usize * crate::build::MAX_EDIT_VOXELS;

/// The voxel list a `JobKind::Overlay` job lays over its source chunk: lives in the session block's
/// overlay-record region, one record per shown slot, so `SlotHeader` does not widen.
#[repr(C, align(64))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OverlayRecord {
    pub len: u32,
    pub voxels: [OverlayVoxel; MAX_OVERLAY_VOXELS],
}

/// The edits a `JobKind::Edit` job builds into its source chunk, in the order the server made them:
/// lives in the session block's edit-record region, `EDIT_RECORDS` of them.
#[repr(C, align(64))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditRecord {
    pub len: u32,
    pub voxels: [OverlayVoxel; MAX_RUN_EDITS],
}

/// What a worker is asked to build in a chunk slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Job {
    pub kind: JobKind,
    pub pos: ChunkPos,
    /// The terrain seed, for `Generate`.
    pub seed: u64,
    /// The version the chunk is when the job is done.
    pub version: u32,
    /// What the server says of that chunk's hash; the job reports whether it came out so. `Generate`/`Install`: the
    /// hash, as the answer carries it. `Edit`: its check (`fold_check`), which is all an `Edits` says of it.
    pub expected_hash: u64,
    /// `Install`: the inbox buffer holding the chunk. `Edit`/`Overlay`: the slot whose chunk is copied.
    pub source: u32,
    /// `Install`: how many bytes of the inbox buffer are the chunk. Unused by `Overlay`, whose record is bound to its shown slot.
    pub input_len: u32,
    /// `Edit`: the `EditRecord` that holds its edits.
    pub record: u32,
}

/// What a worker is asked to light and mesh in a mesh slot: a chunk, from its neighbourhood.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeshJob {
    pub pos: ChunkPos,
    /// The version of the chunk the mesh is of.
    pub version: u32,
    /// How coarse the mesh is to be: 0 for every voxel, up to `mesh::COARSE_LEVELS`.
    pub level: u32,
    /// The chunk slot of each neighbour, by `light::neighbour`, the chunk's own included; `NO_SLOT`
    /// for one the client does not hold.
    pub sources: [u32; NEIGHBOURS],
    /// The column record of each neighbouring chunk column, by `light::neighbour_column`.
    pub columns: [u32; NEIGHBOUR_COLUMNS],
    /// The longest run a slope of the mesh has, in cells (`slope::Ramps`); 0 draws none.
    pub ramp_cap: u8,
}

/// What a column's tops are found from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum ColumnMode {
    /// The seed's tops, under the heights the edits made: the column has no tops yet, so all of
    /// them are new.
    Fresh = 0,
    /// The seed's tops again, under the heights: they are held already, and the change is found.
    Reseed = 1,
    /// The tops the record holds, under the heights: for heights that changed to a value, never
    /// back to the seed's.
    Edit = 2,
}

impl ColumnMode {
    fn from_raw(raw: u32) -> Self {
        [Self::Fresh, Self::Reseed, Self::Edit]
            .into_iter()
            .find(|mode| *mode as u32 == raw)
            .expect("a slot header holds a mode a job was given")
    }
}

/// What a worker is asked to find in a column record: the column tops of a chunk column, which
/// are the seed's with the heights the edits made laid over them (`world::sky`). The heights are
/// the job's own input region, given with the request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColumnJob {
    pub seed: u64,
    pub x: i32,
    pub z: i32,
    pub mode: ColumnMode,
}

/// What a worker is asked to light in a light slot: the box around one actor's body, for the
/// light the body stands in and, when it carries a light, the grid of that light around its eye.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LightJob {
    pub body: Body,
    /// The voxel the carried light floods from.
    pub eye: VoxelPos,
    /// The carried light's level; 0 for none, when only the actor light is found.
    pub level: u8,
    /// Which of the slot's two buffers the grid is written to.
    pub buffer: u32,
    /// The chunk slot of each chunk of the box, by `light::box_chunk`; `NO_SLOT` for one the client
    /// does not hold.
    pub sources: [u32; ACTOR_BOX_CHUNKS],
    /// The column record of each chunk column of the box, by `light::box_column`; `NO_SLOT` for one
    /// the client follows no column of.
    pub columns: [u32; ACTOR_BOX_COLUMNS],
}

/// What a worker is asked to build in a cone job's record: the opacity box of the beam of a light
/// slot, centred on its eye's voxel (`world::cone::OpacityBoxWriter`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConeJob {
    pub centre: VoxelPos,
    /// The light slot whose beam it is, and which of its beam buffers the box is written to.
    pub light: u32,
    pub buffer: u32,
    /// The chunk slot of each chunk of the box, by `cone::beam_box_chunk`; `NO_SLOT` for one the
    /// client does not hold.
    pub sources: [u32; BEAM_BOX_CHUNKS],
    /// The column record of each chunk column of the box, x fastest; `NO_SLOT` for one the client
    /// follows no column of.
    pub columns: [u32; BEAM_BOX_COLUMNS],
}

/// What a worker is asked to build in a light slot's shade record: limb shadow bit-records for
/// every actor of `snapshot` that `beam` looks into, walked through `box_buffer` (centred on
/// `centre`) and written to `output`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadeJob {
    pub beam: Beam,
    pub centre: VoxelPos,
    pub box_buffer: u32,
    pub snapshot: u32,
    pub output: u32,
}

/// Header of one pose snapshot in the session block: the camera origin the snapshot's camera-
/// relative actor bounds and bone middles are expressed from, and how many actors are present.
#[repr(C, align(64))]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShadePoseHeader {
    pub origin: MorkPosition,
    pub count: u32,
}

/// The tops a column job changed, as the range of heights they moved among: those between the
/// lowest and the highest, a voxel whose sky light may have changed. Empty when none moved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TopsChanged {
    pub lowest: i32,
    pub highest: i32,
}

impl TopsChanged {
    pub const NONE: Self = Self { lowest: i32::MAX, highest: i32::MIN };
    pub const EVERYTHING: Self = Self { lowest: i32::MIN, highest: i32::MAX };

    pub fn is_none(self) -> bool {
        self.lowest > self.highest
    }

    /// Takes in a top that moved from `old` to `new`.
    pub fn moved(&mut self, old: i32, new: i32) {
        self.lowest = self.lowest.min(old.min(new));
        self.highest = self.highest.max(old.max(new));
    }
}

/// The mesh a mesh slot holds: its first page, chained by `ApiSide::next_page`, and its quads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeshOutput {
    pub first_page: u32,
    pub quads: u32,
    /// A quad of it is a slope's, so what is around the chunk shapes it.
    pub sloped: bool,
    /// How many of its pages hold buildings' trim.
    pub trim_pages: u32,
}

#[repr(u32)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SlotState {
    /// The client's: nothing requested.
    Free = 0,
    /// Requested, waiting for a worker.
    Queued = 1,
    /// A worker is writing the output; the client must not read it.
    Writing = 2,
    /// The output is what the job asked for.
    Ready = 3,
    /// The job built a chunk whose hash is not the one the server named.
    Mismatch = 4,
    /// The job's input was not a chunk, or its mesh found no free pages.
    Failed = 5,
    /// Stopped before it finished; the output is garbage.
    Cancelled = 6,
}

impl SlotState {
    fn from_raw(raw: u32) -> Self {
        [Self::Free, Self::Queued, Self::Writing, Self::Ready, Self::Mismatch, Self::Failed, Self::Cancelled]
            .into_iter()
            .find(|state| *state as u32 == raw)
            .expect("a slot header holds a state the core wrote")
    }
}

/// What a worker reports for a task it is done with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The chunk came out with the expected hash.
    Ready {
        hash: u64,
    },
    Mismatch {
        hash: u64,
    },
    /// A mesh, a column's tops, a `JobKind::Overlay` chunk, a `Task::Light` box, or a `Task::Cone`
    /// beam box, none of which have an expected hash to be held against.
    Built,
    Failed,
    Cancelled,
}

/// The API thread's own bookkeeping per record, so a record is never requested again before its
/// completion was delivered: that bounds the completion queue by the record count.
#[repr(u32)]
#[derive(Clone, Copy, PartialEq, Eq)]
enum Handoff {
    Free = 0,
    Requested = 1,
    Delivered = 2,
}

/// Where every record's state starts: what the handoff between the threads reads.
#[repr(C)]
struct Ticket {
    state: AtomicU32,
    handoff: AtomicU32,
    requested_ns: AtomicU64,
    /// Asks the worker to skip a task the API thread no longer needs.
    cancel: AtomicU32,
}

impl Ticket {
    /// One no task has claimed yet, as a zeroed record's is.
    fn free() -> Self {
        Self {
            state: AtomicU32::new(SlotState::Free as u32),
            handoff: AtomicU32::new(Handoff::Free as u32),
            requested_ns: AtomicU64::new(0),
            cancel: AtomicU32::new(0),
        }
    }
}

/// Two cache lines per slot, so neighbouring slots' state never share a line.
#[repr(C, align(64))]
struct SlotHeader {
    ticket: Ticket,
    kind: AtomicU32,
    version: AtomicU32,
    source: AtomicU32,
    input_len: AtomicU32,
    edit: AtomicU32,
    pos: [AtomicI32; 3],
    seed: AtomicU64,
    expected_hash: AtomicU64,
    hash: AtomicU64,
}

#[repr(C, align(64))]
struct MeshHeader {
    ticket: Ticket,
    pos: [AtomicI32; 3],
    version: AtomicU32,
    level: AtomicU32,
    first_page: AtomicU32,
    quads: AtomicU32,
    sources: [AtomicU32; NEIGHBOURS],
    columns: [AtomicU32; NEIGHBOUR_COLUMNS],
    ramp_cap: AtomicU32,
    /// The worker's output, as `MeshOutput::sloped`.
    sloped: AtomicU32,
    /// The worker's output, as `ApiSide::mesh_glows`.
    glows: [[AtomicU32; GLOWS]; CHUNK_GLOWS],
    /// As `MeshOutput::trim_pages`.
    trim_pages: AtomicU32,
}

#[repr(C, align(64))]
struct ColumnHeader {
    ticket: Ticket,
    seed: AtomicU64,
    column: [AtomicI32; 2],
    mode: AtomicU32,
    /// The worker's output: the range of tops that moved, as `TopsChanged`.
    changed: [AtomicI32; 2],
}

#[repr(C, align(64))]
struct LightHeader {
    ticket: Ticket,
    /// The body's lowest and highest voxel, x, y, z each.
    body: [AtomicI32; 6],
    eye: [AtomicI32; 3],
    level: AtomicU32,
    buffer: AtomicU32,
    /// The worker's output: the actor light, sky in the high nibble.
    lit: AtomicU32,
    sources: [AtomicU32; ACTOR_BOX_CHUNKS],
    columns: [AtomicU32; ACTOR_BOX_COLUMNS],
}

#[repr(C, align(64))]
struct ConeHeader {
    ticket: Ticket,
    centre: [AtomicI32; 3],
    light: AtomicU32,
    buffer: AtomicU32,
    sources: [AtomicU32; BEAM_BOX_CHUNKS],
    columns: [AtomicU32; BEAM_BOX_COLUMNS],
}

#[repr(C, align(64))]
struct ShadeHeader {
    ticket: Ticket,
    frame: [AtomicI32; 3],
    centre: [AtomicI32; 3],
    eye: [AtomicU32; 3],
    look: [AtomicU32; 3],
    cos_half_angle: AtomicU32,
    range: AtomicU32,
    level: AtomicU32,
    box_buffer: AtomicU32,
    snapshot: AtomicU32,
    output: AtomicU32,
}

const _: () = assert!(size_of::<SlotHeader>() == 2 * BLOCK_ALIGNMENT);
const _: () = assert!(size_of::<LightHeader>() == 7 * BLOCK_ALIGNMENT);
const _: () = assert!(size_of::<MeshHeader>() == 6 * BLOCK_ALIGNMENT);
const _: () = assert!(size_of::<ColumnHeader>() == BLOCK_ALIGNMENT);
const _: () = assert!(size_of::<ShadeHeader>() == 2 * BLOCK_ALIGNMENT);

/// A mesh page's header: the chunk's position, and a word of one less than how many of the page's quads
/// are its, `PAGE_COUNT_BITS` wide, above which each run has a bit for each facing its quads have, run by run,
/// and above those `PAGE_TRIM` and `PAGE_LADDERS`.
pub type PageHeader = [i32; 4];

/// What a page holds, each kind on pages of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageKind {
    Faces,
    Ladders,
    Trim,
}

impl PageKind {
    /// The kind of a page that holds `quads`, which are all ladders' faces or none.
    #[must_use]
    pub fn of(quads: &[Quad]) -> Self {
        let ladders = quads.iter().filter(|quad| quad.is_ladder()).count();
        assert!(ladders == 0 || ladders == quads.len(), "a page holds ladders' faces alone or none");
        if ladders == 0 { Self::Faces } else { Self::Ladders }
    }

    const fn bit(self) -> u32 {
        match self {
            Self::Faces => 0,
            Self::Ladders => PAGE_LADDERS,
            Self::Trim => PAGE_TRIM,
        }
    }

    fn facings(self, quad: Quad) -> u32 {
        if self == Self::Trim { TrimTriangle::unpack(quad).facings() } else { quad.facings() }
    }
}

/// The header of a page of the chunk at `pos` holding `quads` of `kind`, at least one.
pub fn page_header(pos: ChunkPos, kind: PageKind, quads: &[Quad]) -> PageHeader {
    assert!((1..=PAGE_QUADS).contains(&quads.len()), "a page holds 1 to {PAGE_QUADS} quads, not {}", quads.len());
    let count = u32::try_from(quads.len()).expect("a page's quads");
    let word = quads.chunks(RUN_QUADS).enumerate().fold(count - 1, |word, (run, quads)| {
        let facings = quads.iter().fold(0u32, |facings, &quad| facings | kind.facings(quad));
        word | facings << (PAGE_COUNT_BITS as usize + run * FACES)
    });
    [pos.x, pos.y, pos.z, (word | kind.bit()).cast_signed()]
}

/// How many quads the page of `header` holds, as the client's vertex stage reads it.
#[must_use]
pub fn page_count(header: &PageHeader) -> usize {
    (header[3].cast_unsigned() & ((1 << PAGE_COUNT_BITS) - 1)) as usize + 1
}

/// The quads of each page a mesh of `quads` takes, in order: its ladders' faces, which the mesher
/// puts after every other quad, start a page of their own. The client cuts a ladder's rails and
/// rungs out of its face with a `discard`, and a fragment stage that can discard keeps the GPU from
/// writing depth before it shades, for every fragment it draws, ladder or not: drawn with the rest,
/// it cost all terrain 11 to 16 % at p99 on the reference machine with no ladder in sight. Pages
/// apart let the client draw the rest without it, for at most one page more a chunk with ladders.
pub fn paged(quads: &[Quad]) -> impl Iterator<Item = &[Quad]> {
    debug_assert!(quads.len() <= MAX_QUADS, "a chunk's mesh");
    let (others, ladders) = quads.split_at(quads.iter().position(|quad| quad.is_ladder()).unwrap_or(quads.len()));
    others.chunks(PAGE_QUADS).chain(ladders.chunks(PAGE_QUADS))
}

/// The most triangles of trim a chunk's mesh holds: every building that can meet it at a plan's most.
pub const MAX_TRIM: usize = MAX_TRIMMED_IN_CHUNK * MAX_PLAN_TRIM;

/// The most pages a chunk's mesh takes, which a worker's scratch is sized to once
/// (D-PSG42SGCEEZ762OS): its other quads and its ladders' faces each end on a page of their own
/// that may be part full (`paged`), so one more than the most quads fill, and then its trim's.
pub const MAX_PAGES_PER_MESH: usize = MAX_QUADS.div_ceil(PAGE_QUADS) + 1 + MAX_TRIM.div_ceil(PAGE_QUADS);

#[repr(C, align(64))]
pub struct Session {
    /// Asks workers to skip work when the session ends.
    cancel_all: AtomicU32,
    base: *mut u8,
    slots: u32,
    predicted_slots: u32,
    columns: u32,
    pages: u32,
    kinds: u32,
    shade_actors: u32,
    shade_max_bones: u32,
    shade_words_per_record: u32,
    table: MorkBlockTable,
    worldgen: MorkWorldgen,
    /// How many pages the free stack holds; the stack is the bottom of its region.
    free_pages: Mutex<u32>,
    layout: Layout,
}

// SAFETY: `base` is shared by design; every access through it follows the rules in the module doc.
unsafe impl Sync for Session {}
// SAFETY: as above; the session is handed to the workers by pointer and outlives their use of it.
unsafe impl Send for Session {}

const _: () = assert!(
    !std::mem::needs_drop::<ChunkGround>() && align_of::<ChunkGround>() <= BLOCK_ALIGNMENT,
    "per-slot ChunkGround lives directly in the session block without Drop"
);

#[derive(Clone, Copy)]
struct Layout {
    slots_offset: usize,
    payloads_offset: usize,
    payload_stride: usize,
    columns_offset: usize,
    tops_offset: usize,
    /// Each column record's heights: the input of its job, written when it is requested.
    heights_offset: usize,
    meshes_offset: usize,
    page_headers_offset: usize,
    page_links_offset: usize,
    free_pages_offset: usize,
    pages_offset: usize,
    lights_offset: usize,
    light_buffers_offset: usize,
    cones_offset: usize,
    beam_buffers_offset: usize,
    overlays_offset: usize,
    edits_offset: usize,
    shades_offset: usize,
    shade_pose_headers_offset: usize,
    shade_pose_actors_offset: usize,
    shade_pose_actors_stride: usize,
    shade_pose_middles_offset: usize,
    shade_pose_middles_stride: usize,
    shade_output_gens_offset: usize,
    shade_output_gens_stride: usize,
    shade_output_words_offset: usize,
    shade_output_words_stride: usize,
    tables_offset: usize,
    tables_bytes: usize,
    /// One `ChunkGround` per chunk slot for faceted worlds, placed at the end of the session block.
    grounds_offset: usize,
    ground_stride: usize,
    total: usize,
}

fn layout_with_shade(spec: &MorkSessionSpec, shade: ShadeSizing) -> Option<Layout> {
    let slots = spec.slots()? as usize;
    let (columns, pages) = (spec.columns as usize, spec.mesh_pages as usize);
    let (shade_actors, shade_max_bones, shade_wpr) = if shade.active() {
        let max_bones = shade.max_bones as usize;
        (shade.actors as usize, max_bones, shade_words_for(max_bones))
    } else {
        (0, 0, 0)
    };
    let shade_pose_actors_stride =
        shade_actors.checked_mul(size_of::<ShadeActorPose>())?.checked_next_multiple_of(BLOCK_ALIGNMENT)?;
    let shade_pose_middles_stride = shade_actors
        .checked_mul(shade_max_bones)?
        .checked_mul(size_of::<[f32; 3]>())?
        .checked_next_multiple_of(BLOCK_ALIGNMENT)?;
    let shade_output_gens_stride =
        shade_actors.checked_mul(size_of::<u32>())?.checked_next_multiple_of(BLOCK_ALIGNMENT)?;
    let shade_output_words_stride = shade_actors
        .checked_mul(shade_wpr)?
        .checked_mul(size_of::<u32>())?
        .checked_next_multiple_of(BLOCK_ALIGNMENT)?;
    let shade_headers_bytes = if shade.active() { LIGHT_SLOTS as usize * size_of::<ShadeHeader>() } else { 0 };
    let shade_pose_headers_bytes =
        if shade.active() { SHADE_SNAPSHOTS as usize * size_of::<ShadePoseHeader>() } else { 0 };
    let shade_pose_actors_bytes = (SHADE_SNAPSHOTS as usize).checked_mul(shade_pose_actors_stride)?;
    let shade_pose_middles_bytes = (SHADE_SNAPSHOTS as usize).checked_mul(shade_pose_middles_stride)?;
    let shade_outputs_count = LIGHT_SLOTS as usize * SHADE_OUTPUTS as usize;
    let shade_output_gens_bytes = shade_outputs_count.checked_mul(shade_output_gens_stride)?;
    let shade_output_words_bytes = shade_outputs_count.checked_mul(shade_output_words_stride)?;

    let mut at = size_of::<Session>().next_multiple_of(BLOCK_ALIGNMENT);
    let mut region = |bytes: usize| -> Option<usize> {
        let start = at;
        at = at.checked_add(bytes)?.checked_next_multiple_of(BLOCK_ALIGNMENT)?;
        Some(start)
    };
    let payload_stride = SLOT_BYTES.next_multiple_of(BLOCK_ALIGNMENT);
    let ground_stride = size_of::<ChunkGround>().next_multiple_of(BLOCK_ALIGNMENT);
    let tables_bytes = Tables::bytes(spec)?;
    let square_bytes = match spec.squares {
        0 => 0,
        SQUARE_SLOTS => SquareRoom::bytes(spec)?,
        _ => return None,
    };
    Some(Layout {
        slots_offset: region(slots * size_of::<SlotHeader>())?,
        payloads_offset: region(slots * payload_stride)?,
        payload_stride,
        columns_offset: region(columns * size_of::<ColumnHeader>())?,
        tops_offset: region(columns * size_of::<ColumnTops>())?,
        heights_offset: region(columns * size_of::<Heights>())?,
        meshes_offset: region(slots * size_of::<MeshHeader>())?,
        page_headers_offset: region(pages * size_of::<PageHeader>())?,
        page_links_offset: region(pages * size_of::<u32>())?,
        free_pages_offset: region(pages * size_of::<u32>())?,
        pages_offset: region(pages * PAGE_QUADS * size_of::<Quad>())?,
        lights_offset: region(LIGHT_SLOTS as usize * size_of::<LightHeader>())?,
        light_buffers_offset: region(LIGHT_SLOTS as usize * LIGHT_BUFFERS as usize * LIGHT_BUFFER_BYTES)?,
        cones_offset: region(MAX_CONE_JOBS_OUT as usize * size_of::<ConeHeader>())?,
        beam_buffers_offset: region(LIGHT_SLOTS as usize * BEAM_BUFFERS as usize * BEAM_BUFFER_BYTES)?,
        overlays_offset: region(spec.predicted_slots as usize * size_of::<OverlayRecord>())?,
        edits_offset: region(EDIT_RECORDS as usize * size_of::<EditRecord>())?,
        shades_offset: region(shade_headers_bytes)?,
        shade_pose_headers_offset: region(shade_pose_headers_bytes)?,
        shade_pose_actors_offset: region(shade_pose_actors_bytes)?,
        shade_pose_actors_stride,
        shade_pose_middles_offset: region(shade_pose_middles_bytes)?,
        shade_pose_middles_stride,
        shade_output_gens_offset: region(shade_output_gens_bytes)?,
        shade_output_gens_stride,
        shade_output_words_offset: region(shade_output_words_bytes)?,
        shade_output_words_stride,
        tables_offset: region(tables_bytes)?,
        tables_bytes,
        grounds_offset: region(slots.checked_mul(ground_stride)?)?,
        ground_stride,
        // Last, and found from where the grounds end (`Session::square_room`).
        total: {
            region(square_bytes)?;
            at
        },
    })
}

/// What the block must hold for `spec` with no flashlight shading; `None` when it is refused.
pub fn footprint(spec: &MorkSessionSpec) -> Option<usize> {
    footprint_with_shade(spec, ShadeSizing::NONE)
}

/// What the block must hold for `spec` and `shade`; `None` when refused.
pub fn footprint_with_shade(spec: &MorkSessionSpec, shade: ShadeSizing) -> Option<usize> {
    Some(layout_with_shade(spec, shade)?.total)
}

impl Session {
    /// # Safety
    /// `block` must be valid for writes of `len` bytes and stay untouched by the caller until the
    /// core reports the session closed.
    pub unsafe fn init(
        block: *mut u8,
        len: usize,
        spec: &MorkSessionSpec,
        table: &MorkBlockTable,
        worldgen: &MorkWorldgen,
    ) -> Result<NonNull<Session>, InitError> {
        // SAFETY: delegated to `init_with_shade` with the same block contract.
        unsafe { Self::init_with_shade(block, len, spec, ShadeSizing::NONE, table, worldgen) }
    }

    /// As `init`, reserving flashlight-shading regions sized by `shade`.
    ///
    /// # Safety
    /// `block` must be valid for writes of `len` bytes and stay untouched by the caller until the
    /// core reports the session closed.
    #[allow(clippy::cast_possible_truncation)] // `words_per_record` is at most `u32::MAX / 32 + 1`
    pub unsafe fn init_with_shade(
        block: *mut u8,
        len: usize,
        spec: &MorkSessionSpec,
        shade: ShadeSizing,
        table: &MorkBlockTable,
        worldgen: &MorkWorldgen,
    ) -> Result<NonNull<Session>, InitError> {
        let Some(layout) = layout_with_shade(spec, shade)
            .filter(|_| table.validate().is_ok())
            .filter(|_| worldgen.validate_against_blocks(table).is_ok())
        else {
            return Err(InitError::BadSpec);
        };
        if len < layout.total || !(block as usize).is_multiple_of(BLOCK_ALIGNMENT) {
            return Err(InitError::BadBlock);
        }
        let session = NonNull::new(block).ok_or(InitError::BadBlock)?.cast::<Session>();
        let (shade_actors, shade_max_bones, shade_words_per_record) = if shade.active() {
            (shade.actors, shade.max_bones, shade_words_for(shade.max_bones as usize) as u32)
        } else {
            (0, 0, 0)
        };
        // SAFETY: the block is large enough and aligned, checked above. Zero is a valid state of
        // every record header (all atomics) and of the initial shade snapshots and outputs; the
        // free stack is filled below, highest page first, so pages are taken from the lowest up
        // and the client's copy stays dense.
        unsafe {
            block.write_bytes(0, layout.payloads_offset);
            block.add(layout.columns_offset).write_bytes(0, layout.tops_offset - layout.columns_offset);
            block.add(layout.meshes_offset).write_bytes(0, layout.page_headers_offset - layout.meshes_offset);
            block.add(layout.lights_offset).write_bytes(0, layout.light_buffers_offset - layout.lights_offset);
            block.add(layout.cones_offset).write_bytes(0, layout.beam_buffers_offset - layout.cones_offset);
            block.add(layout.overlays_offset).write_bytes(0, layout.tables_offset - layout.overlays_offset);
            let squares = layout.grounds_offset + layout.ground_stride * spec.slots().expect("checked") as usize;
            block.add(layout.grounds_offset).write_bytes(0, squares - layout.grounds_offset);
            if layout.total > squares {
                SquareRoom::fill(block.add(squares), layout.total - squares, spec);
            }
            #[allow(clippy::cast_ptr_alignment)] // the region is 64-byte aligned
            let stack = block.add(layout.free_pages_offset).cast::<u32>();
            for (at, page) in (0..spec.mesh_pages).rev().enumerate() {
                stack.add(at).write(page);
            }
            session.write(Session {
                cancel_all: AtomicU32::new(0),
                base: block,
                slots: spec.slots().expect("the layout checked the spec"),
                predicted_slots: spec.predicted_slots,
                columns: spec.columns,
                pages: spec.mesh_pages,
                kinds: table.kinds,
                shade_actors,
                shade_max_bones,
                shade_words_per_record,
                table: *table,
                worldgen: *worldgen,
                free_pages: Mutex::new(spec.mesh_pages),
                layout,
            });
        }
        Ok(session)
    }

    pub fn has_shade(&self) -> bool {
        self.shade_actors > 0 && self.shade_max_bones > 0
    }

    pub fn shade_actors(&self) -> u32 {
        self.shade_actors
    }

    pub fn shade_max_bones(&self) -> u32 {
        self.shade_max_bones
    }

    pub fn shade_words_per_record(&self) -> u32 {
        self.shade_words_per_record
    }

    pub fn slot_count(&self) -> u32 {
        self.slots
    }

    pub fn column_count(&self) -> u32 {
        self.columns
    }

    pub fn page_count(&self) -> u32 {
        self.pages
    }

    /// How many block ids the world uses.
    pub fn kinds(&self) -> u32 {
        self.kinds
    }

    /// What each block is.
    pub fn table(&self) -> &MorkBlockTable {
        &self.table
    }

    /// What the session's terrain is generated from, besides its seed.
    pub fn worldgen(&self) -> &MorkWorldgen {
        &self.worldgen
    }

    /// Record `index` of a region of `count` records of `T` at `offset`.
    #[allow(clippy::cast_ptr_alignment)] // the block is 64-byte aligned and every region keeps its records aligned
    fn record<T>(&self, offset: usize, count: u32, index: u32) -> *mut T {
        assert!(index < count, "record {index} is outside the session's {count}");
        // SAFETY: init reserved `count` records of `T` at `offset`, inside the block.
        unsafe { self.base.add(offset).cast::<T>().add(index as usize) }
    }

    fn header(&self, slot: u32) -> &SlotHeader {
        // SAFETY: a header region, set up by init.
        unsafe { &*self.record(self.layout.slots_offset, self.slots, slot) }
    }

    fn mesh_header(&self, mesh: u32) -> &MeshHeader {
        // SAFETY: a header region, set up by init.
        unsafe { &*self.record(self.layout.meshes_offset, self.slots, mesh) }
    }

    fn column_header(&self, column: u32) -> &ColumnHeader {
        // SAFETY: a header region, set up by init.
        unsafe { &*self.record(self.layout.columns_offset, self.columns, column) }
    }

    fn light_header(&self, light: u32) -> &LightHeader {
        // SAFETY: a header region, set up by init.
        unsafe { &*self.record(self.layout.lights_offset, LIGHT_SLOTS, light) }
    }

    fn cone_header(&self, cone: u32) -> &ConeHeader {
        // SAFETY: a header region, set up by init.
        unsafe { &*self.record(self.layout.cones_offset, MAX_CONE_JOBS_OUT, cone) }
    }

    fn shade_header(&self, light: u32) -> &ShadeHeader {
        assert!(self.has_shade(), "session has no shade region");
        // SAFETY: a header region, set up by init when `has_shade()`.
        unsafe { &*self.record(self.layout.shades_offset, LIGHT_SLOTS, light) }
    }

    fn shade_pose_header_ptr(&self, snapshot: u32) -> *mut ShadePoseHeader {
        assert!(self.has_shade(), "session has no shade region");
        self.record(self.layout.shade_pose_headers_offset, SHADE_SNAPSHOTS, snapshot)
    }

    #[allow(clippy::cast_ptr_alignment)] // 64-byte aligned region and stride
    fn shade_pose_actors_ptr(&self, snapshot: u32) -> *mut ShadeActorPose {
        assert!(self.has_shade() && snapshot < SHADE_SNAPSHOTS, "shade pose snapshot {snapshot} out of range");
        // SAFETY: init reserved `SHADE_SNAPSHOTS` snapshots at this stride inside the block.
        unsafe {
            self.base
                .add(self.layout.shade_pose_actors_offset + snapshot as usize * self.layout.shade_pose_actors_stride)
                .cast::<ShadeActorPose>()
        }
    }

    #[allow(clippy::cast_ptr_alignment)] // 64-byte aligned region and stride
    fn shade_pose_middles_ptr(&self, snapshot: u32) -> *mut [f32; 3] {
        assert!(self.has_shade() && snapshot < SHADE_SNAPSHOTS, "shade pose snapshot {snapshot} out of range");
        // SAFETY: init reserved `SHADE_SNAPSHOTS` snapshots at this stride inside the block.
        unsafe {
            self.base
                .add(self.layout.shade_pose_middles_offset + snapshot as usize * self.layout.shade_pose_middles_stride)
                .cast::<[f32; 3]>()
        }
    }

    #[allow(clippy::cast_ptr_alignment)] // 64-byte aligned region and stride
    fn shade_output_gens_ptr(&self, light: u32, output: u32) -> *mut u32 {
        assert!(
            self.has_shade() && light < LIGHT_SLOTS && output < SHADE_OUTPUTS,
            "shade output ({light}, {output}) out of range"
        );
        let at = (light as usize * SHADE_OUTPUTS as usize + output as usize) * self.layout.shade_output_gens_stride;
        // SAFETY: init reserved `LIGHT_SLOTS * SHADE_OUTPUTS` buffers inside the block.
        unsafe { self.base.add(self.layout.shade_output_gens_offset + at).cast::<u32>() }
    }

    #[allow(clippy::cast_ptr_alignment)] // 64-byte aligned region and stride
    fn shade_output_words_ptr(&self, light: u32, output: u32) -> *mut u32 {
        assert!(
            self.has_shade() && light < LIGHT_SLOTS && output < SHADE_OUTPUTS,
            "shade output ({light}, {output}) out of range"
        );
        let at = (light as usize * SHADE_OUTPUTS as usize + output as usize) * self.layout.shade_output_words_stride;
        // SAFETY: init reserved `LIGHT_SLOTS * SHADE_OUTPUTS` buffers inside the block.
        unsafe { self.base.add(self.layout.shade_output_words_offset + at).cast::<u32>() }
    }

    fn ticket(&self, task: Task) -> &Ticket {
        match task {
            Task::Chunk(slot) => &self.header(slot).ticket,
            Task::Mesh(mesh) => &self.mesh_header(mesh).ticket,
            Task::Column(column) => &self.column_header(column).ticket,
            Task::Light(light) => &self.light_header(light).ticket,
            Task::Cone(cone) => &self.cone_header(cone).ticket,
            Task::Shade(light) => &self.shade_header(light).ticket,
            Task::Square(slot) => &self.square_room().expect("a making has room").jobs[slot as usize].ticket,
        }
    }

    /// Beam buffer `buffer` of light slot `light`, `BEAM_BOX_WORDS` long.
    #[allow(clippy::cast_ptr_alignment)] // the region and each buffer are 64-byte aligned
    fn beam_buffer_ptr(&self, light: u32, buffer: u32) -> *mut u32 {
        assert!(
            light < LIGHT_SLOTS && buffer < BEAM_BUFFERS,
            "light slot {light}'s beam buffer {buffer} is outside the session"
        );
        let at = (light as usize * BEAM_BUFFERS as usize + buffer as usize) * BEAM_BUFFER_BYTES;
        // SAFETY: init reserved `BEAM_BUFFERS` buffers per light slot inside the block.
        unsafe { self.base.add(self.layout.beam_buffers_offset + at).cast::<u32>() }
    }

    /// Buffer `buffer` of light slot `light`, `CARRIED_LIGHT_BYTES` long.
    fn light_buffer_ptr(&self, light: u32, buffer: u32) -> *mut u8 {
        assert!(
            light < LIGHT_SLOTS && buffer < LIGHT_BUFFERS,
            "light slot {light}'s buffer {buffer} is outside the session"
        );
        let at = (light as usize * LIGHT_BUFFERS as usize + buffer as usize) * LIGHT_BUFFER_BYTES;
        // SAFETY: init reserved `LIGHT_BUFFERS` buffers per light slot inside the block.
        unsafe { self.base.add(self.layout.light_buffers_offset + at) }
    }

    fn payload(&self, slot: u32) -> *mut u8 {
        assert!(slot < self.slots, "slot {slot} is outside the session");
        // SAFETY: init reserved this slot's payload inside the block.
        unsafe { self.base.add(self.layout.payloads_offset + slot as usize * self.layout.payload_stride) }
    }

    #[allow(clippy::cast_ptr_alignment)] // grounds_offset and ground_stride are 64-byte aligned
    fn ground_ptr(&self, slot: u32) -> *mut ChunkGround {
        assert!(slot < self.slots, "slot {slot} is outside the session");
        // SAFETY: init reserved this slot's `ChunkGround` inside the block.
        unsafe {
            self.base.add(self.layout.grounds_offset + slot as usize * self.layout.ground_stride).cast::<ChunkGround>()
        }
    }

    fn tops(&self, column: u32) -> *mut ColumnTops {
        self.record(self.layout.tops_offset, self.columns, column)
    }

    fn heights(&self, column: u32) -> *mut Heights {
        self.record(self.layout.heights_offset, self.columns, column)
    }

    fn regular_slots(&self) -> u32 {
        self.slots - self.predicted_slots
    }

    fn overlay_record_for_slot(&self, slot: u32) -> *mut OverlayRecord {
        let base = self.regular_slots();
        assert!(
            slot >= base && slot < self.slots,
            "slot {slot} is not a shown slot (base {base}, total {})",
            self.slots
        );
        self.record(self.layout.overlays_offset, self.predicted_slots, slot - base)
    }

    fn edit_record(&self, record: u32) -> *mut EditRecord {
        self.record(self.layout.edits_offset, EDIT_RECORDS, record)
    }

    fn page_header(&self, page: u32) -> *mut PageHeader {
        self.record(self.layout.page_headers_offset, self.pages, page)
    }

    fn page_link(&self, page: u32) -> *mut u32 {
        self.record(self.layout.page_links_offset, self.pages, page)
    }

    fn page(&self, page: u32) -> *mut [Quad; PAGE_QUADS] {
        self.record(self.layout.pages_offset, self.pages, page)
    }

    /// The job a chunk slot was given.
    pub fn job(&self, slot: u32) -> Job {
        let header = self.header(slot);
        Job {
            kind: JobKind::from_raw(header.kind.load(Relaxed)),
            pos: load_pos(&header.pos),
            seed: header.seed.load(Relaxed),
            version: header.version.load(Relaxed),
            expected_hash: header.expected_hash.load(Relaxed),
            source: header.source.load(Relaxed),
            input_len: header.input_len.load(Relaxed),
            record: header.edit.load(Relaxed),
        }
    }

    /// The job a mesh slot was given.
    pub fn mesh_job(&self, mesh: u32) -> MeshJob {
        let header = self.mesh_header(mesh);
        MeshJob {
            pos: load_pos(&header.pos),
            version: header.version.load(Relaxed),
            level: header.level.load(Relaxed),
            sources: header.sources.each_ref().map(|source| source.load(Relaxed)),
            columns: header.columns.each_ref().map(|column| column.load(Relaxed)),
            ramp_cap: u8::try_from(header.ramp_cap.load(Relaxed)).expect("a cap was stored"),
        }
    }

    /// The job a column record was given.
    pub fn column_job(&self, column: u32) -> ColumnJob {
        let header = self.column_header(column);
        let [x, z] = header.column.each_ref().map(|axis| axis.load(Relaxed));
        ColumnJob { seed: header.seed.load(Relaxed), x, z, mode: ColumnMode::from_raw(header.mode.load(Relaxed)) }
    }

    /// The job a light slot was given.
    pub fn light_job(&self, light: u32) -> LightJob {
        let header = self.light_header(light);
        let [lx, ly, lz, hx, hy, hz] = header.body.each_ref().map(|axis| axis.load(Relaxed));
        let [ex, ey, ez] = header.eye.each_ref().map(|axis| axis.load(Relaxed));
        LightJob {
            body: Body { low: VoxelPos::new(lx, ly, lz), high: VoxelPos::new(hx, hy, hz) },
            eye: VoxelPos::new(ex, ey, ez),
            level: u8::try_from(header.level.load(Relaxed)).expect("a light level was stored"),
            buffer: header.buffer.load(Relaxed),
            sources: header.sources.each_ref().map(|source| source.load(Relaxed)),
            columns: header.columns.each_ref().map(|column| column.load(Relaxed)),
        }
    }

    /// The job a cone job's record was given.
    pub fn cone_job(&self, cone: u32) -> ConeJob {
        let header = self.cone_header(cone);
        let [x, y, z] = header.centre.each_ref().map(|axis| axis.load(Relaxed));
        ConeJob {
            centre: VoxelPos::new(x, y, z),
            light: header.light.load(Relaxed),
            buffer: header.buffer.load(Relaxed),
            sources: header.sources.each_ref().map(|source| source.load(Relaxed)),
            columns: header.columns.each_ref().map(|column| column.load(Relaxed)),
        }
    }

    /// The job a light slot's shade record was given.
    pub fn shade_job(&self, light: u32) -> ShadeJob {
        let header = self.shade_header(light);
        let [fx, fy, fz] = header.frame.each_ref().map(|a| a.load(Relaxed));
        let [cx, cy, cz] = header.centre.each_ref().map(|a| a.load(Relaxed));
        ShadeJob {
            beam: Beam {
                frame: ChunkPos::new(fx, fy, fz),
                eye: header.eye.each_ref().map(|a| f32::from_bits(a.load(Relaxed))),
                look: header.look.each_ref().map(|a| f32::from_bits(a.load(Relaxed))),
                cos_half_angle: f32::from_bits(header.cos_half_angle.load(Relaxed)),
                range: f32::from_bits(header.range.load(Relaxed)),
                level: u8::try_from(header.level.load(Relaxed)).expect("a light level was stored"),
            },
            centre: VoxelPos::new(cx, cy, cz),
            box_buffer: header.box_buffer.load(Relaxed),
            snapshot: header.snapshot.load(Relaxed),
            output: header.output.load(Relaxed),
        }
    }

    /// The tops a delivered Ready column job moved.
    pub fn column_changed(&self, column: u32) -> TopsChanged {
        let [lowest, highest] = self.column_header(column).changed.each_ref().map(|top| top.load(Relaxed));
        TopsChanged { lowest, highest }
    }

    /// When the API thread requested the task, by the core's clock.
    pub fn requested_ns(&self, task: Task) -> u64 {
        self.ticket(task).requested_ns.load(Relaxed)
    }

    /// The worker side, for a task a worker has taken from the queue.
    ///
    /// # Safety
    /// Only the worker holding this job may make its handle, once, and the session must outlive it.
    pub unsafe fn worker_side(&self, task: Task) -> WorkerSide<'_> {
        // Writing is progress only. No output may be read until delivery.
        self.ticket(task).state.store(SlotState::Writing as u32, Relaxed);
        WorkerSide { session: self, task }
    }
}

fn load_pos(pos: &[AtomicI32; 3]) -> ChunkPos {
    let [x, y, z] = pos.each_ref().map(|axis| axis.load(Relaxed));
    ChunkPos::new(x, y, z)
}

fn store_pos(cells: &[AtomicI32; 3], pos: ChunkPos) {
    for (cell, axis) in cells.iter().zip([pos.x, pos.y, pos.z]) {
        cell.store(axis, Relaxed);
    }
}

/// The API thread's side of a session: what only one thread may do.
pub struct ApiSide {
    // A raw pointer, so the handle can live in the core next to the block it points into; it also
    // keeps the handle on the API thread, being neither Send nor Sync.
    session: NonNull<Session>,
}

impl std::ops::Deref for ApiSide {
    type Target = Session;

    fn deref(&self) -> &Session {
        // SAFETY: `new` requires the session to outlive the handle.
        unsafe { self.session.as_ref() }
    }
}

impl ApiSide {
    /// # Safety
    /// The session must outlive the handle, and the handle must be the only one for it.
    pub unsafe fn new(session: NonNull<Session>) -> Self {
        Self { session }
    }

    /// Claims a Free record for a job `write` puts in its header; false when it is not free.
    fn request(&self, task: Task, now_ns: u64, write: impl FnOnce()) -> bool {
        let ticket = self.ticket(task);
        if ticket.handoff.load(Relaxed) != Handoff::Free as u32 {
            return false;
        }
        write();
        ticket.cancel.store(0, Relaxed);
        ticket.requested_ns.store(now_ns, Relaxed);
        ticket.handoff.store(Handoff::Requested as u32, Relaxed);
        // Only the API thread reads Queued or Free. The jobs lock hands the inputs to the worker.
        ticket.state.store(SlotState::Queued as u32, Relaxed);
        true
    }

    /// Claims a Free chunk slot for `job`; false when the slot is not free to be requested.
    pub fn request_chunk(&self, slot: u32, job: &Job, now_ns: u64) -> bool {
        assert!(
            !matches!(job.kind, JobKind::Edit | JobKind::Overlay),
            "use request_edit and request_overlay for jobs with records"
        );
        self.request(Task::Chunk(slot), now_ns, self.write_job(slot, job))
    }

    /// Claims a Free chunk slot for a `JobKind::Edit` job, writing `edits` into its record
    /// (`Job::record`); false when the slot is not free. The record is no other job's until this
    /// one is delivered.
    pub fn request_edit(&self, slot: u32, job: &Job, edits: &[OverlayVoxel], now_ns: u64) -> bool {
        assert!(job.kind == JobKind::Edit, "request_edit requires JobKind::Edit");
        assert!((1..=MAX_RUN_EDITS).contains(&edits.len()), "a run fits in an EditRecord");
        let record_ptr = self.edit_record(job.record);
        let write_job = self.write_job(slot, job);
        self.request(Task::Chunk(slot), now_ns, || {
            write_job();
            let mut record = EditRecord {
                len: u32::try_from(edits.len()).expect("a run's length fits u32"),
                voxels: [OverlayVoxel::default(); MAX_RUN_EDITS],
            };
            record.voxels[..edits.len()].copy_from_slice(edits);
            // SAFETY: the caller keeps the record for this job alone until it is delivered, and no
            // worker reads it before the request is queued.
            unsafe { record_ptr.write(record) };
        })
    }

    /// Writes `job` into the header of chunk slot `slot`, which the API thread holds.
    fn write_job<'a>(&'a self, slot: u32, job: &'a Job) -> impl FnOnce() + 'a {
        let header = self.header(slot);
        move || {
            header.kind.store(job.kind as u32, Relaxed);
            store_pos(&header.pos, job.pos);
            header.seed.store(job.seed, Relaxed);
            header.version.store(job.version, Relaxed);
            header.expected_hash.store(job.expected_hash, Relaxed);
            header.source.store(job.source, Relaxed);
            header.input_len.store(job.input_len, Relaxed);
            header.edit.store(job.record, Relaxed);
            header.hash.store(0, Relaxed);
        }
    }

    /// Claims a Free shown slot for a `JobKind::Overlay` job, writing `voxels` into the slot's
    /// dedicated overlay record (`slot - regular_slots`); false when the slot is not free.
    pub fn request_overlay(&self, slot: u32, job: &Job, voxels: &[OverlayVoxel], now_ns: u64) -> bool {
        assert!(job.kind == JobKind::Overlay, "request_overlay requires JobKind::Overlay");
        assert!(voxels.len() <= MAX_OVERLAY_VOXELS, "overlay voxels fit in OverlayRecord");
        let record_ptr = self.overlay_record_for_slot(slot);
        let header = self.header(slot);
        self.request(Task::Chunk(slot), now_ns, || {
            header.kind.store(job.kind as u32, Relaxed);
            store_pos(&header.pos, job.pos);
            header.seed.store(job.seed, Relaxed);
            header.version.store(job.version, Relaxed);
            header.expected_hash.store(job.expected_hash, Relaxed);
            header.source.store(job.source, Relaxed);
            header.input_len.store(0, Relaxed);
            header.edit.store(0, Relaxed);
            header.hash.store(0, Relaxed);
            let mut record = OverlayRecord {
                len: u32::try_from(voxels.len()).expect("overlay len fits u32"),
                voxels: [OverlayVoxel::default(); MAX_OVERLAY_VOXELS],
            };
            record.voxels[..voxels.len()].copy_from_slice(voxels);
            // SAFETY: the slot is the API thread's until the request is queued, and each shown
            // slot maps 1-to-1 to its own `OverlayRecord`, so no worker reads or aliases it.
            unsafe { record_ptr.write(record) };
        })
    }

    pub fn request_mesh(&self, mesh: u32, job: &MeshJob, now_ns: u64) -> bool {
        let header = self.mesh_header(mesh);
        self.request(Task::Mesh(mesh), now_ns, || {
            store_pos(&header.pos, job.pos);
            header.version.store(job.version, Relaxed);
            header.level.store(job.level, Relaxed);
            for (cell, source) in header.sources.iter().zip(job.sources) {
                cell.store(source, Relaxed);
            }
            for (cell, column) in header.columns.iter().zip(job.columns) {
                cell.store(column, Relaxed);
            }
            header.ramp_cap.store(u32::from(job.ramp_cap), Relaxed);
            header.first_page.store(NO_PAGE, Relaxed);
            header.quads.store(0, Relaxed);
            header.sloped.store(0, Relaxed);
            for glow in header.glows.as_flattened() {
                glow.store(0, Relaxed);
            }
            header.trim_pages.store(0, Relaxed);
        })
    }

    /// Asks for the column's tops under `heights`, which the job reads from a copy of its own.
    pub fn request_column(&self, column: u32, job: &ColumnJob, heights: &Heights, now_ns: u64) -> bool {
        let header = self.column_header(column);
        self.request(Task::Column(column), now_ns, || {
            header.seed.store(job.seed, Relaxed);
            for (cell, axis) in header.column.iter().zip([job.x, job.z]) {
                cell.store(axis, Relaxed);
            }
            header.mode.store(job.mode as u32, Relaxed);
            // SAFETY: the record is the API thread's until the request is queued, so no worker
            // reads its heights, and the region holds one `Heights` for each record.
            unsafe { self.heights(column).write(*heights) };
        })
    }

    pub fn request_light(&self, light: u32, job: &LightJob, now_ns: u64) -> bool {
        let header = self.light_header(light);
        self.request(Task::Light(light), now_ns, || {
            let Body { low, high } = job.body;
            for (cell, axis) in header.body.iter().zip([low.x, low.y, low.z, high.x, high.y, high.z]) {
                cell.store(axis, Relaxed);
            }
            for (cell, axis) in header.eye.iter().zip([job.eye.x, job.eye.y, job.eye.z]) {
                cell.store(axis, Relaxed);
            }
            header.level.store(u32::from(job.level), Relaxed);
            header.buffer.store(job.buffer, Relaxed);
            header.lit.store(0, Relaxed);
            for (cell, source) in header.sources.iter().zip(job.sources) {
                cell.store(source, Relaxed);
            }
            for (cell, column) in header.columns.iter().zip(job.columns) {
                cell.store(column, Relaxed);
            }
        })
    }

    pub fn request_cone(&self, cone: u32, job: &ConeJob, now_ns: u64) -> bool {
        let header = self.cone_header(cone);
        self.request(Task::Cone(cone), now_ns, || {
            for (cell, axis) in header.centre.iter().zip([job.centre.x, job.centre.y, job.centre.z]) {
                cell.store(axis, Relaxed);
            }
            header.light.store(job.light, Relaxed);
            header.buffer.store(job.buffer, Relaxed);
            for (cell, source) in header.sources.iter().zip(job.sources) {
                cell.store(source, Relaxed);
            }
            for (cell, column) in header.columns.iter().zip(job.columns) {
                cell.store(column, Relaxed);
            }
        })
    }

    pub fn request_shade(&self, light: u32, job: &ShadeJob, now_ns: u64) -> bool {
        let header = self.shade_header(light);
        self.request(Task::Shade(light), now_ns, || {
            store_pos(&header.frame, job.beam.frame);
            for (cell, axis) in header.centre.iter().zip([job.centre.x, job.centre.y, job.centre.z]) {
                cell.store(axis, Relaxed);
            }
            for (cell, axis) in header.eye.iter().zip(job.beam.eye) {
                cell.store(axis.to_bits(), Relaxed);
            }
            for (cell, axis) in header.look.iter().zip(job.beam.look) {
                cell.store(axis.to_bits(), Relaxed);
            }
            header.cos_half_angle.store(job.beam.cos_half_angle.to_bits(), Relaxed);
            header.range.store(job.beam.range.to_bits(), Relaxed);
            header.level.store(u32::from(job.beam.level), Relaxed);
            header.box_buffer.store(job.box_buffer, Relaxed);
            header.snapshot.store(job.snapshot, Relaxed);
            header.output.store(job.output, Relaxed);
        })
    }

    /// Undoes a request whose job the queue refused.
    pub fn unrequest(&self, task: Task) {
        let ticket = self.ticket(task);
        ticket.handoff.store(Handoff::Free as u32, Relaxed);
        ticket.state.store(SlotState::Free as u32, Relaxed);
    }

    /// Requests cancellation of all outstanding tasks at session end.
    pub fn cancel_all(&self) {
        self.cancel_all.store(1, Relaxed);
    }

    /// Requests that the worker skip a task no longer needed. Its completion still comes,
    /// possibly with a normal outcome if the worker missed the request.
    pub fn cancel(&self, task: Task) {
        self.ticket(task).cancel.store(1, Relaxed);
    }

    /// An arena over the region of the replica's tables, for the one replica of the session to
    /// lay them in.
    pub fn tables_arena(&self) -> Arena<'static> {
        // SAFETY: init reserved the region inside the block, at the block alignment; `new`
        // promised the block outlives the handle, which is the only one, and whoever holds the
        // tables holds the handle with them.
        unsafe { Arena::fill(self.base.add(self.layout.tables_offset), self.layout.tables_bytes) }
            .expect("the region is aligned as every region is")
    }

    /// Whether the task's job was requested and its completion not yet taken.
    #[cfg(debug_assertions)]
    pub(crate) fn is_requested(&self, task: Task) -> bool {
        self.ticket(task).handoff.load(Relaxed) == Handoff::Requested as u32
    }

    /// Marks the task's completion as taken from the queue: from here its result may be read.
    pub fn delivered(&self, task: Task) {
        self.ticket(task).handoff.store(Handoff::Delivered as u32, Relaxed);
    }

    /// Hands the record back to the client for new requests, once its completion was delivered.
    pub fn release(&self, task: Task) -> bool {
        let ticket = self.ticket(task);
        if ticket.handoff.load(Relaxed) != Handoff::Delivered as u32 {
            return false;
        }
        ticket.handoff.store(Handoff::Free as u32, Relaxed);
        ticket.state.store(SlotState::Free as u32, Relaxed);
        true
    }

    pub fn state(&self, task: Task) -> SlotState {
        SlotState::from_raw(self.ticket(task).state.load(Acquire))
    }

    /// The hash of the chunk a delivered slot holds.
    pub fn hash(&self, slot: u32) -> u64 {
        self.header(slot).hash.load(Relaxed)
    }

    /// The slot's chunk, for the client to read. Only a delivered Ready slot holds one, and it is
    /// untouched until the slot is released.
    pub fn chunk_bytes(&self, slot: u32) -> *const u8 {
        self.payload(slot).cast_const()
    }

    /// The slot's faceted ground, for the client to read on a faceted world; `None` while the slot
    /// holds no chunk.
    pub fn ground(&self, slot: u32) -> Option<&ChunkGround> {
        // SAFETY: init zeroed the grounds region (all fields are plain integers), and a delivered
        // Ready slot's ground is written whole before release-publishing Ready and untouched until
        // this side releases the slot.
        self.holds_chunk(slot).then(|| unsafe { &*self.ground_ptr(slot) })
    }

    /// The voxel at `index` of the slot's chunk; `None` while the slot holds none.
    pub fn chunk_voxel(&self, slot: u32, index: usize) -> Option<Voxel> {
        self.held_chunk(slot).map(|bytes| chunk::voxel(bytes, index))
    }

    /// The slot's chunk; `None` while the slot holds none.
    pub fn held_chunk(&self, slot: u32) -> Option<&[u8]> {
        // SAFETY: a delivered Ready slot's payload is a whole chunk, which no worker writes until
        // this side releases the slot.
        self.holds_chunk(slot).then(|| unsafe { std::slice::from_raw_parts(self.payload(slot), SLOT_BYTES) })
    }

    /// Whether the slot's chunk is this side's to read: built, its completion delivered, not released.
    fn holds_chunk(&self, slot: u32) -> bool {
        let task = Task::Chunk(slot);
        self.ticket(task).handoff.load(Relaxed) == Handoff::Delivered as u32 && self.state(task) == SlotState::Ready
    }

    /// A column record's tops, read on this thread.
    ///
    /// # Safety
    /// No job writes the record while the reference lives: none is out for it.
    pub unsafe fn held_tops(&self, column: u32) -> &ColumnTops {
        // SAFETY: from the caller.
        unsafe { &*self.tops(column) }
    }

    /// The actor light a delivered Ready light job found.
    pub fn actor_light(&self, light: u32) -> ActorLight {
        let lit = self.light_header(light).lit.load(Relaxed);
        ActorLight { sky: (lit >> 4 & 0x0f) as u8, block: (lit & 0x0f) as u8 }
    }

    /// Buffer `buffer` of light slot `light`: a carried light's grid and its pooled copies. One a
    /// delivered Ready job wrote is untouched until a job is requested to write it again.
    pub fn light_buffer(&self, light: u32, buffer: u32) -> *const u8 {
        self.light_buffer_ptr(light, buffer).cast_const()
    }

    /// Beam buffer `buffer` of light slot `light`: a beam's box, `BEAM_BOX_WORDS` long. One a cone
    /// job writes is the job's until its completion is delivered.
    pub fn beam_buffer(&self, light: u32, buffer: u32) -> *const u32 {
        self.beam_buffer_ptr(light, buffer).cast_const()
    }

    /// Light slot `light`'s merged buffer, which only the API thread touches: no job writes it.
    pub fn merged_buffer(&mut self, light: u32) -> &mut [u8] {
        // SAFETY: the buffer is `CARRIED_LIGHT_BYTES` long inside the block, and no worker writes
        // `MERGED_BUFFER`; the client reads it only between pumps, and `&mut self` holds the API side.
        unsafe { std::slice::from_raw_parts_mut(self.light_buffer_ptr(light, MERGED_BUFFER), CARRIED_LIGHT_BYTES) }
    }

    /// Mutable access to pose snapshot `snapshot` on the API thread.
    ///
    /// # Safety
    /// No in-flight shade job reads `snapshot` (its pin count is 0).
    pub unsafe fn shade_pose_snapshot_mut(
        &mut self,
        snapshot: u32,
    ) -> (&mut ShadePoseHeader, &mut [ShadeActorPose], &mut [[f32; 3]]) {
        let actors = self.shade_actors as usize;
        let max_bones = self.shade_max_bones as usize;
        // SAFETY: from the caller; `&mut self` excludes other API-thread references and the three
        // regions are disjoint inside the block.
        unsafe {
            (
                &mut *self.shade_pose_header_ptr(snapshot),
                std::slice::from_raw_parts_mut(self.shade_pose_actors_ptr(snapshot), actors),
                std::slice::from_raw_parts_mut(self.shade_pose_middles_ptr(snapshot), actors * max_bones),
            )
        }
    }

    /// Read-only view of pose snapshot `snapshot` on the API thread.
    pub fn shade_pose_snapshot(&self, snapshot: u32) -> ShadeSnapshot<'_> {
        let max_bones = self.shade_max_bones as usize;
        // SAFETY: only the API thread mutates pose snapshots, and `&self` prevents concurrent writes.
        unsafe {
            let header = &*self.shade_pose_header_ptr(snapshot);
            let count = (header.count as usize).min(self.shade_actors as usize);
            ShadeSnapshot {
                origin: header.origin,
                actors: std::slice::from_raw_parts(self.shade_pose_actors_ptr(snapshot), count),
                middles: std::slice::from_raw_parts(self.shade_pose_middles_ptr(snapshot), count * max_bones),
                max_bones,
            }
        }
    }

    /// Read-only view of shade output `(light, output)` (`gens`, `words`) on the API thread.
    ///
    /// # Safety
    /// No in-flight shade job writes `(light, output)`.
    pub unsafe fn shade_output(&self, light: u32, output: u32) -> (&[u32], &[u32]) {
        let actors = self.shade_actors as usize;
        let wpr = self.shade_words_per_record as usize;
        // SAFETY: from the caller; both slices lie inside the block's reserved output regions.
        unsafe {
            (
                std::slice::from_raw_parts(self.shade_output_gens_ptr(light, output), actors),
                std::slice::from_raw_parts(self.shade_output_words_ptr(light, output), actors * wpr),
            )
        }
    }

    /// Mutable access to shade output `(light, output)` (`gens`, `words`) on the API thread, used
    /// by the in-step shading path when no worker job is in flight.
    ///
    /// # Safety
    /// No in-flight shade job writes `(light, output)`.
    pub unsafe fn shade_output_mut(&mut self, light: u32, output: u32) -> (&mut [u32], &mut [u32]) {
        let actors = self.shade_actors as usize;
        let wpr = self.shade_words_per_record as usize;
        // SAFETY: from the caller; `&mut self` excludes other API-thread references and both slices
        // are disjoint inside the block.
        unsafe {
            (
                std::slice::from_raw_parts_mut(self.shade_output_gens_ptr(light, output), actors),
                std::slice::from_raw_parts_mut(self.shade_output_words_ptr(light, output), actors * wpr),
            )
        }
    }

    /// The mesh a delivered Ready mesh slot holds.
    pub fn mesh(&self, mesh: u32) -> MeshOutput {
        let header = self.mesh_header(mesh);
        MeshOutput {
            first_page: header.first_page.load(Relaxed),
            quads: header.quads.load(Relaxed),
            sloped: header.sloped.load(Relaxed) != 0,
            trim_pages: header.trim_pages.load(Relaxed),
        }
    }

    /// What a delivered Ready mesh slot's chunk says of the block light over the plants that reach into it.
    pub fn mesh_glows(&self, mesh: u32) -> ChunkGlows {
        self.mesh_header(mesh).glows.each_ref().map(|plant| plant.each_ref().map(|glow| glow.load(Relaxed)))
    }

    /// The page after `page` in its mesh's chain, or `NO_PAGE`.
    pub fn next_page(&self, page: u32) -> u32 {
        // SAFETY: the page belongs to a delivered mesh, whose links its worker wrote before then.
        unsafe { self.page_link(page).read() }
    }

    /// The pages of a delivered mesh's chain from `first_page`, in order.
    pub fn page_chain(&self, first_page: u32) -> impl Iterator<Item = u32> + '_ {
        std::iter::successors(Some(first_page).filter(|&page| page != NO_PAGE), |&page| {
            Some(self.next_page(page)).filter(|&next| next != NO_PAGE)
        })
    }

    /// Gives the pages of a mesh no longer drawn back to the workers.
    pub fn free_pages(&self, first_page: u32) {
        let mut free = self.free_pages.lock().expect("a panic aborts, so the lock is never poisoned");
        let mut page = first_page;
        while page != NO_PAGE {
            let next = self.next_page(page);
            // SAFETY: under the stack's lock; the stack holds at most every page, so `free` is in it.
            unsafe { self.free_stack().add(*free as usize).write(page) };
            *free += 1;
            page = next;
        }
    }

    /// The page headers and the pages' quads, each region whole, for the client to mirror.
    pub fn page_regions(&self) -> (*const PageHeader, *const Quad) {
        (self.page_header(0).cast_const(), self.page(0).cast::<Quad>().cast_const())
    }
}

impl Session {
    #[allow(clippy::cast_ptr_alignment)] // the region is 64-byte aligned
    fn free_stack(&self) -> *mut u32 {
        // SAFETY: init reserved a word per page here.
        unsafe { self.base.add(self.layout.free_pages_offset).cast::<u32>() }
    }
}

/// One worker's side of a session: reads the task it was given, writes its output, and finishes it.
pub struct WorkerSide<'s> {
    session: &'s Session,
    task: Task,
}

impl WorkerSide<'_> {
    /// Whether the task need not be done: the session is ending, or what it was for was let go.
    pub fn is_cancelled(&self) -> bool {
        // Neither flag publishes data. A racing job may still run and must still finish.
        self.session.cancel_all.load(Relaxed) != 0 || self.session.ticket(self.task).cancel.load(Relaxed) != 0
    }

    /// The slot's payload, for the worker that owns the slot to write.
    ///
    /// # Safety
    /// The slot is Writing and owned by the calling worker, and nothing else reads or writes it.
    #[allow(clippy::mut_from_ref)]
    pub unsafe fn payload_mut(&self, slot: u32) -> &mut [u8] {
        // SAFETY: from the caller; the payload is `SLOT_BYTES` long inside the block.
        unsafe { std::slice::from_raw_parts_mut(self.session.payload(slot), SLOT_BYTES) }
    }

    /// Another slot's payload, for a job that builds on it.
    ///
    /// # Safety
    /// The slot is delivered and Ready, and the API thread leaves it alone until the job finishes.
    pub unsafe fn payload(&self, slot: u32) -> &[u8] {
        // SAFETY: from the caller; the payload is `SLOT_BYTES` long inside the block.
        unsafe { std::slice::from_raw_parts(self.session.payload(slot), SLOT_BYTES) }
    }

    /// Writes the slot's faceted ground, for the worker that owns the slot.
    ///
    /// # Safety
    /// The slot is Writing and owned by the calling worker, and nothing else reads or writes it.
    pub unsafe fn write_ground(&self, slot: u32, ground: ChunkGround) {
        // SAFETY: from the caller; `ChunkGround` has no Drop impl so overwriting is sound.
        unsafe { self.session.ground_ptr(slot).write(ground) };
    }

    /// Another slot's faceted ground, for a job that builds on it or meshes beside it.
    ///
    /// # Safety
    /// The slot is delivered and Ready, and the API thread leaves it alone until the job finishes.
    pub unsafe fn ground(&self, slot: u32) -> &ChunkGround {
        // SAFETY: from the caller.
        unsafe { &*self.session.ground_ptr(slot) }
    }

    /// The column record's tops, for the worker that owns it to write.
    ///
    /// # Safety
    /// The record is Writing and owned by the calling worker, and nothing else reads or writes it.
    #[allow(clippy::mut_from_ref)]
    pub unsafe fn tops_mut(&self, column: u32) -> &mut ColumnTops {
        // SAFETY: from the caller.
        unsafe { &mut *self.session.tops(column) }
    }

    /// The heights a column job was requested with; the range of tops it moved is `set_changed`'s.
    ///
    /// # Safety
    /// The record is Writing and owned by the calling worker.
    pub unsafe fn column_input(&self, column: u32) -> &Heights {
        // SAFETY: from the caller; the request wrote the heights, and nothing writes them again
        // before the job is delivered.
        unsafe { &*self.session.heights(column) }
    }

    /// The voxel list an overlay job was requested with for shown `slot`.
    ///
    /// # Safety
    /// `slot` is a shown slot that is Writing and owned by the calling worker.
    pub unsafe fn overlay_input(&self, slot: u32) -> &OverlayRecord {
        // SAFETY: from the caller; the request wrote the slot's dedicated record before queueing,
        // and nothing writes it again before the job is delivered.
        unsafe { &*self.session.overlay_record_for_slot(slot) }
    }

    /// The edits an edit job was requested with in record `record` (`Job::record`).
    ///
    /// # Safety
    /// The calling worker owns the slot of the job that names `record`.
    pub unsafe fn edit_input(&self, record: u32) -> &EditRecord {
        // SAFETY: from the caller; the request wrote the job's record before queueing, and nothing
        // writes it again before the job is delivered.
        unsafe { &*self.session.edit_record(record) }
    }

    /// The buffer a light job writes its carried light to.
    ///
    /// # Safety
    /// The light slot is Writing and owned by the calling worker, and the API thread reads the
    /// buffer only once the job is delivered.
    #[allow(clippy::mut_from_ref)]
    pub unsafe fn light_buffer_mut(&self, light: u32, buffer: u32) -> &mut [u8] {
        // SAFETY: from the caller; the buffer is `CARRIED_LIGHT_BYTES` long inside the block.
        unsafe { std::slice::from_raw_parts_mut(self.session.light_buffer_ptr(light, buffer), CARRIED_LIGHT_BYTES) }
    }

    /// The beam buffer a cone job writes its box to.
    ///
    /// # Safety
    /// The cone job's record is Writing and owned by the calling worker, the buffer is the one its
    /// job names, and the API thread reads it only once the job is delivered.
    #[allow(clippy::mut_from_ref)]
    pub unsafe fn beam_buffer_mut(&self, light: u32, buffer: u32) -> &mut [u32] {
        // SAFETY: from the caller; the buffer is `BEAM_BOX_WORDS` long inside the block.
        unsafe { std::slice::from_raw_parts_mut(self.session.beam_buffer_ptr(light, buffer), BEAM_BOX_WORDS) }
    }

    /// A published beam box buffer pinned for a shade job to read.
    ///
    /// # Safety
    /// The API thread pinned `(light, buffer)` for this shade job's life, so no cone job writes it.
    pub unsafe fn beam_buffer(&self, light: u32, buffer: u32) -> &[u32] {
        // SAFETY: from the caller; the buffer is `BEAM_BOX_WORDS` long inside the block.
        unsafe { std::slice::from_raw_parts(self.session.beam_buffer_ptr(light, buffer), BEAM_BOX_WORDS) }
    }

    /// A pose snapshot pinned for a shade job to read.
    ///
    /// # Safety
    /// The API thread pinned `snapshot` for this shade job's life, so it will not overwrite it.
    pub unsafe fn shade_pose_snapshot(&self, snapshot: u32) -> ShadeSnapshot<'_> {
        let max_bones = self.session.shade_max_bones as usize;
        // SAFETY: from the caller; the API thread wrote `snapshot` before queueing this job.
        unsafe {
            let header = &*self.session.shade_pose_header_ptr(snapshot);
            let count = (header.count as usize).min(self.session.shade_actors as usize);
            ShadeSnapshot {
                origin: header.origin,
                actors: std::slice::from_raw_parts(self.session.shade_pose_actors_ptr(snapshot), count),
                middles: std::slice::from_raw_parts(self.session.shade_pose_middles_ptr(snapshot), count * max_bones),
                max_bones,
            }
        }
    }

    /// The shade output buffers (`gens`, `words`) a shade job writes to.
    ///
    /// # Safety
    /// The shade job's record is Writing and owned by the calling worker, and `(light, output)` is
    /// the un-published output buffer named by its job.
    #[allow(clippy::mut_from_ref)]
    pub unsafe fn shade_output_mut(&self, light: u32, output: u32) -> (&mut [u32], &mut [u32]) {
        let actors = self.session.shade_actors as usize;
        let wpr = self.session.shade_words_per_record as usize;
        // SAFETY: from the caller; both regions are disjoint inside the block.
        unsafe {
            (
                std::slice::from_raw_parts_mut(self.session.shade_output_gens_ptr(light, output), actors),
                std::slice::from_raw_parts_mut(self.session.shade_output_words_ptr(light, output), actors * wpr),
            )
        }
    }

    /// Says what light the light job found its actor's body stands in.
    pub fn set_actor_light(&self, light: u32, lit: ActorLight) {
        self.session.light_header(light).lit.store(u32::from(lit.sky) << 4 | u32::from(lit.block), Relaxed);
    }

    /// Says which tops the column job moved.
    pub fn set_changed(&self, column: u32, changed: TopsChanged) {
        let header = self.session.column_header(column);
        header.changed[0].store(changed.lowest, Relaxed);
        header.changed[1].store(changed.highest, Relaxed);
    }

    /// Another column record's tops, for a job that reads them.
    ///
    /// # Safety
    /// The record is delivered and Ready, and the API thread leaves it alone until the job finishes.
    pub unsafe fn tops(&self, column: u32) -> &ColumnTops {
        // SAFETY: from the caller.
        unsafe { &*self.session.tops(column) }
    }

    /// The ground as the mesh job `job` holds it.
    ///
    /// # Safety
    /// `job` is this side's own, whose source slots the API thread leaves alone until it finishes.
    pub unsafe fn mesh_ground(&self, job: &MeshJob) -> JobGround<'_> {
        // SAFETY: from the caller.
        let held = |source| (source != NO_SLOT).then(|| unsafe { self.payload(source) });
        JobGround::new(job.pos, job.sources.map(held))
    }

    /// Writes `quads` of the chunk at `pos`, and its `trim`, into free pages (`paged`) and makes them mesh slot
    /// `mesh`'s output; false, with nothing taken, when there are not enough. `pages` is scratch with room for
    /// `MAX_PAGES_PER_MESH`: a plain slice, filled here, as the writes below trust its page numbers.
    pub fn store_mesh(&self, mesh: u32, pos: ChunkPos, quads: &[Quad], trim: &[Quad], pages: &mut [u32]) -> bool {
        let held = || {
            let faces = paged(quads).map(|page| (PageKind::of(page), page));
            faces.chain(trim.chunks(PAGE_QUADS).map(|page| (PageKind::Trim, page)))
        };
        let needed = held().count();
        let pages = &mut pages[..needed];
        {
            let mut free = self.session.free_pages.lock().expect("a panic aborts, so the lock is never poisoned");
            let Some(left) = (*free as usize).checked_sub(needed) else { return false };
            // SAFETY: under the stack's lock; the stack's first `free` entries are pages.
            for (page, at) in pages.iter_mut().zip((left..*free as usize).rev()) {
                // SAFETY: as above.
                *page = unsafe { self.session.free_stack().add(at).read() };
            }
            *free = u32::try_from(left).expect("below the page count");
        }
        for (at, (&page, (kind, chunk))) in pages.iter().zip(held()).enumerate() {
            // SAFETY: the pages were just taken from the free stack, so they are this worker's
            // alone until its mesh is delivered and later retired.
            unsafe {
                self.session.page_header(page).write(page_header(pos, kind, chunk));
                self.session.page(page).cast::<Quad>().copy_from_nonoverlapping(chunk.as_ptr(), chunk.len());
                self.session.page_link(page).write(pages.get(at + 1).copied().unwrap_or(NO_PAGE));
            }
        }
        let header = self.session.mesh_header(mesh);
        header.first_page.store(pages.first().copied().unwrap_or(NO_PAGE), Relaxed);
        header.quads.store(u32::try_from(quads.len() + trim.len()).expect("a chunk's quads"), Relaxed);
        header.sloped.store(u32::from(quads.iter().any(|quad| quad.is_sloped())), Relaxed);
        let trim_pages = trim.len().div_ceil(PAGE_QUADS);
        header.trim_pages.store(u32::try_from(trim_pages).expect("a chunk's pages"), Relaxed);
        true
    }

    /// Stores the glows of the chunk whose mesh the job makes.
    pub fn store_glows(&self, mesh: u32, glows: &ChunkGlows) {
        for (cell, glow) in self.session.mesh_header(mesh).glows.as_flattened().iter().zip(glows.as_flattened()) {
            cell.store(*glow, Relaxed);
        }
    }

    /// Publishes the task's final state. Nothing of the session may be touched afterwards: the
    /// client may get the block back once the job is accounted.
    ///
    /// ```compile_fail,E0382
    /// use mork_core::session::{Outcome, WorkerSide};
    /// fn twice(job: WorkerSide<'_>) {
    ///     job.finish(Outcome::Cancelled);
    ///     job.finish(Outcome::Cancelled);
    /// }
    /// ```
    pub fn finish(self, outcome: Outcome) {
        let task = self.task;
        let state = match outcome {
            Outcome::Ready { hash } | Outcome::Mismatch { hash } => {
                let Task::Chunk(slot) = task else { unreachable!("only a chunk has a hash") };
                self.session.header(slot).hash.store(hash, Relaxed);
                if matches!(outcome, Outcome::Ready { .. }) { SlotState::Ready } else { SlotState::Mismatch }
            }
            Outcome::Built => SlotState::Ready,
            Outcome::Failed => SlotState::Failed,
            Outcome::Cancelled => SlotState::Cancelled,
        };
        // ApiSide::state acquires the terminal state before reading the job's output.
        self.session.ticket(task).state.store(state as u32, Release);
    }
}

/// What the core's other tests use of a session.
#[cfg(test)]
pub(crate) mod tests_support {
    use super::*;
    use std::alloc::{Layout, alloc_zeroed};

    /// A session of `spec` in a block of its own, and the block's layout to free it with.
    pub fn session_of(spec: &MorkSessionSpec) -> (ApiSide, *mut u8, Layout) {
        session_of_with_shade(spec, ShadeSizing::NONE)
    }

    /// A session of `spec` and `shade` in a block of its own, and the block's layout to free it with.
    pub fn session_of_with_shade(spec: &MorkSessionSpec, shade: ShadeSizing) -> (ApiSide, *mut u8, Layout) {
        let world = crate::content::tests_support::test_shared();
        let table = world.table();
        let size = footprint_with_shade(spec, shade).expect("accepted");
        let memory = Layout::from_size_align(size, BLOCK_ALIGNMENT).expect("a layout");
        // SAFETY: a non-zero size.
        let block = unsafe { alloc_zeroed(memory) };
        // SAFETY: the block is `size` bytes, aligned, and freed only by the test that made it.
        let session = unsafe { Session::init_with_shade(block, size, spec, shade, &table, &world.worldgen()) };
        // SAFETY: the one handle, and the block outlives it.
        (unsafe { ApiSide::new(session.expect("fits")) }, block, memory)
    }

    /// Stores `quads` as a worker does, as the one mesh of a session of `MAX_PAGES_PER_MESH` pages;
    /// whether they fit.
    pub fn store_alone(quads: &[Quad]) -> bool {
        let spec = MorkSessionSpec {
            squares: 0,
            square_buildings: 0,
            square_doors: 0,
            resident_chunks: 1,
            spare_slots: 1,
            actors: 0,
            remote_actors: 0,
            columns: 1,
            mesh_pages: u32::try_from(MAX_PAGES_PER_MESH).expect("a session's pages"),
            predicted_builds: 0,
            predicted_slots: 0,
        };
        let (api, block, memory) = session_of(&spec);
        // SAFETY: the caller plays the worker, holding the one mesh slot it writes.
        let worker = unsafe { api.worker_side(Task::Mesh(0)) };
        let stored = worker.store_mesh(0, ChunkPos::new(0, 0, 0), quads, &[], &mut [0; MAX_PAGES_PER_MESH]);
        worker.finish(Outcome::Built);
        // SAFETY: allocated by `session_of` with this layout, and nothing reads the session after.
        unsafe { std::alloc::dealloc(block, memory) };
        stored
    }
}

#[cfg(test)]
mod tests {
    use super::tests_support::session_of;
    use super::*;
    use crate::world::coords::EDGE;
    use crate::world::mesh::{Corner, LADDER_BIT};
    use crate::world::slope::{Diagonal, RISE_ONE, Slope};
    use std::alloc::{Layout as AllocLayout, dealloc};

    const SPEC: MorkSessionSpec = MorkSessionSpec {
        squares: 0,
        square_buildings: 0,
        square_doors: 0,
        resident_chunks: 4,
        spare_slots: 1,
        actors: 0,
        remote_actors: 0,
        columns: 4,
        mesh_pages: 8,
        predicted_builds: 0,
        predicted_slots: 0,
    };

    /// A session of `SPEC` in a block of its own, and the block's layout to free it with.
    fn session() -> (ApiSide, *mut u8, AllocLayout) {
        session_of(&SPEC)
    }

    #[test]
    fn the_footprint_follows_the_slot_count() {
        let lights = layout_with_shade(&SPEC, ShadeSizing::NONE).expect("accepted");
        let slots = (SPEC.resident_chunks + SPEC.spare_slots + CONE_SLOT_RESERVE) as usize;
        assert_eq!(
            lights.columns_offset - lights.payloads_offset,
            slots * 8192,
            "every slot, the cone jobs' reserve with them, holds two bytes a voxel"
        );
        assert_eq!(
            (lights.light_buffers_offset - lights.lights_offset, lights.cones_offset - lights.light_buffers_offset),
            (LIGHT_SLOTS as usize * 7 * BLOCK_ALIGNMENT, LIGHT_SLOTS as usize * 3 * LIGHT_BUFFER_BYTES),
            "the block holds every light slot, its header and its three buffers"
        );
        assert_eq!(
            (lights.beam_buffers_offset - lights.cones_offset, lights.overlays_offset - lights.beam_buffers_offset),
            (MAX_CONE_JOBS_OUT as usize * 26 * BLOCK_ALIGNMENT, LIGHT_SLOTS as usize * 2 * BEAM_BUFFER_BYTES),
            "and every cone job's record, and two beam boxes a light slot"
        );
        assert_eq!(
            lights.tables_offset - lights.edits_offset,
            EDIT_RECORDS as usize * 3 * BLOCK_ALIGNMENT,
            "and every edit job's record, however many slots there are"
        );
        assert_eq!(
            BEAM_BUFFER_BYTES, 119_936,
            "a box of 84 a side: a bit a voxel, a bit a block of 4, its slants, and what lies clear ahead"
        );
        for refused in [
            MorkSessionSpec { resident_chunks: 0, spare_slots: 0, ..SPEC },
            MorkSessionSpec { spare_slots: 0, ..SPEC },
            MorkSessionSpec { resident_chunks: 0, ..SPEC },
            MorkSessionSpec { resident_chunks: u32::MAX, ..SPEC },
            MorkSessionSpec { columns: 0, ..SPEC },
            MorkSessionSpec { mesh_pages: 0, ..SPEC },
            MorkSessionSpec { mesh_pages: MAX_MESH_PAGES + 1, ..SPEC },
            MorkSessionSpec { mesh_pages: u32::MAX, ..SPEC },
            MorkSessionSpec { predicted_builds: MAX_PREDICTED_BUILDS + 1, ..SPEC },
        ] {
            assert_eq!(footprint(&refused), None, "{refused:?}");
        }
        for accepted in [0, MAX_PREDICTED_BUILDS] {
            let spec = MorkSessionSpec { predicted_builds: accepted, ..SPEC };
            assert_eq!(footprint(&spec), footprint(&SPEC), "no part of the block: {spec:?}");
        }
    }

    #[test]
    fn the_shade_footprint_scales_with_declared_actors_and_bones() {
        let base = footprint(&SPEC).expect("accepted");
        assert_eq!(footprint_with_shade(&SPEC, ShadeSizing::NONE), Some(base));
        assert_eq!(footprint_with_shade(&SPEC, ShadeSizing { actors: 0, max_bones: 50 }), Some(base));
        assert_eq!(footprint_with_shade(&SPEC, ShadeSizing { actors: 64, max_bones: 0 }), Some(base));
        let small = footprint_with_shade(&SPEC, ShadeSizing { actors: 64, max_bones: 5 }).expect("fits");
        let medium = footprint_with_shade(&SPEC, ShadeSizing { actors: 64, max_bones: 50 }).expect("fits");
        let large = footprint_with_shade(&SPEC, ShadeSizing { actors: 256, max_bones: 50 }).expect("fits");
        assert!(base < small && small < medium && medium < large, "{base} < {small} < {medium} < {large}");
        let (api, block, memory) =
            tests_support::session_of_with_shade(&SPEC, ShadeSizing { actors: 8, max_bones: 18 });
        assert!(api.has_shade());
        assert_eq!((api.shade_actors(), api.shade_max_bones(), api.shade_words_per_record()), (8, 18, 1));
        let job = ShadeJob {
            beam: Beam {
                frame: ChunkPos::new(1, -2, 3),
                eye: [4.5, 5.5, 6.5],
                look: [0.0, 0.0, 1.0],
                cos_half_angle: 0.75,
                range: 40.0,
                level: 15,
            },
            centre: VoxelPos::new(20, -27, 54),
            box_buffer: 1,
            snapshot: 1,
            output: 1,
        };
        assert!(api.request_shade(3, &job, 99));
        assert!(!api.request_shade(3, &job, 99), "busy shade record is refused");
        assert_eq!(
            (api.shade_job(3), api.state(Task::Shade(3)), api.requested_ns(Task::Shade(3))),
            (job, SlotState::Queued, 99)
        );
        // SAFETY: allocated by `session_of_with_shade` with this layout.
        unsafe { dealloc(block, memory) };
    }

    #[test]
    fn a_task_survives_its_trip_through_a_word() {
        for task in [
            Task::Chunk(0),
            Task::Mesh(MAX_SLOTS - 1),
            Task::Column(7),
            Task::Light(LIGHT_SLOTS - 1),
            Task::Cone(MAX_CONE_JOBS_OUT - 1),
            Task::Shade(LIGHT_SLOTS - 1),
        ] {
            assert_eq!(Task::decode(task.encode()), task);
        }
    }

    #[test]
    fn a_job_survives_its_trip_through_the_header() {
        let (api, block, memory) = session();
        let job = Job {
            kind: JobKind::Edit,
            pos: ChunkPos::new(-1, 2, -3),
            seed: 7,
            version: 5,
            expected_hash: 9,
            source: 1,
            input_len: 0,
            record: EDIT_RECORDS - 1,
        };
        let edits = [OverlayVoxel { index: 4095, voxel: Voxel::bare(8).expect("it fits") }];
        assert!(api.request_edit(0, &job, &edits, 11));
        assert!(!api.request_edit(0, &job, &edits, 11), "a requested slot cannot be requested again");
        assert_eq!(
            (api.job(0), api.state(Task::Chunk(0)), api.requested_ns(Task::Chunk(0))),
            (job, SlotState::Queued, 11)
        );
        assert!(!api.release(Task::Chunk(0)), "only a delivered slot can be released");
        // SAFETY: the test plays the worker owning slot 0.
        let worker = unsafe { api.worker_side(Task::Chunk(0)) };
        // SAFETY: as above.
        let record = unsafe { worker.edit_input(job.record) };
        assert_eq!((record.len, record.voxels[0]), (1, edits[0]));
        let mesh = MeshJob {
            pos: ChunkPos::new(1, -2, 3),
            version: 4,
            level: 2,
            sources: [NO_SLOT; NEIGHBOURS],
            columns: [3; NEIGHBOUR_COLUMNS],
            ramp_cap: 9,
        };
        assert!(api.request_mesh(4, &mesh, 12));
        assert_eq!(api.mesh_job(4), mesh);
        let column = ColumnJob { seed: 5, x: -6, z: 7, mode: ColumnMode::Edit };
        assert!(api.request_column(3, &column, &[7; AREA], 13));
        assert_eq!(api.column_job(3), column);
        // SAFETY: the test plays the worker that owns the record it requested.
        let worker = unsafe { api.worker_side(Task::Column(3)) };
        // SAFETY: as above.
        assert_eq!(unsafe { worker.column_input(3) }, &[7; AREA]);
        worker.finish(Outcome::Built);
        let light = LightJob {
            body: Body { low: VoxelPos::new(-3, 4, -5), high: VoxelPos::new(-2, 7, -4) },
            eye: VoxelPos::new(-2, 7, -4),
            level: 8,
            buffer: 1,
            sources: std::array::from_fn(|n| if n % 3 == 0 { NO_SLOT } else { u32::try_from(n).expect("few") }),
            columns: std::array::from_fn(|c| u32::try_from(c).expect("few")),
        };
        assert!(api.request_light(LIGHT_SLOTS - 1, &light, 14));
        assert_eq!(api.light_job(LIGHT_SLOTS - 1), light);
        // SAFETY: the test alone owns the requested light job.
        let worker = unsafe { api.worker_side(Task::Light(LIGHT_SLOTS - 1)) };
        worker.set_actor_light(LIGHT_SLOTS - 1, ActorLight { sky: 12, block: 7 });
        assert_eq!(api.actor_light(LIGHT_SLOTS - 1), ActorLight { sky: 12, block: 7 });
        // SAFETY: as above; the job is the test's own.
        unsafe { worker.light_buffer_mut(LIGHT_SLOTS - 1, 1) }.fill(9);
        // SAFETY: the buffer was written above, whole.
        assert_eq!(unsafe { api.light_buffer(LIGHT_SLOTS - 1, 1).add(CARRIED_LIGHT_BYTES - 1).read() }, 9);
        worker.finish(Outcome::Built);
        let cone = ConeJob {
            centre: VoxelPos::new(-40, 3, 77),
            light: LIGHT_SLOTS - 1,
            buffer: 1,
            sources: std::array::from_fn(|n| if n % 5 == 0 { NO_SLOT } else { u32::try_from(n).expect("few") }),
            columns: std::array::from_fn(|c| u32::try_from(c * 2).expect("few")),
        };
        assert!(api.request_cone(MAX_CONE_JOBS_OUT - 1, &cone, 15));
        assert_eq!(api.cone_job(MAX_CONE_JOBS_OUT - 1), cone);
        // SAFETY: the test alone owns the requested cone job and its buffer.
        let worker = unsafe { api.worker_side(Task::Cone(MAX_CONE_JOBS_OUT - 1)) };
        // SAFETY: as above.
        unsafe { worker.beam_buffer_mut(LIGHT_SLOTS - 1, 1) }.fill(0x0102_0304);
        worker.finish(Outcome::Built);
        // SAFETY: the buffer was written above, whole.
        assert_eq!(unsafe { api.beam_buffer(LIGHT_SLOTS - 1, 1).add(BEAM_BOX_WORDS - 1).read() }, 0x0102_0304);
        // SAFETY: allocated by `session` with this layout.
        unsafe { dealloc(block, memory) };
    }

    #[test]
    fn a_page_header_holds_the_count_and_each_runs_facings() {
        let facing = |face: u32| Quad([0, face << 28, 0, 0]);
        // Two runs of -x faces, then one that turns to +y, and a last run of one +z face.
        let quads: Vec<_> = (0..2 * RUN_QUADS)
            .map(|_| facing(0))
            .chain((0..RUN_QUADS).map(|at| facing(if at < 3 { 0 } else { 3 })))
            .chain([facing(5)])
            .collect();
        let [x, y, z, word] = page_header(ChunkPos::new(-1, 2, -3), PageKind::of(&quads), &quads);
        let word = word.cast_unsigned();
        let runs: Vec<_> = (0..PAGE_RUNS).map(|run| word >> (PAGE_COUNT_BITS as usize + run * FACES) & 0x3f).collect();
        assert_eq!((x, y, z, page_count(&[x, y, z, word.cast_signed()])), (-1, 2, -3, quads.len()));
        assert_eq!(runs, [0b1, 0b1, 0b1001, 0b10_0000]);
        assert_eq!(word & PAGE_LADDERS, 0, "a page of no ladder");
        // A page of ladders' faces says so, above its count and its runs' facings, which stay as they were.
        let ladders: Vec<_> = quads.iter().map(|quad| Quad([0, quad.0[1] | LADDER_BIT, 0, 0])).collect();
        let [.., ladders_word] = page_header(ChunkPos::new(-1, 2, -3), PageKind::of(&ladders), &ladders);
        assert_eq!(ladders_word.cast_unsigned(), word | PAGE_LADDERS);
    }

    /// A sloped top can be seen from under its chunk's floor, from the side it falls toward, so its
    /// run says each way a triangle of it tilts: the culler draws the run whenever the eye is in front
    /// of a triangle.
    #[test]
    #[allow(clippy::cast_precision_loss, clippy::many_single_char_names)] // a chunk's voxels; corners
    fn a_run_says_every_way_its_slopes_tilt() {
        let mut state = 0x2545_f491_u32;
        let mut roll = move |below: u32| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state % below
        };
        let edge = EDGE as f32;
        let [mut seen, mut under_the_floor] = [0, 0];
        for _ in 0..2000 {
            let rises: [u8; 4] = std::array::from_fn(|_| [0, 0, 1, 32, 64][roll(5) as usize]);
            let diagonal = if roll(2) == 0 { Diagonal::Main } else { Diagonal::Anti };
            let voxel: [usize; 3] = std::array::from_fn(|_| roll(16) as usize);
            let quad = Quad::top(voxel, 1, Slope { rises, diagonal }, [Corner { light: 0, ao: 3 }; 4]);
            let word = page_header(ChunkPos::new(0, 0, 0), PageKind::of(&[quad]), &[quad])[3].cast_unsigned();
            let listed = word >> PAGE_COUNT_BITS & 0x3f;
            // The model's triangles, in the chunk's voxels.
            let corner = |u: usize, v: usize| {
                let rise = f32::from(rises[2 * u + v]) / RISE_ONE as f32;
                [(voxel[0] + u) as f32, voxel[1] as f32 + rise, (voxel[2] + v) as f32]
            };
            let triangles = match diagonal {
                Diagonal::Main => [[(0, 0), (0, 1), (1, 1)], [(0, 0), (1, 0), (1, 1)]],
                Diagonal::Anti => [[(0, 0), (0, 1), (1, 0)], [(1, 0), (0, 1), (1, 1)]],
            };
            for triangle in triangles {
                let [a, b, c] = triangle.map(|(u, v)| corner(u, v));
                let [p, q]: [[f32; 3]; 2] = [b, c].map(|at| std::array::from_fn(|k| at[k] - a[k]));
                let cross = [p[1] * q[2] - p[2] * q[1], p[2] * q[0] - p[0] * q[2], p[0] * q[1] - p[1] * q[0]];
                let normal = cross.map(|n| n * cross[1].signum());
                for _ in 0..20 {
                    let eye: [f32; 3] = std::array::from_fn(|_| roll(96) as f32 - 40.0 + 0.5);
                    if (0..3).map(|k| normal[k] * (eye[k] - a[k])).sum::<f32>() <= 0.01 {
                        continue;
                    }
                    // `facing_eye` (client/src/terrain_cull.c) over the chunk's box.
                    let may_point = (0..3).fold(0, |facing, k| {
                        facing | u32::from(eye[k] <= edge) << (2 * k) | u32::from(eye[k] >= 0.0) << (2 * k + 1)
                    });
                    assert!(listed & may_point != 0, "{rises:?} {diagonal:?} at {voxel:?} from {eye:?}: {listed:#b}");
                    seen += 1;
                    under_the_floor += u32::from(eye[1] < 0.0);
                }
            }
        }
        assert!(seen > 10_000 && under_the_floor > 100, "{seen} {under_the_floor}");
    }

    /// Every faceted-ground triangle (slopes, cliffs, overhangs, downward tunnel roofs) sets every
    /// normal-sign bit in its page header's run facings so `facing_eye` never culls a visible facet.
    #[test]
    #[allow(clippy::cast_precision_loss, clippy::many_single_char_names)]
    fn a_run_says_every_way_its_facets_tilt() {
        let mut state = 0x71e3_9b4d_u32;
        let mut roll = move |below: u32| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state % below
        };
        let edge = EDGE as f32;
        let [mut seen, mut downward] = [0, 0];
        for _ in 0..2000 {
            let cell = [roll(4) as usize, roll(4) as usize, roll(4) as usize];
            let verts: [[u16; 3]; 3] =
                std::array::from_fn(|_| std::array::from_fn(|_| u16::try_from(roll(9) * 32).expect("<= 256")));
            let pts: [[f32; 3]; 3] =
                verts.map(|v| std::array::from_fn(|k| (cell[k] * 4) as f32 + f32::from(v[k]) / 64.0));
            let e1: [f32; 3] = std::array::from_fn(|k| pts[1][k] - pts[0][k]);
            let e2: [f32; 3] = std::array::from_fn(|k| pts[2][k] - pts[0][k]);
            let normal = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
            if normal.iter().map(|c| c * c).sum::<f32>() < 1e-3 {
                continue;
            }
            let dom_axis = (0..3).max_by(|&a, &b| normal[a].abs().total_cmp(&normal[b].abs())).unwrap_or(1);
            let face = 2 * dom_axis + usize::from(normal[dom_axis] > 0.0);
            let quad = Quad::facet(cell, verts, 1, face, [0xf0; 3], false);
            let word = page_header(ChunkPos::new(0, 0, 0), PageKind::of(&[quad]), &[quad])[3].cast_unsigned();
            let listed = word >> PAGE_COUNT_BITS & 0x3f;
            let expected_signs = (0..3).fold(0u32, |mask, k| {
                mask | u32::from(normal[k] < -1e-6) << (2 * k) | u32::from(normal[k] > 1e-6) << (2 * k + 1)
            });
            assert_eq!(listed, expected_signs, "exact normal sign bits for {verts:?} n {normal:?}");
            for _ in 0..20 {
                let eye: [f32; 3] = std::array::from_fn(|_| roll(96) as f32 - 40.0 + 0.5);
                if (0..3).map(|k| normal[k] * (eye[k] - pts[0][k])).sum::<f32>() <= 0.01 {
                    continue;
                }
                let may_point = (0..3).fold(0, |facing, k| {
                    facing | u32::from(eye[k] <= edge) << (2 * k) | u32::from(eye[k] >= 0.0) << (2 * k + 1)
                });
                assert!(
                    listed & may_point != 0,
                    "cell {cell:?} verts {verts:?} n {normal:?} from {eye:?}: {listed:#b}"
                );
                seen += 1;
                downward += u32::from(normal[1] < -0.01);
            }
        }
        assert!(seen > 10_000 && downward > 2000, "{seen} {downward}");
    }

    /// The culler's test (`client/src/terrain_cull_test.c`) is told no quad, only a header: the floor
    /// slope it draws is the one the mesher makes, and the facings it gives the culler are the ones
    /// `page_header` gives that slope's run.
    #[test]
    fn the_culler_s_floor_slope_has_the_header_its_page_would() {
        let culler_test = include_str!("../../client/src/terrain_cull_test.c");
        let (voxel, rises) = ([15, 0, 15], [0, 16, 48, 64]);
        let slope = Slope { rises, diagonal: Diagonal::Main };
        let quad = Quad::top(voxel, 1, slope, [Corner { light: 0, ao: 3 }; 4]);
        let word = page_header(ChunkPos::new(0, 0, 0), PageKind::of(&[quad]), &[quad])[3].cast_unsigned();
        let facings = word >> PAGE_COUNT_BITS & 0x3f;
        assert_eq!(word, facings << PAGE_COUNT_BITS, "the word the culler's test builds");
        let listed = |values: &[usize]| values.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ");
        for line in [
            format!("static const int32_t floor_slope_voxel[3] = {{ {} }};\n", listed(&voxel)),
            format!("static const int32_t floor_slope_rises[4] = {{ {} }};\n", listed(&rises.map(usize::from))),
            format!("constexpr int32_t FLOOR_SLOPE_RISE_ONE = {RISE_ONE};\n"),
            format!("constexpr uint32_t FLOOR_SLOPE_FACINGS = {facings:#x};\n"),
        ] {
            assert!(culler_test.contains(&line), "client/src/terrain_cull_test.c no longer says `{line}`");
        }
    }

    /// The count reads back from one quad to a full page, here and as the vertex stage tests a slot against it, and
    /// leaves the runs' facings alone.
    #[test]
    fn a_page_s_count_reads_back_from_one_quad_to_the_most() {
        let shader = include_str!("../../client/src/terrain.c");
        // The second in the vertex stage of the faces and in that of trim.
        for (line, times) in [
            ("const uint COUNT_MASK = (1u << \" GLSL_VALUE(MORK_PAGE_COUNT_BITS) \") - 1u;", 1),
            ("if (slot > (uint(header.w) & COUNT_MASK)) {", 2),
        ] {
            let said = shader.matches(line).count();
            assert_eq!(said, times, "how often client/src/terrain.c says `{line}`");
        }
        for count in 1..=PAGE_QUADS {
            for ladder in [0, LADDER_BIT] {
                let quads = vec![Quad([0, 5 << 28 | ladder, 0, 0]); count];
                let header = page_header(ChunkPos::new(0, 0, 0), PageKind::of(&quads), &quads);
                assert_eq!(page_count(&header), count);
                let word = header[3].cast_unsigned();
                let drawn = (0u32..).take(PAGE_QUADS).filter(|&slot| slot <= word & ((1 << PAGE_COUNT_BITS) - 1));
                assert_eq!(drawn.count(), count, "the slots the vertex stage draws");
                let runs = (0..PAGE_RUNS).filter(|run| word >> (PAGE_COUNT_BITS as usize + run * FACES) & 0x3f != 0);
                assert_eq!(runs.count(), count.div_ceil(RUN_QUADS), "{count} quads' runs");
                assert_eq!(word & PAGE_LADDERS != 0, ladder != 0, "{count} quads");
            }
        }
    }

    /// A page of trim says that it is, and of each run which ways its triangles face.
    #[test]
    fn a_page_of_trim_has_its_count_and_the_ways_its_triangles_face() {
        // Toward each of the six ways alone.
        let [low, high] = [260, 300];
        let one = |corners| TrimTriangle {
            corners,
            cell: [15, 0, 7],
            colour: 3,
            tone: 5,
            light: 200,
            is_cracked: true,
            reach: crate::world::mesh::trim::Reach::PastFine,
            centre: [1, 0, -1],
        };
        let along = |axis: usize| {
            let corner = |far: Option<usize>| std::array::from_fn(|i| if far == Some(i) { high } else { low });
            let [u, v] = [(axis + 1) % 3, (axis + 2) % 3];
            [corner(None), corner(Some(u)), corner(Some(v))]
        };
        let mut triangles = Vec::new();
        for axis in 0..3 {
            let [a, b, c] = along(axis);
            triangles.extend([one([a, b, c]), one([a, c, b])]);
        }
        let ways: Vec<u32> = triangles.iter().map(TrimTriangle::facings).collect();
        assert!(ways.iter().all(|way| way.is_power_of_two()), "{ways:?}");
        assert_eq!(ways.iter().fold(0, |all, way| all | way), 0x3f, "the six ways");
        for count in 1..=PAGE_QUADS {
            // A run's triangles all face one way, and the next run's the next.
            let quads: Vec<Quad> = (0..count).map(|n| triangles[(n / RUN_QUADS + count) % 6].pack()).collect();
            let header = page_header(ChunkPos::new(-1, 2, -3), PageKind::Trim, &quads);
            let word = header[3].cast_unsigned();
            assert_eq!((page_count(&header), word & (PAGE_TRIM | PAGE_LADDERS)), (count, PAGE_TRIM));
            for run in 0..PAGE_RUNS {
                let wanted = if run * RUN_QUADS < count { ways[(run + count) % 6] } else { 0 };
                assert_eq!(word >> (PAGE_COUNT_BITS as usize + run * FACES) & 0x3f, wanted, "run {run} of {count}");
            }
        }
    }

    #[test]
    #[should_panic(expected = "a page holds 1 to 64 quads, not 0")]
    fn a_page_of_nothing_is_refused() {
        page_header(ChunkPos::new(0, 0, 0), PageKind::of(&[]), &[]);
    }

    #[test]
    #[should_panic(expected = "a page holds ladders' faces alone or none")]
    fn a_page_of_ladders_and_other_faces_is_refused() {
        page_header(
            ChunkPos::new(0, 0, 0),
            PageKind::of(&[Quad([0, 0, 0, 0]), Quad([0, LADDER_BIT, 0, 0])]),
            &[Quad([0, 0, 0, 0]), Quad([0, LADDER_BIT, 0, 0])],
        );
    }

    #[test]
    fn a_mesh_s_ladders_take_pages_of_their_own_flagged_as_such() {
        let (api, block, memory) = session();
        let (other, ladder) = (Quad([1, 2, 3, 0]), Quad([1, LADDER_BIT | 2, 3, 0]));
        // Other quads that fill their last page and that do not, each before ladders that fill
        // theirs and that do not, and a mesh of ladders alone.
        let meshes = [(PAGE_QUADS + 6, 5), (PAGE_QUADS, PAGE_QUADS + 1), (0, 3)];
        for (mesh, (others, ladders)) in (0u32..).zip(meshes) {
            let quads: Vec<_> = [other].repeat(others).into_iter().chain([ladder].repeat(ladders)).collect();
            // SAFETY: the test plays the worker, holding the mesh slot it writes.
            let worker = unsafe { api.worker_side(Task::Mesh(mesh)) };
            assert!(worker.store_mesh(mesh, ChunkPos::new(0, 0, 0), &quads, &[], &mut [0; MAX_PAGES_PER_MESH]));
            worker.finish(Outcome::Built);
            let (headers, stored) = api.page_regions();
            let (mut seen_others, mut seen_ladders) = (0, 0);
            for page in api.page_chain(api.mesh(mesh).first_page) {
                // SAFETY: the pages were written above.
                let header = unsafe { headers.add(page as usize).read() };
                let (word, count) = (header[3].cast_unsigned(), page_count(&header));
                // SAFETY: as above; a page holds `PAGE_QUADS` quads, its header's count of them its own.
                let held = unsafe { std::slice::from_raw_parts(stored.add(page as usize * PAGE_QUADS), count) };
                let flagged = word & PAGE_LADDERS != 0;
                assert!(held.iter().all(|quad| quad.is_ladder() == flagged), "mesh {mesh} page {page}: {held:?}");
                *if flagged { &mut seen_ladders } else { &mut seen_others } += count;
            }
            assert_eq!((seen_others, seen_ladders), (others, ladders), "mesh {mesh}: every quad is paged once");
            let fewest = others.div_ceil(PAGE_QUADS) + ladders.div_ceil(PAGE_QUADS);
            assert_eq!(
                api.page_chain(api.mesh(mesh).first_page).count(),
                fewest,
                "mesh {mesh}: no page more than the two kinds apart take"
            );
        }
        // SAFETY: allocated by `session` with this layout.
        unsafe { dealloc(block, memory) };
    }

    #[test]
    fn a_mesh_takes_pages_lowest_first_and_gives_them_back() {
        let (api, block, memory) = session();
        // SAFETY: the test plays the worker, holding the mesh slots it writes.
        let worker = unsafe { api.worker_side(Task::Mesh(0)) };
        let quads = vec![Quad([1, 2, 3, 0]); 2 * PAGE_QUADS + 1];
        let mut pages = [0; MAX_PAGES_PER_MESH];
        assert!(worker.store_mesh(0, ChunkPos::new(1, 2, 3), &quads, &[], &mut pages));
        assert_eq!(pages[..3], [0, 1, 2]);
        assert_eq!(api.mesh(0), MeshOutput { first_page: 0, quads: 129, sloped: false, trim_pages: 0 });
        assert_eq!([api.next_page(0), api.next_page(1), api.next_page(2)], [1, 2, NO_PAGE]);
        // SAFETY: the pages were written above.
        let third = unsafe { api.page_regions().0.add(2).read() };
        assert_eq!(third, page_header(ChunkPos::new(1, 2, 3), PageKind::of(&quads[..1]), &quads[..1]));
        worker.finish(Outcome::Built);
        // SAFETY: the test alone holds the next mesh slot.
        let worker = unsafe { api.worker_side(Task::Mesh(1)) };
        assert!(!worker.store_mesh(1, ChunkPos::new(0, 0, 0), &vec![Quad::default(); 6 * PAGE_QUADS], &[], &mut pages));
        api.free_pages(0);
        assert!(worker.store_mesh(1, ChunkPos::new(0, 0, 0), &vec![Quad::default(); 8 * PAGE_QUADS], &[], &mut pages));
        worker.finish(Outcome::Built);
        // SAFETY: the test alone holds the last mesh slot.
        let worker = unsafe { api.worker_side(Task::Mesh(2)) };
        assert!(worker.store_mesh(2, ChunkPos::new(0, 0, 0), &[], &[], &mut pages), "an empty mesh takes no page");
        worker.finish(Outcome::Built);
        assert_eq!(api.mesh(2).first_page, NO_PAGE);
        // SAFETY: allocated by `session` with this layout.
        unsafe { dealloc(block, memory) };
    }

    #[test]
    fn the_footprint_counts_predicted_slots_and_overlay_records_and_reports_derived_2c() {
        use crate::content::Local;

        assert_eq!(size_of::<SlotHeader>(), 2 * BLOCK_ALIGNMENT, "SlotHeader did not widen");
        assert_eq!(reach_chunk_bound(3.5), 8);
        assert_eq!(reach_chunk_bound(4.0), 27);
        assert_eq!(reach_chunk_bound(5.0), 27);
        assert_eq!(derived_predicted_slots(5.0), 54);
        assert_eq!(reach_chunk_bound(10.0), 64);
        assert_eq!(derived_predicted_slots(10.0), 128);

        let base_world = crate::content::tests_support::test_shared();
        let base_client = crate::content::ClientContent::load(&crate::content::tests_support::base())
            .expect("base client content loads");
        let reach = base_world.actors().habitus_table().player().reach;
        let declared = base_client.world.session(&base_client.world.view_distance.default_view()).predicted_slots;
        let derived_2c = derived_predicted_slots(reach);
        println!("footprint predicted_slots: declared={declared}, derived 2*C={derived_2c} (reach={reach} m)");
        assert_eq!(derived_2c, 54, "base 5 m reach has C=27, 2*C=54");
        assert_eq!(declared, derived_2c, "base content declares the full 2 * C shown-slot pool");

        let without = footprint(&SPEC).expect("accepted");
        let with_two = MorkSessionSpec { predicted_slots: 2, ..SPEC };
        let with = footprint(&with_two).expect("accepted");
        assert!(with > without, "predicted_slots and overlay records add to the session footprint");
        let too_many = MorkSessionSpec { predicted_slots: MAX_SLOTS, ..SPEC };
        assert_eq!(footprint(&too_many), None, "total slots past MAX_SLOTS refused");

        // Roundtrip JobKind::Overlay + OverlayRecord through an unzeroed session block,
        // proving each shown slot binds 1-to-1 to its own fully-initialized OverlayRecord.
        let table = base_world.table();
        let size = footprint(&with_two).expect("accepted");
        let memory = AllocLayout::from_size_align(size, BLOCK_ALIGNMENT).expect("a layout");
        // SAFETY: non-zero size; fill with 0xAA to prove init/request_overlay never relies on zeroed memory.
        let block = unsafe {
            let ptr = std::alloc::alloc(memory);
            ptr.write_bytes(0xAA, size);
            ptr
        };
        // SAFETY: block is sized and aligned per footprint.
        let session = unsafe { Session::init(block, size, &with_two, &table, &base_world.worldgen()) }.expect("fits");
        // SAFETY: single ApiSide handle, block outlives it.
        let api = unsafe { ApiSide::new(session) };
        let shown_slot = with_two.regular_slots().expect("regular slots");
        let second_slot = shown_slot + 1;
        let job = Job {
            kind: JobKind::Overlay,
            pos: ChunkPos::new(1, 2, 3),
            seed: 0,
            version: 7,
            expected_hash: 0,
            source: 0,
            input_len: 0,
            record: 0,
        };
        let laid = |index, block| OverlayVoxel { index, voxel: Voxel::bare(block).expect("it fits") };
        let voxels = [laid(5, 1), laid(99, 2)];
        let other_voxels = [laid(7, 3)];
        assert!(api.request_overlay(shown_slot, &job, &voxels, 42));
        assert!(api.request_overlay(second_slot, &job, &other_voxels, 43));
        assert_eq!(api.job(shown_slot), job);
        // SAFETY: test plays the worker owning `shown_slot`.
        let worker = unsafe { api.worker_side(Task::Chunk(shown_slot)) };
        // SAFETY: test plays the worker owning `second_slot`.
        let second_worker = unsafe { api.worker_side(Task::Chunk(second_slot)) };
        // SAFETY: as above.
        let record = unsafe { worker.overlay_input(shown_slot) };
        // SAFETY: as above.
        let second_record = unsafe { second_worker.overlay_input(second_slot) };
        assert_eq!(record.len, 2);
        assert_eq!(&record.voxels[..2], &voxels);
        assert_eq!(record.voxels[2], OverlayVoxel::default(), "tail of OverlayRecord is initialized");
        assert_eq!(second_record.len, 1);
        assert_eq!(&second_record.voxels[..1], &other_voxels);
        worker.finish(Outcome::Built);
        second_worker.finish(Outcome::Built);
        api.delivered(Task::Chunk(shown_slot));
        api.delivered(Task::Chunk(second_slot));
        assert_eq!(api.state(Task::Chunk(shown_slot)), SlotState::Ready);
        assert_eq!(api.state(Task::Chunk(second_slot)), SlotState::Ready);
        assert!(api.release(Task::Chunk(shown_slot)));
        assert!(api.release(Task::Chunk(second_slot)));
        // SAFETY: allocated above.
        unsafe { dealloc(block, memory) };
    }
}
