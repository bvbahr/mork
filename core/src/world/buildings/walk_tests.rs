//! Real-step traversal and base-pack validation tests for the five `mork.deadvox` building plans.
//!
//! Exercises actual `crate::movement::step` at 30 Hz across doorways (isolated with the open door
//! leaf solid and all other doors/gates shut), gates, stairs, and full ladder+hatch climbs (up,
//! step-off onto solid landing, return, and down) at aligned `[0, 0, 0]` and chunk-seam
//! `[14, 0, 14]` origins for player, upright zombie, and stooping zombie bodies.

use std::collections::{BTreeMap, BTreeSet};

use mork_test_support::wall::Stopwatch;

use super::{CompiledLibrary, ExpandedVariant, PlacedBuilding, VariantKey, enumerate_stretches, pick_from_seed};
use crate::actors::position::MorkPosition;
use crate::content::tests_support::base_shared;
use crate::content::{
    Dir, DoorInstance, GateOpening, LadderRun, MorkHabitus, StairFlight, VariantSummary, validate_all, validate_variant,
};
use crate::movement::{
    Action, ActorState, FULL_INPUT, Ladders, MAX_PITCH, MorkMovementMode, MoveInput, SKIN, Solids, overlaps_solid,
    rests_on, step, step_seconds,
};
use crate::world::block::{AIR, Facing, MorkBlockTable};
use crate::world::coords::VOXEL_METRES;

const TICK_HZ: u32 = 30;

fn dir_yaw(dir: Dir) -> u16 {
    match dir {
        Dir::Pz => 0,
        Dir::Px => 16384,
        Dir::Nz => 32768,
        Dir::Nx => 49152,
    }
}

fn voxel_to_m(v: i32) -> f64 {
    f64::from(v) * f64::from(VOXEL_METRES)
}

fn world_metres(pos: &MorkPosition) -> [f64; 3] {
    [
        f64::from(pos.chunk[0]) * 8.0 + f64::from(pos.offset[0]),
        f64::from(pos.chunk[1]) * 8.0 + f64::from(pos.offset[1]),
        f64::from(pos.chunk[2]) * 8.0 + f64::from(pos.offset[2]),
    ]
}

fn state_at(metres: [f64; 3], yaw: u16) -> ActorState {
    ActorState {
        changing: 0,
        position: MorkPosition::at_metres(metres).expect("valid metres"),
        velocity: [0.0; 3],
        grounded: true,
        yaw,
        pitch: 0,
        mode: MorkMovementMode::Walk,
        grab_pending: false,
        ladder: None,
    }
}

fn mean_xz_metres(origin: [i32; 3], pts: &[(i32, i32)]) -> [f64; 2] {
    let sum_x: i32 = pts.iter().map(|p| p.0).sum();
    let sum_z: i32 = pts.iter().map(|p| p.1).sum();
    let count = f64::from(u32::try_from(pts.len()).expect("short cell list"));
    [
        voxel_to_m(origin[0]) + (f64::from(sum_x) / count + 0.5) * 0.5,
        voxel_to_m(origin[2]) + (f64::from(sum_z) / count + 0.5) * 0.5,
    ]
}

/// World view for isolated traversal testing of one compiled building placed at `pb.origin`.
struct WalkWorld<'a> {
    lib: &'a CompiledLibrary,
    pb: PlacedBuilding,
    storey_height: i32,
    table: &'a MorkBlockTable,
    /// Extra voxels forced solid (closed doors, open leaf of the tested door, closed gates).
    extra_solid: BTreeSet<[i32; 3]>,
}

impl<'a> WalkWorld<'a> {
    fn new(lib: &'a CompiledLibrary, pb: PlacedBuilding, table: &'a MorkBlockTable) -> Self {
        let storey_height = lib.plans[usize::from(pb.plan_idx)].storey_height;
        Self { lib, pb, storey_height, table, extra_solid: BTreeSet::new() }
    }

    fn force_solid_column(&mut self, lx: i32, base_y: i32, height: i32, lz: i32) {
        for dy in 0..height {
            self.extra_solid.insert([self.pb.origin[0] + lx, self.pb.origin[1] + base_y + dy, self.pb.origin[2] + lz]);
        }
    }

