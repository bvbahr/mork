//! Fixed table of herds (`world.herds`), allocated once at load and never grown
//! (D-PSG42SGCEEZ762OS). Each line represents a group of mobs of one kind that share a horizontal
//! place, home, and goal; folded members are counted on the line while live members carry their
//! herd's `HerdId` on `Mob` so live counts are always derived from the mobs table.
//!
//! Coordinates are whole-number micrometres (`HERD_UNITS_PER_METRE = 1_000_000`) with no height,
//! keeping exact integer arithmetic anywhere in the world (D-NSOU4ADVCOQXUYOB) while dividing
//! evenly by chunk edges (8 m), voxels (0.5 m, centre +0.25 m), and `MAX_TICK_HZ` (1000 Hz) so
//! even the slowest permitted pace (`MIN_HERD_PACE_M_PER_S = 0.01 m/s`) advances by 10 µm/tick.
//!
//! All durations on a line (`rest_ticks`, `wait_ticks`, `quiet_ticks`) are stored as remaining or
//! elapsed tick counts rather than absolute tick numbers so a fresh server start at the same tick
//! rate leaves them unchanged (at another rate the save reader rescales them).

use std::num::NonZeroU32;

use mork_core::actors::position::MorkPosition;
use mork_core::content::{
    HerdSeed, HerdSeedArea, HerdSeedPlacement, HerdTable, MAX_HERD_REST_S, MAX_HERD_WAIT_S, MAX_TICK_HZ, ServerConfig,
    ServerHerdsContent, ServerPlayersContent,
};
use mork_core::movement::duration_ticks;
use mork_core::world::coords::{CHUNK_EDGE_METRES, MAX_CHUNK_XZ, VOXELS_PER_METRE};

use crate::mobs::HerdAnchor;
use crate::stats::{HerdFolds, HerdRefusals, HerdStats, HerdStayedLive};
use crate::storage::SavedHerds;

#[cfg(feature = "test-hooks")]
pub mod bench;
pub(crate) use super::cost;
#[cfg(test)]
mod facet_tests;
mod fold;
#[cfg(test)]
mod fold_tests;
mod travel;
#[cfg(test)]
mod travel_tests;
mod unfold;
#[cfg(test)]
mod unfold_tests;

pub(crate) use fold::within_join_radius;
use unfold::HeldTry;
pub(crate) use unfold::MAX_TRIES_PER_TICK;

/// Whole-number horizontal coordinate units per metre (micrometres).
pub(crate) const HERD_UNITS_PER_METRE: i64 = 1_000_000;

/// Width of one voxel in herd units (500,000 µm = 0.5 m).
pub(crate) const VOXEL_UM: i64 = HERD_UNITS_PER_METRE / VOXELS_PER_METRE as i64;

/// Width of one chunk in herd units (8,000,000 µm = 8 m).
pub(crate) const CHUNK_UM: i64 = CHUNK_EDGE_METRES as i64 * HERD_UNITS_PER_METRE;

/// Inclusive minimum horizontal world coordinate in micrometres (`-MAX_CHUNK_XZ * CHUNK_UM`).
pub(crate) const MIN_WORLD_UM: i64 = -(MAX_CHUNK_XZ as i64) * CHUNK_UM;

/// Exclusive maximum horizontal world coordinate in micrometres (`(MAX_CHUNK_XZ + 1) * CHUNK_UM`),
/// matching `ChunkPos::in_world`'s `-MAX_CHUNK_XZ..=MAX_CHUNK_XZ` chunk span.
pub(crate) const MAX_WORLD_UM: i64 = (MAX_CHUNK_XZ as i64 + 1) * CHUNK_UM;

/// Mechanism ceiling on saved `rest_ticks` across any server tick rate (`MAX_HERD_REST_S * MAX_TICK_HZ`).
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "MAX_HERD_REST_S (86400.0) is an exact whole number of seconds and 86_400 * MAX_TICK_HZ fits u32"
)]
pub(crate) const MAX_HERD_REST_TICKS: u32 = (MAX_HERD_REST_S as u32) * MAX_TICK_HZ;

/// Mechanism ceiling on saved `quiet_ticks` across any server tick rate (`MAX_HERD_WAIT_S * MAX_TICK_HZ`).
pub(crate) const MAX_HERD_QUIET_TICKS: u32 = MAX_HERD_WAIT_S * MAX_TICK_HZ;

const _: () = assert!(HERD_UNITS_PER_METRE % VOXELS_PER_METRE as i64 == 0);
const _: () = assert!(VOXEL_UM % 2 == 0);

/// Unique, never-reused identifier of a herd line (`1..=u32::MAX`). Encoded as `0` for `None` on
/// live mob save records, giving `Option<HerdId>` the same 4-byte size as `HerdId`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct HerdId(NonZeroU32);

impl HerdId {
    pub(crate) const fn new(id: NonZeroU32) -> Self {
        Self(id)
    }

    pub(crate) const fn from_raw(raw: u32) -> Option<Self> {
        match NonZeroU32::new(raw) {
            Some(id) => Some(Self(id)),
            None => None,
        }
    }

    pub(crate) const fn get(self) -> u32 {
        self.0.get()
    }

    pub(crate) const fn raw(herd: Option<Self>) -> u32 {
        match herd {
            Some(id) => id.0.get(),
            None => 0,
        }
    }
}

/// Whole-number horizontal world position with no height, in micrometres (`(east, south)`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct HerdPos {
    pub(crate) x: i64,
    pub(crate) z: i64,
}

impl HerdPos {
    /// Position at exact whole-metre world coordinates `(x_m, z_m)`.
    pub(crate) const fn from_metres(x_m: i32, z_m: i32) -> Self {
        Self { x: x_m as i64 * HERD_UNITS_PER_METRE, z: z_m as i64 * HERD_UNITS_PER_METRE }
    }

    /// Horizontal centre of voxel column `(vx, vz)`, matching `MorkPosition::of_voxel_centre`.
    pub(crate) const fn of_voxel_centre(vx: i32, vz: i32) -> Self {
        Self { x: vx as i64 * VOXEL_UM + VOXEL_UM / 2, z: vz as i64 * VOXEL_UM + VOXEL_UM / 2 }
    }

