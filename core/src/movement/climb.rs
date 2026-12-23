//! Climbing: how an actor takes hold of a ladder, is held to its run, moves along it and lets go. It belongs to
//! `movement::step` and is part of the one deterministic step, so that a client's replay of its own player climbs
//! where the server's step did: the replay starts from the body's exact state, which the server tells its own player
//! (`protocol::ExactBody`), so that both decide every capture and every support check from the same numbers.
//!
//! A body whose habitus has no climbing part never takes hold of a ladder, whatever its input says; that one rule
//! is what makes a ladder the same for players and mobs.

use std::ops::RangeInclusive;

use super::{
    Action, ActorState, Collider, FULL_INPUT, Ladders, MorkMovementMode, MoveInput, SKIN, Solids, X, Y, Z, approach,
    floor_layer, heading_sin_cos, layer_start, placed,
};
use crate::content::{MorkClimbing, MorkHabitus};
use crate::protocol::OFFSET_QUANTUM_METRES;
use crate::world::block::Facing;

/// How a tick of a body that holds a ladder ended.
pub(super) enum Outcome {
    /// The state after the tick, climbing or, at a run's top or foot, walking.
    Climbing(ActorState),
    /// The body let go of the ladder, and moves as a walker does from this state.
    Released(ActorState),
}

/// What a tick's ladder actions made of an actor, before it moves: it holds a ladder it has taken or is still
/// holding, or it does not.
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

