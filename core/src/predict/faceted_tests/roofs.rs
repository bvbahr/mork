//! A client on a roof of slants foretells what the server comes to: the walk over the ridge, a jump, and the hole it
//! breaks on the way.

use super::*;
use crate::actors::position::MorkPosition;
use crate::content::tests_support::shaped_blocks;
use crate::world::shape::SolidShape;
use crate::world::voxel::RampMode;

/// The columns of the ridge's two sides meet here, along x.
const RIDGE: i32 = 12;
const ROWS: i32 = 4;
/// The layer the eaves lie in, right over the ground.
const FLOOR: i32 = 8;

/// Flat ground, and a slant, a post and a panel in its palette.
fn flat() -> (FacetScene, [MorkBlockId; 3]) {
    let mut scene = FacetScene::from_height([-1, 0, -1], [3, 2, 2], |_, _| f64::from(FLOOR));
    // The shapes come after the palette that the ground is made of.
    let mut table = scene.table;
    let (shapes, ids) = shaped_blocks();
    let ids = ids.map(|id| {
        let block = MorkBlockId::try_from(table.kinds).expect("a small palette");
        table.blocks[usize::from(block)] = shapes.blocks[usize::from(id)];
        table.kinds += 1;
        block
    });
    table.validate().expect("a palette");
    scene.table = table;
    (scene, ids)
}

/// Flat ground with a gable of slants on it, up along +x to the ridge and down again.
fn roofed() -> (FacetScene, MorkBlockId) {
    let (mut scene, [block, ..]) = flat();
    let laid = |turns| Voxel::new(block, RampMode::Faced(Facing::of_turns(turns).expect("a turn"))).expect("it fits");
    for (row, z) in (0..ROWS).flat_map(|row| (4..20).map(move |z| (row, z))) {
        scene.apply_edit(VoxelPos::new(RIDGE - ROWS + row, FLOOR + row, z), laid(1));
        scene.apply_edit(VoxelPos::new(RIDGE + ROWS - 1 - row, FLOOR + row, z), laid(3));
    }
    (scene, block)
}

#[test]
fn a_client_on_a_roof_foretells_what_the_server_comes_to() {
    let habitus = player_habitus();
    // Past the hole's side, and into a hole of two by two.
    for (label, broken) in [("whole", 0), ("one gone", 1), ("a hole", 4)] {
        for jump in [None, Some(14)] {
            let (scene, slant) = roofed();
            let start = scene.stand_at(&habitus, [2.4, 6.0, 6.0]);
            let mut h = Harness::new(scene, start, habitus, 4, 2);
            let mut pose = start;
            let mut tick = START_TICK;
            // The upper row first, which the lower one's cubes would hide.
            let hole =
                [(1, 12), (1, 11), (0, 12), (0, 11)].map(|(row, z)| VoxelPos::new(RIDGE - ROWS + row, FLOOR + row, z));
            for &at in &hole[..broken] {
                let feet = MorkPosition::default().to(&pose.position);
                let middle = [at.x as f32 + 0.02, at.y as f32 + 0.9, at.z as f32 + 0.5].map(|c| c * VOXEL_METRES);
                let look =
                    Look::along([middle[0] - feet[0], middle[1] - feet[1] - habitus.eye_height, middle[2] - feet[2]])
                        .expect("a look");
                let aim = h.predictor.aim(&habitus, look, &h.server_state, &h.client).expect("a slant");
                assert_eq!(aim.hit, at, "{label}");
                assert_eq!(h.client.voxel(at).map(Voxel::block), Some(slant));
                tick += 1;
                pose = h.step_tick(tick, MoveInput::neutral(), Some(Build::Break { at, look }));
            }
            let mut highest = metres_y(&pose.position);
            for step in 0..60 {
                tick += 1;
                let input = MoveInput { forward: 127, yaw: EAST, jump: jump == Some(step), ..MoveInput::neutral() };
                pose = h.step_tick(tick, input, None);
                highest = highest.max(metres_y(&pose.position));
            }
            h.drain_frames(tick);
            let ridge = (FLOOR + ROWS) as f32 * VOXEL_METRES;
            let far = metres_x(&pose.position);
            if broken < 4 {
                assert!(highest > ridge - 0.01, "{label}, jump {jump:?}: over the ridge, not to {highest}");
                assert!(far > (RIDGE + ROWS) as f32 * VOXEL_METRES, "{label}: down the other side");
            } else if jump.is_none() {
                // Two rows are gone down to the ground, and the third is too high to step.
                assert!(highest < ridge && far < (RIDGE - ROWS + 2) as f32 * VOXEL_METRES, "in the hole, not at {far}");
            }
            assert_zero_corrections(label, &h.predictor);
            assert_eq!(h.predictor.build_counts().judged_landed, broken as u64, "{label}");
            assert_eq!(h.predictor.build_counts().mispredicted(), 0, "{label}");
        }
    }
}