    fn shut_all_gates(&mut self, summary: &VariantSummary, skip_idx: Option<usize>) {
        for (idx, gate) in summary.gates.iter().enumerate() {
            if Some(idx) != skip_idx {
                for &(lx, lz) in &gate.cells {
                    self.force_solid_column(lx, gate.storey * self.storey_height, gate.height, lz);
                }
            }
        }
    }

    fn isolate_door(&mut self, summary: &VariantSummary, door_idx: usize) {
        for (idx, door) in summary.doors.iter().enumerate() {
            let cells = if idx == door_idx { &door.leaf } else { &door.cells };
            for &(lx, lz) in cells {
                self.force_solid_column(lx, door.base_y, door.height, lz);
            }
        }
        self.shut_all_gates(summary, None);
    }

    fn isolate_gate(&mut self, summary: &VariantSummary, gate_idx: usize) {
        for door in &summary.doors {
            for &(lx, lz) in &door.cells {
                self.force_solid_column(lx, door.base_y, door.height, lz);
            }
        }
        self.shut_all_gates(summary, Some(gate_idx));
    }

    fn isolate_stair(&mut self, summary: &VariantSummary) {
        for door in &summary.doors {
            for &(lx, lz) in &door.cells {
                self.force_solid_column(lx, door.base_y, door.height, lz);
            }
        }
        self.shut_all_gates(summary, None);
    }

    fn isolate_ladder(&mut self, summary: &VariantSummary) {
        // Keep bulkhead doors open (with open leaves solid) so roof ladders can step onto the roof.
        for door in &summary.doors {
            let cells = if door.on_bulkhead { &door.leaf } else { &door.cells };
            for &(lx, lz) in cells {
                self.force_solid_column(lx, door.base_y, door.height, lz);
            }
        }
        self.shut_all_gates(summary, None);
    }
}

impl Solids for WalkWorld<'_> {
    fn solid(&self, voxel: [i32; 3]) -> bool {
        if self.extra_solid.contains(&voxel) {
            return true;
        }
        if voxel[1] < self.pb.origin[1] {
            return true;
        }
        let col_ground = self.pb.origin[1] - i32::from(self.pb.slab_depth);
        self.lib
            .sample_block(&self.pb, voxel[0], voxel[1], voxel[2], col_ground)
            .is_some_and(|id| id != AIR && self.table.solid(id))
    }
}

impl Ladders for WalkWorld<'_> {
    fn ladder(&self, voxel: [i32; 3]) -> Option<Facing> {
        let col_ground = self.pb.origin[1] - i32::from(self.pb.slab_depth);
        let id = self.lib.sample_block(&self.pb, voxel[0], voxel[1], voxel[2], col_ground)?;
        self.table.ladder(id)
    }
}

#[derive(Default)]
struct WalkStats {
    doors_pass: usize,
    doors_total: usize,
    gates_pass: usize,
    gates_total: usize,
    stairs_pass: usize,
    stairs_total: usize,
    ladders_pass: usize,
    ladders_total: usize,
    failures: Vec<String>,
}

