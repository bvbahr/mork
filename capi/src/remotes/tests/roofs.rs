//! The height a walker is drawn at on a roof of slants: over its ridge, over a hole of one block and where it goes
//! over into a flat one.

use mork_core::movement::facets::Mark;
use mork_core::movement::{FULL_INPUT, MoveInput};
use mork_core::world::shape::SolidShape;

use super::*;

/// Metres that a walker's drawn height may change by in a frame beyond what a slope of 45 degrees makes of its way: the
/// 2 cm of task/roof-shape's mark, and a rounding.
const MOST_JUMP_M: f32 = 0.02 + 1e-4;
/// Ticks between a near walker's words.
const TOLD_EVERY: u64 = 2;
const EAST: u16 = 16_384;
/// The camera chunk's voxel layer over the ground, where the eave is, and the column of the eave.
const FLOOR: usize = 2;
const EAVE: usize = 3;
const ROWS: usize = 4;
/// The ridge's height in the camera's chunk.
const RIDGE_M: f32 = 3.0;

fn slant(turns: u8) -> Mark {
    Mark::Shaped(SolidShape::Slant(Facing::of_turns(turns).expect("a quarter")))
}

/// Flat ground with `ROWS` of slants up along x, and after them what `after` lays at each depth z.
fn roof(after: impl Fn(&mut facets::ChunkGround, usize)) -> FacetGround {
    let mut ground = FacetGround::around_camera(|_, _| 2.0);
    let at = ChunkPos::new(CAMERA.chunk[0], CAMERA.chunk[1], CAMERA.chunk[2]);
    let chunk = ground.chunks.get_mut(&at).expect("the camera's chunk");
    for z in 0..16 {
        for row in 0..ROWS {
            chunk.set_mark([EAVE + row, FLOOR + row, z], Some(slant(1)));
        }
        after(chunk, z);
    }
    ground
}

/// The most the drawn height of zombie `id` jumps in a frame on its way along x, told of every `TOLD_EVERY` ticks. The
/// id says when in a tick the ground is asked for it.
fn worst_jump(name: &str, id: u16, ground: &FacetGround, rigs: &Rigs<'_>, table: &mut Table<'_>) -> f32 {
    let shared = crate::tests_support::base_shared();
    let kind = shared.actors().kind_number("mork.bestiary:zombie_1").expect("zombie");
    let habitus = *shared.actors().habitus_table().of(kind).expect("zombie habitus");
    let hz = SHIPPED_TICK_HZ;
    let reach = facets::Reach::of(&habitus, hz, facets::Limit::FIFTY_DEGREES);
    let mut cells = facets::Cells::new(facets::Limit::FIFTY_DEGREES);
    let mut state = ActorState {
        position: MorkPosition { chunk: CAMERA.chunk, offset: [1.0, 1.0, 4.25] },
        grounded: true,
        yaw: EAST,
        ..ActorState::default()
    };
    let input = MoveInput { forward: FULL_INPUT, yaw: EAST, ..MoveInput::neutral() };
    let mut remotes = eased_with(SHIPPED_EASING, hz);
    remotes.set_walk(Some(facets::Limit::FIFTY_DEGREES));
    let (mut worst, mut highest) = (0.0_f32, 0.0_f32);
    let mut last: Option<MorkPosition> = None;
    let mut tick = 0_u64;
    while state.position.offset[0] < 7.0 && state.position.chunk == CAMERA.chunk {
        if tick.is_multiple_of(TOLD_EVERY) {
            let wire = ActorWire { id, incarnation: 1, kind, state, ..ActorWire::default() };
            remotes.follow(rigs, table, &[ToldActor { wire, silent: 0 }], tick + 1, OWN, Some(ground));
        }
        for _ in 0..60 / hz {
            advance_over(&mut remotes, rigs, table, 1.0 / 60.0, ground);
            let drawn = rendered_position(table, entry(&remotes, id).handle);
            if let Some(last) = last {
                let [x, y, z] = last.to(&drawn);
                worst = worst.max(y.abs() - x.hypot(z));
            }
            highest = highest.max(height(drawn) + CAMERA.offset[1]);
            last = Some(drawn);
        }
        state = facets::step(&mut cells, &reach, &state, input, ground, &mut ());
        assert!(state.grounded, "{name}: on the roof at {state:?}");
        tick += 1;
        assert!(tick < 1000, "{name}: walks on from {state:?}");
    }
    // The ridge's height, less the 0.35 m a figure is drawn lower on the way there.
    assert!(highest > RIDGE_M - 0.36, "{name}: drawn up at the ridge, {highest}");
    remotes.follow(rigs, table, &[], tick + 2, OWN, Some(ground));
    worst
}

