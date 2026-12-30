//! Climbing on faceted ground: taking hold of a ladder along a ray against natural facets and cubes, staying held to
//! its run, moving along it over the facet sweeps, and letting go or stepping off onto what bears the body. The rules
//! of play stay `movement::climb`'s; only what blocks the ray and stops the body comes from the facet collider, with
//! no skin.

use std::ops::RangeInclusive;

use super::chunk::ChunkGround;
use super::ray::{Walk, chunk_of};
use super::reach::{Reach, Tick, eye_units, reach_units, units};
use super::step::{Gathering, ROUNDING, Tops, Walker, feet_of, position_of, stays};
use super::{Aabb, Axis, BodyBox, Cells, Face, Ground, METRE, VOXEL};
use crate::content::{MorkClimbing, MorkHabitus};
use crate::movement::{
    Action, ActorState, FULL_INPUT, Ladders, MorkMovementMode, MoveInput, heading_sin_cos, rows_read,
};
use crate::protocol::OFFSET_QUANTUM_METRES;
use crate::world::ChunkPos;
use crate::world::block::Facing;
use crate::world::coords::{EDGE, VOXEL_METRES};

#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "a chunk is a handful of voxels")]
const CHUNK_VOXELS: i32 = EDGE as i32;

/// Half the grid the wire rounds offsets to, in facet grid units (`1 / 8192 m = 128` units): what an onlooker's told
/// offset can be off its actor's by.
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss, reason = "exact power of two")]
const TOLD_ROUNDING: i32 = (OFFSET_QUANTUM_METRES * METRE as f32 / 2.0) as i32;

/// How far from its hold line a climber may stand and still be on it (~2 mm, matching main's `2 * SKIN`).
const ON_THE_LINE: i32 = METRE / 512;

/// Whether the voxel `v` (in voxels from the body's chunk) shares volume with the open box `bounds`.
#[inline]
pub(super) fn voxel_in(v: [i32; 3], bounds: &Aabb) -> bool {
    (0..3).all(|i| (v[i] + 1) * VOXEL > bounds.low[i] && v[i] * VOXEL < bounds.high[i])
}

/// The world voxel coordinates of a chunk's low corner.
fn chunk_origin(chunk: [i32; 3]) -> [i32; 3] {
    chunk.map(|c| c.wrapping_mul(CHUNK_VOXELS))
}

/// Translates a chunk-local voxel coordinate to world voxel coordinates.
#[inline]
fn in_world(origin: [i32; 3], local: [i32; 3]) -> [i32; 3] {
    std::array::from_fn(|axis| origin[axis].wrapping_add(local[axis]))
}

/// Ladder run tops that bear a body coming down onto them in `Walker` sweeps.
pub(super) struct RunTops<'a, L> {
    origin: [i32; 3],
    ladders: &'a L,
}

impl<L> Clone for RunTops<'_, L> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<L> Copy for RunTops<'_, L> {}

impl<'a, L: Ladders> RunTops<'a, L> {
    pub(super) fn new(chunk: [i32; 3], ladders: &'a L) -> Self {
        Self { origin: chunk_origin(chunk), ladders }
    }

    fn is_run_top(self, local: [i32; 3]) -> bool {
        let world = in_world(self.origin, local);
        let Some(facing) = self.ladders.ladder(world) else {
            return false;
        };
        let above = [world[0], world[1].wrapping_add(1), world[2]];
        self.ladders.ladder(above) != Some(facing)
    }
}

