//! The core's process state and the state machine `pump` advances. The state the two threads
//! share lives inside the process block, which the client hands to init; the runtime and the
//! transport, which allocate as tokio and quinn do, are owned from that block and freed by
//! `shutdown`.

// The state is placed in, and read back from, memory the client owns.
#![allow(unsafe_code)]

use std::ffi::{CStr, c_char};
use std::mem::{align_of, size_of};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::ptr::{NonNull, addr_of, addr_of_mut};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use mork_core::actors::arena::Arena;
use mork_core::actors::position::MorkPosition;
use mork_core::actors::table::{MorkFirstPersonEye, pump_arguments_valid};
use mork_core::announcement::MorkAnnouncement;
use mork_core::build::{self, Aim, Build, Look, MarkBox};
use mork_core::content::{
    CacheError, CacheNotes, ContentCache, ContentOrigin, MAX_CONTENT_CACHE_ENTRIES, MAX_INPUT_LEAD_TICKS, MAX_SLOTS,
    MAX_THREADS, MAX_WINDOW_EDGE, MAX_WORKER_THREADS, MIN_CONTENT_CACHE_ENTRIES, MIN_RENDERED_VIEW_METRES,
    MorkHabitusTable, MorkProfiling, MorkPumpLimits, MorkRemoteEasing, MorkSessionTuning, SharedContent, between,
    within,
};
use mork_core::content::{ExtentContent, MorkExtent, MorkViewOffers};
use mork_core::crack_grids::MorkCrackGrids;
use mork_core::cracks::AsOf;
use mork_core::identity::MorkContentIdentity;
use mork_core::metrics::MorkSummary;
use mork_core::movement::facets;
use mork_core::movement::{
    ActorState, Ladders, MAX_PITCH, MODE_ADMISSIONS, MOVEMENT_MODES, MorkModeAdmission, MorkMovementMode, MoveInput,
    Solids, YAW_STEPS, eye_height,
};
use mork_core::net::client::{self, Link};
use mork_core::net::trust::{
    Credential, Fingerprint, KEY_TEXT_LEN, KNOWN_SERVERS, KeyError, Offer, PLAYER_KEY, Pins, Verdict,
};
use mork_core::net::{LinkConditions, LinkCounters, MorkFailure, MorkLinkStats};
use mork_core::pages::MorkTerrainSector;
use mork_core::predict::{Crowd, Other, ReplicaTerrain, Sent, Stamp};
use mork_core::protocol::{
    ActorWire, ActorsHeader, BuildOutcome, CrackWord, DamageWord, Part, PlantWord, struck_tick_said,
};
use mork_core::protocol::{Decline, MorkDeclineDetail};
#[cfg(feature = "test-inputs")]
use mork_core::replica::DrawnChecks;
use mork_core::replica::{
    BadSamples, ChunkView, LightCheck, LitActor, MorkLightCheck, MorkLightFrame, MorkLightSample, MorkViewDistance,
    MorkViewDistanceMetres, MorkWorldStats, Replica, ShadeBufferTooSmall, ShadeMode, ShadePackInput, TooWide,
    WantError, Welcomed,
};
use mork_core::session::{
    ApiSide, BLOCK_ALIGNMENT, FACES, InitError, MAX_MESH_PAGES, MorkSessionSpec, NO_PAGE, PAGE_COUNT_BITS,
    PAGE_LADDERS, PAGE_QUADS, PAGE_TRIM, RUN_QUADS, SECTOR_CHUNKS, Session,
};
use mork_core::shared::{Command, DeclineDetails, Event, QueuedInput, Shared};
use mork_core::view_choice::{KeptView, MorkViewSetting, ViewSaid};
use mork_core::workers::{self, MorkWorkerStats, Pool};
use mork_core::world::block::{Facing, MorkBlockId};
use mork_core::world::cone::MorkBounds;
use mork_core::world::coords::{CHUNK_EDGE_METRES, EDGE, WORLD_HEIGHT_METRES};
use mork_core::world::map::{Q, SQUARE};
use mork_core::world::mesh::Quad;
use mork_core::world::plants::glow::{GLOWS, Glow};
use mork_core::world::plants::{CELLS_PER_COLUMN, ColumnPlants, Plant, PlantId, PlantShape, RISE_ONE, plant_rise};
use mork_core::world::sky::ColumnState;
use mork_core::world::{ChunkPos, ColumnPos, VoxelPos};
use mork_core::{clock, thread_cpu};
use tokio::runtime::{Builder, Runtime};

use crate::actors::{self, Actors, ContentFailure, ContentSource, MorkContent};
use crate::beams::MorkBeams;
use crate::cracks::{MORK_CRACKS_SHOWN, MORK_PLANT_SIDES, MorkCrack, MorkStruckPlant};
use crate::lights::MorkLightSlots;
use crate::own::{Frame, Own};
use crate::plan::{self, MorkSessionLimits, MorkSessionPlan, MorkViewBound, MorkViewChoices, Unplanned, Verdicts};
use crate::profile::{self, MorkProfileCause, Profiles, ViewDistanceAndFog};
use crate::remotes::Easing;
use crate::settings::{MORK_CRACK_STAGES, MorkText};
use crate::sky::{Clock, MorkSky};
use crate::timings::{FrameRow, MORK_TIMINGS, MorkRecent, MorkRecentHeap, MorkTiming, TimingLine, Timings};
use crate::told::{Told, ToldActor};
use crate::walk_report::WalkReport;
use crate::walking::{MorkPrediction, Showing, Walking};

/// The most tasks a session has out with the workers at once (`workers::MAX_QUEUED_TASKS`), which the
/// client prints beside the workers' refusals as the queues' capacity (`MorkWorkerStats`).
pub const MORK_MAX_QUEUED_TASKS: u64 = 16384;
const _: () = assert!(MORK_MAX_QUEUED_TASKS == workers::MAX_QUEUED_TASKS as u64);

/// The name of the core's net runtime threads, which a test tells apart by it.
pub const NET_THREADS: &str = "mork-net";

/// The digest of what crosses the C API: the checksum of the header the build generated beside this
/// library (`capi/build.rs`), so that a client whose header carries a different digest gets an
/// error (`check_digest`). 0 when the build was not stamped. Not a literal, so cbindgen leaves it
/// out and `scripts/header.sh` writes the header's own `MORK_API_DIGEST`.
pub const MORK_API_DIGEST: u32 = stamped(env!("MORK_API_DIGEST"));

/// The stamped digest, a decimal `u32`; anything else fails the build.
const fn stamped(text: &str) -> u32 {
    match u32::from_str_radix(text, 10) {
        Ok(digest) => digest,
        Err(_) => panic!("MORK_API_DIGEST is not a decimal u32"),
    }
}

/// How long shutdown waits for the server to acknowledge a goodbye, and how often it looks.
/// The client's own goodbye gives up after two seconds, so this outlasts it.
const GOODBYE_PATIENCE: Duration = Duration::from_secs(3);
const GOODBYE_POLL: Duration = Duration::from_millis(1);

/// Whether a client's header carries this library's digest; `MorkResult::DigestMismatch` when it
/// does not. The one comparison of the digest, which `mork_core_check_digest` asks.
pub const fn check_digest(api_digest: u32) -> Result<(), MorkResult> {
    if api_digest == MORK_API_DIGEST { Ok(()) } else { Err(MorkResult::DigestMismatch) }
}

/// How the client sizes and configures the core. Plain data, filled in by the client.
#[repr(C)]
pub struct MorkConfig {
    /// Threads of the core's runtime, its networking; from the client's content.
    pub net_threads: u32,
    /// Threads that build chunks; from the client's content.
    pub worker_threads: u32,
    /// Latency the link conditioner adds to every datagram the client sends; 0 for none.
    pub link_latency_ms: u32,
    /// Chance, in thousandths, that the link conditioner discards a datagram the client sends.
    pub link_loss_permille: u32,
    pub link_seed: u64,
    /// Where a panic's report is appended besides stderr; null for nowhere. Read once, by init.
    pub crash_log_path: *const c_char,
    /// The player's folder: their key, made there by init when there is none, and the servers
    /// they trust. Read once, by init; the key itself never crosses the API.
    pub player_dir: *const c_char,
    /// The user's cache folder, where the content cache keeps the content the client runs
    /// (`content::cache`), made when content is first placed there. Read once, by init.
    pub cache_dir: *const c_char,
    /// How the players' actors follow the server, the client's own too unless it is seen from its eyes, and how its
    /// own rises up a step; from `MorkSettings::remote_easing`.
    pub remote_easing: MorkRemoteEasing,
    /// Ticks added to the lead of every input beyond the round trip's, which the server's allowance still cuts; from
    /// `MorkSettings::input_lead_margin_ticks`.
    pub input_lead_margin_ticks: u32,
    /// How much of each kind of work a pump does; from `MorkSettings::pump`.
    pub pump: MorkPumpLimits,
    /// The frames whose rows the process block holds and the profiles the player's folder keeps;
    /// from `MorkSettings::profiling`.
    pub profiling: MorkProfiling,
    /// The most entries the content cache keeps; from `MorkSettings::content_cache_entries`.
    pub content_cache_entries: u32,
    /// What the player may choose of their view, which init reads their choice in the player's folder against; from
    /// `MorkSettings::view_offers`.
    pub view_offers: MorkViewOffers,
    /// The pixels of the render target a check run judges each frame of
    /// (`mork_core_check_light`), whose storage init lays in the process block; 0 for a client that
    /// runs no check.
    pub check_pixels: u32,
    /// The exponent of the light curve the check run's shaders draw by, from
    /// `MorkViewSettings::light_exponent`: the core judges every frame by it, never by a frame's
    /// word. The view content is the client's own and the core keeps none of it (its settings are
    /// loaded for the client, `mork_core_load_settings`), so this is the client's word, given once;
    /// a client passing a steeper curve than it draws by could hide a darker picture. Read only with
    /// `check_pixels`.
    pub check_light_exponent: f32,
    /// The text form of the key the client's launcher vouches for, as the player reads it; null for
    /// none. A server offering it at an address the player has no pin for is trusted without
    /// asking, for as long as this core lives, and is not pinned. Read once, by init, which refuses
    /// text that is no key.
    pub trust_key: *const c_char,
    /// 1 to shade actors' flashlights synchronously on the main thread (picture and light-check
    /// runs, which draw still scenes and never wait on worker shade jobs); 0 to offload shading to
    /// the worker pool.
    pub shade_in_step: u8,
}

impl MorkConfig {
    /// Fails with the reason when a value the client's content handed over is outside what the
    /// core runs: held to the same bounds as the content it came from.
    fn validate(&self) -> Result<(), String> {
        within("net_threads", self.net_threads, MAX_THREADS)?;
        within("worker_threads", self.worker_threads, MAX_WORKER_THREADS)?;
        self.remote_easing.validate().map_err(|why| format!("remote_easing.{why}"))?;
        between("input_lead_margin_ticks", self.input_lead_margin_ticks, 0, MAX_INPUT_LEAD_TICKS)?;
        self.pump.validate().map_err(|why| format!("pump.{why}"))?;
        self.profiling.validate().map_err(|why| format!("profiling.{why}"))?;
        between("check_pixels", self.check_pixels, 0, MAX_WINDOW_EDGE * MAX_WINDOW_EDGE)?;
        let exponent = self.check_light_exponent;
        if self.check_pixels > 0 && !(exponent > 0.0 && exponent.is_finite()) {
            return Err(format!("check_light_exponent {exponent} is not a positive number"));
        }
        between("shade_in_step", u32::from(self.shade_in_step), 0, 1)?;
        if self.check_pixels > 0 && self.shade_in_step == 0 {
            return Err(
                "check_pixels > 0 requires shade_in_step == 1: a record shaded for an earlier pose would be reported as a fault"
                    .into(),
            );
        }
        self.view_offers.validate().map_err(|why| format!("view_offers.{why}"))?;
        between(
            "content_cache_entries",
            self.content_cache_entries,
            MIN_CONTENT_CACHE_ENTRIES,
            MAX_CONTENT_CACHE_ENTRIES,
        )
    }
}

/// The quads a mesh page holds and a run of it, the bits of its header's last word below the runs'
/// facings, which hold one less than the page's quads, the facings each run has a bit for and the bit of a page of ladders' faces
/// (`session::page_header`), the words of one quad
/// (`world::mesh::Quad`), a chunk's edge in voxels and in metres, which place a quad's chunk-local
/// corners, and the world's height in metres, past which no distance content gives reaches: named
/// again here as literals because the header takes constants from this crate alone.
pub const MORK_PAGE_QUADS: usize = 64;
pub const MORK_RUN_QUADS: usize = 16;
pub const MORK_PAGE_COUNT_BITS: u32 = 6;
pub const MORK_FACES: u32 = 6;
pub const MORK_PAGE_LADDERS: u32 = 0x8000_0000;
pub const MORK_PAGE_TRIM: u32 = 0x4000_0000;
pub const MORK_QUAD_WORDS: usize = 4;
pub const MORK_CHUNK_EDGE_VOXELS: usize = 16;
pub const MORK_CHUNK_EDGE_METRES: u32 = 8;
pub const MORK_WORLD_HEIGHT_METRES: u32 = 1024;
/// The shortest view distance on the ground a client that draws the world asks a plan for
/// (`MorkSessionLimits::least_horizontal_m`).
pub const MORK_MIN_RENDERED_VIEW_METRES: u32 = 8;
/// The most slots a session block holds (bounds horizontal view distance and lit columns).
pub const MORK_MAX_SLOTS: u32 = 1 << 16;
/// The most mesh pages a session holds.
pub const MORK_MAX_MESH_PAGES: u32 = 1 << 18;
/// The facings a player's `yaw` tells apart: a whole turn.
pub const MORK_YAW_STEPS: u32 = 65536;
/// The steepest a player's `pitch` is, in the steps of its `yaw`: a quarter turn, straight up or down.
pub const MORK_MAX_PITCH: i16 = 16384;
/// What a player does with a ladder on one tick, the `action` of an input: nothing, a grab of the ladder looked at,
/// or a let-go of the one held.
pub const MORK_ACTION_NONE: u8 = 0;
pub const MORK_ACTION_GRAB: u8 = 1;
pub const MORK_ACTION_LET_GO: u8 = 2;
/// Lies down, or turns a getting up round.
pub const MORK_ACTION_LIE_DOWN: u8 = 4;
/// Gets up, or turns a lying down round.
pub const MORK_ACTION_GET_UP: u8 = 5;
/// How many movement modes there are, and so the entries of a table indexed by a mode's value.
pub const MORK_MOVEMENT_MODES: usize = 7;
/// A map square's side in chunks. The header is made from this crate's constants alone.
pub const MORK_SQUARE_CHUNKS: u32 = 128;
const _: () = assert!(MORK_SQUARE_CHUNKS == mork_core::replica::MORK_SQUARE_CHUNKS);
/// How many admissions of a mode there are, and so the entries of a table indexed by an admission's
/// value: a reason the wire appends makes it grow.
pub const MORK_MODE_ADMISSIONS: usize = 4;

const _: () = {
    assert!(MORK_YAW_STEPS == YAW_STEPS);
    assert!(MORK_MAX_PITCH == MAX_PITCH);
    assert!(MORK_MOVEMENT_MODES == MOVEMENT_MODES);
    assert!(MORK_MODE_ADMISSIONS == MODE_ADMISSIONS);
    assert!(MORK_PAGE_QUADS == PAGE_QUADS);
    assert!(MORK_RUN_QUADS == RUN_QUADS);
    assert!(MORK_PAGE_COUNT_BITS == PAGE_COUNT_BITS);
    assert!(MORK_FACES as usize == FACES);
    assert!(MORK_PAGE_LADDERS == PAGE_LADDERS);
    assert!(MORK_PAGE_TRIM == PAGE_TRIM);
    assert!(MORK_QUAD_WORDS * size_of::<u32>() == size_of::<Quad>());
    assert!(MORK_CHUNK_EDGE_VOXELS == EDGE);
    assert!(MORK_CHUNK_EDGE_METRES == CHUNK_EDGE_METRES);
    assert!(MORK_WORLD_HEIGHT_METRES == WORLD_HEIGHT_METRES);
    assert!(MORK_MIN_RENDERED_VIEW_METRES == MIN_RENDERED_VIEW_METRES);
    assert!(MORK_MAX_SLOTS == MAX_SLOTS);
    assert!(MORK_MAX_MESH_PAGES == MAX_MESH_PAGES);
};

/// The chunks along each edge of a sector, the cube of chunks the live pages are grouped in
/// (`session::SECTOR_CHUNKS`), and the end of a sector's chain of pages (`session::NO_PAGE`): named
/// again here as literals, as the constants above are.
pub const MORK_SECTOR_CHUNKS: i32 = 4;
pub const MORK_NO_PAGE: u32 = 0xffff_ffff;
/// Maximum standing plants owned by one 8×8 m chunk column (`plants::CELLS_PER_COLUMN`).
pub const MORK_COLUMN_PLANTS: usize = 4;
/// Distinct plant mesh shapes (`plants::PlantShape::COUNT`).
pub const MORK_PLANT_SHAPES: usize = 16;
/// The lights of blocks a plant is drawn by at most (`plants::glow::GLOWS`).
pub const MORK_PLANT_GLOWS: usize = 2;
/// Sub-voxel coordinate divisor for plant positions and ground heights (`map::Q`: 1/256 voxel = 1/512 m).
pub const MORK_PLANT_Q: i64 = 256;
/// What `MorkPlantInstance::rise` counts a metre up to a metre along as.
pub const MORK_PLANT_RISE: i64 = 1024;

const _: () = {
    assert!(MORK_SECTOR_CHUNKS == SECTOR_CHUNKS);
    assert!(MORK_NO_PAGE == NO_PAGE);
    assert!(MORK_COLUMN_PLANTS == CELLS_PER_COLUMN);
    assert!(MORK_PLANT_SHAPES == PlantShape::COUNT);
    assert!(MORK_PLANT_GLOWS == GLOWS);
    assert!(MORK_PLANT_Q == Q);
    assert!(MORK_PLANT_RISE == RISE_ONE);
};

/// One chunk-column coordinate `(cx, cz)`, used for dirty plant column invalidation.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MorkColumnPos {
    pub cx: i32,
    pub cz: i32,
}

/// One standing tree or loose rock in a faceted chunk column, for instanced client drawing.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MorkPlantInstance {
    /// World horizontal centre `[x, z]` in `MORK_PLANT_Q`ths of a voxel (`1 / 512` m).
    pub at_q: [i64; 2],
    /// Natural ground height at `at_q` in `MORK_PLANT_Q`ths of a voxel (`1 / 512` m).
    pub height_q: i64,
    /// Of a damaged one, how the ground it stands on rises along x and z, in `MORK_PLANT_RISE`ths, for what
    /// lies about its foot; 0 of a whole one.
    pub rise: [i32; 2],
    /// Packed deterministic yaw and visual scale variation (`turn = look >> 6`, `scale = look & 63`).
    pub look: u16,
    /// Procedural mesh shape index in `0..MORK_PLANT_SHAPES` (`PlantShape`).
    pub shape: u8,
    /// Plant cell index within the chunk column (`oz * 2 + ox`, `0..MORK_COLUMN_PLANTS`).
    pub cell: u8,
    /// 1 for a tree, 0 for a rock.
    pub tree: u8,
    /// How far it is damaged: 0 whole, up to `MORK_CRACK_STAGES`.
    pub damage_stage: u8,
    /// The side it shows its damage on, below `MORK_PLANT_SIDES`, counted in its own frame before its
    /// yaw: side 0 faces its x axis, and a quarter of them on its z axis.
    pub damage_side: u8,
    /// 1 while aimed at by the player for felling/digging highlight, else 0.
    pub highlighted: u8,
    /// The light of the world's blocks over it: at each point the brightest of these.
    pub glows: [MorkPlantGlow; MORK_PLANT_GLOWS],
}

/// A light over a plant that falls a level a voxel along the axes, as that of a lamp does.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MorkPlantGlow {
    /// How far from the plant's foot, in `MORK_PLANT_Q`ths of a voxel, the middle of the voxel lies that it falls from.
    pub at: [i16; 3],
    /// The most of it, in levels; 0 for no light.
    pub peak: u8,
    /// What it falls from in its voxel, before it is held to `peak`.
    pub apex: u8,
}

impl MorkPlantGlow {
    /// `glow` as `plant` is drawn by it.
    fn of(glow: Glow, plant: &Plant) -> Self {
        let foot = [plant.at[0], plant.height, plant.at[1]];
        let middle = [glow.at.x, glow.at.y, glow.at.z].map(|at| i64::from(at) * Q + Q / 2);
        Self {
            at: std::array::from_fn(|axis| i16::try_from(middle[axis] - foot[axis]).expect("a lamp near the plant")),
            peak: glow.peak,
            apex: u8::try_from(glow.apex).expect("no plant is so far from a lamp that lights it"),
        }
    }
}

/// The mesh pages of the chunks held, as the client mirrors them on the GPU: both regions whole,
/// borrowed from the session's block, the pages to copy since the client last said it had, and
/// the live pages by sector, of which the client draws runs of those it sees. Valid until the
/// next pump.
///
/// The live pages are grouped so that a cull rejects a sector's pages with one test of its box,
/// and the core holds to this contract, which the client's cull rests on: every live page is in
/// exactly one sector's chain, which starts at the sector's `first` and follows `next_live` to
/// `MORK_NO_PAGE`; its chunk, in its header, lies in that sector's box, from `low` to `low` plus
/// `MORK_SECTOR_CHUNKS - 1` on each axis; a chain holds exactly its sector's `pages`; and the
/// sectors' `pages` add up to `live_count`. There are never more sectors than the session spec's
/// `resident_chunks`, and the pages of one chunk's mesh follow each other in their chain.
#[repr(C)]
pub struct MorkTerrain {
    /// How many pages each region holds: the session spec's `mesh_pages`.
    pub page_count: u32,
    /// A page's chunk position, and its quad count with its runs' facings above it, four `i32` a page.
    pub page_headers: *const i32,
    /// Each page's quads, `MORK_PAGE_QUADS` of `MORK_QUAD_WORDS` words each.
    pub pages: *const u32,
    pub dirty: *const u32,
    pub dirty_count: u32,
    /// The sectors that hold live pages, in no order.
    pub sectors: *const MorkTerrainSector,
    pub sector_count: u32,
    /// The page after each page in its sector's chain, or `MORK_NO_PAGE`: `page_count` of them,
    /// meaningful for the live pages alone.
    pub next_live: *const u32,
    pub live_count: u32,
}

/// What the core needs of a block the client lends it: the process block, a session block or a
/// content block.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MorkFootprint {
    pub bytes: usize,
    pub alignment: usize,
}

/// What a call to the C API came to. Codes are appended, never renumbered: the client compiles
/// them in.
#[repr(u32)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[must_use]
pub enum MorkResult {
    Ok = 0,
    /// A pointer or value the call cannot use.
    BadArgument = 1,
    /// The call does not fit the connection's state.
    BadState = 2,
    /// The block is too small, or not aligned as the footprint says.
    BadBlock = 3,
    /// The runtime's queue is full; pump and retry.
    QueueFull = 4,
    /// A core is already live in this process; shut it down first.
    AlreadyLive = 5,
    /// The core could not start its runtime or its workers.
    StartFailed = 6,
    /// A content folder could not be read or holds a value that cannot run.
    BadContent = 7,
    /// The client's header carries a different digest from this core's: what crosses the API may be
    /// laid out differently on the two sides.
    DigestMismatch = 8,
    /// The call came from a thread other than the one that initialised the core.
    WrongThread = 9,
    /// The client does not hold that chunk.
    NotHeld = 10,
    /// The held volume or the block has no room for what was asked, or no view distance offered fits.
    NoRoom = 11,
    /// The handle's actor is gone, or the handle never named one.
    StaleHandle = 12,
    /// The content held is not the content the session's world announces; release it and load
    /// that world's.
    OtherContent = 13,
    /// The player's key in the player's folder could not be read, or could not be made there: the
    /// system gave an error (`KeyError::Io`).
    NoPlayerKey = 14,
    /// The system names no folder for the player's files: the environment value the core finds it by
    /// is unset, empty or relative, or names a folder that is not text.
    NoPlayerFolder = 15,
    /// The content cache cannot be written in its folder: no room, no permission.
    CacheUnusable = 16,
    /// The system names no folder for the user's cache, as `NoPlayerFolder` says of the player's.
    NoCacheFolder = 17,
    /// A profile could not be written in the player's folder: no room, no permission.
    ProfileUnwritten = 18,
    /// The player's key file holds no key this build reads (`KeyError::Malformed`).
    PlayerKeyMalformed = 19,
    /// Others than the player may read the key file (`KeyError::Exposed`).
    PlayerKeyExposed = 20,
    /// The player's folder cannot keep a key private (`KeyError::NotPrivate`).
    PlayerFolderNotPrivate = 21,
    /// The player's choice of view could not be written in their folder: no room, no permission.
    ViewSettingsUnwritten = 22,
    /// On new ground, the chunk lies outside the map squares the view touches, or nothing is looked from yet.
    OutsideView = 23,
}

impl From<&KeyError> for MorkResult {
    /// The code that tells the client which of the key's causes it met, so that the player is told
    /// that one.
    fn from(error: &KeyError) -> Self {
        match error {
            KeyError::Io(..) => Self::NoPlayerKey,
            KeyError::Malformed(_) => Self::PlayerKeyMalformed,
            KeyError::Exposed(_) => Self::PlayerKeyExposed,
            KeyError::NotPrivate(_) => Self::PlayerFolderNotPrivate,
        }
    }
}

/// A call's error, and the core's words for it where the code alone would not say enough to act on,
/// for the client's log: empty otherwise. The player is told the words `start_failures.json`
/// names for the client's failure.
#[derive(Debug)]
pub struct CallError {
    pub result: MorkResult,
    pub why: String,
}

impl From<MorkResult> for CallError {
    fn from(result: MorkResult) -> Self {
        Self { result, why: String::new() }
    }
}

/// Why a join was declined, as the core's `Decline` with a value for "not declined", so that a
/// view can hold it always. The codes are the wire's, and index the client's decline texts.
#[repr(u32)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MorkDecline {
    None = 0,
    ProtocolDigest = 1,
    WorldgenVersion = 2,
    // 3 and 4, the content's identities differing, are retired: the client fetches the server's.
    ServerFull = 5,
    AssetPackMissing = 6,
    ContentUnusable = 7,
    ContentMismatch = 8,
    TooManyActors = 9,
    NoViewDistanceFits = 10,
}

impl MorkDecline {
    const fn from_decline(reason: Decline) -> Self {
        match reason {
            Decline::ProtocolDigest => Self::ProtocolDigest,
            Decline::WorldgenVersion => Self::WorldgenVersion,
            Decline::ServerFull => Self::ServerFull,
            Decline::AssetPackMissing => Self::AssetPackMissing,
            Decline::ContentUnusable => Self::ContentUnusable,
            Decline::ContentMismatch => Self::ContentMismatch,
            Decline::TooManyActors => Self::TooManyActors,
            Decline::NoViewDistanceFits => Self::NoViewDistanceFits,
        }
    }

    /// The reason a decline code from C names: `None` for 0, and `Err` for a code no reason has.
    pub fn of_code(code: u32) -> Result<Option<Decline>, MorkResult> {
        if code == Self::None as u32 {
            return Ok(None);
        }
        Decline::all().into_iter().find(|reason| *reason as u32 == code).map(Some).ok_or(MorkResult::BadArgument)
    }
}

impl From<Decline> for MorkDecline {
    fn from(reason: Decline) -> Self {
        Self::from_decline(reason)
    }
}

// The codes are the protocol's own, so that a text indexed by one is the text of the other.
const _: () = {
    let mut at = 0;
    while at < Decline::all().len() {
        let reason = Decline::all()[at];
        assert!(MorkDecline::from_decline(reason) as u32 == reason as u32);
        at += 1;
    }
};

#[repr(u32)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MorkConnState {
    Idle = 0,
    Connecting = 1,
    Connected = 2,
    Closing = 3,
    /// The session ended in an orderly way.
    Closed = 4,
    /// A join or a session, or a forget asked between sessions, ended badly: the view's `failure`
    /// says how. The client may connect, or forget, again.
    Failed = 5,
    /// The join was declined: the view's `decline` says why, and its `announcement` is what the
    /// server announced when it got that far. Nothing is wrong, and the client may connect again.
    Declined = 6,
    /// The server proved a key no pin names: the view's `trust` shows it, and the join waits for
    /// `mork_core_trust` to say whether the player trusts it.
    Trusting = 7,
    /// The join ended because the server's key is not trusted: the view's `trust` says why. The
    /// client may connect again.
    Untrusted = 8,
    /// The server ended the session, or the join still waiting to be let in, because the player
    /// joined it again from another client, whose join counts now. The client may connect again, and
    /// take the character back.
    Replaced = 9,
    /// The key pinned to the address `mork_core_forget_server` named is being forgotten. It ends
    /// `Forgotten`, or `Failed` with `MorkFailure_Pins` when the known servers file could not be
    /// read or written, which is then left as it was.
    Forgetting = 10,
    /// The key pinned to the address is forgotten: the next join there is judged as on first use,
    /// asking the player whether to trust the key the server offers unless `MorkConfig`'s
    /// `trust_key` vouches for it. The client may connect again.
    Forgotten = 11,
    /// The join's content stage: the content the view's `announcement` names is in the content
    /// cache, and the join waits for the client to hold it. When the view's `held_content_matches`
    /// is 0, the client releases its content and loads the announced; then `mork_core_join`, or
    /// `mork_core_decline_join` with the load's `MorkDecline`. A disconnect gives the join up.
    AwaitingContent = 12,
}

/// What the view's `trust` is about.
#[repr(u32)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MorkTrustVerdict {
    None = 0,
    /// The player is asked whether they trust the key `offered`.
    Asked = 1,
    /// The server offered a key other than the one `pinned` to its address, and was refused.
    Changed = 2,
    /// The player would not trust the key `offered`.
    Refused = 3,
}

/// A key's text and its NUL. The text is the core's one form of a key, which the server's log and
/// the player's known servers file show too, so the player compares them as they stand.
pub const MORK_KEY_TEXT_BYTES: usize = 72;

const _: () = assert!(MORK_KEY_TEXT_BYTES == KEY_TEXT_LEN + 1);

/// The keys of the view's trust verdict, as text; empty when there is none, and `pinned` empty
/// unless the verdict is `Changed`.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MorkTrust {
    pub verdict: MorkTrustVerdict,
    pub offered: [c_char; MORK_KEY_TEXT_BYTES],
    pub pinned: [c_char; MORK_KEY_TEXT_BYTES],
}

impl MorkTrust {
    const NONE: Self =
        Self { verdict: MorkTrustVerdict::None, offered: [0; MORK_KEY_TEXT_BYTES], pinned: [0; MORK_KEY_TEXT_BYTES] };

    fn of(verdict: Verdict, offer: Offer) -> Self {
        Self {
            verdict: match verdict {
                Verdict::Asked => MorkTrustVerdict::Asked,
                Verdict::Changed => MorkTrustVerdict::Changed,
                Verdict::Refused => MorkTrustVerdict::Refused,
            },
            offered: key_text(Some(offer.offered)),
            pinned: key_text(offer.pinned),
        }
    }
}

/// The key's text and its NUL; all NUL for none.
fn key_text(key: Option<Fingerprint>) -> [c_char; MORK_KEY_TEXT_BYTES] {
    let mut chars = [0; MORK_KEY_TEXT_BYTES];
    if let Some(key) = key {
        for (char, byte) in chars.iter_mut().zip(key.text()) {
            *char = c_char::from_ne_bytes([byte]);
        }
    }
    chars
}

/// Whether the client's session block is in the core's hands.
#[repr(u32)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MorkSessionState {
    /// No session holds a block: the client owns it, or never gave one.
    Absent = 0,
    /// The core holds the block and serves the session.
    Open = 1,
    /// The session is being given back: the workers are cancelling. The block is the client's
    /// again when the view shows `Absent`.
    Ending = 2,
}

/// A chunk the client holds, borrowed from the session's block: valid until the next pump.
#[repr(C)]
pub struct MorkChunk {
    pub version: u32,
    pub hash: u64,
    /// The chunk's voxels, x fastest, then z, then y; two bytes each, the low byte first. Bits 0 to 10 of the
    /// word are the block id, bits 11 to 15 the ramp mode: 0 the block's own, 1 off, and n + 1 on for runs of n
    /// voxels.
    pub voxels: *const u8,
}

impl From<ChunkView> for MorkChunk {
    fn from(view: ChunkView) -> Self {
        Self { version: view.state.version, hash: view.state.hash, voxels: view.data }
    }
}

/// What the player wants for a frame's input, which the core stamps and sends if the frame has an attempt left
/// (`CoreApi::walk`).
#[derive(Clone, Copy, Debug)]
pub struct Controls {
    pub input: MoveInput,
    pub hand: Option<u8>,
    pub build: Option<Build>,
    pub mode: Option<MorkMovementMode>,
}

/// What became of a frame's attempt at an input.
#[repr(u32)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MorkWalkOutcome {
    /// The input is queued for the server, and `seq` and `tick` are its sequence number and the tick it is stamped for.
    #[default]
    Sent = 0,
    /// There is no attempt for this frame, or the world is not held yet: nothing is spent, and the hand, the build and
    /// the mode asked for wait for the next.
    Skipped = 1,
    /// The attempt is spent on a full queue, which is the link's backlog: `tick` is the stamp it was for, and what the
    /// input would have carried waits for the next, with the facing and the keys of that frame.
    Full = 2,
}

/// The result of `mork_core_walk`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MorkWalked {
    pub outcome: MorkWalkOutcome,
    pub seq: u32,
    pub tick: u64,
}

impl MorkWalked {
    const fn skipped() -> Self {
        Self { outcome: MorkWalkOutcome::Skipped, seq: 0, tick: 0 }
    }
}

/// A block the player breaks or places, or a standing plant struck unarmed: the voxel (or packed
/// `(column.x, cell, column.z)` for a plant strike), in world coordinates, and the look it was
/// aimed along, as `MorkAim::look` gives it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MorkBuild {
    pub at: [i32; 3],
    /// The block to place, a solid one the world has; unread when breaking or striking a plant.
    pub block: MorkBlockId,
    /// 0 to break what is there, 1 to place `block` in the voxel, 2 to strike a standing plant
    /// unarmed (`at = [column.x, cell, column.z]`).
    pub place: u8,
    pub look: [i16; 3],
}

impl MorkBuild {
    /// The build, when it says which of the kinds it is and looks somewhere; whether its block can
    /// be placed is the world's to say (`CoreApi::send_input`).
    pub fn checked(&self) -> Option<Build> {
        let [x, y, z] = self.at;
        let (at, look) = (VoxelPos::new(x, y, z), Look::new(self.look)?);
        match self.place {
            0 => Some(Build::Break { at, look }),
            1 => Some(Build::Place { at, block: self.block, look }),
            2 => {
                let cell = u8::try_from(y).ok().filter(|&c| usize::from(c) < CELLS_PER_COLUMN)?;
                Some(Build::StrikePlant { plant: PlantId { column: ColumnPos::new(x, z), cell }, look })
            }
            _ => None,
        }
    }
}

