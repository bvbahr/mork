//! A reduced mob's walk. A turn clears the places of the ticks to come, a tick's piece at a time: across by the
//! shared walk on x and then z, ledges included, then down by a step height at most. A hunter's piece keeps the axis
//! that is free when the other is stopped, so that being far from every player does not change where its ground takes
//! it; a wanderer's is taken whole or not at all, its leg over at a wall. A piece that climbs along x leaves z to the
//! next, so that no tick climbs two ledges. A hunter's way ends only where it can move along neither axis, however
//! little a piece moves it: the last of a slide can be a sliver a tick. Between turns the mob takes a place a tick
//! and reads nothing; its pause, its leg's time and the time its target has been unseen count the ticks that pass.
//! A hunter faces the place it heads for, whichever way it steps, so that neither its sight on promotion nor a
//! distant client sees it turned by the tier. No edge stops a mob: a piece with no ground within a step ends the way,
//! and the mob that takes it is past the edge and falls.

use mork_core::actors::position::MorkPosition;
use mork_core::content::{HuntContent, MorkHabitus, STEP_REACH_CHUNKS, WANDER_ARRIVAL_M};
use mork_core::movement::facets;
use mork_core::movement::{ActorState, Collider, FULL_INPUT, Ladders, SKIN, Solids, overlaps_solid, rests_on};
use mork_core::world::block::MorkBlockTable;
use mork_core::world::coords::CHUNK_EDGE_METRES;
use mork_core::world::plants::{PlantRemovalStore, PlantRules};
use mork_core::world::slope::reach::StepBox;
use mork_core::world::store::ChunkStore;

#[cfg(any(test, feature = "test-hooks"))]
use super::far::Done;
use super::far::{Ready, pay};
use super::{ASK_AGAIN_TICKS, Ground, ReducedFaceted, SpotBox};
use crate::actors::ActorHandle;
use crate::mobs::{
    Allowance, Mob, Tier, WAY_TICKS, WanderPhase, Way, WayEnd, steer_towards, steer_towards_at_pace, yaw_from_radians,
};
use crate::residency::Residency;
use crate::sim::herds::Herds;
use crate::sim::{Sim, cost};
use crate::squares::FAR_READ_M;

/// Where a mob is walking to and how fast.
struct Heading {
    goal: MorkPosition,
    /// Metres a tick.
    pace: f32,
    /// How near the goal the mob stops.
    arrives: f32,
    /// The most ticks its leg has left.
    ticks: usize,
    /// Whether it is a wander's leg, which ends where the mob arrives or is stopped.
    leg: bool,
}

/// What became of one piece of a way.
enum Piece {
    /// The mob stands at this place after its tick.
    Taken(MorkPosition),
    /// Nothing bears the mob within a step of this place, which its tick takes it to: it goes over.
    Over(MorkPosition),
    /// Something is in the way, or a climb has no room: the way ends before the piece.
    Stopped,
    /// The turn's reads ran out: the way ends before the piece, and nothing is known of it.
    Unread,
}

/// One tick's walk from `from`, of `across` metres along x and z. One that `slides` keeps what is free of an axis
/// when the other is stopped; any other is stopped by either.
fn piece<S: Solids + Ladders>(
    habitus: &MorkHabitus,
    from: &MorkPosition,
    across: [f32; 2],
    slides: bool,
    ground: &S,
) -> Piece {
    let collider = Collider::of(habitus, from.chunk, ground);
    let step = Some(habitus.step_height);
    let mut offset = from.offset;
    let mut stopped = collider.walk(&mut offset, 0, across[0], step);
    // A ledge climbed along x leaves z to the next piece.
    if (slides || !stopped) && offset[1] <= from.offset[1] {
        stopped |= collider.walk(&mut offset, 2, across[1], step);
    }
    if stopped && (!slides || offset.map(f32::to_bits) == from.offset.map(f32::to_bits)) {
        return Piece::Stopped;
    }
    // At least the skins a box standing on a face is above it, so that a kind that climbs nothing finds flat ground.
    let walked = offset;
    let borne = collider.fall(&mut offset, -habitus.step_height.max(3.0 * SKIN));
    if !borne {
        offset = walked;
    }
    let Some(to) = (MorkPosition { chunk: from.chunk, offset }).moved([0.0; 3]) else {
        return Piece::Stopped;
    };
    // Its offset is rounded anew in another chunk, so it is looked at once more there.
    if to.chunk != from.chunk && (overlaps_solid(habitus, &to, ground) || borne && !rests_on(habitus, &to, ground)) {
        return Piece::Stopped;
    }
    if borne { Piece::Taken(to) } else { Piece::Over(to) }
}

