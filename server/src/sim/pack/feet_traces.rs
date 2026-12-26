//! On-demand trace exporter for step 3c's drawn-foot measurement and Piece 2's lower-body turn design: writes real
//! server tick traces (3D wall/door voxel boxes preserving Z, player position on crowd32 traces, and per-tick
//! `ActorState`, chasing, and door/spacing flags) to `MORK_FEET_TRACES` (default
//! `/scratch/agent1/mork/moving-zombie/traces`).

use std::path::{Path, PathBuf};

use super::*;

const DEFAULT_DIR: &str = "/scratch/agent1/mork/moving-zombie/traces";

#[allow(clippy::disallowed_methods)] // on-demand ignored exporter; never runs in sim or default test suite
fn output_dir() -> PathBuf {
    PathBuf::from(std::env::var("MORK_FEET_TRACES").unwrap_or_else(|_| DEFAULT_DIR.to_string()))
}

/// Inclusive voxel boxes `[dx_min, dx_max, dy_min, dy_max, dz_min, dz_max]` relative to `[centre.0, floor_y + 1,
/// centre.1]` for `wall_with_a_gap(arena, at, gap)`.
fn wall_boxes_for(at: i32, gap: &std::ops::RangeInclusive<i32>) -> Vec<[i32; 6]> {
    if gap.is_empty() {
        vec![[at - 1, at, 0, 3, -16, 16]]
    } else {
        vec![[at - 1, at, 0, 3, -16, *gap.start() - 1], [at - 1, at, 0, 3, *gap.end() + 1, 16]]
    }
}

struct Recorder {
    name: &'static str,
    kind: &'static str,
    tick_hz: u32,
    wall_boxes: Vec<[i32; 6]>,
    origin: MorkPosition,
    player: Option<ActorHandle>,
    mobs: Vec<ActorHandle>,
    ticks: Vec<serde_json::Value>,
}

impl Recorder {
    fn new(
        name: &'static str,
        kind: &'static str,
        arena: &Arena,
        wall_boxes: Vec<[i32; 6]>,
        player: Option<ActorHandle>,
        mobs: Vec<ActorHandle>,
    ) -> Self {
        let origin = MorkPosition::of_voxel_centre([arena.centre.0, arena.floor_y + 1, arena.centre.1])
            .moved([-VOXEL_METRES / 2.0; 3])
            .expect("origin in world");
        Self {
            name,
            kind,
            tick_hz: arena.shared.options.content.tick_hz,
            wall_boxes,
            origin,
            player,
            mobs,
            ticks: Vec::new(),
        }
    }

    fn record(&mut self, arena: &mut Arena, tick: u64) {
        let actors: Vec<serde_json::Value> = self
            .mobs
            .iter()
            .enumerate()
            .map(|(index, &mob)| {
                let state = arena.sim.actors.get(mob).expect("mob").state;
                let pos = self.origin.to(&state.position);
                let chasing = arena.sim.mobs.get(mob).is_some_and(|m| m.target().is_some());
                let door_bound = arena.sim.navigation.as_ref().is_some_and(|nav| nav.bound(usize::from(mob.id)));
                let holding_door = arena.sim.mobs.door_mut(mob).is_holding();
                let spared = arena.sim.spacing.as_ref().is_some_and(|spacing| spacing.spared(mob.id));
                serde_json::json!({
                    "id": index,
                    "pos": pos,
                    "vel": state.velocity,
                    "yaw": state.yaw,
                    "pitch": state.pitch,
                    "grounded": state.grounded,
                    "mode": state.mode as u32,
                    "chasing": chasing,
                    "door_bound": door_bound,
                    "holding_door": holding_door,
                    "spared": spared,
                })
            })
            .collect();
        let entry = match self.player {
            Some(handle) => {
                let player_pos = self.origin.to(&arena.sim.actors.get(handle).expect("player").state.position);
                serde_json::json!({ "tick": tick, "player": player_pos, "actors": actors })
            }
            None => serde_json::json!({ "tick": tick, "actors": actors }),
        };
        self.ticks.push(entry);
    }

    fn write(&self, dir: &Path) {
        let payload = serde_json::json!({
            "name": self.name,
            "kind": self.kind,
            "tick_hz": self.tick_hz,
            "wall_boxes": self.wall_boxes,
            "mob_count": self.mobs.len(),
            "ticks": self.ticks,
        });
        let path = dir.join(format!("{}.json", self.name));
        let bytes = serde_json::to_string(&payload).expect("serialize trace json");
        std::fs::write(&path, bytes).expect("write trace file");
        println!(
            "exported {}: kind={}, mobs={}, ticks={} -> {}",
            self.name,
            self.kind,
            self.mobs.len(),
            self.ticks.len(),
            path.display()
        );
    }
}

fn export_straight_course(
    dir: &Path,
    name: &'static str,
    kind: &'static str,
    way: Way,
    members: usize,
    limits: (u64, u64),
) {
    let mut recorder = None::<Recorder>;
    let _ = course_recorded(SPACED_STEERER, way, members, 0.0, limits, |arena, at, mobs, tick| {
        let rec = recorder.get_or_insert_with(|| {
            Recorder::new(name, kind, arena, wall_boxes_for(at, &way.gap()), None, mobs.to_vec())
        });
        rec.record(arena, tick);
    });
    recorder.expect("recorded at least one tick").write(dir);
}

