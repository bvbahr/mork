//! Unfolding folded herd members into live mobs when a player comes within reach.
//!
//! Spots lie on a golden-angle spiral about the herd's place (`body_area_m2` per spot), bounded by
//! `near_radius_m` at first and `wide_radius_m` after `widen_after_s` of waiting. Each tick serves
//! active herds round-robin, one spot try per turn, bounded by `MAX_TRIES_PER_TICK` and
//! `MAX_READS_PER_TICK` so unfolding CPU stays predictable regardless of refusal rates. On faceted
//! ground the tick is bounded by `cost::TICK_CAP` instead of the reads: a try pays for each part and
//! each build before it is done, and one try that the cap ends once the ground told its height is held
//! for the next tick.
//!
//! Spot checks run cheapest first: player horizontal reach (using `Interest`'s exact distance
//! measure so no client is told of a fresh mob on the tick it comes out), body clearance, edited
//! chunk exclusion, then the reduced tier's shared ground check at the generator's ground height.

use mork_core::actors::position::MorkPosition;
use mork_core::content::{MAX_BODY_METRES, MAX_HERDS, MAX_PLAYERS, MorkHabitus, MorkHabitusTable, ServerHerdsContent};
use mork_core::movement::facets::CELL_VOXELS;
use mork_core::movement::{ActorState, MorkMovementMode, SKIN, heading_sin_cos};
use mork_core::world::ChunkPos;
use mork_core::world::coords::{CHUNK_EDGE_METRES, MAX_Y, MIN_Y, SHIFT, VOXEL_METRES};
use mork_core::world::map::square_of_voxel;
#[cfg(doc)]
use mork_core::world::store::ChunkStore;

use super::{BodyFootprint, HerdId, HerdStream, SearchProgress, cost};
use crate::actors::ActorTable;
use crate::block::Shared;
use crate::sim::Sim;
use crate::sim::reduced::{self, GroundCheck, Prepared, SpotBox};
use crate::stages::HerdPart;

/// A ground cell's edge, in voxels.
#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "a few voxels")]
const CELL: i32 = CELL_VOXELS as i32;

/// Maximum spot attempts across all herds in one tick.
pub const MAX_TRIES_PER_TICK: u32 = 64;

/// Maximum ground voxel reads across all unfolding attempts in one tick.
pub const MAX_READS_PER_TICK: u32 = 500;

/// Maximum ground voxel reads permitted for a single spot check before it is refused.
pub const MAX_READS_PER_SPOT: u32 = 128;

/// The most chunks, and the most builds of chunks and plant columns together, that one unfolding spot
/// of `step_box` can need at any offset in a chunk. Each axis is tried by itself, as the most of each
/// need not meet at one place.
#[cfg(test)]
pub(crate) fn most_faceted_spot_builds(step_box: &mork_core::world::slope::reach::StepBox) -> (u32, u32) {
    use std::collections::BTreeSet;

    /// Offsets tried along an axis: under half a millimetre apart.
    const STEPS: u16 = 20_000;
    #[allow(clippy::cast_precision_loss, reason = "chunk edge in metres is exact in f32")]
    let edge = CHUNK_EDGE_METRES as f32;
    // The chunks and plant columns along `axis` (x, y or z) at every offset, each pair once.
    let along = |axis: usize| -> BTreeSet<(u32, u32)> {
        (0..STEPS)
            .map(|step| {
                let mut position = MorkPosition::default();
                position.offset[axis] = f32::from(step) * edge / f32::from(STEPS);
                let (low, high) = step_box.chunks(&position);
                let (first, last) = step_box.plant_columns(&position);
                let chunks = [high.x - low.x, high.y - low.y, high.z - low.z][axis] + 1;
                let columns = [last.x - first.x, 0, last.z - first.z][axis] + 1;
                (chunks.unsigned_abs(), columns.unsigned_abs())
            })
            .collect()
    };
    let (x, y, z) = (along(0), along(1), along(2));
    let rows = y.iter().map(|&(chunks, _)| chunks).max().expect("an offset was tried");
    let spots = || x.iter().flat_map(|&(cx, px)| z.iter().map(move |&(cz, pz)| (cx * rows * cz, px * pz)));
    let chunks = spots().map(|(chunks, _)| chunks).max().expect("an offset was tried");
    let builds = spots().map(|(chunks, columns)| chunks + columns).max().expect("an offset was tried");
    (chunks, builds)
}

/// Golden angle `2π * (3 - sqrt(5)) / 2` scaled to a 32-bit turn (`round(2^32 * (3 - sqrt(5)) / 2)`).
/// Fixed-point turns feed `heading_sin_cos`, avoiding host trigonometry across platforms.
const GOLDEN_ANGLE_U32: u32 = 1_640_531_527;

/// Odd turn step (~13.75 deg) applied on each full spiral wrap so repeated passes probe shifted spots.
const TURN_STEP_U32: u32 = 164_053_153;

/// Number of `u64` words needed to track one active bit per herd up to `MAX_HERDS`.
const ACTIVE_WORDS: usize = (MAX_HERDS as usize).div_ceil(64);