    /// Whether both horizontal coordinates lie within the world's horizontal chunk span.
    pub(crate) const fn in_world(self) -> bool {
        self.x >= MIN_WORLD_UM && self.x < MAX_WORLD_UM && self.z >= MIN_WORLD_UM && self.z < MAX_WORLD_UM
    }

    /// Nearest micrometre horizontal position to `pos`, preserving exact chunk coordinates
    /// anywhere in the world (D-NSOU4ADVCOQXUYOB).
    pub(crate) fn from_position(pos: &MorkPosition) -> Self {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_precision_loss,
            reason = "chunk-local offset is in [0, 8) m, so scaled micrometres fit [0, CHUNK_UM)"
        )]
        let axis = |chunk: i32, offset: f32| {
            let local_um = ((f64::from(offset) * (HERD_UNITS_PER_METRE as f64)).round() as i64).clamp(0, CHUNK_UM - 1);
            (i64::from(chunk) * CHUNK_UM + local_um).clamp(MIN_WORLD_UM, MAX_WORLD_UM - 1)
        };
        Self { x: axis(pos.chunk[0], pos.offset[0]), z: axis(pos.chunk[2], pos.offset[2]) }
    }

    /// Nearest chunk-local `MorkPosition` at height 0, preserving exact chunk coordinates anywhere
    /// in the world (D-NSOU4ADVCOQXUYOB).
    pub(crate) fn to_position(self) -> MorkPosition {
        let chunk_x = i32::try_from(self.x.div_euclid(CHUNK_UM)).expect("herd x chunk fits i32");
        let chunk_z = i32::try_from(self.z.div_euclid(CHUNK_UM)).expect("herd z chunk fits i32");
        #[allow(clippy::cast_precision_loss, reason = "chunk edge in metres is exact in f32")]
        let edge = CHUNK_EDGE_METRES as f32;
        #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss, reason = "remainder in [0, 8) m")]
        let off_x = ((self.x.rem_euclid(CHUNK_UM) as f64) / (HERD_UNITS_PER_METRE as f64)) as f32;
        #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss, reason = "remainder in [0, 8) m")]
        let off_z = ((self.z.rem_euclid(CHUNK_UM) as f64) / (HERD_UNITS_PER_METRE as f64)) as f32;
        MorkPosition {
            chunk: [chunk_x, 0, chunk_z],
            offset: [off_x.min(edge.next_down()), 0.0, off_z.min(edge.next_down())],
        }
    }

    /// Horizontal Chebyshev distance to `other`, in micrometres.
    #[cfg(test)]
    pub(crate) const fn chebyshev_um(self, other: Self) -> u64 {
        let dx = self.x.abs_diff(other.x);
        let dz = self.z.abs_diff(other.z);
        if dx >= dz { dx } else { dz }
    }
}

/// Horizontal centre of the world's player spawn column, about which `Area` herd seeds scatter.
pub(crate) const fn spawn_origin(players: &ServerPlayersContent) -> HerdPos {
    HerdPos::of_voxel_centre(players.spawn_x, players.spawn_z)
}

/// Progress of a herd's unfolding spot search: current spiral spot index and how many full wraps
/// have turned the spiral's starting angle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SearchProgress {
    /// Index of the next spiral spot to try (`0` at the centre of the spiral).
    pub(crate) spot: u32,
    /// Completed passes through the spiral; each full wrap rotates the search angle.
    pub(crate) turn: u32,
}

impl SearchProgress {
    pub(crate) const ZERO: Self = Self { spot: 0, turn: 0 };
}

/// One line in the fixed herd table: 79 bytes on disk (little-endian, packed), 80 bytes in memory
/// (1 byte tail padding).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Herd {
    /// Current horizontal place in micrometres.
    pub(crate) place: HerdPos,
    /// Horizontal home anchor in micrometres (where it was seeded, where an unherded mob began it,
    /// or the old herd's home when members left behind start a new line).
    pub(crate) home: HerdPos,
    /// Current travel destination in micrometres (`goal == place` while resting).
    pub(crate) goal: HerdPos,
    /// Unique, never-reused herd number.
    pub(crate) id: HerdId,
    /// Trip number (`0` during the initial rest, incremented as each trip begins); indexes the
    /// deterministic stream drawn for each trip.
    pub(crate) trips: u32,
    /// Ticks still remaining in the current rest before drawing the next trip (`0` while moving).
    pub(crate) rest_ticks: u32,
    /// Elapsed ticks waited while unfolding; widens the spot radius past `widen_after_s`.
    pub(crate) wait_ticks: u32,
    /// Unfolding spiral cursor, carried across ticks and restarts.
    pub(crate) search: SearchProgress,
    /// Elapsed ticks with no player within unfolding reach; resets `wait_ticks` and `search` past
    /// `fold_after_s`.
    pub(crate) quiet_ticks: u32,
    /// Members currently folded in this line (live members are counted from `Mobs`).
    pub(crate) folded: u16,
    /// Actor kind number, guaranteed to carry `KindContent::herd`.
    pub(crate) kind: u8,
}

impl Herd {
    /// Exact serialized width of one herd line in the save format, in bytes.
    pub(crate) const ENCODED_BYTES: usize = 79;

    /// Resets unfolding wait, search progress, and quiet timer back to the start. A caller with the
    /// table calls [`Herds::reset_unfold`].
    fn reset_unfold(&mut self) {
        self.wait_ticks = 0;
        self.search = SearchProgress::ZERO;
        self.quiet_ticks = 0;
    }
}

const _: () = assert!(size_of::<Herd>() == 80);

/// Deterministic per-herd PRNG stream (splitmix64), seeded solely from the world's `secret_seed`,
/// the herd's never-reused `id`, and its `trip` number.
///
/// Uses a distinct Weyl increment (`GAMMA`) and domain tag from `WanderStream` and excludes
/// `terrain_seed` so no mob's stream repeats it and nothing sent to clients lets them derive herd
/// draws (D-FM5HROUS7T3JWQNK).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct HerdStream {
    state: u64,
}

impl HerdStream {
    /// Odd Weyl increment distinct from `WanderStream::GAMMA` (`0x9e37_79b9_7f4a_7c15`).
    const GAMMA: u64 = 0x517c_c1b7_2722_0a95;
    const DOMAIN: u64 = u64::from_le_bytes(*b"MORKHERD");

