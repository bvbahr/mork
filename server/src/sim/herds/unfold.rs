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
use crate::sim::reduced::{self, GroundCheck};

/// Maximum spot attempts across all herds in one tick.
pub(crate) const MAX_TRIES_PER_TICK: u32 = 64;

/// Maximum ground voxel reads across all unfolding attempts in one tick.
pub(crate) const MAX_READS_PER_TICK: u32 = 500;

/// Maximum ground voxel reads permitted for a single spot check before it is refused.
pub(crate) const MAX_READS_PER_SPOT: u32 = 128;

/// Golden angle `2π * (3 - sqrt(5)) / 2` scaled to a 32-bit turn (`round(2^32 * (3 - sqrt(5)) / 2)`).
/// Fixed-point turns feed `heading_sin_cos`, avoiding host trigonometry across platforms.
const GOLDEN_ANGLE_U32: u32 = 1_640_531_527;

/// Odd turn step (~13.75 deg) applied on each full spiral wrap so repeated passes probe shifted spots.
const TURN_STEP_U32: u32 = 164_053_153;

/// Number of `u64` words needed to track one active bit per herd up to `MAX_HERDS`.
const ACTIVE_WORDS: usize = (MAX_HERDS as usize).div_ceil(64);

const _: () = assert!(
    MAX_BODY_METRES <= CHUNK_EDGE_METRES as f32,
    "overlapping bodies lie at most one chunk apart on each horizontal axis"
);

/// Per-tick unfolding counters returned to callers that inspect work done on a tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UnfoldTick {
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