#[allow(clippy::cast_precision_loss, reason = "chunk edge in metres is exact in f32")]
const _: () = assert!(
    MAX_BODY_METRES <= CHUNK_EDGE_METRES as f32,
    "overlapping bodies lie at most one chunk apart on each horizontal axis"
);

/// Per-tick herd pass counters returned to callers that inspect work done on a tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UnfoldTick {
    pub looked: u32,
    pub folded: u32,
    pub tries: u32,
    /// What the tick spent of its budget: voxel reads, or on faceted ground units of `cost`.
    pub reads: u32,
    pub placed: u32,
}

/// The one try the faceted pass carries from a tick to the next: the horde, the search it had, and
/// the body to let down where the ground was asked, which is not asked again.
#[derive(Clone, Copy, Debug)]
pub(super) struct HeldTry {
    pub(super) horde: HerdId,
    search: SearchProgress,
    pub(super) state: ActorState,
    /// Ticks it has been carried to.
    ticks: u8,
    /// Whether the horde's search was reset since the try began, which its end then leaves alone.
    pub(super) reset: bool,
}

/// Why a spot failed the checks that ask nothing of the ground.
#[derive(Clone, Copy)]
enum FirstRefusal {
    Player,
    Body,
    ChangedGround,
}

impl FirstRefusal {
    fn count(self, refused: &mut crate::stats::HerdRefusals) {
        match self {
            Self::Player => refused.player += 1,
            Self::Body => refused.body += 1,
            Self::ChangedGround => refused.changed_ground += 1,
        }
    }
}

/// A tick's round: who is still to be served, and what it has done.
struct Round {
    active_bits: [u64; ACTIVE_WORDS],
    remaining_active: usize,
    out: UnfoldTick,
    bodies_ready: bool,
}

impl Round {
    fn is_active(&self, idx: usize) -> bool {
        (self.active_bits[idx / 64] & (1_u64 << (idx % 64))) != 0
    }
}

/// What became of readying a try's ground and letting its body down.
pub(super) enum Landing {
    /// What was left did not pay for it: what was built stays cached.
    Short,
    /// A square under it is not there.
    Cold,
    /// Where the body was let down to, and whether it stands there.
    Let(GroundCheck, ActorState),
}

#[derive(Clone, Copy)]
enum TryOutcome {
    Placed {
        reads: u32,
        wide: bool,
    },
    Refused {
        reads: u32,
    },
    /// The tick's budget ended before the spot was judged; it is tried again.
    TickSpent {
        reads: u32,
    },
    /// The faceted pass holds the try for the next tick.
    Held {
        reads: u32,
    },
    /// A held try found no free mob slot: its horde is served, and the shortage ends the round.
    NoSlot {
        reads: u32,
    },
}

/// Number of spiral spots inside `radius_m` at `body_area_m2` per spot; always at least one so the
/// centre is still tested even when a single spot's area exceeds the circle.
pub(super) fn spiral_spots(radius_m: u32, body_area_m2: f32) -> u32 {
    let area = std::f64::consts::PI * f64::from(radius_m) * f64::from(radius_m);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "validated radius and area")]
    let count = (area / f64::from(body_area_m2) + 0.5).floor() as u32;
    count.max(1)
}

/// Horizontal offset `(dx_m, dz_m)` of spiral spot `search.spot` on pass `search.turn`.
pub(super) fn spiral_offset(search: SearchProgress, limits: &ServerHerdsContent) -> (f32, f32) {
    let raw_r = ((f64::from(search.spot) + 0.5) * f64::from(limits.body_area_m2) / std::f64::consts::PI).sqrt();
    // When `PI * near_radius_m^2 / body_area_m2 < 0.5`, spot 0 is the sole spot inside
    // `near_radius_m`; placing it at the centre keeps it within `near_radius_m` before and after
    // widening.
    let radius = if search.spot == 0 && raw_r > f64::from(limits.near_radius_m) {
        0.0_f32
    } else {
        #[allow(clippy::cast_possible_truncation, reason = "radius is bounded by wide_radius_m")]
        let r = raw_r as f32;
        r
    };
    let angle = search.spot.wrapping_mul(GOLDEN_ANGLE_U32).wrapping_add(search.turn.wrapping_mul(TURN_STEP_U32));
    let yaw = (angle >> 16) as u16;
    let (sin, cos) = heading_sin_cos(yaw);
    (radius * sin, radius * cos)
}

/// Whether `target` lies within `reach` metres sideways of `player`, using `Interest`'s exact
/// distance measure (`player.to(target)`).
fn player_within_horizontal(player: &MorkPosition, target: &MorkPosition, reach: f32) -> bool {
    let [dx, _, dz] = player.to(target);
    dx.abs() <= reach && dz.abs() <= reach
}

/// Snapshot of live player positions on this tick, held on the stack for up to `MAX_PLAYERS`
/// players (the validated content ceiling).
pub(super) struct PlayerPositions {
    positions: [MorkPosition; MAX_PLAYERS as usize],
    len: usize,
}