    pub(crate) fn for_herd(secret_seed: u64, id: HerdId, trip: u32) -> Self {
        let tag = (u64::from(trip) << 32) | u64::from(id.get());
        let mut mix = Self { state: secret_seed ^ Self::DOMAIN ^ tag.wrapping_mul(Self::GAMMA) };
        let seeded = mix.next_u64();
        Self { state: seeded }
    }

    /// Deterministic facing (`0..65536`) for a member unfolding from `id` on `trips` at `search`,
    /// derived from `secret_seed` in a domain separate from trip draws.
    #[allow(clippy::cast_possible_truncation, reason = "top 16 bits of u64 fit u16")]
    pub(crate) fn unfold_yaw(secret_seed: u64, id: HerdId, trips: u32, search: SearchProgress) -> u16 {
        const FACE_DOMAIN: u64 = u64::from_le_bytes(*b"MORKFACE");
        const SPOT_GAMMA: u64 = 0x9e37_79b9_7f4a_7c15;
        let herd_tag = (u64::from(trips) << 32) | u64::from(id.get());
        let spot_tag = (u64::from(search.turn) << 32) | u64::from(search.spot);
        let mut mix = Self {
            state: secret_seed ^ FACE_DOMAIN ^ herd_tag.wrapping_mul(Self::GAMMA) ^ spot_tag.wrapping_mul(SPOT_GAMMA),
        };
        (mix.next_u64() >> 48) as u16
    }

    pub(crate) fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(Self::GAMMA);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Unbiased uniform integer in `0..bound` (`bound > 0`).
    pub(crate) fn below(&mut self, bound: u64) -> u64 {
        debug_assert!(bound > 0);
        let threshold = bound.wrapping_neg() % bound;
        loop {
            let sample = self.next_u64();
            if sample >= threshold {
                return sample % bound;
            }
        }
    }

    /// Unbiased uniform integer in `min..=max` (`min <= max`).
    pub(crate) fn range_u64(&mut self, min: u64, max: u64) -> u64 {
        debug_assert!(min <= max);
        let span = max - min;
        if span == u64::MAX {
            return self.next_u64();
        }
        min + self.below(span + 1)
    }
}

/// Draws a uniform point in `origin ± area_side_m/2`, strictly outside Chebyshev radius
/// `clear_radius_m` when `clear_radius_m > 0`, without rejecting drawn points (`below` still
/// uses rejection for its bounded integers).
fn draw_in_area(stream: &mut HerdStream, origin: HerdPos, area: HerdSeedArea) -> HerdPos {
    let half = i64::from(area.area_side_m) * (HERD_UNITS_PER_METRE / 2);
    let clear = i64::from(area.clear_radius_m) * HERD_UNITS_PER_METRE;
    debug_assert!(clear < half, "validated clear_radius_m leaves room in area_side_m");
    let (dx, dz) = if clear == 0 {
        let span = u64::try_from(half).expect("half is non-negative") * 2 + 1;
        let x = -half + i64::try_from(stream.below(span)).expect("offset fits i64");
        let z = -half + i64::try_from(stream.below(span)).expect("offset fits i64");
        (x, z)
    } else {
        // Decompose [-half, half]^2 \ [-clear, clear]^2 into 4 disjoint congruent rectangles of
        // (half - clear) x (half + clear + 1) micrometres so every point has equal probability
        // and max(|dx|, |dz|) is strictly in (clear, half] (hence also outside the Euclidean circle).
        let thick = u64::try_from(half - clear).expect("half > clear");
        let along_span = u64::try_from(half + clear + 1).expect("positive span");
        let side = stream.below(4);
        let outer = clear + 1 + i64::try_from(stream.below(thick)).expect("fits i64");
        let along = -clear + i64::try_from(stream.below(along_span)).expect("fits i64");
        match side {
            0 => (outer, along),
            1 => (-along, outer),
            2 => (-outer, -along),
            _ => (along, -outer),
        }
    };
    HerdPos { x: origin.x + dx, z: origin.z + dz }
}

/// Compact horizontal footprint of one live actor, gathered once per tick that checks body
/// clearance so up to 64 unfolding tries scan a small contiguous buffer.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct BodyFootprint {
    pub(super) chunk_x: i32,
    pub(super) chunk_z: i32,
    pub(super) off_x: f32,
    pub(super) off_z: f32,
    pub(super) radius: f32,
}

/// Fixed-capacity table of herds, sized from `world.herds.max_herds` at load. Lines lie
/// contiguously in creation (strictly ascending `HerdId`) order with no gaps; removing a line
/// shifts trailing lines down without allocating, so table order never depends on restarts.
pub(crate) struct Herds {
    rows: Vec<Herd>,
    next_id: NonZeroU32,
    pub(crate) limits: ServerHerdsContent,
    /// Last herd served a try in unfolding; the next tick resumes after it.
    last_served: Option<HerdId>,
    /// Next slot-slice phase (`0..tick_hz`) for once-a-second folding looks; driven by ticks that
    /// ran and never saved.
    look_phase: u32,
    /// Reusable horizontal footprints of live actors, sized once to `capacity.actors`.
    bodies: Vec<BodyFootprint>,
    waiting: u32,
    waiting_lines: u32,
    longest_wait_ticks: u64,
    unfolded: u64,
    unfolded_wide: u64,
    refused: HerdRefusals,
    folds: HerdFolds,
    trips_completed: u64,
    /// The one try the faceted pass carries to its next tick; never saved.
    held: Option<HeldTry>,
    /// What a tick of the faceted pass may spend, `cost::TICK_CAP` but where a test sets it.
    facet_cap: u32,
}

impl Herds {
    /// What `content` states for herds where a kind of `herd` takes part; `None` where no kind
    /// does, so a server with none allocates and spends nothing for it.
    pub(crate) fn limits(content: &ServerConfig, herd: &HerdTable) -> Option<ServerHerdsContent> {
        herd.any().then(|| content.world.herds.expect("the load requires world.herds where a kind has herd"))
    }

    pub(crate) fn of(content: &ServerConfig, herd: &HerdTable) -> Option<Self> {
        Self::limits(content, herd).map(|limits| Self::new(limits, content.capacity.actors as usize))
    }