/// The state of `state` after the tick's ladder actions, before it moves.
pub(super) fn enter<S: Solids + Ladders>(
    habitus: &MorkHabitus,
    dt: f32,
    collider: &Collider<'_, S>,
    state: &ActorState,
    input: MoveInput,
) -> Entered {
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
    if let Some(facing) = state.ladder {
        if !input.jump {
            return Entered::unchanged(state);
        }
        // A jump takes off from the run that still holds the body, and is a plain let-go where none does. Where
        // the climb ends on this tick, at the top the body is walking off, it ends first.
        let held = held_run(collider, habitus.radius, part, &state, facing, false);
        return Entered::unchanged(match held {
            Some(grip) if ends_here(collider, part, dt, &grip, facing, &state, input.forward) => state,
            Some(_) => jump_off(habitus, &state, facing),
            None => let_go(&state),
        });
    }
    if state.mode != MorkMovementMode::Walk {
        return Entered::unchanged(ActorState { grab_pending: false, ..state });
    }
    // A grab that found nothing waits for a ladder for as long as its key is held, and ends on the first tick it is not.
    let pending = state.grab_pending && input.grabbing;
    let grabbing = pending || input.action == Action::Grab;
    state.grab_pending = pending;
    if !grabbing {
        return Entered::unchanged(state);
    }
    match capture(habitus, part, collider, &state, input) {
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
    velocity[Y] = habitus.jump_speed;
    ActorState { velocity, ..let_go(state) }
}

/// The facing of the ladder the actor takes hold of, if it looks at a panel within the reach of its eyes whose voxel
/// is within the part's reach of the box and which belongs to the run that holds the box. The run is read from
/// where the box stands and nothing else carries it from tick to tick, so a panel of another run, one the box would
/// not be held to, is not taken hold of.
fn capture<S: Solids + Ladders>(
    habitus: &MorkHabitus,
    part: &MorkClimbing,
    collider: &Collider<'_, S>,
    state: &ActorState,
    input: MoveInput,
) -> Option<Facing> {
    let feet = state.position.offset;
    let eyes = [feet[X], feet[Y] + habitus.eye_height, feet[Z]];
    let (sin_yaw, cos_yaw) = heading_sin_cos(input.yaw);
    let (sin_pitch, cos_pitch) = heading_sin_cos(input.pitch.cast_unsigned());
    let look = [sin_yaw * cos_pitch, sin_pitch, cos_yaw * cos_pitch];
    let (facing, at) = collider.panel_along(eyes, look, habitus.reach)?;
    collider.within_reach(feet, at, part.reach).then_some(())?;
    let grip = collider.grip(feet, part.reach, facing, FLOAT_ERROR_METRES)?;
    collider.in_run(&grip, facing, at).then_some(facing)
}

/// What a step's arithmetic can be off by in a body's offset, which sits within a chunk: far above the spacing of an
/// f32 there (under 5e-7 m) and far below a skin. A stop a skin from a face is judged to within it.
const FLOAT_ERROR_METRES: f32 = 1.0e-5;
/// What an onlooker's told offset can be off its actor's by: half the grid the wire rounds offsets to.
const TOLD_ROUNDING_METRES: f32 = OFFSET_QUANTUM_METRES / 2.0;

/// How far from its line a held body may stand, and still be on it: more than the float's error in where a pull
/// leaves it.
const ON_THE_LINE_METRES: f32 = 2.0 * SKIN;

/// One tick of a body in `Climb`: pulled onto the hold line, then up or down the run by the forward key, and let go
/// where the run gives it no support.
pub(super) fn hold<S: Solids + Ladders>(
    habitus: &MorkHabitus,
    dt: f32,
    entered: &Entered,
    input: MoveInput,
    collider: &Collider<'_, S>,
) -> Outcome {
    let state = &entered.state;
    let part = habitus.climbing().expect("`enter` lets go of a body with no climbing part");
    let facing = state.ladder.expect("`enter` lets go of a climber that holds no ladder");
    let Some(grip) = held_run(collider, habitus.radius, part, state, facing, entered.taken) else {
        return Outcome::Released(let_go(state));
    };
    // Decided before any move, standing where the support was judged.
    if ends_here(collider, part, dt, &grip, facing, state, input.forward) {
        return Outcome::Climbing(stood(state, input, state.position.offset));
    }
    let targets = grip.pull_targets(habitus.radius, facing);
    let (mut position, mut velocity) = (state.position.offset, state.velocity);
    for (axis, target) in targets {
        let gap = target - position[axis];
        let wanted = (gap / dt).clamp(-part.speed, part.speed);
        velocity[axis] = approach(velocity[axis], wanted, part.acceleration * dt);
        let by = velocity[axis] * dt;
        let arrives = if gap >= 0.0 { by >= gap } else { by <= gap };
        if collider.slide(&mut position, axis, if arrives { gap } else { by }) || arrives {
            velocity[axis] = 0.0;
        }
    }
    let top = run_top(collider, part, dt, &grip, facing);
    let foot = layer_start(collider.run_end(&grip, facing, -1, rows_read(part, dt))) + SKIN;
    let wanted = f32::from(input.forward) / f32::from(FULL_INPUT) * part.climb_speed;
    velocity[Y] = approach(velocity[Y], wanted, part.acceleration * dt);
    let rise = velocity[Y] * dt;
    if rise > 0.0 {
        let room = (top - position[Y]).max(0.0);
        if collider.slide(&mut position, Y, rise.min(room)) || rise >= room {
            velocity[Y] = 0.0;
        }
    } else if rise < 0.0 {
        let before = position[Y];
        let ground = collider.slide(&mut position, Y, rise);
        if ground || position[Y] < foot {
            velocity[Y] = 0.0;
        }
        if position[Y] < foot {
            // A body that started the tick under the foot is under it by a skin at most, and is set up to it.
            position[Y] = if before < foot { collider.set_back(position, Y, before, foot) } else { foot };
        }
    }
    Outcome::Climbing(placed(state, input, collider.carried(position), velocity, false))
}

/// The run of `facing` that holds the body of `state` in `Climb`: the one it is on, or
/// the one it is on its way to. A body is on a run where it stands at the run's depth line and its box overlaps
/// the width of the run's row, which a run whose width changes keeps; it is on its way to one while it has just taken hold, or
/// moves toward the line of the run it would be pulled to along every axis it is off that line. A body that is
/// neither has lost the run it was held to, and the nearest other run is not the one it holds.
fn held_run<S: Solids + Ladders>(
    collider: &Collider<'_, S>,
    radius: f32,
    part: &MorkClimbing,
    state: &ActorState,
    facing: Facing,
    taken: bool,
) -> Option<Grip> {
    let feet = state.position.offset;
    let grip = collider.grip(feet, part.reach, facing, FLOAT_ERROR_METRES)?;
    let speeds = state.velocity;
    let targets = grip.pull_targets(radius, facing);
    let off_the_line = |&(axis, target): &(usize, f32)| (target - feet[axis]).abs() > ON_THE_LINE_METRES;
    let (low, high) = (layer_start(*grip.across.start()), layer_start(*grip.across.end() + 1));
    let side = feet[targets[1].0];
    let on_the_run = !off_the_line(&targets[0]) && side + radius >= low && side - radius <= high;
    let on_its_way = targets
        .iter()
        .filter(|&target| off_the_line(target))
        .all(|&(axis, target)| speeds[axis] * (target - feet[axis]) > 0.0);
    (taken || on_the_run || on_its_way).then_some(grip)
}

/// The facing of the ladder a climber of `habitus` told as `state` holds, read from the voxels for an onlooker who
/// is not told it (`movement::ladder_seen`): of the runs that hold its feet within reach, the one facing
/// nearest the way it looks, as a body at a corner between two runs turns to the one it looks at.
pub(super) fn seen<S: Solids + Ladders>(habitus: &MorkHabitus, state: &ActorState, solids: &S) -> Option<Facing> {
    let part = habitus.climbing().filter(|_| state.mode == MorkMovementMode::Climb)?;
    let collider = Collider::of(habitus, state.position.chunk, solids);
    let feet = state.position.offset;
    Facing::all()
        .filter(|&facing| collider.grip(feet, part.reach, facing, TOLD_ROUNDING_METRES).is_some())
        .min_by_key(|facing| facing.yaw().wrapping_sub(state.yaw).cast_signed().unsigned_abs())
}

/// How many rows the fastest move can reach, so that the run is read no further than it matters and not by how fast
/// the body happens to be going.
#[allow(clippy::cast_possible_truncation)] // a speed within the habitus' bounds, over a tick
pub(crate) fn rows_read(part: &MorkClimbing, dt: f32) -> i32 {
    (part.climb_speed * dt / super::VOXEL_METRES).ceil() as i32 + 1
}

/// Where the run ends above: the height a body's feet stop at.
fn run_top<S: Solids + Ladders>(
    collider: &Collider<'_, S>,
    part: &MorkClimbing,
    dt: f32,
    grip: &Grip,
    facing: Facing,
) -> f32 {
    layer_start(collider.run_end(grip, facing, 1, rows_read(part, dt)) + 1) + SKIN
}

/// Whether the climb ends where the body is, with `forward` held: going up, at the run's top where the
/// top bears it; going down, wherever solid ground bears it, at the run's foot or on a ledge higher up, so that a run
/// is never climbed down into what stands under the body. Not by the run's top going down: a body that took hold from
/// the top, to climb down, is not at the end of a descent.
fn ends_here<S: Solids + Ladders>(
    collider: &Collider<'_, S>,
    part: &MorkClimbing,
    dt: f32,
    grip: &Grip,
    facing: Facing,
    state: &ActorState,
    forward: i8,
) -> bool {
    let feet = state.position.offset;
    (forward > 0 && feet[Y] + FLOAT_ERROR_METRES >= run_top(collider, part, dt, grip, facing) && collider.rests(feet))
        || (forward < 0 && collider.on_solid(feet))
}

/// The state of a climber that steps off its ladder onto what is under its feet: walking, standing.
fn stood(state: &ActorState, input: MoveInput, position: [f32; 3]) -> ActorState {
    ActorState { mode: MorkMovementMode::Walk, ladder: None, ..placed(state, input, position, [0.0; 3], true) }
}

/// The run of ladder a body holds, as the voxel layers in the collider's frame that its rungs are read in.
struct Grip {
    /// The row of voxels, from the floor up, that the run is read at.
    row: i32,
    /// The layer along the facing's axis the ladder's voxels are in.
    depth: i32,
    /// The layers across, along the other horizontal axis, the run is wide.
    across: RangeInclusive<i32>,
}

impl Grip {
    /// Where the climber is pulled to, by axis: the box's wall-side face at the panel, and the run's middle across.
    fn pull_targets(&self, radius: f32, facing: Facing) -> [(usize, f32); 2] {
        let (axis, toward_positive) = facing.direction();
        let panel = layer_start(self.depth + i32::from(toward_positive));
        let hold = if toward_positive { panel - radius } else { panel + radius };
        let middle = f32::midpoint(layer_start(*self.across.start()), layer_start(*self.across.end() + 1));
        [(axis, hold), (across_axis(axis), middle)]
    }
}

/// The horizontal axis a facing along `axis` is across.
const fn across_axis(axis: usize) -> usize {
    if axis == X { Z } else { X }
}

impl<S: Solids + Ladders> Collider<'_, S> {
    /// The voxel of the frame in the world's coordinates.
    fn in_world(&self, local: [i32; 3]) -> [i32; 3] {
        std::array::from_fn(|axis| self.origin[axis].wrapping_add(local[axis]))
    }

    /// Whether the voxel at the layers (`axis`, `across`, `row`) is a rung of a ladder of `facing`.
    fn rung(&self, facing: Facing, depth: i32, across: i32, row: i32) -> bool {
        let (axis, _) = facing.direction();
        let mut local = [0; 3];
        (local[axis], local[across_axis(axis)], local[Y]) = (depth, across, row);
        self.solids.ladder(self.in_world(local)) == Some(facing)
    }

    /// The first panel the ray from `eyes` along `look` crosses within `reach` metres, before any solid voxel, with
    /// the voxel it is on. A panel is crossed where the ray points toward its wall and meets the wall's plane within
    /// the voxel's square, so that a graze of the voxel's side crosses nothing; starting inside the voxel counts when
    /// the ray then crosses its panel.
    fn panel_along(&self, eyes: [f32; 3], look: [f32; 3], reach: f32) -> Option<(Facing, [i32; 3])> {
        let mut voxel = eyes.map(floor_layer);
        // How far along the ray the next voxel face across each axis is, and how far apart the faces are.
        let (mut next, mut apart, mut step) = ([f32::INFINITY; 3], [f32::INFINITY; 3], [0; 3]);
        for axis in [X, Y, Z] {
            let along = look[axis];
            if along != 0.0 {
                let within = eyes[axis] - layer_start(voxel[axis]);
                let ahead = if along > 0.0 { super::VOXEL_METRES - within } else { within };
                (next[axis], apart[axis], step[axis]) =
                    (ahead / along.abs(), super::VOXEL_METRES / along.abs(), if along > 0.0 { 1 } else { -1 });
            }
        }
        loop {
            let world = self.in_world(voxel);
            if self.solids.solid(world) {
                return None;
            }
            if let Some(facing) = self.solids.ladder(world)
                && panel_crossed(facing, voxel, eyes, look, reach)
            {
                return Some((facing, voxel));
            }
            let axis = [X, Y, Z].into_iter().min_by(|&a, &b| next[a].total_cmp(&next[b])).expect("three axes");
            if next[axis] > reach {
                return None;
            }
            voxel[axis] = voxel[axis].wrapping_add(step[axis]);
            next[axis] += apart[axis];
        }
    }

    /// Whether the voxel at `at` is within `reach` metres of the box standing at `feet`, as the box grown by it
    /// touches the voxel.
    fn within_reach(&self, feet: [f32; 3], at: [i32; 3], reach: f32) -> bool {
        [X, Y, Z].into_iter().all(|axis| {
            let (below, above) = self.reach(axis);
            layer_start(at[axis] + 1) >= feet[axis] - below - reach
                && layer_start(at[axis]) <= feet[axis] + above + reach
        })
    }

    /// The run of `facing` that a box standing at `feet` is held to, if one supports it: the rungs, within `reach`
    /// of the box, in the row of the feet; and where the feet's row has none, the row below, only where its top
    /// bears the feet as a floor does, a skin and `slack` above its face (feet that rest on a floor sit a skin above
    /// it, so a rule that read below the feet would find the floor under a ladder's first rung and not the rung).
    /// The slack is the float's error for a body whose state is exact, and for one an onlooker is told, as rounded to
    /// the wire's grid, the rounding.
    fn grip(&self, feet: [f32; 3], reach: f32, facing: Facing, slack: f32) -> Option<Grip> {
        let row = floor_layer(feet[Y]);
        let resting = feet[Y] - layer_start(row) <= SKIN + slack;
        self.run_at(feet, reach, facing, row)
            .or_else(|| if resting { self.run_at(feet, reach, facing, row - 1) } else { None })
    }

    /// The run of rungs in `row` nearest the box standing at `feet`, within `reach` of it: the voxel nearest its
    /// middle, with the contiguous rungs beside it across, as far as the reach reads.
    fn run_at(&self, feet: [f32; 3], reach: f32, facing: Facing, row: i32) -> Option<Grip> {
        let (axis, _) = facing.direction();
        let across = across_axis(axis);
        let span = |along: usize| {
            floor_layer(feet[along] - self.radius - reach)..=floor_layer(feet[along] + self.radius + reach)
        };
        let (depths, widths) = (span(axis), span(across));
        let middle = |layer: i32| layer_start(layer) + super::VOXEL_METRES / 2.0;
        let distance = |(depth, width): (i32, i32)| {
            let (along, sideways) = (middle(depth) - feet[axis], middle(width) - feet[across]);
            along * along + sideways * sideways
        };
        let (depth, width) = depths
            .flat_map(|depth| widths.clone().map(move |width| (depth, width)))
            .filter(|&(depth, width)| self.rung(facing, depth, width, row))
            .min_by(|&a, &b| distance(a).total_cmp(&distance(b)))?;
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

    /// Whether solid ground bears a box standing at `feet`, within a skin of it.
    fn on_solid(&self, feet: [f32; 3]) -> bool {
        self.slide(&mut { feet }, Y, -3.0 * SKIN)
    }

    /// Whether a box standing at `feet` rests on something: the ground, or the top of a run, within a skin of it.
    fn rests(&self, feet: [f32; 3]) -> bool {
        self.fall(&mut { feet }, -3.0 * SKIN)
    }

    /// Whether the voxel at `at` is a rung of the run `grip` holds: in its column and its width, and joined to its
    /// row by rungs.
    fn in_run(&self, grip: &Grip, facing: Facing, at: [i32; 3]) -> bool {
        let (axis, _) = facing.direction();
        let up = at[Y] - grip.row;
        grip.depth == at[axis]
            && grip.across.contains(&at[across_axis(axis)])
            && (up == 0 || self.run_end(grip, facing, up.signum(), up.abs()) == at[Y])
    }

    /// The farthest row of the run from its grip's, `direction` 1 up or -1 down, within `rows` of it, where a row
    /// is the run's while any voxel of the grip's width has a rung in it.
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

/// Whether the ray from `eyes` along `look` crosses the panel of the ladder voxel `at`, facing `facing`, within
/// `reach` metres: the panel lies on the voxel's face toward the wall, and the ray must point toward the wall and
/// meet that plane within the face's square.
fn panel_crossed(facing: Facing, at: [i32; 3], eyes: [f32; 3], look: [f32; 3], reach: f32) -> bool {
    let (axis, toward_positive) = facing.direction();
    let toward_wall = if toward_positive { look[axis] } else { -look[axis] };
    if toward_wall <= 0.0 {
        return false;
    }
    let plane = layer_start(at[axis] + i32::from(toward_positive));
    let along = (plane - eyes[axis]) / look[axis];
    along >= 0.0
        && along <= reach
        && [X, Y, Z].into_iter().filter(|&other| other != axis).all(|other| {
            (layer_start(at[other])..=layer_start(at[other] + 1)).contains(&(eyes[other] + look[other] * along))
        })
}

#[cfg(test)]
mod tests;
