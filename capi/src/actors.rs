//! The content and the actors as the C API holds them. The content block, which the client lends
//! once, holds everything its loaded content becomes (D-VJ4AJBXXRDPTBKNA): the record C reads
//! (`MorkContent`: identity, palette, block colours, worldgen, habitus table, the client's resolved
//! references), then the actor kinds when an asset folder is given. The actors' table sits in the
//! session block, after the world's slots. Both blocks are the client's memory, measured before it
//! allocates them by the code that fills them, and nothing here allocates once they are filled.

// The content and the table are placed in, and read back from, memory the client owns.
#![allow(unsafe_code)]

use std::path::Path;
use std::sync::Arc;

use mork_core::actors::arena::{Arena, Full};
#[cfg(any(test, feature = "test-inputs"))]
use mork_core::actors::compose::ActorInput;
use mork_core::actors::manifest::KindFiles;
use mork_core::actors::manifest::Manifest;
use mork_core::actors::position::MorkPosition;
use mork_core::actors::rig::LoadError;
use mork_core::actors::rigs::Rigs;
use mork_core::actors::stamp::Stamp;
use mork_core::actors::table::{
    ActorError, FirstPerson, MorkActorHandle, MorkActorMesh, MorkActorsView, MorkFirstPersonEye, Table,
};
use mork_core::announcement::MorkAnnouncement;
use mork_core::build::BuildKind;
use mork_core::content::{
    ActorLodLevel, ActorPoseRate, CacheNotes, ClientContent, ClientReferences, ContentCache, ContentOrigin,
    CrowdFraming, HuntTable, Local, MorkHabitusTable, SharedContent, StrikeContent, WieldedLights,
};
use mork_core::identity::MorkContentIdentity;
use mork_core::movement::{ActorState, duration_ticks};
use mork_core::net::trust::Fingerprint;
use mork_core::protocol::{ActorWire, ActorsHeader};
use mork_core::session::{self, BLOCK_ALIGNMENT, MorkSessionSpec, ShadeSizing};
use mork_core::world::block::{MorkBlockId, MorkBlockTable};
use mork_core::world::buildings::trim::TrimLibrary;
use mork_core::world::day::Day;
use mork_core::world::light::ActorLight;
use mork_core::world::map::Map;
use mork_core::world::mesh::trim::{TRIM_COLOURS, TRIM_REACH_METRES};
use mork_core::world::plants::PlantRules;
use mork_core::world::worldgen::{MorkSteppedGround, MorkWorldgen};

use crate::crowd::{Crowd, CrowdError};
use crate::remotes::{Easing, RemoteTerrain, Remotes};
use crate::settings::{MORK_BLOCK_KINDS, srgb};
use crate::state::{MorkDecline, MorkResult};
use crate::told::ToldActor;

/// A bone's floats in the palette: a row-major 3x4 transform, three RGBA texels. Restated here, as
/// the header lists this crate's constants only.
pub const MORK_FLOATS_PER_BONE: u32 = 12;
/// The most actor kinds content may name, which a renderer sizes its per-kind state by.
pub const MORK_MAX_ACTOR_KINDS: usize = 64;
/// The most meshes a kind is drawn by: its own and the levels derived from it, which a renderer sizes its per-level
/// state by.
pub const MORK_MAX_ACTOR_LEVELS: usize = 4;
/// `MorkContent::actor_kind` for a mix of the kinds: a number no kind has, as none reaches
/// `MORK_MAX_ACTOR_KINDS`; no assertion holds it there, as clippy refuses one that cannot fail.
pub const MORK_ACTOR_KIND_MIXED: u32 = u32::MAX;
const _: () = assert!(MORK_FLOATS_PER_BONE == mork_core::actors::table::MORK_FLOATS_PER_BONE);
const _: () = assert!(MORK_MAX_ACTOR_KINDS == mork_core::content::MORK_MAX_ACTOR_KINDS);
const _: () = assert!(MORK_MAX_ACTOR_LEVELS == mork_core::content::MAX_ACTOR_LOD_LEVELS + 1);

/// The colours a building's trim may name, spelled again as a literal for the header.
pub const MORK_TRIM_COLOURS: usize = 64;
const _: () = assert!(MORK_TRIM_COLOURS == TRIM_COLOURS);
/// How far off trim is drawn, in metres, by a triangle's reach from 1 on.
pub const MORK_TRIM_EDGE_METRES: u32 = 15;
pub const MORK_TRIM_FINE_METRES: u32 = 24;
pub const MORK_TRIM_SMALL_METRES: u32 = 40;
pub const MORK_TRIM_WIDE_METRES: u32 = 80;
const _: () = assert!(matches!(
    TRIM_REACH_METRES,
    [MORK_TRIM_EDGE_METRES, MORK_TRIM_FINE_METRES, MORK_TRIM_SMALL_METRES, MORK_TRIM_WIDE_METRES]
));