    pub(crate) fn bytes(content: &ServerConfig, herd: &HerdTable) -> usize {
        Self::limits(content, herd).map_or(0, |limits| {
            limits.max_herds as usize * size_of::<Herd>()
                + content.capacity.actors as usize * size_of::<BodyFootprint>()
        })
    }

    pub(crate) fn new(limits: ServerHerdsContent, actors: usize) -> Self {
        Self {
            rows: Vec::with_capacity(limits.max_herds as usize),
            next_id: NonZeroU32::MIN,
            limits,
            last_served: None,
            look_phase: 0,
            bodies: Vec::with_capacity(actors),
            waiting: 0,
            waiting_lines: 0,
            longest_wait_ticks: 0,
            unfolded: 0,
            unfolded_wide: 0,
            refused: HerdRefusals::default(),
            folds: HerdFolds::default(),
            trips_completed: 0,
            held: None,
            facet_cap: cost::TICK_CAP,
        }
    }

    /// Resets the unfolding of the herd at row `at`, and marks a try held for it, whose end is then
    /// to leave the new search alone.
    pub(super) fn reset_unfold(&mut self, at: usize) {
        let herd = &mut self.rows[at];
        herd.reset_unfold();
        if let Some(held) = self.held.as_mut().filter(|held| held.horde == herd.id) {
            held.reset = true;
        }
    }

    /// Index of the first herd to serve on a tick: the one after `last_served` in `HerdId` order,
    /// wrapping to 0 when none follows or nothing has been served yet.
    pub(super) fn start_index(&self) -> usize {
        self.last_served.and_then(|last| self.rows.iter().position(|herd| herd.id > last)).unwrap_or(0)
    }

    /// Whether the faceted pass holds a try for its next tick.
    #[cfg(test)]
    pub(crate) fn holds(&self) -> bool {
        self.held.is_some()
    }

    /// Cumulative unfolding spot refusals by reason since the server started.
    pub(crate) fn refused(&self) -> HerdRefusals {
        self.refused
    }

    /// Snapshot of table gauges and cumulative travel, unfolding and folding counters, combined
    /// with live gauges from `Mobs`.
    pub(crate) fn stats(&self, live: u32, far_from_herd: u32, stayed_live: HerdStayedLive) -> HerdStats {
        let travelling =
            u32::try_from(self.rows.iter().filter(|herd| herd.rest_ticks == 0).count()).expect("herd count fits u32");
        HerdStats {
            herds: u32::try_from(self.rows.len()).expect("herd count fits u32"),
            folded: self.folded_total(),
            live,
            far_from_herd,
            travelling,
            trips_completed: self.trips_completed,
            waiting: self.waiting,
            waiting_herds: self.waiting_lines,
            longest_wait_ticks: self.longest_wait_ticks,
            unfolded: self.unfolded,
            unfolded_wide: self.unfolded_wide,
            refused: self.refused,
            folds: self.folds,
            stayed_live,
        }
    }

    /// Place and milling radius of herd `id`, looked up only when a live member begins a wander
    /// leg.
    pub(crate) fn anchor_of(&self, id: HerdId) -> Option<HerdAnchor> {
        let herd = self.get(id)?;
        #[allow(clippy::cast_precision_loss, reason = "near_radius_m is a small whole-metre count")]
        let near_radius_m = self.limits.near_radius_m as f32;
        Some(HerdAnchor { place: herd.place.to_position(), near_radius_m })
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.rows.len()
    }

    #[cfg(test)]
    pub(crate) fn next_id(&self) -> NonZeroU32 {
        self.next_id
    }

    #[cfg(test)]
    pub(crate) fn iter(&self) -> impl Iterator<Item = &Herd> {
        self.rows.iter()
    }

    /// Index of `id` in `rows`, which stays strictly sorted by ascending `HerdId`.
    pub(super) fn row_index(&self, id: HerdId) -> Option<usize> {
        self.rows.binary_search_by_key(&id, |herd| herd.id).ok()
    }

    pub(crate) fn get(&self, id: HerdId) -> Option<&Herd> {
        self.row_index(id).map(|at| &self.rows[at])
    }

    /// Removes the herd line with `id` when its last member (folded and live) is gone, shifting
    /// trailing lines down without allocating to keep creation order intact.
    pub(crate) fn remove(&mut self, id: HerdId) -> bool {
        if let Some(at) = self.row_index(id) {
            self.rows.remove(at);
            true
        } else {
            false
        }
    }

    /// Total members currently folded across all active herds.
    pub(crate) fn folded_total(&self) -> u32 {
        self.rows.iter().map(|herd| u32::from(herd.folded)).sum()
    }

    fn take_next_id(&mut self) -> HerdId {
        let id = HerdId::new(self.next_id);
        self.next_id = self.next_id.checked_add(1).expect("herd id space exhausted");
        id
    }

    fn insert(&mut self, herd: Herd) {
        assert!(self.rows.len() < self.rows.capacity(), "herd table full");
        assert!(self.rows.last().is_none_or(|last| herd.id > last.id), "herd id {} must follow last id", herd.id.get());
        assert!(u32::from(herd.folded) <= self.limits.max_per_herd, "herd folded count exceeds max_per_herd");
        assert!(
            self.folded_total() + u32::from(herd.folded) <= self.limits.max_members,
            "herd members exceed max_members"
        );
        self.rows.push(herd);
    }

    /// Populates a new world's herds from `seeds` in sorted-key order, drawing each herd's count,
    /// place (for `Area` seeds), and initial rest from `(secret_seed, id, 0)`.
    pub(crate) fn seed_new_world(
        &mut self,
        secret_seed: u64,
        tick_hz: u32,
        players: &ServerPlayersContent,
        herd_table: &HerdTable,
        seeds: &[HerdSeed],
    ) {
        let origin = spawn_origin(players);
        for seed in seeds {
            let kind_herd = herd_table.of(seed.kind).expect("validated herd seed kind has herd");
            let rest_min = u32::try_from(duration_ticks(kind_herd.rest_min_s, tick_hz)).expect("bounded rest");
            let rest_max =
                u32::try_from(duration_ticks(kind_herd.rest_max_s, tick_hz)).expect("bounded rest").max(rest_min);
            for _ in 0..seed.placement.herd_count() {
                let id = self.take_next_id();
                let mut stream = HerdStream::for_herd(secret_seed, id, 0);
                let folded = u16::try_from(stream.range_u64(u64::from(seed.min_count), u64::from(seed.max_count)))
                    .expect("validated seed count fits u16");
                let place = match seed.placement {
                    HerdSeedPlacement::Area(area) => draw_in_area(&mut stream, origin, area),
                    HerdSeedPlacement::Place(place) => HerdPos::from_metres(place.x_m, place.z_m),
                };
                assert!(place.in_world(), "seeded herd place {place:?} is outside world bounds");
                let rest_ticks =
                    u32::try_from(stream.range_u64(u64::from(rest_min), u64::from(rest_max))).expect("bounded rest");
                self.insert(Herd {
                    place,
                    home: place,
                    goal: place,
                    id,
                    trips: 0,
                    rest_ticks,
                    wait_ticks: 0,
                    search: SearchProgress::ZERO,
                    quiet_ticks: 0,
                    folded,
                    kind: seed.kind,
                });
            }
        }
    }