/// What a client places it foretells with the side the server gives it, and stands and walks on it as the server has it.
#[test]
fn a_client_foretells_the_shapes_it_places_and_the_way_over_them() {
    let habitus = player_habitus();
    let (scene, [slant, post, panel]) = flat();
    let stone = crate::content::tests_support::test_block("stone");
    let east = Facing::nearest([1, 0, 0]);
    let start = scene.stand_at(&habitus, [2.4, 6.0, 6.0]);
    // Each with the place it goes to, and the point in voxels looked at.
    let on_floor = |x: i32, z: i32| (VoxelPos::new(x, FLOOR, z), [x as f32 + 0.5, FLOOR as f32, z as f32 + 0.5]);
    let step = [(slant, on_floor(7, 11), RampMode::Faced(east)), (slant, on_floor(7, 12), RampMode::Faced(east))];
    let wall = [
        (stone, on_floor(8, 12), RampMode::Off),
        (panel, (VoxelPos::new(7, FLOOR, 12), [8.0, FLOOR as f32 + 0.5, 12.5]), RampMode::Faced(east)),
        (post, on_floor(7, 11), RampMode::Off),
    ];
    for (label, laid) in [("a slope of two", &step[..]), ("a step", &wall[..])] {
        let mut h = Harness::new(scene.clone(), start, habitus, 4, 2);
        let mut tick = START_TICK;
        let mut stood = start;
        for &(block, (at, middle), mode) in laid {
            let feet = MorkPosition::default().to(&stood.position);
            let [x, y, z] = middle.map(|c| c * VOXEL_METRES);
            let look = Look::along([x - feet[0], y - feet[1] - habitus.eye_height, z - feet[2]]).expect("a look");
            let aim = h.predictor.aim(&habitus, look, &h.server_state, &h.client).expect("in reach");
            assert_eq!(aim.before, Some(at), "{label}: block {block} goes there");
            tick += 1;
            stood = h.step_tick(tick, MoveInput::neutral(), Some(Build::Place { at, block, look }));
            // Seen at once, and as what it is, before the server has heard of it.
            assert_eq!(h.client.voxel(at).map(Voxel::block), Some(AIR), "{label}: nothing heard yet");
            let again = h.predictor.aim(&habitus, look, &h.server_state, &h.client).expect("in reach");
            assert_eq!(again.hit, at, "{label}: block {block} is met");
            let shape = SolidShape::of(Voxel::new(block, mode).expect("it fits"), &h.client.table);
            assert_eq!(again.shape, shape, "{label}: block {block} and its side");
        }
        let mut highest = metres_y(&stood.position);
        for _ in 0..60 {
            tick += 1;
            stood = h.step_tick(tick, MoveInput { forward: 127, yaw: EAST, ..MoveInput::neutral() }, None);
            highest = highest.max(metres_y(&stood.position));
        }
        h.drain_frames(tick);
        for &(block, (at, _), mode) in laid {
            let word = Voxel::new(block, mode);
            assert_eq!((h.server.voxel(at), h.client.voxel(at)), (word, word), "{label}: block {block}");
        }
        let top = (FLOOR + 1) as f32 * VOXEL_METRES;
        assert!((highest - top).abs() < 0.01, "{label}: up to {highest}");
        assert_zero_corrections(label, &h.predictor);
        assert_eq!(h.predictor.build_counts().judged_landed, laid.len() as u64, "{label}");
        assert_eq!(h.predictor.build_counts().mispredicted(), 0, "{label}");
    }
}