impl PlayerPositions {
    pub(super) fn gather(actors: &ActorTable, kind: u8) -> Self {
        let mut out = Self { positions: [MorkPosition::default(); MAX_PLAYERS as usize], len: 0 };
        for (_, actor) in actors.iter() {
            if actor.kind != kind {
                continue;
            }
            assert!(out.len < out.positions.len(), "live players exceed MAX_PLAYERS");
            out.positions[out.len] = actor.state.position;
            out.len += 1;
        }
        out
    }

    pub(super) fn any_within(&self, target: &MorkPosition, reach: f32) -> bool {
        self.positions[..self.len].iter().any(|player| player_within_horizontal(player, target, reach))
    }
}

/// Tick-invariant parameters computed once at the start of `Sim::step_herds`.
#[derive(Clone, Copy)]
struct UnfoldParams {
    interest_h: f32,
    unfold_reach: f32,
    widen_after_ticks: u64,
    fold_after_ticks: u64,
    near_spots: u32,
    wide_spots: u32,
}

impl UnfoldParams {
    fn new(shared: &Shared, limits: &ServerHerdsContent) -> Self {
        let horizontal_m = shared.options.content.world.interest.horizontal_m;
        let tick_hz = shared.options.content.tick_hz;
        #[allow(clippy::cast_precision_loss, reason = "interest and unfold margin are whole metres in the hundreds")]
        let interest_h = horizontal_m as f32;
        #[allow(clippy::cast_precision_loss, reason = "interest + unfold_margin_m fits exact f32")]
        let unfold_reach = (horizontal_m + limits.unfold_margin_m) as f32;
        Self {
            interest_h,
            unfold_reach,
            widen_after_ticks: u64::from(limits.widen_after_s) * u64::from(tick_hz),
            fold_after_ticks: u64::from(limits.fold_after_s) * u64::from(tick_hz),
            near_spots: spiral_spots(limits.near_radius_m, limits.body_area_m2),
            wide_spots: spiral_spots(limits.wide_radius_m, limits.body_area_m2),
        }
    }
}

pub(super) fn gather_bodies(actors: &ActorTable, habitus_table: &MorkHabitusTable, out: &mut Vec<BodyFootprint>) {
    out.clear();
    for (_, actor) in actors.iter() {
        let radius = habitus_table.of(actor.kind).expect("live actor kind has habitus").radius;
        let pos = actor.state.position;
        out.push(BodyFootprint {
            chunk_x: pos.chunk[0],
            chunk_z: pos.chunk[2],
            off_x: pos.offset[0],
            off_z: pos.offset[2],
            radius,
        });
    }
}

pub(super) fn overlaps_any_body(bodies: &[BodyFootprint], spot: &MorkPosition, radius: f32) -> bool {
    #[allow(clippy::cast_precision_loss, reason = "chunk edge in metres is exact in f32")]
    const EDGE_M: f32 = CHUNK_EDGE_METRES as f32;
    let (sx, sz) = (spot.chunk[0], spot.chunk[2]);
    let (ox, oz) = (spot.offset[0], spot.offset[2]);
    for body in bodies {
        let dcx = body.chunk_x.wrapping_sub(sx);
        if dcx.unsigned_abs() > 1 {
            continue;
        }
        let dcz = body.chunk_z.wrapping_sub(sz);
        if dcz.unsigned_abs() > 1 {
            continue;
        }
        #[allow(clippy::cast_precision_loss, reason = "dcx is in -1..=1")]
        let dx = dcx as f32 * EDGE_M + body.off_x - ox;
        let reach = body.radius + radius;
        if dx.abs() > reach {
            continue;
        }
        #[allow(clippy::cast_precision_loss, reason = "dcz is in -1..=1")]
        let dz = dcz as f32 * EDGE_M + body.off_z - oz;
        if dz.abs() <= reach {
            return true;
        }
    }
    false
}

fn find_next_active(bits: &[u64; ACTIVE_WORDS], len: usize, start: usize) -> Option<usize> {
    if len == 0 {
        return None;
    }
    for offset in 0..len {
        let idx = (start + offset) % len;
        if (bits[idx / 64] & (1_u64 << (idx % 64))) != 0 {
            return Some(idx);
        }
    }
    None
}

/// The lowest and the highest column of voxels, x and z, under a body of `habitus` at `spot`.
fn columns_under(spot: &MorkPosition, habitus: &MorkHabitus) -> ([i32; 2], [i32; 2]) {
    let column = |axis: usize, offset: f32| {
        #[allow(clippy::cast_possible_truncation, reason = "body offset within chunk is a few voxels")]
        let local = (offset / VOXEL_METRES).floor() as i32;
        (spot.chunk[axis] << SHIFT) + local
    };
    (
        [0, 2].map(|axis| column(axis, spot.offset[axis] - habitus.radius + SKIN)),
        [0, 2].map(|axis| column(axis, spot.offset[axis] + habitus.radius - SKIN)),
    )
}