/// Where `mob` is to walk from `at`: straight at where its target was last seen, and without one on a wander's
/// leg, begun if its pause is over.
fn heading(
    mob: &mut Mob,
    habitus: &MorkHabitus,
    hunt: Option<HuntContent>,
    herds: Option<&Herds>,
    at: &MorkPosition,
    dt: f32,
    tick_hz: u32,
) -> Option<Heading> {
    if let Some(target) = mob.target() {
        let pace = habitus.walk_speed * dt;
        let arrives = hunt.expect("a mob with a target hunts").arrive_m;
        return Some(Heading { goal: target.last_seen, pace, arrives, ticks: WAY_TICKS, leg: false });
    }
    let mob_herd = mob.herd();
    let wander = mob.wander.as_mut()?;
    let goal = wander.leg(at, tick_hz, || herds.and_then(|herds| herds.anchor_of(mob_herd?)))?;
    let WanderPhase::Walking { ticks_left, .. } = wander.phase else { return None };
    // The tick its time is up on is walked too.
    let ticks = usize::try_from(ticks_left.saturating_add(1)).unwrap_or(usize::MAX);
    Some(Heading { goal, pace: wander.params.pace_m_per_s * dt, arrives: WANDER_ARRIVAL_M, ticks, leg: true })
}

/// Clears `mob`'s way from where `state` has it; the ticks to its next turn.
#[allow(clippy::too_many_arguments)] // each argument is the caller's own table or state
pub(super) fn clear(
    mob: &mut Mob,
    way: &mut Way,
    habitus: &MorkHabitus,
    hunt: Option<HuntContent>,
    herds: Option<&Herds>,
    state: &ActorState,
    dt: f32,
    tick_hz: u32,
    ground: &Ground<'_>,
) -> u64 {
    let Some(heading) = heading(mob, habitus, hunt, herds, &state.position, dt, tick_hz) else {
        // A pause ends with a turn, so that it lasts the ticks it says.
        return match mob.wander.map(|wander| wander.phase) {
            Some(WanderPhase::Paused { ticks_left }) if mob.target().is_none() => ticks_left.clamp(1, ASK_AGAIN_TICKS),
            _ => ASK_AGAIN_TICKS,
        };
    };
    let mut at = state.position;
    for _ in 0..heading.ticks.min(WAY_TICKS) {
        let [dx, _, dz] = at.to(&heading.goal);
        let distance = dx.hypot(dz);
        if distance <= heading.arrives {
            break;
        }
        // No farther than the goal.
        let share = (heading.pace / distance).min(1.0);
        // A hunter slides as one near a player does; a wander's leg is over at a wall.
        let next = piece(habitus, &at, [dx * share, dz * share], !heading.leg, ground);
        // What was made of a voxel that was not read is not kept.
        let next = if ground.refused() { Piece::Unread } else { next };
        match next {
            Piece::Taken(to) => {
                way.push(to);
                at = to;
            }
            Piece::Over(to) => {
                way.push(to);
                way.end = WayEnd::Drop;
                at = to;
                break;
            }
            Piece::Stopped => {
                if heading.leg {
                    way.end = WayEnd::Leg;
                }
                break;
            }
            Piece::Unread => return ASK_AGAIN_TICKS,
        }
    }
    let [dx, _, dz] = at.to(&heading.goal);
    // A leg that goes over an edge is kept, and walked on from where the mob lands.
    if heading.leg && way.end != WayEnd::Drop && dx.hypot(dz) <= heading.arrives {
        way.end = WayEnd::Leg;
    }
    // A leg that ends where it began pauses from this tick.
    if way.ahead().is_empty() && way.end == WayEnd::Leg {
        way.end = WayEnd::Stands;
        if let Some(wander) = mob.wander.as_mut() {
            wander.end_leg();
            let WanderPhase::Paused { ticks_left } = wander.phase else { unreachable!("it has just paused") };
            return ticks_left.clamp(1, ASK_AGAIN_TICKS);
        }
    }
    ASK_AGAIN_TICKS
}

