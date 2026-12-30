//! Questions beside the facet step: agreement between `!overlaps_solid && rests` and the next step (on patches,
//! gullies, wedges, and ladder tops), `stand` across slopes/overhangs/gullies/exact-fit cavities/unheld chunks,
//! `fits`, `stepping_mode`, `bears`, `held_to_speeds`, `tried`, `reach_columns`, and `ladder_seen`.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "test coordinates and random samples"
)]

use super::patches::{CALM, ROUGH, Store};
use super::tests::{Rng, ground_of, scale, seed};
use super::walk_tests::{LIMIT, kind, metres, player, position, tan};
use super::*;
use crate::actors::position::MorkPosition;
use crate::content::MorkHabitus;
use crate::movement::{ActorState, Ladders, MorkMovementMode, MoveInput, fastest_across};
use crate::protocol::OFFSET_QUANTUM_METRES;
use crate::world::ChunkPos;
use crate::world::block::{Facing, MORK_SHAPE_LADDER_FIRST};
use crate::world::coords::VOXEL_METRES;

struct Scene {
    ground: Store,
    ladders: Vec<([i32; 3], Facing)>,
}

impl Scene {
    fn new(ground: Store) -> Self {
        Self { ground, ladders: Vec::new() }
    }
}

impl Ground for Scene {
    fn chunk(&self, at: ChunkPos) -> Option<&ChunkGround> {
        self.ground.chunk(at)
    }
}

impl Ladders for Scene {
    fn ladder(&self, voxel: [i32; 3]) -> Option<Facing> {
        self.ladders.iter().find(|(at, _)| *at == voxel).map(|&(_, facing)| facing)
    }
}

fn facing(turns: u8) -> Facing {
    Facing::of_shape(MORK_SHAPE_LADDER_FIRST + turns).expect("ladder facing")
}

/// Checks the step-question agreement invariant: a body told clear and borne stays at the exact same position in the
/// next neutral `step_actor` tick, grounded with zero velocity.
fn assert_stays_if_clear_and_borne(
    cells: &mut Cells,
    reach: &Reach,
    pos: MorkPosition,
    scene: &Scene,
    label: &str,
) -> bool {
    let habitus = reach.habitus();
    let clear = !overlaps_solid(cells, habitus, &pos, scene);
    let borne = clear && rests(cells, reach, &pos, scene);
    assert_eq!(cells.outside(), 0, "{label}: read outside reach");
    if !borne {
        return false;
    }
    let state = ActorState { position: pos, grounded: true, ..ActorState::default() };
    let next = step_actor(cells, reach, &state, MoveInput::neutral(), scene).state;
    assert_eq!(cells.outside(), 0, "{label}: step read outside reach");
    assert_eq!(next.position, state.position, "{label}: clear and borne body moved from {state:?} to {next:?}");
    assert!(
        next.grounded && next.velocity.iter().all(|&v| v.abs() < 1e-6),
        "{label}: lost footing or gained speed: {next:?}"
    );
    true
}