#[test]
fn a_walker_on_a_roof_is_drawn_without_a_jump_over_ridge_hole_and_flat() {
    let down = |chunk: &mut facets::ChunkGround, z: usize| {
        for row in 0..ROWS {
            chunk.set_mark([EAVE + ROWS + row, FLOOR + ROWS - 1 - row, z], Some(slant(3)));
        }
    };
    let ridge = roof(down);
    let holed = roof(|chunk, z| {
        down(chunk, z);
        if z == 8 {
            chunk.set_mark([EAVE + 2, FLOOR + 2, z], None);
        }
    });
    let flat = roof(|chunk, z| {
        for x in EAVE + ROWS..16 {
            chunk.set_mark([x, FLOOR + ROWS - 1, z], Some(Mark::Whole));
        }
    });
    with_tables(|rigs, table, _, _| {
        for id in 0..ASKING_MOMENTS {
            let jumps = [("a ridge", &ridge), ("a hole", &holed), ("a flat roof", &flat)]
                .map(|(name, ground)| (name, worst_jump(name, id, ground, rigs, table)));
            assert!(jumps.iter().all(|(_, jump)| *jump <= MOST_JUMP_M), "{id}: metres a frame: {jumps:?}");
        }
    });
}

/// A zombie that falls on a roof of slants, drawn at `fps` frames a second: how far above the place it comes to rest at
/// it is drawn as it lands, in metres, and how long until it is within 2 cm of that, in seconds.
fn landing(ground: &FacetGround, rigs: &Rigs<'_>, table: &mut Table<'_>, fps: u32) -> (f32, f32) {
    let shared = crate::tests_support::base_shared();
    let kind = shared.actors().kind_number("mork.bestiary:zombie_1").expect("zombie");
    let habitus = *shared.actors().habitus_table().of(kind).expect("zombie habitus");
    let hz = SHIPPED_TICK_HZ;
    let reach = facets::Reach::of(&habitus, hz, facets::Limit::FIFTY_DEGREES);
    let mut cells = facets::Cells::new(facets::Limit::FIFTY_DEGREES);
    // Over the second slant of the slope.
    let position = MorkPosition { chunk: CAMERA.chunk, offset: [2.25, 3.2, 4.25] };
    let mut state = ActorState { position, grounded: false, yaw: EAST, ..ActorState::default() };
    let input = MoveInput { yaw: EAST, ..MoveInput::neutral() };
    let mut remotes = eased_with(SHIPPED_EASING, hz);
    remotes.set_walk(Some(facets::Limit::FIFTY_DEGREES));
    let mut heights = Vec::new();
    let frames = u64::from(fps / hz);
    for tick in 0..u64::from(3 * hz) {
        if tick.is_multiple_of(TOLD_EVERY) {
            let wire = ActorWire { id: 1, incarnation: 1, kind, state, ..ActorWire::default() };
            remotes.follow(rigs, table, &[ToldActor { wire, silent: 0 }], tick + 1, OWN, Some(ground));
        }
        for _ in 0..frames {
            #[allow(clippy::cast_precision_loss)] // a frame rate
            advance_over(&mut remotes, rigs, table, 1.0 / fps as f32, ground);
            let landed = entry(&remotes, 1).slope_drop > 0.0;
            heights.push((landed, height(rendered_position(table, entry(&remotes, 1).handle))));
        }
        state = facets::step(&mut cells, &reach, &state, input, ground, &mut ());
    }
    assert!(state.grounded, "it lands: {state:?}");
    remotes.follow(rigs, table, &[], u64::from(3 * hz) + 2, OWN, Some(ground));
    let rest = heights.last().expect("frames").1;
    let first = heights.iter().position(|(landed, _)| *landed).expect("it lands on a slope");
    let settled = heights.iter().rposition(|(_, at)| (at - rest).abs() > 0.02).expect("it is lowered") + 1;
    #[allow(clippy::cast_precision_loss)] // a few hundred frames
    let seconds = (settled - first) as f32 / fps as f32;
    (heights[first - 1].1 - rest, seconds)
}

/// A figure that lands on a steep slope lands with its body's uphill side, and sinks to where its middle rests: some
/// 30 cm in a third of a second, whatever the frames.
#[test]
fn a_figure_that_lands_on_a_slope_is_soon_drawn_on_it() {
    let ground = roof(|chunk, z| {
        for x in EAVE + ROWS..16 {
            chunk.set_mark([x, FLOOR + ROWS - 1, z], Some(Mark::Whole));
        }
    });
    with_tables(|rigs, table, _, _| {
        for fps in [60, 30] {
            let (above, seconds) = landing(&ground, rigs, table, fps);
            println!("{fps} frames a second: {above:.3} m above, for {seconds:.3} s");
            assert!((0.2..0.45).contains(&above), "{fps}: {above} m above its place");
            assert!(seconds < 0.45, "{fps}: {seconds} s above its place");
        }
    });
}