fn try_door_one_way(
    world: &WalkWorld<'_>,
    habitus: &MorkHabitus,
    door: &DoorInstance,
    along_open_dir: bool,
    lateral_offset: f64,
    dt: f32,
) -> Result<(), String> {
    let (ox, oz) = door.open_toward.delta();
    let (hx, hz) = door.hinge_toward.delta();
    let dir = if along_open_dir { door.open_toward } else { door.open_toward.opposite() };
    let sign = if along_open_dir { 1.0 } else { -1.0 };

    let mid_x = voxel_to_m(world.pb.origin[0]) + f64::from(door.cells[0].0 + door.cells[1].0 + 1) * 0.25;
    let mid_z = voxel_to_m(world.pb.origin[2]) + f64::from(door.cells[0].1 + door.cells[1].1 + 1) * 0.25;
    let floor_y = voxel_to_m(world.pb.origin[1] + door.base_y) + f64::from(SKIN);

    let start = [1.00_f64, 0.85, 0.75, 0.65, 0.55].into_iter().find_map(|dist| {
        let candidate = [
            mid_x - sign * f64::from(ox) * dist + f64::from(hx) * lateral_offset,
            floor_y,
            mid_z - sign * f64::from(oz) * dist + f64::from(hz) * lateral_offset,
        ];
        let pos = MorkPosition::at_metres(candidate).expect("pos");
        (!overlaps_solid(habitus, &pos, world) && rests_on(habitus, &pos, world)).then_some(candidate)
    });
    let Some(start) = start else {
        return Err(format!(
            "no valid start on entry side of {} door({:?}) dir={} off={lateral_offset:+.2}",
            door.storey_label,
            door.cells,
            dir.name()
        ));
    };

    let yaw = dir_yaw(dir);
    let mut actor = state_at(start, yaw);
    let input = MoveInput { forward: FULL_INPUT, yaw, ..MoveInput::neutral() };
    let need_proj = 0.25 + f64::from(habitus.radius) + 0.02;
    let mut best_proj = f64::NEG_INFINITY;

    for _ in 0..90 {
        actor = step(habitus, dt, &actor, input, world);
        let pos = world_metres(&actor.position);
        let proj = ((pos[0] - mid_x) * f64::from(ox) + (pos[2] - mid_z) * f64::from(oz)) * sign;
        best_proj = best_proj.max(proj);
        if (pos[1] - floor_y).abs() > 0.35 {
            return Err(format!(
                "changed height ({:.2} vs {floor_y:.2}) at {} door({:?}) dir={} off={lateral_offset:+.2}",
                pos[1],
                door.storey_label,
                door.cells,
                dir.name()
            ));
        }
        if proj >= need_proj {
            return Ok(());
        }
    }
    Err(format!(
        "did not clear {} door({:?}) dir={} off={lateral_offset:+.2}: reached {best_proj:.3} m < need {need_proj:.3} m",
        door.storey_label,
        door.cells,
        dir.name()
    ))
}

fn try_gate_one_way(
    world: &WalkWorld<'_>,
    habitus: &MorkHabitus,
    gate: &GateOpening,
    inward: bool,
    lateral_offset: f64,
    dt: f32,
) -> Result<(), String> {
    let dir = if inward { gate.inward } else { gate.inward.opposite() };
    let (dx, dz) = gate.inward.delta();
    let (px, pz) = Dir::from_index(gate.inward.to_index() + 1).delta();
    let sign = if inward { 1.0 } else { -1.0 };

    let centre = mean_xz_metres(world.pb.origin, &gate.cells);
    let floor_y = voxel_to_m(world.pb.origin[1] + gate.storey * world.storey_height) + f64::from(SKIN);
    let start = [
        centre[0] - sign * f64::from(dx) * 1.25 + f64::from(px) * lateral_offset,
        floor_y,
        centre[1] - sign * f64::from(dz) * 1.25 + f64::from(pz) * lateral_offset,
    ];
    let pos = MorkPosition::at_metres(start).expect("pos");
    if overlaps_solid(habitus, &pos, world) || !rests_on(habitus, &pos, world) {
        return Err(format!("invalid start for gate dir={} off={lateral_offset:+.2}", dir.name()));
    }

    let yaw = dir_yaw(dir);
    let mut actor = state_at(start, yaw);
    let input = MoveInput { forward: FULL_INPUT, yaw, ..MoveInput::neutral() };
    let need_proj = 0.25 + f64::from(habitus.radius) + 0.15;

    for _ in 0..90 {
        actor = step(habitus, dt, &actor, input, world);
        let cur = world_metres(&actor.position);
        let proj = ((cur[0] - centre[0]) * f64::from(dx) + (cur[2] - centre[1]) * f64::from(dz)) * sign;
        if proj >= need_proj && actor.grounded {
            return Ok(());
        }
    }
    Err(format!("did not clear gate dir={} off={lateral_offset:+.2}", dir.name()))
}

