use std::cell::RefCell;
use std::collections::BTreeMap;

use super::reach::{Beyond, HELD_BY_A_STEP, consumers, run_allowed, run_that_fits};
use super::*;
use crate::actors::position::MorkPosition;
use crate::build::{Look, aim};
use crate::content::tests_support::test_habitus;
use crate::content::{MAX_REACH_METRES, MorkClimbing, MorkFlight, MorkHabitus};
use crate::movement::{ActorState, FULL_INPUT, Ladders, MoveInput, Solids, jump_clears_step, step, step_seconds};
use crate::world::block::{AIR, Facing, MORK_SHAPE_CUBE, MorkBlock, MorkBlockId};
use crate::world::coords::EDGE;
use crate::world::voxel::RampMode;

const STONE: MorkBlockId = 1;
/// Takes only the slopes of its own block.
const PAVING: MorkBlockId = 2;
/// Takes only the slopes of its own block, and is not paving.
const TILE: MorkBlockId = 3;
/// Runs `big` cells where stone runs `stone`.
const BIG: MorkBlockId = 4;
/// A hard edge: solid, with no run.
const HARD: MorkBlockId = 5;
/// Neither air nor solid.
const MIST: MorkBlockId = 6;

const ROWS: RangeInclusive<i32> = 0..=8;
const CHUNK: i32 = EDGE as i32;

/// The blocks above: stone, paving and tile run `stone` cells, big runs `big`.
fn table(stone: u8, big: u8) -> MorkBlockTable {
    let solid = |ramp_length, own_slopes| MorkBlock {
        opaque: 1,
        emission: 0,
        solid: 1,
        shape: MORK_SHAPE_CUBE,
        ramp_length,
        own_slopes,
    };
    let mut table = MorkBlockTable { kinds: 7, ..MorkBlockTable::default() };
    table.blocks[usize::from(STONE)] = solid(stone, 0);
    table.blocks[usize::from(PAVING)] = solid(stone, 1);
    table.blocks[usize::from(TILE)] = solid(stone, 1);
    table.blocks[usize::from(BIG)] = solid(big, 0);
    table.blocks[usize::from(HARD)] = solid(0, 0);
    table.blocks[usize::from(MIST)] =
        MorkBlock { opaque: 0, emission: 0, solid: 0, shape: MORK_SHAPE_CUBE, ramp_length: 0, own_slopes: 0 };
    table
}

/// Ground a test paints, with the modes set on its voxels, the part of it that is held, and a record
/// of what was read.
struct Land<'a> {
    paint: Box<dyn Fn(VoxelPos) -> MorkBlockId + 'a>,
    modes: BTreeMap<[i32; 3], RampMode>,
    held: Box<dyn Fn(VoxelPos) -> bool + 'a>,
    reads: RefCell<Vec<VoxelPos>>,
}

impl<'a> Land<'a> {
    fn new(paint: impl Fn(VoxelPos) -> MorkBlockId + 'a) -> Self {
        Self { paint: Box::new(paint), modes: BTreeMap::new(), held: Box::new(|_| true), reads: RefCell::default() }
    }

    /// Stone below `top`, which is the height of the first voxel of air at each column.
    fn stone(top: impl Fn(i32, i32) -> i32 + 'a) -> Self {
        Self::new(move |at| if at.y < top(at.x, at.z) { STONE } else { AIR })
    }

    /// `ground` at y 0 and below, raised by one block of `raised` where `x` is below `edge`.
    fn step(edge: i32, ground: MorkBlockId, raised: MorkBlockId) -> Self {
        Self::new(move |at| match (at.y, at.x < edge) {
            (..=0, _) => ground,
            (1, true) => raised,
            _ => AIR,
        })
    }

    fn with_mode(mut self, at: [i32; 3], mode: RampMode) -> Self {
        self.modes.insert(at, mode);
        self
    }

    fn holding(mut self, held: impl Fn(VoxelPos) -> bool + 'a) -> Self {
        self.held = Box::new(held);
        self
    }
}

impl Ground for Land<'_> {
    fn voxel(&self, at: VoxelPos) -> Option<Voxel> {
        self.reads.borrow_mut().push(at);
        (self.held)(at).then(|| {
            let mode = self.modes.get(&[at.x, at.y, at.z]).copied().unwrap_or_default();
            Voxel::new((self.paint)(at), mode).expect("a painted block and a mode that is one")
        })
    }
}

fn slope_at(land: &Land, table: &MorkBlockTable, longest: u8, at: [i32; 3]) -> Result<Option<Slope>, Unknown> {
    Ramps::new(land, table, longest).slope(VoxelPos::new(at[0], at[1], at[2]))
}

fn rises(land: &Land, table: &MorkBlockTable, longest: u8, at: [i32; 3]) -> Option<[u8; 4]> {
    slope_at(land, table, longest, at).expect("the ground is held").map(|slope| slope.rises)
}

/// The rises over the cells `xs` along z 0 at level 0.
fn along(land: &Land, table: &MorkBlockTable, longest: u8, xs: impl IntoIterator<Item = i32>) -> Vec<Option<[u8; 4]>> {
    xs.into_iter().map(|x| rises(land, table, longest, [x, 0, 0])).collect()
}