fn any_player_within(
    players: &[MorkPosition],
    overflow: bool,
    actors: &ActorTable,
    player_kind: u8,
    target: &MorkPosition,
    reach: f32,
) -> bool {
    if players.iter().any(|player| player_within_horizontal(player, target, reach)) {
        return true;
    }
    if !overflow {
        return false;
    }
    actors
        .iter()
        .filter(|(_, actor)| actor.kind == player_kind)
        .any(|(_, actor)| player_within_horizontal(&actor.state.position, target, reach))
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

    /// Runs the tick's herd unfolding pass: updates wait/quiet timers, serves active herds
    /// round-robin within the tick's try and read limits, and publishes updated herd stats.
    pub(crate) fn step_herds(&mut self, shared: &Shared) -> UnfoldTick {
        let Some(limits) = self.herds.as_ref().map(|herds| herds.limits) else {
            return UnfoldTick::default();
        };
        let player_kind = shared.options.habitus_table.player_kind();
        let mut players = [MorkPosition::default(); MAX_PLAYERS as usize];
        let mut player_len = 0usize;
        let mut player_overflow = false;
        for (_, actor) in self.actors.iter() {
            if actor.kind != player_kind {
                continue;
            }
            if player_len < players.len() {
                players[player_len] = actor.state.position;
                player_len += 1;
            } else {
                player_overflow = true;
            }
        }

        #[allow(clippy::cast_precision_loss, reason = "interest and unfold margin are whole metres in the hundreds")]
        let interest_h = shared.options.content.world.interest.horizontal_m as f32;
        #[allow(clippy::cast_precision_loss, reason = "interest + unfold_margin_m fits exact f32")]
        let unfold_reach = (shared.options.content.world.interest.horizontal_m + limits.unfold_margin_m) as f32;
        let tick_hz = shared.options.content.tick_hz;
        let widen_after_ticks = u64::from(limits.widen_after_s) * u64::from(tick_hz);
        let fold_after_ticks = u64::from(limits.fold_after_s) * u64::from(tick_hz);
        let near_spots = spiral_spots(limits.near_radius_m, limits.body_area_m2);
        let wide_spots = spiral_spots(limits.wide_radius_m, limits.body_area_m2);

        let mut active_bits = [0_u64; ACTIVE_WORDS];
        let mut active_count = 0usize;
        {
            let herds = self.herds.as_mut().expect("herds present");
            let actors = &self.actors;
            for (idx, herd) in herds.rows.iter_mut().enumerate() {
                if herd.folded == 0 {
                    herd.wait_ticks = 0;
                    herd.search = SearchProgress::ZERO;
                    herd.quiet_ticks = 0;
                    continue;
                }
                let near_player = player_len > 0 && {
                    let place = herd.place.to_position();
                    any_player_within(
                        &players[..player_len],
                        player_overflow,
                        actors,
                        player_kind,
                        &place,
                        unfold_reach,
                    )
                };
                if near_player {
                    herd.quiet_ticks = 0;
                    active_bits[idx / 64] |= 1_u64 << (idx % 64);
                    active_count += 1;
                    herds.longest_wait_ticks = herds.longest_wait_ticks.max(u64::from(herd.wait_ticks));
                } else if herd.wait_ticks > 0 || herd.search != SearchProgress::ZERO {
                    herd.quiet_ticks = herd.quiet_ticks.saturating_add(1);
                    if u64::from(herd.quiet_ticks) >= fold_after_ticks {
                        herd.wait_ticks = 0;
                        herd.search = SearchProgress::ZERO;
                        herd.quiet_ticks = 0;
                    }
                } else {
                    herd.quiet_ticks = 0;
                }
            }
        }

        let mut tick_out = UnfoldTick::default();
        let mut bodies_ready = false;
        if active_count > 0 {
            let row_count = self.herds.as_ref().expect("herds present").rows.len();
            let mut cursor = self.herds.as_ref().expect("herds present").start_index();
            let mut remaining_active = active_count;

            while remaining_active > 0 && tick_out.tries < MAX_TRIES_PER_TICK && tick_out.reads < MAX_READS_PER_TICK {
                if !self.has_free_mob_slot() {
                    self.herds.as_mut().expect("herds present").refused.no_slot += 1;
                    break;
                }
                let idx = find_next_active(&active_bits, row_count, cursor).expect("remaining_active > 0");
                cursor = (idx + 1) % row_count;
                let remaining_reads = MAX_READS_PER_TICK - tick_out.reads;
                match self.try_unfold_one(
                    shared,
                    idx,
                    &players[..player_len],
                    player_overflow,
                    player_kind,
                    interest_h,
                    widen_after_ticks,
                    near_spots,
                    wide_spots,
                    remaining_reads,
                    &mut bodies_ready,
                ) {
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

        let mut waiting = 0_u32;
        let mut waiting_herds = 0_u32;
        {
            let herds = self.herds.as_mut().expect("herds present");
            for (idx, herd) in herds.rows.iter_mut().enumerate() {
                if (active_bits[idx / 64] & (1_u64 << (idx % 64))) != 0 && herd.folded > 0 {
                    herd.wait_ticks = herd.wait_ticks.saturating_add(1);
                    herds.longest_wait_ticks = herds.longest_wait_ticks.max(u64::from(herd.wait_ticks));
                    waiting += u32::from(herd.folded);
                    waiting_herds += 1;
                }
            }
            herds.waiting = waiting;
            herds.waiting_herds = waiting_herds;
        }
        self.publish_herds(shared);
        tick_out
    }

    /// Tries the next spiral spot of herd `idx`, advancing its search cursor unless the tick ran
    /// out of its remaining read budget mid-check.
    #[allow(clippy::too_many_arguments)]
    fn try_unfold_one(
        &mut self,
        shared: &Shared,
        idx: usize,
        players: &[MorkPosition],
        player_overflow: bool,
        player_kind: u8,
        interest_h: f32,
        widen_after_ticks: u64,
        near_spots: u32,
        wide_spots: u32,
        remaining_reads: u32,
        bodies_ready: &mut bool,
    ) -> TryOutcome {
        let (limits, spot_search, kind, herd_id, herd_place, herd_trips) = {
            let herds = self.herds.as_mut().expect("herds present");
            let limits = herds.limits;
            let herd = &mut herds.rows[idx];
            let widened = u64::from(herd.wait_ticks) >= widen_after_ticks;
            let max_spots = if widened { wide_spots } else { near_spots };
            if herd.search.spot >= max_spots {
                herd.search.spot = 0;
                herd.search.turn = herd.search.turn.wrapping_add(1);
            }
            (limits, herd.search, herd.kind, herd.id, herd.place, herd.trips)
        };
        let (dx, dz) = spiral_offset(spot_search, &limits);
        let Some(spot_xz) = herd_place.to_position().moved([dx, 0.0, dz]) else {
            let herds = self.herds.as_mut().expect("herds present");
            herds.rows[idx].search.spot = spot_search.spot + 1;
            herds.refused.no_ground += 1;
            return TryOutcome::Refused { reads: 0 };
        };

        // 1. Strictly farther sideways than `world.interest.horizontal_m` from every player.
        if any_player_within(players, player_overflow, &self.actors, player_kind, &spot_xz, interest_h) {
            let herds = self.herds.as_mut().expect("herds present");
            herds.rows[idx].search.spot = spot_search.spot + 1;
            herds.refused.player += 1;
            return TryOutcome::Refused { reads: 0 };
        }

        // 2. Clear of every other body horizontally.
        let habitus = shared.options.habitus_table.of(kind).expect("herd kind has habitus");
        if !*bodies_ready {
            let bodies = &mut self.herds.as_mut().expect("herds present").bodies;
            gather_bodies(&self.actors, &shared.options.habitus_table, bodies);
            *bodies_ready = true;
        }
        if overlaps_any_body(&self.herds.as_ref().expect("herds present").bodies, &spot_xz, habitus.radius) {
            let herds = self.herds.as_mut().expect("herds present");
            herds.rows[idx].search.spot = spot_search.spot + 1;
            herds.refused.body += 1;
            return TryOutcome::Refused { reads: 0 };
        }

        // 3. More than `edited_margin_m` from every chunk that has an edit (0 disables).
        if self.store.has_edited_chunk_within(&spot_xz, limits.edited_margin_m) {
            let herds = self.herds.as_mut().expect("herds present");
            herds.rows[idx].search.spot = spot_search.spot + 1;
            herds.refused.changed_ground += 1;
            return TryOutcome::Refused { reads: 0 };
        }

        // 4. Real ground: highest generator ground across covered columns, checked through reduced.
        let Some(y_vox) = self.unfold_ground_y(&spot_xz, habitus) else {
            let herds = self.herds.as_mut().expect("herds present");
            herds.rows[idx].search.spot = spot_search.spot + 1;
            herds.refused.no_ground += 1;
            return TryOutcome::Refused { reads: 0 };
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
        let ground = self.reduced.ground(&self.residency, &self.store, &shared.options.blocks, Some(allowed));
        let verdict = reduced::check_standing(habitus, self.step_seconds, &state, &ground);
        let (reads, _) = ground.end();
        match verdict {
            GroundCheck::TooManyReads => {
                if allowed < MAX_READS_PER_SPOT {
                    return TryOutcome::TickReadsExhausted { reads };
                }
                let herds = self.herds.as_mut().expect("herds present");
                herds.rows[idx].search.spot = spot_search.spot + 1;
                herds.refused.reads += 1;
                return TryOutcome::Refused { reads };
            }
            GroundCheck::InBlock => {
                let herds = self.herds.as_mut().expect("herds present");
                herds.rows[idx].search.spot = spot_search.spot + 1;
                herds.refused.in_block += 1;
                return TryOutcome::Refused { reads };
            }
            GroundCheck::NoGround => {
                let herds = self.herds.as_mut().expect("herds present");
                herds.rows[idx].search.spot = spot_search.spot + 1;
                herds.refused.no_ground += 1;
                return TryOutcome::Refused { reads };
            }
            GroundCheck::Clear => {}
        }

        // Atomic register and decrement: a failure leaves the folded count as it was.
        if self.register_mob(shared, kind, Some(herd_id), |_, _| Ok(state)).is_ok() {
            let herds = self.herds.as_mut().expect("herds present");
            herds.rows[idx].folded -= 1;
            herds.rows[idx].search.spot = spot_search.spot + 1;
            if *bodies_ready && herds.bodies.len() < herds.bodies.capacity() {
                herds.bodies.push(BodyFootprint {
                    chunk_x: position.chunk[0],
                    chunk_z: position.chunk[2],
                    off_x: position.offset[0],
                    off_z: position.offset[2],
                    radius: habitus.radius,
                });
            }
            TryOutcome::Placed { reads, wide: spot_search.spot >= near_spots }
        } else {
            let herds = self.herds.as_mut().expect("herds present");
            herds.rows[idx].search.spot = spot_search.spot + 1;
            herds.refused.no_slot += 1;
            TryOutcome::Refused { reads }
        }
    }

    /// Standing voxel y (`h_max + 1`) over the highest generator ground across all voxel columns
    /// covered by `habitus` at `spot_xz`; `None` if any covered column or the resulting y leaves
    /// the world.
    fn unfold_ground_y(&mut self, spot_xz: &MorkPosition, habitus: &MorkHabitus) -> Option<i32> {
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