/// Checks random settled bodies in 5°/49° gullies (between 60° walls) and a 35°/60° wedge.
fn check_gullies_and_wedges(cells: &mut Cells, reach: &Reach, r: &mut Rng) -> u32 {
    let habitus = reach.habitus();
    let wall = tan(60.0);
    let mut checked = 0_u32;
    for crease_deg in [5.0_f64, 49.0] {
        let crease = tan(crease_deg);
        let gully =
            Scene::new(ground_of([-1; 3], [2; 3], |[x, y, z]| 2.0 + (x - 4.0) * crease + (z - 4.0).abs() * wall - y));
        let mut gully_checked = 0_u32;
        for _ in 0..12 * scale() {
            let x = 2.0 + r.to(200) as f32 / 100.0;
            let z = 1.85 + r.to(30) as f32 / 100.0;
            let start_y = 1.0 + (x - 2.0) * crease as f32 + ((z - 2.0).abs() + habitus.radius) * wall as f32 + 0.6;
            let start = position([x, start_y, z]);
            assert!(!overlaps_solid(cells, habitus, &start, &gully), "gully drop must start clear");
            let mut s = ActorState { position: start, ..ActorState::default() };
            for _ in 0..60 {
                s = step_actor(cells, reach, &s, MoveInput::neutral(), &gully).state;
                if s.grounded {
                    break;
                }
            }
            if s.grounded {
                assert!(assert_stays_if_clear_and_borne(cells, reach, s.position, &gully, "gully"));
                gully_checked += 1;
                checked += 1;
            }
        }
        assert!(gully_checked > 0, "no settled bodies in {crease_deg}° gully");
    }

    let wedge = Scene::new(ground_of([-1; 3], [2; 3], |[x, y, _]| {
        (2.0 + (4.0 - x) * tan(35.0) - y).max(2.0 + (x - 4.0) * wall - y)
    }));
    let mut wedge_checked = 0_u32;
    for _ in 0..12 * scale() {
        let x = 1.5 + r.to(100) as f32 / 100.0;
        let z = 1.0 + r.to(400) as f32 / 100.0;
        let start = position([x, 4.0, z]);
        assert!(!overlaps_solid(cells, habitus, &start, &wedge), "wedge drop must start clear");
        let mut s = ActorState { position: start, ..ActorState::default() };
        for _ in 0..60 {
            s = step_actor(cells, reach, &s, MoveInput::neutral(), &wedge).state;
            if s.grounded {
                break;
            }
        }
        if s.grounded {
            assert!(assert_stays_if_clear_and_borne(cells, reach, s.position, &wedge, "wedge"));
            wedge_checked += 1;
            checked += 1;
        }
    }
    assert!(wedge_checked > 0, "no settled bodies in wedge");
    checked
}

/// Random bodies told "clear and borne" across rough/calm patches (unedited and strewn), gullies between 60° walls
/// (5° and 49° creases), wedges, and ladder run tops all stay where they are in the next step; bodies told unborne
/// on steep slopes or in air do not stay grounded.
#[test]
fn clear_and_borne_bodies_stay_in_the_next_step() {
    let habitus = player();
    let reach = walks_on_facets("player", &habitus, 30, LIMIT).expect("player");
    let mut cells = Box::new(Cells::new(LIMIT));
    let mut r = Rng(seed(51));
    let mut checked = 0_u32;

    // 1. Rough and calm patches (both untouched and strewn with cubes/holes).
    for patch in [&ROUGH, &CALM] {
        for strewn in [false, true] {
            let scene = Scene::new(patch.store(strewn));
            let [ox, oy, oz] = patch.origin.map(|c| c as f32 * VOXEL_METRES);
            let mut found = 0_i32;
            let goal = 15 * scale();
            for _ in 0..goal * 6 {
                if found >= goal {
                    break;
                }
                let vx = patch.origin[0] + 16 + r.to(32);
                let vz = patch.origin[2] + 16 + r.to(32);
                let y_range = patch.origin[1]..patch.origin[1] + patch.height;
                if let Some(stood) = stand(&mut cells, &reach, vx, vz, y_range, &scene) {
                    assert!(assert_stays_if_clear_and_borne(&mut cells, &reach, stood.position, &scene, "patch stand"));
                    found += 1;
                    checked += 1;
                } else {
                    let p = position([
                        ox + 8.0 + r.to(160) as f32 / 10.0,
                        oy + r.to(patch.height * 10) as f32 / 10.0 * VOXEL_METRES,
                        oz + 8.0 + r.to(160) as f32 / 10.0,
                    ]);
                    if assert_stays_if_clear_and_borne(&mut cells, &reach, p, &scene, "patch random") {
                        found += 1;
                        checked += 1;
                    }
                }
            }
            assert!(found > 0, "found no clear+borne bodies on patch (strewn={strewn})");
        }
    }

    // 2-3. Gullies between 60° walls (5° and 49° creases) and 35°/60° wedges.
    checked += check_gullies_and_wedges(&mut cells, &reach, &mut r);

    // 4. Ladder run top over open air: clear and borne via `rests`, stays put in `step_actor`.
    let mut over_air = Scene::new(ground_of([-1; 3], [2; 3], |[_, y, _]| -8.0 - y));
    for row in 2..=5 {
        over_air.ladders.push(([4, row, 4], facing(0)));
    }
    let on_ladder_top = position([2.25, 3.0, 2.25]);
    assert!(assert_stays_if_clear_and_borne(&mut cells, &reach, on_ladder_top, &over_air, "ladder top"));
    checked += 1;

    // 5. Contrast: unborne body on a 60° steep wall reports `!rests` and slides down on the next step.
    let wall = tan(60.0);
    let steep = Scene::new(ground_of([-1; 3], [2; 3], |[x, y, _]| 4.0 + (x - 4.0) * wall - y));
    let on_steep = position([2.0, 2.0 + habitus.radius * wall as f32 + 0.001, 2.0]);
    assert!(!overlaps_solid(&mut cells, &habitus, &on_steep, &steep));
    assert!(!rests(&mut cells, &reach, &on_steep, &steep), "60° wall must not bear");
    let slid = step_actor(
        &mut cells,
        &reach,
        &ActorState { position: on_steep, grounded: true, ..ActorState::default() },
        MoveInput::neutral(),
        &steep,
    )
    .state;
    assert!(
        !slid.grounded && metres(&slid)[1] < metres(&ActorState { position: on_steep, ..ActorState::default() })[1]
    );
    assert!(checked > 60);
}