/// The content a client runs, as the content block holds it and C reads it
/// (`mork_core_content`): what the shared content and the client's references in it become.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MorkContent {
    /// What the content is, which a server's announcement is judged against.
    pub identity: MorkContentIdentity,
    /// Which of the core's content loads this is, from 1. What is made from held content is made
    /// from this one load of it: the next may differ by the client's own files, which the identity
    /// does not cover.
    pub load: u64,
    /// What each block id is (whether it stops light and actors, the light it makes) and how many
    /// ids the palette has.
    pub blocks: MorkBlockTable,
    /// Each block id's colour, sRGB from 0 to 1; air's and those past the palette are unused.
    pub block_colours: [[f32; 4]; MORK_BLOCK_KINDS],
    /// The colours of buildings' trim by number, sRGB from 0 to 1; those past the content's are unused.
    pub trim_colours: [[f32; 4]; MORK_TRIM_COLOURS],
    /// What the world's generator places.
    pub worldgen: MorkWorldgen,
    /// Each kind's habitus, and the players' kind, whose habitus is how the player walks and where
    /// its eyes are, which the camera looks out from and the core aims from. Its fields keep the
    /// names of the habitus in `actors.json`, so their units are in their docs: `eye_height` and
    /// `reach` are metres.
    pub habitus: MorkHabitusTable,
    /// The block the player places.
    pub place_block: MorkBlockId,
    /// How many slots a character's kit has, from 1 to `MORK_MAX_KIT_SLOTS`: the hands an input may
    /// choose are the slots below it.
    pub kit_slots: u8,
    /// The number of the kind every one of the client's own actors is, or `MORK_ACTOR_KIND_MIXED`.
    pub actor_kind: u32,
    /// How many of the client's own actors are of each kind, by kind number, when the content states the mix by kind;
    /// all zero otherwise.
    pub actor_counts: [u32; MORK_MAX_ACTOR_KINDS],
    /// Milliseconds a held break pauses on the client after a plant breaks; 0 when no pause is configured.
    pub strike_after_break_ms: u32,
}

/// Converts a validated non-negative duration in seconds (`<= MAX_BASH_INTERVAL_S`) to milliseconds.
#[allow(clippy::float_arithmetic, clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn seconds_to_ms(seconds: f32) -> u32 {
    (seconds * 1000.0).round() as u32
}

impl MorkContent {
    fn of(shared: &SharedContent, references: &ClientReferences, load: u64) -> Self {
        let mut block_colours = [[0.0; 4]; MORK_BLOCK_KINDS];
        // Air is id 0, so the blocks in id order fill from 1.
        for (colour, (_, block)) in block_colours.iter_mut().skip(1).zip(shared.blocks().in_id_order()) {
            let [r, g, b] = srgb(block.block.colour);
            *colour = [r, g, b, 1.0];
        }
        let mut trim_colours = [[0.0; 4]; TRIM_COLOURS];
        for (colour, given) in trim_colours.iter_mut().zip(shared.buildings().trim_colours.values()) {
            let [r, g, b] = srgb(*given);
            *colour = [r, g, b, 1.0];
        }
        let strike = shared.actors().player_strike();
        Self {
            identity: MorkContentIdentity::of(shared),
            load,
            blocks: shared.table(),
            block_colours,
            trim_colours,
            worldgen: shared.worldgen(),
            habitus: shared.actors().habitus_table(),
            place_block: references.place_block,
            kit_slots: shared.items().kit_slots,
            actor_kind: references.actor_kind.map_or(MORK_ACTOR_KIND_MIXED, u32::from),
            actor_counts: references.actor_counts,
            strike_after_break_ms: strike.map_or(0, |s| seconds_to_ms(s.after_break_s)),
        }
    }
}

/// Why content could not be measured or loaded: the result, whether it is a reason to decline the
/// join at hand (DESIGN part 3's table; `MorkDecline::None` when it is not the content's doing),
/// the reason in words for the client's log, and, if the join is declined for it, the detail the
/// client logs and the one the server is told: the asset pack and its digests, or the content's
/// file and the value refused, by their names in the content. The `why` may name the client's own
/// folders; neither detail does, and `told` holds nothing else of the client's computer either
/// (D-4SQBHPR4NLSROU5T), as each failure that is a reason to decline is built with details of its
/// own, and a failure that is not has none (B-OJRN6UC4H47BCUOS).
#[derive(Debug)]
pub struct ContentFailure {
    pub result: MorkResult,
    pub decline: MorkDecline,
    pub why: String,
    pub detail: String,
    pub told: String,
}

impl ContentFailure {
    /// A failure that is no reason to decline a join: the server is told nothing of it.
    pub(crate) fn of(result: MorkResult, why: impl Into<String>) -> Self {
        Self { result, decline: MorkDecline::None, why: why.into(), detail: String::new(), told: String::new() }
    }

    /// A reason to decline the join: `why` for the client's log, and `detail`, which names no folder
    /// of the client's and nothing else of its computer, for its log and the server alike.
    fn declining(decline: MorkDecline, why: impl Into<String>, detail: impl Into<String>) -> Self {
        let detail = detail.into();
        Self { result: MorkResult::BadContent, decline, why: why.into(), told: detail.clone(), detail }
    }

    /// Content the client's own folder holds wrongly, or files that are not as measured.
    fn broken(why: &impl ToString) -> Self {
        Self::of(MorkResult::BadContent, why.to_string())
    }

    /// Content this client cannot run, for a reason that names nothing of the client's: the log and
    /// the server are told the same.
    fn unusable(why: impl Into<String>) -> Self {
        let why = why.into();
        Self::declining(MorkDecline::ContentUnusable, why.clone(), why)
    }
}

/// A kind's files that did not load: broken when the files are at fault, unusable when the shared
/// content asks for what they do not hold.
impl From<LoadError> for ContentFailure {
    fn from(error: LoadError) -> Self {
        match error {
            LoadError::Broken(why) => Self::broken(&why),
            LoadError::Unusable { why, told } => Self::declining(MorkDecline::ContentUnusable, why, told),
        }
    }
}

/// Where a content load reads from, the one way it does (slice/cache, DESIGN part 4, "Loaded one
/// way"): the shared content `identity` from the content cache, under `install` or under `server`'s
/// fingerprint and no other server's, and the client's own files, `client.json` among them, from
/// `content_dir`, its own folder, and never from the cache.
pub struct ContentSource<'a> {
    pub cache: &'a ContentCache,
    pub identity: MorkContentIdentity,
    pub server: Option<Fingerprint>,
    pub content_dir: &'a Path,
}