impl<L: Ladders> Tops for RunTops<'_, L> {
    const ACTIVE: bool = true;

    fn stop_down(self, cells: &Cells, body: &Aabb, by: i32, moved: i32) -> Option<i32> {
        let min_top_y = (body.low[1] + moved).max(body.low[1] + by + 1);
        if min_top_y > body.low[1] {
            return None;
        }
        let y_high = body.low[1].div_euclid(VOXEL) - 1;
        let y_low = (min_top_y - 1).div_euclid(VOXEL);
        if y_low > y_high {
            return None;
        }
        let low = [body.low[0].div_euclid(VOXEL), body.low[2].div_euclid(VOXEL)];
        let high = [(body.high[0] - 1).div_euclid(VOXEL), (body.high[2] - 1).div_euclid(VOXEL)];
        let within = cells.within;
        for vy in (y_low..=y_high).rev() {
            let top_y = (vy + 1) * VOXEL;
            for vz in low[1]..=high[1] {
                for vx in low[0]..=high[0] {
                    if !voxel_in([vx, vy, vz], &within) || !voxel_in([vx, vy + 1, vz], &within) {
                        cells.outside.set(cells.outside.get().saturating_add(1));
                        continue;
                    }
                    if self.is_run_top([vx, vy, vz]) {
                        return Some(top_y - body.low[1]);
                    }
                }
            }
        }
        None
    }
}

/// How a tick of a body that holds a ladder ended.
pub(super) enum Outcome {
    /// The state after the tick, climbing or, at a run's top or foot, walking.
    Climbing(ActorState),
    /// The body let go of the ladder, and moves as a walker does from this state.
    Released(ActorState),
}

/// What a tick's ladder actions made of an actor, before it moves.
pub(super) struct Entered {
    pub(super) state: ActorState,
    /// Whether the body took hold on this tick, so that it is still to be pulled onto the run's line.
    pub(super) taken: bool,
}

impl Entered {
    const fn unchanged(state: ActorState) -> Self {
        Self { state, taken: false }
    }
}

/// Moves `value` toward `target` by at most `by`.
fn approach(value: f32, target: f32, by: f32) -> f32 {
    if value < target { (value + by).min(target) } else { (value - by).max(target) }
}

/// `mode`, or walking where it is a ladder's.
fn walking_unless(mode: MorkMovementMode) -> MorkMovementMode {
    if mode == MorkMovementMode::Climb { MorkMovementMode::Walk } else { mode }
}

/// A plain release into walking, with no speed, so that the body falls from where it is.
fn let_go(state: &ActorState) -> ActorState {
    ActorState { mode: MorkMovementMode::Walk, ladder: None, grounded: false, velocity: [0.0; 3], ..*state }
}

/// A hop off the ladder: a jump's speed up, and a push away from the wall at the walking speed.
fn jump_off(habitus: &MorkHabitus, state: &ActorState, facing: Facing) -> ActorState {
    let (axis, toward_positive) = facing.direction();
    let mut velocity = [0.0; 3];
    velocity[axis] = if toward_positive { -habitus.walk_speed } else { habitus.walk_speed };
    velocity[1] = habitus.jump_speed;
    ActorState { velocity, ..let_go(state) }
}

/// The state of a climber that steps off its ladder onto what is under its feet: walking, standing.
fn stood(state: &ActorState, input: MoveInput, feet: [i32; 3]) -> ActorState {
    ActorState {
        position: position_of(state.position.chunk, feet),
        velocity: [0.0; 3],
        grounded: true,
        yaw: input.yaw,
        pitch: input.pitch,
        mode: MorkMovementMode::Walk,
        ladder: None,
        ..*state
    }
}

const fn axis_of(index: usize) -> Axis {
    match index {
        0 => Axis::X,
        1 => Axis::Y,
        _ => Axis::Z,
    }
}

const fn across_axis(axis: usize) -> usize {
    if axis == 0 { 2 } else { 0 }
}

/// The run of ladder a body holds, as the voxel layers in the body's chunk frame that its rungs are read in.
struct Grip {
    row: i32,
    depth: i32,
    across: RangeInclusive<i32>,
}

impl Grip {
    /// Where the climber is pulled to, by axis, in grid units from its chunk's low corner: the box's wall-side face
    /// at the panel, and the run's middle across.
    fn pull_targets(&self, radius: i32, facing: Facing) -> [(Axis, i32); 2] {
        let (axis, toward_positive) = facing.direction();
        let panel = (self.depth + i32::from(toward_positive)) * VOXEL;
        let hold = if toward_positive { panel - radius } else { panel + radius };
        let middle = i32::midpoint(*self.across.start() * VOXEL, (*self.across.end() + 1) * VOXEL);
        [(axis_of(axis), hold), (axis_of(across_axis(axis)), middle)]
    }
}