/// What the player looks at within its reach.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MorkAim {
    /// 1 when a block is there, else 0; `hit` is its voxel, which a break takes.
    pub hits: u8,
    pub hit: [i32; 3],
    /// 1 when a block can be placed against the face looked at, else 0; `before` is the voxel it
    /// goes in. Not where the player stands, which the server would deny.
    pub places: u8,
    pub before: [i32; 3],
    /// The way the side of `hit` looked at faces, one voxel out of it, whether or not a block can be
    /// placed there; all 0 when nothing is hit or the player's eyes are inside the block.
    pub side: [i32; 3],
    /// The look the aim was walked along, which the direction asked for is rounded to: a build
    /// carries it, for the server to walk the same.
    pub look: [i16; 3],
    /// 1 when breaking `hit` digs a block, else 0, as when it would be refused; `mark` is that
    /// block's voxel, the one to outline: `hit`, or on a slope the block a sliver at `hit` belongs to.
    pub marks: u8,
    pub mark: [i32; 3],
    /// 1 when the outline also draws through the ground lying over the block, so that a slope does
    /// not hide it, else 0.
    pub mark_over: u8,
    /// 1 when a standing plant is aimed at ahead of any block, else 0 (`hits` and `places` are 0).
    pub hits_plant: u8,
    /// The chunk column `[cx, cz]` of the aimed plant when `hits_plant == 1`.
    pub plant_col: [i32; 2],
    /// The cell index (`0..4`) of the aimed plant in `plant_col` when `hits_plant == 1`.
    pub plant_cell: u8,
    /// Where the low corner of the outline is from that of `mark`'s voxel, in metres: slid to come out of the ground
    /// lying over the block, and where a block that does not fill its voxel begins; all 0 for a cube in the open.
    pub mark_low: [f32; 3],
    /// The outline's edges in metres, its height being that at the corner of the least x and z.
    pub mark_size: [f32; 3],
    /// How much higher the outline's top is at its far end along x, and along z, in metres: over a slant.
    pub mark_lean: [f32; 2],
}

impl From<Option<Aim>> for MorkAim {
    fn from(aim: Option<Aim>) -> Self {
        let voxel = |at: VoxelPos| [at.x, at.y, at.z];
        let Some(Aim { hit, before, side, look, mark, mark_over, mark_slide, shape, plant }) = aim else {
            return Self::default();
        };
        if let Some(plant) = plant {
            return Self {
                look: look.parts(),
                hits_plant: 1,
                plant_col: [plant.column.x, plant.column.z],
                plant_cell: plant.cell,
                ..Self::default()
            };
        }
        let MarkBox { low, size, lean } = MarkBox::of(shape);
        Self {
            hits: 1,
            hit: voxel(hit),
            places: u8::from(before.is_some()),
            before: before.map_or([0; 3], voxel),
            side: side.unwrap_or_default(),
            look: look.parts(),
            marks: u8::from(mark.is_some()),
            mark: mark.map_or([0; 3], voxel),
            mark_over: u8::from(mark_over),
            hits_plant: 0,
            plant_col: [0; 2],
            plant_cell: 0,
            mark_low: std::array::from_fn(|axis| low[axis] + mark_slide[axis]),
            mark_size: size,
            mark_lean: lean,
        }
    }
}

/// What the server last said of the player's own actor, and of what became of the inputs sent.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MorkPlayer {
    /// The server tick the state is as of; 0 before the server has said where the player is.
    pub tick: u64,
    /// Where the player is shown: where the core predicts the server will say it stands by the tick of the input
    /// last sent, and where the server holds it as of `tick`, exactly and not rounded to the told grid, where it
    /// cannot (a world not held whole, an input lost). The camera and the player's own body are of it. Not an
    /// acknowledgement, which the fields below are.
    pub position: MorkPosition,
    /// Where the server last said the player stands, as of `tick`, rounded to the grid the wire tells in: the place
    /// the server judges builds from, which aiming is from.
    pub told_position: MorkPosition,
    /// Metres the player, seen from its eyes, is drawn below `position` while it rises up a step the server lifted
    /// it up at once: the camera's eye is lowered by as much, as its own body is. 0 when it stands where told.
    pub step_lag: f32,
    /// How high above `position` the player's eyes are, in metres: by its kind and its stance, lower while it lies.
    pub eye_height: f32,
    /// Metres a second.
    pub velocity: [f32; 3],
    /// 1 when the player stood on something at the end of the last step, else 0.
    pub grounded: u8,
    /// Which way the player faces, in 65536ths of a turn.
    pub yaw: u16,
    /// How far above level the player looks, in the same units.
    pub pitch: i16,
    /// Which placement of the player's actor this is of: a count the server advances whenever it puts the actor
    /// somewhere or faces it, which every input the client sends is made for. 0 at the start of a session.
    pub placement: u32,
    /// How many times the placement changed in this session, counted when the player's own actor of the new
    /// placement is published: a change is a reset of whatever the player's controls held (an action, a wish for a
    /// mode or a hand, a script waiting on its first input) and a fresh facing to take from `yaw` and `pitch`.
    pub resets: u32,
    /// 1 from when a header of a newer placement than this is heard until its own actor is: the state here is the
    /// last published one, no acknowledgement or gate of the newer placement is read from it, and an input is
    /// refused as a `BadState`, as the server would drop it.
    pub barred: u8,
    /// The last input of the client's the server applied, by its sequence number from `send_input`,
    /// and the tick it took effect at: later than the one it was stamped for if it came late.
    pub applied_seq: u32,
    pub applied_tick: u64,
    /// The last input the server refused, as stamped too far ahead or for a full queue.
    pub refused_seq: u32,
    /// The item in the player's hand, a number among the items content's, 0 for an empty hand: as the
    /// server last said, not predicted.
    pub wielded: u8,
    /// How the player moves, as the server last said: a mode asked for shows here once the server
    /// has granted it, and never when it denied it.
    pub mode: MorkMovementMode,
    /// Standing plants this player has felled in this session, incremented once per confirmed
    /// `BuildOutcome::Felled`; resets to 0 on a new session.
    pub plants_felled: u64,
}

/// Read-only view of the core, borrowed: valid until the next pump.
#[repr(C)]
pub struct MorkView {
    pub state: MorkConnState,
    /// How what the view's state names ended badly; `None` unless the state is `Failed`.
    pub failure: MorkFailure,
    /// The server's tick rate, from its welcome; 0 before.
    pub server_tick_hz: u32,
    /// The ticks a held break leaves from one strike's input to the next's, set as a session begins; 0 before, and
    /// where players do not strike.
    pub strike_interval_ticks: u64,
    /// The server's tick number when it welcomed this client.
    pub join_tick: u64,
    /// Tick datagrams received this session, and the highest tick number among them.
    pub ticks_received: u64,
    pub last_server_tick: u64,
    /// The client's now: the newest server tick heard, of the welcome, a `Tick` or an actors frame
    /// (`sky::Clock`); what inputs are stamped after and the sky is of. 0 before a welcome.
    pub clock_tick: u64,
    /// The sky of `clock_tick`, exactly; before a welcome, the one a new world of the held content
    /// starts under, and all zero while none is held.
    pub sky: MorkSky,
    /// The terrain seed from the server's welcome; 0 before.
    pub terrain_seed: u64,
    /// The actor the player is among those the server tells of, and how many ticks past the
    /// server's an input may be stamped; from its welcome, 0 before.
    pub player_actor: u32,
    pub input_lead_ticks: u32,
    /// Whether the server admits each movement mode for the player, by the mode's value, and why
    /// not when it does not, from its welcome; all zero, as admitted, before it, when there is no
    /// player to move.
    pub mode_admissions: [MorkModeAdmission; MORK_MOVEMENT_MODES],
    pub player: MorkPlayer,
    /// What the player's own walk came to: the round trip, the lead and what the replays did.
    pub prediction: MorkPrediction,
    /// What the server announced in its welcome, or before it declined the join; zeroed before.
    /// The session block is sized from it.
    pub announcement: MorkAnnouncement,
    /// 1 while the view shows `AwaitingContent` and the held content is the announced identity,
    /// loaded from the client's own content (`install`) or from this server's: what
    /// `mork_core_join` needs. 0 otherwise.
    pub held_content_matches: u8,
    /// Why the join was declined (the client indexes the content's texts by it); `None` unless the
    /// state is `Declined`.
    pub decline: MorkDecline,
    /// What differed, as the side that declined the join saw it, for the client's log; for
    /// `MorkFailure_Cache`, the folder or file and the system's error. Empty otherwise.
    pub decline_detail: MorkDeclineDetail,
    /// The server's key the player is asked about, or that ended the join; `None` unless the
    /// state is `Trusting` or `Untrusted`.
    pub trust: MorkTrust,
    /// Whether the core holds the block of a session; the client may reuse a block only when
    /// this is `Absent`.
    pub session: MorkSessionState,
    /// The view distance in use: the player's choice, no farther on either axis than the session's once one has
    /// opened, the last one's until the next opens, as what was last drawn is. In metres, and in the chunks the
    /// replica looks (`mork_core_look_from`).
    pub view_distance_m: MorkViewDistanceMetres,
    pub view_chunks: MorkViewDistance,
    /// Where the fog begins, in metres; it ends at the view distance in use on the ground.
    pub fog_start_m: f32,
    /// The view distance the session was sized for; zero before any has opened.
    pub session_view_m: MorkExtent,
    /// What kept the session's view distance under the player's; `Nothing` before a session.
    pub view_bound: MorkViewBound,
    /// The player's choice of view and what may be chosen.
    pub choices: MorkViewChoices,
    pub world: MorkWorldStats,
    /// The replica's settle epoch, which every change to what a frame draws moves: a check run judges
    /// a frame drawn from a settled view at its epoch (`mork_core_check_light`). 0 while no session's
    /// world is held.
    pub settle_epoch: u64,
    /// 1 while what a frame draws now is what the replica holds, nothing out or due, so a frame drawn
    /// from this view may be judged. 0 otherwise, and while no session's world is held.
    pub settled: u8,
    pub workers: MorkWorkerStats,
    /// Everything the client's socket has carried since init.
    pub link: MorkLinkStats,
    pub pumps: u64,
}

/// Opaque to C. Lives at the start of the process block.
///
/// The runtime holds a shared reference to `shared` for as long as the core lives, and the API
/// thread works on `api`. They are separate fields, and the API is only ever borrowed through
/// `CoreApi::of`, so no `&mut` ever covers what the runtime reads.
#[repr(C, align(64))]
pub struct MorkCore {
    shared: Shared,
    pool: Pool,
    timings: Timings,
    api: CoreApi,
}

/// The actors a build of the player's is judged among: every actor of the told set but the player's own, as the
/// server last told of each, with the ticks it has gone unheard.
struct Bystanders<'a, 'block> {
    /// The session's told set; none before the session's block is begun, and then nothing is told.
    told: Option<&'a Told<'block>>,
    habitus: &'a MorkHabitusTable,
    own: u16,
}

impl<'a, 'block> Bystanders<'a, 'block> {
    fn of(told: Option<&'a Told<'block>>, habitus: &'a MorkHabitusTable, own: u32) -> Self {
        let own = u16::try_from(own).expect("the view's actor was set from a u16");
        Self { told, habitus, own }
    }

    fn actors(&self) -> impl Iterator<Item = &ToldActor> {
        let told = self.told.map_or(&[][..], |told| told.told().1);
        told.iter().filter(|told| told.wire.id != self.own)
    }
}

impl Crowd for Bystanders<'_, '_> {
    fn others(&self) -> impl Iterator<Item = Other<'_>> {
        self.actors().filter_map(|told| {
            Some(Other {
                habitus: self.habitus.of(told.wire.kind)?,
                state: &told.wire.state,
                silent_ticks: told.silent,
            })
        })
    }

    /// The judgement of D-PLHL4VJV6T22U665: the told set is complete (`Told::complete`) and every actor of it is of
    /// a kind the client knows, the player's own included (it is left out only of the collision candidates), since
    /// one it does not cannot be bounded. Placement and the test view read it here.
    fn told_incomplete(&self) -> bool {
        let Some(told) = self.told.filter(|told| told.complete()) else { return true };
        told.told().1.iter().any(|told| self.habitus.of(told.wire.kind).is_none())
    }
}

/// No actor: the world the others are drawn against is read for its blocks alone.
struct Nobody;

impl Crowd for Nobody {
    fn others(&self) -> impl Iterator<Item = Other<'_>> {
        std::iter::empty()
    }

    fn told_incomplete(&self) -> bool {
        true
    }
}

/// World terrain around remote actors: ladders and airborne falls read [`ReplicaTerrain`] as
/// before, while grounded faceted walker placement alone reads [`Replica::drawn_chunk_ground`] so
/// predicted shown overlays stay under drawn feet without altering falls.
struct DrawnTerrain<'a>(ReplicaTerrain<'a, Nobody>, &'a Replica);

impl Solids for DrawnTerrain<'_> {
    fn solid(&self, voxel: [i32; 3]) -> bool {
        self.0.solid(voxel)
    }
}

impl Ladders for DrawnTerrain<'_> {
    fn ladder(&self, voxel: [i32; 3]) -> Option<Facing> {
        self.0.ladder(voxel)
    }
}

impl facets::Ground for DrawnTerrain<'_> {
    fn chunk(&self, at: ChunkPos) -> Option<&facets::ChunkGround> {
        self.0.chunk(at)
    }
}

impl crate::remotes::RemoteTerrain for DrawnTerrain<'_> {
    fn walk_limit(&self) -> Option<mork_core::movement::facets::Limit> {
        self.1.walk_limit()
    }

    fn drawn_chunk(&self, at: ChunkPos) -> Option<&facets::ChunkGround> {
        self.1.drawn_chunk_ground(at)
    }
}

/// The world held around the others, while one is: what a climber's ladder is read from and
/// falling or walking remote bodies are drawn against (`Actors::follow`, `Actors::pump`).
fn drawn_world<'a>(replica: Option<&'a Replica>, content: Option<&'static MorkContent>) -> Option<DrawnTerrain<'a>> {
    let (replica, content) = replica.filter(|replica| !replica.is_ending()).zip(content)?;
    Some(DrawnTerrain(ReplicaTerrain::new(replica, &content.blocks, &Nobody), replica))
}

/// Own strikes at plants the server has not answered yet, which name no plant when it does
/// (`DESIGN-obstacles.md` §3). The oldest gives way: an answer this late is told by the cracks too.
const IN_FLIGHT_PLANT_STRIKES: usize = 32;

struct PlantStrikes {
    sent: [Option<(u32, PlantId)>; IN_FLIGHT_PLANT_STRIKES],
    next: usize,
}

impl PlantStrikes {
    const fn new() -> Self {
        Self { sent: [None; IN_FLIGHT_PLANT_STRIKES], next: 0 }
    }

    fn clear(&mut self) {
        *self = Self::new();
    }

    fn record_sent(&mut self, seq: u32, id: PlantId) {
        self.sent[self.next] = Some((seq, id));
        self.next = (self.next + 1) % IN_FLIGHT_PLANT_STRIKES;
    }

    fn take(&mut self, seq: u32) -> Option<PlantId> {
        self.sent.iter_mut().find_map(|slot| slot.take_if(|(sent, _)| *sent == seq)).map(|(_, id)| id)
    }

    fn drop_range(&mut self, first: u32, last: u32) {
        for slot in &mut self.sent {
            slot.take_if(|(seq, _)| (first..=last).contains(seq));
        }
    }
}

/// The API thread's side of the core.
pub struct CoreApi {
    shared: &'static Shared,
    pool: &'static Pool,
    /// The pool's place in the block, as `init` derived it from the block's own pointer: the
    /// one pointer that may drop it.
    pool_at: NonNull<Pool>,
    workers: Vec<std::thread::JoinHandle<()>>,
    replica: Option<Replica>,
    runtime: Option<Runtime>,
    link: Option<Arc<LinkCounters>>,
    view: MorkView,
    /// The last plan for the announced server and the held content, which `begin_planned` sizes its session by.
    planned: Option<MorkSessionPlan>,
    /// Why the last plan found nothing that fits, which `decline_join_for_view_distance` logs and tells the server.
    unfit: Option<DeclineDetails>,
    actors: Actors,
    /// The sequence number of the last input sent, which the server applies in order.
    input_seq: u32,
    /// What the actors frames told of the player's own actor and its inputs, staged until its actor is heard.
    own: Own,
    /// When the player's inputs are stamped for, and the pose it is shown at.
    walking: Walking,
    /// What the visit's walk and predicted builds came to, observed on open-world pumps and walks.
    walk_report: WalkReport,
    /// The newest word of the server on the player's own actor heard since the pump began, which the pose it is
    /// shown at is made from.
    own_word: Option<(ActorsHeader, ActorState)>,
    /// The player's own actor as the server last told it, which the aim falls back to.
    own_told: ActorState,
    /// Where the newest word of the server holds the player, exactly: what is shown where no replay is, which a
    /// session's end returns to (`MorkPlayer::position`).
    held_position: MorkPosition,
    /// Whether a newly seen pending refusal fenced the predictor during the current pump's events.
    outcome_fenced: bool,
    /// Actors of a frame let go (`Frame::Superseded`) that are yet to arrive, and are let go too.
    skipping: u8,
    /// The actors the server has told, which a build of the player's is judged among (zero heap per tick).
    told: Option<Told<'static>>,
    /// How many ticks a told actor may go unheard before it is let go (`Message::Welcome`).
    expiry_ticks: u8,
    /// The longest run a ramp has, in cells (`Message::Welcome`), which a session's replica is made with.
    ramp_cap: u8,
    /// The version of the told set the light slots were last reconciled against (`Told::shown_times`); none until the
    /// session's first.
    lit_times: Option<u64>,
    /// The same, for the actors drawn (`follow_told`).
    drawn_times: Option<u64>,
    /// The session's now, which the view's `clock_tick` shows, and the game time at the server's
    /// tick 0, from its welcome: with the content's day, the sky.
    clock: Clock,
    game_time_at_start_ms: u64,
    timings: &'static Timings,
    pump: MorkPumpLimits,
    /// Where the player's profiles go, and how many are kept there.
    profiles: Profiles,
    /// The player's choice of view, what it is chosen from and the file of their folder that keeps it.
    kept_view: KeptView,
    /// What a join of the last planned server would make of each view distance offered.
    verdicts: Verdicts,
    /// The view distance the last session opened was sized for.
    session_view: Option<ExtentContent>,
    /// The player's known servers, until shutdown releases them with the rest of the heap.
    pins: Option<Arc<Pins>>,
    /// The content cache, every content load's source, until shutdown releases it as it does the pins.
    cache: Option<ContentCache>,
    /// The key of the server of the join's content stage, since it was reached: the one server whose
    /// cache entries a content load may read besides `install`; none before a join reaches one.
    server: Option<Fingerprint>,
    /// What `decline_join` logs and sends: what the join's last content call, if it failed, would log
    /// and tell the server, its client folders taken out. A new join starts with nothing.
    kept_detail: DeclineDetails,
    /// The never-darker check, for a client started for checks.
    check: Option<Check>,
    /// Whether flashlight shading runs synchronously on the main thread (`MorkConfig::shade_in_step`).
    shade_in_step: bool,
    /// Camera origin of the last successful `pump_actors`, used if a deferred pose snapshot is
    /// refreshed from `pump_untimed` once a pinned snapshot frees up.
    last_actor_camera: MorkPosition,
    /// Standing plant currently under the player's crosshair, highlighted in `column_plants`.
    aimed_plant: Option<PlantId>,
    /// Own in-flight plant strikes and server-confirmed damage darken stages.
    plant_strikes: PlantStrikes,
}

/// The never-darker check's storage, laid in the process block at init, and the exponent of the
/// light curve it judges by (`MorkConfig::check_light_exponent`).
struct Check {
    storage: LightCheck<'static>,
    light_exponent: f32,
}

const _: () = assert!(align_of::<MorkCore>() == BLOCK_ALIGNMENT);

/// Where the frames' rows start in the process block: past the core, on a boundary they are aligned
/// for.
const ROWS_AT: usize = size_of::<MorkCore>().next_multiple_of(BLOCK_ALIGNMENT);
const _: () = assert!(BLOCK_ALIGNMENT.is_multiple_of(align_of::<FrameRow>()));

pub fn footprint(config: &MorkConfig) -> Result<MorkFootprint, MorkResult> {
    conditions(config).ok_or(MorkResult::BadArgument)?;
    config.validate().map_err(|_| MorkResult::BadArgument)?;
    let scratch_bytes = config.worker_threads as usize * workers::scratch_bytes();
    Ok(MorkFootprint { bytes: scratch_at(config) + scratch_bytes, alignment: BLOCK_ALIGNMENT })
}

/// Where the never-darker check's storage starts in the process block: past the frames' rows.
fn check_at(config: &MorkConfig) -> usize {
    let rows = config.profiling.frames_kept as usize * size_of::<FrameRow>();
    (ROWS_AT + rows).next_multiple_of(BLOCK_ALIGNMENT)
}

/// Where the workers' scratch starts in the process block: past the check's storage, to the block's end.
fn scratch_at(config: &MorkConfig) -> usize {
    let check_bytes = if config.check_pixels > 0 { LightCheck::bytes(config.check_pixels) } else { 0 };
    check_at(config) + check_bytes
}

/// The link conditions the config asks for, clean ones included; `None` when they are out of range.
fn conditions(config: &MorkConfig) -> Option<LinkConditions> {
    let loss = f64::from(config.link_loss_permille) / 1000.0;
    LinkConditions::new(Duration::from_millis(u64::from(config.link_latency_ms)), loss, config.link_seed)
}

/// The crash log path, when the config names a usable one.
///
/// # Safety
/// `config.crash_log_path` must be null or a NUL-terminated string.
pub unsafe fn crash_log(config: &MorkConfig) -> Option<PathBuf> {
    if config.crash_log_path.is_null() {
        return None;
    }
    // SAFETY: non-null, and the caller promises a NUL-terminated string.
    let text = unsafe { CStr::from_ptr(config.crash_log_path) };
    text.to_str().ok().map(PathBuf::from)
}

/// The folder a config's string names; `None` for null or a string that is not UTF-8.
///
/// # Safety
/// `text` must be null or a NUL-terminated string.
unsafe fn folder_arg(text: *const c_char) -> Option<PathBuf> {
    if text.is_null() {
        return None;
    }
    // SAFETY: non-null, and the caller promises a NUL-terminated string.
    unsafe { CStr::from_ptr(text) }.to_str().ok().map(PathBuf::from)
}

/// The key a config vouches for: none for null, and `BadArgument` for text that is no key.
///
/// # Safety
/// `text` must be null or a NUL-terminated string.
unsafe fn vouched_arg(text: *const c_char) -> Result<Option<Fingerprint>, MorkResult> {
    if text.is_null() {
        return Ok(None);
    }
    // SAFETY: non-null, and the caller promises a NUL-terminated string.
    let text = unsafe { CStr::from_ptr(text) }.to_str().map_err(|_| MorkResult::BadArgument)?;
    Fingerprint::parse(text).map(Some).ok_or(MorkResult::BadArgument)
}

/// The player's key and pins, from the player's folder. A key that cannot be used is an error with
/// the reason, which names the file and says what the player can do about it.
fn player_key(folder: &Path) -> Result<(Credential, Pins), CallError> {
    let player = Credential::load_or_create(&folder.join(PLAYER_KEY))
        .map_err(|error| CallError { result: MorkResult::from(&error), why: error.to_string() })?;
    Ok((player, Pins::at(folder.join(KNOWN_SERVERS))))
}

/// Lays the light-check storage inside the process block when `config.check_pixels > 0`.
///
/// # Safety
/// `block` must hold a valid process block of at least `at_scratch` bytes aligned to
/// `BLOCK_ALIGNMENT`, and `at_scratch` must be `scratch_at(config)`.
unsafe fn lay_check(block: *mut u8, config: &MorkConfig, at_scratch: usize) -> Option<Check> {
    (config.check_pixels > 0).then(|| {
        let at = check_at(config);
        // SAFETY: caller guarantees `block` covers `at..at_scratch` at `BLOCK_ALIGNMENT`.
        let arena =
            unsafe { Arena::fill(block.add(at), at_scratch - at) }.expect("the block and its places are aligned");
        let storage = LightCheck::in_arena(&arena, config.check_pixels).expect("the footprint measured the check");
        Check { storage, light_exponent: config.check_light_exponent }
    })
}

/// Starts a core in `block`. Whether one core at a time may live in the process is the C API's
/// rule (`mork_core_init`); Rust tests run many.
///
/// # Safety
/// `block` must be valid for writes of `len` bytes and stay untouched by the caller until the
/// returned core is shut down; `config.player_dir` and `config.cache_dir` must be null or
/// NUL-terminated strings, and so must `config.trust_key` or be null.
pub unsafe fn init(block: *mut u8, len: usize, config: &MorkConfig) -> Result<NonNull<MorkCore>, CallError> {
    let needed = footprint(config)?.bytes;
    let conditions = conditions(config).ok_or(MorkResult::BadArgument)?;
    // SAFETY: the caller guarantees the config's string.
    let vouched = unsafe { vouched_arg(config.trust_key) }?;
    let core = NonNull::new(block).ok_or(MorkResult::BadBlock)?.cast::<MorkCore>();
    if len < needed || !(block as usize).is_multiple_of(BLOCK_ALIGNMENT) {
        return Err(MorkResult::BadBlock.into());
    }
    // SAFETY: the caller guarantees the config's string.
    let player_dir = unsafe { folder_arg(config.player_dir) }.ok_or(MorkResult::BadArgument)?;
    // Read first, so that a folder whose path is too long to keep it in is refused before anything is made.
    let kept_view = KeptView::load(&player_dir, config.view_offers)
        .map_err(|error| CallError { result: MorkResult::BadArgument, why: error.to_string() })?;
    let (player, pins) = player_key(&player_dir)?;
    let pins = Arc::new(pins);
    // SAFETY: the caller guarantees the config's string.
    let cache_dir = unsafe { folder_arg(config.cache_dir) }.ok_or(MorkResult::BadArgument)?;
    let cache = ContentCache::new(&cache_dir, config.content_cache_entries);
    let runtime = Builder::new_multi_thread()
        .worker_threads(config.net_threads as usize)
        .thread_name(NET_THREADS)
        .enable_all()
        .build()
        .map_err(|error| CallError { result: MorkResult::StartFailed, why: format!("starting network: {error}") })?;
    clock::start();
    let link = Arc::new(LinkCounters::default());
    let handle = runtime.handle().clone();
    let at = core.as_ptr();
    // SAFETY: the block is large enough and aligned, checked above. `shared` is written first,
    // in its place, because `api` refers to it, as it does to the pool and the timings, which are
    // made in their places too, the timings over the frames' rows past the core, which zeroed bytes
    // make empty, and the check's storage past them, and the workers' scratch past that; the block
    // outlives the runtime, which `shutdown` ends before the client frees it, the check, which lives
    // in the API beside it, and the workers, which `shutdown` joins.
    unsafe {
        block.write_bytes(0, needed);
        addr_of_mut!((*at).shared).write(Shared::new());
        addr_of_mut!((*at).pool).write(Pool::new());
        let shared: &'static Shared = &*addr_of!((*at).shared);
        let pool_at = NonNull::new_unchecked(addr_of_mut!((*at).pool));
        let pool: &'static Pool = &*pool_at.as_ptr();
        let at_scratch = scratch_at(config);
        let scratch =
            Arena::fill(block.add(at_scratch), needed - at_scratch).expect("the block and its places are aligned");
        let workers = match workers::start(config.worker_threads, pool, &shared.inbox, &scratch) {
            Ok(workers) => workers,
            Err(error) => {
                // Only these fields are live. All started workers have joined and the network task
                // has not started, so neither field is borrowed when the client gets the block back.
                std::ptr::drop_in_place(pool_at.as_ptr());
                std::ptr::drop_in_place(addr_of_mut!((*at).shared));
                return Err(CallError { result: MorkResult::StartFailed, why: format!("starting worker: {error}") });
            }
        };
        // The block is aligned to `BLOCK_ALIGNMENT`, and so is `ROWS_AT`, which a row's alignment divides.
        #[allow(clippy::cast_ptr_alignment)]
        let rows_at = block.add(ROWS_AT).cast::<FrameRow>();
        let rows = std::slice::from_raw_parts(rows_at, config.profiling.frames_kept as usize);
        Timings::init_in_place(addr_of_mut!((*at).timings), rows);
        let timings: &'static Timings = &*addr_of!((*at).timings);
        let check = lay_check(block, config, at_scratch);
        addr_of_mut!((*at).api).write(CoreApi {
            shared,
            pool,
            pool_at,
            workers,
            replica: None,
            runtime: Some(runtime),
            link: Some(link.clone()),
            view: MorkView::idle(0),
            planned: None,
            unfit: None,
            actors: Actors::new(Easing::new(config.remote_easing)),
            input_seq: 0,
            own: Own::default(),
            walking: Walking::new(config.input_lead_margin_ticks),
            walk_report: WalkReport::new(),
            own_word: None,
            own_told: ActorState::default(),
            held_position: MorkPosition::default(),
            outcome_fenced: false,
            skipping: 0,
            told: None,
            expiry_ticks: 0,
            ramp_cap: 0,
            lit_times: None,
            drawn_times: None,
            clock: Clock::default(),
            game_time_at_start_ms: 0,
            timings,
            pump: config.pump,
            profiles: Profiles::new(&player_dir, config.profiling.profiles_kept),
            verdicts: plan::unplanned(&config.view_offers),
            kept_view,
            session_view: None,
            pins: Some(pins.clone()),
            cache: Some(cache.clone()),
            server: None,
            kept_detail: DeclineDetails::alike(MorkDeclineDetail::NONE),
            check,
            shade_in_step: config.shade_in_step != 0,
            last_actor_camera: MorkPosition::default(),
            aimed_plant: None,
            plant_strikes: PlantStrikes::new(),
        });
        (*addr_of_mut!((*at).api)).show_view();
        handle.spawn(client::drive(
            shared,
            Link { counters: link, conditions: Some(conditions), player: Arc::new(player), pins, vouched, cache },
        ));
    }
    Ok(core)
}

impl CoreApi {
    /// The API side of a core, for the one thread that calls the API.
    ///
    /// # Safety
    /// `core` must be a live core from `init`, and no other reference to its API side may exist.
    pub unsafe fn of<'a>(core: NonNull<MorkCore>) -> &'a mut Self {
        // SAFETY: the caller guarantees the core is live and the borrow unique; only the `api`
        // field is borrowed, never the `shared` the runtime reads.
        unsafe { &mut *addr_of_mut!((*core.as_ptr()).api) }
    }

    /// The view of a core, borrowed for as long as the API thread leaves the core alone.
    ///
    /// # Safety
    /// `core` must be a live core from `init`, and no `&mut` to its API side may be in use.
    pub unsafe fn view_of<'a>(core: NonNull<MorkCore>) -> &'a MorkView {
        // SAFETY: the caller guarantees the core is live and unborrowed; nothing is written.
        unsafe { &*addr_of!((*core.as_ptr()).api.view) }
    }