/// `stand` finds the highest clear bearing place in a column on flat ground (including right at `y_voxels.start`),
/// 45° slopes, overhangs, exact-fit 0-spare cavities, gullies, wedges, and negative chunks; refuses 60° steep ground,
/// steep gullies, unheld chunks, and insufficient headroom; and every returned state stays put in `step_actor`.
#[test]
fn stand_finds_highest_bearing_clear_place_and_agrees_with_step() {
    let habitus = player();
    let reach = walks_on_facets("player", &habitus, 30, LIMIT).expect("player");
    let mut cells = Box::new(Cells::new(LIMIT));

    let verify_stand = |cells: &mut Cells, scene: &Scene, x: i32, z: i32, range: std::ops::Range<i32>, label: &str| {
        let stood = stand(cells, &reach, x, z, range, scene).unwrap_or_else(|| panic!("{label}: expected Some"));
        assert!(stood.grounded, "{label}: grounded");
        assert!(assert_stays_if_clear_and_borne(cells, &reach, stood.position, scene, label));
        stood
    };

    // 1. Flat ground at y = 0, with `y_voxels.start == 0` (floor lies right at `low_y`).
    let flat = Scene::new(ground_of([-1; 3], [2; 3], |[_, y, _]| -y));
    let on_zero = verify_stand(&mut cells, &flat, 4, 4, 0..10, "flat at y_start=0");
    assert!(metres(&on_zero)[1].abs() < 1e-4, "stood at y=0: {on_zero:?}");
    // Negative chunk column works identically.
    let on_neg = verify_stand(&mut cells, &flat, -5, -7, -2..10, "flat in negative chunk");
    assert!((MorkPosition::default().to(&on_neg.position)[1]).abs() < 1e-4);

    // 2. 45° bearing slope stands; 60° steep slope returns None.
    let slope45 = Scene::new(ground_of([-1; 3], [2; 3], |[x, y, _]| 4.0 + (x - 4.0) * tan(45.0) - y));
    let s45 = verify_stand(&mut cells, &slope45, 4, 4, 0..12, "45° slope");
    assert!(metres(&s45)[1] > 2.0 && metres(&s45)[1] < 2.6, "stood on 45° slope: {s45:?}");

    let slope60 = Scene::new(ground_of([-1; 3], [2; 3], |[x, y, _]| 4.0 + (x - 4.0) * tan(60.0) - y));
    assert_eq!(stand(&mut cells, &reach, 4, 4, 0..12, &slope60), None, "60° slope must return None");

    // 3. Overhang / low roof with clear cavity underneath: stands on floor under the overhang when y_voxels caps
    //    below the roof top, and stands on top of the roof when y_voxels includes the roof top.
    let mut cave = Scene::new(ground_of([-1; 3], [2; 3], |[_, y, _]| 2.0 - y));
    for x in 2..=6 {
        for z in 2..=6 {
            cave.ground.set_mark([x, 6, z], Some(Mark::Whole)); // roof slab at y = 3.0..3.5 m (2.0 m headroom over y=1.0)
        }
    }
    let on_roof = verify_stand(&mut cells, &cave, 4, 4, 0..14, "overhang roof top");
    assert!((metres(&on_roof)[1] - 3.5).abs() < 1e-4, "highest is on roof top 3.5 m: {on_roof:?}");
    let under_roof = verify_stand(&mut cells, &cave, 4, 4, 0..7, "under overhang");
    assert!((metres(&under_roof)[1] - 1.0).abs() < 1e-4, "stands under roof at 1.0 m: {under_roof:?}");

    // 4. Exact-fit cavity with ZERO spare units (`C - F == body.height`)!
    //    Body height = 1.8 m -> rounded to `body.height` grid units; put floor at y = 0 and ceiling at exactly
    //    `height` above it (using a custom habitus with height = 2.0 m = 4 exact voxels and cubes at y = 4).
    let exact_h = MorkHabitus { height: 2.0, eye_height: 1.8, ..habitus };
    let exact_reach = walks_on_facets("exact_2m", &exact_h, 30, LIMIT).expect("exact_2m");
    let mut tight = Scene::new(ground_of([-1; 3], [2; 3], |[_, y, _]| -y));
    for x in 2..=6 {
        for z in 2..=6 {
            tight.ground.set_mark([x, 4, z], Some(Mark::Whole)); // ceiling bottom at y = 2.0 m exact!
        }
    }
    let exact_stood = stand(&mut cells, &exact_reach, 4, 4, 0..5, &tight).expect("0-spare cavity must stand");
    assert!(metres(&exact_stood)[1].abs() < 1e-4);
    assert!(!overlaps_solid(&mut cells, &exact_h, &exact_stood.position, &tight));
    assert!(rests(&mut cells, &exact_reach, &exact_stood.position, &tight));
    // Shrink cavity by 1 voxel (ceiling at y = 1.5 m < 2.0 m): refuses!
    for x in 2..=6 {
        for z in 2..=6 {
            tight.ground.set_mark([x, 3, z], Some(Mark::Whole));
        }
    }
    assert_eq!(stand(&mut cells, &exact_reach, 4, 4, 0..4, &tight), None, "too-low cavity returns None");

    // 5. Gullies along the cell diagonal `x = z` (column `(4, 4)` sits centred on the crease): 10° gully between
    //    60° steep walls stands; 55° steep gully returns None.
    let s60 = tan(60.0) / std::f64::consts::SQRT_2;
    let c10 = tan(10.0) / std::f64::consts::SQRT_2;
    let gentle_gully =
        Scene::new(ground_of([-1; 3], [2; 3], |[x, y, z]| 2.0 + (x + z - 8.0) * c10 + (x - z).abs() * s60 - y));
    let _ = verify_stand(&mut cells, &gentle_gully, 4, 4, 0..16, "gentle gully");
    let c55 = tan(55.0) / std::f64::consts::SQRT_2;
    let steep_gully =
        Scene::new(ground_of([-1; 3], [2; 3], |[x, y, z]| 2.0 + (x + z - 8.0) * c55 + (x - z).abs() * s60 - y));
    assert_eq!(stand(&mut cells, &reach, 4, 4, 0..16, &steep_gully), None, "55° gully must return None");

    // 6. Unheld chunk returns None (never spawns standing on an unheld chunk border).
    let partial = Scene::new(ground_of([0; 3], [1; 3], |[_, y, _]| -10.0 - y)); // open chunk 0, unheld below y=0
    assert_eq!(stand(&mut cells, &reach, 4, 4, 0..10, &partial), None, "unheld chunk below must not bear");
}