/// Reads ladder voxels in a chunk's frame, counting reads past `bounds` into `cells.outside` when checked.
struct RungReader<'a, L> {
    origin: [i32; 3],
    ladders: &'a L,
    checked: Option<(&'a Cells, Aabb)>,
}

impl<'a, L: Ladders> RungReader<'a, L> {
    fn checked(chunk: [i32; 3], ladders: &'a L, cells: &'a Cells, bounds: Aabb) -> Self {
        Self { origin: chunk_origin(chunk), ladders, checked: Some((cells, bounds)) }
    }

    fn unchecked(chunk: [i32; 3], ladders: &'a L) -> Self {
        Self { origin: chunk_origin(chunk), ladders, checked: None }
    }

    fn rung(&self, facing: Facing, depth: i32, across: i32, row: i32) -> bool {
        let (axis, _) = facing.direction();
        let mut local = [0; 3];
        (local[axis], local[across_axis(axis)], local[1]) = (depth, across, row);
        if let Some((cells, bounds)) = self.checked
            && !voxel_in(local, &bounds)
        {
            cells.outside.set(cells.outside.get().saturating_add(1));
            return false;
        }
        self.ladders.ladder(in_world(self.origin, local)) == Some(facing)
    }

    /// The run of `facing` that a body with `body` is held to, if one supports it.
    fn grip(&self, body: &Aabb, reach_u: i32, facing: Facing, slack: i32) -> Option<Grip> {
        let feet_y = body.low[1];
        let row = feet_y.div_euclid(VOXEL);
        let resting = feet_y - row * VOXEL <= slack;
        self.run_at(body, reach_u, facing, row)
            .or_else(|| if resting { self.run_at(body, reach_u, facing, row - 1) } else { None })
    }

    /// The run of rungs in `row` nearest the body's centre, within `reach_u` of its box.
    fn run_at(&self, body: &Aabb, reach_u: i32, facing: Facing, row: i32) -> Option<Grip> {
        let (axis, _) = facing.direction();
        let across = across_axis(axis);
        let span =
            |a: usize| (body.low[a] - reach_u).div_euclid(VOXEL)..=(body.high[a] + reach_u - 1).div_euclid(VOXEL);
        let (depths, widths) = (span(axis), span(across));
        let centre = [i32::midpoint(body.low[0], body.high[0]), 0, i32::midpoint(body.low[2], body.high[2])];
        let middle = |layer: i32| i64::from(layer) * i64::from(VOXEL) + i64::from(VOXEL / 2);
        let distance = |(depth, width): (i32, i32)| {
            let along = middle(depth) - i64::from(centre[axis]);
            let sideways = middle(width) - i64::from(centre[across]);
            along * along + sideways * sideways
        };
        let (depth, width) = depths
            .flat_map(|depth| widths.clone().map(move |width| (depth, width)))
            .filter(|&(depth, width)| self.rung(facing, depth, width, row))
            .min_by_key(|&pair| distance(pair))?;
        let mut low = width;
        while widths.contains(&(low - 1)) && self.rung(facing, depth, low - 1, row) {
            low -= 1;
        }
        let mut high = width;
        while widths.contains(&(high + 1)) && self.rung(facing, depth, high + 1, row) {
            high += 1;
        }
        Some(Grip { row, depth, across: low..=high })
    }

    /// Whether `at` belongs to the run `grip` holds.
    fn in_run(&self, grip: &Grip, facing: Facing, at: [i32; 3]) -> bool {
        let (axis, _) = facing.direction();
        let up = at[1] - grip.row;
        grip.depth == at[axis]
            && grip.across.contains(&at[across_axis(axis)])
            && (up == 0 || self.run_end(grip, facing, up.signum(), up.abs()) == at[1])
    }

