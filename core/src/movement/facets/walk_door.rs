//! Test-only real-facets walkability verifier for exterior building entrances.
//!
//! Building placement itself decides entrances purely in whole numbers (`core/src/world/ground.rs`,
//! `D-276Z5EFVMZJ73CIW`). This helper runs only under `#[cfg(test)]` to verify that a real player
//! body walks cleanly in and out of every outer door admitted by the whole-number rule.

use super::{Cells, Ground, Reach, overlaps, step};
use crate::actors::position::MorkPosition;
use crate::content::Dir;
use crate::movement::{ActorState, FULL_INPUT, MorkMovementMode, MoveInput};
use crate::world::coords::{CHUNK_EDGE_METRES, VOXEL_METRES};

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
    /// Number of exterior access strips outward from the opening wall (the landing's alone,
    /// or up to `6` more with steps).
    pub strip_count: i32,
    /// Approximate natural ground `y` just past the last strip, in world voxels.
    pub outside_y: i32,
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
        changing: 0,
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

/// Whether a body walks straight from `from` to `to`, world `[x, z]` in metres that lie along one axis, and comes to
/// it on its feet. It is put down on what it stands on nearest over `from_y`, a world voxel's.
pub fn walks_straight(
    cells: &mut Cells,
    reach: &Reach,
    ground: &impl Ground,
    from: [f64; 2],
    from_y: i32,
    to: [f64; 2],
) -> Result<f64, String> {
    let way = [to[0] - from[0], to[1] - from[1]];
    let far = way[0].hypot(way[1]);
    let dir = [Dir::Px, Dir::Nx, Dir::Pz, Dir::Nz]
        .into_iter()
        .find(|dir| (way[0] - f64::from(dir.delta().0) * far).hypot(way[1] - f64::from(dir.delta().1) * far) < 1e-6)
        .expect("a way along an axis");
    let yaw = dir_yaw(dir);
    let mut state = place_grounded(cells, reach, ground, from, from_y, yaw).ok_or("it finds no footing")?;
    let input = MoveInput { forward: FULL_INPUT, yaw, ..MoveInput::neutral() };
    for _ in 0..2 * WALK_TICKS {
        state = step(cells, reach, &state, input, ground, &mut ());
        let [x, y, z] = world_metres(&state.position);
        let gone = [x - from[0], z - from[1]];
        if gone[0].hypot(gone[1]) >= far && state.grounded {
            return Ok(y);
        }
    }
    Err(format!("it is held at {:?}", world_metres(&state.position)))
}