/// `fits`, `stepping_mode`, `bears`, `held_to_speeds`, `tried`, `reach_columns`, and `ladder_seen`.
#[test]
fn mode_size_bearing_and_helper_questions() {
    let base = player();
    let reach = walks_on_facets("player", &base, 30, LIMIT).expect("player");
    let mut cells = Box::new(Cells::new(LIMIT));

    // 1. `fits`: crouch vs standing under a low 1.5 m facet roof (floor at y = -0.5 m, roof at y = +1.0 m).
    let roof = Scene::new(ground_of([-1; 3], [2; 3], |[_, y, _]| (-1.0 - y).max(0.5 * (y - 2.0))));
    let crouch = MorkHabitus { height: 1.2, eye_height: 1.0, ..base };
    let at_roof_floor = position([2.0, -0.5, 2.0]);
    assert!(fits(&mut cells, &crouch, &at_roof_floor, &roof), "crouch fits under 1.5 m roof");
    assert!(!fits(&mut cells, &base, &at_roof_floor, &roof), "standing does not fit under 1.5 m roof");
    let open = Scene::new(ground_of([-1; 3], [2; 3], |[_, y, _]| -y));
    let at_floor = position([2.0, 0.0, 2.0]);
    assert!(fits(&mut cells, &base, &at_floor, &open), "standing fits in open");

    // 2. `stepping_mode`: FlyThrough held while overlapping solid facet, released when clear; Climb held on Walk,
    //    released on Fly/FlyThrough; kind without fly_through is never held.
    let buried = ActorState {
        position: position([2.0, -0.5, 2.0]),
        mode: MorkMovementMode::FlyThrough,
        ..ActorState::default()
    };
    assert_eq!(stepping_mode(&mut cells, &base, &buried, MorkMovementMode::Walk, &open), MorkMovementMode::FlyThrough);
    assert_eq!(stepping_mode(&mut cells, &base, &buried, MorkMovementMode::Fly, &open), MorkMovementMode::FlyThrough);
    let clear = ActorState { position: at_floor, mode: MorkMovementMode::FlyThrough, ..ActorState::default() };
    assert_eq!(stepping_mode(&mut cells, &base, &clear, MorkMovementMode::Walk, &open), MorkMovementMode::Walk);
    let zombie = kind("zombie_1");
    assert_eq!(stepping_mode(&mut cells, &zombie, &buried, MorkMovementMode::Walk, &open), MorkMovementMode::Walk);

    let climber = ActorState { mode: MorkMovementMode::Climb, ladder: Some(facing(0)), ..clear };
    assert_eq!(stepping_mode(&mut cells, &base, &climber, MorkMovementMode::Walk, &open), MorkMovementMode::Climb);
    assert_eq!(stepping_mode(&mut cells, &base, &climber, MorkMovementMode::Fly, &open), MorkMovementMode::Fly);
    assert_eq!(
        stepping_mode(&mut cells, &base, &climber, MorkMovementMode::FlyThrough, &open),
        MorkMovementMode::FlyThrough
    );

    // 3. `bears`: walk on bearing vs steep ground, ladder held vs lost, flying kind vs non-flying kind.
    assert!(bears(&mut cells, &reach, &ActorState { position: at_floor, ..ActorState::default() }, &open));
    let air_walk = ActorState { position: position([2.0, 2.0, 2.0]), ..ActorState::default() };
    assert!(!bears(&mut cells, &reach, &air_walk, &open));
    assert!(bears(&mut cells, &reach, &ActorState { mode: MorkMovementMode::Fly, ..air_walk }, &open));
    assert!(bears(&mut cells, &reach, &ActorState { mode: MorkMovementMode::FlyThrough, ..air_walk }, &open));
    let z_reach = walks_on_facets("zombie_1", &zombie, 30, LIMIT).expect("zombie");
    assert!(!bears(&mut cells, &z_reach, &ActorState { mode: MorkMovementMode::Fly, ..air_walk }, &open));

    let mut with_ladder = Scene::new(ground_of([-1; 3], [2; 3], |[_, y, _]| -y));
    for row in 1..=6 {
        with_ladder.ladders.push(([4, row, 4], facing(0)));
    }
    let on_ladder = ActorState {
        position: position([2.25, 2.0, 2.5 - base.radius]),
        mode: MorkMovementMode::Climb,
        ladder: Some(facing(0)),
        ..ActorState::default()
    };
    assert!(bears(&mut cells, &reach, &on_ladder, &with_ladder), "climber on intact ladder is borne");
    assert!(!bears(&mut cells, &reach, &on_ladder, &open), "climber whose ladder was removed in mid-air is not borne");

    // 4. `held_to_speeds`: preserves sideways slide speed up to `terminal_speed / 2`, clamps beyond.
    let slide_v = (base.terminal_speed / 2.0).max(fastest_across(&base));
    let kept = held_to_speeds(&base, [slide_v, -base.terminal_speed, -slide_v]);
    assert!((kept[0] - slide_v).abs() < 1e-5 && (kept[2] + slide_v).abs() < 1e-5);
    let clamped = held_to_speeds(&base, [99.0, 99.0, -99.0]);
    assert!(
        clamped[0] <= slide_v + 1e-5 && clamped[2] >= -slide_v - 1e-5 && clamped[1] <= base.fly_through.climb_speed
    );

    // 5. `tried`: matches walking velocity clamped to reach bounds.
    let walk_in = MoveInput { forward: 127, yaw: 16_384, ..MoveInput::neutral() };
    let v_tried = tried(&reach, &ActorState { position: at_floor, grounded: true, ..ActorState::default() }, walk_in);
    assert!(v_tried[0] > 0.0 && v_tried[0] <= base.walk_speed + 1e-5 && v_tried[1] <= 0.0);

    // 6. `reach_columns`: exact open-box (no skin) column counts.
    for (radius, want) in [(0.25_f32, 0), (0.30, 1), (0.75, 1), (0.76, 2)] {
        let h = MorkHabitus { radius, ..base };
        assert_eq!(reach_columns(&h), want, "radius {radius}");
    }

    // 7. `ladder_seen`: corner tie-break by yaw, wire-quantization slack, non-climber refusal.
    let mut corner = Scene::new(ground_of([-1; 3], [2; 3], |[_, y, _]| -y));
    corner.ladders.push(([4, 4, 4], facing(0))); // +z at (4,4,4), yaw 0
    corner.ladders.push(([4, 4, 3], facing(1))); // +x at (4,4,3), yaw 16384
    let at_corner = ActorState {
        position: position([2.25, 2.0, 2.0]),
        mode: MorkMovementMode::Climb,
        yaw: 15_000,
        ..ActorState::default()
    };
    assert_eq!(ladder_seen(&base, &at_corner, &corner), Some(facing(1)), "picks facing nearest yaw");
    assert_eq!(ladder_seen(&base, &ActorState { yaw: 1_000, ..at_corner }, &corner), Some(facing(0)));
    assert_eq!(ladder_seen(&zombie, &at_corner, &corner), None, "non-climber sees none");
    assert_eq!(ladder_seen(&base, &ActorState { mode: MorkMovementMode::Walk, ..at_corner }, &corner), None);
    // Wire-quantization slack: half a quantum above top of rung row 4 (y = 2.5 m) still sees it; full quantum does not.
    let near_top = ActorState {
        position: position([2.25, 2.5 + OFFSET_QUANTUM_METRES * 0.4, 2.2]),
        mode: MorkMovementMode::Climb,
        ..ActorState::default()
    };
    let past_top = ActorState { position: position([2.25, 2.5 + OFFSET_QUANTUM_METRES, 2.2]), ..near_top };
    assert_eq!(ladder_seen(&base, &near_top, &corner), Some(facing(0)), "within half wire quantum");
    assert_eq!(ladder_seen(&base, &past_top, &corner), None, "past wire quantum");
}