fn try_stair_one_way(
    world: &WalkWorld<'_>,
    habitus: &MorkHabitus,
    flight: &StairFlight,
    up: bool,
    lateral_offset: f64,
    dt: f32,
) -> Result<(), String> {
    let h = world.storey_height;
    let (dx, dz) = flight.ascend.delta();
    let (px, pz) = Dir::from_index(flight.ascend.to_index() + 1).delta();

    let low_y = voxel_to_m(world.pb.origin[1] + flight.storey * h) + f64::from(SKIN);
    let high_y = voxel_to_m(world.pb.origin[1] + (flight.storey + 1) * h) + f64::from(SKIN);
    let lower_mid = mean_xz_metres(world.pb.origin, &flight.lower_landing);
    let upper_a = mean_xz_metres(world.pb.origin, &flight.upper_landing_a);
    let upper_b = mean_xz_metres(world.pb.origin, &flight.upper_landing_b);
    let upper_mid = [(upper_a[0] + upper_b[0]) * 0.5, (upper_a[1] + upper_b[1]) * 0.5];

    let (start, dir, target) = if up {
        (
            [
                lower_mid[0] - f64::from(dx) * 0.25 + f64::from(px) * lateral_offset,
                low_y,
                lower_mid[1] - f64::from(dz) * 0.25 + f64::from(pz) * lateral_offset,
            ],
            flight.ascend,
            [upper_mid[0], high_y, upper_mid[1]],
        )
    } else {
        (
            [upper_mid[0] + f64::from(px) * lateral_offset, high_y, upper_mid[1] + f64::from(pz) * lateral_offset],
            flight.ascend.opposite(),
            [lower_mid[0] - f64::from(dx) * 0.25, low_y, lower_mid[1] - f64::from(dz) * 0.25],
        )
    };

    let pos = MorkPosition::at_metres(start).expect("pos");
    if overlaps_solid(habitus, &pos, world) || !rests_on(habitus, &pos, world) {
        return Err(format!("invalid stair start storey={} up={up} off={lateral_offset:+.2}", flight.storey));
    }

    let yaw = dir_yaw(dir);
    let mut actor = state_at(start, yaw);
    let input = MoveInput { forward: FULL_INPUT, yaw, ..MoveInput::neutral() };
    let (tx, tz) = dir.delta();

    for _ in 0..180 {
        actor = step(habitus, dt, &actor, input, world);
        let cur = world_metres(&actor.position);
        let along = (cur[0] - target[0]) * f64::from(tx) + (cur[2] - target[2]) * f64::from(tz);
        if actor.grounded && (cur[1] - target[1]).abs() < 0.05 && along >= -0.25 {
            return Ok(());
        }
    }
    let cur = world_metres(&actor.position);
    Err(format!(
        "stair failed storey={} up={up} off={lateral_offset:+.2}: ended at ({:.2},{:.2},{:.2}) grounded={} vs y={:.2}",
        flight.storey, cur[0], cur[1], cur[2], actor.grounded, target[1]
    ))
}

fn climb_ladder_up(
    world: &WalkWorld<'_>,
    habitus: &MorkHabitus,
    lad: &LadderRun,
    low_y: f64,
    high_y: f64,
    dt: f32,
) -> Result<ActorState, String> {
    let hatch_mid = mean_xz_metres(world.pb.origin, &lad.hatch);
    let yaw_wall = dir_yaw(lad.facing);
    let mut actor = state_at([hatch_mid[0], low_y, hatch_mid[1]], yaw_wall);
    if overlaps_solid(habitus, &actor.position, world) || !rests_on(habitus, &actor.position, world) {
        return Err(format!("ladder storey={} invalid bottom start", lad.storey));
    }

    for tick in 0..200 {
        let input = if actor.mode == MorkMovementMode::Climb {
            MoveInput { forward: FULL_INPUT, yaw: yaw_wall, ..MoveInput::neutral() }
        } else {
            MoveInput {
                forward: FULL_INPUT,
                yaw: yaw_wall,
                action: if tick == 0 { Action::Grab } else { Action::None },
                grabbing: true,
                ..MoveInput::neutral()
            }
        };
        actor = step(habitus, dt, &actor, input, world);
        let cur = world_metres(&actor.position);
        if actor.mode == MorkMovementMode::Walk && actor.grounded && (cur[1] - high_y).abs() < 0.05 {
            return Ok(actor);
        }
    }
    let cur = world_metres(&actor.position);
    Err(format!(
        "ladder UP failed storey={}: ended at ({:.2},{:.2},{:.2}) mode={:?} grounded={} (need y={high_y:.2})",
        lad.storey, cur[0], cur[1], cur[2], actor.mode, actor.grounded
    ))
}