/// How many ground cells, seen from above, a body of `habitus` at `spot` lies on.
pub(super) fn ground_cells(spot: &MorkPosition, habitus: &MorkHabitus) -> u32 {
    let (low, high) = columns_under(spot, habitus);
    let along = |axis: usize| high[axis].div_euclid(CELL) - low[axis].div_euclid(CELL) + 1;
    (along(0) * along(1)).unsigned_abs()
}

pub(super) fn position_at_ground(spot_xz: &MorkPosition, y_vox: i32) -> MorkPosition {
    #[allow(clippy::cast_precision_loss, reason = "local voxel layer in 0..16 is exact in f32")]
    let local_y = y_vox.rem_euclid(1 << SHIFT) as f32;
    MorkPosition {
        chunk: [spot_xz.chunk[0], y_vox >> SHIFT, spot_xz.chunk[2]],
        offset: [spot_xz.offset[0], local_y * VOXEL_METRES + SKIN, spot_xz.offset[2]],
    }
}

impl Sim {
    /// Whether both the mob room and the actor table have a slot immediately free of any despawn
    /// hold, queried without bumping `spawns_held`.
    fn has_free_mob_slot(&self) -> bool {
        self.mobs.has_room() && self.actors.vacancy().is_ok()
    }

    /// Marks active herds (folded > 0 with a player within `unfold_reach`) and updates quiet
    /// timers on inactive herds; returns the active bitset and count.
    fn classify_herds(&mut self, players: &PlayerPositions, params: UnfoldParams) -> ([u64; ACTIVE_WORDS], usize) {
        let mut active_bits = [0_u64; ACTIVE_WORDS];
        let mut active_count = 0usize;
        let herds = self.herds.as_mut().expect("herds present");
        for (idx, herd) in herds.rows.iter_mut().enumerate() {
            if herd.folded == 0 {
                herd.wait_ticks = 0;
                herd.search = SearchProgress::ZERO;
                herd.quiet_ticks = 0;
                continue;
            }
            let place = herd.place.to_position();
            if players.any_within(&place, params.unfold_reach) {
                herd.quiet_ticks = 0;
                active_bits[idx / 64] |= 1_u64 << (idx % 64);
                active_count += 1;
                herds.longest_wait_ticks = herds.longest_wait_ticks.max(u64::from(herd.wait_ticks));
            } else if herd.wait_ticks > 0 || herd.search != SearchProgress::ZERO {
                herd.quiet_ticks = herd.quiet_ticks.saturating_add(1);
                if u64::from(herd.quiet_ticks) >= params.fold_after_ticks {
                    herd.wait_ticks = 0;
                    herd.search = SearchProgress::ZERO;
                    herd.quiet_ticks = 0;
                }
            } else {
                herd.quiet_ticks = 0;
            }
        }
        (active_bits, active_count)
    }

    /// Runs the tick's herd pass: travel steps for every herd first, then once-a-second folding
    /// looks and folds, then wait/quiet updates and round-robin unfolding within the tick's try
    /// and read limits, then publishes updated herd stats.
    pub(crate) fn step_herds(&mut self, shared: &Shared) -> UnfoldTick {
        let Some(limits) = self.herds.as_ref().map(|herds| herds.limits) else {
            return UnfoldTick::default();
        };
        self.laps.start_herd_parts();
        self.step_travel(shared);
        self.laps.end_herd_part(HerdPart::Travel);
        let players = PlayerPositions::gather(&self.actors, shared.options.habitus_table.player_kind());
        self.laps.end_herd_part(HerdPart::Players);
        let fold_out = self.step_fold(shared, &players, limits);
        self.laps.end_herd_part(HerdPart::Folds);
        let params = UnfoldParams::new(shared, &limits);
        let (active_bits, remaining_active) = self.classify_herds(&players, params);
        self.laps.end_herd_part(HerdPart::Active);

        let tick_out = UnfoldTick { looked: fold_out.looked, folded: fold_out.folded, ..UnfoldTick::default() };
        let mut round = Round { active_bits, remaining_active, out: tick_out, bodies_ready: false };
        // The budget, and the least a try needs of it to begin.
        let (budget, first_part) = if self.store.worldgen().is_faceted() {
            (self.herds.as_ref().expect("herds present").facet_cap, cost::TRY)
        } else {
            (MAX_READS_PER_TICK, 1)
        };

        let mut open = self.resume_held(shared, &players, params, budget, &mut round);
        if open && round.remaining_active > 0 {
            let row_count = self.herds.as_ref().expect("herds present").rows.len();
            let mut cursor = self.herds.as_ref().expect("herds present").start_index();

            while open
                && round.remaining_active > 0
                && round.out.tries < MAX_TRIES_PER_TICK
                && budget.saturating_sub(round.out.reads) >= first_part
            {
                if !self.has_free_mob_slot() {
                    self.herds.as_mut().expect("herds present").refused.no_slot += 1;
                    break;
                }
                let idx = find_next_active(&round.active_bits, row_count, cursor).expect("remaining_active > 0");
                cursor = (idx + 1) % row_count;
                let remaining = budget - round.out.reads;
                let outcome = self.try_unfold_one(shared, idx, &players, params, remaining, &mut round.bodies_ready);
                open = self.settle(idx, outcome, &mut round);
            }
        }

        self.advance_wait_timers(&round.active_bits);
        self.publish_herds(shared);
        self.laps.end_herd_part(HerdPart::Close);
        round.out
    }

