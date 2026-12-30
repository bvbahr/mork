use std::collections::BTreeMap;

use serde::Deserialize;

use super::{
    ActorsContent, Content, ExtentContent, KEPT_RING_METRES, LocalFile, MAX_THREADS, STEP_REACH_CHUNKS, at_least,
    between, columns_lighting, reach_chunks, validate_entry_key, within,
};
use crate::movement::duration_ticks;
use crate::protocol::{MAX_CRACKS_BYTES, MAX_DIGESTS, digests_given_way};
use crate::told::budget::{Budget, BudgetFault};
use crate::told::{self, ToldBound};
use crate::world::coords::{CHUNK_EDGE_METRES, MAX_CHUNK_XZ, WORLD_HEIGHT_METRES};

/// A tick's digests fit one datagram.
#[allow(clippy::cast_possible_truncation)] // at most 255, asserted in protocol.rs
const MAX_DIGESTS_PER_TICK: u32 = MAX_DIGESTS as u32;

/// The fastest tick the tick loop's timer can keep: its resolution is a millisecond.
pub const MAX_TICK_HZ: u32 = 1000;

/// A live client acknowledges every tick, and the slowest tick the content allows is a second
/// apart, so a shorter limit could end a session that is alive. Two periods leave room for one
/// ack to be lost.
pub const MIN_IDLE_TIMEOUT_MS: u32 = 2000;

/// A session silent for longer than this is as good as lost, so a longer limit only keeps a dead
/// player's slot: ten minutes is already generous.
pub const MAX_IDLE_TIMEOUT_MS: u32 = 600_000;

/// A join waits for the sim's next tick, and the slowest tick the content allows is a second
/// apart, so a shorter patience could give up a join the sim was about to take.
pub const MIN_JOIN_PATIENCE_MS: u32 = 1000;

/// A join waiting longer than this holds its gate and its client past any use: a player has long
/// since given up on it.
pub const MAX_JOIN_PATIENCE_MS: u32 = 60_000;

/// The patience bounds a connection twice: from its arrival through its hello and the
/// announcement's send, a round trip and a send, and then its content stage, from the announcement
/// to its join or decline, a fetch of the content and a load of it. A second is about the least
/// that leaves room for the stage on a fast link, and so for the hello.
pub const MIN_CONTENT_PATIENCE_MS: u32 = 1000;

/// Two minutes takes the largest content (`MAX_SHARED_CONTENT_BYTES`) over a slow link (about
/// 70 kbit/s) and a slow load; a client longer about it holds its place among the joins in
/// flight past any use.
pub const MAX_CONTENT_PATIENCE_MS: u32 = 120_000;

/// A day of play: a longer threshold would let a stranger replace a player who has made the
/// server their own.
pub const MAX_KEEP_CHARACTER_AFTER_S: u32 = 86_400;

/// The periods, in seconds, a periodic cut may be set to (`world.checkpoint_s`).
pub const CHECKPOINT_SECONDS: std::ops::RangeInclusive<u32> = 10..=30;

/// The most chunks a store pools: each is a whole chunk, so this bounds the server's memory.
pub const MAX_EDITED_CHUNKS: u32 = 1 << 16;

/// Default and maximum columns held by the felling pool of `PlantRemovalStore` (`DESIGN-obstacles.md` §4).
pub const DEFAULT_MAX_FELLED_COLUMNS: u32 = 1 << 16;
pub const MAX_FELLED_COLUMNS: u32 = 1 << 18;

fn default_max_felled_columns() -> u32 {
    DEFAULT_MAX_FELLED_COLUMNS
}

/// The most chunks one client may follow; it bounds that client's subscription list.
pub const MAX_SUBSCRIPTIONS: u32 = 1 << 16;

/// The datagrams a tick sends a client besides its actors' parts and its edits: its tick, its build outcomes, its
/// cracks, its digests and its column digests.
pub const DATAGRAMS_BESIDE_ACTORS: u32 = 5;

/// The most actors a server's table holds; a slot's number is sixteen bits on the wire.
pub const MAX_SERVER_ACTORS: u32 = 1 << 14;

/// The most chunks the sim holds resident for all its players together: each is a whole chunk.
pub const MAX_RESIDENT_CHUNKS: u32 = 1 << 14;

/// The longest an input may be stamped ahead of the tick it reaches the sim at, in ticks.
pub const MAX_INPUT_LEAD_TICKS: u32 = 256;

/// How far from the origin a spawn may be, in voxels: well inside the world's horizontal span.
pub const MAX_SPAWN_VOXELS: i32 = 1 << 20;

/// The threads that generate chunks for clients, apart from the tick loop and the network: past
/// the cores of any machine they only cost.
pub const MAX_GENERATION_THREADS: u32 = 64;

/// The fastest chunk streaming the content may name, in kilobits a second: a gigabit.
pub const MAX_STREAM_KBIT_PER_S: u32 = 1_000_000;

/// The most players a server holds places for: each has its queues, answer slots and
/// subscriptions in the server's block, so this bounds that block.
pub const MAX_PLAYERS: u32 = 64;

/// The most characters a server keeps: a newcomer to a full table scans it whole for the character
/// it replaces, so it stays small enough for that to cost the sim nothing worth measuring.
pub const MAX_CHARACTERS: u32 = 1 << 12;

/// The deepest any one queue of the server's may be: each is allocated whole at start, some once per
/// client, so its depth is memory held whether it is used or not.
pub const MAX_QUEUE_DEPTH: u32 = 1 << 12;

/// The most answers one client may have in flight: each holds a chunk and its encoding.
pub const MAX_ANSWERS_IN_FLIGHT: u32 = 256;

/// The most chunks the sim may have on their way to its pool at once: its own limit, the same
/// order as the answers a client may have, since both are built by the generation threads.
pub const MAX_LOADS_IN_FLIGHT: u32 = 256;

/// The most ticks a last input may stay the intent of a client that has gone quiet: no longer than
/// `MAX_INPUT_LEAD_TICKS`, the window the inputs it was sent in were stamped within.
pub const MAX_STALE_AFTER_TICKS: u32 = MAX_INPUT_LEAD_TICKS;

/// The most ticks a chunk may take to become visible to the sim once it is sent to be generated:
/// about a second, past which a player would walk a long way on ground that is not there yet.
pub const MAX_LOAD_TICKS: u32 = 32;

/// The most complete flow fields a navigating body class keeps: a limit of the mechanism, as each is a slab of
/// the box's cells.
pub const MAX_NAV_FIELDS: u32 = 64;

/// The most places a flow field's box reaches along one axis.
pub const MAX_NAV_FIELD_BOX_SIDE: u32 = 9;

/// The largest budget of work units a tick may give navigation (`ServerWorldContent::nav_work_per_tick`).
pub const MAX_NAV_WORK_PER_TICK: u32 = 1 << 20;

/// The most damaged blocks a server may remember at once: each is held whether it is used or not.
pub const MAX_DAMAGED_BLOCKS: u32 = 1 << 16;

/// The most blocks hits may break in one tick: each takes an edit's room in the tick and in every outbox.
pub const MAX_BREAKS_PER_TICK: u32 = 256;

/// The longest damage may last after the last hit that did any.
pub const MAX_DAMAGE_LASTS_S: u32 = 86_400;

/// The most herds a server's fixed herd table may hold: each line is allocated at load whether
/// occupied or not.
pub const MAX_HERDS: u32 = 4096;

/// The most herd members a server may allow across all herds together, folded and live combined,
/// fitting each line's folded count in `u16`.
pub const MAX_HERD_MEMBERS: u32 = u16::MAX as u32;

/// The largest distance margin added to `world.interest.horizontal_m` for unfolding or joining, in
/// metres.
pub const MAX_HERD_MARGIN_M: u32 = 4096;

/// The largest distance margin added to `world.interest.horizontal_m` for folding, in metres:
/// covers up to `MAX_HERD_MARGIN_M + MAX_HERD_MARGIN_M`.
pub const MAX_HERD_FOLD_MARGIN_M: u32 = 2 * MAX_HERD_MARGIN_M;

/// The widest unfolding search radius from a herd's place, in metres.
pub const MAX_HERD_SPOT_RADIUS_M: u32 = 512;

/// The longest unfolding wait or quiet period before folding/reset, in seconds (one day).
pub const MAX_HERD_WAIT_S: u32 = 86_400;

/// The smallest ground area allotted to one unfolding body, in square metres: one voxel column.
pub const MIN_HERD_BODY_AREA_M2: f32 = 0.25;

/// The largest ground area allotted to one unfolding body, in square metres.
pub const MAX_HERD_BODY_AREA_M2: f32 = 256.0;

/// The farthest an unfolding spot may be required to keep from player-edited chunks, in metres.
pub const MAX_HERD_EDITED_MARGIN_M: u32 = 256;

/// The widest scatter square side a herd seed may declare about the start, in metres.
pub const MAX_HERD_AREA_SIDE_M: u32 = 1 << 20;

/// The farthest from the world origin a fixed herd seed place may lie, in whole metres: the edge
/// of the world's horizontal chunk span (`MAX_CHUNK_XZ * CHUNK_EDGE_METRES`).
#[allow(clippy::cast_possible_wrap, reason = "MAX_CHUNK_XZ * CHUNK_EDGE_METRES = 1 << 29 fits in i32")]
pub const MAX_HERD_PLACE_M: i32 = (MAX_CHUNK_XZ * CHUNK_EDGE_METRES) as i32;

/// What the server holds and bounds for the kinds that take part in herds (`KindContent::herd`).
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ServerHerdsContent {
    /// Fixed number of lines in the herd table, in `1..=MAX_HERDS`. Sizes the server's herd table
    /// and save image at load.
    pub max_herds: u32,
    /// Maximum members across all herds combined (folded and live), in `1..=MAX_HERD_MEMBERS`.
    /// Bounds seeding, folding of unherded mobs, and save loading.
    pub max_members: u32,
    /// Maximum members in any one herd (folded and live), in `1..=max_members`. Bounds seeding,
    /// folding into a herd, and save loading.
    pub max_per_herd: u32,
    /// Metres added to `world.interest.horizontal_m` within which a herd unfolds members, in
    /// `(wide_radius_m, MAX_HERD_MARGIN_M]`. Must exceed `wide_radius_m` so the widest unfolding
    /// spots stay outside every player's reach at the trigger edge.
    pub unfold_margin_m: u32,
    /// Metres added to `world.interest.horizontal_m` beyond which a live member qualifies to fold,
    /// in `[unfold_margin_m + join_radius_m, MAX_HERD_FOLD_MARGIN_M]`. Bounds folding so a mob
    /// cannot fold into a herd that is already unfolding.
    pub fold_margin_m: u32,
    /// Maximum distance in metres from a herd at which a folding mob may join it, in
    /// `1..=MAX_HERD_MARGIN_M`. Bounds folding's search for an existing herd.
    pub join_radius_m: u32,
    /// Initial maximum distance in metres from a herd's place at which a member may unfold, in
    /// `1..=wide_radius_m`. Bounds the inner unfolding spiral.
    pub near_radius_m: u32,
    /// Widened maximum distance in metres from a herd's place at which a member may unfold after
    /// waiting `widen_after_s`, in `[near_radius_m, MAX_HERD_SPOT_RADIUS_M]` and strictly below
    /// `unfold_margin_m`. Bounds the widened unfolding spiral.
    pub wide_radius_m: u32,
    /// Seconds a herd waits while trying to unfold before widening from `near_radius_m` to
    /// `wide_radius_m`, in `1..=MAX_HERD_WAIT_S`. Bounds the widening timer.
    pub widen_after_s: u32,
    /// Seconds with no player near before a live member folds, and before an unfolding herd's wait
    /// and search reset, in `1..=MAX_HERD_WAIT_S`. Bounds the folding and quiet-reset timers.
    pub fold_after_s: u32,
    /// Ground area allotted to each spiral spot when unfolding, in square metres, in
    /// `[MIN_HERD_BODY_AREA_M2, MAX_HERD_BODY_AREA_M2]`. Bounds spiral spot spacing and count.
    pub body_area_m2: f32,
    /// Minimum distance in metres an unfolding spot must keep from edited chunks, in
    /// `0..=MAX_HERD_EDITED_MARGIN_M`; 0 disables the exclusion. Bounds the edited-ground exclusion.
    pub edited_margin_m: u32,
}

/// One seed entry under `world.herd_seeds`, keyed `<content pack>:<name>` and taken in sorted-key
/// order when a new world is created.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct HerdSeedContent {
    /// Actor kind to seed, keyed `<content pack>:<name>`, which must declare `herd`.
    pub kind: String,
    /// Fewest members drawn for each seeded herd, in `1..=max_count`.
    pub min_count: u32,
    /// Most members drawn for each seeded herd, in `min_count..=max_per_herd`.
    pub max_count: u32,
    /// Where the seed places its herds: scattered in a square about the start outside a clear ring,
    /// or one herd at a fixed whole-metre place.
    pub placement: HerdSeedPlacement,
}

/// Where a herd seed places its herds.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum HerdSeedPlacement {
    /// `count` herds scattered uniformly in a square of side `area_side_m` centred on the spawn,
    /// keeping outside `clear_radius_m` (Chebyshev distance) of it.
    Area(HerdSeedArea),
    /// One herd placed at exact whole-metre world coordinates `(x_m, z_m)`.
    Place(HerdSeedPlace),
}

/// Scatter region for `HerdSeedPlacement::Area`.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct HerdSeedArea {
    /// Number of herds to seed, in `1..=max_herds`.
    pub count: u32,
    /// Side length of the scatter square centred on the spawn, in metres, in
    /// `1..=MAX_HERD_AREA_SIDE_M`.
    pub area_side_m: u32,
    /// Clear ring radius about the spawn (Chebyshev distance), in metres, in
    /// `0..=MAX_HERD_AREA_SIDE_M`, strictly less than half `area_side_m` so the square retains room.
    pub clear_radius_m: u32,
}