    /// The held content of a core, borrowed until it is released; `None` while none is.
    ///
    /// # Safety
    /// As `view_of`.
    pub unsafe fn content_of(core: NonNull<MorkCore>) -> Option<&'static MorkContent> {
        // SAFETY: the caller guarantees the core is live and unborrowed; nothing is written.
        unsafe { &*addr_of!((*core.as_ptr()).api) }.content()
    }

    pub fn view(&self) -> &MorkView {
        &self.view
    }

    /// Ends the session if one is up and waits, a moment at most, for the server to have the
    /// goodbye, then stops the runtime. A goodbye already under way is waited for as well: the
    /// runtime must not be dropped in the middle of it. Afterwards nothing refers to the block but
    /// the client.
    pub fn shutdown(&mut self) {
        if self.runtime.is_none() {
            return;
        }
        if self.view.state == MorkConnState::Connected {
            // An error leaves the state as it was, and the wait below is then skipped.
            let _ = self.disconnect();
        }
        let deadline = Instant::now() + GOODBYE_PATIENCE;
        while self.view.state == MorkConnState::Closing && Instant::now() < deadline {
            std::thread::sleep(GOODBYE_POLL);
            self.pump();
        }
        // The one call that waits for the workers: after it every call is an error.
        self.end_session_and_wait();
        // The content block is the client's again once shutdown returns.
        self.actors = Actors::new(self.actors.easing());
        workers::stop_and_join(self.pool, std::mem::take(&mut self.workers));
        // SAFETY: the pool lives in the process block, which is freed without running drops, so
        // its heap parts are released here. The workers are joined and the session is over, so
        // nothing uses the pool again; `runtime` being taken below guards a second shutdown.
        unsafe { std::ptr::drop_in_place(self.pool_at.as_ptr()) };
        // Dropping the runtime waits for its threads, so no task outlives the block.
        drop(self.runtime.take());
        self.link = None;
        self.pins = None;
        self.cache = None;
        // The folder's path is on the heap; the default holds none.
        self.profiles = Profiles::default();
    }

    /// `spec` with the room for squares that the held content's map asks, as a planned spec has it: what a caller
    /// that sizes a session itself begins with.
    #[must_use]
    pub fn with_squares(&self, spec: MorkSessionSpec) -> MorkSessionSpec {
        spec.with_squares_of(self.actors.new_ground_map().as_deref())
    }

    /// What the block of a session of this size must be like. A session needs the content held, as
    /// its world reads the palette and worldgen from it, and a spec with actors its kinds, as their
    /// table is sized for them. The told set follows the world and the actors' table.
    pub fn session_footprint(
        &self,
        spec: &MorkSessionSpec,
        announcement: &MorkAnnouncement,
    ) -> Result<MorkFootprint, MorkResult> {
        let (_, bytes) = self.session_layout(spec, announcement)?;
        Ok(MorkFootprint { bytes, alignment: BLOCK_ALIGNMENT })
    }

    /// The session for the announced server that fits `limits`: its view distance, from what the held content offers,
    /// and its spec, kept for `begin_planned`. `BadState` without content, or before a server has announced itself;
    /// `OtherContent` for content other than it announced, before any limit is tried. What bound a plan that found
    /// nothing is kept for `decline_join_for_view_distance`.
    #[expect(clippy::result_large_err, reason = "`plan::plan`'s own result")]
    pub fn session_plan(
        &mut self,
        tuning: &MorkSessionTuning,
        limits: &MorkSessionLimits,
    ) -> Result<MorkSessionPlan, Unplanned> {
        if self.content().is_none() {
            return Err(Unplanned::Call(MorkResult::BadState));
        }
        if !matches!(self.view.state, MorkConnState::AwaitingContent | MorkConnState::Connected) {
            return Err(Unplanned::Call(MorkResult::BadState));
        }
        let announcement = &self.view.announcement;
        if self.content().is_none_or(|held| held.identity != announcement.content) {
            return Err(Unplanned::Call(MorkResult::OtherContent));
        }
        let (offers, choice) = (self.kept_view.offers(), self.kept_view.choice());
        let server = announcement.view_distance();
        // The plan is of the tuning alone; the map's room for squares is added to each spec it sizes.
        let footprint = |spec: &MorkSessionSpec| {
            self.session_footprint(&self.with_squares(*spec), announcement).map(|footprint| footprint.bytes)
        };
        let planned = plan::plan(offers, &choice, tuning, server, announcement.actors, limits, footprint)
            .map(|plan| MorkSessionPlan { spec: self.with_squares(plan.spec), ..plan });
        let verdicts = planned
            .is_ok()
            .then(|| plan::verdicts(offers, &choice, tuning, server, announcement.actors, limits, footprint));
        self.planned = planned.as_ref().ok().copied();
        self.unfit = match &planned {
            Err(Unplanned::NothingFits(_, why)) => Some(*why),
            _ => None,
        };
        if let Some(verdicts) = verdicts {
            self.verdicts = verdicts;
            self.show_view();
        }
        planned
    }

    /// Starts the session of the last plan in `block`, which shows its view distance as the one in use. `BadState`
    /// without a plan, and as `begin_session` answers.
    ///
    /// # Safety
    /// As `begin_session`'s.
    pub unsafe fn begin_planned(&mut self, block: *mut u8, len: usize) -> MorkResult {
        let Some(plan) = self.planned else {
            return MorkResult::BadState;
        };
        // SAFETY: from the caller.
        let begun = unsafe { self.begin_session(block, len, &plan.spec) };
        if begun == MorkResult::Ok {
            self.session_view =
                Some(ExtentContent { horizontal_m: plan.view.horizontal, vertical_m: plan.view.vertical });
            self.view.view_bound = plan.bound;
            self.show_view();
        }
        begun
    }

    /// Where the told set starts in a session block, and the block's bytes: past the world and the actors' table,
    /// to the end.
    fn session_layout(
        &self,
        spec: &MorkSessionSpec,
        announcement: &MorkAnnouncement,
    ) -> Result<(usize, usize), MorkResult> {
        let told_at = self.actors.session_footprint(spec, announcement)?;
        Ok((told_at, told_at + Told::footprint(announcement.actors as usize)))
    }

    /// Loads the shared content of `content_dir`, the client's own folder, through the one load and
    /// places it in the content cache as an `install` entry, replacing one of its identity: the
    /// content every load then reads by that identity. What the cache could not tidy is in `notes`.
    pub fn seed_content(&self, content_dir: &Path, notes: &mut CacheNotes) -> Result<MorkContentIdentity, CallError> {
        let cache = self.cache.as_ref().ok_or(MorkResult::BadState)?;
        let shared = SharedContent::load(content_dir)
            .map_err(|why| CallError { result: MorkResult::BadContent, why: why.to_string() })?;
        cache.place(ContentOrigin::Install, &shared, notes).map_err(|error| CallError {
            result: match error {
                CacheError::Unwritable(_) => MorkResult::CacheUnusable,
                CacheError::Missing(_) => MorkResult::BadContent,
            },
            why: error.to_string(),
        })
    }

    /// Where a load of the content `identity` reads from: the content cache, until shutdown, and
    /// `content_dir` for the client's own files. The one server whose entries it may read besides
    /// the client's own is the one the last join's content stage reached (DESIGN part 4, "Each
    /// server's content is kept apart").
    fn content_source<'a>(
        cache: Option<&'a ContentCache>,
        server: Option<Fingerprint>,
        identity: MorkContentIdentity,
        content_dir: &'a Path,
    ) -> Result<ContentSource<'a>, ContentFailure> {
        let cache = cache.ok_or_else(|| ContentFailure::of(MorkResult::BadState, "the core is shut down"))?;
        Ok(ContentSource { cache, identity, server, content_dir })
    }

    /// Keeps what the content call's failure would log and tell a server, for `decline_join`: its
    /// details, which name no folder of the client's (`ContentFailure`); a call that succeeded keeps nothing.
    fn keep_detail<T>(&mut self, outcome: Result<T, ContentFailure>) -> Result<T, ContentFailure> {
        self.kept_detail = match &outcome {
            Ok(_) => DeclineDetails::alike(MorkDeclineDetail::NONE),
            Err(failure) => DeclineDetails {
                logged: MorkDeclineDetail::of(format_args!("{}", failure.detail)),
                told: MorkDeclineDetail::of(format_args!("{}", failure.told)),
            },
        };
        outcome
    }

    /// What the content block must be like for the content `identity` in the content cache, with
    /// the client's own files in `content_dir`, and the unpacked assets in `assets_dir`, if given,
    /// as they are now, held to `allowance_bytes`.
    pub fn content_footprint(
        &mut self,
        identity: MorkContentIdentity,
        content_dir: &Path,
        assets_dir: Option<&Path>,
        allowance_bytes: u64,
        notes: &mut CacheNotes,
    ) -> Result<MorkFootprint, ContentFailure> {
        let measured = Self::content_source(self.cache.as_ref(), self.server, identity, content_dir)
            .and_then(|source| actors::content_footprint(&source, assets_dir, allowance_bytes, notes));
        let bytes = self.keep_detail(measured)?;
        Ok(MorkFootprint { bytes, alignment: BLOCK_ALIGNMENT })
    }

    /// Loads the content into `block`, with its kinds when `assets_dir` is given; the failure says
    /// whether it is a reason to decline a join.
    ///
    /// # Safety
    /// `block` must be valid for `len` bytes and stay untouched by the client until
    /// `release_content` has succeeded or `shutdown` has returned.
    pub unsafe fn load_content(
        &mut self,
        block: *mut u8,
        len: usize,
        identity: MorkContentIdentity,
        content_dir: &Path,
        assets_dir: Option<&Path>,
        notes: &mut CacheNotes,
    ) -> Result<(), ContentFailure> {
        let loaded = match Self::content_source(self.cache.as_ref(), self.server, identity, content_dir) {
            // SAFETY: from the caller.
            Ok(source) => unsafe { self.actors.load_content(block, len, &source, assets_dir, notes) },
            Err(failure) => Err(failure),
        };
        self.keep_detail(loaded)
    }

    /// Gives the content block back, by the lifetime rule `mork_core_content_release` states: an
    /// error while any session is open or ending, as its world reads the palette and worldgen from
    /// the block. The net task reads nothing of it.
    pub fn release_content(&mut self) -> MorkResult {
        if self.replica.is_some() || self.view.session != MorkSessionState::Absent {
            return MorkResult::BadState;
        }
        self.actors.release_content();
        (self.planned, self.unfit) = (None, None);
        MorkResult::Ok
    }

    /// The held content, borrowed until it is released; `None` while none is.
    pub fn content(&self) -> Option<&'static MorkContent> {
        self.actors.content()
    }

    /// The held content's resolved map, if the content defines one.
    pub fn content_map(&self) -> Option<&Arc<mork_core::world::map::Map>> {
        self.actors.map()
    }

    /// The actors, while the core runs.
    pub fn actors(&mut self) -> Result<&mut Actors, MorkResult> {
        if self.runtime.is_none() {
            return Err(MorkResult::BadState);
        }
        Ok(&mut self.actors)
    }

    /// Scripts the crowd that stands, timed as the actors' script, then advances and composes the actors relative to
    /// `camera`, the player's own seen from `eye` when one is given, timed as the actors' pump on this
    /// thread's CPU. A pump is timed when it is done, as the actors' view counts it
    /// (`MorkActorsView::pumps`), and left uncounted when the system will not tell the CPU
    /// (`thread_cpu::since`).
    pub fn pump_actors(&mut self, dt: f32, camera: MorkPosition, eye: Option<MorkFirstPersonEye>) -> MorkResult {
        if self.runtime.is_none() {
            return MorkResult::BadState;
        }
        // What the pump refuses is refused before the crowd's clock moves.
        if !pump_arguments_valid(dt, camera, eye) {
            return MorkResult::BadArgument;
        }
        let scripting = thread_cpu::used();
        match self.actors.script_crowd(dt) {
            Ok(true) => {
                if let Some(took) = thread_cpu::since(scripting) {
                    self.timings.record_clients(MorkTiming::ActorsScript, took);
                }
            }
            Ok(false) => {}
            Err(error) => return error,
        }
        let started = thread_cpu::used();
        let replica = self.replica.as_ref();
        self.actors.light(|id, incarnation| replica.and_then(|replica| replica.actor_light(id, incarnation)));
        self.actors.placed_at(replica.map_or(0, Replica::placed_epoch));
        let terrain = drawn_world(replica, self.actors.content());
        let pumped = self.actors.pump(dt, camera, eye, terrain.as_ref());
        if pumped == MorkResult::Ok {
            self.last_actor_camera = camera;
            if let Some(replica) =
                self.replica.as_mut().filter(|replica| !replica.is_ending() && replica.has_live_beam())
                && let Some((table, rigs)) = self.actors.table_and_rigs()
            {
                replica.update_shade_poses(table, rigs, camera);
            }
        }
        if let (MorkResult::Ok, Some(took)) = (pumped, thread_cpu::since(started)) {
            self.timings.record_actors_pump(took);
        }
        pumped
    }

    /// Starts holding the world in `block`, for a connected client, sized from the announcement
    /// the view shows (`session_footprint` of that announcement is the size asked for).
    ///
    /// # Safety
    /// `block` must be valid for `len` bytes and stay untouched by the client until the view's
    /// `session` shows `Absent` after `end_session`, or `shutdown` has returned.
    pub unsafe fn begin_session(&mut self, block: *mut u8, len: usize, spec: &MorkSessionSpec) -> MorkResult {
        if self.runtime.is_none() || self.view.state != MorkConnState::Connected || self.replica.is_some() {
            return MorkResult::BadState;
        }
        // The session is the world the server announced, which the view holds.
        let announcement = self.view.announcement;
        let fits = self.actors.check_session(len, spec, &announcement);
        if fits != MorkResult::Ok {
            return fits;
        }
        // The room for squares is the map's to say: less would end the program as a square is made.
        if *spec != self.with_squares(*spec) {
            return MorkResult::BadArgument;
        }
        let (told_at, needed) = match self.session_layout(spec, &announcement) {
            Ok(layout) => layout,
            Err(error) => return error,
        };
        if len < needed {
            return MorkResult::BadBlock;
        }
        let shade = match self.actors.shade_sizing(spec, &announcement) {
            Ok(shade) => shade,
            Err(error) => return error,
        };
        let content = self.actors.content().expect("`check_session` accepted the spec, which needs the content");
        // SAFETY: from the caller.
        let session =
            match unsafe { Session::init_with_shade(block, len, spec, shade, &content.blocks, &content.worldgen) } {
                Ok(session) => session,
                Err(InitError::BadSpec) => return MorkResult::BadArgument,
                Err(InitError::BadBlock) => return MorkResult::BadBlock,
            };
        // SAFETY: the one handle for this session; the block outlives it by the caller's promise.
        let api = unsafe { ApiSide::new(session) };
        // SAFETY: the session is live and stays so until the view shows `Absent`, which `finish_session` brings about once the workers are quiet.
        self.pool.attach(unsafe { session.as_ref() });
        if let Some(rules) = self.actors.plants().filter(|_| content.worldgen.is_faceted()) {
            self.pool.attach_plants(Arc::clone(rules));
        }
        let edits_shown = self.timings.edits_shown();
        let welcomed = Welcomed { terrain_seed: self.view.terrain_seed, ramp_cap: self.ramp_cap };
        let shade_mode = if self.shade_in_step { ShadeMode::InStep } else { ShadeMode::Workers };
        let mut replica = Replica::new(self.shared, self.pool, api, welcomed, spec, self.pump, edits_shown, shade_mode);
        if let Some(map) = self.actors.new_ground_map() {
            replica.attach_map(map, self.actors.trim());
        }
        self.replica = Some(replica);
        // SAFETY: from the caller; `check_session` accepted the block.
        unsafe { self.actors.begin_session(block, len, spec, &announcement, self.view.server_tick_hz) };
        self.view.strike_interval_ticks = self.actors.strike_interval_ticks(self.view.server_tick_hz);
        // SAFETY: from the caller; `told_at` is inside the block, at the block alignment, past what the world and the
        // actors' table take.
        let arena = unsafe { Arena::fill(block.add(told_at), len - told_at) }.expect("a block at the block alignment");
        self.told = Some(Told::new(&arena, announcement.actors as usize).expect("the footprint measured the told set"));
        self.restart_told();
        self.lit_times = None;
        self.drawn_times = None;
        self.aimed_plant = None;
        self.plant_strikes.clear();
        self.walking.begin_world(spec.predicted_builds, &content.blocks);
        self.view.session = MorkSessionState::Open;
        MorkResult::Ok
    }

    /// Starts giving the session's block back, and returns at once: the workers cancel what they
    /// hold within a job. The view's `session` shows `Ending` until they are done with the block,
    /// and `Absent` once the client may take it back (D-AHGQ7ATNXARUGNTS).
    pub fn end_session(&mut self) {
        // Only this thread touches the actors' table, so it is let go at once.
        self.actors.end_session();
        self.last_actor_camera = MorkPosition::default();
        self.aimed_plant = None;
        self.plant_strikes.clear();
        self.told = None;
        self.walking.end_world();
        self.own_word = None;
        self.outcome_fenced = false;
        self.view.player.position = self.held_position;
        if let Some(replica) = &mut self.replica {
            replica.begin_end();
            self.view.session = MorkSessionState::Ending;
        }
    }

    /// Ends the session's work and waits for it; for the one caller that cannot go on pumping.
    fn end_session_and_wait(&mut self) {
        self.end_session();
        while self.replica.is_some() {
            self.finish_session();
            std::thread::sleep(GOODBYE_POLL);
        }
    }

    /// Completes a session's end once the workers are done with its block.
    fn finish_session(&mut self) {
        if self.replica.as_mut().is_some_and(|replica| replica.is_ending() && replica.finish_end()) {
            self.replica = None;
            self.pool.detach();
            self.view.session = MorkSessionState::Absent;
        }
    }

    /// Asks for the chunk and its edits.
    pub fn want_chunk(&mut self, pos: ChunkPos) -> MorkResult {
        let Some(replica) = self.replica.as_mut().filter(|replica| !replica.is_ending()) else {
            return MorkResult::BadState;
        };
        match replica.want(pos) {
            Ok(()) => MorkResult::Ok,
            Err(WantError::OutOfWorld) => MorkResult::BadArgument,
            Err(WantError::Full) => MorkResult::NoRoom,
            Err(WantError::QueueFull) => MorkResult::QueueFull,
            Err(WantError::OutsideView) => MorkResult::OutsideView,
        }
    }

    /// Lets the chunk go: the session's room for it is free, and the server follows it no longer.
    pub fn unwant_chunk(&mut self, pos: ChunkPos) -> MorkResult {
        let Some(replica) = self.replica.as_mut().filter(|replica| !replica.is_ending()) else {
            return MorkResult::BadState;
        };
        match replica.unwant(pos) {
            Ok(()) => {
                self.walking.leave_chunk(pos);
                MorkResult::Ok
            }
            Err(_) => MorkResult::QueueFull,
        }
    }

    /// Shows the player's choice and what it comes to in the view.
    fn show_view(&mut self) {
        let choice = self.kept_view.choice();
        let seen = choice.view_in(self.session_view.unwrap_or(choice.distance));
        self.view.view_distance_m = seen;
        self.view.view_chunks = seen.in_chunks();
        self.view.fog_start_m = choice.fog_start_m(seen.horizontal);
        self.view.session_view_m = self.session_view.map_or_else(MorkExtent::default, |view| MorkExtent {
            horizontal_m: view.horizontal_m,
            vertical_m: view.vertical_m,
        });
        let offers = self.kept_view.offers();
        self.view.choices = plan::choices(offers, &choice, &self.verdicts, self.session_view, &seen);
    }

    /// Takes the offer of `setting` at `index` as the player's choice, and looks as far as it has the session see:
    /// a view distance past the session's is taken, and seen once the client has rejoined. `BadState` without an
    /// open session; `BadArgument` for an index past the setting's list, and for a view distance that cannot be
    /// had; `NoRoom` as `look_from`.
    pub fn choose_view(&mut self, setting: MorkViewSetting, index: u32) -> MorkResult {
        let Some(replica) = self.replica.as_ref().filter(|replica| !replica.is_ending()) else {
            return MorkResult::BadState;
        };
        let centre = replica.looks_from();
        let index = index as usize;
        let had = setting != MorkViewSetting::Distance
            || self.verdicts.get(index).is_some_and(|&(_, bound)| bound == MorkViewBound::Nothing);
        let choice = self.kept_view.choice().choosing(self.kept_view.offers(), setting, index);
        let Some(choice) = choice.filter(|_| had) else {
            return MorkResult::BadArgument;
        };
        self.kept_view.choose(choice);
        self.show_view();
        centre.map_or(MorkResult::Ok, |centre| self.look_in_use(centre))
    }

    /// Writes the player's choice of view to their folder when it is not what the file there holds: true once
    /// written. A write that fails says to `why` which file and the system's reason. No heap is used, as this
    /// is called in play.
    pub fn keep_view_settings(&mut self, why: &mut ViewSaid) -> Result<bool, MorkResult> {
        self.kept_view.keep().map_err(|error| {
            self.kept_view.say_unwritten(&error, why).expect("a fixed text takes any text");
            MorkResult::ViewSettingsUnwritten
        })
    }

    /// Why the player's view settings file could not be read at init, naming it; empty when it could.
    pub fn view_settings_fault(&self) -> &str {
        self.kept_view.fault()
    }

    /// Says where the client looks from; it sees the view distance in use from there.
    pub fn look_in_use(&mut self, centre: ChunkPos) -> MorkResult {
        self.look_from(centre, self.view.view_chunks)
    }

    /// Says where the client looks from and how far it sees; the chunks it holds follow, a part
    /// of the way each pump. The C API's caller states no view distance (`look_in_use`); tests and tools do.
    pub fn look_from(&mut self, centre: ChunkPos, view_distance: MorkViewDistance) -> MorkResult {
        let Some(replica) = self.replica.as_mut().filter(|replica| !replica.is_ending()) else {
            return MorkResult::BadState;
        };
        match replica.look_from(centre, view_distance) {
            Ok(()) => MorkResult::Ok,
            Err(TooWide) => MorkResult::NoRoom,
        }
    }

    /// Tells the server what the player wants for `tick`, and returns the input's sequence number,
    /// by which the view's player says what became of it.
    /// `hand` is the kit slot the player takes into the hand as that tick begins, if it chooses one;
    /// a slot past the world's kit is a `BadArgument`.
    /// `build` is the block the player breaks or places as that tick begins, if it does: when an
    /// unfenced replay cursor is live, the player's own strike follows the first judgement in
    /// replay (playing on landed or unjudged, suppressed on predicted denial); otherwise it plays
    /// from send. Placing a block this world's players cannot place is a `BadArgument`.
    /// `mode` is the movement mode the player asks to move in from that tick on, if it chooses one,
    /// which the server grants or denies (the view's `mode_admissions` say which it will).
    pub fn send_input(
        &mut self,
        tick: u64,
        input: MoveInput,
        hand: Option<u8>,
        build: Option<Build>,
        mode: Option<MorkMovementMode>,
    ) -> Result<u32, MorkResult> {
        self.check_controls(hand, build)?;
        self.enqueue(tick, input, hand, build, mode)
    }

    /// What the player wants for the next input, judged by the held content and the placement, before anything is spent
    /// on it. A placing and a hand are judged by the held content, which connect needed and the client may since have
    /// let go. The server drops what is made for a generation before the one it told, and the player's controls are of a
    /// place it has left, until its own actor of the new generation is heard.
    fn check_controls(&self, hand: Option<u8>, build: Option<Build>) -> Result<(), MorkResult> {
        let content = self.actors.content().filter(|_| self.view.state == MorkConnState::Connected);
        let content = content.ok_or(MorkResult::BadState)?;
        if let Some(Build::Place { block, .. }) = build
            && !build::may_place(&content.blocks, block, content.worldgen.is_faceted())
        {
            return Err(MorkResult::BadArgument);
        }
        if hand.is_some_and(|slot| slot >= content.kit_slots) {
            return Err(MorkResult::BadArgument);
        }
        if self.own.barred() {
            return Err(MorkResult::BadState);
        }
        Ok(())
    }

    /// The player's walk for this frame: whether an input goes (the core stamps it, one attempt for each tick the
    /// client hears, and replays what it has sent so that the player is shown where the server will say it stands),
    /// and which. Not an error while no world is held yet, which nothing is stamped for, nor when the attempt is
    /// spent: the controls are the caller's to hold and offer with the next.
    pub fn walk(&mut self, controls: Controls) -> Result<MorkWalked, MorkResult> {
        let Controls { input, hand, build, mode } = controls;
        self.check_controls(hand, build)?;
        if self.view.player.tick == 0 {
            return Err(MorkResult::BadState);
        }
        if self.replica.as_ref().is_none_or(Replica::is_ending) {
            return Ok(MorkWalked::skipped());
        }
        let (clock, allowed, tick_hz) = (self.view.clock_tick, self.view.input_lead_ticks, self.view.server_tick_hz);
        let Stamp::At(tick) = self.walking.claim(clock, allowed, tick_hz, self.shared.rtt_ns()) else {
            return Ok(MorkWalked::skipped());
        };
        let seq = match self.enqueue(tick, input, hand, build, mode) {
            Ok(seq) => seq,
            Err(MorkResult::QueueFull) => return Ok(MorkWalked { outcome: MorkWalkOutcome::Full, seq: 0, tick }),
            Err(error) => return Err(error),
        };
        let content = self.actors.content().expect("a connected player holds its content");
        let replica = self.replica.as_ref().expect("checked above");
        let rules = self.walking.rules(&content.habitus, tick_hz);
        let bystanders = Bystanders::of(self.told.as_ref(), &content.habitus, self.view.player_actor);
        let terrain =
            ReplicaTerrain::with_plants(replica, &content.blocks, &bystanders, self.actors.plants().map(Arc::as_ref));
        let showing = rules.and_then(|rules| self.walking.extend(tick, &rules, &terrain));
        if let Some((strike_seq, kind)) = self.walking.take_strike() {
            self.actors.start_own_action(kind, strike_seq);
        }
        if let Some(showing) = showing {
            self.show(&showing);
        }
        self.sync_overlays();
        self.view.prediction = self.walking.prediction(self.shared.rtt_ns());
        self.walk_report.observe(self.view.state, self.view.session, &self.view.player, &self.view.prediction);
        Ok(MorkWalked { outcome: MorkWalkOutcome::Sent, seq, tick })
    }

    /// Queues the input for the server, its sequence number the next, and starts the own strike if
    /// the build is untracked or immediately judged unjudged.
    fn enqueue(
        &mut self,
        tick: u64,
        input: MoveInput,
        hand: Option<u8>,
        build: Option<Build>,
        mode: Option<MorkMovementMode>,
    ) -> Result<u32, MorkResult> {
        let seq = self.input_seq.wrapping_add(1).max(1);
        let placement = self.own.placement();
        if !self.shared.send_input(QueuedInput { seq, placement, tick, input, hand, build, mode }) {
            return Err(MorkResult::QueueFull);
        }
        self.input_seq = seq;
        if let Some(Build::StrikePlant { plant, .. }) = build {
            self.plant_strikes.record_sent(seq, plant);
        }
        // Only a held world is predicted over, and only a heard word rebased over it retires an input: with none, the
        // ring would fill and fence for nothing. A world held later starts its ring at its first input.
        if self.replica.as_ref().is_some_and(|replica| !replica.is_ending()) {
            self.walking.record(Sent { seq, stamp: tick, input, build });
            if let Some((strike_seq, kind)) = self.walking.take_strike() {
                self.actors.start_own_action(kind, strike_seq);
            }
        } else if let Some(build) = build {
            self.actors.start_own_action(build.kind(), seq);
        }
        Ok(seq)
    }

    /// What the player aims at looking along the look nearest `direction` from its eyes, from where
    /// the server will be told it stands at the horizon of its inputs (where the server last said it
    /// stands while that is what is shown), in the chunks held as the edits heard make them and the
    /// builds not yet settled make them: what it would break, and where it would place a block against
    /// it.
    pub fn aim(&mut self, direction: [f32; 3]) -> Result<Option<Aim>, MorkResult> {
        let look = Look::along(direction).ok_or(MorkResult::BadArgument)?;
        if self.replica.as_ref().is_none_or(Replica::is_ending) {
            return Err(MorkResult::BadState);
        }
        // Nowhere the server has said, or where it has since put the player somewhere else.
        if self.view.player.tick == 0 || self.own.barred() {
            if let Some(prev) = self.aimed_plant.take()
                && let Some(replica) = self.replica.as_mut().filter(|replica| !replica.is_ending())
            {
                replica.note_plant_column_dirty(prev.column);
            }
            return Err(MorkResult::BadState);
        }
        let aimed = {
            let replica = self.replica.as_ref().expect("checked above");
            // A session's replica needs the content held, and the content cannot be released under it.
            let content = self.actors.content().expect("a session holds its content");
            let bystanders = Bystanders::of(self.told.as_ref(), &content.habitus, self.view.player_actor);
            let terrain = ReplicaTerrain::with_plants(
                replica,
                &content.blocks,
                &bystanders,
                self.actors.plants().map(Arc::as_ref),
            );
            self.walking.aim(&content.habitus, look, &self.own_told, &terrain)
        };
        let next_plant = aimed.and_then(|hit| hit.plant);
        if next_plant != self.aimed_plant {
            let prev = self.aimed_plant;
            self.aimed_plant = next_plant;
            if let Some(replica) = self.replica.as_mut().filter(|replica| !replica.is_ending()) {
                if let Some(prev) = prev {
                    replica.note_plant_column_dirty(prev.column);
                }
                if let Some(next) = next_plant {
                    replica.note_plant_column_dirty(next.column);
                }
            }
        }
        Ok(aimed)
    }

    /// The mesh pages to copy and the live ones by sector, until the next pump.
    pub fn terrain(&mut self) -> Result<MorkTerrain, MorkResult> {
        let replica = self.replica.as_mut().filter(|replica| !replica.is_ending()).ok_or(MorkResult::BadState)?;
        let (page_count, (headers, pages)) = (replica.page_count(), replica.page_regions());
        let view = replica.pages();
        // Each count is at most the session's pages or chunks held, both u32.
        let count = |count: usize| u32::try_from(count).expect("the session's capacities are u32");
        Ok(MorkTerrain {
            page_count,
            page_headers: headers.cast::<i32>(),
            pages: pages.cast::<u32>(),
            dirty: view.dirty.as_ptr(),
            dirty_count: count(view.dirty.len()),
            sectors: view.sectors.as_ptr(),
            sector_count: count(view.sectors.len()),
            next_live: view.next_live.as_ptr(),
            live_count: count(view.live_count),
        })
    }

    /// Judges a check run's picture of `frame` (D-XDQ52J3CWCCNGQVL): `BadArgument` for a core
    /// started without the check's storage or samples it cannot read, `BadState` while no connected
    /// session's world is held.
    pub fn check_light(
        &mut self,
        frame: &MorkLightFrame,
        samples: &[MorkLightSample],
    ) -> Result<MorkLightCheck, MorkResult> {
        let Check { storage, light_exponent } = self.check.as_mut().ok_or(MorkResult::BadArgument)?;
        let connected = self.view.state == MorkConnState::Connected && self.view.server_tick_hz > 0;
        let replica = self.replica.as_ref().filter(|replica| connected && !replica.is_ending());
        let (Some(replica), Some(day)) = (replica, self.actors.day()) else { return Err(MorkResult::BadState) };
        let time = day.time(self.game_time_at_start_ms, self.view.server_tick_hz, frame.clock_tick);
        let sky = day.sky(time.ms_of_day).sim_levels();
        replica.check_light(storage, frame, samples, sky, *light_exponent).map_err(|BadSamples| MorkResult::BadArgument)
    }

    /// The light slots, until the next pump.
    pub fn light_slots(&self) -> Result<MorkLightSlots, MorkResult> {
        let replica = self.replica.as_ref().filter(|replica| !replica.is_ending()).ok_or(MorkResult::BadState)?;
        Ok(MorkLightSlots::of(replica))
    }

    /// The beams, until the next pump.
    pub fn beams(&self) -> Result<MorkBeams, MorkResult> {
        let replica = self.replica.as_ref().filter(|replica| !replica.is_ending()).ok_or(MorkResult::BadState)?;
        Ok(MorkBeams::of(replica))
    }

    /// How many of the crowd, or with no crowd of the server's actors but the players, drawn nearest a published
    /// beam lights, and how many of those `submitted` has not (`Actors::near_crowd_lit`).
    pub fn near_crowd_beamed(&self, camera: &MorkPosition, submitted: &[u32]) -> Result<(u32, u32), MorkResult> {
        let replica = self.replica.as_ref().filter(|replica| !replica.is_ending()).ok_or(MorkResult::BadState)?;
        Ok(self.actors.near_crowd_lit(camera, |at| replica.beam_lit(at), submitted))
    }

    /// How many of the server's actors are drawn within `metres` of the player's own (`Actors::told_near_own`).
    pub fn told_near_own(&self, metres: f32) -> Result<u32, MorkResult> {
        self.replica.as_ref().filter(|replica| !replica.is_ending()).ok_or(MorkResult::BadState)?;
        Ok(self.actors.told_near_own(metres))
    }

    /// How many of the server's actors but the players the last pump carried over the ground (`Actors::told_carried`).
    pub fn told_carried(&self) -> Result<u32, MorkResult> {
        self.replica.as_ref().filter(|replica| !replica.is_ending()).ok_or(MorkResult::BadState)?;
        Ok(self.actors.told_carried())
    }

    /// Packs the published flashlight-shading records for the `boxes.len()` drawn rows of the
    /// actors' table into `words`, returning `(words_used, actors_walked)`: `(0, 0)` while no
    /// session's world or actors' table is held, when `boxes` is empty, or when no beam is live.
    pub fn actor_shades(
        &self,
        camera: &MorkPosition,
        boxes: &[MorkBounds],
        submitted: &[u32],
        words: &mut [u32],
    ) -> Result<(u32, u32), MorkResult> {
        if boxes.len() != submitted.len() {
            return Err(MorkResult::BadArgument);
        }
        let Some(replica) = self.replica.as_ref().filter(|replica| !replica.is_ending()) else {
            return Ok((0, 0));
        };
        let Some(table) = self.actors.table() else {
            return Ok((0, 0));
        };
        let rows = boxes.len();
        if rows == 0 {
            return Ok((0, 0));
        }
        let view = table.view();
        if rows > view.rows as usize {
            return Err(MorkResult::BadArgument);
        }
        let input = ShadePackInput {
            camera,
            handles: &table.row_handles()[..rows],
            bounds: boxes,
            placements: Some(&table.placements()[..rows]),
            submitted,
            drawn_pump: table.pumps(),
        };
        replica.pack_shades(&input, words).map_err(|ShadeBufferTooSmall| MorkResult::NoRoom)
    }

    /// The client has copied the light slots' changes through `through`.
    pub fn light_slots_taken(&mut self, through: u64) -> MorkResult {
        match self
            .replica
            .as_mut()
            .filter(|replica| !replica.is_ending())
            .map(|replica| replica.light_slots_taken(through))
        {
            Some(true) => MorkResult::Ok,
            Some(false) => MorkResult::BadArgument,
            None => MorkResult::BadState,
        }
    }

    /// Fills `grids` with the cracks to draw.
    pub fn crack_grids(&self, grids: &mut MorkCrackGrids) -> MorkResult {
        match self.replica.as_ref().filter(|replica| !replica.is_ending()) {
            Some(replica) => {
                grids.fill_from(replica, self.walking.builds());
                MorkResult::Ok
            }
            None => MorkResult::BadState,
        }
    }

    /// Takes `cracks` into the client's table as if the server had told them now, each of the chunk
    /// as held, and none of a chunk not held: how a measurement or a shot has its cracks, the wire
    /// not being what it looks at. They go unheard of as any other does. A stage outside 1 to
    /// `MORK_CRACK_STAGES` in any of them is `MorkResult::BadArgument`, and none is taken.
    pub fn show_cracks(&mut self, cracks: &[MorkCrack]) -> MorkResult {
        if cracks.iter().any(|crack| !(1..=MORK_CRACK_STAGES).contains(&usize::from(crack.stage))) {
            return MorkResult::BadArgument;
        }
        let Some(replica) = self.replica.as_ref().filter(|replica| !replica.is_ending()) else {
            return MorkResult::BadState;
        };
        let mut words = [None; MORK_CRACKS_SHOWN];
        for (word, crack) in words.iter_mut().zip(cracks) {
            let [x, y, z] = crack.voxel;
            let at = VoxelPos::new(x, y, z);
            *word = replica
                .chunk(at.chunk())
                .map(|held| DamageWord::Block(CrackWord { at, stage: crack.stage, version: held.state.version }));
        }
        let told = AsOf::end_of(self.view.last_server_tick);
        for word in words.into_iter().flatten() {
            self.take_damage(word, told);
        }
        MorkResult::Ok
    }

    /// Takes the damage of `plants` as `show_cracks` takes cracks, and none of a column not followed. A
    /// stage outside 1 to `MORK_CRACK_STAGES`, a side past `MORK_PLANT_SIDES` or a cell past
    /// `MORK_COLUMN_PLANTS` in any of them is `MorkResult::BadArgument`, and none is taken.
    pub fn show_struck_plants(&mut self, plants: &[MorkStruckPlant]) -> MorkResult {
        let sound = |plant: &MorkStruckPlant| {
            (1..=MORK_CRACK_STAGES).contains(&usize::from(plant.stage))
                && usize::from(plant.side) < MORK_PLANT_SIDES
                && usize::from(plant.cell) < MORK_COLUMN_PLANTS
        };
        if !plants.iter().all(sound) {
            return MorkResult::BadArgument;
        }
        if self.replica.as_ref().is_none_or(Replica::is_ending) {
            return MorkResult::BadState;
        }
        let told = AsOf::end_of(self.view.last_server_tick);
        for &MorkStruckPlant { cx, cz, cell, stage, side } in plants {
            let plant = PlantId::new(ColumnPos::new(cx, cz), cell);
            self.take_damage(DamageWord::Plant(PlantWord { plant, stage, side }), told);
        }
        MorkResult::Ok
    }

    /// Takes `word`, said as of `as_of`, into the client's table.
    fn take_damage(&mut self, word: DamageWord, as_of: AsOf) {
        let [x, y, z] = self.view.player.position.voxel();
        if let Some(replica) = self.replica.as_mut().filter(|replica| !replica.is_ending()) {
            replica.on_crack(as_of, word, VoxelPos::new(x, y, z));
        }
    }

    /// The client has copied the pages the last `terrain` named.
    pub fn terrain_taken(&mut self) -> MorkResult {
        match self.replica.as_mut().filter(|replica| !replica.is_ending()) {
            Some(replica) => {
                replica.pages_taken();
                MorkResult::Ok
            }
            None => MorkResult::BadState,
        }
    }

    /// Drops every `Tick` datagram from now on, or no more of them, as if each were lost: how a
    /// scripted client loses them alone, which the C API does not offer.
    #[cfg(feature = "test-inputs")]
    pub fn ignore_ticks(&self, ignore: bool) {
        self.shared.ignore_ticks(ignore);
    }

    /// Drops every `Actors` datagram from now on, or no more of them, so that a test of
    /// a client's walk loses the server's word and nothing else.
    #[cfg(feature = "test-inputs")]
    pub fn ignore_actors(&self, ignore: bool) {
        self.shared.ignore_actors(ignore);
    }

    /// Clears the replay counters and high-waters at the start of a measured or settled leg, keeping the ring and horizon intact.
    pub fn clear_prediction_counts(&mut self) {
        let replica = self.replica.as_mut().filter(|replica| !replica.is_ending());
        self.walking.clear_counts(replica);
        self.view.prediction = self.walking.prediction(self.shared.rtt_ns());
        self.walk_report.clear(self.view.state, self.view.session, &self.view.player, &self.view.prediction);
    }

    /// The highest `Actors` frame tick whose events are all queued in `Shared`, so a test can wait for a burst of
    /// frames to sit in the queue before one pump takes them.
    #[cfg(feature = "test-inputs")]
    pub fn actors_queued_tick(&self) -> u64 {
        self.shared.actors_queued_tick()
    }

    /// The actors told by the parts received from the server, each with the ticks since it was last told, and
    /// the newest tick of a part received whole.
    #[cfg(any(test, feature = "test-inputs"))]
    pub fn told_actors(&self) -> (u64, &[ToldActor]) {
        self.told.as_ref().map_or((0, &[]), Told::told)
    }

    /// Whether the told set is complete as of its newest tick, all four conditions of D-PLHL4VJV6T22U665: the one
    /// judgement placement reads (`Bystanders`), the kinds' included. False while no content is held.
    #[cfg(any(test, feature = "test-inputs"))]
    pub fn told_complete(&self) -> bool {
        let Some(content) = self.actors.content() else { return false };
        !Bystanders::of(self.told.as_ref(), &content.habitus, self.view.player_actor).told_incomplete()
    }

    /// The version of the chunk the mesh drawn of it is of, if one is.
    pub fn mesh_version(&self, pos: ChunkPos) -> Option<u32> {
        self.replica.as_ref().filter(|replica| !replica.is_ending())?.mesh_version(pos)
    }

    /// Whether the session's replica has nothing under way that would change what is drawn
    /// (`Replica::is_at_rest`); false with no session.
    #[cfg(feature = "test-inputs")]
    pub fn is_at_rest(&self) -> bool {
        self.replica.as_ref().is_some_and(|replica| !replica.is_ending() && replica.is_at_rest())
    }

    /// The faceted ground the chunk is drawn from, which is walked on too, for a test to hold to the voxels.
    #[cfg(feature = "test-inputs")]
    pub fn drawn_ground(&self, pos: ChunkPos) -> Option<&facets::ChunkGround> {
        self.replica.as_ref().filter(|replica| !replica.is_ending())?.drawn_chunk_ground(pos)
    }

    /// Test-only snapshot of the replica's drawn-terrain invariant counters; `None` with no session.
    #[cfg(feature = "test-inputs")]
    pub fn drawn_checks(&self) -> Option<DrawnChecks> {
        self.replica.as_ref().filter(|replica| !replica.is_ending()).map(Replica::drawn_checks)
    }

    /// The state of the column's heights as held, if the server has answered for it.
    pub fn column_state(&self, column: ColumnPos) -> Option<ColumnState> {
        self.replica.as_ref().filter(|replica| !replica.is_ending())?.column_state(column)
    }

    /// The chunk as held, valid until the next pump.
    pub fn chunk(&self, pos: ChunkPos) -> Result<ChunkView, MorkResult> {
        let replica = self.replica.as_ref().filter(|replica| !replica.is_ending()).ok_or(MorkResult::BadState)?;
        replica.chunk(pos).ok_or(MorkResult::NotHeld)
    }

    /// Standing trees and loose rocks in faceted chunk column `column`: writes up to
    /// `MORK_COLUMN_PLANTS` entries into `out` and returns `(count, ready)`. On non-faceted worlds
    /// returns `(0, true)`. When the column is not yet followed by the replica or its initial state
    /// has not yet arrived, or when no slot holds the owning map square yet (the pump makes it),
    /// returns `(0, false)`, without waiting. Zero allocation.
    pub fn column_plants(
        &self,
        column: ColumnPos,
        out: &mut [MorkPlantInstance; MORK_COLUMN_PLANTS],
    ) -> Result<(u32, bool), MorkResult> {
        let replica = self.replica.as_ref().filter(|replica| !replica.is_ending()).ok_or(MorkResult::BadState)?;
        let Some(content) = self.actors.content() else {
            return Err(MorkResult::BadState);
        };
        if !content.worldgen.is_faceted() {
            return Ok((0, true));
        }
        let Some(rules) = self.actors.plants() else {
            return Ok((0, true));
        };
        let Some(replica_mask) = replica.column_plant_mask(column) else {
            return Ok((0, false));
        };
        let mask = replica_mask | self.walking.predicted_plant_mask(column);
        let edge = i64::try_from(EDGE).expect("chunk edge fits i64");
        let sq = [(i64::from(column.x) * edge).div_euclid(SQUARE), (i64::from(column.z) * edge).div_euclid(SQUARE)];
        let planted = replica.read_square(sq, |built, source| {
            let col = ColumnPlants::of(&source.map, rules, built, source.seed, column, mask);
            let mut rises = [[0; 2]; CELLS_PER_COLUMN];
            for (id, plant) in col.iter(column).filter(|(id, _)| replica.plant_damage(*id).is_some()) {
                rises[usize::from(id.cell)] = plant_rise(&source.map, built.list, source.seed, &plant);
            }
            (col, rises)
        });
        let Some((col, rises)) = planted else {
            return Ok((0, false));
        };
        let mut count = 0usize;
        for (id, plant) in col.iter(column) {
            let kind = rules.kind(plant.kind);
            let damage = replica.plant_damage(id);
            out[count] = MorkPlantInstance {
                at_q: plant.at,
                height_q: plant.height,
                rise: rises[usize::from(id.cell)]
                    .map(|along| i32::try_from(along).expect("a facet of the map's heights")),
                look: plant.look,
                shape: kind.shape.index(),
                cell: id.cell,
                tree: u8::from(kind.tree),
                damage_stage: damage.map_or(0, |word| word.stage),
                damage_side: damage.map_or(0, |word| word.side),
                highlighted: u8::from(self.aimed_plant == Some(id)),
                glows: replica
                    .plant_glows(id, &plant, kind)
                    .0
                    .map(|glow| glow.map_or_else(MorkPlantGlow::default, |glow| MorkPlantGlow::of(glow, &plant))),
            };
            count += 1;
        }
        Ok((u32::try_from(count).expect("at most MORK_COLUMN_PLANTS"), true))
    }

    /// Drains chunk columns whose standing-plant removal mask changed since the last call into
    /// `out`, returning `(written, overflow)`. When `overflow` is true, the caller should reset its
    /// plant column cache rather than invalidating individual slots. On non-faceted worlds returns
    /// `(0, false)`.
    pub fn drain_dirty_plant_columns(&mut self, out: &mut [MorkColumnPos]) -> Result<(u32, bool), MorkResult> {
        let replica = self.replica.as_mut().filter(|replica| !replica.is_ending()).ok_or(MorkResult::BadState)?;
        let Some(content) = self.actors.content() else {
            return Err(MorkResult::BadState);
        };
        if !content.worldgen.is_faceted() {
            return Ok((0, false));
        }
        let mut raw = [ColumnPos::new(0, 0); 64];
        let cap = out.len().min(raw.len());
        let (written, overflow) = replica.drain_dirty_plant_columns(&mut raw[..cap]);
        for (dst, src) in out[..written].iter_mut().zip(&raw[..written]) {
            *dst = MorkColumnPos { cx: src.x, cz: src.z };
        }
        Ok((u32::try_from(written).expect("fits u32"), overflow))
    }

    /// How long the workers' jobs ran, and how long each took from its request to its completion.
    pub fn worker_timings(&self) -> (mork_core::metrics::Distribution, mork_core::metrics::Distribution) {
        self.pool.timings()
    }

    /// Whether no join, session or forgetting is under way, so that the runtime takes the next
    /// command that starts one. A session is released by the client's own request, never as a side
    /// effect of a call that can fail: the client ends it and waits for `Absent` before it connects
    /// again.
    fn between_sessions(&self) -> bool {
        self.runtime.is_some()
            && matches!(
                self.view.state,
                MorkConnState::Idle
                    | MorkConnState::Closed
                    | MorkConnState::Failed
                    | MorkConnState::Declined
                    | MorkConnState::Untrusted
                    | MorkConnState::Replaced
                    | MorkConnState::Forgotten
            )
            && self.view.session == MorkSessionState::Absent
    }

    /// Joins the server at `address`. It needs no content held: the join's content stage
    /// (`AwaitingContent`) waits for the client to hold the server's.
    pub fn connect(&mut self, address: SocketAddr) -> MorkResult {
        if !self.between_sessions() {
            return MorkResult::BadState;
        }
        // Before the command, so a tick of the new session can never be wiped by it.
        self.shared.reset_ticks();
        if !self.shared.send_command(Command::Connect { address }) {
            return MorkResult::QueueFull;
        }
        self.start_view(MorkConnState::Connecting);
        self.walk_report.reset();
        self.server = None;
        (self.planned, self.unfit) = (None, None);
        self.kept_detail = DeclineDetails::alike(MorkDeclineDetail::NONE);
        MorkResult::Ok
    }

    /// Whether the held content is what the join's content stage waits for: the announced identity,
    /// from `install` or from the server of the join.
    fn held_content_matches(&self) -> bool {
        let announced = self.view.announcement.content;
        self.actors.held().is_some_and(|(identity, origin)| {
            identity == announced
                && match origin {
                    ContentOrigin::Install => true,
                    ContentOrigin::Server(server) => Some(server) == self.server,
                }
        })
    }

    /// Answers `AwaitingContent` once the held content matches: asks the server for a seat, and
    /// the view shows `Connecting` until it welcomes the client or declines.
    pub fn join(&mut self) -> MorkResult {
        if self.runtime.is_none() || self.view.state != MorkConnState::AwaitingContent || !self.held_content_matches() {
            return MorkResult::BadState;
        }
        if !self.shared.send_command(Command::Join) {
            return MorkResult::QueueFull;
        }
        self.enter_state(MorkConnState::Connecting);
        self.view.held_content_matches = 0;
        MorkResult::Ok
    }

    /// Answers `AwaitingContent` with the load's failure: declines the join for `reason`, telling
    /// the server what the last failed content call kept (`keep_detail`); with no reason, gives the
    /// join up as a disconnect does.
    pub fn decline_join(&mut self, reason: Option<Decline>) -> MorkResult {
        if self.runtime.is_none() || self.view.state != MorkConnState::AwaitingContent {
            return MorkResult::BadState;
        }
        let Some(reason) = reason else {
            return self.disconnect();
        };
        let details = self.kept_detail;
        self.send_decline(reason, &details)
    }

    /// Sends the decline of a join that is `AwaitingContent`.
    fn send_decline(&mut self, reason: Decline, details: &DeclineDetails) -> MorkResult {
        self.shared.record_details(details);
        if !self.shared.send_command(Command::DeclineJoin(reason)) {
            return MorkResult::QueueFull;
        }
        self.enter_state(MorkConnState::Closing);
        self.view.held_content_matches = 0;
        MorkResult::Ok
    }

    /// Answers `AwaitingContent` after a plan that found no view distance that fits: declines the join for
    /// `NoViewDistanceFits`, telling the server what bound it. A `BadArgument` when the last plan found none such.
    pub fn decline_join_for_view_distance(&mut self) -> MorkResult {
        if self.runtime.is_none() || self.view.state != MorkConnState::AwaitingContent {
            return MorkResult::BadState;
        }
        let Some(why) = self.unfit else {
            return MorkResult::BadArgument;
        };
        self.send_decline(Decline::NoViewDistanceFits, &why)
    }

    /// Answers `AwaitingContent` for a server announcing more actor slots than the `most` this client draws: declines
    /// the join for `TooManyActors`, telling the server both counts, not what the last content call kept. A
    /// `BadArgument` when the announcement fits the most, or when the client draws none (`most` 0).
    pub fn decline_join_for_actors(&mut self, most: u32) -> MorkResult {
        if self.runtime.is_none() || self.view.state != MorkConnState::AwaitingContent {
            return MorkResult::BadState;
        }
        let announced = self.view.announcement.actors;
        if most == 0 || announced <= most {
            return MorkResult::BadArgument;
        }
        self.kept_detail = DeclineDetails::alike(MorkDeclineDetail::of(format_args!(
            "the actor slots: the server announces {announced}, this client draws at most {most}"
        )));
        self.decline_join(Some(Decline::TooManyActors))
    }

    /// Leaves the session in an orderly way; the view shows `Closed` once the server has the goodbye.
    /// A join still under way is given up, as a server may never answer it, and so is one that
    /// waits for the player to trust the server or for the client to hold the content.
    pub fn disconnect(&mut self) -> MorkResult {
        if self.runtime.is_none()
            || !matches!(
                self.view.state,
                MorkConnState::Connecting
                    | MorkConnState::Connected
                    | MorkConnState::Trusting
                    | MorkConnState::AwaitingContent
            )
        {
            return MorkResult::BadState;
        }
        if !self.shared.send_command(Command::Disconnect) {
            return MorkResult::QueueFull;
        }
        self.enter_state(MorkConnState::Closing);
        self.view.held_content_matches = 0;
        MorkResult::Ok
    }

    /// Answers the question of a `Trusting` view: a key trusted is pinned to the server's address
    /// and the join goes on, `Connecting`; one not trusted ends it, `Untrusted`.
    pub fn trust(&mut self, trusted: bool) -> MorkResult {
        if self.runtime.is_none() || self.view.state != MorkConnState::Trusting {
            return MorkResult::BadState;
        }
        if !self.shared.send_command(Command::Trust(trusted)) {
            return MorkResult::QueueFull;
        }
        self.enter_state(MorkConnState::Connecting);
        MorkResult::Ok
    }

    /// The player's known servers file, as the player's folder the core was given names it; none
    /// once the core is shut down.
    pub fn known_servers(&self) -> Option<&std::path::Path> {
        self.pins.as_deref().map(Pins::path)
    }

    /// Asks the runtime to forget the key pinned to `address`, so that the next join there is judged
    /// as on first use: the view is `Forgetting`, then `Forgotten`, or `Failed` with
    /// `MorkFailure::Pins`. An address with no key pinned has nothing to forget, which is no
    /// failure. Only between sessions, as a join, which judges the server by the pins, is.
    pub fn forget_server(&mut self, address: SocketAddr) -> MorkResult {
        if !self.between_sessions() {
            return MorkResult::BadState;
        }
        if !self.shared.send_command(Command::Forget(address)) {
            return MorkResult::QueueFull;
        }
        // The session before is over: its server, decline and key are no longer the view's.
        self.start_view(MorkConnState::Forgetting);
        MorkResult::Ok
    }

    /// Counts a duration the client measured, for the timing whose code it names. Only the
    /// client's own timings take one: the core measures the rest itself.
    pub fn record_timing(&self, code: u32, duration: Duration) -> MorkResult {
        if MorkTiming::from_code(code).is_some_and(|timing| self.timings.record_clients(timing, duration)) {
            MorkResult::Ok
        } else {
            MorkResult::BadArgument
        }
    }

    /// Forgets what every timing has counted, so that a measured window counts its own.
    pub fn clear_timings(&self) -> MorkResult {
        self.timings.clear(self.pool);
        MorkResult::Ok
    }

    /// What the timing whose code is given has counted so far.
    pub fn timing_summary(&self, code: u32) -> Result<MorkSummary, MorkResult> {
        let timing = MorkTiming::from_code(code).ok_or(MorkResult::BadArgument)?;
        Ok(self.timings.summary(timing, self.pool))
    }

    /// The line the reports print for the timing whose code is given, empty while it has counted
    /// nothing.
    pub fn timing_line(&self, code: u32) -> Result<MorkText, MorkResult> {
        let timing = MorkTiming::from_code(code).ok_or(MorkResult::BadArgument)?;
        let summary = self.timings.summary(timing, self.pool);
        Ok(if summary.count == 0 { MorkText::EMPTY } else { MorkText::written(TimingLine { timing, summary }) })
    }

    /// The visit's walk report (`walk moving: ...` and `walk stationary: ...`), formatted into `buf`.
    pub fn walk_report(&self, buf: &mut [u8]) -> Option<usize> {
        self.walk_report.format_walk(buf)
    }

    /// The visit's predicted-builds summary line (`builds predicted: ...`), formatted into `buf`.
    pub fn builds_report(&self, buf: &mut [u8]) -> Option<usize> {
        self.walk_report.format_builds(buf)
    }

    /// Begins a frame that began at `start_ns`: what is counted from here on is its row's.
    pub fn begin_frame(&self, start_ns: u64) -> MorkResult {
        self.timings.begin_frame(start_ns, self.pool);
        MorkResult::Ok
    }

    /// Keeps the process's resident bytes, as the client read them, in the frames' rows.
    pub fn note_resident(&self, bytes: u64) -> MorkResult {
        self.timings.note_resident(bytes);
        MorkResult::Ok
    }

    /// What each timing whose code is given counted over the frames of the recent window, into `out`
    /// by place, one walk of the window for all of them. Nothing is written when a code names no
    /// timing, there are more codes than timings, or `out` is not as long as `codes`.
    pub fn recent_frames(&self, codes: &[u32], window_ms: u32, out: &mut [MorkRecent]) -> MorkResult {
        let mut timings = [MorkTiming::Pump; MORK_TIMINGS];
        if codes.len() > timings.len() || codes.len() != out.len() {
            return MorkResult::BadArgument;
        }
        for (timing, code) in timings.iter_mut().zip(codes) {
            let Some(named) = MorkTiming::from_code(*code) else {
                return MorkResult::BadArgument;
            };
            *timing = named;
        }
        self.timings.recent(&timings[..codes.len()], window_ms, out);
        MorkResult::Ok
    }

    /// What the Rust heap counted over the frames of the recent window, and the resident bytes read in
    /// them.
    pub fn recent_heap(&self, window_ms: u32, out: &mut MorkRecentHeap) -> MorkResult {
        *out = self.timings.recent_heap(window_ms);
        MorkResult::Ok
    }

    /// When a profile taken now is taken, since the Unix epoch, and the file it goes to.
    pub fn profile_file(&self) -> (Duration, PathBuf) {
        let taken = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        (taken, self.profiles.path(taken))
    }

    /// Marks the frame under way as the one a profile is written in (`Timings::mark_capture`).
    pub fn mark_capture(&self) {
        self.timings.mark_capture();
    }

    /// What the profile taken at `taken` says, made by `cause` with `gpu` drawing, its figures
    /// `gpu_trail` frames late.
    pub fn profile(&self, cause: MorkProfileCause, gpu: &str, gpu_trail: u32, taken: Duration) -> String {
        let content = self.actors.held().map(|(identity, _)| identity);
        let view_distance_and_fog = ViewDistanceAndFog {
            view_distance_m: self.view.view_distance_m,
            fog_start_m: self.view.fog_start_m,
            session_view_m: self.view.session_view_m,
            bound: self.view.view_bound,
        };
        let maker = profile::Maker { cause, gpu, gpu_trail, content, view_distance_and_fog, taken };
        profile::text(&maker, self.timings, self.pool)
    }

    /// Writes the profile `profile` made at the path `profile_file` gave, keeping the newest: what
    /// could not be removed of the older ones on success, and the reason on a failure.
    pub fn write_profile(&self, path: &Path, text: &str) -> Result<String, CallError> {
        self.profiles.write(path, text).map_err(|why| CallError { result: MorkResult::ProfileUnwritten, why })
    }

    /// Advances the core: merges what the runtime has produced. Bounded, never blocks. Timed as the
    /// pump on this thread's CPU; uncounted when the system will not tell it (`thread_cpu::since`).
    pub fn pump(&mut self) {
        let started = thread_cpu::used();
        self.pump_untimed();
        if let Some(took) = thread_cpu::since(started) {
            self.timings.record_pump(took);
        }
    }

    fn pump_untimed(&mut self) {
        self.view.pumps += 1;
        for _ in 0..self.pump.events {
            let Some(event) = self.shared.poll_event() else {
                break;
            };
            self.apply(event);
        }
        self.retire_told();
        self.follow_told();
        self.light_told();
        self.finish_session();
        // The lag the actors' next pump draws the own body by, so the eye placed before it is lowered alike.
        // `show` writes the lag of a pose it shows; this copy carries what no `show` makes: the decay the
        // actors' pump applied, a reset on a teleport or a facing, and a `tell` before the pose is shown.
        self.view.player.step_lag = self.actors.own_step_lag();
        if let Some(replica) = self.replica.as_ref().filter(|replica| !replica.is_ending()) {
            self.walking.leave(|chunk| replica.chunk_held(chunk));
        }
        self.sync_overlays();
        if let Some(replica) = self.replica.as_mut().filter(|replica| !replica.is_ending()) {
            replica.advance();
            if replica.needs_pose_snapshot()
                && let Some((table, rigs)) = self.actors.table_and_rigs()
            {
                replica.refresh_dirty_shade_poses(table, rigs, self.last_actor_camera);
            }
            self.walking.leave(|chunk| replica.chunk_held(chunk));
        }
        // After the replica took what the server sent, which the replay reads.
        self.show_own_word();
        self.sync_overlays();
        if let Some(replica) = self.replica.as_ref().filter(|replica| !replica.is_ending()) {
            self.view.world = replica.stats();
            (self.view.settle_epoch, self.view.settled) = (replica.settle_epoch(), u8::from(replica.settled()));
        } else {
            (self.view.settle_epoch, self.view.settled) = (0, 0);
        }
        self.view.prediction = self.walking.prediction(self.shared.rtt_ns());
        self.walk_report.observe(self.view.state, self.view.session, &self.view.player, &self.view.prediction);
        self.view.workers = self.pool.stats();
        (self.view.ticks_received, self.view.last_server_tick) = self.shared.ticks();
        if let Some(replica) = self.replica.as_mut().filter(|replica| !replica.is_ending()) {
            replica.expire_cracks(self.view.last_server_tick);
        }
        self.clock.hear(self.view.last_server_tick);
        self.view.clock_tick = self.clock.tick();
        self.view.sky = self.sky();
        self.view.held_content_matches =
            u8::from(self.view.state == MorkConnState::AwaitingContent && self.held_content_matches());
        if let Some(link) = &self.link {
            self.view.link = link.snapshot();
        }
    }

    /// The sky of the clock's tick, once a server has welcomed the client; the start of the held
    /// content's day before; nothing while no content is held.
    fn sky(&self) -> MorkSky {
        match (self.actors.day(), self.view.server_tick_hz) {
            (None, _) => MorkSky::default(),
            (Some(day), 0) => MorkSky::at_start(day),
            (Some(day), tick_hz) => MorkSky::at(day, self.game_time_at_start_ms, tick_hz, self.view.clock_tick),
        }
    }

    /// Starts the told set over, nothing told, by the timing of the welcome the view shows.
    fn restart_told(&mut self) {
        if let Some(told) = &mut self.told {
            told.begin_session(self.view.server_tick_hz, self.view.join_tick, self.expiry_ticks);
        }
    }

    /// Lets go of the actors the server told.
    fn forget_actors(&mut self) {
        if let Some(told) = &mut self.told {
            told.clear();
        }
    }

    /// Moves the view to `state` within a session, as `start_view` starts one afresh: the one way a
    /// state is entered, so that `trust`, which is the question of `Trusting` and the answer of
    /// `Untrusted`, is none in every other state.
    fn enter_state(&mut self, state: MorkConnState) {
        if !matches!(state, MorkConnState::Trusting | MorkConnState::Untrusted) {
            self.view.trust = MorkTrust::NONE;
        }
        self.view.state = state;
    }

    /// Shows `state` with nothing of the session before: its server, decline, key and clock.
    fn start_view(&mut self, state: MorkConnState) {
        let view_bound = self.view.view_bound;
        self.view = MorkView { state, view_bound, ..MorkView::idle(self.view.pumps) };
        self.show_view();
        self.clock = Clock::default();
        self.forget_actors();
        self.walking.end_session();
        self.own_word = None;
        self.held_position = MorkPosition::default();
        self.outcome_fenced = false;
    }

    /// A part of a tick begins, of `actors` actors and `departures` departures to come. The told set and the lights
    /// take every part's words; part 0 is also the frame the player's own actor is heard in.
    fn hear_part(&mut self, tick: u64, part: Part, header: Option<ActorsHeader>, actors: u8, departures: u8) {
        if let Some(told) = &mut self.told {
            told.begin_part(tick, part, header.map(|header| header.flags), actors, departures);
        }
        match header {
            Some(header) => self.hear_frame(header, actors),
            None => self.skipping = actors,
        }
    }

    /// A frame of `count` actors begins. Its tick is heard and the others it names are framed at once, but what its
    /// header says of the player's own inputs waits for the own actor (`Own`): a pump may end between the two.
    fn hear_frame(&mut self, header: ActorsHeader, count: u8) {
        let frame = self.own.hear_header(header);
        self.view.player.barred = u8::from(self.own.barred());
        if frame == Frame::Superseded {
            self.skipping = count;
            return;
        }
        self.skipping = 0;
        self.clock.hear(header.tick);
        self.actors.on_frame(header, count);
    }

    /// An actor of the frame. The player's own publishes the frame's word on its inputs with it, after the reset a new
    /// placement makes, so that nothing of the new placement is heard by what the player did in the last.
    fn hear_actor(&mut self, wire: &ActorWire) {
        // What the server told is the told set's, whether or not the frame is one the player's own actor is heard in.
        if let Some(told) = &mut self.told {
            told.hear_actor(*wire);
        }
        if self.skipping > 0 {
            self.skipping -= 1;
            return;
        }
        let own = u16::try_from(self.view.player_actor).expect("the view's actor was set from a u16");
        // Only an actor the frame still counts is heard, and the own actor's word with it (`Actors::on_actor`).
        let commit = if wire.id == own && self.actors.awaits_actor() { self.own.commit() } else { None };
        if commit.is_some_and(|commit| commit.reset) {
            self.actors.reset_own();
            self.walking.restart();
            self.own_word = None;
            self.outcome_fenced = false;
            if let Some(replica) = &mut self.replica {
                replica.placed_anew();
            }
        }
        let (Some(state), Some(commit)) = (self.actors.on_actor(wire, own), commit) else { return };
        let (player, header) = (&mut self.view.player, commit.header);
        // Shown where the server holds the body until a replay says otherwise, as a replay's fallback shows it.
        self.held_position = MorkPosition { offset: header.exact.offset, ..state.position };
        (player.tick, player.position, player.velocity, player.grounded, player.yaw, player.wielded) =
            (header.tick, self.held_position, state.velocity, u8::from(state.grounded), state.yaw, wire.wielded);
        player.told_position = state.position;
        self.own_told = state;
        if let Some(content) = self.actors.content() {
            let habitus = self.walking.habitus_of(&content.habitus);
            player.eye_height = eye_height(habitus, &state, self.view.server_tick_hz);
        }
        // The pose it is shown at is made once for the pump, from the newest word (`show_own_word`), but each word's
        // stall is the replay's to take, as the next word may apply past what the stall dropped.
        if let Some((previous, _)) = self.own_word.replace((header, state)) {
            self.walking.stalled(&previous);
        }
        self.walking.hear_kind(wire.kind);
        player.pitch = state.pitch;
        player.mode = state.mode;
        (player.applied_seq, player.applied_tick, player.refused_seq) =
            (header.applied_seq, header.applied_tick, header.refused_seq);
        (player.placement, player.resets, player.barred) =
            (self.own.placement(), self.own.resets(), u8::from(self.own.barred()));
    }

    fn apply(&mut self, event: Event) {
        match event {
            Event::Connected {
                tick_hz,
                tick,
                terrain_seed,
                ramp_cap,
                actor,
                input_lead_ticks,
                stale_after_ticks,
                expiry_ticks,
                game_time_at_start_ms,
                admissions,
            } => {
                self.expiry_ticks = expiry_ticks;
                self.ramp_cap = ramp_cap;
                self.walking.begin_session(stale_after_ticks);
                self.walk_report.reset();
                self.own_word = None;
                self.outcome_fenced = false;
                self.view.server_tick_hz = tick_hz;
                self.view.mode_admissions = admissions;
                self.clock = Clock::welcomed(tick);
                self.game_time_at_start_ms = game_time_at_start_ms;
                self.view.join_tick = tick;
                self.view.terrain_seed = terrain_seed;
                self.view.player_actor = u32::from(actor);
                self.view.input_lead_ticks = input_lead_ticks;
                self.view.player = MorkPlayer::default();
                self.view.prediction = MorkPrediction::default();
                self.input_seq = 0;
                self.own = Own::default();
                self.restart_told();
                self.skipping = 0;
                self.view.announcement = self.shared.announced();
                // A join welcomed after the client gave it up is being left.
                if self.view.state != MorkConnState::Closing {
                    self.enter_state(MorkConnState::Connected);
                }
            }
            // A question or a content stage the client gave the join up at is not shown: the
            // runtime takes the disconnect as the answer, and says the join is closed.
            Event::AwaitingContent | Event::Trust(Verdict::Asked) if self.view.state == MorkConnState::Closing => {}
            Event::AwaitingContent => {
                self.view.announcement = self.shared.announced();
                // A plan and a failure are of the server announced, so a new announcement leaves neither.
                (self.server, self.planned, self.unfit) = (self.shared.server(), None, None);
                self.kept_detail = DeclineDetails::alike(MorkDeclineDetail::NONE);
                self.enter_state(MorkConnState::AwaitingContent);
            }
            Event::Declined(reason) => {
                self.view.announcement = self.shared.announced();
                self.view.decline = reason.into();
                self.view.decline_detail = self.shared.decline_detail();
                self.enter_state(MorkConnState::Declined);
            }
            Event::Trust(verdict) => {
                self.view.trust = MorkTrust::of(verdict, self.shared.offered());
                let (asked, answered) = (MorkConnState::Trusting, MorkConnState::Untrusted);
                self.enter_state(if verdict == Verdict::Asked { asked } else { answered });
            }
            Event::ActorsPart { tick, part, header, actors, departures } => {
                self.hear_part(tick, part, header, actors, departures);
            }
            Event::Actor(wire) => self.hear_actor(&wire),
            Event::Departure(departure) => {
                if let Some(told) = &mut self.told {
                    told.hear_departure(departure);
                }
            }
            Event::BuildOutcome(outcome) => self.hear_build_outcome(outcome),
            Event::Closed => {
                self.forget_actors();
                self.walking.end_session();
                self.own_word = None;
                self.outcome_fenced = false;
                self.enter_state(MorkConnState::Closed);
            }
            Event::Replaced => {
                self.forget_actors();
                self.walking.end_session();
                self.own_word = None;
                self.outcome_fenced = false;
                self.enter_state(MorkConnState::Replaced);
            }
            Event::Forgotten => self.enter_state(MorkConnState::Forgotten),
            Event::Failed(failure) => {
                self.forget_actors();
                self.walking.end_session();
                self.own_word = None;
                self.outcome_fenced = false;
                self.view.failure = failure;
                if failure == MorkFailure::Cache {
                    self.view.decline_detail = self.shared.decline_detail();
                }
                self.enter_state(MorkConnState::Failed);
            }
            world => self.apply_world(world),
        }
    }

    /// Takes an event of the world's: the replica takes it, and the builds note the edits it took.
    fn apply_world(&mut self, event: Event) {
        match &mut self.replica {
            Some(replica) => match event {
                Event::Edits(record) => replica.on_edits(record, |edit| self.walking.hear(edit)),
                Event::Crack { tick, word } => {
                    let [x, y, z] = self.view.player.position.voxel();
                    replica.on_crack(AsOf::end_of(tick), word, VoxelPos::new(x, y, z));
                }
                event => replica.on_event(event),
            },
            None => {
                if let Some(parcel) = event.parcel() {
                    self.shared.inbox.free(parcel.buffer);
                }
            }
        }
    }
}

