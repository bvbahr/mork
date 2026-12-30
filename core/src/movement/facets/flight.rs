//! Flight and fly-through (noclip) on faceted ground: `MorkMovementMode::Fly` moves along x, z and y over the facet
//! sweeps (with ladder run tops bearing descents) and is never grounded; `MorkMovementMode::FlyThrough` moves in whole
//! grid units with no ground reads and clamps only to the world's `MIN_Y..MAX_Y`.

use super::climb::RunTops;
use super::reach::{Reach, Tick, units};
use super::step::{CHUNK, Gathering, Walker, feet_of, position_of, stays};
use super::{Axis, BodyBox, Cells, Ground, METRE, VOXEL};
use crate::actors::position::MorkPosition;
use crate::content::MorkFlight;
use crate::movement::{ActorState, FULL_INPUT, Ladders, MoveInput, heading_sin_cos};
use crate::world::coords::{MAX_Y, MIN_Y};

/// Moves `value` toward `target` by at most `by`.
fn approach(value: f32, target: f32, by: f32) -> f32 {
    if value < target { (value + by).min(target) } else { (value - by).max(target) }
}

/// The velocity a flier of `flight` takes on toward what `input` asks over `dt` seconds: bit-for-bit the arithmetic
/// of `movement::flying`.
fn flying(flight: &MorkFlight, dt: f32, state: &ActorState, input: MoveInput) -> [f32; 3] {
    let full = f32::from(FULL_INPUT);
    let (forward, strafe) = (f32::from(input.forward) / full, f32::from(input.strafe) / full);
    let strength = (forward * forward + strafe * strafe).sqrt().max(1.0);
    let (sin, cos) = heading_sin_cos(input.yaw);
    let speed = flight.speed / strength;
    let [x, z] = [(sin * forward + cos * strafe) * speed, (cos * forward - sin * strafe) * speed];
    let climb = (f32::from(u8::from(input.jump)) - f32::from(u8::from(input.descend))) * flight.climb_speed;
    let by = flight.acceleration * dt;
    let [vx, vy, vz] = state.velocity;
    [approach(vx, x, by), approach(vy, climb, by), approach(vz, z, by)]
}

/// One tick of an actor flying over faceted ground: collides along x, z, then y through the same sweeps as walking,
/// stops downward sweeps on ladder run tops as main does, and is never grounded.
pub(super) fn fly<G: Ground + Ladders>(
    cells: &mut Cells,
    how: &mut impl Gathering,
    reach: &Reach,
    part: &MorkFlight,
    state: &ActorState,
    input: MoveInput,
    ground: &G,
) -> ActorState {
    let mut velocity = flying(part, reach.dt, state, input);
    reach.hold_air(&mut velocity);
    let habitus = &reach.habitus;
    let body = BodyBox::new(habitus.radius, habitus.height).at(feet_of(&state.position));
    let way = [units(velocity[0], reach.dt), units(velocity[2], reach.dt)];
    let rise = units(velocity[1], reach.dt);
    let bounds = reach.bounds(&body, Tick { way, rise, grounded: false, apex: 0 });
    if !how.gather(cells, ground, state.position.chunk, bounds) {
        return stays(state, input);
    }
    let tops = RunTops::new(state.position.chunk, ground);
    let mut watch = ();
    let mut walker = Walker::with_tops(cells, &mut watch, body, tops);
    for (axis, idx, by) in [(Axis::X, 0, way[0]), (Axis::Z, 2, way[1]), (Axis::Y, 1, rise)] {
        if walker.go(axis, by).met.is_some() {
            velocity[idx] = 0.0;
        }
    }
    ActorState {
        position: position_of(state.position.chunk, walker.feet()),
        velocity,
        grounded: false,
        yaw: input.yaw,
        pitch: input.pitch,
        ..*state
    }
}

/// One tick of an actor flying through solid ground: moves in whole grid units with zero ground reads, clamped only
/// to the world's `MIN_Y..MAX_Y`, and is never grounded.
#[allow(clippy::cast_precision_loss, reason = "offset within a chunk is at most 2^23 units, exact in f32")]
pub(super) fn fly_through(reach: &Reach, part: &MorkFlight, state: &ActorState, input: MoveInput) -> ActorState {
    let mut velocity = flying(part, reach.dt, state, input);
    reach.hold_air(&mut velocity);
    let feet = feet_of(&state.position);
    let by = velocity.map(|v| units(v, reach.dt));

    let body = BodyBox::new(reach.habitus.radius, reach.habitus.height);
    let chunk_span = i64::from(CHUNK);
    let lowest = i64::from(MIN_Y) * i64::from(VOXEL);
    let highest = i64::from(MAX_Y) * i64::from(VOXEL) - i64::from(body.height);
    let world_y = i64::from(state.position.chunk[1]) * chunk_span + i64::from(feet[1]) + i64::from(by[1]);
    let clamped_y = world_y.clamp(lowest, highest);
    if clamped_y != world_y {
        velocity[1] = 0.0;
    }

    let Some(chunk_x) = state.position.chunk[0].checked_add((feet[0] + by[0]).div_euclid(CHUNK)) else {
        return stays(state, input);
    };
    let Some(chunk_z) = state.position.chunk[2].checked_add((feet[2] + by[2]).div_euclid(CHUNK)) else {
        return stays(state, input);
    };
    let Ok(chunk_y) = i32::try_from(clamped_y.div_euclid(chunk_span)) else {
        return stays(state, input);
    };
    let position = MorkPosition {
        chunk: [chunk_x, chunk_y, chunk_z],
        offset: [
            (feet[0] + by[0]).rem_euclid(CHUNK) as f32 / METRE as f32,
            clamped_y.rem_euclid(chunk_span) as f32 / METRE as f32,
            (feet[2] + by[2]).rem_euclid(CHUNK) as f32 / METRE as f32,
        ],
    };
    ActorState { position, velocity, grounded: false, yaw: input.yaw, pitch: input.pitch, ..*state }
}