/// Fixed world position for `HerdSeedPlacement::Place`.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct HerdSeedPlace {
    /// World east coordinate in whole metres, in `-MAX_HERD_PLACE_M..=MAX_HERD_PLACE_M`.
    pub x_m: i32,
    /// World south coordinate in whole metres, in `-MAX_HERD_PLACE_M..=MAX_HERD_PLACE_M`.
    pub z_m: i32,
}

/// One resolved herd seed, in sorted-key order from `world.herd_seeds`: plain `Copy` data with no
/// strings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HerdSeed {
    /// Actor kind number (`ActorsContent::kind_number`), guaranteed to have `herd`.
    pub kind: u8,
    /// Fewest members drawn for each herd from this seed, in `1..=max_count`.
    pub min_count: u32,
    /// Most members drawn for each herd from this seed, in `min_count..=max_per_herd`.
    pub max_count: u32,
    /// Scatter area or fixed place for the seeded herd(s).
    pub placement: HerdSeedPlacement,
}

impl HerdSeedPlacement {
    /// How many herds this placement creates.
    pub const fn herd_count(self) -> u32 {
        match self {
            Self::Area(area) => area.count,
            Self::Place(_) => 1,
        }
    }
}

impl ServerHerdsContent {
    fn validate(&self) -> Result<(), String> {
        within("world.herds.max_herds", self.max_herds, MAX_HERDS)?;
        within("world.herds.max_members", self.max_members, MAX_HERD_MEMBERS)?;
        between("world.herds.max_per_herd", self.max_per_herd, 1, self.max_members)?;
        within("world.herds.near_radius_m", self.near_radius_m, MAX_HERD_SPOT_RADIUS_M)?;
        between("world.herds.wide_radius_m", self.wide_radius_m, self.near_radius_m, MAX_HERD_SPOT_RADIUS_M)?;
        within("world.herds.unfold_margin_m", self.unfold_margin_m, MAX_HERD_MARGIN_M)?;
        if self.unfold_margin_m <= self.wide_radius_m {
            return Err(format!(
                "world.herds.unfold_margin_m {} must exceed world.herds.wide_radius_m {}",
                self.unfold_margin_m, self.wide_radius_m
            ));
        }
        within("world.herds.join_radius_m", self.join_radius_m, MAX_HERD_MARGIN_M)?;
        within("world.herds.fold_margin_m", self.fold_margin_m, MAX_HERD_FOLD_MARGIN_M)?;
        let min_fold = u64::from(self.unfold_margin_m) + u64::from(self.join_radius_m);
        if u64::from(self.fold_margin_m) < min_fold {
            return Err(format!(
                "world.herds.fold_margin_m {} is below world.herds.unfold_margin_m {} + world.herds.join_radius_m {} ({min_fold})",
                self.fold_margin_m, self.unfold_margin_m, self.join_radius_m
            ));
        }
        within("world.herds.widen_after_s", self.widen_after_s, MAX_HERD_WAIT_S)?;
        within("world.herds.fold_after_s", self.fold_after_s, MAX_HERD_WAIT_S)?;
        between("world.herds.body_area_m2", self.body_area_m2, MIN_HERD_BODY_AREA_M2, MAX_HERD_BODY_AREA_M2)?;
        between("world.herds.edited_margin_m", self.edited_margin_m, 0, MAX_HERD_EDITED_MARGIN_M)
    }

    /// Validates one seed's counts and placement against this config, naming fields under `prefix`.
    pub fn validate_seed_shape(
        &self,
        prefix: &str,
        min_count: u32,
        max_count: u32,
        placement: HerdSeedPlacement,
    ) -> Result<(), String> {
        if min_count == 0 {
            return Err(format!("{prefix}.min_count 0 must be at least 1"));
        }
        if max_count > self.max_per_herd {
            return Err(format!(
                "{prefix}.max_count {max_count} exceeds world.herds.max_per_herd {}",
                self.max_per_herd
            ));
        }
        if min_count > max_count {
            return Err(format!("{prefix}.min_count {min_count} exceeds max_count {max_count}"));
        }
        match placement {
            HerdSeedPlacement::Area(area) => {
                between(&format!("{prefix}.placement.area.count"), area.count, 1, self.max_herds)?;
                within(&format!("{prefix}.placement.area.area_side_m"), area.area_side_m, MAX_HERD_AREA_SIDE_M)?;
                between(
                    &format!("{prefix}.placement.area.clear_radius_m"),
                    area.clear_radius_m,
                    0,
                    MAX_HERD_AREA_SIDE_M,
                )?;
                if u64::from(area.clear_radius_m) * 2 >= u64::from(area.area_side_m) {
                    return Err(format!(
                        "{prefix}: clear_radius_m {} leaves no room in area_side_m {}",
                        area.clear_radius_m, area.area_side_m
                    ));
                }
            }
            HerdSeedPlacement::Place(place) => {
                between(&format!("{prefix}.placement.place.x_m"), place.x_m, -MAX_HERD_PLACE_M, MAX_HERD_PLACE_M)?;
                between(&format!("{prefix}.placement.place.z_m"), place.z_m, -MAX_HERD_PLACE_M, MAX_HERD_PLACE_M)?;
            }
        }
        Ok(())
    }

    /// Validates total worst-case herds and members across all seeds.
    pub fn validate_seed_totals(&self, total_herds: u64, total_max_members: u64) -> Result<(), String> {
        if total_herds > u64::from(self.max_herds) {
            return Err(format!(
                "world.herd_seeds places {total_herds} herds, exceeding world.herds.max_herds {}",
                self.max_herds
            ));
        }
        if total_max_members > u64::from(self.max_members) {
            return Err(format!(
                "world.herd_seeds places up to {total_max_members} members, exceeding world.herds.max_members {}",
                self.max_members
            ));
        }
        Ok(())
    }
}

/// What the server holds and spends for the kinds that bash (`KindContent::bash`).
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ServerBashContent {
    /// The most blocks with damage at once; a new one past it takes the place of the one hit longest ago.
    pub damaged_blocks: u32,
    /// The most blocks hits break in one tick; a hit that would break one more is not dealt that tick.
    pub breaks_per_tick: u32,
    /// Seconds after the last hit that did damage until the block is whole again.
    pub damage_lasts_s: u32,
}

impl ServerBashContent {
    fn validate(&self) -> Result<(), String> {
        within("damaged_blocks", self.damaged_blocks, MAX_DAMAGED_BLOCKS)?;
        within("breaks_per_tick", self.breaks_per_tick, MAX_BREAKS_PER_TICK)?;
        within("damage_lasts_s", self.damage_lasts_s, MAX_DAMAGE_LASTS_S)
    }
}

/// One mob placed in the world at server start, keyed `<content pack>:<name>` in `world.mobs`
/// (D-KXNRJ3JUHPPXMNEZ) and spawned in sorted-key order.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MobSpawnContent {
    /// The actor kind to spawn, keyed `<content pack>:<name>`: any but the player's, whether or not it hunts.
    pub kind: String,
    /// The voxel column to stand the mob in.
    pub x: i32,
    pub z: i32,
    /// The mob's initial heading, in degrees.
    pub heading_deg: f32,
}

/// One resolved mob spawn, in sorted-key order from `world.mobs`: plain data with no strings,
/// sized into the server's block from the mobs' room (`capacity.actors - capacity.players`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MobSpawn {
    /// The actor kind's number (`ActorsContent::kind_number`).
    pub kind: u8,
    /// The voxel column to stand the mob in.
    pub x: i32,
    pub z: i32,
    /// The mob's initial heading, in degrees.
    pub heading_deg: f32,
}

/// How a client is told of the actors around it (D-PLHL4VJV6T22U665): the loss trace its expiry covers, which the
/// horizon a client expires a told actor after (`told::expiry_ticks`) is derived from, and what the sender spends.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ServerToldContent {
    /// K: the actors besides the client's own that are told every tick, the highest in priority; every other told
    /// actor is told within half a second.
    pub others_every_tick: u32,
    /// B: the bytes of one client's told traffic a tick, each datagram charged its envelope (`told::budget`).
    pub bytes_per_tick: u32,
    /// The consecutive lost updates of one actor that the trace covers: past them, an actor may be expired
    /// and pop.
    pub losses_covered: u32,
    /// The trace's delay and reordering bound, in milliseconds.
    pub delay_ms: u32,
    /// Another player nearer than this to the client's player ranks above every zombie (`Interest::rank`), in
    /// metres; no farther than the interest reaches across. 0 ranks players as any other actor.
    pub near_player_m: u32,
    /// A mob that hunts the client's player nearer than this is eligible to have its word repeated each
    /// `close_turn_ticks` while it is not told every tick, as tick room allows, in metres; no farther than the
    /// interest reaches across. 0 repeats none.
    pub close_hunter_m: u32,
    /// How old, in ticks, the last word of such a mob or of a near player may be before what the tick has left over
    /// repeats it; 1 to the floor interval.
    pub close_turn_ticks: u32,
}

impl ServerToldContent {
    /// The ticks a client lets a told actor go unheard before it expires it, at `tick_hz`
    /// (`told::expiry_ticks`); the content's load refuses a trace that breaks the told wire's bounds.
    pub fn expiry_ticks(&self, tick_hz: u32) -> Result<u8, ToldBound> {
        told::expiry_ticks(tick_hz, self.losses_covered, self.delay_ms)
    }

    /// What the content's K and B come to for a table of `actors` slots at `tick_hz`, or why they cannot be kept.
    pub fn budget(&self, tick_hz: u32, actors: u32) -> Result<Budget, BudgetFault> {
        Budget::derive(tick_hz, actors, self.others_every_tick, self.bytes_per_tick)
    }
}

/// The controller that paces a client's connection from the server's end.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CongestionControl {
    /// quinn's default.
    Cubic,
    /// quinn's experimental BBR, aimed at keeping queues short.
    Bbr,
}

/// How the server sends what it tells each tick.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ServerSendingContent {
    /// The congestion control of each client's connection, at the server's end.
    pub congestion: CongestionControl,
    /// Whether a tick's number goes out as the tick begins, before the tick's work, giving the transport the chance
    /// to send it in a packet of its own, instead of with what the tick tells after it: the client's clock advances
    /// from the number or the actors' header, and told together a link loses both at once.
    pub tick_first: bool,
}

/// The runtime world settings, plain `Copy` data without the content's raw `mobs` and `herd_seeds` maps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ServerWorldConfig {
    pub checkpoint_s: u32,
    pub terrain_seed: u64,
    pub max_edited_chunks: u32,
    pub max_felled_columns: u32,
    pub view_distance: ExtentContent,
    pub generation_threads: u32,
    pub digests_per_tick: u32,
    pub column_digests_per_tick: u32,
    pub desk_requests_per_tick: u32,
    pub desk_spawn_weight: u32,
    pub answers_per_tick: u32,
    pub stream_kbit_per_s: u32,
    pub sim_reach: ExtentContent,
    pub chunk_loads_per_tick: u32,
    pub load_ticks: u32,
    pub interest: ExtentContent,
    pub told: ServerToldContent,
    pub look_every_ticks: u32,
    pub nav_work_per_tick: Option<u32>,
    pub bash: Option<ServerBashContent>,
    pub herds: Option<ServerHerdsContent>,
}

impl ServerWorldConfig {
    /// The chunks the sim holds around one player.
    pub fn resident_per_player(&self) -> u32 {
        self.sim_reach.chunks()
    }

    /// The chunk columns whose seed tops the sim holds around one player.
    pub fn resident_columns_per_player(&self) -> u32 {
        let side = 2 * reach_chunks(self.sim_reach.horizontal_m) + 1;
        side * side
    }

    /// The chunks a client follows when it sees the whole view distance.
    pub fn max_subscriptions(&self) -> u32 {
        self.view_distance.followed_chunks()
    }

    /// How many chunks the sim holds each way around a player, horizontally and vertically.
    pub fn sim_reach_chunks(&self) -> (i32, i32) {
        let reach = |metres: u32| i32::try_from(reach_chunks(metres)).unwrap_or(i32::MAX);
        (reach(self.sim_reach.horizontal_m), reach(self.sim_reach.vertical_m))
    }

    /// The columns a client follows when it sees the whole view distance: those of the chunks it
    /// keeps, and the ring around them that the outermost chunks are lit from.
    pub fn max_column_subscriptions(&self) -> u32 {
        columns_lighting(self.view_distance.horizontal_m + KEPT_RING_METRES)
    }
}