    /// Copies the live table, `next_id`, and `last_served` into `out` without allocating.
    pub(crate) fn capture(&self, out: &mut SavedHerds) {
        out.rows.clear();
        out.rows.extend_from_slice(&self.rows);
        out.next_id = self.next_id;
        out.last_served = self.last_served;
    }

    /// Restores the table, `next_id`, and `last_served` from a validated save image without allocating.
    pub(crate) fn restore(&mut self, saved: &SavedHerds) {
        assert!(saved.rows.len() <= self.rows.capacity(), "saved herds exceed table capacity");
        self.rows.clear();
        self.rows.extend_from_slice(&saved.rows);
        self.next_id = saved.next_id;
        self.held = None;
        self.last_served = saved.last_served;
        self.look_phase = 0;
    }
}

#[cfg(test)]
mod tests {
    use mork_core::content::{HerdSeedPlace, MAX_HERD_PLACE_M, MobSpawn};
    use mork_core::net::MorkLinkStats;
    use mork_test_support::{Scratch, thread_allocations};

    use super::*;
    use crate::actors::ActorHandle;
    use crate::block::{Block, herding_test_options, herding_test_shared};
    use crate::mobs::WanderStream;
    use crate::stats::HerdStats;
    use crate::storage::{Cut, Room, Seeds, WorldFile};

    fn hunter_kind() -> u8 {
        herding_test_shared().actors().kind_number("mork.test:hunter").expect("hunter")
    }

    fn steerer_kind() -> u8 {
        herding_test_shared().actors().kind_number("mork.test:steerer").expect("steerer")
    }

    fn open_world(
        folder: &std::path::Path,
        options: &crate::ServerOptions,
        spawns: &[MobSpawn],
        herd_seeds: &[HerdSeed],
    ) -> (WorldFile, Block) {
        let shared_content = herding_test_shared();
        let room = Room::new(
            &options.content,
            options.spawn_kit.slots(),
            options.herd_table.any(),
            options.worldgen.is_faceted(),
        );
        let (file, store, plants) = WorldFile::open(folder, shared_content, room, || Seeds {
            terrain: options.content.world.terrain_seed,
            secret: options.secret_seed,
        })
        .expect("open");
        let block = Block::from_world(
            options,
            shared_content.payload(),
            spawns,
            herd_seeds,
            store,
            plants,
            (!file.created).then_some(&file.image),
        )
        .expect("from_world");
        (file, block)
    }

    #[test]
    fn seeding_is_deterministic_uses_only_secret_seed_and_respects_area_ring_counts_and_exact_place() {
        let options = herding_test_options(|content| {
            content.players.spawn_x = 14;
            content.players.spawn_z = -22;
            let herds = content.world.herds.as_mut().expect("herds");
            herds.max_herds = 34;
            herds.max_per_herd = 48;
            herds.max_members = 1251;
        });
        let limits = options.content.world.herds.expect("herds");
        let hunter = hunter_kind();
        let steerer = steerer_kind();
        let area = HerdSeedArea { count: 24, area_side_m: 1000, clear_radius_m: 200 };
        let no_ring = HerdSeedArea { count: 8, area_side_m: 120, clear_radius_m: 0 };
        let exact = HerdSeedPlace { x_m: -1234, z_m: 5678 };
        let edge = HerdSeedPlace { x_m: MAX_HERD_PLACE_M, z_m: -MAX_HERD_PLACE_M };
        let seeds = [
            HerdSeed { kind: hunter, min_count: 8, max_count: 48, placement: HerdSeedPlacement::Area(area) },
            HerdSeed { kind: steerer, min_count: 3, max_count: 9, placement: HerdSeedPlacement::Area(no_ring) },
            HerdSeed { kind: hunter, min_count: 12, max_count: 12, placement: HerdSeedPlacement::Place(exact) },
            HerdSeed { kind: steerer, min_count: 5, max_count: 15, placement: HerdSeedPlacement::Place(edge) },
        ];

        let seed_once = |secret: u64| {
            let mut table = Herds::new(limits, 0);
            table.seed_new_world(
                secret,
                options.content.tick_hz,
                &options.content.players,
                &options.herd_table,
                &seeds,
            );
            (table.iter().copied().collect::<Vec<_>>(), table.next_id())
        };

        let (first, first_next) = seed_once(0xdead_beef_cafe_1234);
        let (again, again_next) = seed_once(0xdead_beef_cafe_1234);
        let (other, _) = seed_once(0xdead_beef_cafe_1235);
        assert_eq!((&first, first_next), (&again, again_next), "same secret seed produces identical herds");
        assert_ne!(first, other, "different secret seed produces different herds");
        assert_eq!(first.len(), 34);
        assert_eq!(first_next.get(), 35);

        let origin = spawn_origin(&options.content.players);
        let half_um = u64::from(area.area_side_m) * (HERD_UNITS_PER_METRE as u64 / 2);
        let clear_um = u64::from(area.clear_radius_m) * HERD_UNITS_PER_METRE as u64;
        let kind_herd = options.herd_table.of(hunter).expect("hunter herds");
        let rest_min = u32::try_from(duration_ticks(kind_herd.rest_min_s, options.content.tick_hz)).expect("fits");
        let rest_max = u32::try_from(duration_ticks(kind_herd.rest_max_s, options.content.tick_hz)).expect("fits");

        for (i, herd) in first.iter().enumerate() {
            assert_eq!(herd.id.get(), u32::try_from(i + 1).expect("few"));
            assert_eq!(herd.home, herd.place);
            assert_eq!(herd.goal, herd.place);
            assert_eq!(herd.trips, 0);
            assert_eq!(herd.wait_ticks, 0);
            assert_eq!(herd.search, SearchProgress::ZERO);
            assert_eq!(herd.quiet_ticks, 0);
            assert!(
                (rest_min..=rest_max).contains(&herd.rest_ticks),
                "rest {} outside {rest_min}..={rest_max}",
                herd.rest_ticks
            );
            assert!(herd.place.in_world());
        }
        // First 24: area with clear ring.
        for herd in &first[..24] {
            assert_eq!(herd.kind, hunter);
            assert!((8..=48).contains(&herd.folded), "count {}", herd.folded);
            let dist = herd.place.chebyshev_um(origin);
            assert!(dist <= half_um, "place {:?} outside square half {half_um}", herd.place);
            assert!(dist > clear_um, "place {:?} inside clear ring {clear_um}", herd.place);
        }
        // Next 8: area with clear_radius_m == 0.
        let small_half = u64::from(no_ring.area_side_m) * (HERD_UNITS_PER_METRE as u64 / 2);
        for herd in &first[24..32] {
            assert_eq!(herd.kind, steerer);
            assert!((3..=9).contains(&herd.folded));
            assert!(herd.place.chebyshev_um(origin) <= small_half);
        }
        // Fixed places land on exact coordinates.
        assert_eq!(first[32].place, HerdPos::from_metres(exact.x_m, exact.z_m));
        assert_eq!(first[32].folded, 12);
        assert_eq!(first[33].place, HerdPos::from_metres(edge.x_m, edge.z_m));
        assert!((5..=15).contains(&first[33].folded));

        // HerdStream never repeats a WanderStream (different domain & Weyl increment, independent of terrain_seed).
        let secret = 0x1234_5678_9abc_def0;
        for id in 1..=8_u32 {
            for trip in 0..=2_u32 {
                let mut hs = HerdStream::for_herd(secret, HerdId::new(NonZeroU32::new(id).expect("non-zero")), trip);
                let h_draws = [hs.next_u64(), hs.next_u64()];
                for terrain in [0_u64, 1, secret] {
                    let mut ws = WanderStream::for_mob(
                        secret,
                        terrain,
                        ActorHandle { id: u16::try_from(id).expect("few"), generation: trip },
                    );
                    let w_draws = [ws.next_u64(), ws.next_u64()];
                    assert_ne!(h_draws, w_draws, "herd stream must not repeat wander stream");
                }
            }
        }
    }