impl CoreApi {
    /// Lets go of the actors the told set says came back past their horizon (`Told::drain_retired`): their drawn
    /// bodies and their lights are of the actors that left, and are gone before the words of the new are drawn and lit.
    fn retire_told(&mut self) {
        let Some(told) = &mut self.told else { return };
        let (actors, mut replica) = (&mut self.actors, self.replica.as_mut().filter(|replica| !replica.is_ending()));
        told.drain_retired(|id| {
            actors.retire(id);
            if let Some(replica) = replica.as_deref_mut() {
                replica.retire_light(id);
            }
        });
    }

    /// Draws the others as the told set says when it has changed since (`Actors::follow`).
    fn follow_told(&mut self) {
        let Some(told) = &self.told else { return };
        if self.drawn_times == Some(told.shown_times()) {
            return;
        }
        self.drawn_times = Some(told.shown_times());
        let own = u16::try_from(self.view.player_actor).expect("the view's actor was set from a u16");
        let (newest, actors) = told.told();
        let terrain = drawn_world(self.replica.as_ref(), self.actors.content());
        self.actors.follow(actors, newest, own, terrain.as_ref());
    }

    /// Reconciles the light slots with the told set when it has changed since: the nearest lit actors of it hold
    /// them. An actor is lit by its body from its kind's habitus, standing at the pose the server says, and the light
    /// of what it wields; one of a kind the client has no habitus for is not lit (D-SQ2DTK2XMIEMFHXM).
    fn light_told(&mut self) {
        let (Some(replica), Some(told)) = (self.replica.as_mut().filter(|replica| !replica.is_ending()), &self.told)
        else {
            return;
        };
        if self.lit_times == Some(told.shown_times()) {
            return;
        }
        self.lit_times = Some(told.shown_times());
        // A session's replica needs the content held, and the content cannot be released under it.
        let content = self.actors.content().expect("a session holds its content");
        let lights = self.actors.wielded_lights().expect("a session holds its content");
        let tick_hz = self.view.server_tick_hz;
        replica.light_own(self.view.player_actor);
        replica.light_told(told.told().1.iter().filter_map(|told| {
            let wire = &told.wire;
            let habitus = content.habitus.of(wire.kind)?;
            LitActor::of(wire.id, wire.incarnation, habitus, &wire.state, tick_hz, lights.of(wire.wielded))
        }));
    }