/// The world as the server makes it and tells it.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ServerWorldContent {
    /// Seconds between requests for a checkpoint of the running world.
    pub checkpoint_s: u32,
    /// Clients receive this one and generate terrain from it (D-FM5HROUS7T3JWQNK). The secret
    /// seed is not here: a secret in the repository is none, so the server takes it at start.
    pub terrain_seed: u64,
    /// How many chunks may be edited at once.
    pub max_edited_chunks: u32,
    /// How many columns may hold felled plants in the felling pool on faceted worlds.
    #[serde(default = "default_max_felled_columns")]
    pub max_felled_columns: u32,
    /// How far the server lets a client see, which it announces (the base set states the client's offers in
    /// `content/local/view_distance.ts`, and this is the largest). Each client may follow every chunk within it,
    /// and one that asks for more is refused the extra ones and stays connected.
    pub view_distance: ExtentContent,
    /// Threads that generate chunks for the clients that ask, so a crowd of them cannot take every
    /// thread the server has.
    pub generation_threads: u32,
    /// The batch of chunk digests there is room to send a client in a tick, round-robin (cracks take some of those
    /// bytes in ticks that carry them): trades how fast a lost edit is noticed against steady-state bandwidth.
    pub digests_per_tick: u32,
    /// The same for the digests of the columns whose heights edits have changed, which a standing
    /// roof keeps sending for as long as it stands: its steady cost is set apart from the chunks'.
    pub column_digests_per_tick: u32,
    /// The most the sim takes from the operator's desk in one tick, in edits: every request weighs
    /// one, except a mob spawn, which weighs `desk_spawn_weight`. A flood of requests makes the
    /// desk wait rather than fill the tick.
    pub desk_requests_per_tick: u32,
    /// What a mob spawn weighs against `desk_requests_per_tick`: the cost of its search for a
    /// standing place in edits. The ratio of the world scenario's `desk.cpu_per_failed_spawn` to
    /// its `desk.cpu_per_edit` on the reference machine suggests candidates; the one chosen is
    /// the one whose admitted stress shapes the scenario judges inside the tick budget. It holds
    /// for that fixture only, and is no guarantee that no tick overruns (D-6SOY4R5SXJMLFWWL).
    pub desk_spawn_weight: u32,
    /// The most answers the sim starts in a tick. Each seated client may start an equal part of
    /// them; what is left is shared, round after round, among those that want more. So a lone
    /// client, or one joining among idle ones, may start all of them, as far as its answer slots
    /// (`capacity.answers_in_flight`) allow; but players who open their view distances together
    /// would otherwise start all of theirs in one tick, which the tick's budget does not hold. On new ground
    /// a refusal of a chunk far from the client's player is not counted here: it has a bound of its own.
    pub answers_per_tick: u32,
    /// How fast chunk states are streamed to one client, in kilobits a second (D-CBCY4M2MH23FPM7A).
    pub stream_kbit_per_s: u32,
    /// The sim's reach: the box around each player, in metres, that the sim keeps resident for
    /// collision, which whole chunks cover as the view distance's do. A player's step on the new ground
    /// waits only for the in-world chunks it may read (`facets::Reach::step_chunks`), a tick at which it
    /// builds, and every step on the old ground, for those within `STEP_REACH_CHUNKS` of its own (the
    /// server's `Residency::holds_around`), and a mob's only for those its `StepBox` enters; the rest
    /// of the reach loads ground ahead of them.
    /// It must reach more than `STEP_REACH_CHUNKS` up and down: a player at a chunk's edge steps
    /// into the next, and ground that is only just the step's is never loaded ahead of it.
    pub sim_reach: ExtentContent,
    /// Chunks the sim may make resident in one tick, so that a player who walks into new ground,
    /// or joins, costs the tick a bounded few generations and never a burst of them.
    pub chunk_loads_per_tick: u32,
    /// The ticks between the sim sending a chunk to be generated and the chunk being held: a chunk
    /// sent at tick T is held from tick T plus this, never sooner and never later, however long
    /// the threads took (D-EPAZAW7B2F6GAWUE). The sim waits for one the threads have not finished
    /// by then, which it counts, so that what the world is does not depend on how fast they are.
    pub load_ticks: u32,
    /// An actor's interest: how far from a player's actor, in metres around its position and never
    /// rounded to chunks, another actor is told to that player.
    pub interest: ExtentContent,
    /// The loss trace the told wire's expiry horizon covers.
    pub told: ServerToldContent,
    /// A mob looks at a player on one tick of every this many that the sim runs, the players taking their turns by
    /// their actor ids, and holds what the look told it until the next: how long one may cross its sight unseen, how
    /// late it notices a wall put up or a light put out, and so when it starts to forget. At least 1, and no more
    /// than the ticks of any hunting kind's `hunt.give_up_s`, or a mob woken by a noise could forget the player
    /// before it looked at them (`ServerContent::validate_looks`).
    pub look_every_ticks: u32,
    /// The work navigation is budgeted in a tick, in units: one for each predecessor direction examined while a
    /// flow field settles a cell, sixteen for each graph column scan or edge test, one for each follower a build
    /// looks for. A build's work is paid for before it is done, across ticks where this is short of one step. Its
    /// look for its followers runs whole, and what that costs past the budget is repaid from its body class's
    /// later turns, so one tick can do more than the budget. The columns followers ask for are built first, then
    /// the field build takes what is left, building the columns it asks for. Required where a kind navigates.
    #[serde(default)]
    pub nav_work_per_tick: Option<u32>,
    /// Required where a kind bashes, and unused where none does.
    #[serde(default)]
    pub bash: Option<ServerBashContent>,
    /// Required where a kind takes part in herds (`KindContent::herd`), and unused where none does.
    #[serde(default)]
    pub herds: Option<ServerHerdsContent>,
    /// Herds seeded into a new world, keyed `<content pack>:<name>` and taken in sorted-key order.
    /// Empty where none are seeded; requires `world.herds` when non-empty.
    #[serde(default)]
    pub herd_seeds: BTreeMap<String, HerdSeedContent>,
    /// Mobs placed in the world at start, keyed `<content pack>:<name>` and spawned in sorted-key
    /// order.
    pub mobs: BTreeMap<String, MobSpawnContent>,
}

impl ServerWorldContent {
    /// The runtime world settings, without the raw `mobs` and `herd_seeds` maps.
    pub fn config(&self) -> ServerWorldConfig {
        ServerWorldConfig {
            checkpoint_s: self.checkpoint_s,
            terrain_seed: self.terrain_seed,
            max_edited_chunks: self.max_edited_chunks,
            max_felled_columns: self.max_felled_columns,
            view_distance: self.view_distance,
            generation_threads: self.generation_threads,
            digests_per_tick: self.digests_per_tick,
            column_digests_per_tick: self.column_digests_per_tick,
            desk_requests_per_tick: self.desk_requests_per_tick,
            desk_spawn_weight: self.desk_spawn_weight,
            answers_per_tick: self.answers_per_tick,
            stream_kbit_per_s: self.stream_kbit_per_s,
            sim_reach: self.sim_reach,
            chunk_loads_per_tick: self.chunk_loads_per_tick,
            load_ticks: self.load_ticks,
            interest: self.interest,
            told: self.told,
            look_every_ticks: self.look_every_ticks,
            nav_work_per_tick: self.nav_work_per_tick,
            bash: self.bash,
            herds: self.herds,
        }
    }

    /// The world's mob spawns in sorted-key order.
    pub fn mob_spawns(&self) -> impl Iterator<Item = (&str, &MobSpawnContent)> {
        self.mobs.iter().map(|(key, spawn)| (key.as_str(), spawn))
    }

    /// The chunks the sim holds around one player.
    pub fn resident_per_player(&self) -> u32 {
        self.config().resident_per_player()
    }

    /// The chunks a client follows when it sees the whole view distance.
    pub fn max_subscriptions(&self) -> u32 {
        self.config().max_subscriptions()
    }

    /// How many chunks the sim holds each way around a player, horizontally and vertically.
    pub fn sim_reach_chunks(&self) -> (i32, i32) {
        self.config().sim_reach_chunks()
    }

    /// The columns a client follows when it sees the whole view distance.
    pub fn max_column_subscriptions(&self) -> u32 {
        self.config().max_column_subscriptions()
    }
}

/// A second stream of either kind has no reader in this protocol.
const STREAMS_PER_KIND: u32 = 1;
/// Guard against a mistyped byte count turning a single queue into a multi-gigabyte allocation.
const MAX_NETWORK_BYTES: u32 = 1 << 26;
/// Quinn charges a frame record (one Bytes) as well as its payload. The ceiling test pins
/// this to the actual space on a fresh connection, since the record type is private.
pub(crate) fn min_datagram_send_bytes() -> u32 {
    u32::try_from(crate::protocol::MAX_DATAGRAM_BYTES + size_of::<bytes::Bytes>()).expect("a queued datagram fits")
}

/// Capacities that size the frozen server block and limit the transport outside it
/// (D-NQZOY45L24TQMRQ7).
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ServerCapacityContent {
    /// The player seats. The connections a server admits are these and the joins in flight
    /// (`connections`).
    pub players: u32,
    /// Joins that may wait for the next tick at once.
    pub pending_joins: u32,
    /// Connections that may be joining at once, each holding its place from its arrival until it
    /// is admitted, declined or given up, and each of which may ask for the content; the server
    /// starts no further handshake until a place is free. Below the connection places a connect can
    /// wait and time out. A stalled connection holds its place for at most `content_patience_ms` twice (to
    /// the announcement, then to its join or decline), `join_patience_ms` for its seat, and a
    /// decline's send (D-KYR4DJWGXA6T6D4N).
    pub joins_in_flight: u32,
    /// The protocol has one bidirectional control stream and one unidirectional input stream.
    pub control_streams: u32,
    pub input_streams: u32,
    /// QUIC flow control per incoming stream, across both, and for unacknowledged sends.
    pub stream_receive_bytes: u32,
    pub receive_bytes: u32,
    pub send_bytes: u32,
    /// Quinn's datagram queues, independent of stream flow control and the sim's outbox.
    pub datagram_receive_bytes: u32,
    pub datagram_send_bytes: u32,
    /// Regression threshold for the measured peak rise on network workers with one connection.
    pub network_peak_bytes: u32,
    /// Chunk asks one client may have sent that the sim has not yet taken, and inputs likewise,
    /// each in a ring of its own; past it the stream they came on is not read, so that the client
    /// alone waits.
    pub input_ring: u32,
    /// Datagrams one client may have waiting to be sent; past it that client's datagrams for the
    /// tick are dropped, which digests repair.
    pub outbox: u32,
    /// Chunk answers one client may have generated or waiting on the wire at once, which ties
    /// generation to the client's link.
    pub answers_in_flight: u32,
    /// Of those, the answers that may carry a chunk's blocks at once: edited chunks, and chunks
    /// asked for whole. Each holds a chunk and its encoding while it is built and sent, and most
    /// answers carry only a chunk's state.
    pub chunk_answers_in_flight: u32,
    /// Chunks the sim's pool may have waiting for a generation thread at once, so that a player
    /// who walks into new ground never makes the tick generate.
    pub loads_in_flight: u32,
    /// Requests from the server's own process (edits, state reads) that may wait for a tick.
    pub operator_requests: u32,
    /// Actor slots the sim holds, the players' among them. A slot an actor left is held back from
    /// the next actor for the told wire's expiry horizon (`told::expiry_ticks`), so this counts the
    /// slots held as well as the actors alive: set it above the most actors alive by the slots a
    /// churn of spawns and removals keeps held, or a spawn finds only held slots and is refused.
    pub actors: u32,
    /// Characters the server keeps, one for every player who has joined it. A player new to a full
    /// table takes the place of one not kept for good (`players.keep_character_after_s`), and is
    /// declined with `Decline::ServerFull` only when every character is kept or played now.
    pub characters: u32,
    /// The complete flow fields each navigating body class keeps, one for each goal its pursuers follow; a
    /// build in progress has a slab of its own beside them. Required where a kind navigates, and read
    /// by nothing else.
    #[serde(default)]
    pub nav_fields: Option<u32>,
    /// The places a flow field covers along each axis, centred on its goal's chunk: a pursuer outside it has no
    /// route. Required where a kind navigates.
    #[serde(default)]
    pub nav_field_box: Option<[u32; 3]>,
}

/// What navigation is sized and paced by, when the content has a kind that navigates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NavigationLimits {
    /// `capacity.nav_fields`.
    pub fields: u32,
    /// `capacity.nav_field_box`.
    pub field_box: [u32; 3],
    /// `world.nav_work_per_tick`.
    pub work_per_tick: u32,
}

impl ServerCapacityContent {
    /// The connections a server admits at once, handshaking, joining or playing: a place for each
    /// seat and one for each join in flight. Seated sessions are at most `players`, so with no
    /// join in flight a returning player finds a place and reaches the seat check, where their old
    /// session is taken over.
    pub fn connections(&self) -> u32 {
        self.players + self.joins_in_flight
    }

    /// How many actor slots are left for mobs once every player has a seat
    /// (`actors - players`).
    pub fn mob_room(&self) -> usize {
        usize::try_from(self.actors.saturating_sub(self.players)).expect("a u32 fits in usize")
    }
}

/// Where and how players enter the world and send their movement.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ServerPlayersContent {
    /// How many ticks ahead of the sim an input may be stamped (D-NQZOY45L24TQMRQ7); a later one is
    /// refused. Also how far the queue of inputs waiting for their tick reaches.
    pub input_lead_ticks: u32,
    /// How many ticks a player's last input stays its intent without a new one, before it stands: a
    /// client that fell silent must not walk on forever.
    pub stale_after_ticks: u32,
    /// The voxel column a new player of the first seat stands in, on its highest solid voxel.
    pub spawn_x: i32,
    pub spawn_z: i32,
    /// How many voxels along x each seat's column is from the one before, so that players who
    /// join together do not stand in one another; 0 puts every seat in one column, which a
    /// scenario wanting them to end in one place asks for. A seat whose column is built over
    /// stands short of half way to the next one's at most (`server/src/actors.rs#search_columns`).
    pub spawn_spacing_voxels: i32,
    /// How long a character must have been played to be kept for good. Until then a player new to
    /// a full table may take its place, so that keys made to join once cannot fill the table and
    /// lock every new player out: filling it for good takes this long a stay for every character.
    /// 0 keeps every character from its first join.
    pub keep_character_after_s: u32,
}

/// `server.json`: how this server runs (rates, threads, limits). Local: a client plays on a server
/// of any tuning, and what the tuning makes of the world reaches it as chunks.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ServerContent {
    pub tick_hz: u32,
    /// Where the server listens unless told otherwise.
    pub port: u16,
    /// Threads of the server's async runtime, which is its networking; the sim and the
    /// generation pool have threads of their own.
    pub threads: u32,
    /// How long a session may be silent before the server counts it lost. Live clients are never
    /// silent, as they acknowledge every tick, so this is how fast a vanished one is noticed.
    pub idle_timeout_ms: u32,
    /// How long a join may wait for its seat, from asking for one to the sim's answer: past it the
    /// join is declined as one to a full server, so that a sim that cannot answer, or a takeover
    /// that does not end, holds no gate and no client for longer.
    pub join_patience_ms: u32,
    /// How long a client may take over the join's content stage, from the announcement to its join
    /// or decline: a fetch of the content and a load of it. Past it the connection is ended, so
    /// that a client that never joins frees its place among `capacity.joins_in_flight`. It bounds
    /// a connection's hello and the announcement's send too, from its arrival: one that says
    /// nothing, or takes no bytes, frees its place as well.
    pub content_patience_ms: u32,
    pub capacity: ServerCapacityContent,
    pub world: ServerWorldContent,
    pub players: ServerPlayersContent,
    pub devtools: ServerDevtoolsContent,
    pub sending: ServerSendingContent,
}

/// Who may use this server's developer tools, which move a player as no game's rules do.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ServerDevtoolsContent {
    /// Which players the server grants the tools' movement modes, flight among them: a server a
    /// game is played on grants them to nobody, one it is built on to everyone.
    pub grant: DevtoolsGrant,
}