    #[test]
    fn new_world_seeds_herds_while_reopened_world_keeps_saved_ones_and_empty_world_stays_empty() {
        let hunter = hunter_kind();
        let seeds_a = [
            HerdSeed {
                kind: hunter,
                min_count: 5,
                max_count: 15,
                placement: HerdSeedPlacement::Area(HerdSeedArea { count: 3, area_side_m: 400, clear_radius_m: 50 }),
            },
            HerdSeed {
                kind: hunter,
                min_count: 7,
                max_count: 7,
                placement: HerdSeedPlacement::Place(HerdSeedPlace { x_m: 42, z_m: -99 }),
            },
        ];
        let seeds_b = [HerdSeed {
            kind: steerer_kind(),
            min_count: 20,
            max_count: 20,
            placement: HerdSeedPlacement::Place(HerdSeedPlace { x_m: 500, z_m: 500 }),
        }];

        // Two new worlds with the same secret_seed and DIFFERENT terrain_seed get identical herds:
        // nothing sent to clients (including terrain_seed) determines herd placement.
        let dir_t1 = Scratch::new("herds-terrain-1");
        let dir_t2 = Scratch::new("herds-terrain-2");
        let set_limits = |content: &mut ServerConfig| {
            let herds = content.world.herds.as_mut().expect("herds");
            herds.max_herds = 8;
            herds.max_per_herd = 24;
            herds.max_members = 100;
        };
        let mut opt1 = herding_test_options(|content| {
            content.world.terrain_seed = 111;
            set_limits(content);
        });
        opt1.secret_seed = 9999;
        let mut opt2 = herding_test_options(|content| {
            content.world.terrain_seed = 222;
            set_limits(content);
        });
        opt2.secret_seed = 9999;
        let spawn = MobSpawn {
            kind: hunter,
            x: opt1.content.players.spawn_x,
            z: opt1.content.players.spawn_z,
            heading_deg: 0.0,
        };
        let (mut file1, mut block1) = open_world(dir_t1.path(), &opt1, &[spawn], &seeds_a);
        let (_, block2) = open_world(dir_t2.path(), &opt2, &[spawn], &seeds_a);

        // Content's own mob was spawned unherded; herds were seeded beside it.
        assert_eq!(block1.sim.mobs.count(), 1);
        assert_eq!(block1.sim.mobs.live_herded(), 0);
        let rows1: Vec<Herd> = block1.sim.herds.as_ref().expect("herds").iter().copied().collect();
        let rows2: Vec<Herd> = block2.sim.herds.as_ref().expect("herds").iter().copied().collect();
        assert_eq!(rows1, rows2, "changing terrain_seed leaves seeded herds unchanged");
        assert_eq!(rows1.len(), 4);
        let folded_total: u32 = rows1.iter().map(|h| u32::from(h.folded)).sum();
        let stats1 = block1.shared.stats.snapshot(MorkLinkStats::default(), Vec::new());
        assert_eq!(stats1.herds, HerdStats { herds: 4, folded: folded_total, live: 0, ..HerdStats::default() });
        assert!(
            stats1.to_string().contains(&format!("herds: 4 lines, {folded_total} folded, 0 live")),
            "stop report missing herd line:\n{stats1}"
        );

        // Save, then reopen with DIFFERENT seeds and secret_seed: saved herds come back untouched.
        block1.sim.capture(&mut file1, 0, Cut::default());
        file1.publish().expect("publish");
        drop((file1, block1));

        let mut reopen_opt = herding_test_options(|content| {
            content.world.terrain_seed = 333;
            set_limits(content);
        });
        reopen_opt.secret_seed = 12345;
        let (file_re, block_re) = open_world(dir_t1.path(), &reopen_opt, &[], &seeds_b);
        assert!(!file_re.created);
        let rows_re: Vec<Herd> = block_re.sim.herds.as_ref().expect("herds").iter().copied().collect();
        assert_eq!(rows_re, rows1, "reopened world keeps its saved herds regardless of new content seeds");
        assert_eq!(block_re.sim.herds.as_ref().expect("herds").next_id().get(), 5);
        drop((file_re, block_re));

        // A world saved with NO herds stays without herds even when reopened with seeds in content.
        let dir_empty = Scratch::new("herds-empty");
        let (mut file_empty, mut block_empty) = open_world(dir_empty.path(), &opt1, &[], &[]);
        assert_eq!(block_empty.sim.herds.as_ref().expect("herds").len(), 0);
        block_empty.sim.capture(&mut file_empty, 0, Cut::default());
        file_empty.publish().expect("publish empty");
        drop((file_empty, block_empty));

        let (file_still_empty, block_still_empty) = open_world(dir_empty.path(), &opt1, &[], &seeds_a);
        assert!(!file_still_empty.created);
        assert_eq!(block_still_empty.sim.herds.as_ref().expect("herds").len(), 0);
        let stats_empty = block_still_empty.shared.stats.snapshot(MorkLinkStats::default(), Vec::new());
        assert_eq!(stats_empty.herds, HerdStats::default());
    }