    /// The farthest row of the run from `grip.row`, `direction` 1 up or -1 down, within `rows` of it.
    fn run_end(&self, grip: &Grip, facing: Facing, direction: i32, rows: i32) -> i32 {
        let mut row = grip.row;
        for _ in 0..rows {
            let next = row + direction;
            if !grip.across.clone().any(|width| self.rung(facing, grip.depth, width, next)) {
                break;
            }
            row = next;
        }
        row
    }
}

/// Whether the voxel `at` overlaps the box `body` grown by `reach_u` on every side.
fn within_reach(body: &Aabb, at: [i32; 3], reach_u: i32) -> bool {
    (0..3).all(|axis| (at[axis] + 1) * VOXEL > body.low[axis] - reach_u && at[axis] * VOXEL < body.high[axis] + reach_u)
}

/// The state of `state` after the tick's ladder actions, before it moves.
pub(super) fn enter<G: Ground + Ladders>(
    cells: &mut Cells,
    how: &mut impl Gathering,
    reach: &Reach,
    state: &ActorState,
    input: MoveInput,
    ground: &G,
) -> Entered {
    let habitus = &reach.habitus;
    let mut state = *state;
    let Some(part) = habitus.climbing() else {
        return Entered::unchanged(ActorState {
            mode: walking_unless(state.mode),
            grab_pending: false,
            ladder: None,
            ..state
        });
    };
    let attached = state.mode == MorkMovementMode::Climb && state.ladder.is_some();
    if !attached {
        state.ladder = None;
    }
    if state.mode == MorkMovementMode::Climb && !attached {
        return Entered::unchanged(let_go(&state));
    }
    if input.action == Action::LetGo {
        state.grab_pending = false;
        return Entered::unchanged(if attached { let_go(&state) } else { state });
    }
    let body_box = BodyBox::new(habitus.radius, habitus.height);
    let feet = feet_of(&state.position);
    let body = body_box.at(feet);
    if let Some(facing) = state.ladder {
        if !input.jump {
            return Entered::unchanged(state);
        }
        let Some(rung_bounds) = reach.rung_bounds(&body) else {
            return Entered::unchanged(let_go(&state));
        };
        let reader = RungReader::checked(state.position.chunk, ground, cells, rung_bounds);
        let held = held_run(&reader, part, &body, &state, facing, false);
        return Entered::unchanged(match held {
            Some(grip) => {
                let top = (reader.run_end(&grip, facing, 1, rows_read(part, reach.dt)) + 1) * VOXEL;
                let ends = how.gather(cells, ground, state.position.chunk, Reach::looked(&body))
                    && ends_here(cells, top, &body, state.position.chunk, input.forward, ground);
                if ends { state } else { jump_off(habitus, &state, facing) }
            }
            None => let_go(&state),
        });
    }
    if state.mode != MorkMovementMode::Walk {
        return Entered::unchanged(ActorState { grab_pending: false, ..state });
    }
    let pending = state.grab_pending && input.grabbing;
    let grabbing = pending || input.action == Action::Grab;
    state.grab_pending = pending;
    if !grabbing {
        return Entered::unchanged(state);
    }
    match capture(cells, reach, part, &body, feet, &state, input, ground) {
        Some(facing) => Entered {
            state: ActorState {
                mode: MorkMovementMode::Climb,
                ladder: Some(facing),
                velocity: [0.0; 3],
                grounded: false,
                grab_pending: false,
                ..state
            },
            taken: true,
        },
        None => Entered::unchanged(ActorState { grab_pending: true, ..state }),
    }
}

