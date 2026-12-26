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
use mork_core::content::{HuntContent, MorkHabitus, WANDER_ARRIVAL_M};
use mork_core::movement::facets;
use mork_core::movement::{ActorState, Collider, FULL_INPUT, Ladders, SKIN, Solids, overlaps_solid, rests_on};
use mork_core::world::block::MorkBlockTable;
use mork_core::world::plants::{PlantRemovalStore, PlantRules};
use mork_core::world::slope::reach::StepBox;
use mork_core::world::store::ChunkStore;

use super::{ASK_AGAIN_TICKS, Ground, Prepared, ReducedFaceted};
use crate::actors::ActorHandle;
use crate::mobs::{
    Allowance, Mob, Tier, WAY_TICKS, WanderPhase, Way, WayEnd, steer_towards, steer_towards_at_pace, yaw_from_radians,
};
use crate::residency::Residency;
use crate::sim::Sim;
use crate::sim::herds::Herds;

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
    let mob_herd = mob.herd;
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

/// Faceted-ground [`clear`]: steps pieces via `facets::step_actor` over warm `ChunkGround`s and
/// cached `ColumnPlants` so every waypoint lies on the exact facet surface and never enters a
/// trunk. Returns `(next_turn_ticks, chunks_built, plants_built, hit_cold)`.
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
) -> (u64, u32, u32, bool) {
    let Some(heading) = heading(mob, reach.habitus(), hunt, herds, &state.position, dt, tick_hz) else {
        let ticks = match mob.wander.map(|wander| wander.phase) {
            Some(WanderPhase::Paused { ticks_left }) if mob.target().is_none() => ticks_left.clamp(1, ASK_AGAIN_TICKS),
            _ => ASK_AGAIN_TICKS,
        };
        return (ticks, 0, 0, false);
    };
    let pace_forward = if heading.leg { mob.wander.map_or(FULL_INPUT, |w| w.params.forward) } else { FULL_INPUT };
    let mut cur = ActorState { grounded: true, ..*state };
    let mut chunks_built = 0u32;
    let mut plants_built = 0u32;
    let mut hit_cold = false;
    for _ in 0..heading.ticks.min(WAY_TICKS) {
        let [dx, _, dz] = cur.position.to(&heading.goal);
        if dx.hypot(dz) <= heading.arrives {
            break;
        }
        let (low, high) = step_box.chunks(&cur.position);
        let plant_cols = step_box.plant_columns(&cur.position);
        match faceted.prepare(low, high, plant_cols, residency, store, table, plants, removals, false) {
            Prepared::Cold { chunks_built: built, plants_built: p_built } => {
                chunks_built += built;
                plants_built += p_built;
                hit_cold = true;
                break;
            }
            Prepared::Ready { chunks_built: built, plants_built: p_built } => {
                chunks_built += built;
                plants_built += p_built;
            }
        }
        let input = steer_towards_at_pace(&cur.position, &heading.goal, heading.arrives, cur.yaw, pace_forward);
        let view = faceted.view(residency, store, table, plants, false);
        let next = facets::step_actor(cells, reach, &cur, input, &view).state;
        let [mx, _, mz] = cur.position.to(&next.position);
        if !next.grounded {
            way.push(next.position);
            way.end = WayEnd::Drop;
            cur = next;
            break;
        }
        if mx == 0.0 && mz == 0.0 {
            if heading.leg {
                way.end = WayEnd::Leg;
            }
            break;
        }
        way.push(next.position);
        cur = next;
    }
    let [dx, _, dz] = cur.position.to(&heading.goal);
    if heading.leg && way.end != WayEnd::Drop && dx.hypot(dz) <= heading.arrives {
        way.end = WayEnd::Leg;
    }
    if way.ahead().is_empty() && way.end == WayEnd::Leg {
        way.end = WayEnd::Stands;
        if let Some(wander) = mob.wander.as_mut() {
            wander.end_leg();
            let WanderPhase::Paused { ticks_left } = wander.phase else { unreachable!("it has just paused") };
            return (ticks_left.clamp(1, ASK_AGAIN_TICKS), chunks_built, plants_built, hit_cold);
        }
    }
    (ASK_AGAIN_TICKS, chunks_built, plants_built, hit_cold)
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