    #[test]
    fn full_table_and_exact_member_sum_limit_seed_save_and_reload() {
        let hunter = hunter_kind();
        let dir = Scratch::new("herds-full");
        let options = herding_test_options(|content| {
            let herds = content.world.herds.as_mut().expect("herds");
            herds.max_herds = 4;
            herds.max_per_herd = 16;
            herds.max_members = 64;
        });
        // 4 herds x 16 members = 64 members: full table AND exact per-herd & total limits.
        let seeds = [HerdSeed {
            kind: hunter,
            min_count: 16,
            max_count: 16,
            placement: HerdSeedPlacement::Area(HerdSeedArea { count: 4, area_side_m: 400, clear_radius_m: 40 }),
        }];
        let (mut file, mut block) = open_world(dir.path(), &options, &[], &seeds);
        let herds = block.sim.herds.as_ref().expect("herds");
        assert_eq!(herds.len(), 4);
        assert_eq!(herds.folded_total(), 64);

        // Capture and publish on a full table allocate zero heap scratch.
        let allocs_before = thread_allocations();
        block.sim.capture(&mut file, 0, Cut::default());
        file.publish().expect("publish full");
        assert_eq!(thread_allocations(), allocs_before, "capture and publish on full herd table allocate nothing");
        drop((file, block));

        // Reload and verify exact full table survives.
        let (mut file, mut block) = open_world(dir.path(), &options, &[], &[]);
        assert_eq!(block.sim.herds.as_ref().expect("herds").len(), 4);
        assert_eq!(block.sim.herds.as_ref().expect("herds").folded_total(), 64);

        // Now split herd 1 into 14 folded + 2 live (14 + 2 == 16 == max_per_herd, sum == 64 == max_members).
        let herd_one = HerdId::new(NonZeroU32::new(1).expect("non-zero"));
        block.sim.herds.as_mut().expect("herds").rows[0].folded = 14;
        let (sx, sz) = (options.content.players.spawn_x, options.content.players.spawn_z);
        for offset in [0, 4] {
            let spawned = block.sim.spawn_mob(&block.shared, hunter, sx + offset, sz, 0.0).expect("spawn");
            block.sim.mobs.get_mut(spawned.handle).expect("mob").herd = Some(herd_one);
        }
        block.sim.capture(&mut file, 0, Cut::default());
        file.publish().expect("publish split exact limit");
        drop((file, block));

        let (_file, block) = open_world(dir.path(), &options, &[], &[]);
        let herd_one_pos = block.sim.herds.as_ref().expect("herds").get(herd_one).expect("herd 1").place.to_position();
        let join_radius_m = options.content.world.herds.expect("herds").join_radius_m;
        let expected_far = u32::try_from(
            block
                .sim
                .actors
                .iter()
                .filter(|(h, actor)| {
                    block.sim.mobs.herd_of(h.id) == Some(herd_one)
                        && !within_join_radius(&actor.state.position, &herd_one_pos, join_radius_m)
                })
                .count(),
        )
        .expect("few");
        let stats = block.shared.stats.snapshot(MorkLinkStats::default(), Vec::new());
        assert_eq!(
            stats.herds,
            HerdStats { herds: 4, folded: 62, live: 2, far_from_herd: expected_far, ..HerdStats::default() }
        );
    }