    /// Takes a try's outcome into the round; whether the round goes on.
    fn settle(&mut self, idx: usize, outcome: TryOutcome, round: &mut Round) -> bool {
        let herds = self.herds.as_mut().expect("herds present");
        match outcome {
            TryOutcome::Placed { reads, wide } => {
                round.out.tries += 1;
                round.out.reads += reads;
                round.out.placed += 1;
                herds.last_served = Some(herds.rows[idx].id);
                herds.unfolded += 1;
                if wide {
                    herds.unfolded_wide += 1;
                }
                if herds.rows[idx].folded == 0 {
                    round.active_bits[idx / 64] &= !(1_u64 << (idx % 64));
                    round.remaining_active -= 1;
                    herds.reset_unfold(idx);
                }
                true
            }
            TryOutcome::Refused { reads } => {
                round.out.tries += 1;
                round.out.reads += reads;
                herds.last_served = Some(herds.rows[idx].id);
                true
            }
            TryOutcome::TickSpent { reads } | TryOutcome::Held { reads } => {
                round.out.reads += reads;
                false
            }
            TryOutcome::NoSlot { reads } => {
                round.out.tries += 1;
                round.out.reads += reads;
                herds.last_served = Some(herds.rows[idx].id);
                false
            }
        }
    }

    /// Ends the try held from the last tick, or holds it once more; the tick's round begins with it.
    /// It is dropped where its horde is gone, has nobody folded or is no longer to come out. Whether
    /// the round goes on.
    fn resume_held(
        &mut self,
        shared: &Shared,
        players: &PlayerPositions,
        params: UnfoldParams,
        budget: u32,
        round: &mut Round,
    ) -> bool {
        let herds = self.herds.as_mut().expect("herds present");
        let open = match herds.held.take() {
            None => true,
            Some(mut held) => {
                if let Some(idx) = herds.row_index(held.horde).filter(|&idx| round.is_active(idx)) {
                    held.ticks += 1;
                    let outcome = self.try_held(shared, idx, held, players, params, budget, &mut round.bodies_ready);
                    self.settle(idx, outcome, round)
                } else {
                    herds.last_served = Some(held.horde);
                    true
                }
            }
        };
        // With no try held, whatever ended it, nothing is kept for one.
        if self.herds.as_ref().expect("herds present").held.is_none() {
            self.keep_spot(None);
        }
        open
    }

    fn keep_spot(&mut self, spot: Option<SpotBox>) {
        if let Some(faceted) = self.reduced.faceted_mut() {
            faceted.keep(spot);
        }
    }

    /// Asks the first checks of a held try again, at its place, and goes on with it.
    #[allow(clippy::too_many_arguments, reason = "the round's parts, borrowed apart")]
    fn try_held(
        &mut self,
        shared: &Shared,
        idx: usize,
        held: HeldTry,
        players: &PlayerPositions,
        params: UnfoldParams,
        budget: u32,
        bodies_ready: &mut bool,
    ) -> TryOutcome {
        if budget < cost::TRY {
            return self.hold(held, 0);
        }
        if !self.has_free_mob_slot() {
            self.pass_spot(idx, held.search, held.reset);
            self.herds.as_mut().expect("herds present").refused.no_slot += 1;
            return TryOutcome::NoSlot { reads: cost::TRY };
        }
        let kind = self.herds.as_ref().expect("herds present").rows[idx].kind;
        let spot = held.state.position;
        self.laps.note_herd_paid(HerdPart::Checks, cost::TRY);
        let refusal = self.first_checks(shared, kind, &spot, players, params, bodies_ready);
        self.laps.end_herd_part(HerdPart::Checks);
        if let Some(refusal) = refusal {
            return self.refuse_spot(idx, held.search, held.reset, cost::TRY, |r| refusal.count(r));
        }
        self.finish_faceted(shared, idx, held, params, budget, budget - cost::TRY)
    }

    /// Holds `held` for the next tick, or gives it up after `cost::HELD_TICKS`.
    fn hold(&mut self, held: HeldTry, reads: u32) -> TryOutcome {
        let herds = self.herds.as_mut().expect("herds present");
        if held.ticks >= cost::HELD_TICKS {
            let idx = herds.row_index(held.horde).expect("the held try's horde was found this tick");
            return self.refuse_spot(idx, held.search, held.reset, reads, |r| r.held += 1);
        }
        let kind = herds.get(held.horde).expect("the held try's horde was found this tick").kind;
        herds.held = Some(held);
        let step_box = self.step_boxes[usize::from(kind)].expect("herd kind has step box");
        self.keep_spot(Some(SpotBox {
            chunks: step_box.chunks(&held.state.position),
            columns: step_box.plant_columns(&held.state.position),
        }));
        TryOutcome::Held { reads }
    }

