//! A body at the edge of a voxel layer: nothing the step does leaves it overlapping a solid voxel, however the sums
//! that place it round.

use super::tests::{FORWARD, Scene, habitus, run_as};
use super::*;

/// A solid layer of voxels across each of `walls`, given as an axis and a layer along it.
struct Walls<'a>(&'a [(usize, i32)]);

impl Solids for Walls<'_> {
    fn solid(&self, voxel: [i32; 3]) -> bool {
        self.0.iter().any(|&(axis, layer)| voxel[axis] == layer)
    }
}

impl Ladders for Walls<'_> {
    fn ladder(&self, _voxel: [i32; 3]) -> Option<Facing> {
        None
    }
}

/// A habitus whose box is `radius` either side and `height` tall.
fn sized(radius: f32, height: f32) -> MorkHabitus {
    MorkHabitus { radius, height, ..habitus() }
}

/// Where a case's box stands on the axes it does not move along, clear of every layer's edge.
const CLEAR: f32 = 10.1;

fn starting_at(axis: usize, start: f32) -> [f32; 3] {
    let mut position = [CLEAR; 3];
    position[axis] = start;
    position
}

#[test]
fn a_slide_does_not_end_in_a_layer_it_did_not_ask_about() {
    // The axis, the wall's layer, the start and a delta that ends the box on the wall's edge: summed from the box's
    // leading end the layer is not reached, summed from where the box ends up it is.
    let cases = [
        (X, 1, 0x3e38_5729, 0x3cab_de30),
        (X, 2, 0x3fe8_f420, 0xbcab_9fc0_u32),
        (Y, 5, 0x3f2e_1bb1, 0x3cab_2120),
        (Z, 1, 0x3e38_5729, 0x3cab_de30),
        (Z, 2, 0x3fe8_f420, 0xbcab_9fc0),
    ];
    let habitus = sized(0.3, 1.8);
    for (axis, layer, start, delta) in cases {
        let walls = [(axis, layer)];
        let solids = Walls(&walls);
        let collider = Collider::of(&habitus, [0; 3], &solids);
        let mut position = starting_at(axis, f32::from_bits(start));
        assert!(!collider.overlaps(position));
        let delta = f32::from_bits(delta);
        collider.slide(&mut position, axis, delta);
        assert!(!collider.overlaps(position), "axis {axis}, layer {layer}: ends in the wall at {position:?}");
        assert!(collider.slide(&mut position, axis, delta), "and the next step is stopped by it");
        assert!(!collider.overlaps(position));
    }
}

#[test]
fn a_blocked_slide_does_not_back_into_what_is_behind() {
    // A box as long as a gap of whole voxels, a skin or less from the face it is stopped at: a skin's distance from
    // that face would put its other end on the edge of the voxel behind.
    let cases = [
        // Two voxels wide, centred, as a corner's anchor places it.
        (sized(0.5, 1.8), X, [1, 4], 1.5, 0.3),
        (sized(0.5, 1.8), Z, [1, 4], 1.5, 0.3),
        (sized(0.5, 1.8), X, [0, 3], 0.9991, -0.3),
        // Four voxels tall, falling onto the floor under a ceiling.
        (sized(0.3, 2.0), Y, [0, 5], 0.5, -0.3),
    ];
    for (habitus, axis, layers, start, delta) in cases {
        let walls = layers.map(|layer| (axis, layer));
        let solids = Walls(&walls);
        let collider = Collider::of(&habitus, [0; 3], &solids);
        let mut position = starting_at(axis, start);
        assert!(!collider.overlaps(position), "axis {axis} from {start}");
        assert!(collider.slide(&mut position, axis, delta), "stopped");
        assert!(!collider.overlaps(position), "axis {axis} from {start}: ends in a wall at {position:?}");
    }
}

#[test]
fn a_climber_held_up_to_its_runs_foot_does_not_reach_into_the_ceiling() {
    // A run from 5 m to 6 m hanging over the floor, and a ceiling four voxels over its foot, the height of the box.
    let scene = Scene {
        solid: vec![([-64, -64, -64], [64, 7, 64]), ([-64, 14, -64], [64, 14, 64])],
        ladders: (10..=11).map(|row| [8, row, 8]).collect(),
    };
    let habitus = sized(0.3, 2.0);
    let facing = Facing::of_shape(crate::world::block::MORK_SHAPE_LADDER_FIRST).expect("a facing");
    let state = ActorState {
        position: MorkPosition { chunk: [0; 3], offset: [4.25, 5.0, 4.2] },
        mode: MorkMovementMode::Climb,
        ladder: Some(facing),
        ..ActorState::default()
    };
    assert!(!overlaps_solid(&habitus, &state.position, &scene));
    let down = MoveInput { forward: -FULL_INPUT, ..MoveInput::neutral() };
    let next = step(&habitus, super::tests::DT, &state, down, &scene);
    assert_eq!(next.mode, MorkMovementMode::Climb, "still on the run");
    assert!(!overlaps_solid(&habitus, &next.position, &scene), "in the ceiling at {:?}", next.position);
}