    /// Matches a server build outcome against tracked builds, starts/keeps/cuts the own strike
    /// accordingly (including untracked builds whose strike played from send), and notes if a newly
    /// seen pending refusal fenced the predictor so `show_own_word` can publish the fallback once at
    /// the end of the pump when no `Actors` frame arrives.
    fn hear_build_outcome(&mut self, outcome: BuildOutcome) {
        if let BuildOutcome::Landed { seq, version, others } = outcome
            && let Some(chunk) = self.walking.build_chunk(seq)
            && let Some(replica) = self.replica.as_mut().filter(|replica| !replica.is_ending())
        {
            for (chunk, version) in std::iter::once((chunk, version)).chain(others.iter(chunk)) {
                replica.note_landed(chunk, version);
            }
        }
        if self.walking.on_build_outcome(outcome) {
            self.outcome_fenced = true;
        }
        if let Some((strike_seq, kind)) = self.walking.take_strike() {
            self.actors.start_own_action(kind, strike_seq);
        }
        match outcome {
            BuildOutcome::Landed { seq, .. } => self.actors.keep_own_action(seq),
            BuildOutcome::Struck { seq, stage, side, tick } => {
                self.actors.keep_own_action(seq);
                // Everyone is told in their turn, whoever struck at once.
                let plant = self.plant_strikes.take(seq);
                // The newest tick heard by now, not by the last pump, which can be a long frame ago.
                let (_, newest) = self.shared.ticks();
                if let Some((plant, tick)) = plant.zip(struck_tick_said(tick, newest)) {
                    self.take_damage(DamageWord::Plant(PlantWord { plant, stage, side }), AsOf::within(tick));
                }
            }
            BuildOutcome::Felled { seq, .. } => {
                self.actors.keep_own_action(seq);
                if let Some(plant) = self.plant_strikes.take(seq) {
                    self.view.player.plants_felled = self.view.player.plants_felled.wrapping_add(1);
                    if self.aimed_plant == Some(plant) {
                        self.aimed_plant = None;
                    }
                    if let Some(replica) = self.replica.as_mut().filter(|replica| !replica.is_ending()) {
                        replica.note_plant_column_dirty(plant.column);
                    }
                }
            }
            BuildOutcome::Denied { seq, .. } | BuildOutcome::Unstored { seq } => {
                self.plant_strikes.take(seq);
                self.actors.cut_own_action(seq, seq);
            }
            BuildOutcome::Dropped { first, last } | BuildOutcome::Refused { first, last } => {
                self.plant_strikes.drop_range(first, last);
                self.actors.cut_own_action(first, last);
            }
        }
    }

    /// Shows the player where the core predicts it by the tick of the inputs it has sent, from the newest word of the
    /// server on it heard since the last pump — or snaps to the server's last told pose if a refusal outcome fenced
    /// the predictor in a pump with no fresh word: at most once per pump, however many events it merged.
    fn show_own_word(&mut self) {
        let outcome_fenced = std::mem::take(&mut self.outcome_fenced);
        if let Some((header, told)) = self.own_word.take() {
            let (Some(content), Some(replica)) = (self.actors.content(), self.replica.as_ref()) else { return };
            // With no world held, or one being let go, the player is shown where the server says, as heard.
            let Some(rules) =
                self.walking.rules(&content.habitus, self.view.server_tick_hz).filter(|_| !replica.is_ending())
            else {
                return;
            };
            let bystanders = Bystanders::of(self.told.as_ref(), &content.habitus, self.view.player_actor);
            let terrain = ReplicaTerrain::with_plants(
                replica,
                &content.blocks,
                &bystanders,
                self.actors.plants().map(Arc::as_ref),
            );
            let showing = self.walking.heard(&header, told, &rules, &terrain);
            if let Some((strike_seq, kind)) = self.walking.take_strike() {
                self.actors.start_own_action(kind, strike_seq);
            }
            self.show(&showing);
        } else if outcome_fenced && let Some(showing) = self.walking.fenced_fallback() {
            self.show(&showing);
        }
    }

    /// Syncs the replica's shown slots with the predictor's currently writing build entries,
    /// and drops plant highlight while barred.
    fn sync_overlays(&mut self) {
        if let Some(replica) = self.replica.as_mut().filter(|replica| !replica.is_ending()) {
            self.walking.sync_overlays(replica);
            if self.own.barred()
                && let Some(prev) = self.aimed_plant.take()
            {
                replica.note_plant_column_dirty(prev.column);
            }
        }
    }

    /// The player is shown at `showing`: by the camera and by its own body.
    fn show(&mut self, showing: &Showing) {
        self.view.player.position = showing.pose.position;
        if let Some(content) = self.actors.content() {
            let habitus = self.walking.habitus_of(&content.habitus);
            self.view.player.eye_height = eye_height(habitus, &showing.pose, self.view.server_tick_hz);
        }
        self.actors.show_own(&showing.pose, showing.seconds);
        self.view.player.step_lag = self.actors.own_step_lag();
    }
}

impl MorkView {
    fn idle(pumps: u64) -> Self {
        Self {
            state: MorkConnState::Idle,
            failure: MorkFailure::None,
            server_tick_hz: 0,
            strike_interval_ticks: 0,
            join_tick: 0,
            ticks_received: 0,
            last_server_tick: 0,
            clock_tick: 0,
            sky: MorkSky::default(),
            terrain_seed: 0,
            player_actor: 0,
            input_lead_ticks: 0,
            mode_admissions: [MorkModeAdmission::default(); MORK_MOVEMENT_MODES],
            player: MorkPlayer::default(),
            prediction: MorkPrediction::default(),
            announcement: MorkAnnouncement::default(),
            held_content_matches: 0,
            decline: MorkDecline::None,
            decline_detail: MorkDeclineDetail::NONE,
            trust: MorkTrust::NONE,
            session: MorkSessionState::Absent,
            view_distance_m: MorkViewDistanceMetres::default(),
            view_chunks: MorkViewDistance::cube(0),
            fog_start_m: 0.0,
            session_view_m: MorkExtent::default(),
            view_bound: MorkViewBound::Nothing,
            choices: MorkViewChoices::default(),
            world: MorkWorldStats::default(),
            settle_epoch: 0,
            settled: 0,
            workers: MorkWorkerStats::default(),
            link: MorkLinkStats::default(),
            pumps,
        }
    }
}

#[cfg(test)]
mod tests {
    use mork_core::actors::arena::OwnedBlock;
    use mork_core::content::{ExtentContent, MorkViewOffers, ViewDistanceContent};
    use mork_core::identity::BuildId;
    use mork_core::protocol::{ChunkVersions, Departure, ExactBody, ToldFlags};
    use mork_core::world::map::square_of;
    use mork_core::world::shape::SolidShape;
    use mork_core::world::voxel::Voxel;

    use super::*;
    use crate::plan::MorkViewBound;

    /// The actor slots of the server the tests hear.
    const SLOTS: u32 = 64;

    #[test]
    fn an_aim_reaches_c_with_the_side_it_meets_whether_or_not_a_block_fits_there() {
        let look = Look::new([0, -1, 0]).expect("a look down");
        let ground = Aim {
            hit: VoxelPos::new(-17, 3, 40),
            before: None,
            side: Some([0, 1, 0]),
            look,
            mark: Some(VoxelPos::new(-17, 3, 40)),
            mark_over: false,
            mark_slide: [0.0; 3],
            shape: None,
            plant: None,
        };
        let under = MorkAim {
            hits: 1,
            hit: [-17, 3, 40],
            side: [0, 1, 0],
            look: look.parts(),
            marks: 1,
            mark: [-17, 3, 40],
            mark_size: [0.5; 3],
            ..MorkAim::default()
        };
        assert_eq!(MorkAim::from(Some(ground)), under);
        let room = Aim { before: Some(VoxelPos::new(-17, 4, 40)), ..ground };
        assert_eq!(MorkAim::from(Some(room)), MorkAim { places: 1, before: [-17, 4, 40], ..under });
        assert_eq!(MorkAim::from(Some(Aim { side: None, ..ground })), MorkAim { side: [0; 3], ..under });
        let plant_id = PlantId { column: ColumnPos::new(-4, 7), cell: 2 };
        let plant_aim = Aim {
            hit: VoxelPos::new(-4, 2, 7),
            before: None,
            side: None,
            look,
            mark: None,
            mark_over: false,
            mark_slide: [0.0; 3],
            shape: None,
            plant: Some(plant_id),
        };
        assert_eq!(
            MorkAim::from(Some(plant_aim)),
            MorkAim { look: look.parts(), hits_plant: 1, plant_col: [-4, 7], plant_cell: 2, ..MorkAim::default() }
        );
        assert_eq!(
            MorkBuild { at: [-4, 2, 7], block: 0, place: 2, look: look.parts() }.checked(),
            Some(Build::StrikePlant { plant: plant_id, look })
        );
        assert_eq!(MorkBuild { at: [-4, 4, 7], block: 0, place: 2, look: look.parts() }.checked(), None);
        let mark_slide = [0.0, 0.25, 0.0];
        let slope = Aim { mark: Some(VoxelPos::new(-17, 2, 40)), mark_over: true, mark_slide, ..ground };
        assert_eq!(
            MorkAim::from(Some(slope)),
            MorkAim { mark: [-17, 2, 40], mark_over: 1, mark_low: mark_slide, ..under }
        );
        // A panel's box and a slant's top, slid as a cube's.
        let panel = Aim { shape: SolidShape::of_code(6), mark_slide, ..ground };
        let framed = MorkAim { mark_low: [0.4375, 0.25, 0.0], mark_size: [0.0625, 0.5, 0.5], ..under };
        assert_eq!(MorkAim::from(Some(panel)), framed);
        let leans = MorkAim::from(Some(Aim { shape: SolidShape::of_code(4), ..ground }));
        assert_eq!((leans.mark_size[0], leans.mark_lean), (0.5, [-0.5, 0.0]));
        assert_eq!(MorkAim::from(Some(Aim { mark: None, ..ground })), MorkAim { marks: 0, mark: [0; 3], ..under });
        assert_eq!(MorkAim::from(None), MorkAim::default());
    }

    /// Each cause the key's error tells apart is its own result, which the client tells its player
    /// by (`StartFailure`).
    #[test]
    fn each_key_error_is_its_own_result() {
        let path = || std::path::PathBuf::from("player.key");
        let errors = [
            KeyError::Io(path(), std::io::Error::other("no room")),
            KeyError::Malformed(path()),
            KeyError::Exposed(path()),
            KeyError::NotPrivate(path()),
        ];
        let results: Vec<_> = errors.iter().map(MorkResult::from).collect();
        assert_eq!(
            results,
            [
                MorkResult::NoPlayerKey,
                MorkResult::PlayerKeyMalformed,
                MorkResult::PlayerKeyExposed,
                MorkResult::PlayerFolderNotPrivate
            ]
        );
    }

    fn wire(id: u16, kind: u8, x: f32) -> ActorWire {
        ActorWire {
            id,
            kind,
            state: ActorState {
                position: MorkPosition { chunk: [0, 0, 0], offset: [x, 1.0, 2.0] },
                ..ActorState::default()
            },
            ..ActorWire::default()
        }
    }

    /// The announcement of a tick's part 0, of `actors` actors, as the client's reader queues it.
    fn part_zero(header: ActorsHeader, actors: u8) -> Event {
        let part = Part { index: 0, last: 0 };
        Event::ActorsPart { tick: header.tick, part, header: Some(header), actors, departures: 0 }
    }

    #[test]
    fn the_bystanders_are_every_other_actor_of_the_newest_frame_and_flag_full_incomplete_or_unknown_frames() {
        const OWN: u16 = 7;
        // The crowd as the set has it, read between the sends that change it.
        fn of<'a>(told: &'a Told<'_>, habitus: &'a MorkHabitusTable) -> Bystanders<'a, 'a> {
            Bystanders::of(Some(told), habitus, u32::from(OWN))
        }

        let shared = crate::tests_support::base_shared();
        let habitus = shared.actors().habitus_table();
        let player_kind = shared.actors().player_kind();
        let other_kind = (0..shared.actors().kinds.len())
            .map(|i| u8::try_from(i).expect("kind index fits u8"))
            .find(|&kind| kind != player_kind)
            .expect("base content has another actor kind");
        let own = OWN;

        // A tick of one part, as the pump delivers it.
        let hear = |told: &mut Told, tick: u64, actors: &[ActorWire]| {
            let count = u8::try_from(actors.len()).expect("few");
            told.begin_part(tick, Part { index: 0, last: 0 }, Some(ToldFlags::default()), count, 0);
            for &actor in actors {
                told.hear_actor(actor);
            }
        };
        let mut block = OwnedBlock::new(Told::footprint(SLOTS as usize));
        let arena = block.arena();
        let mut told = Told::new(&arena, SLOTS as usize).expect("the block is the footprint");
        told.begin_session(30, 0, 48);
        // Ticks 1 to 14 are the whole of the first window of a session welcomed at tick 0: the server's first send is 1.
        for tick in 1..15 {
            hear(&mut told, tick, &[wire(own, player_kind, 1.0), wire(8, player_kind, 3.0)]);
        }
        assert!(!of(&told, &habitus).told_incomplete(), "ticks 1 to 14 are the window");
        hear(&mut told, 15, &[wire(own, player_kind, 1.0), wire(8, player_kind, 3.0), wire(9, other_kind, 5.0)]);
        let bystanders = of(&told, &habitus);
        assert!(!bystanders.told_incomplete(), "the window is whole and every kind is known");
        let others: Vec<_> = bystanders
            .others()
            .map(|other| (*other.habitus, other.state.position.offset[0], other.silent_ticks))
            .collect();
        assert_eq!(
            others,
            [(*habitus.of(player_kind).expect("player"), 3.0, 0), (*habitus.of(other_kind).expect("other"), 5.0, 0)],
            "own is excluded; other players and mobs are kept as told, each by its own age"
        );
        hear(&mut told, 16, &[]);
        let ages: Vec<_> = of(&told, &habitus).others().map(|other| other.silent_ticks).collect();
        assert_eq!(ages, [1, 1], "a tick that says nothing of an actor ages it");

        // A part of the window the client did not hear leaves the set unjudgeable.
        hear(&mut told, 18, &[]);
        assert!(of(&told, &habitus).told_incomplete(), "tick 17 was not heard");

        // An actor of an unknown kind cannot be bounded.
        told.begin_session(30, 0, 48);
        for tick in 1..15 {
            hear(&mut told, tick, &[wire(own, player_kind, 1.0), wire(10, u8::MAX, 2.0)]);
        }
        assert!(told.complete(), "the window is whole");
        assert!(of(&told, &habitus).told_incomplete(), "but not every kind is known");

        // The player's own kind too: it is left out only of the collision candidates.
        told.begin_session(30, 0, 48);
        for tick in 1..15 {
            hear(&mut told, tick, &[wire(own, u8::MAX, 1.0), wire(8, player_kind, 3.0)]);
        }
        assert!(told.complete(), "the window is whole");
        assert!(of(&told, &habitus).told_incomplete(), "but the own actor's kind is not known");
        assert_eq!(of(&told, &habitus).others().count(), 1, "and it is no candidate of a collision either way");