/// Which players a server grants its developer tools.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DevtoolsGrant {
    Everyone,
    Nobody,
}

impl DevtoolsGrant {
    /// Every grant, so that none can be added without its word.
    pub const fn all() -> [Self; 2] {
        [Self::Everyone, Self::Nobody]
    }

    /// The grant in a log line: the word `server.json` names it by, which an operator already
    /// knows it by (a test holds the two together).
    pub const fn word(self) -> &'static str {
        match self {
            Self::Everyone => "everyone",
            Self::Nobody => "nobody",
        }
    }
}

/// The runtime server settings, plain `Copy` data without the content's raw `world.mobs` and
/// `world.herd_seeds` maps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ServerConfig {
    pub tick_hz: u32,
    pub port: u16,
    pub threads: u32,
    pub idle_timeout_ms: u32,
    pub join_patience_ms: u32,
    pub content_patience_ms: u32,
    pub capacity: ServerCapacityContent,
    pub world: ServerWorldConfig,
    pub players: ServerPlayersContent,
    pub devtools: ServerDevtoolsContent,
    pub sending: ServerSendingContent,
}

impl ServerConfig {
    /// The ticks a client lets a told actor go unheard before it expires it, which the load checked.
    pub fn expiry_ticks(&self) -> u8 {
        self.world.told.expiry_ticks(self.tick_hz).expect("the load refused a trace that breaks the told wire's bounds")
    }

    /// The bytes a client's tick of actors takes, which the load checked.
    pub fn told_budget(&self) -> Budget {
        self.world
            .told
            .budget(self.tick_hz, self.capacity.actors)
            .expect("the load refused a told budget the schedule cannot keep")
    }

    /// The fewest datagrams an outbox must hold: the actors' parts of a tick and the others it sends.
    pub fn min_outbox(&self) -> u32 {
        min_outbox(&self.told_budget(), self.world.desk_requests_per_tick, self.capacity.players)
    }

    /// What navigation is sized and paced by; `None` where the content states none, which the load
    /// refuses for content with a kind that navigates (`ServerContent::validate_navigation`).
    pub fn navigation(&self) -> Option<NavigationLimits> {
        Some(NavigationLimits {
            fields: self.capacity.nav_fields?,
            field_box: self.capacity.nav_field_box?,
            work_per_tick: self.world.nav_work_per_tick?,
        })
    }
}

/// The fewest datagrams an outbox must hold when a tick of actors takes `told`'s parts and the desk and the players
/// make their most edits. The edits of one chunk column are kept in one datagram, so a tick's `Edits` are at most as
/// many as its edits, each far from the others.
fn min_outbox(told: &Budget, desk_edits: u32, players: u32) -> u32 {
    let parts = u32::try_from(told.parts()).expect("a tick has at most 16 parts");
    let edits = desk_edits.saturating_add(players);
    (DATAGRAMS_BESIDE_ACTORS + parts).saturating_add(edits)
}

impl ServerContent {
    /// The runtime server settings, without the raw `world.mobs` spawn map.
    pub fn config(&self) -> ServerConfig {
        ServerConfig {
            tick_hz: self.tick_hz,
            port: self.port,
            threads: self.threads,
            idle_timeout_ms: self.idle_timeout_ms,
            join_patience_ms: self.join_patience_ms,
            content_patience_ms: self.content_patience_ms,
            capacity: self.capacity,
            world: self.world.config(),
            players: self.players,
            devtools: self.devtools,
            sending: self.sending,
        }
    }

    /// Resolves `world.mobs`, in sorted-key order, into plain `MobSpawn` records, failing when a
    /// spawn names a kind `actors` does not have or the players'.
    pub fn resolve_mob_spawns(&self, actors: &ActorsContent) -> Result<Vec<MobSpawn>, String> {
        self.world
            .mobs
            .iter()
            .map(|(key, spawn)| {
                let Some(kind) = actors.kind_number(&spawn.kind) else {
                    return Err(format!("world.mobs.{key}: kind {:?} is not one of the kinds", spawn.kind));
                };
                if spawn.kind == actors.player {
                    return Err(format!("world.mobs.{key}: kind {} is the players'", spawn.kind));
                }
                Ok(MobSpawn { kind, x: spawn.x, z: spawn.z, heading_deg: spawn.heading_deg })
            })
            .collect()
    }

    /// Checks `world.herds` against `actors` and resolves `world.herd_seeds`, in sorted-key order,
    /// into plain `HerdSeed` records, failing when an actor kind has `herd` without `world.herds`,
    /// when seeds are present without `world.herds`, or when a seed names a kind `actors` does not
    /// have or one without `herd`.
    pub fn resolve_herd_seeds(&self, actors: &ActorsContent) -> Result<Vec<HerdSeed>, String> {
        if actors.herds() && self.world.herds.is_none() {
            return Err("world.herds is required where an actor kind has herd".to_owned());
        }
        if self.world.herd_seeds.is_empty() {
            return Ok(Vec::new());
        }
        if self.world.herds.is_none() {
            return Err("world.herd_seeds requires world.herds".to_owned());
        }
        let table = actors.herd_table();
        self.world
            .herd_seeds
            .iter()
            .map(|(key, seed)| {
                let Some(kind) = actors.kind_number(&seed.kind) else {
                    return Err(format!("world.herd_seeds.{key}: kind {:?} is not one of the kinds", seed.kind));
                };
                if table.of(kind).is_none() {
                    return Err(format!("world.herd_seeds.{key}: kind {} has no herd entry", seed.kind));
                }
                Ok(HerdSeed { kind, min_count: seed.min_count, max_count: seed.max_count, placement: seed.placement })
            })
            .collect()
    }

    /// Validates `self` against `actors` and resolves its mob spawns and herd seeds once, in
    /// sorted-key order: checks mob spawns, look cadence, navigation sizing, bashing sizing (also
    /// requiring `world.bash` where `has_plants` and the player kind declares `strike`), and
    /// herd settings and seeds.
    pub fn resolve_against_actors(
        &self,
        actors: &ActorsContent,
        has_plants: bool,
    ) -> Result<(Vec<MobSpawn>, Vec<HerdSeed>), String> {
        let mob_spawns = self.resolve_mob_spawns(actors)?;
        self.validate_looks(actors)?;
        self.validate_navigation(actors)?;
        self.validate_bashing(actors, has_plants)?;
        let herd_seeds = self.resolve_herd_seeds(actors)?;
        Ok((mob_spawns, herd_seeds))
    }

    /// Fails with the reason when `self` does not fit `actors` (`resolve_against_actors`).
    pub fn validate_against_actors(&self, actors: &ActorsContent, has_plants: bool) -> Result<(), String> {
        self.resolve_against_actors(actors, has_plants).map(drop)
    }

    /// Fails with the reason when a kind of `actors` bashes and `world.bash` is not stated, when a
    /// world with plants lets the player strike them (`has_plants && actors.player_strike().is_some()`)
    /// and `world.bash` is not stated, or when a kind bashes and `capacity.outbox` does not hold
    /// the edits of the blocks a tick's hits may break or a tick has fewer digests than the cracks
    /// of damaged blocks take the room of.
    pub fn validate_bashing(&self, actors: &ActorsContent, has_plants: bool) -> Result<(), String> {
        let mob_bashes = actors.bashes();
        let player_strikes_plants = has_plants && actors.player_strike().is_some();
        if !mob_bashes && !player_strikes_plants {
            return Ok(());
        }
        let Some(bash) = self.world.bash else {
            return Err(if mob_bashes {
                "world.bash is required where an actor kind bashes".to_owned()
            } else {
                "world.bash is required where a player can strike plants".to_owned()
            });
        };
        if !mob_bashes {
            return Ok(());
        }
        between(
            "capacity.outbox",
            self.capacity.outbox,
            self.config().min_outbox().saturating_add(bash.breaks_per_tick),
            MAX_QUEUE_DEPTH,
        )?;
        let cracks = u32::try_from(digests_given_way(MAX_CRACKS_BYTES)).expect("a few digests");
        between("world.digests_per_tick", self.world.digests_per_tick, cracks, MAX_DIGESTS_PER_TICK)
    }

    /// Fails with the reason when `world.look_every_ticks` is longer than a hunting kind of `actors` remembers a
    /// player for, at the server's tick rate.
    pub fn validate_looks(&self, actors: &ActorsContent) -> Result<(), String> {
        let every = self.world.look_every_ticks;
        for (name, kind) in &actors.kinds {
            let Some(hunt) = kind.hunt else { continue };
            let remembered = duration_ticks(hunt.give_up_s, self.tick_hz);
            if u64::from(every) > remembered {
                return Err(format!(
                    "world.look_every_ticks {every} is more than the {remembered} ticks that kind {name} remembers a \
                     player for (hunt.give_up_s {} at {} Hz): it could forget them before it looked",
                    hunt.give_up_s, self.tick_hz
                ));
            }
        }
        Ok(())
    }

    /// Fails with the reason when a stated size or budget of navigation is out of bounds.
    fn validate_navigation_sizes(&self) -> Result<(), String> {
        if let Some(fields) = self.capacity.nav_fields {
            within("capacity.nav_fields", fields, MAX_NAV_FIELDS)?;
        }
        for (axis, side) in self.capacity.nav_field_box.into_iter().flatten().enumerate() {
            within(&format!("capacity.nav_field_box[{axis}]"), side, MAX_NAV_FIELD_BOX_SIDE)?;
        }
        if let Some(work) = self.world.nav_work_per_tick {
            within("world.nav_work_per_tick", work, MAX_NAV_WORK_PER_TICK)?;
        }
        Ok(())
    }

    /// Fails with the reason when `world.herds` or `world.herd_seeds` is out of bounds or seeds
    /// are given without `world.herds`.
    fn validate_herds_and_seeds(&self) -> Result<(), String> {
        let world = &self.world;
        if let Some(herds) = world.herds {
            herds.validate()?;
            let mut total_herds: u64 = 0;
            let mut total_max_members: u64 = 0;
            for (key, seed) in &world.herd_seeds {
                validate_entry_key("herd seed", key)?;
                let prefix = format!("world.herd_seeds.{key}");
                herds.validate_seed_shape(&prefix, seed.min_count, seed.max_count, seed.placement)?;
                let count = u64::from(seed.placement.herd_count());
                total_herds = total_herds.saturating_add(count);
                total_max_members = total_max_members.saturating_add(count.saturating_mul(u64::from(seed.max_count)));
            }
            herds.validate_seed_totals(total_herds, total_max_members)?;
        } else if !world.herd_seeds.is_empty() {
            return Err("world.herd_seeds requires world.herds".to_owned());
        }
        Ok(())
    }

    /// Fails with the reason when a kind of `actors` navigates and `capacity.nav_fields`,
    /// `capacity.nav_field_box` or `world.nav_work_per_tick` is not stated.
    pub fn validate_navigation(&self, actors: &ActorsContent) -> Result<(), String> {
        if !actors.navigates() {
            return Ok(());
        }
        let missing = [
            ("capacity.nav_fields", self.capacity.nav_fields.is_none()),
            ("capacity.nav_field_box", self.capacity.nav_field_box.is_none()),
            ("world.nav_work_per_tick", self.world.nav_work_per_tick.is_none()),
        ]
        .into_iter()
        .find_map(|(name, absent)| absent.then_some(name));
        missing.map_or(Ok(()), |name| Err(format!("{name} is required where an actor kind navigates")))
    }

    fn validate_players(&self) -> Result<(), String> {
        let players = &self.players;
        within("players.input_lead_ticks", players.input_lead_ticks, MAX_INPUT_LEAD_TICKS)?;
        within("players.stale_after_ticks", players.stale_after_ticks, MAX_STALE_AFTER_TICKS)?;
        between("players.keep_character_after_s", players.keep_character_after_s, 0, MAX_KEEP_CHARACTER_AFTER_S)?;
        let last_x =
            i64::from(players.spawn_x) + i64::from(self.capacity.players - 1) * i64::from(players.spawn_spacing_voxels);
        let columns = [
            ("spawn_x", players.spawn_x.into()),
            ("spawn_x of the last seat", last_x),
            ("spawn_z", players.spawn_z.into()),
        ];
        let most = i64::from(MAX_SPAWN_VOXELS);
        columns.into_iter().try_for_each(|(name, voxel)| between(&format!("players.{name}"), voxel, -most, most))
    }
}

impl Content for ServerContent {
    const FILE: &'static str = "server.json";
    type Kind = LocalFile;