// The first step of a turn is made whatever it reads, so no kind the start lets through may read past
// `FAR_READ_M` with it. `facets::walks_on_facets` holds its cells to `MOST_CELLS`, which leaves a side of
// its box 4 m at most, and its ladder's ray, which the cells do not count, to the chunks held around it:
// the farther of the two, with a plant's reach past it and an eighth of a metre over for the box's rounding
// and skin, stays short.
#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "a chunk's edge and a few cells")]
const _: () = {
    let held = STEP_REACH_CHUNKS * CHUNK_EDGE_METRES as i32 * facets::METRE;
    // The cells are two high at least, so no more than the root of half of them lie along x.
    let cells = ((facets::MOST_CELLS / 2).isqrt() - 1) as i32 * (facets::CELL / 2);
    assert!(cells <= held);
    assert!(held + facets::R_PLANT_MAX + facets::METRE / 8 < FAR_READ_M as i32 * facets::METRE);
};

/// Whether what a step from `at` may read, its plants among it, reaches farther than [`FAR_READ_M`] along x or z
/// from `from`.
#[allow(clippy::cast_precision_loss, reason = "a few metres in grid units")]
fn reads_too_far(step_box: StepBox, from: &MorkPosition, at: &MorkPosition) -> bool {
    let (low, high) = step_box.corners(at.offset);
    let moved = from.to(at);
    let bound = FAR_READ_M as f32;
    // [`StepBox::plant_columns`] widens the box by the farthest a plant reaches.
    let plants = facets::R_PLANT_MAX as f32 / facets::METRE as f32;
    [0, 2].into_iter().any(|axis| {
        // The corners are counted from the low corner of the chunk of `at`.
        let chunk = moved[axis] - at.offset[axis];
        chunk + low[axis] - plants < -bound || chunk + high[axis] + plants > bound
    })
}

/// How [`clear_faceted`] left a way.
pub(super) enum Cleared {
    /// As far as it goes: the ticks to the next turn, and whether a cold square ended it, or the bound on how far a
    /// turn may read.
    Whole { next_ticks: u64, cold: bool, bounded: bool },
    /// The cap did not cover the next piece: the places cleared before it stand, and nothing has
    /// been made of where the way would have ended. `cold` where what it did not cover is the look
    /// that found a square not there.
    Capped { cold: bool },
}