fn export_beside_door_pair(dir: &Path) {
    let mut arena = Arena::open_with(|options| {
        options.content.world.nav_work_per_tick = Some(QUICK);
        customize_kinds(
            options,
            [(SPACED_STEERER, |kind: &mut KindContent| {
                kind.hunt.as_mut().expect("it hunts").give_up_s = 60.0;
            })],
        );
    });
    let at = boundary_offset(&arena);
    let (west_face, east_face) = ((voxels(at) - 1.5) * VOXEL_METRES, (voxels(at) + 0.5) * VOXEL_METRES);
    let player = arena.add_player(0, east_face + 1.5, -1.5);
    arena.settle();
    wall_with_a_gap(&mut arena, at, GAP);
    let place = arena.sim.actors.get(player).expect("player").state.position;
    let mobs: Vec<ActorHandle> = [1.4, 2.05].map(|south| arena.add_mob(SPACED_STEERER, west_face - 0.7, south)).into();
    for &mob in &mobs {
        arena.sim.mobs.get_mut(mob).expect("mob").hunt.as_mut().expect("it hunts").target =
            Some(Target { handle: player, last_seen: place, ticks_unseen: 0 });
    }
    let kind_number = arena.sim.actors.get(mobs[0]).expect("mob").kind;
    let radius = arena.shared.options.habitus_table.of(kind_number).expect("habitus").radius;
    let wall = standing_voxel(&arena, [at, 1, 0]);
    let mut rec = Recorder::new("beside_door_pair", "doorway", &arena, wall_boxes_for(at, &GAP), None, mobs.clone());
    let mut through = [false; 2];
    let mut tail = None::<u64>;
    for tick in 1..=LIMIT_TICKS {
        arena.step_tick();
        rec.record(&mut arena, tick);
        for (i, &mob) in mobs.iter().enumerate() {
            let here = arena.sim.actors.get(mob).expect("mob").state.position;
            let [east, _] = relative(&here, &wall);
            through[i] |= east > east_face - voxels(at) * VOXEL_METRES + radius;
        }
        if through == [true; 2] && tick >= *tail.get_or_insert(tick + 30) {
            break;
        }
    }
    rec.write(dir);
}

fn export_opposite_door(dir: &Path, name: &'static str, per_side: usize) {
    let kind_num = test_shared().actors().kind_number(SPACED_STEERER).expect("spaced steerer");
    let habitus = *test_shared().actors().habitus_table().of(kind_num).expect("habitus");
    let half = VOXEL_METRES / 2.0;
    let (west_face, east_face) = (-0.5_f32, 0.5_f32);
    let mut arena = Arena::open_with(|options| {
        customize_kinds(
            options,
            [(SPACED_STEERER, |kind: &mut KindContent| {
                kind.hunt.as_mut().expect("it hunts").give_up_s = 60.0;
            })],
        );
    });
    let west_player = arena.add_player(0, west_face - 4.0 - half, -half);
    let east_player = arena.add_player(1, east_face + 4.0 - half, -half);
    arena.settle();
    let (cx, cz) = arena.centre;
    for vx in -1..=0 {
        for vz in (-12..=12).filter(|vz| !(-1..=0).contains(vz)) {
            for dy in 1..=4 {
                let _ =
                    arena.sim.edit(VoxelPos::new(cx + vx, arena.floor_y + dy, cz + vz), block("stone"), &arena.shared);
            }
        }
    }
    let offsets: &[[f32; 2]] = match per_side {
        1 => &[[0.50, 0.60]],
        4 => &[[0.50, 0.60], [0.50, 1.10], [1.00, 0.60], [1.00, 1.10]],
        _ => unreachable!(),
    };
    let mut mobs: Vec<ActorHandle> = offsets
        .iter()
        .map(|&[dx, z]| spawn_pursuer(&mut arena, east_player, [west_face - habitus.radius - dx, z]))
        .collect();
    mobs.extend(
        offsets.iter().map(|&[dx, z]| spawn_pursuer(&mut arena, west_player, [east_face + habitus.radius + dx, z])),
    );
    let most = MOST_SECONDS_AT_A_DOOR * u64::from(arena.shared.options.content.tick_hz);
    let wall_boxes = vec![[-1, 0, 0, 3, -12, -2], [-1, 0, 0, 3, 1, 12]];
    let mut rec = Recorder::new(name, "doorway", &arena, wall_boxes, None, mobs);
    for tick in 1..=most {
        arena.step_tick();
        rec.record(&mut arena, tick);
    }
    rec.write(dir);
}

