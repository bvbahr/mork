//! Unfolding folded herd members into live mobs when a player comes within reach.
//!
//! Spots lie on a golden-angle spiral about the herd's place (`body_area_m2` per spot), bounded by
//! `near_radius_m` at first and `wide_radius_m` after `widen_after_s` of waiting. Each tick serves
//! active herds round-robin, one spot try per turn, bounded by `MAX_TRIES_PER_TICK` and
//! `MAX_READS_PER_TICK` so unfolding CPU stays predictable regardless of refusal rates.
//!
//! Spot checks run cheapest first: player horizontal reach (using `Interest`'s exact distance
//! measure so no client is told of a fresh mob on the tick it comes out), body clearance, edited
//! chunk exclusion, then the reduced tier's shared ground check at the generator's ground height.

use mork_core::actors::position::MorkPosition;
use mork_core::content::{MAX_BODY_METRES, MAX_HERDS, MAX_PLAYERS, MorkHabitus, MorkHabitusTable, ServerHerdsContent};
use mork_core::movement::{ActorState, MorkMovementMode, SKIN, heading_sin_cos};
use mork_core::world::ChunkPos;
use mork_core::world::coords::{CHUNK_EDGE_METRES, MAX_Y, MIN_Y, SHIFT, VOXEL_METRES};

use super::{BodyFootprint, HerdStream, SearchProgress};
use crate::actors::ActorTable;
use crate::block::Shared;
use crate::sim::Sim;
use crate::sim::reduced::{self, GroundCheck, Prepared};

/// Maximum spot attempts across all herds in one tick.
pub const MAX_TRIES_PER_TICK: u32 = 64;

/// Maximum ground voxel reads across all unfolding attempts in one tick.
pub const MAX_READS_PER_TICK: u32 = 500;

/// Maximum ground voxel reads permitted for a single spot check before it is refused.
pub const MAX_READS_PER_SPOT: u32 = 128;

/// Read charge for each cold chunk built during a faceted unfolding spot check.
const CHUNK_BUILD_READS: u32 = 16;

/// Read charge for each cold standing-plant column built during a faceted unfolding spot check.
const PLANT_BUILD_READS: u32 = 4;

/// Worst-case faceted read cost of one unfolding spot for `step_box` at any offset in a chunk,
/// using the same chunk and plant-column weights as [`Sim::try_unfold_one`].
#[cfg(test)]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "step box spans are positive and a few chunks wide"
)]
pub(crate) fn worst_faceted_spot_cost(step_box: &mork_core::world::slope::reach::StepBox, has_plants: bool) -> u32 {
    use mork_core::movement::facets;

    let (low, high) = step_box.corners([0.0; 3]);
    let edge = CHUNK_EDGE_METRES as f32;
    let span = |width: f32| (width / edge).ceil() as u32 + 1;
    let max_chunks = span(high[0] - low[0]) * span(high[1] - low[1]) * span(high[2] - low[2]);
    let max_plants = if has_plants {
        let extra = 2.0 * (facets::R_PLANT_MAX as f32 / facets::METRE as f32);
        span(high[0] - low[0] + extra) * span(high[2] - low[2] + extra)
    } else {
        0
    };
    max_chunks.saturating_mul(CHUNK_BUILD_READS).saturating_add(max_plants.saturating_mul(PLANT_BUILD_READS)).max(1)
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
    pub reads: u32,
    pub placed: u32,
}