#[test]
fn a_one_block_rise_eases_over_the_flat_cells_before_it() {
    let (land, table) = (Land::step(0, STONE, STONE), table(4, 4));
    assert_eq!(
        along(&land, &table, 4, -1..6),
        [
            None, // the raised column is no ground at this level
            Some([64, 64, 48, 48]),
            Some([48, 48, 32, 32]),
            Some([32, 32, 16, 16]),
            Some([16, 16, 0, 0]),
            None, // past the run the ground is flat
            None,
        ]
    );
    let slope = slope_at(&land, &table, 4, [0, 0, 0]).expect("held").expect("a slope");
    assert_eq!(slope.diagonal, Diagonal::Main);
}

#[test]
fn the_shorter_run_governs() {
    let land = Land::step(0, STONE, BIG);
    // Ground that runs 2 under a raised block that runs 6, and the other way round.
    for (ground, raised) in [(2, 6), (6, 2)] {
        assert_eq!(along(&land, &table(ground, raised), 6, 0..3), [Some([64, 64, 32, 32]), Some([32, 32, 0, 0]), None]);
    }
}

#[test]
fn a_block_with_no_run_stays_square() {
    let table = table(4, 4);
    let hard_raised = Land::step(0, STONE, HARD);
    assert_eq!(along(&hard_raised, &table, 4, 0..2), [None, None], "a raised block that has no run lifts nothing");
    let hard_ground = Land::step(0, HARD, STONE);
    assert_eq!(along(&hard_ground, &table, 4, 0..2), [None, None], "ground that has no run is not eased");
}

#[test]
fn a_rise_of_two_blocks_stays_a_wall() {
    let land = Land::stone(|x, _| if x < 0 { 3 } else { 1 });
    assert_eq!(along(&land, &table(4, 4), 4, 0..4), [None; 4]);
}

#[test]
fn a_raised_column_is_open_over_it_and_ground_has_air_over_it() {
    let table = table(4, 4);
    let mist_over_raised = Land::new(|at| match (at.y, at.x < 0) {
        (..=1, true) | (..=0, false) => STONE,
        (2, true) => MIST,
        _ => AIR,
    });
    assert_eq!(
        rises(&mist_over_raised, &table, 4, [0, 0, 0]),
        Some([64, 64, 48, 48]),
        "mist is open over a raised column"
    );
    let roofed = Land::new(|at| match (at.y, at.x) {
        (..=0, _) | (1, ..=-1 | 1) => STONE,
        _ => AIR,
    });
    assert_eq!(rises(&roofed, &table, 4, [1, 0, 0]), None, "ground with a block over it is not ground");
}

#[test]
fn a_ramp_is_cut_short_where_the_ground_ends_in_a_drop() {
    // Two cells of flat ground between a raised column and a drop: the ramp ends at the drop's edge,
    // flush with the ground it meets, where it would have run on.
    let land = Land::stone(|x, _| match x {
        ..=-1 => 2,
        0 | 1 => 1,
        _ => 0,
    });
    assert_eq!(along(&land, &table(4, 4), 4, 0..3), [Some([64, 64, 32, 32]), Some([32, 32, 0, 0]), None]);
}

#[test]
fn a_narrow_ledge_keeps_a_residual_step_where_a_rise_meets_a_drop() {
    // One cell of ground between a raised column and a drop: it falls from the raised column's height to
    // its own at the drop's edge, and the drop's own height beneath it is the step left.
    let land = Land::stone(|x, _| match x {
        ..=-1 => 2,
        0 => 1,
        _ => 0,
    });
    assert_eq!(along(&land, &table(4, 4), 4, 0..2), [Some([64, 64, 0, 0]), None]);
}

#[test]
fn terraces_ease_each_level_alone() {
    let land = Land::stone(|x, _| match x {
        ..=-4 => 3,
        -3..=-1 => 2,
        _ => 1,
    });
    let table = table(4, 4);
    let at = |x, y| rises(&land, &table, 4, [x, y, 0]);
    assert_eq!(at(0, 0).map(|rises| rises[0]), Some(64), "the lowest terrace rises to the middle one");
    assert_eq!(at(-3, 1).map(|rises| rises[0]), Some(64), "the middle one rises to the highest");
    let [.., edge_front, edge_back] = at(-1, 1).expect("the terrace's last cell eases too");
    assert_eq!([edge_front, edge_back], [0, 0], "and ends flush with the drop to the lowest");
}

#[test]
fn corners_are_shared_by_the_cells_around_them() {
    // A raised block of 2 by 2 on level ground, and a raised column beside it.
    let top = |x: i32, z: i32| if ((0..2).contains(&x) && (0..2).contains(&z)) || (x, z) == (4, 1) { 2 } else { 1 };
    let (land, table) = (Land::stone(top), table(3, 3));
    let ground = |x: i32, z: i32| top(x, z) == 1;
    let cell = |x, z| rises(&land, &table, 3, [x, 0, z]).unwrap_or([0; 4]);
    let mut pairs = 0;
    for z in -6..8 {
        for x in -6..8 {
            if ground(x, z) && ground(x + 1, z) {
                pairs += 1;
                assert_eq!(
                    [cell(x, z)[2], cell(x, z)[3]],
                    [cell(x + 1, z)[0], cell(x + 1, z)[1]],
                    "{x}, {z} and its east"
                );
            }
            if ground(x, z) && ground(x, z + 1) {
                pairs += 1;
                assert_eq!(
                    [cell(x, z)[1], cell(x, z)[3]],
                    [cell(x, z + 1)[0], cell(x, z + 1)[2]],
                    "{x}, {z} and its south"
                );
            }
        }
    }
    assert!(pairs > 100 && cell(-1, 0)[2] > 0, "the raised blocks lift the ground around them");
}