        // Clear lets go of everything told, and no set at all tells nothing.
        told.clear();
        assert_eq!(of(&told, &habitus).others().count(), 0);
        let untold = Bystanders::of(None, &habitus, u32::from(own));
        assert!(untold.told_incomplete() && untold.others().count() == 0, "before a session's block there is no set");
    }

    #[test]
    fn unwant_chunk_and_pump_without_actors_evict_entries_of_left_chunks() {
        use std::alloc::{Layout, alloc_zeroed, dealloc};
        use std::ffi::CString;
        use std::ptr::null;

        use mork_core::build::{Build, Look};
        use mork_core::content::{ClientContent, Local, SharedContent};
        use mork_core::movement::MoveInput;
        use mork_core::predict::Sent;
        use mork_core::world::VoxelPos;
        use mork_test_support::Scratch;

        let alloc = |fp: &MorkFootprint| {
            let layout = Layout::from_size_align(fp.bytes, fp.alignment).expect("valid layout");
            // SAFETY: non-zero layout.
            (unsafe { alloc_zeroed(layout) }, layout)
        };
        let content_dir = mork_test_support::content::compiled("test");
        let shared = &SharedContent::load(&content_dir).expect("the content loads");
        let client = ClientContent::load(&content_dir).expect("the client content loads");
        let (player_dir, cache_dir) = (Scratch::new("state-unwant-player"), Scratch::new("state-unwant-cache"));
        let player_c = CString::new(player_dir.path().to_str().expect("utf8")).expect("no nul");
        let cache_c = CString::new(cache_dir.path().to_str().expect("utf8")).expect("no nul");
        let config = MorkConfig {
            worker_threads: 1,
            net_threads: 1,
            link_latency_ms: 0,
            link_loss_permille: 0,
            link_seed: 0,
            crash_log_path: null(),
            player_dir: player_c.as_ptr(),
            cache_dir: cache_c.as_ptr(),
            remote_easing: client.world.remote_easing,
            input_lead_margin_ticks: client.input_lead_margin_ticks,
            pump: client.pump,
            profiling: client.profiling,
            content_cache_entries: client.content_cache_entries,
            view_offers: MorkViewOffers::of(&client.world.view_distance),
            check_pixels: 0,
            check_light_exponent: 0.0,
            trust_key: null(),
            shade_in_step: 0,
        };
        let core_fp = footprint(&config).expect("valid config");
        let (core_mem, core_layout) = alloc(&core_fp);
        // SAFETY: `core_mem` is aligned and sized per `footprint`; strings are NUL-terminated.
        let core = unsafe { init(core_mem, core_fp.bytes, &config) }.expect("core starts");

        // SAFETY: unique borrow of API side during this single-threaded test.
        let api = unsafe { CoreApi::of(core) };
        let mut notes = CacheNotes::default();
        let identity = api.seed_content(&content_dir, &mut notes).expect("seed content");
        let content_fp =
            api.content_footprint(identity, &content_dir, None, u64::MAX, &mut notes).expect("content footprint");
        let (content_mem, content_layout) = alloc(&content_fp);
        // SAFETY: `content_mem` outlives the core, which is shut down before `dealloc`.
        unsafe { api.load_content(content_mem, content_fp.bytes, identity, &content_dir, None, &mut notes) }
            .expect("load content");

        let spec = MorkSessionSpec {
            squares: 0,
            square_buildings: 0,
            square_doors: 0,
            resident_chunks: 2,
            spare_slots: 4,
            columns: 32,
            mesh_pages: 16,
            actors: 0,
            remote_actors: 0,
            predicted_builds: 8,
            predicted_slots: 4,
        };
        let announcement = MorkAnnouncement::of_this_build(shared, BuildId::UNSTAMPED).with_actors(SLOTS);
        (api.view.state, api.view.announcement, api.view.server_tick_hz) = (MorkConnState::Connected, announcement, 30);
        let sess_fp = api.session_footprint(&spec, &announcement).expect("valid session spec");
        let (sess_mem, sess_layout) = alloc(&sess_fp);
        // SAFETY: `sess_mem` outlives the session, which is ended before `dealloc`.
        assert_eq!(unsafe { api.begin_session(sess_mem, sess_fp.bytes, &spec) }, MorkResult::Ok);

        let (origin, far) = (ChunkPos::new(0, 0, 0), ChunkPos::new(10, 0, 0));
        assert_eq!((api.want_chunk(origin), api.want_chunk(far)), (MorkResult::Ok, MorkResult::Ok));
        let look = Look::new([0, 0, 1]).expect("a look");
        let input = MoveInput::default();
        let at = |x| Some(Build::Break { at: VoxelPos::new(x, 0, 0), look });
        api.walking.record(Sent { seq: 1, stamp: 1, input, build: at(0) });
        assert!(api.walking.land(1, 5));
        api.walking.record(Sent { seq: 2, stamp: 2, input, build: at(160) });

        // Unwanting and immediately re-wanting moves chunk_held Loading -> Absent -> Loading before any Actors frame.
        assert_eq!((api.unwant_chunk(origin), api.want_chunk(origin)), (MorkResult::Ok, MorkResult::Ok));
        assert_eq!(api.walking.entry(1), None, "unwant_chunk evicts entries before a re-want makes it Loading");

        // Outcome events update MorkBuildCounts and pending_builds in the C view.
        api.apply(Event::BuildOutcome(BuildOutcome::Denied { seq: 2, reason: mork_core::build::Denied::Taken }));
        api.pump_untimed();
        let builds = api.view().prediction.builds;
        assert_eq!(
            (builds.sent, builds.outcomes_denied[mork_core::build::Denied::Taken.index()], builds.entries_high_water),
            (2, 1, 2)
        );
        assert_eq!(api.view().prediction.pending_builds, 0, "seq 2 was removed by its Denied outcome");

        // Re-insert into `far` to verify pump_untimed evicts entries of chunks dropped by look_from.
        api.walking.record(Sent { seq: 3, stamp: 3, input, build: at(160) });
        assert_eq!(api.walking.entry(3).map(|e| e.seq), Some(3));

        // look_from wants (0, 0, 1) with resident_chunks = 2, forcing replica.advance() to evict `far`.
        assert_eq!(api.look_from(ChunkPos::new(0, 0, 1), MorkViewDistance::cube(0)), MorkResult::Ok);
        api.pump_untimed();
        assert_eq!(api.replica.as_ref().expect("session open").chunk_held(far), mork_core::replica::ChunkHeld::Absent);
        assert_eq!(api.walking.entry(3), None, "pump_untimed evicts entries dropped without an Actors frame");
        assert_eq!(api.view().prediction.pending_builds, 0);

        api.view.state = MorkConnState::Idle;
        api.shutdown();
        // SAFETY: session and core have shut down.
        unsafe {
            dealloc(sess_mem, sess_layout);
            dealloc(content_mem, content_layout);
            dealloc(core_mem, core_layout);
        }
    }

    struct StateFixture {
        core: NonNull<MorkCore>,
        core_mem: *mut u8,
        core_layout: std::alloc::Layout,
        content_mem: *mut u8,
        content_layout: std::alloc::Layout,
        sess_mem: *mut u8,
        sess_layout: std::alloc::Layout,
        dirs: (mork_test_support::Scratch, mork_test_support::Scratch),
        shared: SharedContent,
        surface_y: i32,
        standing: MorkPosition,
    }

    impl StateFixture {
        fn start(predicted_builds: u32) -> Self {
            Self::start_with_mode(predicted_builds, predicted_builds, false)
        }

        fn start_with(predicted_builds: u32, predicted_slots: u32) -> Self {
            Self::start_with_mode(predicted_builds, predicted_slots, false)
        }

        fn start_with_actors(predicted_builds: u32) -> Self {
            Self::start_with_mode(predicted_builds, predicted_builds, true)
        }

        fn start_with_mode(predicted_builds: u32, predicted_slots: u32, with_actors: bool) -> Self {
            // A fixture that draws actors draws its player as the game does, as a doll.
            let set = if with_actors { "test-doll" } else { "test" };
            Self::start_with_set(set, predicted_builds, predicted_slots, with_actors, true)
        }

        fn start_faceted() -> Self {
            Self::start_with_set("new-ground", 4, 4, false, false)
        }

        fn start_with_set(
            set: &str,
            predicted_builds: u32,
            predicted_slots: u32,
            with_actors: bool,
            install: bool,
        ) -> Self {
            use std::alloc::{Layout, alloc_zeroed};
            use std::ffi::CString;
            use std::ptr::null;

            use mork_core::actors::stamp::STAMP_FILE;
            use mork_core::content::{ClientContent, Local};
            use mork_test_support::Scratch;

            let alloc = |fp: &MorkFootprint| {
                let layout = Layout::from_size_align(fp.bytes, fp.alignment).expect("valid layout");
                // SAFETY: non-zero layout.
                (unsafe { alloc_zeroed(layout) }, layout)
            };
            let content_dir = mork_test_support::content::compiled(set);
            let assets_dir = with_actors.then(|| mork_test_support::assets::unpacked(STAMP_FILE));
            let assets_path = assets_dir.as_deref();
            let shared = SharedContent::load(&content_dir).expect("the content loads");
            let client = ClientContent::load(&content_dir).expect("the client content loads");
            let dirs = (Scratch::new("state-strike-player"), Scratch::new("state-strike-cache"));
            let player_c = CString::new(dirs.0.path().to_str().expect("utf8")).expect("no nul");
            let cache_c = CString::new(dirs.1.path().to_str().expect("utf8")).expect("no nul");
            let config = MorkConfig {
                worker_threads: 1,
                net_threads: 1,
                link_latency_ms: 0,
                link_loss_permille: 0,
                link_seed: 0,
                crash_log_path: null(),
                player_dir: player_c.as_ptr(),
                cache_dir: cache_c.as_ptr(),
                remote_easing: client.world.remote_easing,
                input_lead_margin_ticks: client.input_lead_margin_ticks,
                pump: client.pump,
                profiling: client.profiling,
                content_cache_entries: client.content_cache_entries,
                view_offers: MorkViewOffers::of(&client.world.view_distance),
                check_pixels: 0,
                check_light_exponent: 0.0,
                trust_key: null(),
                shade_in_step: 0,
            };
            let core_fp = footprint(&config).expect("valid config");
            let (core_mem, core_layout) = alloc(&core_fp);
            // SAFETY: `core_mem` is aligned and sized per `footprint`; strings are NUL-terminated.
            let core = unsafe { init(core_mem, core_fp.bytes, &config) }.expect("core starts");
            // SAFETY: unique borrow of API side during this single-threaded test.
            let api = unsafe { CoreApi::of(core) };

            let mut notes = CacheNotes::default();
            let identity = api.seed_content(&content_dir, &mut notes).expect("seed content");
            let content_fp =
                api.content_footprint(identity, &content_dir, assets_path, u64::MAX, &mut notes).expect("content fp");
            let (content_mem, content_layout) = alloc(&content_fp);
            // SAFETY: `content_mem` outlives the core, which is shut down in `Drop`.
            unsafe { api.load_content(content_mem, content_fp.bytes, identity, &content_dir, assets_path, &mut notes) }
                .expect("load content");

            let (actors, remote_actors) = if with_actors { (4, 4) } else { (0, 0) };
            let spec = MorkSessionSpec {
                squares: 0,
                square_buildings: 0,
                square_doors: 0,
                resident_chunks: 16,
                spare_slots: 8,
                columns: 32,
                mesh_pages: 64,
                actors,
                remote_actors,
                predicted_builds,
                predicted_slots,
            };
            let spec = api.with_squares(spec);
            let announcement = MorkAnnouncement::of_this_build(&shared, BuildId::UNSTAMPED).with_actors(SLOTS);
            api.apply(welcomed(100));
            api.view.announcement = announcement;
            let sess_fp = api.session_footprint(&spec, &announcement).expect("valid session spec");
            let (sess_mem, sess_layout) = alloc(&sess_fp);
            // SAFETY: `sess_mem` outlives the session, which is ended in `Drop`.
            assert_eq!(unsafe { api.begin_session(sess_mem, sess_fp.bytes, &spec) }, MorkResult::Ok);
            let (surface_y, standing) =
                if install { Self::install_ground(api, &shared) } else { (0, MorkPosition::default()) };
            Self {
                core,
                core_mem,
                core_layout,
                content_mem,
                content_layout,
                sess_mem,
                sess_layout,
                dirs,
                shared,
                surface_y,
                standing,
            }
        }

        fn install_ground(api: &mut CoreApi, shared: &SharedContent) -> (i32, MorkPosition) {
            use std::time::Duration;

            use mork_core::replica::ChunkHeld;
            use mork_core::world::store::ChunkState;
            use mork_core::world::{ChunkPos, VoxelPos};

            let worldgen = shared.worldgen();
            let mut generator = mork_core::world::worldgen::Generator::new();
            let mut scratch_blocks = mork_core::world::chunk::air();
            let mut surface_y = None;
            for cy in (-4..=32_i32).rev() {
                generator.generate_chunk(&worldgen, 0, ChunkPos::new(0, cy, 0), &mut scratch_blocks);
                if let Some(ly) = (0..16_i32).rev().find(|&ly| {
                    (2..=6_i32).any(|lx| {
                        (2..=6_i32).any(|lz| scratch_blocks[VoxelPos::new(lx, ly, lz).index()] != Voxel::default())
                    })
                }) {
                    surface_y = Some(cy * 16 + ly);
                    break;
                }
            }
            let surface_y = surface_y.expect("solid surface in the set's worldgen");
            let base_cy = surface_y.div_euclid(16);
            let around = [
                ChunkPos::new(0, base_cy - 1, 0),
                ChunkPos::new(0, base_cy, 0),
                ChunkPos::new(0, base_cy + 1, 0),
                ChunkPos::new(0, base_cy, 1),
                ChunkPos::new(0, base_cy + 1, 1),
                ChunkPos::new(1, base_cy, 0),
                ChunkPos::new(1, base_cy + 1, 0),
            ];
            for pos in around {
                generator.generate_chunk(&worldgen, 0, pos, &mut scratch_blocks);
                let hash = mork_core::world::codec::chunk_hash(scratch_blocks.iter().copied());
                assert_eq!(api.want_chunk(pos), MorkResult::Ok);
                api.apply(Event::ChunkState { pos, state: ChunkState { version: 0, hash }, parcel: None });
            }
            for _ in 0..500 {
                api.pump_untimed();
                if around
                    .iter()
                    .all(|&pos| matches!(api.replica.as_ref().expect("open").chunk_held(pos), ChunkHeld::Resident(_)))
                {
                    break;
                }
                std::thread::sleep(Duration::from_millis(2)); // wall: pace
            }
            assert!(
                around
                    .iter()
                    .all(|&pos| matches!(api.replica.as_ref().expect("open").chunk_held(pos), ChunkHeld::Resident(_))),
                "chunks installed"
            );
            let feet_y = f32::from(i16::try_from(surface_y + 1).expect("y fits")) * 0.5;
            (surface_y, MorkPosition::at_metres([2.0, f64::from(feet_y), 2.0]).expect("in world"))
        }

        fn api(&mut self) -> &mut CoreApi {
            // SAFETY: unique borrow of API side during this single-threaded test.
            unsafe { CoreApi::of(self.core) }
        }

        /// Applies the `Edits` of `edit` alone, as the session's stream brings it.
        fn apply_edit(&mut self, edit: mork_core::world::store::EditEvent) {
            use mork_core::protocol::{EditsEncoder, edits_in};

            let mut encoder = EditsEncoder::new();
            assert!(encoder.chunk_run(&[edit]));
            let mut bytes = Vec::new();
            encoder.finish(&mut bytes);
            for record in edits_in(&bytes).expect("an Edits") {
                self.api().apply(Event::Edits(record));
            }
        }

        fn queue_actors_at(&mut self, tick: u64, applied_seq: u32, refused_seq: u32, position: MorkPosition, kind: u8) {
            use mork_core::protocol::ActorsHeader;

            let header = ActorsHeader {
                tick,
                placement: 1,
                applied_seq,
                applied_tick: tick,
                refused_seq,
                ..ActorsHeader::default()
            };
            self.queue_actors_of(header, position, kind);
        }

        /// The own actor of a frame with `header`, standing at `position`, heard as the reader queues it.
        fn queue_actors_of(&mut self, header: mork_core::protocol::ActorsHeader, position: MorkPosition, kind: u8) {
            use mork_core::movement::ActorState;
            use mork_core::protocol::{ActorWire, ExactBody};

            let api = self.api();
            let wire = ActorWire {
                id: 1,
                incarnation: 1,
                kind,
                state: ActorState { position, grounded: true, ..ActorState::default() },
                wielded: 0,
                chasing: false,
                last_deed: None,
            };
            // A header that tells no exact base of its own tells the actor's.
            let exact = if header.exact == ExactBody::default() { ExactBody::of(&wire.state) } else { header.exact };
            let header = ActorsHeader { exact, ..header };
            api.apply(part_zero(header, 1));
            api.apply(Event::Actor(wire));
        }

        /// A tick of one part, heard as the reader queues it, with no pump after: its own actor, which says
        /// `applied_seq`, `others` beside it and `gone`, its departures.
        fn hear_tick(
            &mut self,
            tick: u64,
            (applied_seq, at): (u32, MorkPosition),
            others: &[mork_core::protocol::ActorWire],
            gone: &[Departure],
        ) {
            use mork_core::protocol::ActorsHeader;

            let own = self.own_wire(at);
            let header =
                ActorsHeader { tick, placement: 1, applied_seq, applied_tick: tick, ..ActorsHeader::default() };
            let (actors, departures) =
                (u8::try_from(others.len() + 1).expect("few"), u8::try_from(gone.len()).expect("few"));
            let api = self.api();
            api.apply(Event::ActorsPart {
                tick,
                part: Part { index: 0, last: 0 },
                header: Some(header),
                actors,
                departures,
            });
            api.apply(Event::Actor(own));
            for &other in others {
                api.apply(Event::Actor(other));
            }
            for &departure in gone {
                api.apply(Event::Departure(departure));
            }
        }

        /// The player's own actor of the welcome, standing at `at`.
        fn own_wire(&self, at: MorkPosition) -> mork_core::protocol::ActorWire {
            use mork_core::movement::ActorState;
            use mork_core::protocol::ActorWire;

            let kind = self.shared.actors().player_kind();
            ActorWire {
                id: 1,
                incarnation: 1,
                kind,
                state: ActorState { position: at, grounded: true, ..ActorState::default() },
                ..ActorWire::default()
            }
        }

        /// Where the player stood, `metres` along.
        fn along(&self, metres: f32) -> MorkPosition {
            let mut position = self.standing;
            position.offset[0] += metres;
            position
        }

        /// Another actor of the server beside the player, by its slot, `metres` along from where the player stands.
        fn bystander(&self, id: u16, metres: f32) -> mork_core::protocol::ActorWire {
            use mork_core::movement::ActorState;
            use mork_core::protocol::ActorWire;

            let position = self.along(metres);
            let kind = self.shared.actors().player_kind();
            ActorWire {
                id,
                incarnation: 3,
                kind,
                state: ActorState { position, grounded: true, ..ActorState::default() },
                ..ActorWire::default()
            }
        }

        fn feed_actors(&mut self, tick: u64, applied_seq: u32, refused_seq: u32) {
            let player_kind = self.shared.actors().player_kind();
            let standing = self.standing;
            self.queue_actors_at(tick, applied_seq, refused_seq, standing, player_kind);
            self.api().pump_untimed();
        }

        fn own_action(&mut self) -> Option<mork_core::actors::compose::Action> {
            use mork_core::actors::compose::FigureInput;

            let api = self.api();
            let at = api.view().player.position;
            assert_eq!(api.pump_actors(1.0 / 60.0, at, None), MorkResult::Ok);
            let view = api.actors.view().expect("actors view");
            // SAFETY: view is valid until next actors call.
            let handles = unsafe { std::slice::from_raw_parts(view.handles, view.rows as usize) };
            let row = handles.iter().position(|h| Some(*h) == api.actors.own()).expect("own row");
            match api.actors.input_at(row).expect("own input").figure {
                FigureInput::Doll(doll) => doll.action,
                FigureInput::Mob(_) => panic!("player is a doll"),
            }
        }

        fn placeable_dir(&mut self) -> [f32; 3] {
            let api = self.api();
            [[0.0, -1.0, 1.0], [1.0, -1.0, 0.0], [0.0, -0.5, 1.0], [1.0, -0.5, 0.0], [0.5, -0.8, 0.5]]
                .into_iter()
                .find(|&dir| api.aim(dir).ok().flatten().and_then(|a| a.before).is_some())
                .expect("a placeable floor direction")
        }

        fn stone(&self) -> mork_core::world::block::MorkBlockId {
            let table = self.shared.table();
            (1..table.kinds)
                .map(|id| mork_core::world::block::MorkBlockId::try_from(id).expect("block id fits"))
                .find(|&id| table.solid(id) && table.placeable(id))
                .expect("placeable solid block")
        }
    }

    /// The plan is of what the held content offers, for the view distance the server announces, its block sized as
    /// `session_footprint` sizes it, the actors' share with it.
    #[test]
    fn a_session_is_planned_from_the_held_content_for_the_announced_server() {
        use mork_core::content::{ClientContent, Local};

        let mut fx = StateFixture::start_with_actors(4);
        let client = ClientContent::load(&mork_test_support::content::compiled("base")).expect("the base client");
        let tuning = client.world.tuning();
        let offered = MorkViewOffers::of(&client.world.view_distance);
        let limits = MorkSessionLimits {
            allowance_bytes: u64::MAX,
            client_bytes_per_page: 0,
            client_bytes_per_chunk: 0,
            client_bytes_per_actor: 0,
            client_bytes_of_kinds: 0,
            gpu_mesh_pages: u32::MAX,
            least_horizontal_m: 8,
        };
        let short = ExtentContent { horizontal_m: 16, vertical_m: 16 };
        let announcement = MorkAnnouncement::of_this_build(&fx.shared, BuildId::UNSTAMPED).with_actors(SLOTS);
        // Between the two, and no offer of the content's: what the server's view clamps an offer to.
        let middle = ExtentContent {
            horizontal_m: client.world.view_distance.default.horizontal_m.midpoint(short.horizontal_m),
            vertical_m: client.world.view_distance.default.vertical_m.midpoint(short.vertical_m),
        };
        assert!(
            short.horizontal_m < middle.horizontal_m
                && middle.horizontal_m < client.world.view_distance.default.horizontal_m
        );
        for (server, seen, bound) in [
            (client.world.view_distance.default, client.world.view_distance.default, MorkViewBound::Nothing),
            (middle, middle, MorkViewBound::Server),
            (short, short, MorkViewBound::Server),
        ] {
            let api = fx.api();
            api.view.state = MorkConnState::AwaitingContent;
            api.view.announcement = announcement.with_view_distance(server);
            let plan = api.session_plan(&tuning, &limits).expect("fits");
            assert_eq!(plan.spec, tuning.session(&ViewDistanceContent::at(seen, offered.finest_coarse())));
            assert_eq!(plan.view, ViewDistanceContent::at(seen, client.world.view_distance.default_coarse));
            let sized = api.session_footprint(&plan.spec, &api.view.announcement).expect("valid session spec");
            let bare = MorkSessionSpec { actors: 0, remote_actors: 0, ..plan.spec };
            let bare = api.session_footprint(&bare, &api.view.announcement).expect("valid session spec");
            assert_eq!(
                (plan.footprint.bytes, plan.actors_bytes, plan.bound),
                (sized.bytes, sized.bytes - bare.bytes, bound)
            );
            assert!(plan.actors_bytes > 0, "the content's actors have a share of the block");
        }

        // A server announcing other content than the held is told before any limit is tried: a GPU of one page
        // would else find that nothing fits, and leave a decline of the view distance for a join that fails on
        // its content.
        let api = fx.api();
        let mut other = announcement.with_view_distance(client.world.view_distance.default);
        other.content.full ^= 1;
        api.view.announcement = other;
        let tight = MorkSessionLimits { gpu_mesh_pages: 1, ..limits };
        assert_eq!(api.session_plan(&tuning, &tight).err(), Some(Unplanned::Call(MorkResult::OtherContent)));
        assert_eq!(api.decline_join_for_view_distance(), MorkResult::BadArgument);
    }

    /// The actor table takes room after the world for the crowd and for the server's actors, by the slots the server
    /// announces up to the most the client draws, whose two bounds together stay under what any table holds.
    #[test]
    fn a_session_s_actor_table_is_sized_by_the_crowd_and_the_announced_slots_within_their_bound() {
        use mork_core::content::MAX_DRAWN_ACTORS;

        let mut fx = StateFixture::start_with_actors(4);
        let announcement = MorkAnnouncement::of_this_build(&fx.shared, BuildId::UNSTAMPED);
        let spec = MorkSessionSpec {
            squares: 0,
            square_buildings: 0,
            square_doors: 0,
            resident_chunks: 4,
            spare_slots: 2,
            actors: 0,
            remote_actors: 0,
            columns: 9,
            mesh_pages: 64,
            predicted_builds: 0,
            predicted_slots: 0,
        };
        let api = fx.api();
        let sized = |spec: &MorkSessionSpec, announcement: &MorkAnnouncement| {
            api.session_footprint(spec, announcement).map(|footprint| footprint.bytes)
        };
        let bytes = |spec: &MorkSessionSpec, announcement: &MorkAnnouncement| sized(spec, announcement).expect("fits");
        let (few, many) = (announcement.with_actors(2), announcement.with_actors(4));
        let remotes = MorkSessionSpec { remote_actors: 4, ..spec };
        let crowded = MorkSessionSpec { actors: 2, ..spec };
        assert!(bytes(&crowded, &few) > bytes(&spec, &few), "the table takes room after the world");
        assert!(bytes(&remotes, &few) > bytes(&spec, &few), "the server's actors need a table with no crowd");
        assert!(bytes(&remotes, &few) < bytes(&remotes, &many), "the table follows an announcement under the most");
        assert!(bytes(&remotes, &many) > bytes(&MorkSessionSpec { remote_actors: 3, ..spec }, &many));
        let both = MorkSessionSpec { remote_actors: 4, ..crowded };
        assert!(bytes(&both, &many) > bytes(&remotes, &many));
        assert!(bytes(&both, &many) > bytes(&crowded, &many));
        for refused in [
            MorkSessionSpec { actors: MAX_DRAWN_ACTORS + 1, ..spec },
            MorkSessionSpec { remote_actors: MAX_DRAWN_ACTORS + 1, ..spec },
            MorkSessionSpec { actors: MAX_DRAWN_ACTORS, remote_actors: 1, ..spec },
            MorkSessionSpec { actors: u32::MAX, remote_actors: u32::MAX, ..spec },
        ] {
            assert_eq!(sized(&refused, &many), Err(MorkResult::BadArgument), "{refused:?}");
        }
        let mut retuned = announcement;
        retuned.content.full ^= 1;
        for spec in [&crowded, &spec] {
            assert_eq!(
                sized(spec, &retuned),
                Err(MorkResult::OtherContent),
                "the content block lives for one content identity, with actors or without"
            );
        }
    }

    /// The server's welcome of actor 1 at `tick`.
    fn welcomed(tick: u64) -> Event {
        Event::Connected {
            tick_hz: 30,
            tick,
            terrain_seed: 0,
            ramp_cap: 0,
            actor: 1,
            input_lead_ticks: 8,
            stale_after_ticks: 8,
            expiry_ticks: 48,
            game_time_at_start_ms: 0,
            admissions: [MorkModeAdmission::Admitted; mork_core::movement::MOVEMENT_MODES],
        }
    }

    impl Drop for StateFixture {
        fn drop(&mut self) {
            let api = self.api();
            api.view.state = MorkConnState::Idle;
            api.shutdown();
            // SAFETY: session and core have shut down.
            unsafe {
                std::alloc::dealloc(self.sess_mem, self.sess_layout);
                std::alloc::dealloc(self.content_mem, self.content_layout);
                std::alloc::dealloc(self.core_mem, self.core_layout);
            }
        }
    }

    #[test]
    fn a_part_zero_reordered_behind_a_newer_one_gives_the_told_set_its_actors_and_the_own_actor_nothing() {
        let mut fx = StateFixture::start(4);
        let (at_newer, at_older) = (fx.along(2.0), fx.along(1.0));

        // Both in one pump, the older behind the newer: the newer's word on the own inputs and pose stands.
        let older_only = fx.bystander(10, 3.0);
        fx.hear_tick(102, (7, at_newer), &[], &[]);
        fx.hear_tick(101, (6, at_older), &[older_only], &[]);
        fx.api().pump_untimed();
        let player = fx.api().view().player;
        assert_eq!((player.tick, player.applied_seq, player.told_position), (102, 7, at_newer));
        let (_, told) = fx.api().told_actors();
        assert_eq!(told.iter().map(|told| told.wire.id).collect::<Vec<_>>(), [1, 10], "the actors of both are told");

        // And across pumps, with the part behind the newest of the pumps before.
        fx.hear_tick(104, (9, at_newer), &[], &[]);
        fx.api().pump_untimed();
        fx.hear_tick(103, (8, at_older), &[], &[]);
        fx.api().pump_untimed();
        let player = fx.api().view().player;
        assert_eq!((player.tick, player.applied_seq, player.told_position), (104, 9, at_newer));
    }

    /// A client that sees from its player's eyes asks for ground once `player.tick` is above 0 (`client/src/visit.c`).
    #[test]
    fn a_new_welcome_leaves_the_player_unplaced_until_the_server_tells_of_them() {
        let mut fx = StateFixture::start(4);
        let place = fx.along(1.0);
        fx.hear_tick(102, (7, place), &[], &[]);
        fx.api().pump_untimed();
        assert_eq!(fx.api().view().player.tick, 102);

        fx.api().apply(welcomed(200));
        assert_eq!(fx.api().view().player.tick, 0, "where the last connection left the player is not where they are");
    }

    #[test]
    fn an_actor_expired_or_departed_and_told_again_in_one_pump_is_drawn_and_lit_afresh() {
        let mut fx = StateFixture::start_with_actors(4);
        let standing = (0, fx.standing);
        let hunter = fx.bystander(9, 2.0);
        let drawn = |fx: &mut StateFixture| {
            let api = fx.api();
            let replica = api.replica.as_ref().expect("a session is open");
            (api.actors.body_of(9).expect("drawn"), replica.light_tenancy(9).expect("lit"))
        };

        fx.hear_tick(101, standing, &[hunter], &[]);
        fx.api().pump_untimed();
        let first = drawn(&mut fx);

        // The silence runs past the horizon, 101 + 48, and the actor is told again, its number come round.
        fx.hear_tick(150, standing, &[], &[]);
        fx.hear_tick(151, standing, &[hunter], &[]);
        fx.api().pump_untimed();
        let second = drawn(&mut fx);
        assert_ne!(second.0, first.0, "a new body, not the old one continued");
        assert_ne!(second.1, first.1, "and a new tenancy of the light");
        assert_eq!(fx.api().actors.body_of(9), Some(second.0));

        // A departure, then the actor again, before the pump reconciles.
        fx.hear_tick(152, standing, &[], &[Departure { slot: 9, tick: 152 }]);
        fx.hear_tick(153, standing, &[hunter], &[]);
        fx.api().pump_untimed();
        let third = drawn(&mut fx);
        assert_ne!(third.0, second.0, "a departure then a word is a new body");
        assert_ne!(third.1, second.1, "and a new tenancy of the light");

        // An actor that stays, word after word, is the one body and the one light.
        fx.hear_tick(154, standing, &[hunter], &[]);
        fx.api().pump_untimed();
        assert_eq!(drawn(&mut fx), third);

        // Thirty-two occupants of its slot never heard, the last with the number of the first: one new actor, as
        // the first packet after a silence of the actors, the own actor's every-tick word the only clock.
        fx.hear_tick(154 + 32 * 49, standing, &[hunter], &[]);
        fx.api().pump_untimed();
        let last = drawn(&mut fx);
        assert_ne!(last.0, third.0, "a new body");
        assert_ne!(last.1, third.1, "and a new tenancy of the light");
    }

    #[test]
    fn refused_outcome_without_actors_snaps_shown_pose_and_fences_in_same_pump() {
        use mork_core::build::{Build, BuildKind, Look};
        use mork_core::movement::MoveInput;
        use mork_core::protocol::BuildOutcome;

        let mut fx = StateFixture::start_with_actors(4);
        let stone = fx.stone();
        let forward = MoveInput { forward: 127, ..MoveInput::default() };

        fx.feed_actors(100, 0, 0);
        let w1 = fx.api().walk(Controls { input: forward, hand: None, build: None, mode: None }).expect("walk 1");
        assert_eq!(w1.outcome, MorkWalkOutcome::Sent);
        let p1 = fx.api().view().player;
        assert_ne!(p1.position, p1.told_position, "moved ahead of told");

        fx.api().clock.hear(101);
        fx.api().pump_untimed();
        let down_dir = fx.placeable_dir();
        let down_look = Look::along(down_dir).expect("look");
        let aim_ahead = fx.api().aim(down_dir).expect("aim ok").expect("aims at floor");
        let place_ahead = Build::Place { at: aim_ahead.before.expect("placeable"), block: stone, look: aim_ahead.look };
        let w2 = fx
            .api()
            .walk(Controls { input: forward, hand: None, build: Some(place_ahead), mode: None })
            .expect("walk 2");
        assert_eq!(w2.outcome, MorkWalkOutcome::Sent);

        // Must 2: Refused outcome arrives with NO Actors frame in the same pump.
        // Even without calling `walk` (Skipped/Full frame), view.player.position snaps to told_position.
        fx.api().apply(Event::BuildOutcome(BuildOutcome::Refused { first: w2.seq, last: w2.seq }));
        fx.api().pump_untimed();
        let snapped = fx.api().view().player;
        assert_eq!(
            snapped.position, snapped.told_position,
            "refused outcome without Actors frame snaps shown pose to told in the same pump"
        );
        assert_eq!(fx.api().view().prediction.counts.fallbacks_entered, 1);
        let habitus = fx.shared.actors().habitus_table();
        let table = fx.shared.table();
        let standing = fx.standing;
        let expected_server_aim = {
            let replica = fx.api().replica.as_ref().expect("open");
            let read = |at| replica.voxel(at).map(Voxel::block);
            mork_core::build::aim_from(
                habitus.player(),
                &table,
                &standing,
                habitus.player().eye_height,
                down_look,
                read,
            )
        };
        assert_eq!(fx.api().aim(down_dir), Ok(expected_server_aim), "aim reads server_pose while fenced");

        // While fenced, a build sent via walk is Unjudged(Fallback) and does not move shown pose.
        fx.api().clock.hear(102);
        fx.api().pump_untimed();
        let w3 = fx
            .api()
            .walk(Controls { input: forward, hand: None, build: Some(place_ahead), mode: None })
            .expect("walk 3 while fenced");
        assert_eq!(w3.outcome, MorkWalkOutcome::Sent);
        let p3 = fx.api().view().player;
        assert_eq!(p3.position, p3.told_position, "extend fenced");
        fx.api().pump_untimed();
        assert_eq!(fx.api().view().prediction.builds.unjudged_fallback, 1);
        assert_eq!(fx.own_action().map(|a| (a.kind, a.cut)), Some((BuildKind::Place, None)), "Unjudged starts strike");
        fx.api()
            .apply(Event::BuildOutcome(BuildOutcome::Denied { seq: w3.seq, reason: mork_core::build::Denied::Taken }));
        fx.api().pump_untimed();
        assert!(fx.own_action().is_some_and(|a| a.cut.is_some()), "Denied outcome cuts Unjudged strike");
    }

    /// The edit that breaks the player's place is heard through the same events the replica takes, past a gap too.
    #[test]
    fn an_edit_heard_past_a_gap_hides_the_landed_place_it_broke_from_the_aim() {
        use mork_core::build::Build;
        use mork_core::movement::MoveInput;
        use mork_core::protocol::BuildOutcome;
        use mork_core::world::VoxelPos;
        use mork_core::world::store::EditEvent;

        let mut fx = StateFixture::start(2);
        let (stone, player_kind) = (fx.stone(), fx.shared.actors().player_kind());
        // Standing on the ground of the player's own column, so that a step leaves them where they aim from.
        let (surface, table) = (fx.surface_y, fx.shared.table());
        let ground = {
            let replica = fx.api().replica.as_ref().expect("open");
            let solid = |y| replica.voxel(VoxelPos::new(4, y, 4)).is_some_and(|voxel| table.solid(voxel.block()));
            (surface - 16..=surface).rev().find(|&y| solid(y)).expect("ground under the player")
        };
        let feet = MorkPosition::at_metres([2.0, f64::from(ground + 1) * 0.5, 2.0]).expect("in world");
        fx.queue_actors_at(110, 0, 0, feet, player_kind);
        fx.api().pump_untimed();
        fx.api().clock.hear(112);
        fx.api().pump_untimed();
        let down = fx.placeable_dir();
        let floor = fx.api().aim(down).expect("aim ok").expect("aims at floor");
        let at = floor.before.expect("placeable");
        let build = Build::Place { at, block: stone, look: floor.look };
        let still = MoveInput::default();
        let walked =
            fx.api().walk(Controls { input: still, hand: None, build: Some(build), mode: None }).expect("sent");
        fx.api().apply(Event::BuildOutcome(BuildOutcome::Landed {
            seq: walked.seq,
            version: 2,
            others: ChunkVersions::NONE,
        }));
        fx.queue_actors_at(111, walked.seq, 0, feet, player_kind);
        fx.api().pump_untimed();
        assert_eq!(fx.api().aim(down).expect("aim ok").map(|aim| aim.hit), Some(at), "the place is aimed at");

        let index = u16::try_from(at.index()).expect("a voxel index");
        let broken = Voxel::default();
        fx.apply_edit(EditEvent { pos: at.chunk(), version: 3, index, voxel: broken, hash: 0 });
        fx.api().pump_untimed();
        assert_eq!(fx.api().aim(down).expect("aim ok").map(|aim| aim.hit), Some(floor.hit), "through it again");
    }

    /// The pump's bound can fall inside a section, which the replica takes whole. The builds hear its edits then,
    /// not as they come: a landed place shows until the block that replaced it is there to be read.
    #[test]
    fn a_landed_place_shows_until_the_replica_has_the_whole_section_that_replaced_it() {
        use mork_core::build::Build;
        use mork_core::movement::MoveInput;
        use mork_core::protocol::{BuildOutcome, EditsEncoder, edits_in};
        use mork_core::world::VoxelPos;
        use mork_core::world::store::EditEvent;

        let mut fx = StateFixture::start(2);
        let (stone, player_kind) = (fx.stone(), fx.shared.actors().player_kind());
        let (surface, table) = (fx.surface_y, fx.shared.table());
        let ground = {
            let replica = fx.api().replica.as_ref().expect("open");
            let solid = |y| replica.voxel(VoxelPos::new(4, y, 4)).is_some_and(|voxel| table.solid(voxel.block()));
            (surface - 16..=surface).rev().find(|&y| solid(y)).expect("ground under the player")
        };
        let feet = MorkPosition::at_metres([2.0, f64::from(ground + 1) * 0.5, 2.0]).expect("in world");
        fx.queue_actors_at(110, 0, 0, feet, player_kind);
        fx.api().pump_untimed();
        fx.api().clock.hear(112);
        fx.api().pump_untimed();
        let down = fx.placeable_dir();
        let floor = fx.api().aim(down).expect("aim ok").expect("aims at floor");
        let at = floor.before.expect("placeable");
        let build = Build::Place { at, block: stone, look: floor.look };
        let still = MoveInput::default();
        let walked =
            fx.api().walk(Controls { input: still, hand: None, build: Some(build), mode: None }).expect("sent");
        fx.api().apply(Event::BuildOutcome(BuildOutcome::Landed {
            seq: walked.seq,
            version: 2,
            others: ChunkVersions::NONE,
        }));
        fx.queue_actors_at(111, walked.seq, 0, feet, player_kind);
        fx.api().pump_untimed();
        let aimed = |fx: &mut StateFixture| fx.api().aim(down).expect("aim ok").map(|aim| aim.hit);
        assert_eq!(aimed(&mut fx), Some(at), "the place is aimed at");

        // Another block where the place was, and an edit beside it, in one section.
        let index = u16::try_from(at.index()).expect("a voxel index");
        let replaced = fx.api().replica.as_ref().expect("open").voxel(floor.hit).expect("held");
        let edit = |version, index| EditEvent { pos: at.chunk(), version, index, voxel: replaced, hash: 0 };
        let mut encoder = EditsEncoder::new();
        assert!(encoder.chunk_run(&[edit(3, index), edit(4, index ^ 1)]));
        let mut bytes = Vec::new();
        encoder.finish(&mut bytes);
        let api = fx.api();
        api.runtime.as_ref().expect("running").block_on(async {
            for record in edits_in(&bytes).expect("an Edits") {
                api.shared.emit(Event::Edits(record)).await;
            }
        });
        // The section's head and its first edit.
        let events = std::mem::replace(&mut api.pump.events, 2);
        fx.api().pump_untimed();
        assert_eq!(aimed(&mut fx), Some(at), "with the section part heard");

        fx.api().pump.events = events;
        fx.api().pump_untimed();
        assert_eq!(aimed(&mut fx), Some(at), "with the section taken");
        assert_eq!(fx.api().replica.as_ref().expect("open").voxel(at), Some(replaced));
    }

    /// Each other chunk a landed build tells of has its floor at once, as the build may be let go of in the same pump.
    #[test]
    fn a_landed_build_sets_the_release_floor_of_every_chunk_it_tells_of() {
        use mork_core::build::Build;
        use mork_core::movement::MoveInput;
        use mork_core::protocol::BuildOutcome;
        use mork_core::world::VoxelPos;

        let mut fx = StateFixture::start(2);
        let (stone, player_kind) = (fx.stone(), fx.shared.actors().player_kind());
        let (surface, table) = (fx.surface_y, fx.shared.table());
        let ground = {
            let replica = fx.api().replica.as_ref().expect("open");
            let solid = |y| replica.voxel(VoxelPos::new(4, y, 4)).is_some_and(|voxel| table.solid(voxel.block()));
            (surface - 16..=surface).rev().find(|&y| solid(y)).expect("ground under the player")
        };
        let feet = MorkPosition::at_metres([2.0, f64::from(ground + 1) * 0.5, 2.0]).expect("in world");
        fx.queue_actors_at(110, 0, 0, feet, player_kind);
        fx.api().pump_untimed();
        fx.api().clock.hear(112);
        fx.api().pump_untimed();
        let down = fx.placeable_dir();
        let floor = fx.api().aim(down).expect("aim ok").expect("aims at floor");
        let at = floor.before.expect("placeable");
        let send = |fx: &mut StateFixture, build| {
            let controls = Controls { input: MoveInput::default(), hand: None, build: Some(build), mode: None };
            let walked = fx.api().walk(controls).expect("connected");
            assert_eq!(walked.outcome, MorkWalkOutcome::Sent);
            walked.seq
        };
        // A place shown in one chunk, and a build in the chunk beside it that the server says changed both.
        let placed = send(&mut fx, Build::Place { at, block: stone, look: floor.look });
        let landed = BuildOutcome::Landed { seq: placed, version: 2, others: ChunkVersions::NONE };
        fx.api().apply(Event::BuildOutcome(landed));
        fx.queue_actors_at(111, placed, 0, feet, player_kind);
        fx.api().clock.hear(114);
        fx.api().pump_untimed();
        assert_eq!(fx.api().aim(down).expect("aim ok").map(|aim| aim.hit), Some(at), "the place is shown");
        let beside = VoxelPos::new(at.x + 16, at.y, at.z);
        let seq = send(&mut fx, Build::Break { at: beside, look: floor.look });
        let floors = |fx: &mut StateFixture| fx.api().replica.as_ref().expect("open").release_floor(at.chunk());
        assert_eq!(floors(&mut fx), Some(2));
        let mut others = ChunkVersions::NONE;
        assert!(others.note(beside.chunk(), at.chunk(), 5));
        fx.api().apply(Event::BuildOutcome(BuildOutcome::Landed { seq, version: 2, others }));
        assert_eq!(floors(&mut fx), Some(5));
    }

    #[test]
    fn own_strike_glue_follows_first_judgement_and_outcomes() {
        use mork_core::build::{Build, BuildKind, Denied, Look};
        use mork_core::movement::MoveInput;
        use mork_core::protocol::BuildOutcome;
        use mork_core::world::VoxelPos;

        let mut fx = StateFixture::start_with_actors(2);
        let stone = fx.stone();
        let still = MoveInput::default();
        fx.feed_actors(110, 0, 0);

        // (a) Judged Denied (breaking air above the player) -> no strike started.
        let air_voxel = VoxelPos::new(4, fx.surface_y + 4, 4);
        let break_air = Build::Break { at: air_voxel, look: Look::along([0.0, 1.0, 0.0]).expect("up") };
        fx.api().clock.hear(111);
        fx.api().pump_untimed();
        let w1 = fx.api().walk(Controls { input: still, hand: None, build: Some(break_air), mode: None }).expect("w1");
        fx.api().pump_untimed();
        assert_eq!(fx.api().view().prediction.builds.judged_denied[Denied::Empty.index()], 1);
        assert!(fx.own_action().is_none(), "judged Denied does not start a new own strike");
        fx.api().apply(Event::BuildOutcome(BuildOutcome::Denied { seq: w1.seq, reason: Denied::Empty }));
        fx.api().pump_untimed();

        // (b) Judged Landed -> starts strike, Landed outcome keeps it.
        let down_dir = fx.placeable_dir();
        let aim_now = fx.api().aim(down_dir).expect("aim ok").expect("aims at floor");
        let place_ok = Build::Place { at: aim_now.before.expect("placeable"), block: stone, look: aim_now.look };
        fx.api().clock.hear(112);
        fx.api().pump_untimed();
        let w2 = fx.api().walk(Controls { input: still, hand: None, build: Some(place_ok), mode: None }).expect("w2");
        assert_eq!(fx.own_action().map(|a| (a.kind, a.cut)), Some((BuildKind::Place, None)));
        fx.api().apply(Event::BuildOutcome(BuildOutcome::Landed {
            seq: w2.seq,
            version: 2,
            others: ChunkVersions::NONE,
        }));
        fx.api().pump_untimed();
        assert_eq!(fx.own_action().map(|a| (a.kind, a.cut)), Some((BuildKind::Place, None)), "Landed keeps strike");

        // (c) Fill table (predicted_builds == 2), then overflow (unjudged_table_full): strike starts and is cut.
        let break_floor = Build::Break { at: aim_now.hit, look: aim_now.look };
        fx.api().clock.hear(113);
        fx.api().pump_untimed();
        let _w3 =
            fx.api().walk(Controls { input: still, hand: None, build: Some(break_floor), mode: None }).expect("w3");
        fx.api().pump_untimed();
        assert_eq!(fx.api().view().prediction.pending_builds, 2);
        fx.api().clock.hear(114);
        fx.api().pump_untimed();
        let w4 = fx.api().walk(Controls { input: still, hand: None, build: Some(place_ok), mode: None }).expect("w4");
        fx.api().pump_untimed();
        assert_eq!(fx.api().view().prediction.builds.unjudged_table_full, 1);
        assert_eq!(fx.own_action().map(|a| (a.kind, a.cut)), Some((BuildKind::Place, None)), "table-full starts");
        fx.api().apply(Event::BuildOutcome(BuildOutcome::Denied { seq: w4.seq, reason: Denied::Taken }));
        fx.api().pump_untimed();
        assert!(fx.own_action().is_some_and(|a| a.cut.is_some()), "outcome cuts table-full strike");
    }

    #[test]
    fn refused_outcome_then_actors_in_same_pump_shows_once_at_t1() {
        use mork_core::build::Build;
        use mork_core::movement::{ActorState, MoveInput};
        use mork_core::protocol::BuildOutcome;

        // (a) Horizontal move + active StepLag: Builds(Refused) then Actors(T1 == P2) in one pump.
        // StepLag must not be wiped and fallback_jumps must be judged against T1 (0 jumps, not 1).
        {
            let mut fx = StateFixture::start_with_actors(4);
            let stone = fx.stone();
            let player_kind = fx.shared.actors().player_kind();
            let forward = MoveInput { forward: 127, ..MoveInput::default() };

            fx.feed_actors(100, 0, 0);
            let down_dir = fx.placeable_dir();
            let aim = fx.api().aim(down_dir).expect("aim ok").expect("aims at floor");
            let place = Build::Place { at: aim.before.expect("placeable"), block: stone, look: aim.look };
            let mut climbed_pos = fx.standing;
            climbed_pos.offset[1] += 0.25;
            fx.queue_actors_at(101, 0, 0, climbed_pos, player_kind);
            fx.api().pump_untimed();
            assert!((fx.api().actors.own_step_lag() - 0.25).abs() < 1e-5, "step lag seeded at 0.25");

            fx.api().clock.hear(102);
            fx.api().pump_untimed();
            let w1 = fx.api().walk(Controls { input: forward, hand: None, build: None, mode: None }).expect("walk 1");
            assert_eq!(w1.outcome, MorkWalkOutcome::Sent);

            fx.api().clock.hear(103);
            fx.api().pump_untimed();
            let w2 =
                fx.api().walk(Controls { input: forward, hand: None, build: Some(place), mode: None }).expect("walk 2");
            assert_eq!(w2.outcome, MorkWalkOutcome::Sent);
            let p2 = fx.api().view().player.position;
            assert_ne!(p2, climbed_pos, "predicted pose moved ahead of T0");

            // Same pump: Refused for w2, then Actors(T1) at p2 with applied_seq < w2.seq.
            fx.api().apply(Event::BuildOutcome(BuildOutcome::Refused { first: w2.seq, last: w2.seq }));
            fx.queue_actors_at(104, w1.seq, 0, p2, player_kind);
            fx.api().pump_untimed();

            let player = fx.api().view().player;
            let counts = fx.api().view().prediction.counts;
            assert_eq!(player.position, p2, "shown once at T1");
            assert!((player.step_lag - 0.25).abs() < 1e-5, "StepLag not wiped: {}", player.step_lag);
            assert!(
                (fx.api().actors.own_step_lag() - 0.25).abs() < 1e-5,
                "StepLag not doubled: {}",
                fx.api().actors.own_step_lag()
            );
            assert_eq!(counts.fallbacks_entered, 1);
            assert_eq!(counts.fallback_jumps, 0, "fallback_jumps judged against T1, not T0");
        }

        // (b) Climbed step on T0 -> T1 already shown by prediction: Refused then Actors(T1) must not double StepLag.
        {
            let mut fx = StateFixture::start_with_actors(4);
            let stone = fx.stone();
            let player_kind = fx.shared.actors().player_kind();
            let still = MoveInput::default();

            fx.feed_actors(100, 0, 0);
            let down_dir = fx.placeable_dir();
            let aim = fx.api().aim(down_dir).expect("aim ok").expect("aims at floor");
            let place = Build::Place { at: aim.before.expect("placeable"), block: stone, look: aim.look };
            fx.api().clock.hear(101);
            fx.api().pump_untimed();
            let w1 =
                fx.api().walk(Controls { input: still, hand: None, build: Some(place), mode: None }).expect("walk 1");
            assert_eq!(w1.outcome, MorkWalkOutcome::Sent);

            let t0_state = ActorState { position: fx.standing, grounded: true, ..ActorState::default() };
            let mut t1_pos = fx.standing;
            t1_pos.offset[1] += 0.25;
            let t1_state = ActorState { position: t1_pos, grounded: true, ..ActorState::default() };
            fx.api().actors.show_own(&t0_state, 1.0 / 30.0);
            fx.api().actors.show_own(&t1_state, 1.0 / 30.0);
            assert!((fx.api().actors.own_step_lag() - 0.25).abs() < 1e-5);

            fx.api().apply(Event::BuildOutcome(BuildOutcome::Refused { first: w1.seq, last: w1.seq }));
            fx.queue_actors_at(101, 0, 0, t1_pos, player_kind);
            fx.api().pump_untimed();

            assert!(
                (fx.api().actors.own_step_lag() - 0.25).abs() < 1e-5,
                "StepLag must not double on T0 -> T1 echo: {}",
                fx.api().actors.own_step_lag()
            );
        }
    }

    /// Frames as the window takes them (`window_main.c`): the core's pump, the walk, the eye placed from the view
    /// (`camera_on_player`), then the actors' pump seen from it. Up a step, whether a word of the server shows the
    /// climb in the pump or the walk's prediction shows it after, the eye never drops back toward the lower step: it
    /// stays on the lower in the frame the climb is shown, then rises to the higher.
    #[test]
    fn the_eye_rises_up_a_step_without_dropping_back() {
        use mork_core::actors::table::MorkFirstPersonEye;
        use mork_core::movement::ActorState;

        use crate::walking::Showing;

        const FRAME: f32 = 1.0 / 60.0;
        const RISE: f32 = 0.25;
        const CLIMB_FRAME: usize = 2;
        for walked in [false, true] {
            let mut fx = StateFixture::start_with_actors(4);
            let player_kind = fx.shared.actors().player_kind();
            let below = fx.standing;
            let mut above = below;
            above.offset[1] += RISE;

            fx.feed_actors(100, 0, 0);
            let mut heights = Vec::new();
            for frame in 0..24_usize {
                // The server's words at its 30 Hz, every other frame of 60: from the climb's frame on they say the
                // higher step, the climb itself when it is heard, the echo of the climb shown when it is walked.
                if frame % 2 == 0 {
                    let at = if frame < CLIMB_FRAME { below } else { above };
                    fx.queue_actors_at(101 + frame as u64 / 2, 0, 0, at, player_kind);
                }
                fx.api().pump_untimed();
                if walked && frame == CLIMB_FRAME - 1 {
                    // The walk shows the climb it predicts (`walk`), a frame before the server's word on it.
                    let pose = ActorState { position: above, grounded: true, ..ActorState::default() };
                    fx.api().show(&Showing { pose, seconds: FRAME });
                }
                let player = fx.api().view().player;
                let eye = player.position.moved([0.0, -player.step_lag, 0.0]).expect("in world");
                heights.push(below.to(&eye)[1]);
                let first_person = MorkFirstPersonEye { position: eye, yaw: 0.0, pitch: 0.0 };
                assert_eq!(fx.api().pump_actors(FRAME, eye, Some(first_person)), MorkResult::Ok);
            }
            let shown_at = if walked { CLIMB_FRAME - 1 } else { CLIMB_FRAME };
            println!("walked {walked}: the eye above the lower step, frame by frame: {heights:?}");
            assert!(heights[shown_at].abs() < 1e-5, "walked {walked}: the climb's frame sees from below: {heights:?}");
            assert!(heights.windows(2).all(|pair| pair[1] >= pair[0] - 1e-5), "walked {walked}: drops: {heights:?}");
            assert!((heights[heights.len() - 1] - RISE).abs() < 1e-5, "walked {walked}: risen: {heights:?}");
        }
    }

    /// The bytes are read as a client reads them, by the layout `MorkChunk` states and nothing of the core's.
    #[test]
    #[allow(unsafe_code, reason = "reads the view's pointer as the C client does")]
    fn a_marked_voxel_reads_through_the_c_view_by_its_stated_bits() {
        use mork_core::replica::ChunkHeld;
        use mork_core::world::VoxelPos;
        use mork_core::world::store::EditEvent;
        use mork_core::world::voxel::RampMode;

        let mut fx = StateFixture::start(4);
        let at = VoxelPos::new(4, fx.surface_y, 4);
        let mut blocks = mork_core::world::chunk::air();
        let worldgen = fx.shared.worldgen();
        mork_core::world::worldgen::Generator::new().generate_chunk(&worldgen, 0, at.chunk(), &mut blocks);
        let block = blocks[at.index()].block();
        // A run of 3 is mode 4, and lands in the high byte beside none of the block's bits.
        blocks[at.index()] = Voxel::new(block, RampMode::On(3)).expect("it fits");
        let hash = mork_core::world::codec::chunk_hash(blocks.iter().copied());
        let index = u16::try_from(at.index()).expect("a voxel index");
        let voxel = blocks[at.index()];
        fx.apply_edit(EditEvent { pos: at.chunk(), version: 1, index, voxel, hash });
        for _ in 0..500 {
            fx.api().pump_untimed();
            if fx.api().replica.as_ref().expect("open").chunk_held(at.chunk()) == ChunkHeld::Resident(1) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2)); // wall: pace
        }
        let view = MorkChunk::from(fx.api().chunk(at.chunk()).expect("held"));
        assert_eq!(view.version, 1, "the edit is built into the chunk held");
        // SAFETY: two bytes a voxel of one chunk, valid until the next pump.
        let bytes = unsafe { std::slice::from_raw_parts(view.voxels, 2 * blocks.len()) };
        let [low, high] = [bytes[2 * at.index()], bytes[2 * at.index() + 1]];
        assert!(block < 256, "a block whose id is all in the low byte");
        assert_eq!([low, high], [u8::try_from(block).expect("checked"), 4 << 3]);
    }

    /// The grab the walk predicts turns the player's own body to the wall of the ladder it takes, before the server's
    /// word on the grab: a run is put up before the player in the world it holds, the grab is walked looking a little
    /// aside of the wall, and with the server's word still of the player walking, the body drawn from its eyes turns
    /// from the look to the wall.
    #[test]
    fn the_own_body_turns_to_the_wall_of_a_grab_the_walk_predicts_before_the_server_s_word() {
        use mork_core::actors::table::MorkFirstPersonEye;
        use mork_core::movement::{Action, MorkMovementMode, MoveInput, heading_radians};
        use mork_core::replica::ChunkHeld;
        use mork_core::world::VoxelPos;
        use mork_core::world::block::Facing;
        use mork_core::world::store::EditEvent;

        const FRAME: f32 = 1.0 / 60.0;
        let mut fx = StateFixture::start_with_actors(4);
        let player_kind = fx.shared.actors().player_kind();
        let table = fx.shared.table();
        let toward_z = Facing::all().next().expect("a ladder facing");
        let rung = (1..table.kinds)
            .map(|id| mork_core::world::block::MorkBlockId::try_from(id).expect("block id fits"))
            .find(|&id| table.ladder(id) == Some(toward_z))
            .expect("the content has a ladder facing +z");
        // The player stands on the ground of the voxel column (4, 4), within reach of a run of six put up in the column
        // (4, 5) before it.
        let surface = fx.surface_y;
        let ground = {
            let replica = fx.api().replica.as_ref().expect("open");
            (surface - 16..=surface)
                .rev()
                .find(|&y| replica.voxel(VoxelPos::new(4, y, 4)).is_some_and(|voxel| table.solid(voxel.block())))
                .expect("ground under the player")
        };
        let rows = ground + 1..=ground + 6;
        let worldgen = fx.shared.worldgen();
        let mut generator = mork_core::world::worldgen::Generator::new();
        let mut edited = std::collections::HashMap::new();
        for row in rows.clone() {
            let at = VoxelPos::new(4, row, 5);
            let (version, blocks) = edited.entry(at.chunk()).or_insert_with(|| {
                let mut blocks = mork_core::world::chunk::air();
                generator.generate_chunk(&worldgen, 0, at.chunk(), &mut blocks);
                (0, blocks)
            });
            let voxel = Voxel::bare(rung).expect("it fits");
            blocks[at.index()] = voxel;
            *version += 1;
            let hash = mork_core::world::codec::chunk_hash(blocks.iter().copied());
            let index = u16::try_from(at.index()).expect("a voxel index");
            fx.apply_edit(EditEvent { pos: at.chunk(), version: *version, index, voxel, hash });
        }
        let built = |api: &mut CoreApi| {
            let replica = api.replica.as_ref().expect("open");
            edited.iter().all(
                |(&pos, (version, _))| matches!(replica.chunk_held(pos), ChunkHeld::Resident(held) if held == *version),
            )
        };
        for _ in 0..500 {
            fx.api().pump_untimed();
            if built(fx.api()) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2)); // wall: pace
        }
        assert!(built(fx.api()), "the run is built into the chunks held");
        let feet = f64::from(ground + 1) * 0.5;
        let before = MorkPosition::at_metres([2.25, feet, 2.4]).expect("in world");
        fx.queue_actors_at(110, 0, 0, before, player_kind);
        fx.api().pump_untimed();

        // Looking level a little to the right of the wall, as a player who grabs a ladder is never square to it.
        let yaw = 0x0800;
        let grab = MoveInput { action: Action::Grab, grabbing: true, yaw, ..MoveInput::neutral() };
        fx.api().clock.hear(111);
        fx.api().pump_untimed();
        fx.api().walk(Controls { input: grab, hand: None, build: None, mode: None }).expect("walked");
        let (_, told) = fx.api().told_actors();
        assert_eq!(told[0].wire.state.mode, MorkMovementMode::Walk, "the server's word is of the player walking");
        let look = heading_radians(yaw);
        let mut bodies = Vec::new();
        for _ in 0..10 {
            let api = fx.api();
            let at = api.view().player.position;
            let eye = MorkFirstPersonEye { position: at, yaw: look, pitch: 0.0 };
            assert_eq!(api.pump_actors(FRAME, at, Some(eye)), MorkResult::Ok);
            let view = api.actors.view().expect("actors view");
            // SAFETY: the view is valid until the next actors call.
            let (handles, placements) = unsafe {
                (
                    std::slice::from_raw_parts(view.handles, view.rows as usize),
                    std::slice::from_raw_parts(view.placements, view.rows as usize),
                )
            };
            let row = handles.iter().position(|h| Some(*h) == api.actors.own()).expect("own row");
            bodies.push(placements[row].yaw);
        }
        println!("the own body's heading, frame by frame, from a look at {look}: {bodies:?}");
        assert!(bodies[0] < look, "it turns from the look at once: {bodies:?}");
        assert_eq!(bodies[bodies.len() - 1], heading_radians(toward_z.yaw()), "and is on the wall: {bodies:?}");
    }

    /// The actors' script is counted only where the crowd has an actor to script, so that an empty crowd, which the
    /// windowed client stands whenever remotes are drawn, does not satisfy a gate on the script being charged.
    #[test]
    fn only_a_crowd_with_actors_is_timed_as_scripted() {
        use crate::actors::MORK_ACTOR_KIND_MIXED;

        for (count, scripted) in [(0, 0), (1, 3)] {
            let mut fx = StateFixture::start_with_actors(4);
            let corner = fx.standing;
            let api = fx.api();
            api.actors.stand_crowd(count, MORK_ACTOR_KIND_MIXED, &corner).expect("room for the crowd");
            for _ in 0..3 {
                assert_eq!(api.pump_actors(1.0 / 60.0, corner, None), MorkResult::Ok);
            }
            let script = api.timing_summary(MorkTiming::ActorsScript as u32).expect("a timing the core knows");
            assert_eq!(script.count, scripted, "a crowd of {count}");
        }
    }

    #[test]
    fn repeated_refused_in_same_pump_as_applied_actors_keeps_prediction() {
        use mork_core::build::Build;
        use mork_core::movement::MoveInput;
        use mork_core::protocol::BuildOutcome;

        let mut fx = StateFixture::start(4);
        let stone = fx.stone();
        let player_kind = fx.shared.actors().player_kind();
        let forward = MoveInput { forward: 127, ..MoveInput::default() };

        fx.feed_actors(100, 0, 0);
        let down_dir = fx.placeable_dir();
        let aim = fx.api().aim(down_dir).expect("aim ok").expect("aims at floor");
        let place = Build::Place { at: aim.before.expect("placeable"), block: stone, look: aim.look };

        fx.api().clock.hear(101);
        fx.api().pump_untimed();
        let w1 =
            fx.api().walk(Controls { input: forward, hand: None, build: Some(place), mode: None }).expect("walk 1");
        assert_eq!(w1.outcome, MorkWalkOutcome::Sent);

        fx.api().clock.hear(102);
        fx.api().pump_untimed();
        let w2 = fx.api().walk(Controls { input: forward, hand: None, build: None, mode: None }).expect("walk 2");
        assert_eq!(w2.outcome, MorkWalkOutcome::Sent);

        // Same pump: repeated Refused for w1 alongside Actors(T2) that already applied w2 (> w1).
        let standing = fx.standing;
        fx.api().apply(Event::BuildOutcome(BuildOutcome::Refused { first: w1.seq, last: w1.seq }));
        fx.queue_actors_at(102, w2.seq, 0, standing, player_kind);
        fx.api().pump_untimed();

        let counts = fx.api().view().prediction.counts;
        assert_eq!(counts.fallbacks_entered, 0, "no fallback entered when Actors already passed fence: {counts:?}");
        assert_eq!(counts.fallbacks_exited, 0, "no fallback exited in the same pump: {counts:?}");
        assert_eq!(counts.fallback_jumps, 0, "no fallback jump in the same pump: {counts:?}");
        assert_eq!(counts.comparable, 1, "shown pose kept and compared on rebase: {counts:?}");
        assert_eq!(counts.unmatched_unshown, 0, "shown was not wiped before rebase: {counts:?}");
    }

    /// A stall the server tells in one snapshot, and an apply past the stalled inputs in the next, heard in one pump:
    /// the replay of the newest drops what the older said was dropped, so that a build the replay judged landed does
    /// not collide again before its `Dropped` outcome comes.
    #[test]
    fn a_stall_told_in_one_snapshot_is_dropped_though_the_next_of_the_pump_applies_past_it() {
        use mork_core::build::Build;
        use mork_core::movement::MoveInput;
        use mork_core::predict::State;
        use mork_core::protocol::{ActorsHeader, BuildOutcome};

        let mut fx = StateFixture::start(2);
        let stone = fx.stone();
        let player_kind = fx.shared.actors().player_kind();
        let still = MoveInput::default();
        let standing = fx.standing;

        fx.feed_actors(100, 0, 0);
        let down_dir = fx.placeable_dir();
        let aim = fx.api().aim(down_dir).expect("aim ok").expect("aims at floor");
        let place = Build::Place { at: aim.before.expect("placeable"), block: stone, look: aim.look };
        fx.api().clock.hear(101);
        fx.api().pump_untimed();
        fx.api().walk(Controls { input: still, hand: None, build: None, mode: None }).expect("walk 0");
        fx.api().clock.hear(102);
        fx.api().pump_untimed();
        let built =
            fx.api().walk(Controls { input: still, hand: None, build: Some(place), mode: None }).expect("walk 1");
        fx.api().clock.hear(103);
        fx.api().pump_untimed();
        let next = fx.api().walk(Controls { input: still, hand: None, build: None, mode: None }).expect("walk 2");
        assert_eq!((built.outcome, next.outcome), (MorkWalkOutcome::Sent, MorkWalkOutcome::Sent));
        fx.api().pump_untimed();

        let at = |tick, applied_seq| ActorsHeader {
            tick,
            placement: 1,
            applied_seq,
            applied_tick: tick,
            stalled_seq: built.seq,
            ..ActorsHeader::default()
        };
        fx.queue_actors_of(at(102, 0), standing, player_kind);
        fx.queue_actors_of(at(103, next.seq), standing, player_kind);
        fx.api().pump_untimed();

        let stalled = fx.api().walking.entry(built.seq).expect("tracked until its outcome");
        assert_eq!(stalled.state, State::Stalled, "{stalled:?}");
        fx.api().apply(Event::BuildOutcome(BuildOutcome::Dropped { first: built.seq, last: built.seq }));
        assert_eq!(fx.api().walking.entry(built.seq), None);
    }

    #[test]
    fn actor_then_refused_with_early_return_keeps_told_position() {
        use mork_core::build::Build;
        use mork_core::movement::MoveInput;
        use mork_core::protocol::BuildOutcome;

        let mut fx = StateFixture::start_with_actors(4);
        let stone = fx.stone();
        let forward = MoveInput { forward: 127, ..MoveInput::default() };

        fx.feed_actors(100, 0, 0);
        let down_dir = fx.placeable_dir();
        let aim = fx.api().aim(down_dir).expect("aim ok").expect("aims at floor");
        let place = Build::Place { at: aim.before.expect("placeable"), block: stone, look: aim.look };

        fx.api().clock.hear(101);
        fx.api().pump_untimed();
        let w1 =
            fx.api().walk(Controls { input: forward, hand: None, build: Some(place), mode: None }).expect("walk 1");
        assert_eq!(w1.outcome, MorkWalkOutcome::Sent);

        // Same pump: Actor(T1) with unknown kind (so show_own_word returns early), then BuildOutcome::Refused.
        let mut t1_pos = fx.standing;
        t1_pos.offset[0] += 1.0;
        fx.queue_actors_at(101, 0, 0, t1_pos, u8::MAX);
        fx.api().apply(Event::BuildOutcome(BuildOutcome::Refused { first: w1.seq, last: w1.seq }));
        fx.api().pump_untimed();

        let player = fx.api().view().player;
        assert_eq!(player.told_position, t1_pos);
        assert_eq!(player.position, player.told_position, "Refused must not overwrite T1 back to stale T0");
    }

    /// The server's exact word of a body a hair off the grid the wire rounds to, as a header carries it.
    fn off_grid(fx: &StateFixture) -> mork_core::protocol::ExactBody {
        mork_core::protocol::ExactBody { offset: fx.standing.offset.map(|metre| metre + 0.000_031), velocity: [0.0; 3] }
    }

    #[test]
    fn a_player_without_a_replay_is_shown_where_the_server_holds_it_and_aims_from_where_it_told() {
        use mork_core::protocol::{ActorsHeader, Refusal};

        let mut fx = StateFixture::start_with_actors(4);
        let exact = off_grid(&fx);
        let told = fx.standing;
        // A chunk asked for before the player's first placement.
        let chunk = ChunkPos::new(0, 0, 0);
        assert_eq!(fx.api().look_from(chunk, MorkViewDistance::cube(0)), MorkResult::Ok);
        assert_eq!(fx.api().want_chunk(chunk), MorkResult::Ok);
        // An unknown kind has no habitus to replay by, so the word is shown as heard.
        fx.queue_actors_of(ActorsHeader { tick: 100, placement: 1, exact, ..ActorsHeader::default() }, told, u8::MAX);
        fx.api().pump_untimed();
        let player = fx.api().view().player;
        assert_eq!(player.told_position, told, "aims from the told grid's place");
        assert_eq!(player.position, MorkPosition { offset: exact.offset, ..told }, "and is shown where it is held");
        // Refused as far since: the placement heard makes that a want of before it, which is asked again, and no
        // chunk the client goes without.
        fx.api().apply(Event::Refused { pos: chunk, reason: Refusal::FarFromPlayer });
        assert_eq!(fx.api().replica.as_ref().expect("a world held").stats().wants_far, 0);
    }

    #[test]
    fn ending_the_world_keeps_an_off_grid_player_where_the_server_holds_it() {
        use mork_core::protocol::ActorsHeader;

        let mut fx = StateFixture::start(4);
        let exact = off_grid(&fx);
        let told = fx.standing;
        let player_kind = fx.shared.actors().player_kind();
        fx.queue_actors_of(
            ActorsHeader { tick: 100, placement: 1, exact, ..ActorsHeader::default() },
            told,
            player_kind,
        );
        fx.api().pump_untimed();
        fx.api().end_session();
        let player = fx.api().view().player;
        assert_eq!(player.position, MorkPosition { offset: exact.offset, ..told }, "still where it is held");
        assert_eq!(player.told_position, told);
    }

    #[test]
    fn a_refusal_that_fences_the_replay_shows_an_off_grid_player_where_the_server_holds_it() {
        use mork_core::build::Build;
        use mork_core::movement::MoveInput;
        use mork_core::protocol::{ActorsHeader, BuildOutcome};

        let mut fx = StateFixture::start(4);
        let stone = fx.stone();
        let exact = off_grid(&fx);
        let told = fx.standing;
        let player_kind = fx.shared.actors().player_kind();
        fx.queue_actors_of(
            ActorsHeader { tick: 100, placement: 1, exact, ..ActorsHeader::default() },
            told,
            player_kind,
        );
        fx.api().pump_untimed();
        let down_dir = fx.placeable_dir();
        let aim = fx.api().aim(down_dir).expect("aim ok").expect("aims at floor");
        let place = Build::Place { at: aim.before.expect("placeable"), block: stone, look: aim.look };
        fx.api().clock.hear(101);
        fx.api().pump_untimed();
        let walked = fx
            .api()
            .walk(Controls { input: MoveInput::neutral(), hand: None, build: Some(place), mode: None })
            .expect("walk");
        fx.api().apply(Event::BuildOutcome(BuildOutcome::Refused { first: walked.seq, last: walked.seq }));
        fx.api().pump_untimed();
        let view = fx.api().view();
        assert_eq!(
            view.player.position,
            MorkPosition { offset: exact.offset, ..told },
            "the fallback is where it is held"
        );
        assert_eq!(view.player.told_position, told, "and aiming stays on the told grid");
        assert_eq!(view.prediction.counts.fallbacks_entered, 1);
    }

    #[test]
    fn zero_predicted_slots_sends_build_unpredicted_as_no_slot() {
        use mork_core::build::Build;
        use mork_core::movement::MoveInput;

        let mut fx = StateFixture::start_with(4, 0);

        // With predicted_slots == 0, a build that would land goes unpredicted as Cause::NoSlot.
        fx.feed_actors(100, 0, 0);
        let down_dir = fx.placeable_dir();
        let aim = fx.api().aim(down_dir).expect("aim ok").expect("aims at floor");
        let breaking = Build::Break { at: aim.hit, look: aim.look };
        let walked = fx
            .api()
            .walk(Controls { input: MoveInput::default(), hand: None, build: Some(breaking), mode: None })
            .expect("walk");
        assert_eq!(walked.outcome, MorkWalkOutcome::Sent);
        let builds = fx.api().view().prediction.builds;
        assert_eq!(builds.unjudged_no_slot, 1, "zero shown slots sends build unpredicted: {builds:?}");
        assert_eq!(builds.judged_landed, 0);
        assert_eq!(builds.shown_slots_high_water, 0);
    }

    #[test]
    fn clear_prediction_counts_resets_replica_shown_peaks() {
        use mork_core::build::{Build, Denied};
        use mork_core::movement::MoveInput;
        use mork_core::protocol::BuildOutcome;

        let mut fx = StateFixture::start_with(4, 2);
        fx.feed_actors(100, 0, 0);
        let down_dir = fx.placeable_dir();
        let aim = fx.api().aim(down_dir).expect("aim ok").expect("aims at floor");
        let breaking = Build::Break { at: aim.hit, look: aim.look };
        let w1 = fx
            .api()
            .walk(Controls { input: MoveInput::default(), hand: None, build: Some(breaking), mode: None })
            .expect("walk");
        assert_eq!(w1.outcome, MorkWalkOutcome::Sent);
        assert!(fx.api().view().prediction.builds.shown_slots_high_water >= 1);

        // Pump until the overlay job completes (`StateFixture` holds no columns, so no meshes run here).
        let guard = mork_test_support::wall::HangGuard::start();
        while fx.api().view().prediction.builds.overlay_jobs == 0 {
            guard.check("overlay job to complete");
            fx.api().pump_untimed();
            std::thread::sleep(std::time::Duration::from_millis(1)); // wall: pace
        }
        let before_clear = fx.api().view().prediction.builds;
        assert!(before_clear.overlay_jobs >= 1, "overlay job counted: {before_clear:?}");

        // Deny w1 and pump until its shown slot returns to the pool (`shown_slots_in_use == 0`).
        fx.api().apply(Event::BuildOutcome(BuildOutcome::Denied { seq: w1.seq, reason: Denied::Taken }));
        let guard = mork_test_support::wall::HangGuard::start();
        while fx.api().replica.as_ref().is_some_and(|r| r.shown_slots_in_use() > 0) {
            guard.check("shown slot to return after denial");
            fx.api().pump_untimed();
            std::thread::sleep(std::time::Duration::from_millis(1)); // wall: pace
        }
        assert!(fx.api().view().prediction.builds.shown_slots_high_water >= 1);

        // Clear counts at window start and pump: pre-window peak and job totals must not return on sync_overlays.
        fx.api().clear_prediction_counts();
        fx.api().pump_untimed();
        let builds = fx.api().view().prediction.builds;
        assert_eq!(
            builds.shown_slots_high_water, 0,
            "clear_prediction_counts must reset replica high-water to slots in use: {builds:?}"
        );
        assert_eq!(builds.shown_slot_wait_ns_max, 0);
        assert_eq!(builds.overlay_jobs, 0, "clear_prediction_counts must snapshot overlay_jobs: {builds:?}");
        assert_eq!(builds.shown_remeshes, 0, "clear_prediction_counts must snapshot shown_remeshes: {builds:?}");
    }

    #[test]
    fn mid_walk_clear_keeps_moving_phase_and_zeroes_clipped() {
        use mork_core::movement::MoveInput;
        use mork_core::predict::evidence::path_between;

        let mut fx = StateFixture::start_with(4, 2);
        let forward = MoveInput { forward: 127, ..MoveInput::default() };

        // Make schedule clip at least one stamp by feeding a high RTT (1000 ms > 8 allowed ticks at 30 Hz).
        fx.api().shared.publish_rtt(std::time::Duration::from_secs(1));

        // Feed two moving frames so the walk report is mid-walk before the clear.
        let pos0 = fx.standing;
        let mut pos1 = pos0;
        pos1.offset[2] += 0.25;
        let mut pos2 = pos1;
        pos2.offset[2] += 0.25;
        let player_kind = fx.shared.actors().player_kind();

        let feed_moving = |fx: &mut StateFixture, tick: u64, pos: MorkPosition| {
            let mut actor = wire(1, player_kind, 0.0);
            actor.state.position = pos;
            actor.state.velocity = [0.0, 0.0, 2.0];
            let header =
                ActorsHeader { tick, placement: 1, exact: ExactBody::of(&actor.state), ..ActorsHeader::default() };
            let api = fx.api();
            api.runtime.as_ref().expect("running").block_on(async {
                api.shared.emit(part_zero(header, 1)).await;
                api.shared.emit(Event::Actor(actor)).await;
            });
            api.clock.hear(tick);
            api.pump_untimed();
        };

        feed_moving(&mut fx, 100, pos0);
        let _ = fx.api().walk(Controls { input: forward, hand: None, build: None, mode: None }).expect("walk 100");
        feed_moving(&mut fx, 101, pos1);
        assert!(fx.api().view().prediction.clipped > 0, "clipped must be nonzero before clear");

        // Clear mid-walk, then walk once on the current tick (101) and receive one moving Actors frame on tick 102.
        fx.api().clear_prediction_counts();
        assert_eq!(fx.api().view().prediction.clipped, 0, "clipped must read 0 after clear");

        let walked =
            fx.api().walk(Controls { input: forward, hand: None, build: None, mode: None }).expect("post-clear walk");
        assert_eq!(walked.outcome, MorkWalkOutcome::Sent, "post-clear walk on tick 101 must send and observe");
        feed_moving(&mut fx, 102, pos2);

        let expected_steps = fx.api().view().prediction.counts.steps;
        assert!(expected_steps > 0, "post-clear walk + Actors frame should record replay steps");
        let expected_path = path_between(&pos1, &pos2);

        let mut buf = [0u8; crate::walk_report::MORK_WALK_REPORT_BYTES];
        let len = fx.api().walk_report(&mut buf).expect("walk report fits");
        let text = std::str::from_utf8(&buf[..len]).expect("ascii");
        let mut lines = text.lines();
        let moving_line = lines.next().expect("walk moving line");
        let stationary_line = lines.next().expect("walk stationary line");

        let expected_prefix = format!("walk moving: path {expected_path:.3} m over 1 ticks (1 words), ");
        assert!(
            moving_line.starts_with(&expected_prefix),
            "expected moving header '{expected_prefix}', got:\n{moving_line}"
        );
        assert!(
            moving_line.contains(&format!("steps {expected_steps}, steps at most")),
            "expected post-clear steps {expected_steps} in moving line, got:\n{moving_line}"
        );
        assert!(stationary_line.ends_with(", steps 0"), "expected walk stationary steps 0, got:\n{stationary_line}");
    }

    #[test]
    #[allow(clippy::too_many_lines)] // one core, started once, runs the whole scenario
    fn told_actors_ages_across_parts_and_holds_the_last_complete_part_when_pump_cap_splits_it() {
        use std::alloc::{Layout, alloc_zeroed, dealloc};
        use std::ffi::CString;
        use std::ptr::null;

        use mork_core::content::{ClientContent, Local, SharedContent};
        use mork_test_support::Scratch;

        let content_dir = mork_test_support::content::compiled("test");
        let shared_content = &SharedContent::load(&content_dir).expect("the content loads");
        let mut client = ClientContent::load(&content_dir).expect("the client content loads");
        // Two events per pump splits a 2-actor frame (header + 2 actors = 3 events) before its trailing actor.
        client.pump.events = 2;
        let player_kind = shared_content.actors().player_kind();

        let (player_dir, cache_dir) = (Scratch::new("state-split-player"), Scratch::new("state-split-cache"));
        let player_c = CString::new(player_dir.path().to_str().expect("utf8")).expect("no nul");
        let cache_c = CString::new(cache_dir.path().to_str().expect("utf8")).expect("no nul");
        let config = MorkConfig {
            worker_threads: 1,
            net_threads: 1,
            link_latency_ms: 0,
            link_loss_permille: 0,
            link_seed: 0,
            crash_log_path: null(),
            player_dir: player_c.as_ptr(),
            cache_dir: cache_c.as_ptr(),
            remote_easing: client.world.remote_easing,
            input_lead_margin_ticks: client.input_lead_margin_ticks,
            pump: client.pump,
            profiling: client.profiling,
            content_cache_entries: client.content_cache_entries,
            view_offers: MorkViewOffers::of(&client.world.view_distance),
            check_pixels: 0,
            check_light_exponent: 0.0,
            trust_key: null(),
            shade_in_step: 0,
        };
        let core_fp = footprint(&config).expect("valid config");
        let core_layout = Layout::from_size_align(core_fp.bytes, core_fp.alignment).expect("valid layout");
        // SAFETY: non-zero layout; freed after shutdown.
        let core_mem = unsafe { alloc_zeroed(core_layout) };
        // SAFETY: `core_mem` is aligned and sized per `footprint`; strings are NUL-terminated.
        let core = unsafe { init(core_mem, core_fp.bytes, &config) }.expect("core starts");
        // SAFETY: unique borrow of API side during this single-threaded test.
        let api = unsafe { CoreApi::of(core) };

        let alloc = |fp: &MorkFootprint| {
            let layout = Layout::from_size_align(fp.bytes, fp.alignment).expect("valid layout");
            // SAFETY: non-zero layout.
            (unsafe { alloc_zeroed(layout) }, layout)
        };
        let mut notes = CacheNotes::default();
        let identity = api.seed_content(&content_dir, &mut notes).expect("seed content");
        let content_fp =
            api.content_footprint(identity, &content_dir, None, u64::MAX, &mut notes).expect("content footprint");
        let (content_mem, content_layout) = alloc(&content_fp);
        // SAFETY: `content_mem` outlives the core, which is shut down before `dealloc`.
        unsafe { api.load_content(content_mem, content_fp.bytes, identity, &content_dir, None, &mut notes) }
            .expect("load content");

        // Welcomed at tick 100, so the server's first send is tick 101.
        api.apply(welcomed(100));
        let spec = MorkSessionSpec {
            squares: 0,
            square_buildings: 0,
            square_doors: 0,
            resident_chunks: 2,
            spare_slots: 4,
            columns: 32,
            mesh_pages: 16,
            actors: 0,
            remote_actors: 0,
            predicted_builds: 8,
            predicted_slots: 4,
        };
        let announcement = MorkAnnouncement::of_this_build(shared_content, BuildId::UNSTAMPED).with_actors(SLOTS);
        api.view.announcement = announcement;
        let sess_fp = api.session_footprint(&spec, &announcement).expect("valid session spec");
        // The told set is counted in the session block, after the world and the actors' table.
        let without_told = api.actors.session_footprint(&spec, &announcement).expect("valid session spec");
        assert_eq!(
            sess_fp.bytes,
            without_told + Told::footprint(SLOTS as usize),
            "the block is the world, the actors and the told set"
        );
        let (sess_mem, sess_layout) = alloc(&sess_fp);
        // SAFETY: `sess_mem` outlives the session, which is ended before `dealloc`.
        let short = unsafe { api.begin_session(sess_mem, sess_fp.bytes - 1, &spec) };
        assert_eq!(short, MorkResult::BadBlock, "a block without room for the told set is refused");
        // SAFETY: as above.
        assert_eq!(unsafe { api.begin_session(sess_mem, sess_fp.bytes, &spec) }, MorkResult::Ok);
        assert!(!api.told_complete(), "nothing is heard yet");

        // A part of `tick` of the part's actors and departures, as the reader queues it.
        let queue_part = |api: &CoreApi, tick: u64, part: Part, actors: &[ActorWire], departures: &[Departure]| {
            let (count, gone) =
                (u8::try_from(actors.len()).expect("few"), u8::try_from(departures.len()).expect("few"));
            let exact = actors.first().map_or_else(ExactBody::default, |own| ExactBody::of(&own.state));
            let header =
                (part.index == 0).then_some(ActorsHeader { tick, placement: 1, exact, ..ActorsHeader::default() });
            api.runtime.as_ref().expect("running").block_on(async {
                api.shared.emit(Event::ActorsPart { tick, part, header, actors: count, departures: gone }).await;
                for &actor in actors {
                    api.shared.emit(Event::Actor(actor)).await;
                }
                for &departure in departures {
                    api.shared.emit(Event::Departure(departure)).await;
                }
            });
        };
        let queue_frame = |api: &CoreApi, tick: u64, actors: &[ActorWire]| {
            queue_part(api, tick, Part { index: 0, last: 0 }, actors, &[]);
        };
        let told = |api: &CoreApi| {
            let (tick, told) = api.told_actors();
            (tick, told.iter().map(|told| (told.wire, told.silent)).collect::<Vec<_>>())
        };
        // The actors holding a light slot, by id: they follow the told set.
        let lit = |api: &CoreApi| {
            let mut ids: Vec<_> =
                api.replica.as_ref().expect("a session is open").light_holders().map(|(id, _)| id).collect();
            ids.sort_unstable();
            ids
        };

        let own = wire(1, player_kind, 0.0);
        let hunter_100 = wire(9, player_kind, 4.0);
        let hunter_101 = wire(9, player_kind, 3.0);

        queue_frame(api, 101, &[own, hunter_100]);
        api.pump_untimed();
        assert_eq!(told(api), (0, vec![]), "no complete frame before trailing actor arrives");
        assert!(!api.told_complete(), "a part under way is not a complete set");

        api.pump_untimed();
        assert_eq!(told(api), (101, vec![(own, 0), (hunter_100, 0)]));
        assert!(api.told_complete(), "welcomed at 100, nothing from its first send, 101, on is missing");

        queue_frame(api, 102, &[own, hunter_101]);
        api.pump_untimed();
        assert_eq!(
            told(api),
            (101, vec![(own, 0), (hunter_100, 0)]),
            "split frame 102 must not hide trailing hunter from told_actors"
        );
        assert!(!api.told_complete(), "the split frame is under way");

        api.pump_untimed();
        assert_eq!(told(api), (102, vec![(own, 0), (hunter_101, 0)]));
        assert!(api.told_complete());

        // A silent tick: part 0 of no actors is a tick heard, and the told set ages.
        queue_frame(api, 103, &[]);
        api.pump_untimed();
        assert_eq!(told(api), (103, vec![(own, 1), (hunter_101, 1)]), "zero-actor frame completes on its header");

        // The next tick's actors come in a later part, behind part 0, and a departure lets one go.
        let (zero, one) = (Part { index: 0, last: 1 }, Part { index: 1, last: 1 });
        let hunter_104 = wire(9, player_kind, 2.0);
        queue_part(api, 104, one, &[hunter_104], &[]);
        api.pump_untimed();
        assert_eq!(told(api), (104, vec![(own, 2), (hunter_104, 0)]), "a later part is applied alone");
        assert!(!api.told_complete(), "part 0 of tick 104 is yet to come");
        queue_part(api, 104, zero, &[own], &[Departure { slot: 9, tick: 103 }]);
        api.pump_untimed();
        api.pump_untimed();
        assert!(api.told_complete(), "both parts of 104 are heard");
        assert_eq!(
            told(api),
            (104, vec![(own, 0), (hunter_104, 0)]),
            "a departure from before the hunter's word does not undo it"
        );
        assert_eq!(lit(api), [1, 9], "the parts of one tick, told apart, hold the lights of both their actors");
        queue_part(api, 105, Part { index: 0, last: 0 }, &[], &[Departure { slot: 9, tick: 105 }]);
        api.pump_untimed();
        assert_eq!(told(api), (105, vec![(own, 1)]), "a departure after the word lets it go");
        assert!(api.told_complete(), "tick 105 is one part, heard whole, and every kind is known");
        assert_eq!(lit(api), [1], "and withdraws its light");

        // A kind the client does not know cannot be bounded: that alone makes the one judgement read incomplete.
        queue_frame(api, 106, &[own, wire(10, u8::MAX, 2.0)]);
        api.pump_untimed();
        api.pump_untimed();
        assert_eq!(api.told_actors().0, 106);
        assert!(!api.told_complete(), "an actor of an unknown kind makes the set incomplete, whole window or not");
        assert_eq!(lit(api), [1], "and is not lit");

        // The player's own kind too: it is left out only of the collision candidates.
        queue_frame(api, 107, &[wire(1, u8::MAX, 1.0)]);
        api.pump_untimed();
        api.pump_untimed();
        assert_eq!(api.told_actors().0, 107);
        assert!(!api.told_complete(), "an own actor of an unknown kind makes the set incomplete");

        api.apply(Event::Closed);
        assert_eq!(told(api), (0, vec![]));

        api.view.state = MorkConnState::Idle;
        api.shutdown();
        // SAFETY: session and core have shut down.
        unsafe {
            dealloc(sess_mem, sess_layout);
            dealloc(content_mem, content_layout);
            dealloc(core_mem, core_layout);
        }
    }

    const fn extent(horizontal_m: u32, vertical_m: u32) -> ExtentContent {
        ExtentContent { horizontal_m, vertical_m }
    }

    /// Offers small enough to hold many sessions of: 16, 24 and 32 m on the ground and 16 m up and down.
    fn small_offers() -> MorkViewOffers {
        MorkViewOffers::of(&ViewDistanceContent {
            offers: vec![extent(16, 16), extent(24, 16), extent(32, 16)],
            default: extent(24, 16),
            coarse: vec![[0.5625, 0.75], [0.75, 0.875]],
            default_coarse: [0.5625, 0.75],
            fog_starts: vec![0.5, 0.625],
            default_fog_start: 0.625,
        })
    }

    fn base_client() -> mork_core::content::ClientContent {
        use mork_core::content::{ClientContent, Local as _};

        ClientContent::load(&mork_test_support::content::compiled("base")).expect("the base client")
    }

    /// The server of a choosing test sees past every offer.
    const FAR: ExtentContent = extent(64, 64);

    /// A machine that limits nothing.
    const ROOMY: MorkSessionLimits = MorkSessionLimits {
        allowance_bytes: u64::MAX,
        client_bytes_per_page: 0,
        client_bytes_per_chunk: 0,
        client_bytes_per_actor: 0,
        client_bytes_of_kinds: 0,
        gpu_mesh_pages: u32::MAX,
        least_horizontal_m: 8,
    };

    /// Where a choosing test looks from.
    const LOOKED_FROM: ChunkPos = ChunkPos::new(0, 8, 0);

    impl StateFixture {
        /// A player whose choice is among `small_offers`, none kept yet.
        fn choosing() -> Self {
            let mut fx = Self::start_with_actors(4);
            let folder = fx.dirs.0.path().to_path_buf();
            let api = fx.api();
            api.kept_view = KeptView::load(&folder, small_offers()).expect("the path is held");
            api.verdicts = crate::plan::unplanned(&small_offers());
            api.show_view();
            fx
        }

        fn end(&mut self) {
            let api = self.api();
            api.end_session();
            let guard = mork_test_support::wall::HangGuard::start();
            while api.view.session != MorkSessionState::Absent {
                guard.check("the block to come back");
                api.pump_untimed();
                std::thread::sleep(std::time::Duration::from_millis(1)); // wall: pace
            }
        }

        /// Ends the session and opens the one planned for a server seeing `server` on a machine of `limits`.
        fn rejoin(&mut self, server: ExtentContent, limits: &MorkSessionLimits) -> MorkSessionPlan {
            use std::alloc::{Layout, alloc_zeroed, dealloc};

            self.end();
            let tuning = base_client().world.tuning();
            let announcement = MorkAnnouncement::of_this_build(&self.shared, BuildId::UNSTAMPED).with_actors(SLOTS);
            let api = self.api();
            api.view.announcement = announcement.with_view_distance(server);
            let plan = api.session_plan(&tuning, limits).expect("a session that fits");
            let layout = Layout::from_size_align(plan.footprint.bytes, plan.footprint.alignment).expect("a layout");
            // SAFETY: a session block is not of no bytes.
            let block = unsafe { alloc_zeroed(layout) };
            // SAFETY: the block is as planned and outlives its session, which is ended before it is freed.
            assert_eq!(unsafe { api.begin_planned(block, plan.footprint.bytes) }, MorkResult::Ok);
            // SAFETY: the session of the old block is over.
            unsafe { dealloc(self.sess_mem, self.sess_layout) };
            (self.sess_mem, self.sess_layout) = (block, layout);
            plan
        }

        /// The chunks the replica holds the player's view distance to, after a pump.
        fn chunks_in_view(&mut self) -> u32 {
            let api = self.api();
            api.pump_untimed();
            api.view.world.view_distance_chunks
        }
    }

    /// What of the view a choice moves: the view distance in use, its chunks, its fog and the choice's places.
    fn shown(api: &CoreApi) -> (u32, u32, f32, [u32; 3], u8) {
        let view = &api.view;
        let choices = &view.choices;
        (
            view.view_distance_m.horizontal,
            view.view_chunks.horizontal,
            view.fog_start_m,
            [choices.distance, choices.coarse, choices.fog],
            choices.rejoin_owed,
        )
    }

    #[test]
    fn a_nearer_view_fog_and_coarse_steps_re_aim_the_replica_in_the_open_block() {
        let mut fx = StateFixture::choosing();
        fx.rejoin(FAR, &ROOMY);
        let api = fx.api();
        assert_eq!(api.look_in_use(LOOKED_FROM), MorkResult::Ok);
        assert_eq!(shown(api), (24, 3, 15.0, [1, 0, 1], 0));
        assert_eq!(api.view.choices.coarse_beyond[..2], [[14, 18], [18, 21]]);
        assert_eq!(fx.chunks_in_view(), LOOKED_FROM.chunks_in_world_around(3, 2));

        assert_eq!(fx.api().choose_view(MorkViewSetting::Distance, 0), MorkResult::Ok);
        assert_eq!(shown(fx.api()), (16, 2, 10.0, [0, 0, 1], 0));
        assert_eq!(fx.chunks_in_view(), LOOKED_FROM.chunks_in_world_around(2, 2), "re-aimed where it looked from");
        assert_eq!(fx.api().view.session, MorkSessionState::Open);
        assert_eq!(fx.api().view.session_view_m, MorkExtent { horizontal_m: 24, vertical_m: 16 });

        assert_eq!(fx.api().choose_view(MorkViewSetting::Fog, 0), MorkResult::Ok);
        assert_eq!(shown(fx.api()), (16, 2, 8.0, [0, 0, 0], 0));
        assert_eq!(fx.api().view.choices.fog_from_m[..2], [8.0, 10.0]);
        assert_eq!(fx.api().choose_view(MorkViewSetting::Coarse, 1), MorkResult::Ok);
        assert_eq!(fx.api().view.view_distance_m.coarse_beyond, [12, 14]);
        assert_eq!(shown(fx.api()), (16, 2, 8.0, [0, 1, 0], 0));

        assert_eq!(fx.api().choose_view(MorkViewSetting::Distance, 1), MorkResult::Ok);
        assert_eq!(fx.chunks_in_view(), LOOKED_FROM.chunks_in_world_around(3, 2), "back within the session's");

        for setting in [MorkViewSetting::Distance, MorkViewSetting::Coarse, MorkViewSetting::Fog] {
            assert_eq!(fx.api().choose_view(setting, 3), MorkResult::BadArgument, "{setting:?} past its list");
        }
        fx.end();
        assert_eq!(fx.api().choose_view(MorkViewSetting::Fog, 1), MorkResult::BadState, "no session is open");
        assert_eq!(fx.api().look_in_use(LOOKED_FROM), MorkResult::BadState);
    }

    #[test]
    fn a_view_past_the_sessions_is_taken_stays_clamped_and_is_owed_a_rejoin() {
        let mut fx = StateFixture::choosing();
        fx.rejoin(FAR, &ROOMY);
        assert_eq!(fx.api().look_in_use(LOOKED_FROM), MorkResult::Ok);
        let owing = |api: &CoreApi| api.view.choices.distances.map(|offer| offer.rejoin);
        assert_eq!(owing(fx.api())[..3], [0, 0, 1]);

        assert_eq!(fx.api().choose_view(MorkViewSetting::Distance, 2), MorkResult::Ok);
        assert_eq!(shown(fx.api()), (24, 3, 15.0, [2, 0, 1], 1));
        assert_eq!(fx.chunks_in_view(), LOOKED_FROM.chunks_in_world_around(3, 2), "clamped to the session's");

        // What the view says of the choice outlives the session and the connection begun after it.
        fx.end();
        fx.api().start_view(MorkConnState::Connecting);
        assert_eq!(shown(fx.api()), (24, 3, 15.0, [2, 0, 1], 1));
        assert_eq!(fx.api().view.session_view_m, MorkExtent { horizontal_m: 24, vertical_m: 16 });

        fx.api().view.state = MorkConnState::Connected;
        let plan = fx.rejoin(FAR, &ROOMY);
        assert_eq!(plan.view.horizontal, 32);
        assert_eq!(shown(fx.api()), (32, 4, 20.0, [2, 0, 1], 0));
        assert_eq!(owing(fx.api())[..3], [0, 0, 0]);
    }

    #[test]
    fn an_offer_the_server_the_memory_or_the_gpu_would_lower_cannot_be_had() {
        let mut fx = StateFixture::choosing();
        let default = fx.rejoin(FAR, &ROOMY);
        let memory = MorkSessionLimits { allowance_bytes: default.footprint.bytes as u64, ..ROOMY };
        let gpu = MorkSessionLimits { gpu_mesh_pages: default.spec.mesh_pages, ..ROOMY };
        for (server, limits, bound) in [
            (extent(24, 16), ROOMY, MorkViewBound::Server),
            (FAR, memory, MorkViewBound::Memory),
            (FAR, gpu, MorkViewBound::Gpu),
        ] {
            fx.rejoin(server, &limits);
            let api = fx.api();
            let farthest = api.view.choices.distances[2];
            assert_eq!(
                (farthest.asked, farthest.had, farthest.bound),
                (
                    MorkExtent { horizontal_m: 32, vertical_m: 16 },
                    MorkExtent { horizontal_m: 24, vertical_m: 16 },
                    bound
                )
            );
            assert_eq!(api.view.choices.distances[1].bound, MorkViewBound::Nothing, "{bound:?}");
            let before = shown(api);
            assert_eq!(api.choose_view(MorkViewSetting::Distance, 2), MorkResult::BadArgument, "{bound:?}");
            assert_eq!(shown(api), before);
            assert_eq!(api.choose_view(MorkViewSetting::Distance, 0), MorkResult::Ok, "{bound:?}");
            assert_eq!(api.choose_view(MorkViewSetting::Distance, 1), MorkResult::Ok, "{bound:?}");
        }
    }

    #[test]
    fn a_session_shortened_at_the_join_owes_no_rejoin_for_the_same_choice() {
        let mut fx = StateFixture::choosing();
        fx.rejoin(FAR, &ROOMY);
        assert_eq!(fx.api().choose_view(MorkViewSetting::Distance, 0), MorkResult::Ok);
        let nearest = fx.rejoin(FAR, &ROOMY);
        assert_eq!(fx.api().choose_view(MorkViewSetting::Distance, 1), MorkResult::Ok);
        let allowance = MorkSessionLimits { allowance_bytes: nearest.footprint.bytes as u64, ..ROOMY };
        // The choice is the default's, 24 m, which the allowance and then the server shorten to 16 m.
        for (server, limits, bound) in
            [(FAR, allowance, MorkViewBound::Memory), (extent(16, 16), ROOMY, MorkViewBound::Server)]
        {
            let plan = fx.rejoin(server, &limits);
            let api = fx.api();
            assert_eq!((plan.view.horizontal, api.view.view_bound), (16, bound));
            assert_eq!(shown(api), (16, 2, 10.0, [1, 0, 1], 0), "{bound:?}: nothing is owed");
            assert_eq!(api.view.choices.distances[1].bound, bound, "shown as it cannot be had");
            assert_eq!(api.choose_view(MorkViewSetting::Distance, 1), MorkResult::BadArgument);
        }
    }

    #[test]
    fn what_the_view_settings_retain_lies_in_the_process_block() {
        let mut fx = StateFixture::choosing();
        let folder = fx.dirs.0.path().to_path_buf();
        std::fs::write(folder.join(mork_core::view_choice::VIEW_SETTINGS), "nonsense\n").expect("written");
        let block = fx.core_mem as usize..fx.core_mem as usize + fx.core_layout.size();
        let api = fx.api();
        api.kept_view = KeptView::load(&folder, small_offers()).expect("the path is held");
        let fault = api.view_settings_fault().as_bytes().as_ptr_range();
        assert_ne!(api.view_settings_fault(), "");
        assert!(block.contains(&(fault.start as usize)) && block.contains(&(fault.end as usize)), "{fault:?}");
        assert!(size_of::<MorkCore>() >= size_of::<KeptView>() + size_of::<Shared>());
    }

    #[test]
    fn the_choice_is_kept_once_it_differs_from_what_the_file_holds() {
        let mut fx = StateFixture::choosing();
        let file = fx.dirs.0.path().join(mork_core::view_choice::VIEW_SETTINGS);
        fx.rejoin(FAR, &ROOMY);
        let api = fx.api();
        let why = &mut ViewSaid::new();
        assert!(!api.keep_view_settings(why).expect("nothing to write"));
        assert!(!file.exists());
        assert_eq!(api.choose_view(MorkViewSetting::Fog, 0), MorkResult::Ok);
        assert!(!file.exists(), "a choice is not written as it is made");
        // A change kept in an open session: the core's heap is not touched.
        let made = mork_test_support::thread_allocations();
        assert!(api.keep_view_settings(why).expect("written"));
        assert!(!api.keep_view_settings(why).expect("nothing to write"));
        assert_eq!(mork_test_support::thread_allocations(), made);
        assert_eq!(api.view_settings_fault(), "");

        std::fs::remove_file(&file).expect("removed");
        std::fs::create_dir_all(file.join("in-the-way")).expect("made");
        assert_eq!(api.choose_view(MorkViewSetting::Fog, 1), MorkResult::Ok);
        let made = mork_test_support::thread_allocations();
        assert_eq!(api.keep_view_settings(why), Err(MorkResult::ViewSettingsUnwritten), "a folder is in the way");
        assert_eq!(mork_test_support::thread_allocations(), made);
        assert!(why.as_str().starts_with(&format!("{}: ", file.display())), "{why:?}");
    }

    #[test]
    fn a_profile_names_the_view_distance_in_use_and_the_sessions() {
        let mut fx = StateFixture::choosing();
        fx.rejoin(FAR, &ROOMY);
        let api = fx.api();
        assert_eq!(api.choose_view(MorkViewSetting::Distance, 0), MorkResult::Ok);
        let text = api.profile(MorkProfileCause::Key, "gpu", 0, std::time::Duration::ZERO);
        let lines: Vec<&str> = text.lines().collect();
        for line in ["view-distance-m 16 16 coarse 9 12", "session-view-distance-m 24 16 bound nothing", "fog-m 10 16"]
        {
            assert!(lines.contains(&line), "{line:?} in {text}");
        }
    }

    #[test]
    fn a_config_whose_offers_no_content_states_is_refused() {
        let client = base_client();
        let offers = MorkViewOffers::of(&client.world.view_distance);
        assert_eq!(offers.validate(), Ok(()));
        let past = u32::try_from(offers.distances.len()).expect("few") + 1;
        for broken in [
            MorkViewOffers { distance_count: past, ..offers },
            MorkViewOffers { coarse_count: 0, ..offers },
            MorkViewOffers { fog_count: past, ..offers },
            MorkViewOffers { default_distance: offers.distance_count, ..offers },
            MorkViewOffers { default_coarse: offers.coarse_count, ..offers },
            MorkViewOffers { default_fog: offers.fog_count, ..offers },
        ] {
            assert!(broken.validate().is_err(), "{broken:?}");
        }
        // Where no coarse share at all is an option, a default past the list is still none of it.
        let mut zero = offers;
        zero.coarse[0] = [0.0, 0.0];
        zero.default_coarse = 0;
        assert_eq!(zero.validate(), Ok(()));
        zero.default_coarse = zero.coarse_count;
        assert!(zero.validate().is_err(), "{zero:?}");
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn session_footprint_counts_shade_buffers_and_actor_shades_packs_live_beams() {
        use std::time::Duration;

        use mork_core::content::{ConeContent, LightContent, LightShape};
        use mork_core::world::cone::{MorkBounds, shade_words_for};

        let mut fx = StateFixture::start_with_actors(4);
        let announcement = fx.api().view.announcement;
        let with_actors_spec = MorkSessionSpec {
            squares: 0,
            square_buildings: 0,
            square_doors: 0,
            resident_chunks: 16,
            spare_slots: 8,
            columns: 32,
            mesh_pages: 64,
            actors: 4,
            remote_actors: 4,
            predicted_builds: 4,
            predicted_slots: 4,
        };
        let without_actors_spec = MorkSessionSpec { actors: 0, remote_actors: 0, ..with_actors_spec };
        let with_fp = fx.api().session_footprint(&with_actors_spec, &announcement).expect("with actors");
        let without_fp = fx.api().session_footprint(&without_actors_spec, &announcement).expect("without actors");
        let shade_sizing = fx.api().actors.shade_sizing(&with_actors_spec, &announcement).expect("shade sizing");
        assert!(shade_sizing.active(), "actors session sizes shade buffers from loaded rigs");
        let shade_only = mork_core::session::footprint_with_shade(&with_actors_spec, shade_sizing).expect("shade fp")
            - mork_core::session::footprint(&with_actors_spec).expect("world fp");
        assert!(shade_only > 0);
        assert!(with_fp.bytes - without_fp.bytes > shade_only, "actors_bytes includes shade buffers and table");

        // Stand a small crowd in front of the carrier away from the fixture's untopped ground
        // columns, pump actors, and check the no-beam fast path.
        let stage = MorkPosition::at_metres([100.0, 20.0, -100.0]).expect("stage in world");
        let crowd_corner = stage.moved([0.0, 0.0, 4.0]).expect("crowd corner");
        let api = fx.api();
        api.actors.stand_crowd(2, 0, &crowd_corner).expect("stand crowd");
        assert_eq!(api.pump_actors(1.0 / 60.0, stage, None), MorkResult::Ok);
        let view = api.actors.view().expect("view");
        let rows = view.rows as usize;
        assert_eq!(rows, 2);
        let header_words = u32::try_from(2 * rows).expect("few rows");
        let boxes: Vec<MorkBounds> = api
            .actors
            .table()
            .expect("table")
            .placements()
            .iter()
            .map(|p| MorkBounds {
                low: [p.offset[0] - 0.5, p.offset[1], p.offset[2] - 0.5],
                high: [p.offset[0] + 0.5, p.offset[1] + 2.0, p.offset[2] + 0.5],
            })
            .collect();
        let submitted = vec![1_u32; rows];
        let wpr = shade_words_for(shade_sizing.max_bones as usize);
        let mut words = vec![0_u32; rows * (2 + 8 * wpr)];
        assert_eq!(api.actor_shades(&stage, &boxes, &submitted, &mut words), Ok((0, 0)), "no beam live");
        let extra = vec![MorkBounds { low: [0.0; 3], high: [1.0; 3] }; rows + 1];
        assert_eq!(
            api.actor_shades(&stage, &extra, &vec![1_u32; rows + 1], &mut words),
            Err(MorkResult::BadArgument),
            "rows past table.view().rows refused"
        );

        // Give actor 1 a flashlight facing +z toward the crowd, wait for its beam and shade job.
        let habitus = fx.shared.actors().habitus_table();
        let player_habitus = habitus.of(fx.shared.actors().player_kind()).expect("player habitus");
        let flashlight = LightContent {
            shape: LightShape::Cone(ConeContent { half_angle_degrees: 60, range_m: 16 }),
            level: 15,
            colour: [255, 255, 255],
        };
        let carrier = ActorState { position: stage, ..ActorState::default() };
        let lit = LitActor::of(1, 1, player_habitus, &carrier, 30, Some(flashlight)).expect("lit actor");
        let api = fx.api();
        api.replica.as_mut().expect("replica").light_told(std::iter::once(lit));
        let guard = mork_test_support::wall::HangGuard::start();
        while api.beams().expect("beams").live == 0 {
            guard.check("beam to publish");
            api.pump_untimed();
            std::thread::sleep(Duration::from_millis(1)); // wall: pace
        }
        assert_eq!(api.pump_actors(1.0 / 60.0, stage, None), MorkResult::Ok);
        let guard = mork_test_support::wall::HangGuard::start();
        let (used, walked) = loop {
            guard.check("shade job to complete");
            api.pump_untimed();
            let (u, w) = api.actor_shades(&stage, &boxes, &submitted, &mut words).expect("pack shades");
            if u > header_words && w == 0 {
                break (u, w);
            }
            std::thread::sleep(Duration::from_millis(1)); // wall: pace
        };
        assert!(used > header_words && walked == 0, "shade job completed and packed: used={used} walked={walked}");
        assert_eq!(used as usize, header_words as usize + rows * wpr, "both actors packed a record");
        // A buffer one word short must be refused without touching words, out_used or out_walked;
        // one word longer must succeed through the FFI marshaling path with identical words.
        let call_shades = |buf: &mut [u32], out_used: &mut u32, out_walked: &mut u32| {
            // SAFETY: `api` is live; pointers cover their declared lengths and out-params are non-null.
            unsafe {
                crate::ffi::actor_shades_into(
                    api,
                    &raw const stage,
                    boxes.as_ptr(),
                    submitted.as_ptr(),
                    u32::try_from(rows).expect("few"),
                    buf.as_mut_ptr(),
                    u32::try_from(buf.len()).expect("few"),
                    out_used,
                    out_walked,
                )
            }
        };
        let sentinel = 0xdead_beef_u32;
        let mut short = vec![sentinel; used as usize - 1];
        let (mut out_used, mut out_walked) = (0x5e5e_u32, 0x7a7a_u32);
        assert_eq!(call_shades(&mut short, &mut out_used, &mut out_walked), MorkResult::NoRoom);
        assert!(short.iter().all(|&word| word == sentinel), "refused call leaves words untouched: {short:#x?}");
        assert_eq!((out_used, out_walked), (0x5e5e, 0x7a7a), "refused call leaves out_used and out_walked untouched");
        let mut exact = vec![sentinel; used as usize];
        assert_eq!(call_shades(&mut exact, &mut out_used, &mut out_walked), MorkResult::Ok);
        assert_eq!((out_used, out_walked), (used, 0));
        assert_eq!(exact, words[..used as usize]);
        assert_eq!(
            api.actor_shades(&stage, &boxes, &submitted, &mut words[..1]),
            Err(MorkResult::NoRoom),
            "undersized output buffer refused"
        );
    }

    /// The first column near the origin with a standing plant, the origin's squares made by the pump: the column,
    /// the plant and how many stand there.
    fn planted_column(api: &mut CoreApi) -> (ColumnPos, mork_core::world::plants::PlantId, u32) {
        use mork_core::world::plants::ColumnPlants;

        let rules = api.actors.plants().expect("new-ground carries plant rules").clone();
        assert_eq!(api.look_from(ChunkPos::new(0, 0, 0), MorkViewDistance::cube(0)), MorkResult::Ok);
        let guard = mork_test_support::wall::HangGuard::start();
        for square in [[-1, -1], [-1, 0], [0, -1], [0, 0]] {
            while api.replica.as_ref().expect("replica").read_square(square, |_, _| ()).is_none() {
                guard.check("the view's squares to be made");
                api.pump_untimed();
                std::thread::sleep(Duration::from_millis(1)); // wall: pace
            }
        }
        let replica = api.replica.as_ref().expect("replica");
        (-8..=8)
            .flat_map(|cz| (-8..=8).map(move |cx| ColumnPos::new(cx, cz)))
            // The column at the view's centre is followed already.
            .filter(|&col| col != ColumnPos::new(0, 0))
            .find_map(|col| {
                let plants = replica
                    .read_square(square_of(col.key()), |built, source| {
                        ColumnPlants::of(&source.map, &rules, built, source.seed, col, 0)
                    })
                    .expect("made above");
                let mut iter = plants.iter(col);
                let (first, _) = iter.next()?;
                Some((col, first, u32::try_from(1 + iter.count()).expect("<= 4")))
            })
            .expect("new-ground has a standing plant")
    }

    #[test]
    fn column_plants_unfollowed_column_is_not_ready_until_followed_and_answered() {
        use mork_core::world::coords::AREA;
        use mork_core::world::sky::{ColumnState, SEEDED, column_hash};

        let mut fx = StateFixture::start_faceted();
        let api = fx.api();
        let (col, plant, full_count) = planted_column(api);
        let felled_cell = plant.cell;

        // 1. Before `replica` follows `col`, `column_plants` must answer "not ready" (never mask 0).
        let mut out = [MorkPlantInstance::default(); MORK_COLUMN_PLANTS];
        assert_eq!(
            api.column_plants(col, &mut out),
            Ok((0, false)),
            "unfollowed column must return ready=false rather than drawing mask 0"
        );

        // 2. Following a chunk in `col` starts following `col`; before its answer arrives it is still not ready.
        assert_eq!(api.look_from(col.key(), MorkViewDistance::cube(0)), MorkResult::Ok);
        assert_eq!(api.want_chunk(col.key()), MorkResult::Ok);
        assert!(api.replica.as_ref().expect("replica").column_is_followed(col));
        assert_eq!(
            api.column_plants(col, &mut out),
            Ok((0, false)),
            "followed but unanswered column must stay ready=false"
        );

        // 3. Delivering `ColumnState` with a felled mask makes `column_plants` ready with the felled cell absent.
        let felled_mask = 1u8 << felled_cell;
        let parcel = api.shared.inbox.put(&[felled_mask]).expect("free inbox buffer");
        let state = ColumnState { version: 1, hash: column_hash(&[SEEDED; AREA], felled_mask) };
        api.apply(Event::ColumnState { column: col, state, parcel: Some(parcel) });

        let (count, ready) = api.column_plants(col, &mut out).expect("column_plants ok");
        assert!(ready, "answered followed column is ready");
        assert_eq!(count, full_count - 1, "felled plant is omitted on first draw");
        assert!(
            out[..count as usize].iter().all(|p| p.cell != felled_cell),
            "felled cell {felled_cell} must never appear"
        );
    }

    #[test]
    fn column_plants_felled_while_away_is_never_drawn_on_return() {
        use mork_core::world::coords::AREA;
        use mork_core::world::sky::{ColumnState, SEEDED, column_hash};

        let mut fx = StateFixture::start_faceted();
        let api = fx.api();
        let (col, plant, full_count) = planted_column(api);
        let felled_cell = plant.cell;

        // Mirror `client/src/plants_scene.c`'s slot cache: invalidated on dirty/overflow, refetched
        // only when invalid.
        let mut cached: Option<Vec<MorkPlantInstance>> = None;
        let sync_cache = |api: &mut CoreApi, cached: &mut Option<Vec<MorkPlantInstance>>| {
            let mut dirty = [MorkColumnPos { cx: 0, cz: 0 }; 64];
            let (n, overflow) = api.drain_dirty_plant_columns(&mut dirty).expect("drain dirty ok");
            if overflow || dirty[..n as usize].iter().any(|p| p.cx == col.x && p.cz == col.z) {
                *cached = None;
            }
            if cached.is_none() {
                let mut out = [MorkPlantInstance::default(); MORK_COLUMN_PLANTS];
                let (count, ready) = api.column_plants(col, &mut out).expect("column_plants ok");
                if ready {
                    *cached = Some(out[..count as usize].to_vec());
                }
            }
        };

        // 1. First visit: follow `col`, receive initial standing mask 0, and cache the drawn tree.
        assert_eq!(api.look_from(col.key(), MorkViewDistance::cube(0)), MorkResult::Ok);
        assert_eq!(api.want_chunk(col.key()), MorkResult::Ok);
        api.apply(Event::ColumnState { column: col, state: ColumnState { version: 0, hash: 0 }, parcel: None });
        sync_cache(api, &mut cached);
        let initial = cached.as_ref().expect("initial visit caches standing plants");
        assert_eq!(initial.len(), full_count as usize);
        assert!(initial.iter().any(|p| p.cell == felled_cell), "tree is standing on first visit");

        // 2. Leave `col`: replica lets the column go and must dirty it so the client drops its slot.
        assert_eq!(api.unwant_chunk(col.key()), MorkResult::Ok);
        assert!(!api.replica.as_ref().expect("replica").column_is_followed(col));
        sync_cache(api, &mut cached);
        assert!(
            cached.is_none(),
            "letting go of a faceted column must dirty it so the client invalidates its cached slot"
        );

        // 3. Another player fells `felled_cell` while away; return BEFORE the fresh mask arrives.
        assert_eq!(api.want_chunk(col.key()), MorkResult::Ok);
        sync_cache(api, &mut cached);
        assert!(
            cached.is_none(),
            "returned column before its new mask arrives must stay not ready and never redraw the stale tree"
        );

        // 4. Fresh `ColumnState` with the felled mask arrives: cache populates without `felled_cell`.
        let felled_mask = 1u8 << felled_cell;
        let parcel = api.shared.inbox.put(&[felled_mask]).expect("free inbox buffer");
        let state = ColumnState { version: 1, hash: column_hash(&[SEEDED; AREA], felled_mask) };
        api.apply(Event::ColumnState { column: col, state, parcel: Some(parcel) });
        sync_cache(api, &mut cached);
        let returned = cached.as_ref().expect("answered column is ready on return");
        assert_eq!(returned.len(), (full_count - 1) as usize);
        assert!(returned.iter().all(|p| p.cell != felled_cell), "tree felled while away must never be drawn on return");
    }

    #[test]
    fn a_plants_damage_is_shown_whoever_struck_it_until_the_server_tells_no_more_of_it() {
        use mork_core::cracks::CRACK_TICKS;
        use mork_core::protocol::struck_tick;
        use mork_core::world::coords::AREA;
        use mork_core::world::sky::{ColumnState, SEEDED, column_hash};

        let mut fx = StateFixture::start_faceted();
        let api = fx.api();
        let (_, id, _) = planted_column(api);
        let shown = |api: &mut CoreApi| {
            let mut out = [MorkPlantInstance::default(); MORK_COLUMN_PLANTS];
            let (n, ready) = api.column_plants(id.column, &mut out).expect("column_plants");
            assert!(ready);
            let plant = out[..n as usize].iter().find(|p| p.cell == id.cell).expect("plant present");
            (plant.damage_stage, plant.damage_side)
        };
        let dirty = |api: &mut CoreApi| {
            let mut columns = [MorkColumnPos { cx: 0, cz: 0 }; 8];
            let (n, overflow) = api.drain_dirty_plant_columns(&mut columns).expect("drain");
            assert!(!overflow);
            columns[..n as usize].contains(&MorkColumnPos { cx: id.column.x, cz: id.column.z })
        };
        let word = |stage, side| DamageWord::Plant(PlantWord { plant: id, stage, side });

        api.apply(Event::Crack { tick: 100, word: word(1, 6) });
        assert_eq!(api.look_from(id.column.key(), MorkViewDistance::cube(0)), MorkResult::Ok);
        assert_eq!(api.want_chunk(id.column.key()), MorkResult::Ok);
        let state = ColumnState { version: 0, hash: column_hash(&[SEEDED; AREA], 0) };
        api.apply(Event::ColumnState { column: id.column, state, parcel: None });
        assert_eq!(shown(api), (0, 0), "a word from before the column was followed is not taken");
        dirty(api);

        // Someone else's blow, as the server tells everyone.
        api.apply(Event::Crack { tick: 100, word: word(1, 6) });
        assert_eq!((shown(api), dirty(api)), ((1, 6), true));
        api.apply(Event::Crack { tick: 102, word: word(1, 6) });
        assert!(!dirty(api), "told again, it is drawn as it is");

        // One's own, by the answer to it.
        api.shared.record_tick(104);
        api.plant_strikes.record_sent(9, id);
        let struck = |seq, stage, side, tick| BuildOutcome::Struck { seq, stage, side, tick: struck_tick(tick) };
        api.hear_build_outcome(struck(9, 2, 7, 104));
        assert_eq!((shown(api), dirty(api)), ((2, 7), true));

        // Someone struck again and all are told so before the answer to the player's blow is here, and once more.
        api.shared.record_tick(108);
        api.apply(Event::Crack { tick: 108, word: word(3, 4) });
        assert_eq!((shown(api), dirty(api)), ((3, 4), true));
        api.plant_strikes.record_sent(10, id);
        for time in ["late", "repeated"] {
            api.hear_build_outcome(struck(10, 2, 7, 106));
            assert_eq!((shown(api), dirty(api)), ((3, 4), false), "a {time} answer to a blow of before");
        }
        // The answer to a blow after what all were told is news, and what was true before it is not.
        api.plant_strikes.record_sent(11, id);
        api.hear_build_outcome(struck(11, 3, 5, 110));
        assert_eq!((shown(api), dirty(api)), ((3, 5), true));
        api.apply(Event::Crack { tick: 109, word: word(3, 4) });
        assert_eq!((shown(api), dirty(api)), ((3, 5), false), "a late word to all");
        // One said to be of long after the newest tick heard would hold off all that comes before it. It can only be
        // of before the server's first tick, and says nothing.
        for (seq, tick) in [(12, 1_000), (13, 1 << 26)] {
            api.plant_strikes.record_sent(seq, id);
            api.hear_build_outcome(struck(seq, 1, 1, tick));
            assert_eq!((shown(api), dirty(api)), ((3, 5), false), "a blow of the tick {tick}, long ahead");
            assert_eq!(api.plant_strikes.take(seq), None, "the strike is answered all the same");
        }

        let expire = |api: &mut CoreApi, now| api.replica.as_mut().expect("held").expire_cracks(now);
        expire(api, 110 + CRACK_TICKS - 1);
        assert_eq!((shown(api), dirty(api)), ((3, 5), false));
        expire(api, 110 + CRACK_TICKS);
        assert_eq!((shown(api), dirty(api)), ((0, 0), true));

        // As a shot states it.
        let struck = MorkStruckPlant { cx: id.column.x, cz: id.column.z, cell: id.cell, stage: 3, side: 1 };
        for wrong in [
            MorkStruckPlant { stage: 0, ..struck },
            MorkStruckPlant { stage: 4, ..struck },
            MorkStruckPlant { side: 8, ..struck },
            MorkStruckPlant { cell: 4, ..struck },
        ] {
            assert_eq!(api.show_struck_plants(&[struck, wrong]), MorkResult::BadArgument);
        }
        assert_eq!(shown(api), (0, 0), "none of a wrong list is taken");
        assert_eq!(api.show_struck_plants(&[struck]), MorkResult::Ok);
        assert_eq!(shown(api), (3, 1));
    }
}