#[test]
fn a_climber_is_set_up_to_its_runs_foot_where_the_layer_it_reaches_there_is_empty() {
    // On the floor of a run from 5 m, a skin under its foot, and set up to the foot the head is in the next layer up:
    // open sky.
    let scene = Scene { solid: Vec::new(), ladders: (10..=11).map(|row| [8, row, 8]).collect() };
    let facing = Facing::of_shape(crate::world::block::MORK_SHAPE_LADDER_FIRST).expect("a facing");
    let state = ActorState {
        position: MorkPosition { chunk: [0; 3], offset: [4.25, 5.0, 4.2] },
        mode: MorkMovementMode::Climb,
        ladder: Some(facing),
        ..ActorState::default()
    };
    let down = MoveInput { forward: -FULL_INPUT, ..MoveInput::neutral() };
    let next = step(&sized(0.3, 2.0), super::tests::DT, &state, down, &scene);
    assert_eq!(next.mode, MorkMovementMode::Climb, "still on the run");
    assert_eq!(next.position.offset[1].to_bits(), (5.0 + SKIN).to_bits(), "at {:?}", next.position);
}

#[test]
fn a_body_as_tall_as_whole_voxels_is_set_a_skin_off_the_floor_and_climbs_a_ledge() {
    // Feet on the floor's face and nothing overhead: the skin's distance takes the head into an empty layer.
    let ledge = Scene { solid: vec![([-64, 1, -64], [64, 1, 64]), ([12, 2, -64], [64, 2, 64])], ladders: Vec::new() };
    let habitus = MorkHabitus { step_height: 0.5, ..sized(0.3, 2.0) };
    let state = ActorState {
        position: MorkPosition { chunk: [0; 3], offset: [4.0, 1.0, 4.0] },
        grounded: true,
        ..ActorState::default()
    };
    let east = MoveInput { yaw: 16_384, ..FORWARD };
    let walked = run_as(&habitus, &ledge, state, east, 30);
    let [x, y, _] = MorkPosition::default().to(&walked.position);
    assert!(x > 6.5 && (y - (1.5 + SKIN)).abs() < 1e-4, "up the ledge, not at {x}, {y}");
}

#[test]
fn a_runs_top_overhead_does_not_keep_a_body_off_the_floor_from_climbing_a_ledge() {
    // The push up off the floor takes the head into the layer of ladders' tops all the way to the ledge, none solid.
    let ledge = Scene {
        solid: vec![([-64, 1, -64], [64, 1, 64]), ([12, 2, -64], [64, 2, 64])],
        ladders: (8..12).map(|column| [column, 6, 8]).collect(),
    };
    let habitus = MorkHabitus { step_height: 0.5, ..sized(0.3, 2.0) };
    let state = ActorState {
        position: MorkPosition { chunk: [0; 3], offset: [4.25, 1.0, 4.25] },
        grounded: true,
        ..ActorState::default()
    };
    let east = MoveInput { yaw: 16_384, ..FORWARD };
    let walked = run_as(&habitus, &ledge, state, east, 30);
    let [x, y, _] = MorkPosition::default().to(&walked.position);
    assert!(x > 6.5 && (y - (1.5 + SKIN)).abs() < 1e-4, "up the ledge, not at {x}, {y}");
}

/// A tick whose length is a power of two, so that the velocity for a move makes exactly that move.
const EXACT_DT: f32 = 1.0 / 32.0;

/// `habitus` with nothing to change a velocity it has, on foot or in flight.
fn coasting(habitus: MorkHabitus) -> MorkHabitus {
    let flight = MorkFlight { acceleration: 0.0, ..habitus.flight };
    MorkHabitus { ground_acceleration: 0.0, air_acceleration: 0.0, gravity: 0.0, flight, ..habitus }
}