#[test]
fn ground_under_a_ladder_is_hard_and_the_corners_it_touches_stay_down() {
    // A raised column at (-1, -1), something neither solid nor air, as a ladder is, over the ground at
    // (0, -1), and open ground at (-1, 0) and (0, 0): the four meet at the origin.
    let land = Land::new(|at| match (at.x, at.y, at.z) {
        (_, ..=0, _) | (-1, 1, -1) => STONE,
        (0, 1, -1) => MIST,
        _ => AIR,
    });
    let table = table(4, 4);
    let corners = |x, z| rises(&land, &table, 4, [x, 0, z]).unwrap_or([0; 4]);
    assert_eq!([corners(0, 0)[0], corners(-1, 0)[2], corners(0, -1)[1]], [0; 3], "one height at the shared corner");
    assert_eq!(corners(-1, 0)[0], 64, "the raised column still lifts the corner the ladder's ground does not touch");
    let ramps = Ramps::new(&land, &table, 4);
    let flat = Plane { height: HEIGHT_ONE, normal: [0, RISE_ONE, 0] };
    assert_eq!(ramps.plane_at([32, -32], &ROWS), Ok(Some(flat)), "the covered ground is flat");
    let covered = Footprint { low: [0, -64], high: [64, 0] };
    assert_eq!(ramps.highest_surface(covered, &ROWS), Ok(Some(HEIGHT_ONE)), "and no higher than its top");
}

#[test]
fn the_diagonal_follows_the_ridge() {
    let table = table(4, 4);
    let tower_at = |z| {
        Land::new(move |at| match (at.y, at.x, at.z) {
            (..=0, ..) => STONE,
            (1, -1, tower) if tower == z => STONE,
            _ => AIR,
        })
    };
    let slope = |land: &Land| slope_at(land, &table, 4, [0, 0, 0]).expect("held").expect("a slope");
    assert_eq!(slope(&tower_at(-1)).diagonal, Diagonal::Main, "a tower at the low corner is the chord's own end");
    let other = slope(&tower_at(1));
    assert_eq!(other.diagonal, Diagonal::Anti, "and one at the other corner is the other chord's");
    assert_eq!(other.rises[1], 64);
}

#[test]
fn slopes_from_own_or_any_lift_the_ground_that_takes_them() {
    let table = table(4, 4);
    let lifted = |ground, raised| rises(&Land::step(0, ground, raised), &table, 4, [0, 0, 0]).is_some();
    assert!(lifted(STONE, PAVING), "ground that takes any slopes takes paving's");
    assert!(lifted(PAVING, PAVING), "paving takes its own");
    assert!(!lifted(PAVING, STONE), "paving takes no other block's");
    assert!(!lifted(TILE, PAVING), "nor tile paving's");
}

#[test]
fn a_corner_two_blocks_own_slopes_meet_at_is_lifted_by_neither() {
    let table = table(4, 4);
    let land = Land::new(|at| match (at.y, at.x, at.z) {
        (..=0, 0.., ..0) => PAVING,
        (..=0, ..) | (1, ..=-1, _) => TILE,
        _ => AIR,
    });
    assert_eq!(rises(&land, &table, 4, [0, 0, 0]), Some([0, 64, 0, 48]));
}

#[test]
fn a_mode_sets_a_run_over_what_the_block_says() {
    let table = table(4, 4);
    let step = || Land::step(0, STONE, STONE);
    let cell = |land: &Land| rises(land, &table, 4, [1, 0, 0]);
    assert_eq!(cell(&step()), Some([48, 48, 32, 32]));
    assert_eq!(cell(&step().with_mode([1, 0, 0], RampMode::Off)), None, "off on the ground keeps it square");
    assert_eq!(cell(&step().with_mode([1, 1, 0], RampMode::Off)), None, "off in the air over it does too");
    assert_eq!(
        cell(&step().with_mode([1, 1, 0], RampMode::On(2))),
        Some([48, 48, 32, 32]),
        "on in the air sets no run"
    );
    assert_eq!(cell(&step().with_mode([1, 0, 0], RampMode::On(2))), Some([32, 32, 0, 0]), "on sets the ground's run");
}

#[test]
fn a_mark_longer_than_the_longest_is_drawn_at_it() {
    let table = table(4, 4);
    let land = Land::step(0, STONE, STONE).with_mode([1, 0, 0], RampMode::On(5));
    assert_eq!(rises(&land, &table, 4, [1, 0, 0]), Some([48, 48, 32, 32]), "as four cells");
    assert_eq!(rises(&land, &table, 0, [1, 0, 0]), None);
}

#[test]
fn a_mode_on_the_raised_block_sets_its_run_or_ends_it() {
    let table = table(4, 4);
    let tower = || Land::new(|at| if at.y <= 0 || (at.x, at.y, at.z) == (-1, 1, 0) { STONE } else { AIR });
    let cell = |land: &Land| rises(land, &table, 4, [0, 0, 0]);
    assert_eq!(cell(&tower()), Some([64, 64, 48, 48]));
    assert_eq!(cell(&tower().with_mode([-1, 1, 0], RampMode::On(2))), Some([64, 64, 32, 32]));
    assert_eq!(cell(&tower().with_mode([-1, 1, 0], RampMode::Off)), None);
}