/// The content as read for placing: the shared content and the cache entry it came from, the
/// client's references in it, the levels an actor's mesh is drawn at
/// (`world.actor_lod`), how often the far ones are posed (`world.actor_pose`), the most vertices of a mesh drawn depth
/// first (`world.actor_depth_first_vertices`), and the kinds' files when an asset folder is given.
struct ContentFiles {
    shared: SharedContent,
    origin: ContentOrigin,
    references: ClientReferences,
    lods: Vec<ActorLodLevel>,
    pose: ActorPoseRate,
    depth_first_vertices: u32,
    framing: Option<CrowdFraming>,
    kinds: Option<Vec<KindFiles>>,
}

impl ContentFiles {
    /// Reads the content `source` names, and the kinds' files under `assets_dir`, if one is given.
    /// An entry missing, or no longer its key, is the client's own failure, no reason to decline a
    /// join (DESIGN part 3's table).
    fn read(
        source: &ContentSource<'_>,
        assets_dir: Option<&Path>,
        notes: &mut CacheNotes,
    ) -> Result<Self, ContentFailure> {
        let (shared, origin) =
            source.cache.load(source.identity, source.server, notes).map_err(|why| ContentFailure::broken(&why))?;
        let content_dir = source.content_dir;
        let client = ClientContent::load(content_dir).map_err(|why| ContentFailure::broken(&why))?;
        let references = client.resolve(&shared).map_err(|why| {
            ContentFailure::declining(MorkDecline::ContentUnusable, format!("{}: {why}", content_dir.display()), why)
        })?;
        let kinds = assets_dir.map(|assets_dir| kind_files(&shared, assets_dir)).transpose()?;
        let framing = client
            .world
            .crowd_bands
            .framing(&client.world.actor_lod, client.world.actor_pose)
            .map_err(|why| ContentFailure::broken(&why))?;
        let (lods, pose) = (client.world.actor_lod, client.world.actor_pose);
        let depth_first_vertices = client.world.actor_depth_first_vertices;
        Ok(Self { shared, origin, references, lods, pose, depth_first_vertices, framing, kinds })
    }

    /// Places the content in `arena`, the record first, then the day, the items' lights, then the kinds, each with
    /// its mesh's derived levels. The record says it is the `load`th of the core's.
    fn place<'a>(&self, arena: &Arena<'a>, load: u64) -> Result<Held<'a>, LoadError> {
        let content = arena.place(MorkContent::of(&self.shared, &self.references, load))?;
        let day = arena.place(self.shared.time().day())?;
        let lights = arena.place(self.shared.items().wielded_lights())?;
        let hunt = arena.place(self.shared.actors().hunt_table())?;
        let rigs = self
            .kinds
            .as_deref()
            .map(|kinds| Rigs::load(arena, kinds, &self.lods))
            .transpose()?
            .map(|rigs| rigs.with_far_pose(self.pose).with_depth_first(self.depth_first_vertices));
        let map = self.shared.map().map(Arc::new);
        let trim = map.as_ref().map(|map| Arc::new(self.shared.trim(&map.buildings)));
        let plants = self.shared.plants().map(Arc::new);
        let strike = self.shared.actors().player_strike();
        Ok(Held {
            content,
            day,
            lights,
            hunt,
            rigs,
            map,
            trim,
            plants,
            strike,
            origin: self.origin,
            framing: self.framing,
        })
    }
}

/// The kinds' files under the unpacked assets, each kind of `shared` looked up in the release's
/// manifest beside them, once the folder's stamp says it holds the asset packs and the manifest
/// `shared` wants. A folder short of them tells the server the asset pack and the digests, wanted
/// and found, and not the folder.
fn kind_files(shared: &SharedContent, assets_dir: &Path) -> Result<Vec<KindFiles>, ContentFailure> {
    let missing = |why, detail| ContentFailure::declining(MorkDecline::AssetPackMissing, why, detail);
    let assets = shared.assets();
    let stamp = Stamp::load(assets_dir).map_err(|why| {
        let first = assets.asset_packs.iter().next();
        let detail = first.map_or_else(
            || format!("the manifest at {} is not unpacked", assets.manifest),
            |(name, digest)| format!("asset pack {name} at {digest} is not unpacked"),
        );
        missing(why.clone(), detail)
    })?;
    stamp
        .validate_against_assets(assets)
        .map_err(|why| missing(format!("{}: {why}", assets_dir.display()), why.clone()))?;
    let manifest = Manifest::load(assets_dir).map_err(|why| ContentFailure::broken(&why))?;
    Ok(manifest.kind_files(assets_dir, shared)?)
}

/// The bytes the content block must have for the content and assets as they are now; with no
/// asset folder, for the content without its kinds. Content whose block is past `allowance_bytes`,
/// what the client's memory budget leaves it, is content this client cannot run.
pub fn content_footprint(
    source: &ContentSource<'_>,
    assets_dir: Option<&Path>,
    allowance_bytes: u64,
    notes: &mut CacheNotes,
) -> Result<usize, ContentFailure> {
    let files = ContentFiles::read(source, assets_dir, notes)?;
    let bytes = Arena::measure(|arena| files.place(arena, 0).map(drop))?;
    if u64::try_from(bytes).expect("a usize is within a u64") > allowance_bytes {
        // The server is told the need and which limit it passed; the limit's amount is this computer's own.
        let takes = format!("the content takes {bytes} bytes");
        let mut failure = ContentFailure::unusable(format!(
            "{takes}, past the {allowance_bytes} the client's memory budget leaves it"
        ));
        failure.told = format!("{takes}, more than this client's memory budget leaves it");
        return Err(failure);
    }
    Ok(bytes)
}