    fn validate(&self) -> Result<(), String> {
        within("tick_hz", self.tick_hz, MAX_TICK_HZ)?;
        if !CHECKPOINT_SECONDS.contains(&self.world.checkpoint_s) {
            return Err(format!("world.checkpoint_s must be in {CHECKPOINT_SECONDS:?}"));
        }
        within("threads", self.threads, MAX_THREADS)?;
        between("idle_timeout_ms", self.idle_timeout_ms, MIN_IDLE_TIMEOUT_MS, MAX_IDLE_TIMEOUT_MS)?;
        between("join_patience_ms", self.join_patience_ms, MIN_JOIN_PATIENCE_MS, MAX_JOIN_PATIENCE_MS)?;
        between("content_patience_ms", self.content_patience_ms, MIN_CONTENT_PATIENCE_MS, MAX_CONTENT_PATIENCE_MS)?;
        let capacity = &self.capacity;
        within("capacity.players", capacity.players, MAX_PLAYERS)?;
        within("capacity.pending_joins", capacity.pending_joins, MAX_PLAYERS)?;
        within("capacity.joins_in_flight", capacity.joins_in_flight, MAX_PLAYERS)?;
        within("capacity.control_streams", capacity.control_streams, STREAMS_PER_KIND)?;
        within("capacity.input_streams", capacity.input_streams, STREAMS_PER_KIND)?;
        // Leave credit for both: wants stopped on the control stream must not block inputs.
        within("capacity.receive_bytes", capacity.receive_bytes, MAX_NETWORK_BYTES)?;
        within("capacity.stream_receive_bytes", capacity.stream_receive_bytes, capacity.receive_bytes / 2)?;
        within("capacity.send_bytes", capacity.send_bytes, MAX_NETWORK_BYTES)?;
        within("capacity.datagram_receive_bytes", capacity.datagram_receive_bytes, MAX_NETWORK_BYTES)?;
        between(
            "capacity.datagram_send_bytes",
            capacity.datagram_send_bytes,
            min_datagram_send_bytes(),
            MAX_NETWORK_BYTES,
        )?;
        within("capacity.network_peak_bytes", capacity.network_peak_bytes, MAX_NETWORK_BYTES)?;
        within("capacity.input_ring", capacity.input_ring, MAX_QUEUE_DEPTH)?;
        within("capacity.answers_in_flight", capacity.answers_in_flight, MAX_ANSWERS_IN_FLIGHT)?;
        // Each is lent to one answer in flight.
        within("capacity.chunk_answers_in_flight", capacity.chunk_answers_in_flight, capacity.answers_in_flight)?;
        within("capacity.loads_in_flight", capacity.loads_in_flight, MAX_LOADS_IN_FLIGHT)?;
        within("capacity.operator_requests", capacity.operator_requests, MAX_QUEUE_DEPTH)?;
        between("capacity.actors", capacity.actors, capacity.players, MAX_SERVER_ACTORS)?;
        between("capacity.characters", capacity.characters, capacity.players, MAX_CHARACTERS)?;
        self.validate_navigation_sizes()?;
        let world = &self.world;
        at_least("world.look_every_ticks", world.look_every_ticks, 1)?;
        within("world.max_edited_chunks", world.max_edited_chunks, MAX_EDITED_CHUNKS)?;
        within("world.max_felled_columns", world.max_felled_columns, MAX_FELLED_COLUMNS)?;
        world.view_distance.validate().map_err(|why| format!("world.view_distance.{why}"))?;
        within("the view distance's chunks", world.max_subscriptions(), MAX_SUBSCRIPTIONS)?;
        within("world.generation_threads", world.generation_threads, MAX_GENERATION_THREADS)?;
        within("world.digests_per_tick", world.digests_per_tick, MAX_DIGESTS_PER_TICK)?;
        within("world.column_digests_per_tick", world.column_digests_per_tick, MAX_DIGESTS_PER_TICK)?;
        within("world.desk_requests_per_tick", world.desk_requests_per_tick, MAX_QUEUE_DEPTH)?;
        // A spawn heavier than the tick's budget would never be taken.
        within("world.desk_spawn_weight", world.desk_spawn_weight, world.desk_requests_per_tick)?;
        // Each seat's part of it is at least an answer, so no client waits on the others.
        between("world.answers_per_tick", world.answers_per_tick, capacity.players, MAX_QUEUE_DEPTH)?;
        within("world.stream_kbit_per_s", world.stream_kbit_per_s, MAX_STREAM_KBIT_PER_S)?;
        // The sim reaches at least a metre each way, where an extent may reach none.
        within("world.sim_reach.horizontal_m", world.sim_reach.horizontal_m, WORLD_HEIGHT_METRES)?;
        within("world.sim_reach.vertical_m", world.sim_reach.vertical_m, WORLD_HEIGHT_METRES)?;
        world.sim_reach.validate().map_err(|why| format!("world.sim_reach.{why}"))?;
        let (_, vertical_reach) = world.sim_reach_chunks();
        if vertical_reach <= STEP_REACH_CHUNKS {
            return Err(format!(
                "world.sim_reach.vertical_m {} reaches {vertical_reach} chunk each way, which a step alone needs: \
                 it must reach more than {STEP_REACH_CHUNKS}, so that the ground below a walker is held ahead of it",
                world.sim_reach.vertical_m
            ));
        }
        let resident = u64::from(world.resident_per_player()) * u64::from(capacity.players);
        within(
            "the chunks resident for the players",
            u32::try_from(resident).unwrap_or(u32::MAX),
            MAX_RESIDENT_CHUNKS,
        )?;
        within("world.chunk_loads_per_tick", world.chunk_loads_per_tick, MAX_RESIDENT_CHUNKS)?;
        within("world.load_ticks", world.load_ticks, MAX_LOAD_TICKS)?;
        world.bash.map_or(Ok(()), |bash| bash.validate().map_err(|why| format!("world.bash.{why}")))?;
        self.validate_herds_and_seeds()?;
        world.interest.validate().map_err(|why| format!("world.interest.{why}"))?;
        world.told.expiry_ticks(self.tick_hz).map_err(|bound| format!("world.told: {bound}"))?;
        let told = world.told.budget(self.tick_hz, capacity.actors).map_err(|fault| format!("world.told: {fault}"))?;
        between(
            "capacity.outbox",
            capacity.outbox,
            min_outbox(&told, world.desk_requests_per_tick, capacity.players),
            MAX_QUEUE_DEPTH,
        )?;
        between("world.told.near_player_m", world.told.near_player_m, 0, world.interest.horizontal_m)?;
        between("world.told.close_hunter_m", world.told.close_hunter_m, 0, world.interest.horizontal_m)?;
        let turn = world.told.close_turn_ticks;
        between("world.told.close_turn_ticks", turn, 1, told::floor_interval(self.tick_hz))?;
        let mob_room = usize::try_from(capacity.actors - capacity.players).expect("actors >= players");
        between("world.mobs", world.mobs.len(), 0, mob_room).map_err(|why| format!("{why}, the mobs' room"))?;
        for (key, spawn) in &world.mobs {
            validate_entry_key("mob spawn", key)?;
            between(&format!("world.mobs.{key}.x"), spawn.x, -MAX_SPAWN_VOXELS, MAX_SPAWN_VOXELS)?;
            between(&format!("world.mobs.{key}.z"), spawn.z, -MAX_SPAWN_VOXELS, MAX_SPAWN_VOXELS)?;
            between(&format!("world.mobs.{key}.heading_deg"), spawn.heading_deg, -360.0, 360.0)?;
        }
        self.validate_players()
    }
}

#[cfg(test)]
mod tests {
    use super::super::Local;
    use super::super::tests_support::{base, test_shared};
    use super::*;
    use crate::world::coords::CHUNK_EDGE_METRES;

