//! Real-facets walkability check for an exterior building entrance (landing, steps, and doorway).
//!
//! Kept under `movement::facets` (which permits floating-point conversion for `MorkHabitus` and
//! `MorkPosition`) so `core::world` keeps its `#![deny(clippy::float_arithmetic)]` rule while
//! square placement tests every exterior door and gate against the real faceted stepper.

use super::{Cells, Ground, Limit, Reach, overlaps, step};
use crate::actors::position::MorkPosition;
use crate::content::{Dir, MorkClimbing, MorkFlight, MorkHabitus};
use crate::movement::{ActorState, FULL_INPUT, MorkMovementMode, MoveInput};
use crate::world::coords::{CHUNK_EDGE_METRES, VOXEL_METRES};
use crate::world::map::PlayerWalkBits;

const WALK_TICK_HZ: u32 = 30;
const SETTLE_TICKS: usize = 24;
const WALK_TICKS: usize = 75;
const STUCK_WINDOW: usize = 12;
const INWARD_THRESHOLD_M: f64 = 0.625;
const FLOOR_TOLERANCE_M: f64 = 0.15;
const PROGRESS_EPS_M: f64 = 0.02;

/// One exterior building entrance described in integer world voxel coordinates for
/// [`door_walkable`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DoorWalkTarget {
    /// Inclusive world `[x, z]` of the perimeter opening cells.
    pub opening_min: [i32; 2],
    /// Exclusive world `[x, z]` of the perimeter opening cells.
    pub opening_max: [i32; 2],
    /// World `y` of the building's ground walking floor (one voxel above the top of the slab).
    pub floor_y: i32,
    /// Outward cardinal direction from the opening into natural ground.
    pub outward: Dir,
    /// Number of exterior access strips outward from the opening wall (`2` for landing alone,
    /// up to `8` with steps).
    pub strip_count: i32,
    /// Approximate natural ground `y` just past the last strip, in world voxels.
    pub outside_y: i32,
}

/// Rebuilds the walking [`Reach`] of the player body from its bit-exact [`PlayerWalkBits`].
#[must_use]
pub fn reach_from_walk_bits(bits: PlayerWalkBits) -> Reach {
    let b = bits.0;
    let habitus = MorkHabitus {
        walk_speed: f32::from_bits(b[0]),
        ground_acceleration: f32::from_bits(b[1]),
        air_acceleration: f32::from_bits(b[2]),
        gravity: f32::from_bits(b[3]),
        jump_speed: f32::from_bits(b[4]),
        terminal_speed: f32::from_bits(b[5]),
        step_height: f32::from_bits(b[6]),
        radius: f32::from_bits(b[7]),
        height: f32::from_bits(b[8]),
        eye_height: f32::from_bits(b[9]),
        reach: f32::from_bits(b[10]),
        flight: MorkFlight::default(),
        fly_through: MorkFlight::default(),
        climbing: MorkClimbing::default(),
    };
    Reach::of(&habitus, WALK_TICK_HZ, Limit::walk())
}

const fn dir_yaw(dir: Dir) -> u16 {
    match dir {
        Dir::Pz => 0,
        Dir::Px => 16_384,
        Dir::Nz => 32_768,
        Dir::Nx => 49_152,
    }
}

fn world_metres(pos: &MorkPosition) -> [f64; 3] {
    let chunk_m = f64::from(CHUNK_EDGE_METRES);
    [
        f64::from(pos.chunk[0]) * chunk_m + f64::from(pos.offset[0]),
        f64::from(pos.chunk[1]) * chunk_m + f64::from(pos.offset[1]),
        f64::from(pos.chunk[2]) * chunk_m + f64::from(pos.offset[2]),
    ]
}