/// Faceted-ground [`clear`]: steps pieces via `facets::step_actor` over warm `ChunkGround`s and
/// cached `ColumnPlants` so every waypoint lies on the exact facet surface and never enters a
/// trunk. Each piece is paid out of `left`, the round's hundredths of a unit, before it is made: its
/// cells first, and then as many sweeps as what is left covers.
#[allow(clippy::too_many_arguments)]
pub(super) fn clear_faceted(
    mob: &mut Mob,
    way: &mut Way,
    reach: &facets::Reach,
    step_box: StepBox,
    hunt: Option<HuntContent>,
    herds: Option<&Herds>,
    state: &ActorState,
    dt: f32,
    tick_hz: u32,
    faceted: &mut ReducedFaceted,
    cells: &mut facets::Cells,
    residency: &Residency,
    store: &ChunkStore,
    table: &MorkBlockTable,
    plants: Option<&PlantRules>,
    removals: &PlantRemovalStore,
    left: &mut u32,
) -> Cleared {
    let Some(heading) = heading(mob, reach.habitus(), hunt, herds, &state.position, dt, tick_hz) else {
        let ticks = match mob.wander.map(|wander| wander.phase) {
            Some(WanderPhase::Paused { ticks_left }) if mob.target().is_none() => ticks_left.clamp(1, ASK_AGAIN_TICKS),
            _ => ASK_AGAIN_TICKS,
        };
        return Cleared::Whole { next_ticks: ticks, cold: false, bounded: false };
    };
    let pace_forward = if heading.leg { mob.wander.map_or(FULL_INPUT, |w| w.params.forward) } else { FULL_INPUT };
    let mut cur = ActorState { grounded: true, ..*state };
    let (mut hit_cold, mut bounded) = (false, false);
    // The steps share their gathering. The ground cannot change meanwhile, as the store, the residency and the
    // removals are borrowed for as long as the way is cleared. Readying writes to the caches only, and what the cells
    // hold are copies of chunks and columns that do not come to differ.
    let mut along = cells.along();
    let box_of = |at: &MorkPosition| SpotBox { chunks: step_box.chunks(at), columns: step_box.plant_columns(at) };
    let arrived = |at: &MorkPosition| {
        let [dx, _, dz] = at.to(&heading.goal);
        dx.hypot(dz) <= heading.arrives
    };
    let ticks = heading.ticks.min(WAY_TICKS);
    let mut walked = 0;
    #[cfg(any(test, feature = "test-hooks"))]
    let (mut done, mut most_sweeps) = (Done::default(), 0);
    // A box is readied when the way comes into it, and one gone back to is readied again. While the way
    // stays in it its view is borrowed, so that nothing writes to the caches meanwhile.
    let capped = 'way: loop {
        if walked == ticks || arrived(&cur.position) {
            break false;
        }
        bounded = reads_too_far(step_box, &state.position, &cur.position);
        if bounded {
            break false;
        }
        let spot = box_of(&cur.position);
        // A box is paid for as it is readied, and the gatherings within it are part of that price.
        if !pay(left, cost::FAR_LOOK) {
            break true;
        }
        #[cfg(any(test, feature = "test-hooks"))]
        {
            faceted.done.looks += 1;
        }
        let view = match faceted.ready_far(left, spot, residency, store, table, plants, removals) {
            Ready::Warm(view) => view,
            Ready::Cold => {
                hit_cold = true;
                break !faceted.pay_cold(left);
            }
            Ready::Short => break true,
        };
        loop {
            if !pay(left, cost::FAR_STEP) {
                break 'way true;
            }
            let input = steer_towards_at_pace(&cur.position, &heading.goal, heading.arrives, cur.yaw, pace_forward);
            let (next, sweeps) = along.step_actor(*left / cost::FAR_SWEEP, reach, &cur, input, &view);
            *left -= sweeps * cost::FAR_SWEEP;
            #[cfg(any(test, feature = "test-hooks"))]
            done.add(Done { steps: 1, sweeps, broken: u32::from(next.is_none()), ..Done::default() });
            let Some(next) = next else { break 'way true };
            #[cfg(feature = "test-hooks")]
            {
                most_sweeps = most_sweeps.max(sweeps);
            }
            let [mx, _, mz] = cur.position.to(&next.position);
            if !next.grounded {
                way.push(next.position);
                way.end = WayEnd::Drop;
                cur = next;
                break 'way false;
            }
            if mx == 0.0 && mz == 0.0 {
                if heading.leg {
                    way.end = WayEnd::Leg;
                }
                break 'way false;
            }
            way.push(next.position);
            cur = next;
            walked += 1;
            if walked == ticks || arrived(&cur.position) {
                break 'way false;
            }
            if box_of(&cur.position) != spot || reads_too_far(step_box, &state.position, &cur.position) {
                break;
            }
        }
    };
    #[cfg(any(test, feature = "test-hooks"))]
    faceted.done.add(done);
    #[cfg(feature = "test-hooks")]
    faceted.note_sweeps(most_sweeps);
    if capped {
        return Cleared::Capped { cold: hit_cold };
    }
    let [dx, _, dz] = cur.position.to(&heading.goal);
    let arrived = dx.hypot(dz) <= heading.arrives;
    Cleared::Whole { next_ticks: end_way(mob, way, heading.leg, arrived), cold: hit_cold, bounded }
}

/// Ends the leg a way has walked out, where it has `arrived` or nothing of the leg is left to walk; the ticks to the
/// mob's next turn.
fn end_way(mob: &mut Mob, way: &mut Way, leg: bool, arrived: bool) -> u64 {
    if leg && way.end != WayEnd::Drop && arrived {
        way.end = WayEnd::Leg;
    }
    if way.ahead().is_empty() && way.end == WayEnd::Leg {
        way.end = WayEnd::Stands;
        if let Some(wander) = mob.wander.as_mut() {
            wander.end_leg();
            let WanderPhase::Paused { ticks_left } = wander.phase else { unreachable!("it has just paused") };
            return ticks_left.clamp(1, ASK_AGAIN_TICKS);
        }
    }
    ASK_AGAIN_TICKS
}