#[test]
fn a_step_into_the_next_chunk_leaves_the_body_as_clear_as_it_was_in_this_one() {
    // The box's low end stops on the edge of world layer -2 in chunk 0's frame, and in chunk -1's rounds into it.
    let walls = [(X, -2)];
    let habitus = coasting(sized(0.3, 1.8));
    let state = ActorState {
        position: MorkPosition { chunk: [0; 3], offset: [0.049_000_01, 4.0, 4.0] },
        velocity: [-0.25 / EXACT_DT, 0.0, 0.0],
        mode: MorkMovementMode::Fly,
        ..ActorState::default()
    };
    assert!(!overlaps_solid(&habitus, &state.position, &Walls(&walls)));
    let next = step(&habitus, EXACT_DT, &state, MoveInput::neutral(), &Walls(&walls));
    assert_eq!(next.position.chunk, [-1, 0, 0]);
    assert!(!overlaps_solid(&habitus, &next.position, &Walls(&walls)), "in the wall at {:?}", next.position);
}

/// A seeded generator, so that a failure of the sweep is run again as it was.
struct Rolls(u64);

impl Rolls {
    fn below(&mut self, bound: u32) -> u32 {
        // Knuth's MMIX step; the high half is the well mixed one.
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        u32::try_from((self.0 >> 32) % u64::from(bound)).expect("below a u32")
    }

    fn pick<const N: usize>(&mut self, of: [f32; N]) -> f32 {
        of[self.below(u32::try_from(N).expect("a few")) as usize]
    }

    /// `value`, or one of the few `f32`s either side of it.
    fn about(&mut self, value: f32) -> f32 {
        let ulps = i32::try_from(self.below(9)).expect("a few") - 4;
        f32::from_bits(value.to_bits().wrapping_add_signed(ulps))
    }
}

#[test]
fn no_move_near_a_layers_edge_ends_in_a_solid_voxel() {
    const MOVES: u32 = 100_000;
    let mut rolls = Rolls(0x5eed);
    let mut made = 0;
    for _ in 0..MOVES {
        // Sizes of content's kinds, and ones as long as whole voxels.
        let habitus = sized(rolls.pick([0.25, 0.3, 0.35, 0.4, 0.5]), rolls.pick([0.8, 1.0, 1.8, 2.0, 2.2]));
        let axis = rolls.below(3) as usize;
        let layer = 1 + i32::try_from(rolls.below(14)).expect("a layer of a chunk");
        let (below, above) = if axis == Y { (0.0, habitus.height) } else { (habitus.radius, habitus.radius) };
        let up = rolls.below(2) == 0;
        // The wall ahead at `layer`, and, one time in two, one behind that leaves a gap the box just fits.
        let behind = {
            #[allow(clippy::cast_possible_truncation)] // a box of a few voxels
            let long = ((below + above) / VOXEL_METRES).ceil() as i32;
            if up { layer - long - 1 } else { layer + long + 1 }
        };
        let walls = [(axis, layer), (axis, if rolls.below(2) == 0 { behind } else { layer })];
        let solids = Walls(&walls);
        let collider = Collider::of(&habitus, [0; 3], &solids);
        // Where the box's leading end is a skin past the wall's face: the edge at which `overlaps` takes it in.
        let edge = if up { layer_start(layer) - above + SKIN } else { layer_start(layer + 1) + below - SKIN };
        // From so little as a fraction of a skin to most of a voxel short of it, or of the face's own skin.
        let short = rolls.pick([0.0005, 0.0015, 0.0025, 0.02, 0.4])
            * (1.0 + f32::from(u16::try_from(rolls.below(1000)).expect("under a thousand")) / 1000.0);
        let start = if up { edge - short } else { edge + short };
        let mut position = starting_at(axis, start);
        if collider.overlaps(position) {
            continue;
        }
        made += 1;
        // Onto the edge, or well past it.
        let target = if rolls.below(4) == 0 { edge + if up { 0.3 } else { -0.3 } } else { rolls.about(edge) };
        let delta = target - start;
        let step_height = (axis != Y && rolls.below(2) == 0).then_some(habitus.step_height);
        for _ in 0..2 {
            let before = position;
            match axis {
                Y => _ = collider.fall(&mut position, delta),
                _ => _ = collider.walk(&mut position, axis, delta, step_height),
            }
            assert!(
                !collider.overlaps(position),
                "{habitus:?}: axis {axis}, walls {walls:?}, from {before:?} by {delta:?} ({:#x}) to {position:?}",
                delta.to_bits()
            );
        }
    }
    assert!(made > MOVES / 4, "only {made} of the moves started clear");
}

/// The radii and the heights nearest either side of a box of whole voxels and two skins that content may declare:
/// 12 µm off it, past the 10 µm it refuses.
const BESIDE_HALF_A_VOXEL: [f32; 2] = [0.250_994, 0.251_006];
const BESIDE_FOUR_VOXELS: [f32; 2] = [2.001_988, 2.002_012];