fn export_flush_pair(dir: &Path) {
    let mut arena = Arena::open_with(|options| options.content.world.nav_work_per_tick = Some(QUICK));
    let at = boundary_offset(&arena);
    let player = arena.add_player(0, voxels(at + EAST_VOXELS) * VOXEL_METRES, 0.0);
    arena.settle();
    wall_with_a_gap(&mut arena, at, GAP);
    let x = voxels(at) * VOXEL_METRES - 1.75;
    let pair: Vec<_> = [2.1, 2.4].map(|z| arena.add_mob(NAVIGATOR, x, z)).into();
    for &mob in &pair {
        remember_at(&mut arena, mob, player, [at + EAST_VOXELS, 1, 0]);
    }
    let mut rec = Recorder::new("flush_pair", "shove", &arena, wall_boxes_for(at, &GAP), None, pair.clone());
    for tick in 1..=LIMIT_TICKS {
        arena.step_tick();
        rec.record(&mut arena, tick);
        if pair.iter().all(|&mob| arena.sim.mobs.get(mob).expect("mob").target().is_none()) {
            break;
        }
    }
    rec.write(dir);
}

fn export_crowd32(dir: &Path, name: &'static str, walking: bool) {
    let mut recorder = None::<Recorder>;
    let _ = crowd_recorded(0.0, walking, |arena, player, mobs, tick| {
        let rec = recorder
            .get_or_insert_with(|| Recorder::new(name, "shove", arena, Vec::new(), Some(player), mobs.to_vec()));
        rec.record(arena, tick);
    });
    recorder.expect("recorded at least one tick").write(dir);
}

fn export_crowd32_hold_release(dir: &Path) {
    const START_RING_M: f32 = 4.5;
    let mut arena = Arena::open_with(|options| {
        options.content.capacity.actors = options.content.capacity.players + u32::try_from(CROWD).expect("a few");
        customize_kinds(
            options,
            [(SPACED_STEERER, |kind: &mut KindContent| {
                kind.hunt.as_mut().expect("it hunts").give_up_s = 60.0;
                kind.hearing = Some(HearingContent { range_scale: 1.0 });
            })],
        );
    });
    let player = arena.add_player(0, -2.5, 0.0);
    arena.settle();
    let mobs: Vec<ActorHandle> = (0..u8::try_from(CROWD).expect("a few"))
        .map(|n| {
            let angle = std::f32::consts::TAU * f32::from(n) / f32::from(u8::try_from(CROWD).expect("a few"));
            arena.add_mob(SPACED_STEERER, -2.5 + START_RING_M * angle.cos(), START_RING_M * angle.sin())
        })
        .collect();
    for &mob in &mobs {
        remember_at(&mut arena, mob, player, [-5, 1, 0]);
    }
    let kind_number = arena.sim.actors.get(mobs[0]).expect("mob").kind;
    let habitus = *arena.shared.options.habitus_table.of(kind_number).expect("habitus");
    let tick_hz = arena.shared.options.content.tick_hz;
    let middle = arena.standing_at(0.0, 0.0).position;
    let initial_settle = crowd_deadline(START_RING_M, &habitus, tick_hz) + SETTLE_S * u64::from(tick_hz);
    let mut rec = Recorder::new("crowd32_hold_release", "hold_release", &arena, Vec::new(), Some(player), mobs.clone());
    let mut tick = 0_u64;
    for _ in 0..initial_settle + 2 * u64::from(tick_hz) {
        arena.step_tick();
        tick += 1;
        if tick > initial_settle {
            rec.record(&mut arena, tick);
        }
    }
    while middle.to(&arena.sim.actors.get(player).expect("player").state.position)[0] < 2.5 {
        drive(&arena, 0, EAST, FULL_INPUT, None);
        arena.step_tick();
        tick += 1;
        rec.record(&mut arena, tick);
    }
    drive(&arena, 0, EAST, 0, None);
    let prey = arena.sim.actors.get(player).expect("player").state.position;
    let farthest = mobs
        .iter()
        .map(|&mob| distance(&arena.sim.actors.get(mob).expect("mob").state.position, &prey))
        .fold(0.0_f32, f32::max);
    let follow_ticks = crowd_deadline(farthest, &habitus, tick_hz) + (SETTLE_S + 2) * u64::from(tick_hz);
    for _ in 0..follow_ticks {
        arena.step_tick();
        tick += 1;
        rec.record(&mut arena, tick);
    }
    rec.write(dir);
}

#[test]
#[ignore = "trace export, run by name"]
fn export_feet_traces() {
    let dir = output_dir();
    std::fs::create_dir_all(&dir).expect("create trace output dir");
    export_straight_course(&dir, "lone_door", "doorway", Way::Through, 1, (LIMIT_TICKS, 15));
    export_straight_course(&dir, "pack8_door", "doorway", Way::Through, PACK, (LIMIT_TICKS, 15));
    export_beside_door_pair(&dir);
    export_opposite_door(&dir, "opposite_door_1v1", 1);
    export_opposite_door(&dir, "opposite_door_4v4", 4);
    export_straight_course(&dir, "pack8_wall", "shove", Way::Against, PACK, (240, 0));
    export_flush_pair(&dir);
    export_crowd32(&dir, "crowd32_standing", false);
    export_crowd32(&dir, "crowd32_walking", true);
    export_crowd32_hold_release(&dir);
}