impl From<ActorError> for MorkResult {
    fn from(error: ActorError) -> Self {
        match error {
            ActorError::UnknownKind | ActorError::BadArgument => Self::BadArgument,
            ActorError::Full => Self::NoRoom,
            ActorError::StaleHandle => Self::StaleHandle,
        }
    }
}

/// Loaded content, in the content block: the record, the day the sky is computed from, the light of
/// each item an actor may wield, and the kinds when an asset folder was given. The record's identity is the one a session's world must
/// announce (D-VJ4AJBXXRDPTBKNA).
struct Held<'a> {
    content: &'a MorkContent,
    day: &'a Day,
    lights: &'a WieldedLights,
    /// How each kind hunts, which the server's actors are drawn by.
    hunt: &'a HuntTable,
    rigs: Option<Rigs<'a>>,
    /// The resolved map from shared content, kept outside the content arena so it drops cleanly
    /// on `release_content` and is what the session's squares are made from when a faceted session opens.
    map: Option<Arc<Map>>,
    /// What the map's buildings wear over their blocks, handed to the workers with it.
    trim: Option<Arc<TrimLibrary>>,
    /// The resolved plant rules from shared content for faceted worlds, dropped on `release_content`.
    plants: Option<Arc<PlantRules>>,
    /// How a player strikes, if the content lets one.
    strike: Option<StrikeContent>,
    /// The cache entry it was loaded from, `install` or a server's: held content serves a join
    /// only when it is `install` or the announcing server's (DESIGN part 4, "Each server's content
    /// is kept apart").
    origin: ContentOrigin,
    /// The bands the client's content frames its own crowd in, or `None` for the grid.
    framing: Option<CrowdFraming>,
}

/// How many of the server's actors in `table`, which `crowd` shares, but `own`, the player's own, the last pump drew
/// within `metres` of it, measured level: 0 when `own` was not drawn.
pub(crate) fn told_near_own(table: &Table<'_>, crowd: &Crowd<'_>, own: MorkActorHandle, metres: f32) -> u32 {
    let drawn = || table.row_handles().iter().zip(table.placements());
    let Some((_, about)) = drawn().find(|(handle, _)| **handle == own) else { return 0 };
    let near = |offset: [f32; 3]| (offset[0] - about.offset[0]).hypot(offset[2] - about.offset[2]) <= metres;
    let told = drawn().filter(|&(&handle, at)| handle != own && !crowd.is_ours(handle) && near(at.offset));
    u32::try_from(told.count()).expect("the slots are counted in a u32")
}

/// Metres over an actor's feet that its middle, where a beam is judged to light it, stands.
const MIDDLE_M: f32 = 1.0;

/// How many of `crowd` — or, when no crowd stands, of the server's actors but those of the `players`' kind — the last
/// pump drew at the nearest level of detail, relative to `camera`, have their middle where `lit` says a beam lights,
/// and how many of those `submitted`, a word a row of `table`, has not: 0 for a row the renderer left out, and a row
/// past its end counts as left out.
pub(crate) fn near_lit(
    table: &Table<'_>,
    crowd: &Crowd<'_>,
    players: Option<u8>,
    camera: &MorkPosition,
    lit: impl Fn(&MorkPosition) -> bool,
    submitted: &[u32],
) -> (u32, u32) {
    let uses_crowd = !crowd.is_empty();
    let near = table.ranges().iter().step_by(table.view().level_count as usize).enumerate();
    let near = near
        .filter(|&(kind, _)| uses_crowd || players.is_none_or(|players| kind != usize::from(players)))
        .map(|(_, range)| range);
    let rows = near.flat_map(|range| range.first_row as usize..(range.first_row + range.rows) as usize);
    let beamed = rows.filter(|&row| !uses_crowd || crowd.is_ours(table.row_handles()[row])).filter(|&row| {
        let [x, y, z] = table.placements()[row].offset;
        camera.moved([x, y + MIDDLE_M, z]).is_some_and(|at| lit(&at))
    });
    beamed.fold((0, 0), |(count, left_out), row| {
        (count + 1, left_out + u32::from(submitted.get(row).is_none_or(|&word| word == 0)))
    })
}

/// The actors a session draws: the client's own crowd and the server's actors up to the client's most, laid from two
/// declared bounds and the server's announcement (D-PSG42SGCEEZ762OS), never resized.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Drawn {
    pub crowd: u32,
    /// The most of the server's actors drawn at once: the slots it announces, up to the client's `remote_actors`.
    pub remotes: u32,
}

impl Drawn {
    /// What `spec` draws of a server announcing `announced` slots: none when it draws no actor of either
    /// population; a `BadArgument` when its two bounds together pass `MAX_DRAWN_ACTORS`, however many the server
    /// announces.
    pub(crate) fn of(spec: &MorkSessionSpec, announced: u32) -> Result<Option<Self>, MorkResult> {
        if spec.actors == 0 && spec.remote_actors == 0 {
            return Ok(None);
        }
        spec.actors
            .checked_add(spec.remote_actors)
            .filter(|declared| *declared <= mork_core::content::MAX_DRAWN_ACTORS)
            .ok_or(MorkResult::BadArgument)?;
        Ok(Some(Self { crowd: spec.actors, remotes: spec.remote_actors.min(announced) }))
    }

    /// The table's slots: the crowd's rows and the server's actors'.
    pub(crate) fn slots(self) -> u32 {
        self.crowd + self.remotes
    }
}

/// The held content and the actors of a core: the content once loaded, and the table while a
/// session with actors is open. Both borrow the content and session blocks, which the client keeps
/// until it is told it may have them back.
pub struct Actors {
    /// How the other players are drawn following the server, from the client's content.
    easing: Easing,
    content: Option<Held<'static>>,
    /// How many times content has been loaded.
    loads: u64,
    table: Option<Table<'static>>,
    /// The other players the server tells of, drawn in the table, and the player's own.
    remotes: Option<Remotes<'static>>,
    /// The generation the next session's table starts at, kept apart from the session block so
    /// that a handle from one session names nothing in the next.
    next_generation: u32,
    /// Room for the client's own crowd, which a bench or trial sets and ordinary play does not: scripted here,
    /// never by a client.
    crowd: Option<Crowd<'static>>,
}