#[test]
fn no_step_over_a_chunk_border_ends_in_a_solid_voxel() {
    const STEPS: u32 = 200_000;
    for (radius, height) in BESIDE_HALF_A_VOXEL.into_iter().zip(BESIDE_FOUR_VOXELS) {
        let habitus = MorkHabitus {
            radius,
            height,
            eye_height: 0.0,
            step_height: 0.0,
            ..crate::content::tests_support::test_habitus()
        };
        assert_eq!(habitus.validate(), Ok(()));
    }
    let chunk_voxels = i32::try_from(EDGE).expect("a chunk's edge is a few voxels");
    let mut rolls = Rolls(0xb0de);
    let (mut made, mut crossed) = (0, 0);
    for _ in 0..STEPS {
        // Sizes of content's kinds, ones as long as whole voxels, and ones right beside the lengths no content may
        // have, a skin or two past whole voxels.
        let (radius, height) = (
            rolls.pick([0.25, 0.3, 0.35, 0.4, 0.5, BESIDE_HALF_A_VOXEL[0], BESIDE_HALF_A_VOXEL[1]]),
            rolls.pick([0.8, 1.0, 1.8, 2.0, 2.2, BESIDE_FOUR_VOXELS[0], BESIDE_FOUR_VOXELS[1]]),
        );
        let habitus = coasting(sized(radius, height));
        // On each axis a layer by one of the chunk's two borders, and the box's end a skin past its face, or short of
        // or past it: a step there crosses the border or not, on one axis, two or all three. The solids are the three
        // layers, or the one voxel where they meet, past whose corner a box clear of it on one axis comes to be clear
        // of it on another.
        let corner = rolls.below(2) == 0;
        let mut walls = [(X, 0); 3];
        let (mut start, mut target) = ([0.0; 3], [0.0; 3]);
        for axis in [X, Y, Z] {
            let (below, above) = if axis == Y { (0.0, habitus.height) } else { (habitus.radius, habitus.radius) };
            let border = if rolls.below(2) == 0 { 0 } else { chunk_voxels };
            let layer = border + i32::try_from(rolls.below(9)).expect("a few layers") - 4;
            walls[axis] = (axis, layer);
            let up = rolls.below(2) == 0;
            let toward = if up { 1.0 } else { -1.0 };
            let edge = if up { layer_start(layer) - above + SKIN } else { layer_start(layer + 1) + below - SKIN };
            let short = rolls.pick([0.0015, 0.02, 0.3, 0.5, 1.5])
                * (1.0 + f32::from(u16::try_from(rolls.below(1000)).expect("under a thousand")) / 1000.0);
            // Past a corner a box may start on either side of the edge.
            let before = if corner && rolls.below(2) == 0 { -toward } else { toward };
            start[axis] = edge - before * short;
            target[axis] = match rolls.below(4) {
                0 => edge + toward * 0.3,
                1 => start[axis],
                _ => edge,
            };
        }
        let position = MorkPosition::default().moved(start).expect("by the origin");
        let voxel = walls.map(|(_, layer)| layer);
        let scene = Scene {
            solid: if corner {
                vec![(voxel, voxel)]
            } else {
                walls
                    .map(|(axis, layer)| {
                        let (mut low, mut high) = ([-64; 3], [64; 3]);
                        (low[axis], high[axis]) = (layer, layer);
                        (low, high)
                    })
                    .to_vec()
            },
            ladders: Vec::new(),
        };
        if overlaps_solid(&habitus, &position, &scene) {
            continue;
        }
        made += 1;
        let velocity = std::array::from_fn(|axis| {
            #[allow(clippy::cast_precision_loss)] // the chunk next to the origin's
            let base = position.chunk[axis] as f32 * layer_start(chunk_voxels);
            (rolls.about(target[axis] - base) - position.offset[axis]) / EXACT_DT
        });
        let flies = rolls.below(2) == 0;
        let mut state = ActorState {
            position,
            velocity,
            grounded: !flies && rolls.below(2) == 0,
            mode: if flies { MorkMovementMode::Fly } else { MorkMovementMode::Walk },
            ..ActorState::default()
        };
        for _ in 0..2 {
            let next = step(&habitus, EXACT_DT, &state, MoveInput::neutral(), &scene);
            crossed += u32::from(next.position.chunk != state.position.chunk);
            assert!(
                !overlaps_solid(&habitus, &next.position, &scene),
                "{habitus:?}: walls {walls:?}, corner {corner}, from {state:?} to {:?}",
                next.position
            );
            state = next;
        }
    }
    assert!(made > STEPS / 8 && crossed > STEPS / 8, "only {made} steps started clear and {crossed} crossed");
}