enum TryOutcome {
    Placed {
        reads: u32,
        wide: bool,
    },
    Refused {
        reads: u32,
    },
    /// Mid-try hit the tick's remaining read budget before reaching `MAX_READS_PER_SPOT`.
    TickReadsExhausted {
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

fn gather_bodies(actors: &ActorTable, habitus_table: &MorkHabitusTable, out: &mut Vec<BodyFootprint>) {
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

fn overlaps_any_body(bodies: &[BodyFootprint], spot: &MorkPosition, radius: f32) -> bool {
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

fn position_at_ground(spot_xz: &MorkPosition, y_vox: i32) -> MorkPosition {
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
        self.step_travel(shared);
        let players = PlayerPositions::gather(&self.actors, shared.options.habitus_table.player_kind());
        let fold_out = self.step_fold(shared, &players, limits);
        let params = UnfoldParams::new(shared, &limits);
        let (mut active_bits, mut remaining_active) = self.classify_herds(&players, params);

        let mut tick_out = UnfoldTick { looked: fold_out.looked, folded: fold_out.folded, ..UnfoldTick::default() };
        let mut bodies_ready = false;
        if remaining_active > 0 {
            let row_count = self.herds.as_ref().expect("herds present").rows.len();
            let mut cursor = self.herds.as_ref().expect("herds present").start_index();

            while remaining_active > 0 && tick_out.tries < MAX_TRIES_PER_TICK && tick_out.reads < MAX_READS_PER_TICK {
                if !self.has_free_mob_slot() {
                    self.herds.as_mut().expect("herds present").refused.no_slot += 1;
                    break;
                }
                let idx = find_next_active(&active_bits, row_count, cursor).expect("remaining_active > 0");
                cursor = (idx + 1) % row_count;
                let remaining_reads = MAX_READS_PER_TICK - tick_out.reads;
                match self.try_unfold_one(shared, idx, &players, params, remaining_reads, &mut bodies_ready) {
                    TryOutcome::Placed { reads, wide } => {
                        tick_out.tries += 1;
                        tick_out.reads += reads;
                        tick_out.placed += 1;
                        let herds = self.herds.as_mut().expect("herds present");
                        herds.last_served = Some(herds.rows[idx].id);
                        herds.unfolded += 1;
                        if wide {
                            herds.unfolded_wide += 1;
                        }
                        if herds.rows[idx].folded == 0 {
                            active_bits[idx / 64] &= !(1_u64 << (idx % 64));
                            remaining_active -= 1;
                            herds.rows[idx].wait_ticks = 0;
                            herds.rows[idx].search = SearchProgress::ZERO;
                            herds.rows[idx].quiet_ticks = 0;
                        }
                    }
                    TryOutcome::Refused { reads } => {
                        tick_out.tries += 1;
                        tick_out.reads += reads;
                        let herds = self.herds.as_mut().expect("herds present");
                        herds.last_served = Some(herds.rows[idx].id);
                    }
                    TryOutcome::TickReadsExhausted { reads } => {
                        tick_out.reads += reads;
                        break;
                    }
                }
            }
        }

        self.advance_wait_timers(&active_bits);
        self.publish_herds(shared);
        tick_out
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

    fn refuse_spot(
        &mut self,
        idx: usize,
        spot: u32,
        reads: u32,
        count: impl FnOnce(&mut crate::stats::HerdRefusals),
    ) -> TryOutcome {
        let herds = self.herds.as_mut().expect("herds present");
        herds.rows[idx].search.spot = spot + 1;
        count(&mut herds.refused);
        TryOutcome::Refused { reads }
    }

    /// Tries the next spiral spot of herd `idx`, advancing its search cursor unless the tick ran
    /// out of its remaining read budget mid-check.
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
        let (dx, dz) = spiral_offset(spot_search, &limits);
        let Some(spot_xz) = herd_place.to_position().moved([dx, 0.0, dz]) else {
            return self.refuse_spot(idx, spot_search.spot, 0, |r| r.no_ground += 1);
        };

        // 1. Strictly farther sideways than `world.interest.horizontal_m` from every player.
        if players.any_within(&spot_xz, params.interest_h) {
            return self.refuse_spot(idx, spot_search.spot, 0, |r| r.player += 1);
        }

        // 2. Clear of every other body horizontally.
        let habitus = shared.options.habitus_table.of(kind).expect("herd kind has habitus");
        if !*bodies_ready {
            let bodies = &mut self.herds.as_mut().expect("herds present").bodies;
            gather_bodies(&self.actors, &shared.options.habitus_table, bodies);
            *bodies_ready = true;
        }
        if overlaps_any_body(&self.herds.as_ref().expect("herds present").bodies, &spot_xz, habitus.radius) {
            return self.refuse_spot(idx, spot_search.spot, 0, |r| r.body += 1);
        }

        // 3. More than `edited_margin_m` from every chunk that has an edit (0 disables).
        if self.store.has_edited_chunk_within(&spot_xz, limits.edited_margin_m) {
            return self.refuse_spot(idx, spot_search.spot, 0, |r| r.changed_ground += 1);
        }

        // 4. Real ground: highest generator ground across covered columns, checked through reduced.
        let Some(y_vox) = self.unfold_ground_y(&spot_xz, habitus, shared) else {
            return self.refuse_spot(idx, spot_search.spot, 0, |r| r.no_ground += 1);
        };
        let yaw = HerdStream::unfold_yaw(shared.options.secret_seed, herd_id, herd_trips, spot_search);
        let position = position_at_ground(&spot_xz, y_vox);
        let state = ActorState {
            position,
            velocity: [0.0; 3],
            grounded: true,
            yaw,
            pitch: 0,
            mode: MorkMovementMode::Walk,
            grab_pending: false,
            ladder: None,
        };
        let allowed = MAX_READS_PER_SPOT.min(remaining_reads);
        let (verdict, state, reads) = if self.store.worldgen().is_faceted() {
            let Some(checked) = self.check_unfold_spot_faceted(shared, kind, state, remaining_reads) else {
                return TryOutcome::TickReadsExhausted { reads: 0 };
            };
            checked
        } else {
            let ground = self.reduced.ground(&self.residency, &self.store, &shared.options.blocks, Some(allowed));
            let verdict = reduced::check_standing(habitus, self.step_seconds, &state, &ground);
            let (reads, _) = ground.end();
            (verdict, state, reads)
        };
        let position = state.position;
        match verdict {
            GroundCheck::TooManyReads => {
                if allowed < MAX_READS_PER_SPOT {
                    return TryOutcome::TickReadsExhausted { reads };
                }
                return self.refuse_spot(idx, spot_search.spot, reads, |r| r.reads += 1);
            }
            GroundCheck::InBlock => return self.refuse_spot(idx, spot_search.spot, reads, |r| r.in_block += 1),
            GroundCheck::NoGround => return self.refuse_spot(idx, spot_search.spot, reads, |r| r.no_ground += 1),
            GroundCheck::Clear => {}
        }

        // Atomic register and decrement: a failure leaves the folded count as it was.
        if let Ok(mob) = self.register_mob(shared, kind, Some(herd_id), |_, _, _| Ok(state)) {
            self.laps.note_herd_placement(mob, position);
            let herds = self.herds.as_mut().expect("herds present");
            herds.rows[idx].folded -= 1;
            herds.rows[idx].search.spot = spot_search.spot + 1;
            if *bodies_ready {
                assert!(herds.bodies.len() < herds.bodies.capacity(), "live actors exceed body buffer capacity");
                herds.bodies.push(BodyFootprint {
                    chunk_x: position.chunk[0],
                    chunk_z: position.chunk[2],
                    off_x: position.offset[0],
                    off_z: position.offset[2],
                    radius: habitus.radius,
                });
            }
            TryOutcome::Placed { reads, wide: spot_search.spot >= params.near_spots }
        } else {
            self.refuse_spot(idx, spot_search.spot, reads, |r| r.no_slot += 1)
        }
    }

    /// Checks a faceted herd unfold candidate via `ReducedFaceted::prepare` and
    /// `reduced::stand_faceted`, returning `None` if `remaining_reads` cannot cover the worst-case
    /// cold build cost of the candidate's step box.
    fn check_unfold_spot_faceted(
        &mut self,
        shared: &Shared,
        kind: u8,
        state: ActorState,
        remaining_reads: u32,
    ) -> Option<(GroundCheck, ActorState, u32)> {
        let reach = self.facet_reaches[usize::from(kind)].expect("herd kind has facet reach");
        let step_box = self.step_boxes[usize::from(kind)].expect("herd kind has step box");
        let (low, high) = step_box.chunks(&state.position);
        let plant_cols = step_box.plant_columns(&state.position);
        let plants = self.plants.as_deref();
        let max_chunks = u32::try_from(
            i64::from(high.x - low.x + 1).max(0)
                * i64::from(high.y - low.y + 1).max(0)
                * i64::from(high.z - low.z + 1).max(0),
        )
        .unwrap_or(u32::MAX);
        let max_plants = if plants.is_some() {
            u32::try_from(
                i64::from(plant_cols.1.x - plant_cols.0.x + 1).max(0)
                    * i64::from(plant_cols.1.z - plant_cols.0.z + 1).max(0),
            )
            .unwrap_or(u32::MAX)
        } else {
            0
        };
        let max_cost = max_chunks
            .saturating_mul(CHUNK_BUILD_READS)
            .saturating_add(max_plants.saturating_mul(PLANT_BUILD_READS))
            .max(1);
        if remaining_reads < max_cost {
            return None;
        }
        let faceted = self.reduced.faceted_mut().expect("faceted world carries ReducedFaceted");
        let outcome = match faceted.prepare(
            low,
            high,
            plant_cols,
            &self.residency,
            &self.store,
            &shared.options.blocks,
            plants,
            &self.plant_removals,
            false,
        ) {
            Prepared::Cold { chunks_built, plants_built } => {
                shared.jobs.wake_one();
                (
                    GroundCheck::NoGround,
                    state,
                    (chunks_built * CHUNK_BUILD_READS + plants_built * PLANT_BUILD_READS).max(1),
                )
            }
            Prepared::Ready { chunks_built, plants_built } => {
                let view = faceted.view(&self.residency, &self.store, &shared.options.blocks, plants, false);
                let (verdict, landed) =
                    reduced::stand_faceted(&mut self.facet_cells, &reach, &state, step_box.below_m, &view);
                (verdict, landed, (chunks_built * CHUNK_BUILD_READS + plants_built * PLANT_BUILD_READS).max(1))
            }
        };
        Some(outcome)
    }

    /// Standing voxel y (`h_max + 1`, or `h_max + 2` on faceted ground so [`reduced::stand_faceted`]
    /// starts clear of natural slivers and drops onto the smooth surface) over the highest generator
    /// ground across all voxel columns covered by `habitus` at `spot_xz`; `None` if any covered
    /// column is cold or leaves the world.
    fn unfold_ground_y(&mut self, spot_xz: &MorkPosition, habitus: &MorkHabitus, shared: &Shared) -> Option<i32> {
        #[allow(clippy::cast_possible_truncation, reason = "body offset within chunk is a few voxels")]
        let local = |off: f32| (off / VOXEL_METRES).floor() as i32;
        let x0 = (spot_xz.chunk[0] << SHIFT) + local(spot_xz.offset[0] - habitus.radius + SKIN);
        let x1 = (spot_xz.chunk[0] << SHIFT) + local(spot_xz.offset[0] + habitus.radius - SKIN);
        let z0 = (spot_xz.chunk[2] << SHIFT) + local(spot_xz.offset[2] - habitus.radius + SKIN);
        let z1 = (spot_xz.chunk[2] << SHIFT) + local(spot_xz.offset[2] + habitus.radius - SKIN);
        if !ChunkPos::new(x0 >> SHIFT, 0, z0 >> SHIFT).in_world()
            || !ChunkPos::new(x1 >> SHIFT, 0, z1 >> SHIFT).in_world()
        {
            return None;
        }
        if self.store.worldgen().is_faceted() {
            let mut h_max = i32::MIN;
            for vz in z0..=z1 {
                for vx in x0..=x1 {
                    let top = self.store.seed_top(vx, vz, |b| shared.options.blocks.solid(b));
                    if top == mork_core::world::light::NO_TOP {
                        shared.jobs.wake_one();
                        return None;
                    }
                    h_max = h_max.max(top);
                }
            }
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