impl Actors {
    pub fn new(easing: Easing) -> Self {
        Self { easing, content: None, loads: 0, table: None, remotes: None, next_generation: 0, crowd: None }
    }

    pub const fn easing(&self) -> Easing {
        self.easing
    }

    /// Loads the content into `block`; a second load before a release is an error.
    ///
    /// # Safety
    /// `block` must be valid for writes of `len` bytes and stay untouched by the client until
    /// `release_content` has succeeded or the core is shut down.
    pub unsafe fn load_content(
        &mut self,
        block: *mut u8,
        len: usize,
        source: &ContentSource<'_>,
        assets_dir: Option<&Path>,
        notes: &mut CacheNotes,
    ) -> Result<(), ContentFailure> {
        if self.content.is_some() {
            return Err(ContentFailure::of(MorkResult::BadState, "content is already loaded"));
        }
        let files = ContentFiles::read(source, assets_dir, notes)?;
        // SAFETY: from the caller; the block outlives what is placed in it, which is dropped before
        // it is given back.
        let arena = unsafe { Arena::fill(block, len) }
            .ok_or_else(|| ContentFailure::of(MorkResult::BadBlock, "the block is null or misaligned"))?;
        let held = files.place(&arena, self.loads + 1)?;
        self.loads += 1;
        self.content = Some(held);
        Ok(())
    }

    /// Lets the content block go; the caller has made sure no session is open.
    pub fn release_content(&mut self) {
        debug_assert!(self.table.is_none(), "a session's table is built for the content");
        self.content = None;
    }