#[test]
fn a_slope_reads_no_further_than_its_run_and_two_blocks_up() {
    let (land, table) = (Land::step(0, STONE, STONE), table(4, 4));
    rises(&land, &table, 4, [0, 0, 7]);
    let reads = land.reads.borrow();
    for read in reads.iter() {
        assert!((-4..=4).contains(&read.x) && (0..=2).contains(&read.y) && (3..=11).contains(&read.z), "{read:?}");
    }
    let reaches = |axis: fn(&VoxelPos) -> i32, at| reads.iter().map(axis).any(|value| value == at);
    assert!(
        reaches(|read| read.x, -4) && reaches(|read| read.x, 4) && reaches(|read| read.z, 11),
        "a run's cells are all read"
    );
    assert!(reaches(|read| read.y, 2), "and the air over the raised block");
    assert!(reads.iter().all(|read| read.y >= 0), "nothing below the ground is");
}

/// What a chunk's mesh holds of the world: the chunk at the origin and the 26 around it.
fn mesh_view(at: VoxelPos) -> bool {
    [at.x, at.y, at.z].iter().all(|axis| (-CHUNK..2 * CHUNK).contains(axis))
}

/// A basin whose floor is `floor` and whose rim of raised blocks starts `rim` cells from the chunk's faces.
fn basin(floor: i32, rim: i32) -> Land<'static> {
    Land::stone(move |x, z| {
        let inside = |axis: i32| (1 - rim..CHUNK + rim - 1).contains(&axis);
        floor + 1 + i32::from(!inside(x) || !inside(z))
    })
}

#[test]
fn the_longest_run_at_a_chunk_s_edges_and_corners_reads_no_more_than_the_mesh_holds() {
    let table = table(MAX_RUN, MAX_RUN);
    let corners = [0, CHUNK - 1];
    let rim = i32::from(MAX_RUN);
    for floor in corners {
        let (everywhere, meshed) = (basin(floor, rim), basin(floor, rim).holding(mesh_view));
        for z in corners {
            for x in corners {
                let cell = [x, floor, z];
                let whole = slope_at(&everywhere, &table, MAX_RUN, cell).expect("everything is held");
                assert!(whole.is_some(), "a rim at the run's end lifts a corner of the cell at {cell:?}");
                assert_eq!(slope_at(&meshed, &table, MAX_RUN, cell), Ok(whole), "{cell:?}");
            }
        }
    }
}

#[test]
fn a_block_one_cell_past_the_run_changes_nothing_and_is_not_read() {
    let table = table(MAX_RUN, MAX_RUN);
    let run = i32::from(MAX_RUN);
    let past = basin(0, run + 1);
    assert_eq!(slope_at(&past, &table, MAX_RUN, [0, 0, 0]), Ok(None));
    assert!(past.reads.borrow().iter().all(|read| read.x >= -run), "nothing past the run is read");
    let held_to_the_run = basin(0, run + 1).holding(|at| at.x >= -run);
    assert_eq!(slope_at(&held_to_the_run, &table, MAX_RUN, [0, 0, 0]), Ok(None));
    let held_short = basin(0, run + 1).holding(|at| at.x > -run);
    assert_eq!(slope_at(&held_short, &table, MAX_RUN, [0, 0, 0]), Err(Unknown), "a cell the run needs is unknown");
}

#[test]
#[should_panic(expected = "reads past a chunk's mesh")]
fn a_run_longer_than_a_mesh_holds_is_refused() {
    let (land, table) = (Land::stone(|_, _| 1), table(0, 0));
    Ramps::new(&land, &table, MAX_RUN + 1);
}

/// The world held `held` voxels past the faces of the chunk at the origin.
fn held_around_the_chunk(held: Beyond) -> impl Fn(VoxelPos) -> bool {
    let beside = i32::try_from(held.sideways).expect("a small distance");
    let above = i32::try_from(held.above).expect("a small distance");
    move |at| {
        (-beside..CHUNK + beside).contains(&at.x) && (-beside..CHUNK + beside).contains(&at.z) && at.y < CHUNK + above
    }
}

/// Whether the slope under the voxel `reads` past the chunk's faces is known to a run of `run` cells
/// when `held` is held: beside the chunk, and above it, each on ground of its own.
fn known_at_the_farthest_read(held: Beyond, reads: Beyond, run: u8) -> (bool, bool) {
    let far = |beyond: u32| CHUNK - 1 + i32::try_from(beyond).expect("a small distance");
    let table = table(run, 0);
    let flat = Land::stone(|_, _| 1).holding(held_around_the_chunk(held));
    let beside = slope_at(&flat, &table, run, [far(reads.sideways), 0, far(reads.sideways)]).is_ok();
    // A raised neighbour is what needs the air two voxels over the ground to be known.
    let tall = Land::stone(|x, _| far(reads.above) + 1 + i32::from(x == 1)).holding(held_around_the_chunk(held));
    let above = slope_at(&tall, &table, run, [0, far(reads.above), 0]).is_ok();
    (beside, above)
}