    fn world(edited: u32, view_distance_m: u32, digests: u32, kbit: u32) -> String {
        format!(
            r#""world": {{"checkpoint_s": 20, "terrain_seed": 1, "max_edited_chunks": {edited},
                "view_distance": {{"horizontal_m": {view_distance_m}, "vertical_m": 0}},
                "generation_threads": 2, "digests_per_tick": {digests}, "column_digests_per_tick": {digests},
                "desk_requests_per_tick": 4, "desk_spawn_weight": 2, "answers_per_tick": {MAX_PLAYERS}, "stream_kbit_per_s": {kbit},
                "sim_reach": {{"horizontal_m": 8, "vertical_m": 16}}, "chunk_loads_per_tick": 4, "load_ticks": 2,
                "interest": {{"horizontal_m": 64, "vertical_m": 16}},
                "told": {TOLD}, "look_every_ticks": 4, "nav_work_per_tick": 100, "mobs": {{}}}}"#
        )
    }

    const TOLD: &str = r#"{"others_every_tick": 16, "bytes_per_tick": 1536, "losses_covered": 2, "delay_ms": 100, "near_player_m": 32, "close_hunter_m": 6, "close_turn_ticks": 3}"#;

    const CAPACITY: &str = r#""capacity": {"players": 2, "pending_joins": 2, "joins_in_flight": 2, "input_ring": 8, "outbox": 16,
        "answers_in_flight": 4, "chunk_answers_in_flight": 2, "loads_in_flight": 4, "operator_requests": 4,
        "actors": 4, "characters": 4, "control_streams": 1, "input_streams": 1,
        "stream_receive_bytes": 4096, "receive_bytes": 8192, "send_bytes": 8192,
        "datagram_receive_bytes": 1024, "datagram_send_bytes": 4096, "network_peak_bytes": 1048576,
        "nav_fields": 2, "nav_field_box": [3, 3, 3]}"#;

    const PLAYERS: &str = r#""players": {"input_lead_ticks": 8, "stale_after_ticks": 8, "spawn_x": 0, "spawn_z": 0, "spawn_spacing_voxels": 8, "keep_character_after_s": 600}"#;

    const DEVTOOLS: &str = r#""devtools": {"grant": "everyone"}"#;

    const SENDING: &str = r#""sending": {"congestion": "cubic", "tick_first": false}"#;

    fn server_with(capacity: &str, tick_hz: u32, idle_timeout_ms: u32, world: &str) -> Result<ServerContent, String> {
        ServerContent::parse(&format!(
            r#"{{"tick_hz": {tick_hz}, "port": 1, "threads": 2, "idle_timeout_ms": {idle_timeout_ms}, "join_patience_ms": 5000, "content_patience_ms": 30000, {capacity}, {world}, {PLAYERS}, {DEVTOOLS}, {SENDING}}}"#
        ))
    }

    #[test]
    fn the_devtools_are_granted_to_everyone_or_nobody_and_the_base_grants_everyone() {
        let fine = world(8, 64, 4, 1000);
        let granting = |devtools: &str| {
            let json = format!(
                r#"{{"tick_hz": 20, "port": 1, "threads": 2, "idle_timeout_ms": 5000, "join_patience_ms": 5000, "content_patience_ms": 30000, {CAPACITY}, {fine}, {PLAYERS}, {devtools}, {SENDING}}}"#
            );
            ServerContent::parse(&json).map(|server| server.devtools.grant)
        };
        assert_eq!(granting(DEVTOOLS), Ok(DevtoolsGrant::Everyone));
        assert_eq!(granting(r#""devtools": {"grant": "nobody"}"#), Ok(DevtoolsGrant::Nobody));
        assert!(granting(r#""devtools": {"grant": "admins"}"#).is_err(), "no grant the server cannot judge");
        assert!(granting(r#""devtools": {}"#).is_err());
        let base = ServerContent::load(&base()).expect("the base server content loads");
        assert_eq!(base.devtools.grant, DevtoolsGrant::Everyone);
    }

    #[test]
    fn the_server_sends_by_bbr_with_the_tick_first_unless_content_says_otherwise() {
        let fine = world(8, 64, 4, 1000);
        let sending = |sending: &str| {
            let json = format!(
                r#"{{"tick_hz": 20, "port": 1, "threads": 2, "idle_timeout_ms": 5000, "join_patience_ms": 5000, "content_patience_ms": 30000, {CAPACITY}, {fine}, {PLAYERS}, {DEVTOOLS}, {sending}}}"#
            );
            ServerContent::parse(&json).map(|server| server.sending)
        };
        let trial = sending(r#""sending": {"congestion": "bbr", "tick_first": true}"#).expect("a trial is content");
        assert_eq!((trial.congestion, trial.tick_first), (CongestionControl::Bbr, true));
        assert!(sending(r#""sending": {"congestion": "reno", "tick_first": false}"#).is_err(), "no controller unnamed");
        assert!(sending(r#""sending": {"congestion": "bbr"}"#).is_err(), "both are named");
        let base = ServerContent::load(&base()).expect("the base server content loads");
        assert_eq!((base.sending.congestion, base.sending.tick_first), (CongestionControl::Bbr, true));
    }

    #[test]
    fn each_grant_is_named_by_the_word_content_says_it_by() {
        for grant in DevtoolsGrant::all() {
            let named: ServerDevtoolsContent =
                serde_json::from_str(&format!(r#"{{"grant": "{}"}}"#, grant.word())).expect("the word is a grant");
            assert_eq!(named.grant, grant);
        }
    }

    fn server(tick_hz: u32, idle_timeout_ms: u32, world: &str) -> Result<ServerContent, String> {
        server_with(CAPACITY, tick_hz, idle_timeout_ms, world)
    }

    #[test]
    fn the_servers_capacities_are_checked() {
        let world = world(8, 64, 4, 1000);
        let checked = |name: &str, value: u32| {
            let mut capacity: serde_json::Value = serde_json::from_str(&format!("{{{CAPACITY}}}")).expect("JSON");
            capacity["capacity"][name] = value.into();
            if name == "players" {
                capacity["capacity"]["actors"] = value.max(1).into();
                capacity["capacity"]["characters"] = value.max(1).into();
                // Each player's build is an edit a tick can have to tell.
                capacity["capacity"]["outbox"] = MAX_QUEUE_DEPTH.into();
            }
            let capacity = capacity.to_string();
            server_with(&capacity[1..capacity.len() - 1], 20, 5000, &world).is_ok()
        };
        assert!(checked("players", MAX_PLAYERS) && !checked("players", 0) && !checked("players", MAX_PLAYERS + 1));
        assert!(checked("pending_joins", 1) && !checked("pending_joins", 0));
        for field in [
            "control_streams",
            "input_streams",
            "stream_receive_bytes",
            "receive_bytes",
            "send_bytes",
            "datagram_receive_bytes",
            "datagram_send_bytes",
            "network_peak_bytes",
        ] {
            assert!(!checked(field, 0) && !checked(field, u32::MAX), "{field}");
        }
        assert!(!checked("control_streams", 2) && !checked("input_streams", 2));
        assert!(!checked("receive_bytes", 8191) && !checked("stream_receive_bytes", 4097));
        assert!(checked("datagram_send_bytes", min_datagram_send_bytes()));
        assert!(!checked("datagram_send_bytes", min_datagram_send_bytes() - 1));
        assert!(checked("joins_in_flight", 1) && !checked("joins_in_flight", 0));
        assert!(checked("joins_in_flight", MAX_PLAYERS) && !checked("joins_in_flight", MAX_PLAYERS + 1));
        assert!(checked("input_ring", MAX_QUEUE_DEPTH) && !checked("input_ring", MAX_QUEUE_DEPTH + 1));
        assert!(
            checked("outbox", 13) && !checked("outbox", 12),
            "the defaults' two parts, five others and one for each of six edits"
        );
        assert!(checked("actors", 2) && !checked("actors", 1), "a player is an actor, so there are as many as players");
        assert!(checked("answers_in_flight", MAX_ANSWERS_IN_FLIGHT) && !checked("answers_in_flight", 0));
        assert!(!checked("answers_in_flight", 1), "fewer answers than may carry blocks");
        assert!(checked("chunk_answers_in_flight", 4) && !checked("chunk_answers_in_flight", 5));
        assert!(!checked("chunk_answers_in_flight", 0));
        assert!(checked("loads_in_flight", 1) && !checked("loads_in_flight", 0));
        assert!(checked("operator_requests", 1) && !checked("operator_requests", 0));
        assert!(checked("characters", 2) && !checked("characters", 1), "every player has a character");
        assert!(checked("characters", MAX_CHARACTERS) && !checked("characters", MAX_CHARACTERS + 1));
    }

    #[test]
    fn unknown_fields_and_out_of_range_values_are_errors() {
        let fine = world(8, 64, 4, 1000);
        assert!(server(20, 5000, &fine).is_ok());
        assert!(server(20, 5000, &format!(r#"{fine}, "tickhz": 5"#)).is_err());
        assert!(server(0, 5000, &fine).is_err());
        assert!(server(100_000, 5000, &fine).is_err());
        assert!(server(20, MIN_IDLE_TIMEOUT_MS - 1, &fine).is_err());
        assert!(server(20, MAX_IDLE_TIMEOUT_MS + 1, &fine).is_err());
        assert!(ServerContent::parse("{}").is_err());
        assert!(ServerContent::parse(r#"{"tick_hz": 20, "port": 1, "threads": 0, "idle_timeout_ms": 5000}"#).is_err());
    }

    #[test]
    fn the_base_view_distance_is_followed_whole() {
        let base = ServerContent::load(&base()).expect("the base server content loads");
        // The base set is followed whole at whichever view the run reads: the largest shipped offer, 184 m out and
        // 96 m up and down, is 23 chunks out and 12, so 47 by 47 by 25 chunks and a ring kept around them; the
        // measured view (scripts/test.sh selects it), 128 m out and 48 m, is 16 and 6, so 33 by 33 by 13.
        let (horizontal, vertical, subscriptions, columns) =
            match mork_test_support::content::measured_view().as_deref() {
                None => (184, 96, 49 * 49 * 25, 51 * 51),
                Some("reference-machine") => (128, 48, 35 * 35 * 13, 37 * 37),
                Some(other) => panic!("no capacity is pinned for the measured view {other}"),
            };
        assert_eq!(base.world.view_distance, ExtentContent { horizontal_m: horizontal, vertical_m: vertical });
        assert_eq!(base.world.max_subscriptions(), subscriptions);
        assert_eq!(base.world.max_column_subscriptions(), columns, "the kept columns and the ring around them");
        for (vertical_m, chunks) in [(48, 13), (96, 25)] {
            let view_distance = ExtentContent { horizontal_m: 128, vertical_m };
            let world = ServerWorldContent { view_distance, ..base.world.clone() };
            assert_eq!(world.max_subscriptions(), 35 * 35 * chunks, "128 m by {vertical_m} m, whichever view is read");
        }
        let near = ServerWorldContent { view_distance: ExtentContent { horizontal_m: 1, vertical_m: 0 }, ..base.world };
        assert_eq!(near.max_subscriptions(), 25, "a view distance reaches whole chunks, and 1 m reaches into the next");
    }

    #[test]
    fn the_worlds_limits_are_checked() {
        let digests = MAX_DIGESTS_PER_TICK;
        let checked = |world: String| server(20, 5000, &world).is_ok();
        assert!(checked(world(1, 1, 1, 1)));
        assert!(checked(world(MAX_EDITED_CHUNKS, 1008, digests, MAX_STREAM_KBIT_PER_S)), "255 by 255 chunks kept");
        assert!(!checked(world(0, 1, 1, 1)));
        assert!(!checked(world(MAX_EDITED_CHUNKS + 1, 1, 1, 1)));
        assert!(checked(world(1, 0, 1, 1)), "a client may see only the chunk it stands in");
        assert!(!checked(world(1, WORLD_HEIGHT_METRES + 1, 1, 1)));
        assert!(
            !checked(world(1, WORLD_HEIGHT_METRES, 1, 1)),
            "259 by 259 chunks, with the ring, are more than a client follows"
        );
        assert!(!checked(world(1, 1, 0, 1)));
        assert!(!checked(world(1, 1, digests + 1, 1)));
        assert!(!checked(world(1, 1, 1, 0)));
        assert!(!checked(world(1, 1, 1, MAX_STREAM_KBIT_PER_S + 1)));
        let threads = |threads: u32| {
            let world =
                world(1, 1, 1, 1).replace(r#""generation_threads": 2"#, &format!(r#""generation_threads": {threads}"#));
            server(20, 5000, &world).is_ok()
        };
        assert!(threads(1) && threads(MAX_GENERATION_THREADS));
        assert!(!threads(0) && !threads(MAX_GENERATION_THREADS + 1));
        let with = |field: &str, value: u32| {
            let was = format!(r#""{field}": "#);
            let world = world(1, 1, 1, 1);
            let at = world.find(&was).expect("the field is in the world") + was.len();
            let end = at + world[at..].find(|c: char| !c.is_ascii_digit()).expect("a number ends");
            server(20, 5000, &format!("{}{value}{}", &world[..at], &world[end..])).is_ok()
        };
        assert!(with("column_digests_per_tick", MAX_DIGESTS_PER_TICK) && !with("column_digests_per_tick", 0));
        assert!(!with("column_digests_per_tick", MAX_DIGESTS_PER_TICK + 1));
        // The test world's spawn weighs 2, which the cap must hold.
        assert!(with("desk_requests_per_tick", 2) && !with("desk_requests_per_tick", 1));
        assert!(!with("desk_requests_per_tick", 0));
        assert!(!with("desk_requests_per_tick", MAX_QUEUE_DEPTH + 1));
        // The test world's cap is 4: a spawn weighs at least one edit and at most the cap.
        assert!(with("desk_spawn_weight", 1) && with("desk_spawn_weight", 4));
        assert!(!with("desk_spawn_weight", 0) && !with("desk_spawn_weight", 5));
        assert!(with("answers_per_tick", 2) && with("answers_per_tick", MAX_QUEUE_DEPTH));
        assert!(!with("answers_per_tick", 1), "every seat starts an answer a tick");
        assert!(!with("answers_per_tick", MAX_QUEUE_DEPTH + 1));
        assert!(with("checkpoint_s", 10) && with("checkpoint_s", 30));
        assert!(!with("checkpoint_s", 9) && !with("checkpoint_s", 31));
    }

    #[test]
    fn the_sim_reaches_further_down_than_a_step_alone_or_is_refused_with_a_reason() {
        let reaching = |metres: u32| {
            let (was, is) = (
                r#""sim_reach": {"horizontal_m": 8, "vertical_m": 16}"#,
                format!(r#""sim_reach": {{"horizontal_m": 8, "vertical_m": {metres}}}"#),
            );
            server(20, 5000, &world(1, 1, 1, 1).replace(was, &is))
        };
        assert!(reaching(CHUNK_EDGE_METRES + 1).is_ok());
        let refused = reaching(CHUNK_EDGE_METRES).expect_err("one chunk of vertical reach is a step alone");
        assert!(refused.contains("sim_reach.vertical_m"), "{refused}");
    }

    #[test]
    fn the_told_wire_admits_the_tick_rates_its_expiry_fits_and_refuses_the_rest_naming_the_bound() {
        let told = |tick_hz: u32, losses_covered: u32, delay_ms: u32| {
            let told = format!(
                r#"{{"others_every_tick": 16, "bytes_per_tick": 1536, "losses_covered": {losses_covered}, "delay_ms": {delay_ms}, "near_player_m": 32, "close_hunter_m": 6, "close_turn_ticks": 3}}"#
            );
            server(tick_hz, 5000, &world(1, 1, 1, 1).replace(TOLD, &told))
        };
        assert_eq!(told(30, 2, 100).map(|content| content.config().expiry_ticks()), Ok(48));
        assert!(told(159, 2, 100).is_ok(), "3 x 79 + 16 = 253");
        let refused = told(160, 2, 100).expect_err("3 x 80 + 16 = 256");
        assert!(refused.contains("world.told") && refused.contains("256"), "{refused}");
        assert!(told(508, 0, 1).is_ok(), "no loss to cover: a floor interval of 254 and a tick of delay");
        let refused = told(1, 2, 100).expect_err("no floor interval at 1 Hz");
        assert!(refused.contains("world.told") && refused.contains("floor interval"), "{refused}");
        let refused = told(30, u32::MAX, 100).expect_err("an expiry that overflows");
        assert!(refused.contains("overflow"), "{refused}");
    }

    #[test]
    fn the_told_wire_refuses_the_others_and_bytes_its_schedule_cannot_keep_naming_the_bound() {
        let told = |others: u32, bytes: u32| {
            let told = TOLD
                .replace(r#""others_every_tick": 16"#, &format!(r#""others_every_tick": {others}"#))
                .replace(r#""bytes_per_tick": 1536"#, &format!(r#""bytes_per_tick": {bytes}"#));
            server(30, 5000, &world(1, 1, 1, 1).replace(TOLD, &told))
        };
        assert!(told(16, 1536).is_ok() && told(29, 2000).is_ok());
        assert_eq!(told(16, 1536).map(|content| content.config().told_budget().class_bytes()), Ok(746));
        let refused = told(30, 2000).expect_err("part 0 holds the own actor and 29 others");
        assert!(refused.contains("world.told") && refused.contains("30 others"), "{refused}");
        let refused = told(16, 600).expect_err("the every-tick records alone are 728 bytes");
        assert!(refused.contains("world.told") && refused.contains("728"), "{refused}");
    }

    #[test]
    fn the_told_wire_s_near_player_distance_reaches_no_farther_than_the_interest() {
        let told = |near_player_m: u32| {
            let told = TOLD.replace(r#""near_player_m": 32"#, &format!(r#""near_player_m": {near_player_m}"#));
            server(30, 5000, &world(1, 1, 1, 1).replace(TOLD, &told))
        };
        assert!(told(0).is_ok() && told(64).is_ok(), "off, and as far as the interest of 64 m across");
        let refused = told(65).expect_err("past the interest");
        assert!(refused.contains("world.told.near_player_m"), "{refused}");
    }

    #[test]
    fn the_shorter_turn_s_distance_and_length_are_bounded() {
        let load = |from: &str, to: &str| server(30, 5000, &world(1, 1, 1, 1).replace(TOLD, &TOLD.replace(from, to)));
        let distance = |m: u32| load(r#""close_hunter_m": 6"#, &format!(r#""close_hunter_m": {m}"#));
        assert!(distance(0).is_ok() && distance(64).is_ok(), "off, and as far as the interest of 64 m across");
        let refused = distance(65).expect_err("past the interest");
        assert!(refused.contains("world.told.close_hunter_m"), "{refused}");
        let turn = |ticks: u32| load(r#""close_turn_ticks": 3"#, &format!(r#""close_turn_ticks": {ticks}"#));
        assert!(turn(1).is_ok() && turn(15).is_ok(), "every tick, and the floor interval at 30 Hz");
        for ticks in [0, 16] {
            let refused = turn(ticks).expect_err("no turn, or one past the floor's");
            assert!(refused.contains("world.told.close_turn_ticks"), "{refused}");
        }
    }

    #[test]
    fn bashing_is_stated_where_a_kind_bashes_with_each_value_bounded_and_room_in_the_outbox_for_its_breaks() {
        let stated = r#"{"damaged_blocks": 8, "breaks_per_tick": 4, "damage_lasts_s": 60}"#;
        let load = |bash: &str| {
            let world = world(1, 1, 4, 1).replace(r#""mobs": {}"#, &format!(r#""bash": {bash}, "mobs": {{}}"#));
            server(30, 5000, &world)
        };
        let mut bashing = test_shared().actors().clone();
        let none_bashes = bashing.clone();
        let mut striking = bashing.clone();
        striking.kinds.get_mut(&striking.player.clone()).expect("player kind").strike =
            Some(crate::content::StrikeContent { strength: 10, interval_s: 0.5, after_break_s: 0.5 });
        bashing.kinds.get_mut("mork.test:hunter").expect("a test kind").bash =
            Some(crate::content::BashContent { strength: 1, interval_s: 1.0, windup_s: 1.0 });

        let without = server(30, 5000, &world(1, 1, 1, 1)).expect("content with no bashing");
        assert_eq!(without.validate_bashing(&none_bashes, false), Ok(()));
        assert_eq!(without.validate_bashing(&none_bashes, true), Ok(()), "plants without player strike need no bash");
        assert_eq!(without.validate_bashing(&striking, false), Ok(()), "player strike without plants needs no bash");
        let refused = without.validate_bashing(&striking, true).expect_err("player can strike plants");
        assert!(refused.contains("world.bash is required"), "{refused}");
        let refused = without.validate_bashing(&bashing, false).expect_err("a kind bashes");
        assert!(refused.contains("world.bash is required"), "{refused}");

        for (name, most) in [
            ("damaged_blocks", MAX_DAMAGED_BLOCKS),
            ("breaks_per_tick", MAX_BREAKS_PER_TICK),
            ("damage_lasts_s", MAX_DAMAGE_LASTS_S),
        ] {
            let mut bash: serde_json::Value = serde_json::from_str(stated).expect("JSON");
            for bad in [0, most + 1] {
                bash[name] = bad.into();
                assert!(load(&bash.to_string()).is_err_and(|why| why.contains(name)), "{name} {bad}");
            }
            bash.as_object_mut().expect("an object").remove(name);
            assert!(load(&bash.to_string()).is_err_and(|why| why.contains(name)), "{name} stated");
        }

        // The floor for this content is 13 datagrams, and 4 more for the edits of the blocks a tick's hits break.
        let mut content = load(stated).expect("bashing stated");
        content.capacity.outbox = 17;
        assert_eq!(content.validate_bashing(&bashing, false), Ok(()));
        content.capacity.outbox = 16;
        let refused = content.validate_bashing(&bashing, false).expect_err("no room for the breaks");
        assert!(refused.contains("capacity.outbox"), "{refused}");
        assert_eq!(content.validate_bashing(&none_bashes, false), Ok(()), "where none bashes, none is needed");
        assert_eq!(
            content.validate_bashing(&striking, true),
            Ok(()),
            "player plant strike needs world.bash without mob break outbox headroom"
        );

        // A tick's cracks take the room of four digests, so there are four for them to take.
        content.capacity.outbox = 17;
        content.world.digests_per_tick = 3;
        let refused = content.validate_bashing(&bashing, false).expect_err("fewer digests than cracks take");
        assert!(refused.contains("world.digests_per_tick"), "{refused}");
        assert_eq!(content.validate_bashing(&none_bashes, false), Ok(()), "where none bashes, there are no cracks");
        assert_eq!(
            content.validate_bashing(&striking, true),
            Ok(()),
            "player plant strike emits no wall Cracks datagrams"
        );
    }

    #[test]
    fn the_outbox_holds_every_part_of_a_tick_of_actors_beside_the_other_datagrams() {
        let outbox = |others: u32, bytes: u32, outbox: u32| {
            let told = TOLD
                .replace(r#""others_every_tick": 16"#, &format!(r#""others_every_tick": {others}"#))
                .replace(r#""bytes_per_tick": 1536"#, &format!(r#""bytes_per_tick": {bytes}"#));
            let capacity = CAPACITY.replace(r#""outbox": 16"#, &format!(r#""outbox": {outbox}"#));
            server_with(&capacity, 30, 5000, &world(1, 1, 1, 1).replace(TOLD, &told))
        };
        // Beside the parts: the five other datagrams and one for each of the desk's four edits and two players' builds.
        assert!(outbox(4, 600, 12).is_ok() && outbox(4, 600, 11).is_err(), "one part");
        assert!(outbox(16, 1536, 13).is_ok() && outbox(16, 1536, 12).is_err(), "two parts");
        let content = outbox(16, 2400, 14).expect("three parts and the eleven others");
        assert_eq!((content.config().told_budget().parts(), content.config().min_outbox()), (3, 14));
        assert!(outbox(16, 2400, 13).is_err());
    }

    #[test]
    fn a_load_takes_at_least_a_tick_and_a_bounded_few() {
        let ticks = |ticks: u32| {
            let world = world(1, 1, 1, 1).replace(r#""load_ticks": 2"#, &format!(r#""load_ticks": {ticks}"#));
            server(20, 5000, &world).is_ok()
        };
        assert!(ticks(1) && ticks(MAX_LOAD_TICKS));
        assert!(!ticks(0) && !ticks(MAX_LOAD_TICKS + 1));
    }

    #[test]
    fn a_join_waits_a_bounded_while() {
        let parses = |patience_ms: u32| {
            let json = format!(
                r#"{{"tick_hz": 20, "port": 1, "threads": 2, "idle_timeout_ms": 5000, "join_patience_ms": {patience_ms}, "content_patience_ms": 30000, {CAPACITY}, {}, {PLAYERS}, {DEVTOOLS}, {SENDING}}}"#,
                world(1, 1, 1, 1)
            );
            ServerContent::parse(&json).is_ok()
        };
        assert!(parses(MIN_JOIN_PATIENCE_MS) && parses(MAX_JOIN_PATIENCE_MS));
        assert!(!parses(MIN_JOIN_PATIENCE_MS - 1) && !parses(MAX_JOIN_PATIENCE_MS + 1));
    }

    #[test]
    fn a_content_stage_waits_a_bounded_while() {
        let parses = |patience_ms: u32| {
            let json = format!(
                r#"{{"tick_hz": 20, "port": 1, "threads": 2, "idle_timeout_ms": 5000, "join_patience_ms": 5000, "content_patience_ms": {patience_ms}, {CAPACITY}, {}, {PLAYERS}, {DEVTOOLS}, {SENDING}}}"#,
                world(1, 1, 1, 1)
            );
            ServerContent::parse(&json).is_ok()
        };
        assert!(parses(MIN_CONTENT_PATIENCE_MS) && parses(MAX_CONTENT_PATIENCE_MS));
        assert!(!parses(MIN_CONTENT_PATIENCE_MS - 1) && !parses(MAX_CONTENT_PATIENCE_MS + 1));
    }

    #[test]
    fn a_character_is_kept_for_good_after_at_most_a_day_of_play() {
        let keeping = |seconds: u32| {
            let players =
                PLAYERS.replace(r#""keep_character_after_s": 600"#, &format!(r#""keep_character_after_s": {seconds}"#));
            let json = format!(
                r#"{{"tick_hz": 20, "port": 1, "threads": 2, "idle_timeout_ms": 5000, "join_patience_ms": 5000, "content_patience_ms": 30000, {CAPACITY}, {}, {players}, {DEVTOOLS}, {SENDING}}}"#,
                world(1, 1, 1, 1)
            );
            ServerContent::parse(&json).is_ok()
        };
        assert!(keeping(0) && keeping(MAX_KEEP_CHARACTER_AFTER_S));
        assert!(!keeping(MAX_KEEP_CHARACTER_AFTER_S + 1));
    }

    #[test]
    fn every_seats_spawn_column_is_within_the_span_of_the_world() {
        let spawning = |spacing: i32| {
            let players =
                PLAYERS.replace(r#""spawn_spacing_voxels": 8"#, &format!(r#""spawn_spacing_voxels": {spacing}"#));
            let json = format!(
                r#"{{"tick_hz": 20, "port": 1, "threads": 2, "idle_timeout_ms": 5000, "join_patience_ms": 5000, "content_patience_ms": 30000, {CAPACITY}, {}, {players}, {DEVTOOLS}, {SENDING}}}"#,
                world(1, 1, 1, 1)
            );
            ServerContent::parse(&json).map(drop)
        };
        // Two seats: the second is one spacing from the first.
        assert!(spawning(0).is_ok() && spawning(MAX_SPAWN_VOXELS).is_ok() && spawning(-MAX_SPAWN_VOXELS).is_ok());
        let past = i64::from(MAX_SPAWN_VOXELS) + 1;
        let refusal =
            format!("players.spawn_x of the last seat {past} is outside -{MAX_SPAWN_VOXELS}..={MAX_SPAWN_VOXELS}");
        assert_eq!(spawning(MAX_SPAWN_VOXELS + 1), Err(refusal), "the second seat would stand past the span");
    }

    #[test]
    fn mob_spawns_are_validated_and_ordered_by_key() {
        let with_mobs = |mobs: &str| {
            let world = world(8, 64, 4, 1000).replace(r#""mobs": {}"#, &format!(r#""mobs": {mobs}"#));
            server(20, 5000, &world)
        };
        // CAPACITY has 2 players and 4 actors, so room for 2 mobs.
        let two = with_mobs(
            r#"{"t:second": {"kind": "mork.test:hunter", "x": 10, "z": -5, "heading_deg": 90.0},
                "t:first": {"kind": "mork.test:hunter", "x": 0, "z": 0, "heading_deg": 0.0}}"#,
        )
        .expect("two mobs fit the room");
        let keys: Vec<_> = two.world.mob_spawns().map(|(key, _)| key).collect();
        assert_eq!(keys, ["t:first", "t:second"], "spawns are read in sorted-key order");
        assert_eq!(two.validate_against_actors(test_shared().actors(), false), Ok(()));

        // Exceeding mobs' room (3 > 4 - 2).
        let three = with_mobs(
            r#"{"t:a": {"kind": "mork.test:hunter", "x": 0, "z": 0, "heading_deg": 0.0},
                "t:b": {"kind": "mork.test:hunter", "x": 1, "z": 0, "heading_deg": 0.0},
                "t:c": {"kind": "mork.test:hunter", "x": 2, "z": 0, "heading_deg": 0.0}}"#,
        );
        assert!(three.is_err_and(|why| why.contains("world.mobs") && why.contains("mobs' room")));

        // Unknown kind and the players' kind; a kind with no mechanism at all is a mob's.
        let unknown = with_mobs(r#"{"t:a": {"kind": "mork.test:ghost", "x": 0, "z": 0, "heading_deg": 0.0}}"#)
            .expect("syntactically valid");
        assert!(
            unknown
                .validate_against_actors(test_shared().actors(), false)
                .is_err_and(|why| why.contains("is not one of the kinds"))
        );
        let player = with_mobs(r#"{"t:a": {"kind": "mork.test:player", "x": 0, "z": 0, "heading_deg": 0.0}}"#)
            .expect("syntactically valid");
        assert!(
            player
                .validate_against_actors(test_shared().actors(), false)
                .is_err_and(|why| why.contains("is the players'"))
        );
        let passive = with_mobs(r#"{"t:a": {"kind": "mork.test:crawler", "x": 0, "z": 0, "heading_deg": 0.0}}"#)
            .expect("syntactically valid");
        assert_eq!(passive.validate_against_actors(test_shared().actors(), false), Ok(()));

        // Single-entry valid control, then each field's specific diagnostic.
        let one = |key: &str, x: i32, z: i32, heading_deg: f32| {
            with_mobs(&format!(
                r#"{{"{key}": {{"kind": "mork.test:hunter", "x": {x}, "z": {z}, "heading_deg": {heading_deg}}}}}"#
            ))
        };
        assert!(one("t:a", MAX_SPAWN_VOXELS, -MAX_SPAWN_VOXELS, 360.0).is_ok());

        assert!(
            one("bare", 0, 0, 0.0).is_err_and(|why| why.contains("mob spawn") && why.contains("bare")),
            "bare key must be rejected as a bad mob spawn key"
        );
        let past = MAX_SPAWN_VOXELS + 1;
        assert_eq!(
            one("t:a", past, 0, 0.0),
            Err(format!("world.mobs.t:a.x {past} is outside -{MAX_SPAWN_VOXELS}..={MAX_SPAWN_VOXELS}"))
        );
        assert_eq!(
            one("t:a", 0, -past, 0.0),
            Err(format!("world.mobs.t:a.z {} is outside -{MAX_SPAWN_VOXELS}..={MAX_SPAWN_VOXELS}", -past))
        );
        assert_eq!(one("t:a", 0, 0, 400.0), Err("world.mobs.t:a.heading_deg 400 is outside -360..=360".to_string()));
    }

    #[test]
    fn the_base_server_has_a_mob_look_at_a_player_every_fourth_tick() {
        let base = ServerContent::load(&base()).expect("the base server content loads");
        assert_eq!(base.world.look_every_ticks, 4, "the owner's choice: a change of it is a choice too");
    }

    #[test]
    fn a_look_comes_at_least_every_tick_and_before_any_hunter_forgets() {
        let actors = test_shared().actors();
        let remembered = actors
            .kinds
            .values()
            .filter_map(|kind| kind.hunt)
            .map(|hunt| duration_ticks(hunt.give_up_s, 20))
            .min()
            .expect("a hunting kind");
        let every = |ticks: u64| {
            let world =
                world(8, 64, 4, 1000).replace(r#""look_every_ticks": 4"#, &format!(r#""look_every_ticks": {ticks}"#));
            server(20, 5000, &world)
        };
        let refused = every(0).expect_err("never looked at");
        assert!(refused.contains("world.look_every_ticks"), "{refused}");
        // Any count, not the powers of two alone.
        for ticks in [1, 3, remembered] {
            let server = every(ticks).expect("a turn of at least a tick");
            assert_eq!(server.validate_looks(actors), Ok(()), "{ticks} ticks");
        }
        let server = every(remembered + 1).expect("whole on its own");
        let refused = server.validate_looks(actors).expect_err("forgets before it looks");
        assert!(refused.contains("world.look_every_ticks") && refused.contains("hunt.give_up_s"), "{refused}");
        assert_eq!(server.validate_against_actors(actors, false), Err(refused));
    }

    #[test]
    fn navigation_is_sized_where_a_kind_navigates_and_bounded() {
        let navigating = test_shared().actors();
        let mut steering = navigating.clone();
        steering.kinds.values_mut().for_each(|kind| kind.navigation = None);
        assert!(navigating.navigates() && !steering.navigates());

        let fine = server(20, 5000, &world(8, 64, 4, 1000)).expect("a server that sizes navigation");
        assert_eq!(fine.validate_navigation(navigating), Ok(()));
        let limits = fine.config().navigation().expect("sized");
        assert_eq!((limits.fields, limits.field_box, limits.work_per_tick), (2, [3, 3, 3], 100));

        let without = |stated: &str, unstated: &str| {
            let capacity = CAPACITY.replace(stated, unstated);
            server_with(&capacity, 20, 5000, &world(8, 64, 4, 1000)).expect("each is optional where no kind navigates")
        };
        let no_fields = without(r#""nav_fields": 2"#, r#""nav_fields": null"#);
        let no_box = without(r#""nav_field_box": [3, 3, 3]"#, r#""nav_field_box": null"#);
        let no_work = server(
            20,
            5000,
            &world(8, 64, 4, 1000).replace(r#""nav_work_per_tick": 100"#, r#""nav_work_per_tick": null"#),
        )
        .expect("optional where no kind navigates");
        for (server, name) in [
            (&no_fields, "capacity.nav_fields"),
            (&no_box, "capacity.nav_field_box"),
            (&no_work, "world.nav_work_per_tick"),
        ] {
            assert_eq!(server.config().navigation(), None);
            assert_eq!(server.validate_against_actors(&steering, false), Ok(()), "no kind navigates");
            assert!(
                server.validate_navigation(navigating).is_err_and(|why| why.contains(name)),
                "{name} is required where a kind navigates"
            );
        }

        let sized = |field: &str, value: &str| {
            let capacity = CAPACITY
                .replace(
                    r#""nav_fields": 2"#,
                    &format!(r#""nav_fields": {}"#, if field == "fields" { value } else { "2" }),
                )
                .replace(
                    r#""nav_field_box": [3, 3, 3]"#,
                    &format!(r#""nav_field_box": {}"#, if field == "box" { value } else { "[3, 3, 3]" }),
                );
            let world = world(8, 64, 4, 1000).replace(
                r#""nav_work_per_tick": 100"#,
                &format!(r#""nav_work_per_tick": {}"#, if field == "work" { value } else { "100" }),
            );
            server_with(&capacity, 20, 5000, &world).is_ok()
        };
        assert!(
            sized("fields", &MAX_NAV_FIELDS.to_string())
                && !sized("fields", "0")
                && !sized("fields", &(MAX_NAV_FIELDS + 1).to_string())
        );
        let side = MAX_NAV_FIELD_BOX_SIDE;
        assert!(sized("box", &format!("[{side}, 1, {side}]")) && !sized("box", &format!("[{}, 1, 1]", side + 1)));
        assert!(!sized("box", "[1, 0, 1]"), "a box has a place along every axis");
        assert!(sized("work", &MAX_NAV_WORK_PER_TICK.to_string()) && !sized("work", "0"));
        assert!(!sized("work", &(MAX_NAV_WORK_PER_TICK + 1).to_string()));
    }

    const HERDS: &str = r#"{"max_herds": 64, "max_members": 2048, "max_per_herd": 128,
        "unfold_margin_m": 64, "fold_margin_m": 128, "join_radius_m": 64,
        "near_radius_m": 8, "wide_radius_m": 32, "widen_after_s": 10,
        "fold_after_s": 60, "body_area_m2": 4, "edited_margin_m": 16}"#;

    fn server_with_herd_parts(herds_json: Option<&str>, seeds_json: Option<&str>) -> Result<ServerContent, String> {
        use std::fmt::Write;
        let mut extra = String::from(r#""bash": {"damaged_blocks": 8, "breaks_per_tick": 1, "damage_lasts_s": 10}, "#);
        if let Some(herds) = herds_json {
            let _ = write!(extra, r#""herds": {herds}, "#);
        }
        if let Some(seeds) = seeds_json {
            let _ = write!(extra, r#""herd_seeds": {seeds}, "#);
        }
        extra.push_str(r#""mobs": {}"#);
        let world = world(8, 64, 4, 1000).replace(r#""mobs": {}"#, &extra);
        server(20, 5000, &world)
    }

    fn server_with_herds(herds_json: &str) -> Result<ServerContent, String> {
        server_with_herd_parts(Some(herds_json), Some("{}"))
    }

    #[test]
    fn base_server_declares_herd_defaults_with_no_seeds() {
        let base = ServerContent::load(&base()).expect("base server loads");
        assert_eq!(
            base.world.herds,
            Some(ServerHerdsContent {
                max_herds: 64,
                max_members: 2048,
                max_per_herd: 128,
                unfold_margin_m: 64,
                fold_margin_m: 128,
                join_radius_m: 64,
                near_radius_m: 8,
                wide_radius_m: 32,
                widen_after_s: 10,
                fold_after_s: 60,
                body_area_m2: 4.0,
                edited_margin_m: 16,
            })
        );
        assert!(base.world.herd_seeds.is_empty(), "base game seeds no herds");
    }

    #[test]
    fn world_herds_is_required_where_a_kind_herds_and_unused_where_none_does() {
        let without_herds = server_with_herd_parts(None, None).expect("valid without world.herds");
        let test_actors = test_shared().actors();
        assert!(!test_actors.herds());
        assert_eq!(without_herds.resolve_against_actors(test_actors, false), Ok((vec![], vec![])));

        let base_shared = super::super::SharedContent::load(&base()).expect("base shared");
        assert!(base_shared.actors().herds());
        let err = without_herds.resolve_against_actors(base_shared.actors(), false).expect_err("world.herds required");
        assert!(err.contains("world.herds"), "{err}");

        let with_herds = server_with_herds(HERDS).expect("valid with world.herds");
        assert_eq!(with_herds.resolve_against_actors(base_shared.actors(), false), Ok((vec![], vec![])));
        assert_eq!(with_herds.resolve_against_actors(test_actors, false), Ok((vec![], vec![])));
    }

    #[test]
    fn herd_settings_and_relations_are_refused_by_name_with_numbers() {
        let base_val: serde_json::Value = serde_json::from_str(HERDS).expect("json");
        let check = |mutate: &dyn Fn(&mut serde_json::Value)| {
            let mut val = base_val.clone();
            mutate(&mut val);
            server_with_herds(&val.to_string())
        };

        // Unfold margin must strictly exceed wide_radius_m.
        for bad in [32_u32, 16] {
            let err = check(&|v| {
                v["unfold_margin_m"] = bad.into();
            })
            .expect_err("unfold_margin_m <= wide_radius_m");
            assert!(
                err.contains("unfold_margin_m")
                    && err.contains("wide_radius_m")
                    && err.contains(&bad.to_string())
                    && err.contains("32"),
                "{err}"
            );
        }
        assert!(
            check(&|v| {
                v["unfold_margin_m"] = 33.into();
            })
            .is_ok()
        );

        // Fold margin must be at least unfold_margin_m + join_radius_m.
        let err = check(&|v| {
            v["fold_margin_m"] = 127.into();
        })
        .expect_err("127 < 64 + 64");
        assert!(
            err.contains("fold_margin_m")
                && err.contains("unfold_margin_m")
                && err.contains("join_radius_m")
                && err.contains("127")
                && err.contains("128"),
            "{err}"
        );
        assert!(
            check(&|v| {
                v["fold_margin_m"] = 128.into();
            })
            .is_ok()
        );

        // Scalar bounds, each refused by name with numbers.
        for (field, bad) in [
            ("max_herds", serde_json::json!(0)),
            ("max_herds", serde_json::json!(MAX_HERDS + 1)),
            ("max_members", serde_json::json!(0)),
            ("max_members", serde_json::json!(MAX_HERD_MEMBERS + 1)),
            ("max_per_herd", serde_json::json!(0)),
            ("max_per_herd", serde_json::json!(2049)),
            ("near_radius_m", serde_json::json!(0)),
            ("near_radius_m", serde_json::json!(MAX_HERD_SPOT_RADIUS_M + 1)),
            ("wide_radius_m", serde_json::json!(7)),
            ("wide_radius_m", serde_json::json!(MAX_HERD_SPOT_RADIUS_M + 1)),
            ("unfold_margin_m", serde_json::json!(MAX_HERD_MARGIN_M + 1)),
            ("join_radius_m", serde_json::json!(0)),
            ("join_radius_m", serde_json::json!(MAX_HERD_MARGIN_M + 1)),
            ("fold_margin_m", serde_json::json!(MAX_HERD_FOLD_MARGIN_M + 1)),
            ("widen_after_s", serde_json::json!(0)),
            ("widen_after_s", serde_json::json!(MAX_HERD_WAIT_S + 1)),
            ("fold_after_s", serde_json::json!(0)),
            ("fold_after_s", serde_json::json!(MAX_HERD_WAIT_S + 1)),
            ("body_area_m2", serde_json::json!(0.0)),
            ("body_area_m2", serde_json::json!(0.1)),
            ("body_area_m2", serde_json::json!(MAX_HERD_BODY_AREA_M2 + 1.0)),
            ("edited_margin_m", serde_json::json!(MAX_HERD_EDITED_MARGIN_M + 1)),
        ] {
            let err = check(&|v| {
                v[field] = bad.clone();
            })
            .expect_err(&format!("{field} = {bad}"));
            assert!(err.contains(&format!("world.herds.{field}")), "{field} {bad}: {err}");
        }
        // Non-number JSON values and NaN/Inf floats are refused.
        assert!(
            check(&|v| {
                v["body_area_m2"] = serde_json::json!("four");
            })
            .is_err()
        );
        assert!(
            check(&|v| {
                v["max_herds"] = serde_json::json!("many");
            })
            .is_err()
        );
        let valid_cfg = server_with_herds(HERDS).expect("valid").world.herds.expect("herds");
        for bad_area in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let err = ServerHerdsContent { body_area_m2: bad_area, ..valid_cfg }.validate().expect_err("non-finite");
            assert!(err.contains("world.herds.body_area_m2"), "{err}");
        }
        // edited_margin_m = 0 disables the exclusion and is accepted.
        assert!(
            check(&|v| {
                v["edited_margin_m"] = 0.into();
            })
            .is_ok()
        );
    }

    #[test]
    fn herd_seeds_refuse_overflow_bad_geometry_bad_counts_and_non_herding_kinds() {
        let with_seeds = |seeds: serde_json::Value| server_with_herd_parts(Some(HERDS), Some(&seeds.to_string()));
        let area_seed = |count: u32, min: u32, max: u32, side: u32, clear: u32| {
            serde_json::json!({
                "kind": "mork.bestiary:zombie_1",
                "min_count": min,
                "max_count": max,
                "placement": { "area": { "count": count, "area_side_m": side, "clear_radius_m": clear } }
            })
        };
        let place_of = |kind: &str, min: u32, max: u32, x_m: i32, z_m: i32| {
            serde_json::json!({
                "kind": kind,
                "min_count": min,
                "max_count": max,
                "placement": { "place": { "x_m": x_m, "z_m": z_m } }
            })
        };
        let place_seed =
            |min: u32, max: u32, x_m: i32, z_m: i32| place_of("mork.bestiary:zombie_1", min, max, x_m, z_m);

        let has = |err: &str, parts: &[&str]| {
            for part in parts {
                assert!(err.contains(part), "expected {part:?} in {err:?}");
            }
        };

        // Seeds without world.herds are refused by name; an empty map without world.herds is accepted.
        assert!(server_with_herd_parts(None, Some("{}")).is_ok());
        let no_herds_err =
            server_with_herd_parts(None, Some(&serde_json::json!({ "t:a": place_seed(1, 4, 0, 0) }).to_string()))
                .expect_err("herd_seeds without world.herds");
        has(&no_herds_err, &["world.herd_seeds", "world.herds"]);

        // Sorted-key resolution and exact limit fits: 64 herds and 2048 worst-case members.
        let exact = with_seeds(serde_json::json!({
            "t:second": place_seed(32, 32, 100, -200),
            "t:first": area_seed(63, 1, 32, 4000, 200),
        }))
        .expect("64 herds and 64*32 = 2048 members fit exactly");
        let base_shared = super::super::SharedContent::load(&base()).expect("base shared");
        let (spawns, resolved) = exact.resolve_against_actors(base_shared.actors(), false).expect("resolves once");
        assert_eq!(spawns, []);
        assert_eq!(resolved.len(), 2);
        assert!(matches!(resolved[0].placement, HerdSeedPlacement::Area(_)), "t:first sorts before t:second");
        assert_eq!(resolved[1].placement, HerdSeedPlacement::Place(HerdSeedPlace { x_m: 100, z_m: -200 }));

        // Total herds exceeds max_herds (65 > 64).
        let err = with_seeds(serde_json::json!({
            "t:a": area_seed(64, 1, 1, 4000, 200),
            "t:b": place_seed(1, 1, 0, 0),
        }))
        .expect_err("65 > 64");
        has(&err, &["world.herd_seeds", "65", "64", "max_herds"]);

        // Total worst-case members exceeds max_members (2049 > 2048).
        let err = with_seeds(serde_json::json!({
            "t:a": area_seed(16, 1, 128, 4000, 200),
            "t:b": place_seed(1, 1, 0, 0),
        }))
        .expect_err("2049 > 2048");
        has(&err, &["world.herd_seeds", "2049", "2048", "max_members"]);

        // Single seed max_count exceeds max_per_herd (129 > 128).
        let err = with_seeds(serde_json::json!({ "t:a": place_seed(1, 129, 0, 0) })).expect_err("129 > 128");
        has(&err, &["world.herd_seeds.t:a", "129", "128", "max_per_herd"]);

        // min_count == 0 and min_count > max_count.
        let err = with_seeds(serde_json::json!({ "t:a": place_seed(0, 10, 0, 0) })).expect_err("min 0");
        has(&err, &["world.herd_seeds.t:a", "min_count", "0"]);
        let err = with_seeds(serde_json::json!({ "t:a": place_seed(11, 10, 0, 0) })).expect_err("min > max");
        has(&err, &["world.herd_seeds.t:a", "11", "10"]);

        // Ring leaves no room in square (2 * clear >= side), and 1 m of room succeeds.
        for (side, clear) in [(200, 100), (200, 150)] {
            let err = with_seeds(serde_json::json!({ "t:a": area_seed(1, 1, 4, side, clear) })).expect_err("no room");
            has(&err, &["world.herd_seeds.t:a", &side.to_string(), &clear.to_string()]);
        }
        assert!(with_seeds(serde_json::json!({ "t:a": area_seed(1, 1, 4, 201, 100) })).is_ok());
        assert!(with_seeds(serde_json::json!({ "t:a": area_seed(1, 1, 4, 1, 0) })).is_ok());

        // Area count 0, side 0, place out of world bounds, bad key.
        assert!(with_seeds(serde_json::json!({ "t:a": area_seed(0, 1, 4, 200, 0) })).is_err());
        assert!(with_seeds(serde_json::json!({ "t:a": area_seed(1, 1, 4, 0, 0) })).is_err());
        assert!(with_seeds(serde_json::json!({ "bare": place_seed(1, 4, 0, 0) })).is_err());
        assert!(
            with_seeds(serde_json::json!({ "t:a": place_seed(1, 4, MAX_HERD_PLACE_M, -MAX_HERD_PLACE_M) })).is_ok()
        );
        let past = MAX_HERD_PLACE_M + 1;
        let err = with_seeds(serde_json::json!({ "t:a": place_seed(1, 4, past, 0) })).expect_err("x past world");
        has(&err, &["world.herd_seeds.t:a", "x_m", &past.to_string()]);

        // Kind without herd (bogling) and unknown kind are refused against actors.
        let no_herd =
            with_seeds(serde_json::json!({ "t:bad": place_of("mork.bestiary:bogling", 1, 4, 0, 0) })).expect("valid");
        let err = no_herd.validate_against_actors(base_shared.actors(), false).expect_err("bogling has no herd");
        has(&err, &["world.herd_seeds.t:bad", "mork.bestiary:bogling", "no herd"]);
        let unknown =
            with_seeds(serde_json::json!({ "t:ghost": place_of("mork.bestiary:ghost", 1, 4, 0, 0) })).expect("valid");
        let err = unknown.validate_against_actors(base_shared.actors(), false).expect_err("unknown kind");
        has(&err, &["world.herd_seeds.t:ghost", "mork.bestiary:ghost"]);
    }
}