fn step_off_ladder_top(
    world: &WalkWorld<'_>,
    habitus: &MorkHabitus,
    lad: &LadderRun,
    top_state: ActorState,
    top_y_v: i32,
    dt: f32,
) -> Result<(Dir, ActorState), String> {
    let high_y = voxel_to_m(top_y_v) + f64::from(SKIN);
    let opening_world: BTreeSet<(i32, i32)> = lad
        .cells
        .iter()
        .chain(lad.hatch.iter())
        .map(|&(lx, lz)| (world.pb.origin[0] + lx, world.pb.origin[2] + lz))
        .collect();
    let rad = f64::from(habitus.radius);

    for exit_dir in [
        lad.facing.opposite(),
        Dir::from_index(lad.facing.to_index() + 1),
        Dir::from_index(lad.facing.to_index() + 3),
        lad.facing,
    ] {
        let yaw = dir_yaw(exit_dir);
        let mut probe = top_state;
        let input = MoveInput { forward: FULL_INPUT, yaw, ..MoveInput::neutral() };
        for _ in 0..60 {
            probe = step(habitus, dt, &probe, input, world);
            let cur = world_metres(&probe.position);
            if cur[1] < high_y - 0.15 {
                break;
            }
            let lo_x = ((cur[0] - rad) / 0.5).floor() as i32;
            let hi_x = ((cur[0] + rad) / 0.5).floor() as i32;
            let lo_z = ((cur[2] - rad) / 0.5).floor() as i32;
            let hi_z = ((cur[2] + rad) / 0.5).floor() as i32;
            let all_solid_off = (lo_x..=hi_x).all(|cx| {
                (lo_z..=hi_z).all(|cz| !opening_world.contains(&(cx, cz)) && world.solid([cx, top_y_v - 1, cz]))
            });
            if probe.grounded && all_solid_off {
                return Ok((exit_dir, probe));
            }
        }
    }
    let top_pos = world_metres(&top_state.position);
    Err(format!(
        "ladder UP step-off failed storey={} from ({:.2},{:.2},{:.2}): no safe solid upper landing",
        lad.storey, top_pos[0], top_pos[1], top_pos[2]
    ))
}