#[test]
fn a_run_fits_where_the_slope_under_the_farthest_read_is_held_beside_and_above_it() {
    let beyond = |sideways, above| Beyond { sideways, above };
    // Each fixture's farthest read, what the run may be beside it, and whether room is left above it.
    let fixtures = [
        (beyond(24, 20), beyond(16, 17), 8, true),
        (beyond(24, 18), beyond(16, 17), 8, false),
        (beyond(16, 20), beyond(16, 17), 0, true),
        (beyond(40, 20), beyond(16, 17), 24, true),
    ];
    for (held, reads, beside, room_above) in fixtures {
        let fits = if room_above { beside.min(u32::from(MAX_RUN)) } else { 0 };
        assert_eq!(run_that_fits(held, reads), fits, "{held:?} holds {reads:?}");
        for run in 1..=MAX_RUN {
            let (known_beside, known_above) = known_at_the_farthest_read(held, reads, run);
            assert_eq!(known_beside, u32::from(run) <= beside, "{held:?} {reads:?} beside at run {run}");
            assert_eq!(known_above, room_above, "{held:?} {reads:?} above at run {run}");
        }
    }
}

/// The reads of the consumer named `name`, of an actor of `habitus` at 30 Hz.
fn reads_of(habitus: &MorkHabitus, name: &str) -> Beyond {
    consumers(habitus, 30).into_iter().find(|consumer| consumer.name == name).expect("a consumer").reads
}

/// The test content pack's player, with the largest reach a habitus may have and no eye height to
/// spend it on.
fn the_farthest_aiming() -> MorkHabitus {
    let habitus = MorkHabitus { eye_height: 0.0, reach: MAX_REACH_METRES, ..test_habitus() };
    assert_eq!(habitus.validate(), Ok(()));
    habitus
}

#[test]
fn every_farthest_read_of_a_kind_is_known_at_its_run_and_not_all_are_at_one_more() {
    for habitus in [test_habitus(), the_highest_reaching_walker(), the_farthest_aiming()] {
        let all_known = |run: u8| {
            consumers(&habitus, 30)
                .iter()
                .all(|consumer| known_at_the_farthest_read(HELD_BY_A_STEP, consumer.reads, run) == (true, true))
        };
        let (run, _) = run_allowed(&habitus, 30);
        // A kind left no run may read past what is held with no slope at all, as the farthest aim does.
        assert!(run == 0 || all_known(run), "a read is unknown at a run of {run}");
        assert!(run == MAX_RUN || !all_known(run + 1), "a run of {run} leaves room for one more");
    }
}

#[test]
fn a_kinds_reads_are_its_own_and_the_longest_of_them_binds_its_run() {
    let player = test_habitus();
    let reads = |sideways, above| Beyond { sideways, above };
    assert_eq!(reads_of(&player, "movement"), reads(2, 7));
    assert_eq!(reads_of(&player, "jump probes"), reads(2, 6));
    assert_eq!(reads_of(&player, "aim"), reads(11, 14));
    assert_eq!(run_allowed(&player, 30), (5, "aim"));
    assert_eq!(run_allowed(&the_farthest_aiming(), 30), (0, "aim"));
    // A mode change carries the velocity over, so a mode the actor is not in still bounds a tick.
    let flight = MorkFlight { able: 1, speed: 60.0, climb_speed: 4.0, acceleration: 20.0 };
    let swift = MorkHabitus { fly_through: flight, reach: 1.0, ..player };
    assert_eq!(reads_of(&swift, "movement").sideways, 5);
    assert_eq!(run_allowed(&swift, 30), (11, "movement"));
    // A jump that rises to the neighbourhood's top leaves no air over the ground there.
    let leaping = MorkHabitus { jump_speed: 60.0, reach: 1.0, ..player };
    assert_eq!(run_allowed(&leaping, 30), (0, "jump probes"));
}

#[test]
fn an_edit_of_the_farthest_column_that_can_lift_it_moves_the_surface_under_the_farthest_read() {
    // A run, and how many cells off a column may stand on each axis and still lift a cell's far corner,
    // the diagonal (far - 1) cells away. The cell is past the chunk's corner, as far as leaves the
    // columns its slope reads held: at run 5, the farthest the test player aims.
    for (run, far) in [(3, 3), (5, 4), (MAX_RUN, 11)] {
        let cell = CHUNK - 1 + i32::try_from(HELD_BY_A_STEP.sideways).expect("small") - i32::from(run);
        let (table, column) = (table(run, 0), cell + far);
        let surface = |raised: bool| {
            let land = Land::stone(move |x, z| 1 + i32::from(raised && (x, z) == (column, column)))
                .holding(held_around_the_chunk(HELD_BY_A_STEP));
            let corner = i64::from(cell + 1) * i64::from(POINT_ONE) - 1;
            Ramps::new(&land, &table, run).plane_at([corner; 2], &ROWS).expect("held").expect("ground").height
        };
        assert_eq!(surface(false), HEIGHT_ONE, "level ground at run {run}");
        assert!(surface(true) > HEIGHT_ONE, "a column {far} cells off both ways lifts it at run {run}");
        assert_eq!(surface(false), HEIGHT_ONE, "and lets it down again at run {run}");
    }
}