    /// Readies a faceted try's chunks and columns, lets its body down and registers it, spending of
    /// `remaining`, of which `left` is not yet spent.
    fn finish_faceted(
        &mut self,
        shared: &Shared,
        idx: usize,
        held: HeldTry,
        params: UnfoldParams,
        remaining: u32,
        mut left: u32,
    ) -> TryOutcome {
        let kind = self.herds.as_ref().expect("herds present").rows[idx].kind;
        let (verdict, state) = match self.let_down_faceted(shared, kind, &held.state, &mut left) {
            Landing::Short => return self.hold(held, remaining - left),
            Landing::Cold => {
                let reads = remaining - left;
                return self.refuse_spot(idx, held.search, held.reset, reads, |r| r.no_ground += 1);
            }
            Landing::Let(verdict, state) => (verdict, state),
        };
        let reads = remaining - left;
        match verdict {
            GroundCheck::Clear => self.stand_up(shared, idx, held.search, held.reset, state, params, reads),
            GroundCheck::InBlock => self.refuse_spot(idx, held.search, held.reset, reads, |r| r.in_block += 1),
            GroundCheck::NoGround => self.refuse_spot(idx, held.search, held.reset, reads, |r| r.no_ground += 1),
            GroundCheck::TooManyReads => unreachable!("a faceted check counts no voxel reads"),
        }
    }

    /// The chunks and plant columns the step of a body of `kind` at `state` may read.
    fn try_spot(&self, kind: u8, state: &ActorState) -> SpotBox {
        let step_box = self.step_boxes[usize::from(kind)].expect("herd kind has step box");
        SpotBox { chunks: step_box.chunks(&state.position), columns: step_box.plant_columns(&state.position) }
    }

    /// Readies what `state`'s step can read and lets the body down onto the faceted ground, paying for both
    /// out of `left`.
    pub(super) fn let_down_faceted(
        &mut self,
        shared: &Shared,
        kind: u8,
        state: &ActorState,
        left: &mut u32,
    ) -> Landing {
        let unspent = *left;
        let Some(rest) = left.checked_sub(cost::READY) else { return Landing::Short };
        *left = rest;
        let spot = self.try_spot(kind, state);
        let reach = self.facet_reaches[usize::from(kind)].expect("herd kind has facet reach");
        let below = self.step_boxes[usize::from(kind)].expect("herd kind has step box").below_m;
        let plants = self.plants.as_deref();
        let faceted = self.reduced.faceted_mut().expect("faceted world carries ReducedFaceted");
        let prepared = faceted.prepare_within(
            left,
            spot,
            &self.residency,
            &self.store,
            &shared.options.blocks,
            plants,
            &self.plant_removals,
            false,
        );
        self.laps.note_herd_paid(HerdPart::Ready, unspent - *left);
        self.laps.end_herd_part(HerdPart::Ready);
        let view = match prepared {
            None => return Landing::Short,
            Some(Prepared::Cold) => return Landing::Cold,
            Some(Prepared::Ready { view, .. }) => view,
        };
        let habitus = shared.options.habitus_table.of(kind).expect("herd kind has habitus");
        let price = cost::let_down(ground_cells(&state.position, habitus));
        let Some(rest) = left.checked_sub(price) else { return Landing::Short };
        *left = rest;
        self.laps.note_herd_paid(HerdPart::LetDown, price);
        let (verdict, landed) = reduced::stand_faceted(&mut self.facet_cells, &reach, state, below, &view);
        self.laps.note_herd_sweeps(self.facet_cells.sweeps());
        self.laps.end_herd_part(HerdPart::LetDown);
        Landing::Let(verdict, landed)
    }

    /// Readies what `state`'s step can read and nothing more, for a bench that times the two apart; whether
    /// its squares are there.
    #[cfg(feature = "test-hooks")]
    pub(super) fn ready_faceted(&mut self, shared: &Shared, kind: u8, state: &ActorState) -> bool {
        let spot = self.try_spot(kind, state);
        let faceted = self.reduced.faceted_mut().expect("faceted world carries ReducedFaceted");
        let prepared = faceted.prepare_within(
            &mut { u32::MAX },
            spot,
            &self.residency,
            &self.store,
            &shared.options.blocks,
            self.plants.as_deref(),
            &self.plant_removals,
            false,
        );
        matches!(prepared, Some(Prepared::Ready { .. }))
    }

    fn advance_wait_timers(&mut self, active_bits: &[u64; ACTIVE_WORDS]) {
        let mut waiting = 0_u32;
        let mut waiting_lines = 0_u32;
        let herds = self.herds.as_mut().expect("herds present");
        for (idx, herd) in herds.rows.iter_mut().enumerate() {
            if (active_bits[idx / 64] & (1_u64 << (idx % 64))) != 0 && herd.folded > 0 {
                herd.wait_ticks = herd.wait_ticks.saturating_add(1);
                herds.longest_wait_ticks = herds.longest_wait_ticks.max(u64::from(herd.wait_ticks));
                waiting += u32::from(herd.folded);
                waiting_lines += 1;
            }
        }
        herds.waiting = waiting;
        herds.waiting_lines = waiting_lines;
    }