/// Computes the pull velocity and whole-unit step along `axis` toward `target`, and whether the step arrives on it.
#[allow(clippy::cast_precision_loss, reason = "grid offsets within a few metres of the hold line")]
fn pull_step(part: &MorkClimbing, dt: f32, velocity: &mut f32, at: i32, target: i32) -> (i32, bool) {
    let gap = target - at;
    let gap_m = gap as f32 / METRE as f32;
    let wanted = (gap_m / dt).clamp(-part.speed, part.speed);
    *velocity = approach(*velocity, wanted, part.acceleration * dt);
    let by = units(*velocity, dt);
    let max_pull = units(part.speed, dt);
    let at_wanted = velocity.to_bits() == wanted.to_bits();
    let arrives = match gap.cmp(&0) {
        std::cmp::Ordering::Equal => true,
        std::cmp::Ordering::Greater => by >= gap || (at_wanted && gap <= max_pull),
        std::cmp::Ordering::Less => by <= gap || (at_wanted && -gap <= max_pull),
    };
    (if arrives { gap } else { by }, arrives)
}

/// One tick of a body in `Climb`: pulled onto the hold line, then up or down the run by the forward key, and let go
/// where the run gives it no support.
pub(super) fn hold<G: Ground + Ladders>(
    cells: &mut Cells,
    how: &mut impl Gathering,
    reach: &Reach,
    entered: &Entered,
    input: MoveInput,
    ground: &G,
) -> Outcome {
    let state = &entered.state;
    let (habitus, dt) = (&reach.habitus, reach.dt);
    let part = habitus.climbing().expect("`enter` lets go of a body with no climbing part");
    let facing = state.ladder.expect("`enter` lets go of a climber that holds no ladder");
    let body_box = BodyBox::new(habitus.radius, habitus.height);
    let feet = feet_of(&state.position);
    let body = body_box.at(feet);
    let Some(rung_bounds) = reach.rung_bounds(&body) else {
        return Outcome::Released(let_go(state));
    };
    let reader = RungReader::checked(state.position.chunk, ground, cells, rung_bounds);
    let Some(grip) = held_run(&reader, part, &body, state, facing, entered.taken) else {
        return Outcome::Released(let_go(state));
    };

    let targets = grip.pull_targets(body_box.radius, facing);
    let mut velocity = state.velocity;
    reach.hold_air(&mut velocity);
    let mut pull_by = [0; 2];
    let mut pull_arrives = [false; 2];
    for (i, &(axis, target)) in targets.iter().enumerate() {
        let a = axis as usize;
        (pull_by[i], pull_arrives[i]) = pull_step(part, dt, &mut velocity[a], feet[a], target);
    }

    let rows = rows_read(part, dt);
    let top = (reader.run_end(&grip, facing, 1, rows) + 1) * VOXEL;
    let foot = reader.run_end(&grip, facing, -1, rows) * VOXEL;
    let wanted_y = f32::from(input.forward) / f32::from(FULL_INPUT) * part.climb_speed;
    velocity[1] = approach(velocity[1], wanted_y, part.acceleration * dt);
    let rise = units(velocity[1], dt);
    let climb_by = match rise.cmp(&0) {
        std::cmp::Ordering::Greater => rise.min((top - feet[1]).max(0)),
        std::cmp::Ordering::Less => rise.max(-(feet[1] - foot).max(0)),
        std::cmp::Ordering::Equal => 0,
    };

    let mut way = [0; 2];
    for (i, &(axis, _)) in targets.iter().enumerate() {
        way[usize::from(axis == Axis::Z)] = pull_by[i];
    }
    let bounds = reach.bounds(&body, Tick { way, rise: climb_by, grounded: false, apex: 0 });
    if !how.gather(cells, ground, state.position.chunk, bounds) {
        return Outcome::Climbing(stays(state, input));
    }

    // Decided before any move, standing where the support was judged.
    if ends_here(cells, top, &body, state.position.chunk, input.forward, ground) {
        return Outcome::Climbing(stood(state, input, feet));
    }

    let mut watch = ();
    let mut walker = Walker::new(cells, &mut watch, body);
    for (i, &(axis, _)) in targets.iter().enumerate() {
        let by = pull_by[i];
        let found = walker.go_solid(axis, by);
        if found.moved == by {
            if pull_arrives[i] {
                velocity[axis as usize] = 0.0;
            }
            continue;
        }
        if let Some(face @ Face::Facet(grows)) = found.met
            && grows[1] < 0
            && walker.feet()[1] < top
        {
            let (along, stopped) = walker.climb_pull(axis, by - found.moved, face, top);
            if along != 0 {
                if (pull_arrives[i] && found.moved + along == by) || stopped {
                    velocity[axis as usize] = 0.0;
                }
                continue;
            }
        }
        velocity[axis as usize] = 0.0;
    }
    let climb_by = if climb_by > 0 { climb_by.min((top - walker.feet()[1]).max(0)) } else { climb_by };
    if climb_by != 0 {
        let found = walker.go_solid(Axis::Y, climb_by);
        if found.met.is_some() || climb_by != rise {
            velocity[1] = 0.0;
        }
    } else if rise != 0 {
        velocity[1] = 0.0;
    }

    Outcome::Climbing(ActorState {
        position: position_of(state.position.chunk, walker.feet()),
        velocity,
        grounded: false,
        yaw: input.yaw,
        pitch: input.pitch,
        ..*state
    })
}