fn place_grounded(
    cells: &mut Cells,
    reach: &Reach,
    ground: &impl Ground,
    xz: [f64; 2],
    approx_y_voxel: i32,
    yaw: u16,
) -> Option<ActorState> {
    let min_q = (approx_y_voxel - 3) * 2;
    let max_q = (approx_y_voxel + 5) * 2;
    let mut start_pos = None;
    for q in min_q..=max_q {
        let y = f64::from(q) * 0.25;
        let pos = MorkPosition::at_metres([xz[0], y, xz[1]])?;
        if !overlaps(cells, reach.habitus(), &pos, ground) {
            start_pos = Some(pos);
            break;
        }
    }
    let mut state = ActorState {
        position: start_pos?,
        velocity: [0.0; 3],
        grounded: false,
        yaw,
        pitch: 0,
        mode: MorkMovementMode::Walk,
        grab_pending: false,
        ladder: None,
    };
    let neutral = MoveInput { yaw, ..MoveInput::neutral() };
    for _ in 0..SETTLE_TICKS {
        state = step(cells, reach, &state, neutral, ground, &mut ());
        if state.grounded {
            return Some(state);
        }
    }
    None
}

/// Walks the real player body on `ground` from natural terrain outside `target`, across its steps
/// and landing into the interior room, and then back out onto natural ground.
///
/// Returns `true` only when the player stands cleanly on natural ground outside, enters grounded
/// at the building's floor height, and walks back out past the last strip grounded without
/// stalling or falling.
pub fn door_walkable(cells: &mut Cells, reach: &Reach, ground: &impl Ground, target: &DoorWalkTarget) -> bool {
    let voxel_m = f64::from(VOXEL_METRES);
    let (dx, dz) = target.outward.delta();
    let (fdx, fdz) = (f64::from(dx), f64::from(dz));
    let mid_x = f64::from(target.opening_min[0] + target.opening_max[0]) * 0.25;
    let mid_z = f64::from(target.opening_min[1] + target.opening_max[1]) * 0.25;

    let start_out = f64::from(target.strip_count + 2) * voxel_m;
    let start_xz = [mid_x + fdx * start_out, mid_z + fdz * start_out];
    let in_yaw = dir_yaw(target.outward.opposite());
    let Some(mut state) = place_grounded(cells, reach, ground, start_xz, target.outside_y, in_yaw) else {
        return false;
    };

    let floor_m = f64::from(target.floor_y) * voxel_m;
    let min_y_m = f64::from(target.floor_y.min(target.outside_y) - 4) * voxel_m;
    let along_of = |pos: [f64; 3]| (pos[0] - mid_x) * fdx + (pos[2] - mid_z) * fdz;

    // 1. Walk inward from natural ground into the interior room.
    let in_input = MoveInput { forward: FULL_INPUT, yaw: in_yaw, ..MoveInput::neutral() };
    let mut best_in = along_of(world_metres(&state.position));
    let mut stalled = 0usize;
    let mut entered = false;
    for _ in 0..WALK_TICKS {
        state = step(cells, reach, &state, in_input, ground, &mut ());
        let pos = world_metres(&state.position);
        if pos[1] < min_y_m {
            return false;
        }
        let along = along_of(pos);
        if along <= -INWARD_THRESHOLD_M && state.grounded && (pos[1] - floor_m).abs() <= FLOOR_TOLERANCE_M {
            entered = true;
            break;
        }
        if along < best_in - PROGRESS_EPS_M {
            best_in = along;
            stalled = 0;
        } else {
            stalled += 1;
            if stalled >= STUCK_WINDOW {
                return false;
            }
        }
    }
    if !entered {
        return false;
    }

    // 2. Turn around inside and walk back out past the last step onto natural ground.
    let out_yaw = dir_yaw(target.outward);
    state.velocity = [0.0; 3];
    state.yaw = out_yaw;
    let out_input = MoveInput { forward: FULL_INPUT, yaw: out_yaw, ..MoveInput::neutral() };
    let out_threshold = f64::from(target.strip_count + 1) * voxel_m + 0.20;
    let mut best_out = along_of(world_metres(&state.position));
    stalled = 0;
    for _ in 0..WALK_TICKS {
        state = step(cells, reach, &state, out_input, ground, &mut ());
        let pos = world_metres(&state.position);
        if pos[1] < min_y_m {
            return false;
        }
        let along = along_of(pos);
        if along >= out_threshold && state.grounded {
            return true;
        }
        if along > best_out + PROGRESS_EPS_M {
            best_out = along;
            stalled = 0;
        } else {
            stalled += 1;
            if stalled >= STUCK_WINDOW {
                return false;
            }
        }
    }
    false
}