fn return_and_climb_down(
    world: &WalkWorld<'_>,
    habitus: &MorkHabitus,
    lad: &LadderRun,
    exit_info: (Dir, ActorState, [f64; 3]),
    y_bounds: (i32, f64, f64),
    dt: f32,
) -> Result<(), String> {
    let (exit_dir, landed_state, top_pos) = exit_info;
    let (top_y_v, low_y, high_y) = y_bounds;
    let back_yaw = dir_yaw(exit_dir.opposite());
    let mut actor = ActorState { velocity: [0.0; 3], ..landed_state };

    let mut reached_top = false;
    for _ in 0..80 {
        let cur = world_metres(&actor.position);
        let dist = ((top_pos[0] - cur[0]).powi(2) + (top_pos[2] - cur[2]).powi(2)).sqrt();
        if dist <= 0.12 && (cur[1] - high_y).abs() < 0.05 {
            reached_top = true;
            break;
        }
        actor =
            step(habitus, dt, &actor, MoveInput { forward: FULL_INPUT, yaw: back_yaw, ..MoveInput::neutral() }, world);
        if world_metres(&actor.position)[1] < high_y - 0.15 {
            return Err(format!("ladder DOWN fell into hatch before grabbing storey={}", lad.storey));
        }
    }
    if !reached_top {
        return Err(format!("ladder DOWN could not return to ladder top storey={}", lad.storey));
    }

    actor.velocity = [0.0; 3];
    let cur = world_metres(&actor.position);
    let ladder_mid = mean_xz_metres(world.pb.origin, &lad.cells);
    let (fx, fz) = lad.facing.delta();
    let panel_x = ladder_mid[0] + f64::from(fx) * 0.25;
    let panel_z = ladder_mid[1] + f64::from(fz) * 0.25;
    let rung_y = voxel_to_m(top_y_v - 1) + 0.25;
    let horiz = ((panel_x - cur[0]) * f64::from(fx) + (panel_z - cur[2]) * f64::from(fz)).max(0.05);
    let pitch_rad = (rung_y - (cur[1] + f64::from(habitus.eye_height))).atan2(horiz);
    let pitch_steps = (pitch_rad * (65536.0 / std::f64::consts::TAU)).round() as i32;
    let pitch = pitch_steps.clamp(-i32::from(MAX_PITCH), i32::from(MAX_PITCH)) as i16;
    let yaw_wall = dir_yaw(lad.facing);

    for tick in 0..220 {
        let input = if actor.mode == MorkMovementMode::Climb {
            MoveInput { forward: -FULL_INPUT, yaw: yaw_wall, pitch, ..MoveInput::neutral() }
        } else {
            MoveInput {
                forward: 0,
                yaw: yaw_wall,
                pitch,
                action: if tick == 0 { Action::Grab } else { Action::None },
                grabbing: true,
                ..MoveInput::neutral()
            }
        };
        actor = step(habitus, dt, &actor, input, world);
        let pos = world_metres(&actor.position);
        if actor.mode == MorkMovementMode::Walk && actor.grounded && (pos[1] - low_y).abs() < 0.05 {
            return Ok(());
        }
    }
    let pos = world_metres(&actor.position);
    Err(format!(
        "ladder DOWN failed storey={}: ended at ({:.2},{:.2},{:.2}) mode={:?} grounded={} (need y={low_y:.2})",
        lad.storey, pos[0], pos[1], pos[2], actor.mode, actor.grounded
    ))
}

fn try_ladder_both_ways(world: &WalkWorld<'_>, habitus: &MorkHabitus, lad: &LadderRun, dt: f32) -> Result<(), String> {
    let h = world.storey_height;
    let base_y_v = world.pb.origin[1] + lad.storey * h;
    let top_y_v = world.pb.origin[1] + (lad.storey + 1) * h;
    let low_y = voxel_to_m(base_y_v) + f64::from(SKIN);
    let high_y = voxel_to_m(top_y_v) + f64::from(SKIN);

    let top_state = climb_ladder_up(world, habitus, lad, low_y, high_y, dt)?;
    let top_pos = world_metres(&top_state.position);
    let (exit_dir, landed_state) = step_off_ladder_top(world, habitus, lad, top_state, top_y_v, dt)?;
    return_and_climb_down(world, habitus, lad, (exit_dir, landed_state, top_pos), (top_y_v, low_y, high_y), dt)
}

fn run_variant_walks(
    label: &str,
    lib: &CompiledLibrary,
    pb: PlacedBuilding,
    summary: &VariantSummary,
    table: &MorkBlockTable,
    bodies: &[(&str, MorkHabitus); 3],
    stats: &mut WalkStats,
) {
    let dt = step_seconds(TICK_HZ);
    let origin = pb.origin;

    for (di, door) in summary.doors.iter().enumerate() {
        let mut world = WalkWorld::new(lib, pb, table);
        world.isolate_door(summary, di);
        for (bname, hab) in bodies {
            for along_open in [true, false] {
                for off in [0.0, -0.10, 0.10] {
                    stats.doors_total += 1;
                    match try_door_one_way(&world, hab, door, along_open, off, dt) {
                        Ok(()) => stats.doors_pass += 1,
                        Err(e) => stats.failures.push(format!("{label}@{origin:?} [{bname}] {e}")),
                    }
                }
            }
        }
    }

    for (gi, gate) in summary.gates.iter().enumerate() {
        let mut world = WalkWorld::new(lib, pb, table);
        world.isolate_gate(summary, gi);
        for (bname, hab) in bodies {
            for inward in [true, false] {
                for off in [0.0, -0.50, 0.50] {
                    stats.gates_total += 1;
                    match try_gate_one_way(&world, hab, gate, inward, off, dt) {
                        Ok(()) => stats.gates_pass += 1,
                        Err(e) => stats.failures.push(format!("{label}@{origin:?} [{bname}] {e}")),
                    }
                }
            }
        }
    }

    if !summary.stairs.is_empty() {
        let mut world = WalkWorld::new(lib, pb, table);
        world.isolate_stair(summary);
        for flight in &summary.stairs {
            for (bname, hab) in bodies {
                for up in [true, false] {
                    for off in [0.0, -0.10, 0.10] {
                        stats.stairs_total += 1;
                        match try_stair_one_way(&world, hab, flight, up, off, dt) {
                            Ok(()) => stats.stairs_pass += 1,
                            Err(e) => stats.failures.push(format!("{label}@{origin:?} [{bname}] {e}")),
                        }
                    }
                }
            }
        }
    }

    if !summary.ladders.is_empty() {
        let mut world = WalkWorld::new(lib, pb, table);
        world.isolate_ladder(summary);
        for lad in &summary.ladders {
            stats.ladders_total += 1;
            match try_ladder_both_ways(&world, &bodies[0].1, lad, dt) {
                Ok(()) => stats.ladders_pass += 1,
                Err(e) => stats.failures.push(format!("{label}@{origin:?} [player] {e}")),
            }
        }
    }
}