    /// Moves herd `idx`'s search past `search`'s spot, unless it was reset since the try began.
    fn pass_spot(&mut self, idx: usize, search: SearchProgress, reset: bool) {
        if !reset {
            let herds = self.herds.as_mut().expect("herds present");
            herds.rows[idx].search = SearchProgress { spot: search.spot + 1, ..search };
        }
    }

    fn refuse_spot(
        &mut self,
        idx: usize,
        search: SearchProgress,
        reset: bool,
        reads: u32,
        count: impl FnOnce(&mut crate::stats::HerdRefusals),
    ) -> TryOutcome {
        self.pass_spot(idx, search, reset);
        count(&mut self.herds.as_mut().expect("herds present").refused);
        TryOutcome::Refused { reads }
    }

    /// The checks of a spot that ask nothing of the ground, cheapest first.
    fn first_checks(
        &mut self,
        shared: &Shared,
        kind: u8,
        spot: &MorkPosition,
        players: &PlayerPositions,
        params: UnfoldParams,
        bodies_ready: &mut bool,
    ) -> Option<FirstRefusal> {
        // 1. Strictly farther sideways than `world.interest.horizontal_m` from every player.
        if players.any_within(spot, params.interest_h) {
            return Some(FirstRefusal::Player);
        }

        // 2. Clear of every other body horizontally.
        let radius = shared.options.habitus_table.of(kind).expect("herd kind has habitus").radius;
        if !*bodies_ready {
            let bodies = &mut self.herds.as_mut().expect("herds present").bodies;
            gather_bodies(&self.actors, &shared.options.habitus_table, bodies);
            *bodies_ready = true;
            self.laps.end_herd_part(HerdPart::Bodies);
        }
        let herds = self.herds.as_ref().expect("herds present");
        if overlaps_any_body(&herds.bodies, spot, radius) {
            return Some(FirstRefusal::Body);
        }

        // 3. More than `edited_margin_m` from every chunk that has an edit (0 disables).
        self.store.has_edited_chunk_within(spot, herds.limits.edited_margin_m).then_some(FirstRefusal::ChangedGround)
    }

    /// Registers the body that stands at the end of a try, and takes it off its herd's folded.
    #[allow(clippy::too_many_arguments, reason = "one try's outcome")]
    fn stand_up(
        &mut self,
        shared: &Shared,
        idx: usize,
        search: SearchProgress,
        reset: bool,
        state: ActorState,
        params: UnfoldParams,
        reads: u32,
    ) -> TryOutcome {
        let (kind, herd_id) = {
            let row = &self.herds.as_ref().expect("herds present").rows[idx];
            (row.kind, row.id)
        };
        let position = state.position;
        // Atomic register and decrement: a failure leaves the folded count as it was.
        let Ok(mob) = self.register_mob(shared, kind, Some(herd_id), |_, _, _, _| Ok(state)) else {
            return self.refuse_spot(idx, search, reset, reads, |r| r.no_slot += 1);
        };
        self.laps.note_herd_placement(mob, position);
        let radius = shared.options.habitus_table.of(kind).expect("herd kind has habitus").radius;
        self.pass_spot(idx, search, reset);
        let herds = self.herds.as_mut().expect("herds present");
        herds.rows[idx].folded -= 1;
        // The try's first checks gathered the bodies this tick.
        assert!(herds.bodies.len() < herds.bodies.capacity(), "live actors exceed body buffer capacity");
        herds.bodies.push(BodyFootprint {
            chunk_x: position.chunk[0],
            chunk_z: position.chunk[2],
            off_x: position.offset[0],
            off_z: position.offset[2],
            radius,
        });
        TryOutcome::Placed { reads, wide: search.spot >= params.near_spots }
    }