/// The voxels the aim from `eye` along `towards` enters in a world of air, at the largest reach a
/// habitus may have.
fn aim_reads(eye: MorkPosition, towards: [f32; 3]) -> Vec<VoxelPos> {
    let (table, entered) = (table(0, 0), RefCell::new(Vec::new()));
    let look = Look::along(towards).expect("a direction");
    let aimed = aim(&eye, look, MAX_REACH_METRES, &table, |at| {
        entered.borrow_mut().push(at);
        Some(AIR)
    });
    assert_eq!(aimed, None, "the world is air");
    entered.into_inner()
}

#[test]
fn an_aim_enters_as_far_past_the_chunk_as_the_cap_counts() {
    // An eye on a face of its chunk with no height of its own has the whole `MAX_REACH_METRES` of reach.
    // The low face is crossed at once, so its line enters a voxel for each half metre and one more; the
    // high face is crossed an instant on.
    let low = MorkPosition { chunk: [0; 3], offset: [0.0; 3] };
    let high = MorkPosition { chunk: [0; 3], offset: [8.0_f32.next_down(); 3] };
    // How far past the chunk the voxels entered reach, along `axis`, on the side `sign` looks to.
    let farthest = |reads: &[VoxelPos], axis: usize, sign: i32| {
        let past = |read: &VoxelPos| [read.x, read.y, read.z][axis] * sign - if sign < 0 { 0 } else { CHUNK - 1 };
        reads.iter().map(past).max().and_then(|past| u32::try_from(past).ok()).expect("the line leaves the chunk")
    };
    let counted = reads_of(&the_farthest_aiming(), "aim");
    for axis in [0, 2] {
        let towards = |sign: f32| std::array::from_fn(|at| if at == axis { sign } else { 0.0 });
        assert_eq!(farthest(&aim_reads(low, towards(-1.0)), axis, -1), counted.sideways, "past a low face");
        assert!(farthest(&aim_reads(high, towards(1.0)), axis, 1) <= counted.sideways, "past a high face");
    }
    assert!(farthest(&aim_reads(high, [0.0, 1.0, 0.0]), 1, 1) <= counted.above, "above");
}

/// A world of voxels that stop an actor, and a record of the voxels asked about.
struct Spied<'a> {
    solid: Box<dyn Fn([i32; 3]) -> bool + 'a>,
    asked: RefCell<Vec<[i32; 3]>>,
}

impl Solids for Spied<'_> {
    fn solid(&self, voxel: [i32; 3]) -> bool {
        self.asked.borrow_mut().push(voxel);
        (self.solid)(voxel)
    }
}

impl Ladders for Spied<'_> {
    fn ladder(&self, _voxel: [i32; 3]) -> Option<Facing> {
        None
    }
}

impl<'a> Spied<'a> {
    fn new(solid: impl Fn([i32; 3]) -> bool + 'a) -> Self {
        Self { solid: Box::new(solid), asked: RefCell::default() }
    }

    /// How far above the top of the chunk at the origin the highest voxel asked about is.
    fn above_the_chunk(&self) -> u32 {
        let top = self.asked.borrow().iter().map(|voxel| voxel[1]).max().expect("something was asked");
        u32::try_from(top - (CHUNK - 1)).expect("the chunk's top was passed")
    }
}

/// The body, step and speeds the habitus validation at 30 Hz lets through that reach highest: the
/// tallest body, the largest step it allows, and the fastest jump with what is left of the chunk's edge.
fn the_highest_reaching_walker() -> MorkHabitus {
    let walker = MorkHabitus {
        lying: crate::content::MorkLying::default(),
        prone: crate::content::MorkProne::default(),
        walk_speed: 60.0,
        ground_acceleration: 1000.0,
        air_acceleration: 1000.0,
        gravity: 24.0,
        jump_speed: 60.0,
        terminal_speed: 50.0,
        step_height: 2.0,
        radius: 0.3,
        height: 4.0,
        eye_height: 3.5,
        reach: 4.0,
        flight: MorkFlight::default(),
        fly_through: MorkFlight::default(),
        climbing: MorkClimbing::default(),
    };
    assert_eq!(walker.validate(), Ok(()));
    assert_eq!(walker.validate_against_tick(30), Ok(()));
    walker
}

/// Standing on the floor at 7.5 m, the walker running at the diagonal and jumping.
fn running_jump() -> (ActorState, MoveInput) {
    let yaw = 1 << 13;
    let state = ActorState {
        position: MorkPosition { chunk: [0; 3], offset: [4.0, 7.502, 4.0] },
        velocity: [42.4, 0.0, 42.4],
        grounded: true,
        yaw,
        ..ActorState::default()
    };
    (state, MoveInput { forward: FULL_INPUT, yaw, jump: true, ..MoveInput::default() })
}

#[test]
fn a_walker_that_lifts_on_both_axes_and_jumps_reads_as_far_above_its_chunk_as_the_cap_counts() {
    // A floor, a ledge a voxel short of the largest step across x and a second across z: the walker
    // climbs both in the one tick, and the jump's velocity carries it on.
    let world = Spied::new(|[x, y, z]| y <= 14 || (x >= 9 && y <= 18) || (z >= 10 && y <= 22));
    let (state, input) = running_jump();
    let stepped = step(&the_highest_reaching_walker(), step_seconds(30), &state, input, &world);
    // On the second ledge's top, 11.5 m, and carried on by the jump into the chunk above.
    assert_eq!(stepped.position.chunk, [0, 1, 0], "both ledges were climbed: {:?}", stepped.position);
    assert!(stepped.position.offset[1] > 3.5, "{:?}", stepped.position);
    let above = world.above_the_chunk();
    let counted = reads_of(&the_highest_reaching_walker(), "movement");
    assert!(above > HELD_BY_A_STEP.above, "a step held nothing to read it in: {above}");
    assert!(above <= counted.above, "{above} voxels above the chunk is more than the cap counts");
}