impl Sim {
    /// One tick of a mob of the reduced tier, which reads nothing: its pause, its leg's time and its target are
    /// counted on, and one that stands takes the next place of its way, or stands where it has none.
    pub(crate) fn walk_reduced(&mut self, handle: ActorHandle) {
        let dt = self.step_seconds;
        let ran = self.ran;
        let Some(&actor) = self.actors.get(handle) else { return };
        let (mob, way) = self.mobs.with_way(handle).expect("mob exists");
        let mut state = actor.state;
        let mut over = false;
        // One that is due and was not served stands until it is.
        let due = matches!(mob.tier, Tier::Standing { ask_at, .. } if ask_at <= ran);
        // A mob of this tier hits nothing: a swing it had under way is lost.
        if let Some(hunt) = mob.hunt.as_mut() {
            hunt.swing_lands = None;
        }
        // A target gone, or unseen for as long as the mob holds one, ends the way towards it this tick.
        if let Some(hunt) = mob.hunt.as_mut()
            && let Some(ref mut target) = hunt.target
        {
            target.ticks_unseen += 1;
            if self.actors.get(target.handle).is_none() || target.ticks_unseen >= hunt.give_up_ticks {
                hunt.target = None;
                way.drop_places();
                if let Some(ref mut wander) = mob.wander {
                    wander.reset_at(state.position);
                    let WanderPhase::Paused { ticks_left } = wander.phase else { unreachable!("it has just paused") };
                    if let Tier::Standing { ref mut ask_at, .. } = mob.tier {
                        *ask_at = (*ask_at).min(ran + 1 + ticks_left);
                    }
                }
            }
        }
        let hunted = mob.target().map(|target| target.last_seen);
        let chasing = hunted.is_some();
        // From where the tick begins, as the steering of a full step faces it.
        if let Some(place) = hunted {
            state.yaw = steer_towards(&state.position, &place, 0.0, state.yaw).yaw;
        }
        if let Some(wander) = mob.wander.as_mut().filter(|_| !chasing)
            && wander.count_tick()
        {
            way.drop_places();
            let WanderPhase::Paused { ticks_left } = wander.phase else { unreachable!("it has just paused") };
            if let Tier::Standing { ref mut ask_at, .. } = mob.tier {
                *ask_at = (*ask_at).min(ran + 1 + ticks_left);
            }
        }
        if let Tier::Standing { ref mut ask_at, .. } = mob.tier {
            if let Some((to, last)) = (!due).then(|| way.take()).flatten() {
                let [dx, dy, dz] = state.position.to(&to);
                if !chasing && (dx != 0.0 || dz != 0.0) {
                    state.yaw = yaw_from_radians(dx.atan2(dz));
                }
                // Told at the pace it walks: a climb or a drop within its step is no speed to carry on with.
                (state.position, state.velocity, state.grounded) = (to, [dx / dt, 0.0, dz / dt], true);
                self.reduced.walked_m += f64::from((dx * dx + dy * dy + dz * dz).sqrt());
                over = last && way.end == WayEnd::Drop;
                if last
                    && way.end == WayEnd::Leg
                    && let Some(wander) = mob.wander.as_mut().filter(|_| !chasing)
                {
                    wander.end_leg();
                    let WanderPhase::Paused { ticks_left } = wander.phase else { unreachable!("it has just paused") };
                    // The pause counts from the next tick, and a turn ends it.
                    *ask_at = (*ask_at).min(ran + 1 + ticks_left);
                }
            } else if due || way.checked {
                (state.velocity[0], state.velocity[2]) = (0.0, 0.0);
            }
        }
        // Past the edge it falls, at the pace it walked over it.
        if over {
            state.grounded = false;
            mob.tier = Tier::Falling(Allowance::Turn);
            *way = Way::NONE;
        }
        if let Some(actor) = self.actors.get_mut(handle) {
            actor.state = state;
            actor.chasing = chasing;
        }
    }
}