    /// Tries the next spiral spot of herd `idx`, advancing its search cursor unless the tick's
    /// budget ran out before the spot was judged.
    fn try_unfold_one(
        &mut self,
        shared: &Shared,
        idx: usize,
        players: &PlayerPositions,
        params: UnfoldParams,
        remaining_reads: u32,
        bodies_ready: &mut bool,
    ) -> TryOutcome {
        let (limits, spot_search, kind, herd_id, herd_place, herd_trips) = {
            let herds = self.herds.as_mut().expect("herds present");
            let limits = herds.limits;
            let herd = &mut herds.rows[idx];
            let widened = u64::from(herd.wait_ticks) >= params.widen_after_ticks;
            let max_spots = if widened { params.wide_spots } else { params.near_spots };
            if herd.search.spot >= max_spots {
                herd.search.spot = 0;
                herd.search.turn = herd.search.turn.wrapping_add(1);
            }
            (limits, herd.search, herd.kind, herd.id, herd.place, herd.trips)
        };
        let faceted = self.store.worldgen().is_faceted();
        // What the faceted pass has paid for this try; the old ground pays by its reads alone.
        let mut paid = if faceted { cost::TRY } else { 0 };
        self.laps.note_herd_paid(HerdPart::Checks, paid);
        let (dx, dz) = spiral_offset(spot_search, &limits);
        let Some(spot_xz) = herd_place.to_position().moved([dx, 0.0, dz]) else {
            return self.refuse_spot(idx, spot_search, false, paid, |r| r.no_ground += 1);
        };
        let refusal = self.first_checks(shared, kind, &spot_xz, players, params, bodies_ready);
        self.laps.end_herd_part(HerdPart::Checks);
        if let Some(refusal) = refusal {
            return self.refuse_spot(idx, spot_search, false, paid, |r| refusal.count(r));
        }

        // 4. Real ground: highest generator ground across covered columns, checked through reduced.
        let habitus = shared.options.habitus_table.of(kind).expect("herd kind has habitus");
        if faceted {
            let cells = ground_cells(&spot_xz, habitus);
            let price = cost::ground(cells);
            if remaining_reads - paid < price {
                return TryOutcome::TickSpent { reads: paid };
            }
            paid += price;
            self.laps.note_herd_cells(cells);
            self.laps.note_herd_paid(HerdPart::Ground, price);
        }
        let ground = self.unfold_ground_y(&spot_xz, habitus, shared);
        self.laps.end_herd_part(HerdPart::Ground);
        let Some(y_vox) = ground else {
            return self.refuse_spot(idx, spot_search, false, paid, |r| r.no_ground += 1);
        };
        let yaw = HerdStream::unfold_yaw(shared.options.secret_seed, herd_id, herd_trips, spot_search);
        let position = position_at_ground(&spot_xz, y_vox);
        let state = ActorState {
            changing: 0,
            position,
            velocity: [0.0; 3],
            grounded: true,
            yaw,
            pitch: 0,
            mode: MorkMovementMode::Walk,
            grab_pending: false,
            ladder: None,
        };
        if faceted {
            let held = HeldTry { horde: herd_id, search: spot_search, state, ticks: 0, reset: false };
            return self.finish_faceted(shared, idx, held, params, remaining_reads, remaining_reads - paid);
        }
        let allowed = MAX_READS_PER_SPOT.min(remaining_reads);
        let ground = self.reduced.ground(&self.residency, &self.store, &shared.options.blocks, Some(allowed));
        let verdict = reduced::check_standing(habitus, self.step_seconds, &state, &ground);
        let (reads, _) = ground.end();
        match verdict {
            GroundCheck::TooManyReads => {
                if allowed < MAX_READS_PER_SPOT {
                    return TryOutcome::TickSpent { reads };
                }
                self.refuse_spot(idx, spot_search, false, reads, |r| r.reads += 1)
            }
            GroundCheck::InBlock => self.refuse_spot(idx, spot_search, false, reads, |r| r.in_block += 1),
            GroundCheck::NoGround => self.refuse_spot(idx, spot_search, false, reads, |r| r.no_ground += 1),
            GroundCheck::Clear => self.stand_up(shared, idx, spot_search, false, state, params, reads),
        }
    }

    /// Standing voxel y (`h_max + 1`, or `h_max + 2` on faceted ground so [`reduced::stand_faceted`]
    /// starts clear of natural slivers and drops onto the smooth surface) over the highest generator
    /// ground across all voxel columns covered by `habitus` at `spot_xz`, which on faceted ground is
    /// the land under any roof ([`ChunkStore::land_top_over`]); `None` if any covered column is cold,
    /// has no such land or leaves the world.
    pub(super) fn unfold_ground_y(
        &mut self,
        spot_xz: &MorkPosition,
        habitus: &MorkHabitus,
        shared: &Shared,
    ) -> Option<i32> {
        let ([x0, z0], [x1, z1]) = columns_under(spot_xz, habitus);
        if !ChunkPos::new(x0 >> SHIFT, 0, z0 >> SHIFT).in_world()
            || !ChunkPos::new(x1 >> SHIFT, 0, z1 >> SHIFT).in_world()
        {
            return None;
        }
        if self.store.worldgen().is_faceted() {
            // A body covers two squares along an axis at most. A spot whose square is not there is refused,
            // and is no fault.
            let there = |(x, z)| self.store.square_there(square_of_voxel(x, z));
            if ![(x0, z0), (x1, z0), (x0, z1), (x1, z1)].into_iter().all(there) {
                return None;
            }
            let h_max = self.store.land_top_over([x0, z0], [x1, z1], |b| shared.options.blocks.solid(b))?;
            let y_vox = h_max.checked_add(2)?;
            return (MIN_Y..MAX_Y).contains(&y_vox).then_some(y_vox);
        }
        let reader = self.reduced.reader_mut();
        let mut h_max = i32::MIN;
        for vz in z0..=z1 {
            for vx in x0..=x1 {
                h_max = h_max.max(reader.ground_height(vx, vz));
            }
        }
        let y_vox = h_max.checked_add(1)?;
        (MIN_Y..MAX_Y).contains(&y_vox).then_some(y_vox)
    }
}