#[test]
fn a_walker_at_full_speed_from_its_chunks_face_reads_as_far_beside_it_as_the_cap_counts() {
    let world = Spied::new(|[_, y, _]| y <= 14);
    let walker = the_highest_reaching_walker();
    let state = ActorState {
        position: MorkPosition { chunk: [0; 3], offset: [8.0_f32.next_down(), 7.502, 4.0] },
        velocity: [walker.walk_speed, 0.0, 0.0],
        grounded: true,
        yaw: 1 << 14,
        ..ActorState::default()
    };
    let input = MoveInput { forward: FULL_INPUT, yaw: state.yaw, ..MoveInput::default() };
    assert_eq!(step(&walker, step_seconds(30), &state, input, &world).position.chunk, [1, 0, 0]);
    let farthest = world.asked.borrow().iter().map(|voxel| voxel[0]).max().expect("something was asked");
    let beside = u32::try_from(farthest - (CHUNK - 1)).expect("the chunk's face was passed");
    assert_eq!(beside, reads_of(&walker, "movement").sideways);
}

#[test]
fn a_jump_probe_reads_as_far_above_its_chunk_as_the_cap_counts() {
    let world = Spied::new(|[x, y, _]| y <= 14 || x >= 9);
    let (state, input) = running_jump();
    assert!(!jump_clears_step(&the_highest_reaching_walker(), step_seconds(30), &state, input, &world));
    assert_eq!(world.above_the_chunk(), reads_of(&the_highest_reaching_walker(), "jump probes").above);
}

#[test]
fn level_ground_is_flat_at_the_top_of_its_voxel() {
    let (land, table) = (Land::stone(|_, _| 1), table(4, 4));
    let ramps = Ramps::new(&land, &table, 4);
    let over = |low, high, rows: &RangeInclusive<i32>| ramps.highest_surface(Footprint { low, high }, rows);
    assert_eq!(over([0, 0], [64, 64], &ROWS), Ok(Some(HEIGHT_ONE)));
    assert_eq!(over([-100, 30], [500, 30], &ROWS), Ok(Some(HEIGHT_ONE)), "a span with no width lies in a cell");
    assert_eq!(over([0, 0], [64, 64], &(3..=8)), Ok(None), "no ground in these rows");
    assert_eq!(ramps.plane_at([10, 10], &ROWS), Ok(Some(Plane { height: HEIGHT_ONE, normal: [0, RISE_ONE, 0] })));
}

#[test]
fn queries_answer_from_the_triangles_of_the_slope_under_them() {
    let (land, table) = (Land::step(0, STONE, STONE), table(4, 4));
    let ramps = Ramps::new(&land, &table, 4);
    let top = 2 * HEIGHT_ONE;
    let height = |at: [i64; 2]| ramps.plane_at(at, &ROWS).map(|plane| plane.map(|plane| plane.height));
    // Cell 0 has corners rising 64, 64, 48 and 48 over its two edges along z.
    assert_eq!(ramps.plane_at([0, 0], &ROWS), Ok(Some(Plane { height: top, normal: [16, RISE_ONE, 0] })));
    assert_eq!(height([32, 20]), Ok(Some(HEIGHT_ONE + 3584)));
    assert_eq!(height([64, 0]), Ok(Some(HEIGHT_ONE + 48 * POINT_ONE)), "a point on an edge is at its height");
    // Where the ramp ends the two cells of an edge differ in their normals, which tell which answers.
    let ended = Ok(Some(Plane { height: HEIGHT_ONE, normal: [0, RISE_ONE, 0] }));
    assert_eq!(ramps.plane_at([256, 32], &ROWS), ended, "a point on an edge in x is in the cell above it");
    let along_z = Land::new(|at| match (at.y, at.z < 0) {
        (..=0, _) | (1, true) => STONE,
        _ => AIR,
    });
    let across = Ramps::new(&along_z, &table, 4);
    assert_eq!(across.plane_at([32, 256], &ROWS), ended, "and so is one on an edge in z");
    let over = |low, high| ramps.highest_surface(Footprint { low, high }, &ROWS);
    assert_eq!(over([0, 0], [64, 64]), Ok(Some(top)), "the whole of a cell reaches its highest corner");
    assert_eq!(over([100, 0], [110, 10]), Ok(Some(HEIGHT_ONE + 2496)), "a part of it only the slope there");
    assert_eq!(over([-64, 0], [128, 64]), Ok(Some(top)), "and several cells the highest of them");
}