/// The run of `facing` that holds the body of `state` in `Climb`: the one it is on, or the one it is on its way to.
#[allow(clippy::cast_precision_loss, reason = "grid offsets within a few metres of the hold line")]
fn held_run<L: Ladders>(
    reader: &RungReader<'_, L>,
    part: &MorkClimbing,
    body: &Aabb,
    state: &ActorState,
    facing: Facing,
    taken: bool,
) -> Option<Grip> {
    let grip = reader.grip(body, reach_units(part.reach), facing, ROUNDING)?;
    let radius = (body.high[0] - body.low[0]) / 2;
    let feet = [i32::midpoint(body.low[0], body.high[0]), body.low[1], i32::midpoint(body.low[2], body.high[2])];
    let targets = grip.pull_targets(radius, facing);
    let off_the_line = |&(axis, target): &(Axis, i32)| (target - feet[axis as usize]).abs() > ON_THE_LINE;
    let (low, high) = (*grip.across.start() * VOXEL, (*grip.across.end() + 1) * VOXEL);
    let side = feet[targets[1].0 as usize];
    let on_the_run = !off_the_line(&targets[0]) && side + radius >= low && side - radius <= high;
    let on_its_way = targets
        .iter()
        .filter(|&target| off_the_line(target))
        .all(|&(axis, target)| state.velocity[axis as usize] * (target - feet[axis as usize]) as f32 > 0.0);
    (taken || on_the_run || on_its_way).then_some(grip)
}

/// Whether the climb ends where the body is, with `forward` held: going up, at the run's top where the top or ground
/// bears it; going down, wherever solid bearing ground bears it. `cells` must already be gathered over at least
/// `Reach::looked(body)`.
fn ends_here<L: Ladders>(cells: &Cells, top: i32, body: &Aabb, chunk: [i32; 3], forward: i8, ladders: &L) -> bool {
    let at_top = forward > 0 && body.low[1] + ROUNDING >= top;
    (at_top && Walker::with_tops(cells, &mut (), *body, RunTops::new(chunk, ladders)).borne())
        || (forward < 0 && Walker::new(cells, &mut (), *body).borne())
}

/// The facing of the ladder an actor of `habitus` told as `state` climbs, read from `ladders` for an onlooker who is
/// told only its mode.
pub(super) fn seen(habitus: &MorkHabitus, state: &ActorState, ladders: &impl Ladders) -> Option<Facing> {
    let part = habitus.climbing().filter(|_| state.mode == MorkMovementMode::Climb)?;
    let body = BodyBox::new(habitus.radius, habitus.height).at(feet_of(&state.position));
    let reader = RungReader::unchecked(state.position.chunk, ladders);
    let reach_u = reach_units(part.reach);
    Facing::all()
        .filter(|&facing| reader.grip(&body, reach_u, facing, TOLD_ROUNDING).is_some())
        .min_by_key(|facing| facing.yaw().wrapping_sub(state.yaw).cast_signed().unsigned_abs())
}