    /// The held content's record.
    pub fn content(&self) -> Option<&'static MorkContent> {
        self.content.as_ref().map(|held| held.content)
    }

    /// The held content's resolved map, if the content defines one.
    pub fn map(&self) -> Option<&Arc<Map>> {
        self.content.as_ref().and_then(|held| held.map.as_ref())
    }

    /// What the map's buildings wear; nothing without content or a map.
    pub fn trim(&self) -> Arc<TrimLibrary> {
        self.content.as_ref().and_then(|held| held.trim.clone()).unwrap_or_default()
    }

    /// The map a session of the held content makes its squares of; `None` on old ground, or without content.
    pub fn new_ground_map(&self) -> Option<Arc<Map>> {
        self.content().filter(|content| content.worldgen.is_faceted()).and_then(|_| self.map().map(Arc::clone))
    }

    /// The held content's resolved plant rules, if the content defines faceted plants.
    pub fn plants(&self) -> Option<&Arc<PlantRules>> {
        self.content.as_ref().and_then(|held| held.plants.as_ref())
    }

    /// The ticks from one strike of a player to the next the server takes, as it counts them; 0 with no such strike.
    pub fn strike_interval_ticks(&self, tick_hz: u32) -> u64 {
        let strike = self.content.as_ref().and_then(|held| held.strike);
        strike.map_or(0, |strike| duration_ticks(strike.interval_s, tick_hz))
    }

    /// The held content's identity, and the cache entry it was loaded from.
    pub fn held(&self) -> Option<(MorkContentIdentity, ContentOrigin)> {
        self.content.as_ref().map(|held| (held.content.identity, held.origin))
    }

    /// The held content's day: its game time factor, start and phases.
    pub fn day(&self) -> Option<&'static Day> {
        self.content.as_ref().map(|held| held.day)
    }

    /// The light of each item an actor may wield, by its number, in the held content.
    pub fn wielded_lights(&self) -> Option<&'static WieldedLights> {
        self.content.as_ref().map(|held| held.lights)
    }

    /// The held kinds: none while no content is held, or content was loaded without an asset folder.
    fn rigs(&self) -> Option<&Rigs<'static>> {
        self.content.as_ref().and_then(|held| held.rigs.as_ref())
    }

    pub(crate) fn table(&self) -> Option<&Table<'static>> {
        self.table.as_ref()
    }

    pub(crate) fn table_and_rigs(&self) -> Option<(&Table<'static>, &Rigs<'static>)> {
        let rigs = self.rigs()?;
        Some((self.table.as_ref()?, rigs))
    }

    /// The flashlight-shading buffers a session block needs for `spec` and `announcement`: none when
    /// no actors are drawn, otherwise sized to the drawn table's slots and the largest rig's bones.
    pub(crate) fn shade_sizing(
        &self,
        spec: &MorkSessionSpec,
        announcement: &MorkAnnouncement,
    ) -> Result<ShadeSizing, MorkResult> {
        let held = self.content.as_ref().ok_or(MorkResult::BadState)?;
        if held.content.identity != announcement.content {
            return Err(MorkResult::OtherContent);
        }
        let Some(drawn) = Drawn::of(spec, announcement.actors)? else {
            return Ok(ShadeSizing::NONE);
        };
        let rigs = self.rigs().ok_or(MorkResult::BadState)?;
        let max_bones = u32::try_from(rigs.max_bones).map_err(|_| MorkResult::BadArgument)?;
        Ok(ShadeSizing { actors: drawn.slots(), max_bones })
    }

    /// Where the table starts in a session block, and the whole block's size. A session needs held
    /// content, actors or none, as its world reads the palette and worldgen from it; with content of
    /// another identity than the announced world's any session is an error: the client is to
    /// release it and load the world's.
    fn session_layout(
        &self,
        spec: &MorkSessionSpec,
        announcement: &MorkAnnouncement,
    ) -> Result<(usize, usize), MorkResult> {
        let held = self.content.as_ref().ok_or(MorkResult::BadState)?;
        let content = held.content;
        if content.identity != announcement.content {
            return Err(MorkResult::OtherContent);
        }
        let world_only = session::footprint(spec).ok_or(MorkResult::BadArgument)?.next_multiple_of(BLOCK_ALIGNMENT);
        let Some(drawn) = Drawn::of(spec, announcement.actors)? else {
            return Ok((world_only, world_only));
        };
        let rigs = self.rigs().ok_or(MorkResult::BadState)?;
        let max_bones = u32::try_from(rigs.max_bones).map_err(|_| MorkResult::BadArgument)?;
        let shade = ShadeSizing { actors: drawn.slots(), max_bones };
        let world = session::footprint_with_shade(spec, shade)
            .ok_or(MorkResult::BadArgument)?
            .next_multiple_of(BLOCK_ALIGNMENT);
        let actors = Arena::measure(|arena| {
            Self::lay(arena, drawn, rigs, 1)?;
            let (slots, allowance) = (announcement.actors as usize, drawn.remotes as usize);
            Remotes::new(arena, slots, allowance, self.easing, &content.habitus, held.hunt, 1).map(drop)
        })
        .map_err(|_| MorkResult::BadArgument)?;
        Ok((world, world + actors))
    }

    /// The table of `drawn`'s slots and the room for the crowd, in `arena`: the one arithmetic that measures the block
    /// and fills it.
    pub(crate) fn lay<'a>(
        arena: &Arena<'a>,
        drawn: Drawn,
        rigs: &Rigs<'_>,
        first_generation: u32,
    ) -> Result<(Table<'a>, Crowd<'a>), Full> {
        Ok((Table::new(arena, drawn.slots(), rigs, first_generation)?, Crowd::new(arena, drawn.crowd)?))
    }

    /// The bytes of a session block for `spec`: the world's, then the actors' table and the room for the crowd.
    pub fn session_footprint(
        &self,
        spec: &MorkSessionSpec,
        announcement: &MorkAnnouncement,
    ) -> Result<usize, MorkResult> {
        self.session_layout(spec, announcement).map(|(_, total)| total)
    }

    /// Checks a session block can take the table, before the world is started in it.
    pub fn check_session(&self, len: usize, spec: &MorkSessionSpec, announcement: &MorkAnnouncement) -> MorkResult {
        match self.session_layout(spec, announcement) {
            Ok((_, total)) if len < total => MorkResult::BadBlock,
            Ok(_) => MorkResult::Ok,
            Err(error) => error,
        }
    }

    /// Places the table in the session block, after the world, for a server of `tick_hz`; `check_session` has
    /// accepted it.
    ///
    /// # Safety
    /// As `CoreApi::begin_session`'s block.
    pub unsafe fn begin_session(
        &mut self,
        block: *mut u8,
        len: usize,
        spec: &MorkSessionSpec,
        announcement: &MorkAnnouncement,
        tick_hz: u32,
    ) {
        let Ok(Some(drawn)) = Drawn::of(spec, announcement.actors) else {
            return;
        };
        let held = self.content.as_ref();
        let (Ok((offset, _)), Some(rigs), Some(content)) =
            (self.session_layout(spec, announcement), held.and_then(|held| held.rigs.as_ref()), held)
        else {
            unreachable!("`check_session` accepted the spec, which needs the content and its rigs");
        };
        // SAFETY: from the caller; `offset` is inside the block, at the block alignment, and the
        // world's part ends before it.
        let arena = unsafe { Arena::fill(block.add(offset), len - offset) }.expect("a block at the block alignment");
        let (table, crowd) = Self::lay(&arena, drawn, rigs, self.next_generation)
            .expect("the block was checked to fit the table and the crowd");
        let mut remotes = Remotes::new(
            &arena,
            announcement.actors as usize,
            drawn.remotes as usize,
            self.easing,
            &content.content.habitus,
            content.hunt,
            tick_hz,
        )
        .expect("the block was checked to fit the remotes");
        let worldgen = &content.content.worldgen;
        remotes.set_walk(worldgen.walk_limit().filter(|_| worldgen.is_faceted()));
        (self.table, self.crowd, self.remotes) = (Some(table), Some(crowd), Some(remotes));
    }

    /// Drops the table: its block is about to be the client's again.
    pub fn end_session(&mut self) {
        self.remotes = None;
        self.crowd = None;
        if let Some(table) = self.table.take() {
            self.next_generation = table.next_generation();
        }
    }

    /// Kind `kind`'s mesh at level `level`, valid while the content is held; an error when the
    /// content was loaded without its kinds.
    pub fn mesh(&self, kind: u32, level: u32) -> Result<MorkActorMesh, MorkResult> {
        let rigs = self.rigs().ok_or(MorkResult::BadState)?;
        rigs.mesh_view(kind as usize, level as usize).ok_or(MorkResult::BadArgument)
    }

    /// The meshes each kind is drawn by: its own and one for each level `world.actor_lod` derives.
    pub fn level_count(&self) -> Result<u32, MorkResult> {
        let rigs = self.rigs().ok_or(MorkResult::BadState)?;
        Ok(u32::try_from(rigs.levels()).expect("the content bounds the levels"))
    }

    pub fn kind_count(&self) -> Result<u32, MorkResult> {
        let rigs = self.rigs().ok_or(MorkResult::BadState)?;
        Ok(u32::try_from(rigs.kinds.len()).expect("the content bounds the kinds"))
    }

    /// Stands the crowd of `count` on a grid whose low corner is `corner`, or in the content's bands about it, all of
    /// `kind`, or of mixed kinds for `MORK_ACTOR_KIND_MIXED`, and returns the grid's side, or the bands' width, in
    /// metres. One crowd a session, of at most as many actors
    /// as the spec's crowd (`MorkSessionSpec::actors`).
    pub fn stand_crowd(&mut self, count: u32, kind: u32, corner: &MorkPosition) -> Result<f32, MorkResult> {
        let kind = (kind != MORK_ACTOR_KIND_MIXED).then_some(kind);
        self.with_crowd(|crowd, table, rigs, framing| crowd.stand(table, rigs, count, kind, corner, framing))
    }

    /// Stands the crowd of `counts[kind]` actors of each kind on a grid whose low corner is `corner`, or in the
    /// content's bands about it, and returns the grid's side, or the bands' width, in metres. One crowd a session, of at most as many actors as the spec's crowd
    /// (`MorkSessionSpec::actors`).
    pub fn stand_crowd_counts(&mut self, counts: &[u32], corner: &MorkPosition) -> Result<f32, MorkResult> {
        self.with_crowd(|crowd, table, rigs, framing| crowd.stand_counts(table, rigs, counts, corner, framing))
    }

    /// What `stand` makes of the crowd, the table, the kinds' rigs and the content's framing, once the session has
    /// them.
    fn with_crowd(
        &mut self,
        stand: impl FnOnce(
            &mut Crowd<'static>,
            &mut Table<'static>,
            &Rigs<'static>,
            Option<&CrowdFraming>,
        ) -> Result<f32, CrowdError>,
    ) -> Result<f32, MorkResult> {
        let framing = self.content.as_ref().and_then(|held| held.framing.as_ref());
        let rigs = self.content.as_ref().and_then(|held| held.rigs.as_ref());
        match (rigs, self.table.as_mut(), self.crowd.as_mut()) {
            (Some(rigs), Some(table), Some(crowd)) => stand(crowd, table, rigs, framing).map_err(|error| match error {
                CrowdError::Stood => MorkResult::BadState,
                CrowdError::Actor(error) => error.into(),
            }),
            _ => Err(MorkResult::BadState),
        }
    }

    /// `told_near_own` over the table held; 0 while none is, or the server has not told of the player's own actor.
    pub fn told_near_own(&self, metres: f32) -> u32 {
        let own = self.remotes.as_ref().and_then(Remotes::own);
        match (self.crowd.as_ref(), self.table.as_ref(), own) {
            (Some(crowd), Some(table), Some(own)) => told_near_own(table, crowd, own, metres),
            _ => 0,
        }
    }

    /// Scripts the crowd over the next `dt` seconds, if one with an actor stands; whether one did.
    pub fn script_crowd(&mut self, dt: f32) -> Result<bool, MorkResult> {
        let (Some(crowd), Some(table)) = (self.crowd.as_mut(), self.table.as_mut()) else {
            return Ok(false);
        };
        if crowd.is_empty() {
            return Ok(false);
        }
        crowd.script(table, dt)?;
        Ok(true)
    }

    /// How many of the server's actors but the players the last pump carried over the ground (`Remotes::carried`); 0
    /// while no table is held.
    pub fn told_carried(&self) -> u32 {
        self.remotes.as_ref().map_or(0, Remotes::carried)
    }

    /// `near_lit` over the crowd (or the server's actors but the players when no crowd stands) and the table held;
    /// none of either while one is not.
    pub fn near_crowd_lit(
        &self,
        camera: &MorkPosition,
        lit: impl Fn(&MorkPosition) -> bool,
        submitted: &[u32],
    ) -> (u32, u32) {
        let players = self.remotes.as_ref().map(Remotes::player_kind);
        match (self.crowd.as_ref(), self.table.as_ref()) {
            (Some(crowd), Some(table)) => near_lit(table, crowd, players, camera, lit, submitted),
            _ => (0, 0),
        }
    }

    /// Advances and composes the actors relative to `camera`, the player's own seen from `eye` when one is given,
    /// the others' falling bodies against the world `terrain` holds (`Remotes::advance`).
    pub fn pump<S: RemoteTerrain>(
        &mut self,
        dt: f32,
        camera: MorkPosition,
        eye: Option<MorkFirstPersonEye>,
        terrain: Option<&S>,
    ) -> MorkResult {
        if eye.is_some_and(|eye| !eye.is_valid()) {
            return MorkResult::BadArgument;
        }
        let rigs = self.content.as_ref().and_then(|held| held.rigs.as_ref());
        match (rigs, &mut self.table) {
            (Some(rigs), Some(table)) => {
                let mut first_person = None;
                if let Some(remotes) = self.remotes.as_mut() {
                    if dt.is_finite() && dt >= 0.0 {
                        remotes.advance(table, dt, eye.is_some(), terrain);
                    }
                    first_person = eye.zip(remotes.own()).map(|(eye, actor)| FirstPerson { actor, eye });
                }
                // A bench's crowd walks on its stepped ground; play lays none.
                let ground = self.content.as_ref().map(|held| held.content.worldgen.stepped);
                let mut stand = ground
                    .filter(MorkSteppedGround::is_laid)
                    .zip(self.crowd.as_ref())
                    .map(|(ground, crowd)| move |handle, at: &mut MorkPosition| crowd.stand_on(&ground, handle, at));
                let stand = stand.as_mut().map(|stand| stand as &mut dyn FnMut(_, &mut _));
                table
                    .pump_standing(rigs, dt, camera, first_person, stand)
                    .map_or_else(MorkResult::from, |()| MorkResult::Ok)
            }
            _ => MorkResult::BadState,
        }
    }

    /// The player's build of `kind` in the input of sequence number `seq` passed its first judgement:
    /// its own actor plays it from now, and is cut short if the server's outcome says it did not take effect.
    pub fn start_own_action(&mut self, kind: BuildKind, seq: u32) {
        if let (Some(remotes), Some(table)) = (&mut self.remotes, &mut self.table) {
            remotes.start_own_action(table, kind, seq);
        }
    }

    /// The server said the build of `seq` landed (`Remotes::keep_own_action`).
    pub fn keep_own_action(&mut self, seq: u32) {
        if let Some(remotes) = &mut self.remotes {
            remotes.keep_own_action(seq);
        }
    }

    /// The server said builds in `first..=last` did not take effect (`Remotes::cut_own_action`).
    pub fn cut_own_action(&mut self, first: u32, last: u32) {
        if let (Some(remotes), Some(table)) = (&mut self.remotes, &mut self.table) {
            remotes.cut_own_action(table, first, last);
        }
    }

    /// The server put the player's own actor somewhere or faced it (`Remotes::reset_own`).
    pub fn reset_own(&mut self) {
        if let (Some(remotes), Some(table)) = (&mut self.remotes, &mut self.table) {
            remotes.reset_own(table);
        }
    }

    /// The player's own actor is shown at `pose`, `seconds` after it was last (`Remotes::show_own`).
    pub fn show_own(&mut self, pose: &ActorState, seconds: f32) {
        if let (Some(remotes), Some(table)) = (&mut self.remotes, &mut self.table) {
            remotes.show_own(table, pose, seconds);
        }
    }

    /// Metres the player's own actor, seen from its eyes, and the eye with it, lag below where the server has it as
    /// it rises up a step (`Remotes::own_step_lag`); 0 with no table to show it in.
    pub fn own_step_lag(&self) -> f32 {
        self.remotes.as_ref().map_or(0.0, Remotes::own_step_lag)
    }

    /// Blocks have been put down in the world held as often as the replica's `placed_epoch` says (`Remotes::placed_at`).
    pub fn placed_at(&mut self, epoch: u64) {
        if let Some(remotes) = &mut self.remotes {
            remotes.placed_at(epoch);
        }
    }

    /// Draws each actor the server told of by the light its body stands in (`Remotes::light`).
    pub fn light(&mut self, light_of: impl Fn(u16, u8) -> Option<ActorLight>) {
        if let (Some(remotes), Some(table)) = (&self.remotes, &mut self.table) {
            remotes.light(table, light_of);
        }
    }

    /// A frame of `count` actors from the server begins, saying `header` of the client's inputs; with no table to show
    /// them in, it is let go.
    pub fn on_frame(&mut self, header: ActorsHeader, count: u8) {
        if let Some(remotes) = &mut self.remotes {
            remotes.begin_frame(header, count);
        }
    }

    /// Draws the others as the told set says (`Remotes::follow`), `told` being the actors of it as of `newest`, the
    /// player's own being `own`, a climber's ladder read from `terrain` where a world is held.
    pub fn follow<S: RemoteTerrain>(&mut self, told: &[ToldActor], newest: u64, own: u16, terrain: Option<&S>) {
        let rigs = self.content.as_ref().and_then(|held| held.rigs.as_ref());
        if let (Some(remotes), Some(table), Some(rigs)) = (&mut self.remotes, &mut self.table, rigs) {
            remotes.follow(rigs, table, told, newest, own, terrain);
        }
    }

    /// The actor of slot `id` is retired (`Remotes::retire`).
    pub fn retire(&mut self, id: u16) {
        if let (Some(remotes), Some(table)) = (&mut self.remotes, &mut self.table) {
            remotes.retire(table, id);
        }
    }

    /// Whether the next actor told of is one of the frame (`on_actor` returns the player's own state for it); where
    /// no table shows the actors, every one is.
    pub fn awaits_actor(&self) -> bool {
        match (&self.remotes, &self.table, self.content.as_ref().and_then(|held| held.rigs.as_ref())) {
            (Some(remotes), Some(_), Some(_)) => remotes.awaits_actor(),
            _ => true,
        }
    }

    /// An actor of the frame, `own` being the player's: the player's own state is returned.
    pub fn on_actor(&mut self, wire: &ActorWire, own: u16) -> Option<ActorState> {
        let rigs = self.content.as_ref().and_then(|held| held.rigs.as_ref());
        match (&mut self.remotes, &mut self.table, rigs) {
            (Some(remotes), Some(table), Some(rigs)) => remotes.on_actor(rigs, table, wire, own),
            _ => (wire.id == own).then_some(wire.state),
        }
    }

    pub fn view(&self) -> Result<MorkActorsView, MorkResult> {
        self.table.as_ref().map(Table::view).ok_or(MorkResult::BadState)
    }

    /// What the last pump composed the actor drawn at `row` from, as the view's rows are ordered: how a
    /// scripted client watches a figure's state, which the C API does not carry.
    #[cfg(any(test, feature = "test-inputs"))]
    pub fn input_at(&self, row: usize) -> Result<ActorInput, MorkResult> {
        let (Some(rigs), Some(table)) = (self.rigs(), &self.table) else { return Err(MorkResult::BadState) };
        let handle = *table.row_handles().get(row).ok_or(MorkResult::BadArgument)?;
        table.input_of(rigs, handle).map_err(MorkResult::from)
    }

    /// The body drawn for the actor of slot `id`.
    #[cfg(any(test, feature = "test-inputs"))]
    pub fn body_of(&self, id: u16) -> Option<MorkActorHandle> {
        self.remotes.as_ref().and_then(|remotes| remotes.body_of(id))
    }

    /// The player's own actor in the table, as a scripted client tells its row from the others'.
    #[cfg(any(test, feature = "test-inputs"))]
    pub fn own(&self) -> Option<MorkActorHandle> {
        self.remotes.as_ref().and_then(Remotes::own)
    }
}