#[test]
fn a_picture_keeps_a_corner_down_only_where_it_needs_ground_that_is_not_held() {
    let table = table(4, 4);
    let by_corner = |land: &Land, x: i32| {
        let slope = Ramps::new(land, &table, 4).slope_by_corner(VoxelPos::new(x, 0, 0));
        slope.map(|slope| slope.rises)
    };
    let land = Land::step(0, STONE, STONE).holding(|at| at.x < 6);
    // The corners at x 3 are nearer to the column that is not held than the run of the ground
    // there, and those at x 2 are as far from it as that run.
    assert_eq!(
        [0, 1, 2, 3, 6].map(|x| by_corner(&land, x)),
        [Some([64, 64, 48, 48]), Some([48, 48, 32, 32]), Some([32, 32, 0, 0]), None, None]
    );
    // The cells 1 and 2 share the corners at x 2, and read different columns.
    assert_eq!(slope_at(&land, &table, 4, [2, 0, 0]), Err(Unknown), "movement does not guess");
    assert_eq!(rises(&land, &table, 4, [1, 0, 0]), by_corner(&land, 1));
    let all = Land::step(0, STONE, STONE);
    for x in -1..6 {
        assert_eq!(by_corner(&all, x), rises(&all, &table, 4, [x, 0, 0]), "with all held, at x {x}");
    }
}

#[test]
fn unheld_ground_is_unknown_and_never_flat() {
    let table = table(4, 4);
    let low = Land::step(0, STONE, STONE).holding(|at| at.y < 3);
    let ramps = Ramps::new(&low, &table, 4);
    let whole = Footprint { low: [0, 0], high: [64, 64] };
    assert!(ramps.highest_surface(whole, &(0..=2)).is_ok());
    assert_eq!(ramps.highest_surface(whole, &ROWS), Err(Unknown), "unheld rows may hold the highest voxel");
    assert_eq!(ramps.plane_at([0, 0], &ROWS), Err(Unknown));
    let beside = Land::step(0, STONE, STONE).holding(|at| at.x > 1);
    assert_eq!(
        Ramps::new(&beside, &table, 4).plane_at([200, 0], &(0..=2)),
        Err(Unknown),
        "a slope's blocks are held or it is unknown"
    );
}

#[test]
fn air_is_no_ground() {
    let (land, table) = (Land::new(|_| AIR), table(4, 4));
    assert_eq!(Ramps::new(&land, &table, 4).plane_at([0, 0], &ROWS), Ok(None));
}

#[test]
fn a_rise_that_meets_a_drop_at_a_corner_leaves_a_step_of_one_block() {
    // Around the corner at the origin: a column one block higher than the ground, a drop of one block
    // beside it, and the ground the two lie on, so three levels meet.
    let land = Land::stone(|x, z| match (x, z) {
        (-1, -1) => 3,
        (0, -1) => 1,
        _ => 2,
    });
    let table = table(4, 4);
    let corner_height = |level: i32, cell: [i32; 3], corner: usize| {
        let rise = rises(&land, &table, 4, cell).expect("a slope")[corner];
        (level + 1) * RISE_ONE + i32::from(rise)
    };
    let ground = corner_height(1, [0, 1, 0], 0);
    let drop = corner_height(0, [0, 0, -1], 1);
    assert_eq!(ground, 3 * RISE_ONE, "the ground meets the raised column's top");
    assert_eq!(ground - drop, RISE_ONE, "and the drop's own ground stays a block below it");
}

#[test]
fn a_rise_rounds_to_the_nearest_with_a_half_rounding_up() {
    // A run of 13 cells, and one raised column 6 cells over and 4 along from a cell's corner: its gap is
    // 7384/1024 cells, a rise of exactly 28.5 of the 64 a block is divided in, which rounds up to 29.
    let land = Land::stone(|x, z| 1 + i32::from((x, z) == (6, 4)));
    let [corner, ..] = rises(&land, &table(13, 13), 13, [0, 0, 0]).expect("a slope");
    assert_eq!(corner, 29);
}

/// A cell whose corners do not lie in one plane: the two triangles of each diagonal differ.
fn warped(diagonal: Diagonal, rises: [u8; 4]) -> Slope {
    Slope { rises, diagonal }
}

#[test]
fn a_warped_cell_answers_from_the_triangle_a_point_lies_in_on_either_diagonal() {
    let plane = |slope: Slope, u, v| slope.plane_at(u, v);
    let main = warped(Diagonal::Main, [0, 64, 16, 0]);
    assert_eq!(plane(main, 0, 32), Plane { height: 2048, normal: [64, RISE_ONE, -64] }, "above the diagonal");
    assert_eq!(plane(main, 32, 0), Plane { height: 512, normal: [-16, RISE_ONE, 16] }, "below it");
    assert_eq!(plane(main, 32, 32).height, 0, "on it the two triangles agree");
    let anti = warped(Diagonal::Anti, [0, 64, 16, 0]);
    assert_eq!(plane(anti, 10, 10), Plane { height: 800, normal: [-16, RISE_ONE, -64] }, "before the diagonal");
    assert_eq!(plane(anti, 50, 50), Plane { height: 1120, normal: [64, RISE_ONE, 16] }, "past it");
    assert_eq!(plane(anti, 32, 32).height, 2560, "on it the two triangles agree");
}

#[test]
fn a_footprint_reaches_the_highest_of_its_corners_and_where_a_diagonal_crosses_its_edges() {
    // The anti diagonal's crossing of the footprint's high edge in v is higher than any of its corners.
    let anti = warped(Diagonal::Anti, [0, 64, 16, 0]);
    assert_eq!(anti.highest_over([16, 16], [40, 40]), 2944);
    // So is the main diagonal's, a ridge here, where it enters across the footprint's low edge in v.
    let main = warped(Diagonal::Main, [64, 0, 16, 64]);
    assert_eq!(main.highest_over([10, 20], [30, 40]), 4096);
}