/// The facing of the ladder the actor takes hold of, if its eyes' ray meets a panel within `habitus.reach` before any
/// solid facet or cube, and that voxel is within `part.reach` of the box and in the run holding the box.
#[allow(clippy::too_many_arguments)]
fn capture<G: Ground + Ladders>(
    cells: &Cells,
    reach: &Reach,
    part: &MorkClimbing,
    body: &Aabb,
    feet: [i32; 3],
    state: &ActorState,
    input: MoveInput,
    ground: &G,
) -> Option<Facing> {
    let habitus = &reach.habitus;
    let ray_bounds = reach.ray_bounds(body)?;
    let rung_bounds = reach.rung_bounds(body)?;
    let (facing, at) = panel_along(cells, habitus, state.position.chunk, feet, input, &ray_bounds, ground)?;
    let reach_u = reach_units(part.reach);
    within_reach(body, at, reach_u).then_some(())?;
    let reader = RungReader::checked(state.position.chunk, ground, cells, rung_bounds);
    let grip = reader.grip(body, reach_u, facing, ROUNDING)?;
    reader.in_run(&grip, facing, at).then_some(facing)
}

/// The first ladder panel the eyes' ray crosses within `habitus.reach`, before any solid facet, cube or unheld chunk.
fn panel_along<G: Ground + Ladders>(
    cells: &Cells,
    habitus: &MorkHabitus,
    chunk: [i32; 3],
    feet: [i32; 3],
    input: MoveInput,
    ray_bounds: &Aabb,
    ground: &G,
) -> Option<(Facing, [i32; 3])> {
    if habitus.reach <= 0.0 {
        return None;
    }
    // A power of two of units to a voxel, so that the eyes' place and the reach are exact in voxels.
    let eyes = [feet[0], feet[1] + eye_units(habitus), feet[2]].map(|c| f64::from(c) / f64::from(VOXEL));
    let (sin_yaw, cos_yaw) = heading_sin_cos(input.yaw);
    let (sin_pitch, cos_pitch) = heading_sin_cos(input.pitch.cast_unsigned());
    let look =
        [f64::from(sin_yaw) * f64::from(cos_pitch), f64::from(sin_pitch), f64::from(cos_yaw) * f64::from(cos_pitch)];
    let reach = f64::from(habitus.reach) / f64::from(VOXEL_METRES);
    first_panel(cells, chunk, Walk::new(eyes, look, reach), ray_bounds, ground)
}

/// The first ladder panel that `walk`, told from the low corner of `chunk`, crosses before anything solid.
pub(super) fn first_panel<G: Ground + Ladders>(
    cells: &Cells,
    chunk: [i32; 3],
    mut walk: Walk,
    ray_bounds: &Aabb,
    ground: &G,
) -> Option<(Facing, [i32; 3])> {
    let origin = chunk_origin(chunk);
    let mut cached: Option<(ChunkPos, Option<&ChunkGround>)> = None;
    loop {
        if !voxel_in(walk.voxel, ray_bounds) {
            if walk.is_spent() {
                return None;
            }
            cells.outside.set(cells.outside.get().saturating_add(1));
            return None;
        }
        let stay = walk.stay();
        let (held, in_chunk) = chunk_of(ground, chunk, walk.voxel, &mut cached);
        let solid = held.map(|held| walk.meets(&stay, held, in_chunk, held.mark(in_chunk)));
        let panel = ground
            .ladder(in_world(origin, walk.voxel))
            .and_then(|facing| Some((facing, walk.crosses_side(&stay, facing)?)))
            .filter(|&(_, at)| match solid {
                // What is not held may hide it from the voxel's edge on.
                None => at <= walk.t_enter(),
                Some(solid) => solid.is_none_or(|(solid, _)| at <= solid),
            });
        if let Some((facing, _)) = panel {
            return Some((facing, walk.voxel));
        }
        if !matches!(solid, Some(None)) || !walk.cross(&stay) {
            return None;
        }
    }
}