#[test]
fn base_five_plans_validate_and_match_compiled_sampler() {
    let base = base_shared();
    let buildings = base.buildings();
    let blocks = base.blocks();

    let watch = Stopwatch::start();
    let counts = validate_all(buildings, blocks).expect("all five base plans validate cleanly");
    let took = watch.wall();

    let expected: BTreeMap<String, usize> = [
        ("mork.deadvox:barn".into(), 8),
        ("mork.deadvox:block".into(), 48),
        ("mork.deadvox:house".into(), 144),
        ("mork.deadvox:hut".into(), 8),
        ("mork.deadvox:shop".into(), 16),
    ]
    .into_iter()
    .collect();
    assert_eq!(counts, expected);
    let total_variants: usize = counts.values().sum();
    assert_eq!(total_variants, 224);

    let lib = CompiledLibrary::compile(buildings, blocks);
    assert_eq!(lib.plan_count(), 5);
    eprintln!(
        "base five plans: {total_variants} variants validated in {took}; compiled library {} bytes",
        lib.memory_bytes()
    );

    let origin = [2, 2, 2];
    for (pi, (pname, plan)) in buildings.plans.iter().enumerate() {
        for seed in 0_u64..10 {
            let exp = pick_from_seed(pname, plan, seed, None, blocks).expect("expand base plan");
            let spec = lib.pick_variant(pi, seed, None);
            let pb = lib.place(&spec, origin);
            assert_eq!(exp.out_w, i32::from(pb.out_w));
            assert_eq!(exp.out_d, i32::from(pb.out_d));
            assert_eq!(exp.top_y, i32::from(pb.top_y));
            assert_eq!(exp.roof_max_y, i32::from(pb.roof_max_y));
            assert!(!spec.entrances.is_empty(), "{pname} seed={seed} must expose exterior entrances");

            let bmin = pb.bounds_min();
            let bmax = pb.bounds_max();
            for wy in (bmin[1] - 1)..=(bmax[1] + 1) {
                for wz in (bmin[2] - 1)..=(bmax[2] + 1) {
                    for wx in (bmin[0] - 1)..=(bmax[0] + 1) {
                        let col_ground = origin[1] - i32::from(pb.slab_depth) - ((wx.abs() + wz.abs()) % 5);
                        let got = lib.sample_voxel(&pb, wx, wy, wz, col_ground);
                        let want = exp.voxel_at(wx - origin[0], wy - origin[1], wz - origin[2], col_ground - origin[1]);
                        assert_eq!(
                            got, want,
                            "sample_voxel mismatch on {pname} seed={seed} at ({wx},{wy},{wz}) ground={col_ground}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn real_step_walks_pass_across_five_base_plans() {
    let base = base_shared();
    let buildings = base.buildings();
    let blocks = base.blocks();
    let table = base.table();

    let player = base.actors.player_habitus();
    let zombie_up = base.actors.kinds["mork.bestiary:zombie_1"].habitus;
    let zombie_stoop = MorkHabitus { height: 1.48, eye_height: 1.28, ..zombie_up };
    let bodies =
        [("player(0.6x1.8)", player), ("zombie_up(0.7x1.8)", zombie_up), ("zombie_stoop(0.7x1.48)", zombie_stoop)];

    let walk_cases: [(&str, &str, &str, &str, usize, bool, u8); 14] = [
        ("hut", "mork.deadvox:hut", "single", "timber", 0, false, 0),
        ("hut-mir-t1", "mork.deadvox:hut", "single", "timber", 0, true, 1),
        ("house-loft-8x6", "mork.deadvox:house", "loft", "brick", 0, false, 0),
        ("house-loft-10x6", "mork.deadvox:house", "loft", "timber", 2, true, 3),
        ("house-2st-8x6", "mork.deadvox:house", "two_storey", "brick", 0, false, 0),
        ("house-2st-10x6", "mork.deadvox:house", "two_storey", "brick", 2, true, 1),
        ("barn", "mork.deadvox:barn", "loft", "timber", 0, false, 0),
        ("barn-mir-t2", "mork.deadvox:barn", "loft", "timber", 0, true, 2),
        ("shop", "mork.deadvox:shop", "single", "brick", 0, false, 0),
        ("shop-mir-t3", "mork.deadvox:shop", "single", "concrete", 0, true, 3),
        ("block-3st", "mork.deadvox:block", "three", "concrete", 0, false, 0),
        ("block-4st", "mork.deadvox:block", "four", "concrete", 0, true, 1),
        ("block-5st", "mork.deadvox:block", "five", "brick", 0, false, 0),
        ("block-5st-mir-t2", "mork.deadvox:block", "five", "brick", 0, true, 2),
    ];

    let lib = CompiledLibrary::compile(buildings, blocks);
    let mut stats = WalkStats::default();
    let watch = Stopwatch::start();
    for &(label, pname, layout, look, stretch_idx, mirror_x, turn) in &walk_cases {
        let plan = &buildings.plans[pname];
        let all_stretches = enumerate_stretches(plan);
        let stretches = all_stretches[stretch_idx.min(all_stretches.len() - 1)].clone();
        let repeats: Vec<i32> = stretches.iter().map(|s| s.repeats).collect();
        let plan_idx = lib.plan_index(pname).expect("plan index");
        let layout_idx = plan.layouts.keys().position(|k| k == layout).expect("layout index");
        let look_idx = plan.looks.keys().position(|k| k == look).expect("look index");
        let spec = lib.build_variant(plan_idx, layout_idx, look_idx, &repeats, mirror_x, turn);

        let key =
            VariantKey { plan: pname.into(), layout: layout.into(), look: look.into(), stretches, mirror_x, turn };
        let var = ExpandedVariant::build(key, plan, blocks).expect("expand walk case");
        assert_eq!((i32::from(spec.out_w), i32::from(spec.out_d)), (var.out_w, var.out_d));
        let summary = validate_variant(&var, &buildings.capacities, &table).expect("valid walk case");
        for origin in [[0, 0, 0], [14, 0, 14]] {
            let pb = lib.place(&spec, origin);
            run_variant_walks(label, &lib, pb, &summary, &table, &bodies, &mut stats);
        }
    }
    let took = watch.wall();
    let total = stats.doors_total + stats.gates_total + stats.stairs_total + stats.ladders_total;
    eprintln!(
        "real-step walks ({took}): doors {}/{}, gates {}/{}, stairs {}/{}, ladders {}/{} (total {total})",
        stats.doors_pass,
        stats.doors_total,
        stats.gates_pass,
        stats.gates_total,
        stats.stairs_pass,
        stats.stairs_total,
        stats.ladders_pass,
        stats.ladders_total,
    );

    assert!(stats.failures.is_empty(), "walk failures:\n{}", stats.failures.join("\n"));
    assert_eq!(stats.doors_pass, stats.doors_total);
    assert_eq!(stats.gates_pass, stats.gates_total);
    assert_eq!(stats.stairs_pass, stats.stairs_total);
    assert_eq!(stats.ladders_pass, stats.ladders_total);
    assert_eq!(total, 4448);
}