    #[test]
    fn herd_line_lives_while_any_member_is_folded_or_live_and_dies_when_last_live_despawns() {
        let hunter = hunter_kind();
        let dir = Scratch::new("herds-liveness");
        let options = herding_test_options(|content| {
            let herds = content.world.herds.as_mut().expect("herds");
            herds.max_herds = 4;
            herds.max_per_herd = 4;
            herds.max_members = 8;
        });
        let (sx, sz) = (options.content.players.spawn_x, options.content.players.spawn_z);
        let seeds = [
            HerdSeed {
                kind: hunter,
                min_count: 1,
                max_count: 1,
                placement: HerdSeedPlacement::Place(HerdSeedPlace { x_m: 10, z_m: 20 }),
            },
            HerdSeed {
                kind: hunter,
                min_count: 1,
                max_count: 1,
                placement: HerdSeedPlacement::Place(HerdSeedPlace { x_m: 30, z_m: 40 }),
            },
        ];
        let (mut file, mut block) = open_world(dir.path(), &options, &[], &seeds);
        let id_a = HerdId::new(NonZeroU32::new(1).expect("non-zero"));
        let id_b = HerdId::new(NonZeroU32::new(2).expect("non-zero"));
        // Herd A: 0 folded + 2 live. Herd B: 1 folded + 1 live.
        block.sim.herds.as_mut().expect("herds").rows[0].folded = 0;
        let first_a = block.sim.spawn_mob(&block.shared, hunter, sx, sz, 0.0).expect("a1").handle;
        let second_a = block.sim.spawn_mob(&block.shared, hunter, sx + 4, sz, 0.0).expect("a2").handle;
        let only_b = block.sim.spawn_mob(&block.shared, hunter, sx + 8, sz, 0.0).expect("b1").handle;
        block.sim.mobs.get_mut(first_a).expect("mob").herd = Some(id_a);
        block.sim.mobs.get_mut(second_a).expect("mob").herd = Some(id_a);
        block.sim.mobs.get_mut(only_b).expect("mob").herd = Some(id_b);

        // Round-trip through save so Herd A with folded=0 and live=2 is accepted and restored.
        block.sim.capture(&mut file, 0, Cut::default());
        file.publish().expect("save");
        drop((file, block));

        let (_file, mut block) = open_world(dir.path(), &options, &[], &[]);
        let stats = block.shared.stats.snapshot(MorkLinkStats::default(), Vec::new());
        assert_eq!(stats.herds, HerdStats { herds: 2, folded: 1, live: 3, ..HerdStats::default() });
        assert!(stats.to_string().contains("herds: 2 lines, 1 folded, 3 live"));

        // Find live handles belonging to id_a and id_b.
        let handles_of = |sim: &crate::sim::Sim, id: HerdId| -> Vec<ActorHandle> {
            sim.actors.iter().filter(|(h, _)| sim.mobs.herd_of(h.id) == Some(id)).map(|(h, _)| h).collect()
        };
        let a_live = handles_of(&block.sim, id_a);
        let b_live = handles_of(&block.sim, id_b);
        assert_eq!((a_live.len(), b_live.len()), (2, 1));

        // Despawn first live of Herd A: Herd A still lives with 1 live member.
        block.sim.despawn_mob(a_live[0]).expect("despawn a1");
        block.sim.publish_herds(&block.shared);
        assert!(block.sim.herds.as_ref().expect("herds").get(id_a).is_some());
        assert_eq!(
            block.shared.stats.snapshot(MorkLinkStats::default(), Vec::new()).herds,
            HerdStats { herds: 2, folded: 1, live: 2, ..HerdStats::default() }
        );

        // Despawn last live of Herd A: Herd A (folded=0, live=0) is removed; next_id stays 3.
        block.sim.despawn_mob(a_live[1]).expect("despawn a2");
        block.sim.publish_herds(&block.shared);
        assert!(block.sim.herds.as_ref().expect("herds").get(id_a).is_none());
        assert_eq!(block.sim.herds.as_ref().expect("herds").next_id().get(), 3);
        assert_eq!(
            block.shared.stats.snapshot(MorkLinkStats::default(), Vec::new()).herds,
            HerdStats { herds: 1, folded: 1, live: 1, ..HerdStats::default() }
        );

        // Despawn live of Herd B: Herd B still lives because folded == 1.
        block.sim.despawn_mob(b_live[0]).expect("despawn b1");
        block.sim.publish_herds(&block.shared);
        assert!(block.sim.herds.as_ref().expect("herds").get(id_b).is_some());
        let final_stats = block.shared.stats.snapshot(MorkLinkStats::default(), Vec::new());
        assert_eq!(final_stats.herds, HerdStats { herds: 1, folded: 1, live: 0, ..HerdStats::default() });
        assert!(final_stats.to_string().contains("herds: 1 lines, 1 folded, 0 live"));
    }

    #[test]
    fn removing_middle_herd_and_inserting_keeps_id_order_across_save_and_restore() {
        let hunter = hunter_kind();
        let options = herding_test_options(|content| {
            let herds = content.world.herds.as_mut().expect("herds");
            herds.max_herds = 4;
            herds.max_per_herd = 8;
            herds.max_members = 32;
        });
        let seeds = [
            HerdSeed {
                kind: hunter,
                min_count: 2,
                max_count: 2,
                placement: HerdSeedPlacement::Place(HerdSeedPlace { x_m: 10, z_m: 0 }),
            },
            HerdSeed {
                kind: hunter,
                min_count: 3,
                max_count: 3,
                placement: HerdSeedPlacement::Place(HerdSeedPlace { x_m: 20, z_m: 0 }),
            },
            HerdSeed {
                kind: hunter,
                min_count: 4,
                max_count: 4,
                placement: HerdSeedPlacement::Place(HerdSeedPlace { x_m: 30, z_m: 0 }),
            },
        ];
        let add_fourth = |herds: &mut Herds| {
            let id = herds.take_next_id();
            let place = HerdPos::from_metres(40, 0);
            herds.insert(Herd {
                place,
                home: place,
                goal: place,
                id,
                trips: 0,
                rest_ticks: 50,
                wait_ticks: 0,
                search: SearchProgress::ZERO,
                quiet_ticks: 0,
                folded: 5,
                kind: hunter,
            });
        };

        // Path A: three lines -> remove middle (id 2) -> add new line (id 4), without saving.
        let dir_a = Scratch::new("herds-order-live");
        let (_file_a, mut block_a) = open_world(dir_a.path(), &options, &[], &seeds);
        let id_mid = HerdId::new(NonZeroU32::new(2).expect("non-zero"));
        let allocs = thread_allocations();
        {
            let herds_a = block_a.sim.herds.as_mut().expect("herds");
            assert!(herds_a.remove(id_mid));
            add_fourth(herds_a);
        }
        assert_eq!(thread_allocations(), allocs, "remove and insert allocate nothing");
        let live_order: Vec<Herd> = block_a.sim.herds.as_ref().expect("herds").iter().copied().collect();
        let live_ids: Vec<u32> = live_order.iter().map(|h| h.id.get()).collect();
        assert_eq!(live_ids, [1, 3, 4]);

        // Path B: three lines -> remove middle (id 2) -> save & restore -> add new line (id 4).
        let dir_b = Scratch::new("herds-order-saved");
        let (mut file_b, mut block_b) = open_world(dir_b.path(), &options, &[], &seeds);
        assert!(block_b.sim.herds.as_mut().expect("herds").remove(id_mid));
        block_b.sim.capture(&mut file_b, 0, Cut::default());
        file_b.publish().expect("publish");
        drop((file_b, block_b));

        let (_file_b2, mut block_b2) = open_world(dir_b.path(), &options, &[], &[]);
        add_fourth(block_b2.sim.herds.as_mut().expect("herds"));
        let restored_order: Vec<Herd> = block_b2.sim.herds.as_ref().expect("herds").iter().copied().collect();
        assert_eq!(restored_order, live_order, "table order must match with and without a restart");
    }
}
