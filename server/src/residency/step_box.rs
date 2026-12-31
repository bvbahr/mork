//! The box a mob waits for (`StepBox`) against what its step reads: a world that records every voxel it is
//! asked, stepped by the shared movement itself. Each side's farthest read is met exactly, so a box a voxel
//! short there fails, and none goes past it.

use std::cell::RefCell;

use mork_core::actors::position::MorkPosition;
use mork_core::content::{MorkClimbing, MorkFlight, MorkHabitus};
use mork_core::movement::{Action, ActorState, Ladders, MAX_PITCH, MorkMovementMode, MoveInput, Solids};
use mork_core::movement::{jump_clears_step, step, step_seconds};
use mork_core::world::VoxelPos;
use mork_core::world::block::{Facing, MorkBlock, MorkBlockTable};
use mork_core::world::coords::VOXEL_METRES;
use mork_core::world::slope::reach::StepBox;
use mork_core::world::slope::{Ground, Ramps};
use mork_core::world::voxel::{RampMode, Voxel};

const HZ: u32 = 30;
/// A body's chunks, one on either side of the world's zero, where voxel arithmetic turns over.
const CHUNKS: [[i32; 3]; 2] = [[0, 0, 0], [-3, -2, -1]];
/// Where in its chunk a body starts, along each axis: at either face and between.
const PLACES_M: [f32; 3] = [0.0, 3.5, 7.5];
/// How many places within a voxel each start is shifted through, so that some start meets every rounding.
const PHASES: u8 = 25;
/// The six sides of a box: the low and the high end of each axis.
const SIDES: [(usize, bool); 6] = [(0, false), (0, true), (1, false), (1, true), (2, false), (2, true)];

const NO_FLIGHT: MorkFlight = MorkFlight { able: 0, speed: 0.0, climb_speed: 0.0, acceleration: 0.0 };
const NO_CLIMBING: MorkClimbing = MorkClimbing { able: 0, speed: 0.0, climb_speed: 0.0, acceleration: 0.0, reach: 0.0 };

/// The widest, tallest and fastest of kinds that content lets load at 30 Hz. Its gravity is all but nothing
/// to its speeds, so that a tick keeps the velocity it starts with.
fn brute() -> MorkHabitus {
    MorkHabitus {
        lying: mork_core::content::MorkLying::default(),
        prone: mork_core::content::MorkProne::default(),
        walk_speed: 60.0,
        ground_acceleration: f32::MIN_POSITIVE,
        air_acceleration: f32::MIN_POSITIVE,
        gravity: 30.0,
        jump_speed: 9.0,
        terminal_speed: 60.0,
        step_height: 1.51,
        radius: 2.0,
        height: 3.9,
        eye_height: 3.5,
        reach: 1.0,
        flight: NO_FLIGHT,
        fly_through: NO_FLIGHT,
        climbing: NO_CLIMBING,
    }
}

/// One whose jump probe lifts it far past what its walk does.
fn leaper() -> MorkHabitus {
    MorkHabitus { gravity: 8.0, air_acceleration: 10.0, ..brute() }
}

/// A slow climber with arms longer than it moves in a tick, to every side.
fn climber() -> MorkHabitus {
    MorkHabitus {
        walk_speed: 3.0,
        jump_speed: 0.0,
        terminal_speed: 3.0,
        step_height: 0.5,
        radius: 0.35,
        height: 1.8,
        eye_height: 1.6,
        reach: 6.4,
        climbing: MorkClimbing { able: 1, speed: 2.0, climb_speed: 2.0, acceleration: 20.0, reach: 0.5 },
        ..brute()
    }
}

/// The voxels of a world that were asked for, and what stands where: a rule of the voxel relative to the
/// one the body's feet started in.
struct Recorder<S, L> {
    feet: [i32; 3],
    solid: S,
    ladder: L,
    asked: RefCell<Vec<[i32; 3]>>,
}

impl<S: Fn([i32; 3]) -> bool, L: Fn([i32; 3]) -> Option<Facing>> Recorder<S, L> {
    fn note(&self, voxel: [i32; 3]) -> [i32; 3] {
        self.asked.borrow_mut().push(voxel);
        std::array::from_fn(|axis| voxel[axis] - self.feet[axis])
    }
}

impl<S: Fn([i32; 3]) -> bool, L: Fn([i32; 3]) -> Option<Facing>> Solids for Recorder<S, L> {
    fn solid(&self, voxel: [i32; 3]) -> bool {
        (self.solid)(self.note(voxel))
    }
}

impl<S: Fn([i32; 3]) -> bool, L: Fn([i32; 3]) -> Option<Facing>> Ladders for Recorder<S, L> {
    fn ladder(&self, voxel: [i32; 3]) -> Option<Facing> {
        (self.ladder)(self.note(voxel))
    }
}

/// What moving reads of the world: the jump probe and the step.
fn tick<S: Solids + Ladders>(habitus: &MorkHabitus, state: &ActorState, input: MoveInput, world: &S) {
    let dt = step_seconds(HZ);
    let _ = jump_clears_step(habitus, dt, state, input, world);
    let _ = step(habitus, dt, state, input, world);
}

#[allow(clippy::cast_possible_truncation)] // a voxel within a few chunks
fn voxel_of(metres: f32) -> i32 {
    (metres / VOXEL_METRES).floor() as i32
}

/// The first and the last voxel, in the world, of a box from `low` to `high` metres in `chunk`, those whose
/// faces lie on its sides among them, as a ray that ends on a face enters the voxel behind it.
fn voxels(chunk: [i32; 3], (low, high): ([f32; 3], [f32; 3])) -> ([i32; 3], [i32; 3]) {
    (
        std::array::from_fn(|axis| (chunk[axis] << 4) + voxel_of(low[axis])),
        std::array::from_fn(|axis| (chunk[axis] << 4) + voxel_of(high[axis])),
    )
}

/// Runs the movement reads from every start: each chunk, place and phase, with the body in `state` and the voxels
/// around its feet as `solid` and `ladder` say. Every voxel asked lies in the box, in its voxels and in its
/// chunks; `met` gathers the sides whose last voxel was asked. The most chunks above its own any read went.
fn reads_stay_inside(
    habitus: &MorkHabitus,
    state: ActorState,
    input: MoveInput,
    solid: impl Fn([i32; 3]) -> bool,
    ladder: impl Fn([i32; 3]) -> Option<Facing>,
    met: &mut [bool; 6],
) -> i32 {
    let read = StepBox::of(habitus, HZ, 0);
    let mut above = 0;
    for chunk in CHUNKS {
        for place in PLACES_M {
            for phase in 0..PHASES {
                let shift = f32::from(phase) / f32::from(PHASES) * VOXEL_METRES;
                let position = MorkPosition { chunk, offset: [place + shift; 3] };
                let feet = position.voxel();
                let world = Recorder { feet, solid: &solid, ladder: &ladder, asked: RefCell::new(Vec::new()) };
                tick(habitus, &ActorState { position, ..state }, input, &world);
                let (first, last) = voxels(chunk, read.corners(position.offset));
                let (low, high) = read.chunks(&position);
                let (low, high) = ([low.x, low.y, low.z], [high.x, high.y, high.z]);
                for voxel in world.asked.into_inner() {
                    above = above.max((voxel[1] >> 4) - chunk[1]);
                    for axis in 0..3 {
                        let inside = (first[axis]..=last[axis]).contains(&voxel[axis])
                            && (low[axis]..=high[axis]).contains(&(voxel[axis] >> 4));
                        assert!(
                            inside,
                            "axis {axis}: a tick at {position:?} read voxel {voxel:?}, outside the box's {first:?} to \
                             {last:?} in chunks {low:?} to {high:?}"
                        );
                        met[axis * 2] |= voxel[axis] == first[axis];
                        met[axis * 2 + 1] |= voxel[axis] == last[axis];
                    }
                }
            }
        }
    }
    above
}

fn assert_met(met: [bool; 6], sides: &[(usize, bool)], what: &str) {
    for &(axis, high) in sides {
        assert!(met[axis * 2 + usize::from(high)], "{what}: no tick read the box's last voxel on {axis}, high {high}");
    }
}

fn running(habitus: &MorkHabitus, velocity: [f32; 3], grounded: bool) -> ActorState {
    ActorState { velocity: velocity.map(|part| part * habitus.walk_speed), grounded, ..ActorState::default() }
}

const fn nothing(_: [i32; 3]) -> Option<Facing> {
    None
}

#[test]
fn a_walk_along_a_diagonal_reads_to_the_boxs_sides_and_no_further() {
    let habitus = brute();
    let mut met = [false; 6];
    for (x, z) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        let floor = |at: [i32; 3]| at[1] < 0;
        let state = running(&habitus, [x, 0.0, z], true);
        reads_stay_inside(&habitus, state, MoveInput::neutral(), floor, nothing, &mut met);
    }
    assert_met(met, &[(0, false), (0, true), (2, false), (2, true)], "walking");
}

#[test]
fn climbing_two_ledges_at_once_on_a_jump_reads_to_the_boxs_top() {
    let habitus = brute();
    let mut met = [false; 6];
    // A ledge three voxels up ahead along x and six along z, so that one tick climbs both and then rises.
    for under in [0, 1, 2] {
        let ledges =
            move |at: [i32; 3]| at[1] < 0 || (at[0] >= 8 - under && at[1] < 3) || (at[2] >= 8 - under && at[1] < 6);
        let state = running(&habitus, [1.0, 0.0, 1.0], true);
        let jump = MoveInput { jump: true, ..MoveInput::neutral() };
        reads_stay_inside(&habitus, state, jump, ledges, nothing, &mut met);
    }
    assert_met(met, &[(1, true)], "up a ledge");
}

/// The kind content lets load that reads highest: the tallest body, the largest step and the fastest rise
/// with what that leaves of the chunk's edge, keeping the velocity it starts a tick with.
fn towering() -> MorkHabitus {
    MorkHabitus { gravity: 24.0, jump_speed: 60.0, step_height: 2.0, radius: 0.3, height: 4.0, ..brute() }
}

#[test]
fn a_climb_of_two_ledges_still_rising_reads_into_the_second_chunk_above() {
    let habitus = towering();
    assert_eq!((habitus.validate(), habitus.validate_against_tick(HZ)), (Ok(()), Ok(())));
    let mut met = [false; 6];
    // Already rising, as a body put back from a save can be, so that no jump is asked for.
    let yaw = 1 << 13;
    let state = ActorState { velocity: [42.4, 60.0, 42.4], grounded: true, yaw, ..ActorState::default() };
    let input = MoveInput { forward: 127, yaw, ..MoveInput::neutral() };
    // A ledge four voxels up ahead along x and eight along z.
    let ledges = |at: [i32; 3]| at[1] < 0 || (at[0] >= 1 && at[1] < 4) || (at[2] >= 2 && at[1] < 8);
    let above = reads_stay_inside(&habitus, state, input, ledges, nothing, &mut met);
    assert_eq!(above, 2, "no tick read into the second chunk above");
}

#[test]
fn a_jump_probe_reads_to_the_boxs_top_at_its_apex() {
    let habitus = leaper();
    let mut met = [false; 6];
    // A wall no jump clears, so that the probe lifts all the way to its apex.
    let wall = |at: [i32; 3]| at[1] < 0 || at[0] >= 5;
    let ahead = MoveInput { forward: 127, yaw: 1 << 14, ..MoveInput::neutral() };
    reads_stay_inside(&habitus, running(&habitus, [1.0, 0.0, 0.0], true), ahead, wall, nothing, &mut met);
    assert_met(met, &[(1, true)], "a jump probe");
}

#[test]
fn a_fall_at_terminal_speed_reads_to_the_boxs_bottom() {
    let habitus = brute();
    let mut met = [false; 6];
    let state = running(&habitus, [0.0, -1.0, 0.0], false);
    reads_stay_inside(&habitus, state, MoveInput::neutral(), |_| false, nothing, &mut met);
    assert_met(met, &[(1, false)], "falling");
}

#[test]
fn a_grab_reads_along_the_look_to_the_boxs_sides_top_and_bottom() {
    let habitus = climber();
    let mut met = [false; 6];
    let quarter = 1 << 14;
    for (yaw, pitch) in
        [(0, 0), (quarter, 0), (2 * quarter, 0), (3 * quarter, 0), (0, i16::MAX / 2 + 1), (0, -(i16::MAX / 2 + 1))]
    {
        let grab = MoveInput { action: Action::Grab, grabbing: true, yaw, pitch, ..MoveInput::neutral() };
        reads_stay_inside(&habitus, ActorState::default(), grab, |_| false, nothing, &mut met);
    }
    assert_met(met, &SIDES, "a grab");
}

#[test]
fn a_climb_to_a_ladders_top_stays_inside_the_box() {
    let habitus = climber();
    let mut met = [false; 6];
    // A run of ladder on the wall ahead, from below the feet to six voxels over them.
    let wall = |at: [i32; 3]| at[2] >= 2;
    let run = |at: [i32; 3]| (at[2] == 1 && (-4..6).contains(&at[1])).then(|| Facing::of_shape(1).expect("a ladder"));
    let held = ActorState { mode: MorkMovementMode::Climb, ladder: Facing::of_shape(1), ..ActorState::default() };
    for forward in [127, -127] {
        let input = MoveInput { forward, ..MoveInput::neutral() };
        reads_stay_inside(&habitus, held, input, wall, run, &mut met);
    }
}

/// Ground level with a cell, raised a block from two columns past it along x, which records what a slope
/// asks of it.
struct Step {
    cell: [i32; 3],
    asked: RefCell<Vec<[i32; 3]>>,
}

impl Ground for Step {
    fn voxel(&self, at: VoxelPos) -> Option<Voxel> {
        self.asked.borrow_mut().push([at.x, at.y, at.z]);
        let [x, y, _] = self.cell;
        let solid = at.y <= y || (at.y == y + 1 && at.x >= x + 2);
        Voxel::new(u16::from(solid), RampMode::Default)
    }
}

#[test]
fn the_box_of_a_content_with_ramps_holds_what_the_slope_under_its_farthest_read_is_made_of() {
    /// The longest run content could be given; none has one yet (`RAMPS_OPEN`).
    const RUN: u8 = 5;
    let mut table = MorkBlockTable { kinds: 2, ..MorkBlockTable::default() };
    table.blocks[1] = MorkBlock { opaque: 1, solid: 1, ramp_length: RUN, ..MorkBlock::default() };
    for habitus in [brute(), leaper(), climber()] {
        let (bare, ramped) = (StepBox::of(&habitus, HZ, 0), StepBox::of(&habitus, HZ, RUN));
        for place in PLACES_M {
            let offset = [place; 3];
            let (first, last) = voxels([0; 3], bare.corners(offset));
            let (bound_first, bound_last) = voxels([0; 3], ramped.corners(offset));
            for corner in 0..8 {
                let at: [i32; 3] =
                    std::array::from_fn(|axis| if corner & (1 << axis) == 0 { first[axis] } else { last[axis] });
                let ground = Step { cell: at, asked: RefCell::new(Vec::new()) };
                let ramps = Ramps::new(&ground, &table, RUN);
                ramps.slope(VoxelPos::new(at[0], at[1], at[2])).expect("all of it is held");
                let asked = ground.asked.into_inner();
                let reached =
                    |axis: usize, far: fn(i32, i32) -> i32| asked.iter().map(|voxel| voxel[axis]).fold(at[axis], far);
                for axis in 0..3 {
                    let (low, high) = (reached(axis, i32::min), reached(axis, i32::max));
                    assert!(
                        low >= bound_first[axis] && high <= bound_last[axis],
                        "axis {axis}: the slope at {at:?} read {low} to {high}, outside {bound_first:?} to {bound_last:?}"
                    );
                }
                // And it does ask that far: the run beside, and two above.
                assert_eq!(reached(0, i32::max), at[0] + i32::from(RUN));
                assert_eq!(reached(1, i32::max), at[1] + 2);
            }
        }
    }
}

/// Faceted ground that records every chunk and ladder voxel asked during a step.
struct FacetRecorder<L> {
    chunk: mork_core::movement::facets::ChunkGround,
    chunks: RefCell<Vec<mork_core::world::ChunkPos>>,
    ladders: L,
}

impl<L> mork_core::movement::facets::Ground for FacetRecorder<L> {
    fn chunk(&self, at: mork_core::world::ChunkPos) -> Option<&mork_core::movement::facets::ChunkGround> {
        self.chunks.borrow_mut().push(at);
        Some(&self.chunk)
    }
}

impl<L: Fn([i32; 3]) -> Option<Facing>> Ladders for FacetRecorder<L> {
    fn ladder(&self, voxel: [i32; 3]) -> Option<Facing> {
        self.chunks.borrow_mut().push(VoxelPos::new(voxel[0], voxel[1], voxel[2]).chunk());
        (self.ladders)(voxel)
    }
}

/// `ground` with a floor under a body that starts at `voxel`, and a wall just ahead of it that no jump clears.
fn walled(
    mut ground: mork_core::movement::facets::ChunkGround,
    voxel: i32,
) -> mork_core::movement::facets::ChunkGround {
    use mork_core::movement::facets::Mark;

    for a in 0..16 {
        for b in 0..16 {
            ground.set_mark([a, usize::try_from((voxel + 15) % 16).expect("in a chunk"), b], Some(Mark::Whole));
            ground.set_mark([a, b, usize::try_from((voxel + 2) % 16).expect("in a chunk")], Some(Mark::Whole));
        }
    }
    ground
}

#[test]
fn faceted_step_box_covers_every_chunk_read_by_facet_step() {
    use mork_core::movement::facets::{self, ChunkGround, Limit, NODES, Reach};

    let open = ChunkGround::new([-256; NODES]);
    // A realistic zombie-speed walker whose terminal fall slides sideways faster than its walk.
    let walker = MorkHabitus {
        lying: mork_core::content::MorkLying::default(),
        prone: mork_core::content::MorkProne::default(),
        walk_speed: 4.0,
        ground_acceleration: 30.0,
        air_acceleration: 8.0,
        gravity: 24.0,
        jump_speed: 8.0,
        terminal_speed: 40.0,
        step_height: 0.5,
        radius: 0.35,
        height: 1.8,
        eye_height: 1.6,
        reach: 3.0,
        flight: NO_FLIGHT,
        fly_through: NO_FLIGHT,
        climbing: NO_CLIMBING,
    };
    let mut cells = facets::Cells::new(Limit::FIFTY_DEGREES);
    // Every half metre, so that some start has each side of the box just over a chunk's edge.
    let (mut blocked, mut climbed) = (0, 0);
    let mut stays_inside = |habitus: &MorkHabitus, state: ActorState, input, chunk: ChunkGround, run: Option<i32>| {
        assert!(state.position.is_valid(), "a start within its chunk: {:?}", state.position);
        let reach = Reach::of(habitus, HZ, Limit::FIFTY_DEGREES);
        let read = StepBox::of_faceted(&reach, HZ);
        let world = FacetRecorder {
            chunk,
            chunks: RefCell::new(Vec::new()),
            ladders: move |at: [i32; 3]| Facing::of_shape(1).filter(|_| run == Some(at[2])),
        };
        let after = facets::step_jumping_actor(&mut cells, &reach, &state, input, &world).state;
        let (low, high) = read.chunks(&state.position);
        for asked in world.chunks.into_inner() {
            assert!(
                (low.x..=high.x).contains(&asked.x)
                    && (low.y..=high.y).contains(&asked.y)
                    && (low.z..=high.z).contains(&asked.z),
                "facet step (state={state:?}) read chunk {asked:?} outside StepBox {low:?}..={high:?}"
            );
        }
        after
    };
    for chunk in CHUNKS {
        for voxel in 0..16_u8 {
            let (place, voxel) = (f32::from(voxel) * VOXEL_METRES, i32::from(voxel));
            let position = MorkPosition { chunk, offset: [place; 3] };
            for habitus in [walker, climber()] {
                let falling = ActorState {
                    position,
                    velocity: [0.0, -habitus.terminal_speed, 0.0],
                    grounded: false,
                    ..ActorState::default()
                };
                stays_inside(&habitus, falling, MoveInput::neutral(), open.clone(), None);
                let walking = ActorState {
                    position,
                    velocity: [habitus.walk_speed, 0.0, habitus.walk_speed],
                    grounded: true,
                    ..ActorState::default()
                };
                let diagonal = MoveInput { forward: 127, yaw: 1 << 13, ..MoveInput::neutral() };
                stays_inside(&habitus, walking, diagonal, open.clone(), None);
                // Along the level, straight up and straight down: the eyes' ray reads farthest past the body each way.
                for pitch in [0, MAX_PITCH, -MAX_PITCH] {
                    let grab =
                        MoveInput { action: Action::Grab, grabbing: true, yaw: 1 << 14, pitch, ..MoveInput::neutral() };
                    stays_inside(&habitus, ActorState { position, ..ActorState::default() }, grab, open.clone(), None);
                }
            }

            let wall = walled(open.clone(), voxel);
            // The last starts carry over into the next chunk along z.
            let position = position.moved([0.0, 0.0, 0.6]).expect("a short way");
            let at_wall = ActorState {
                position,
                velocity: [0.0, 0.0, walker.walk_speed],
                grounded: true,
                ..ActorState::default()
            };
            let ahead = MoveInput { forward: 127, ..MoveInput::neutral() };
            let after = stays_inside(&walker, at_wall, ahead, wall, None);
            blocked += u32::from(after.velocity[2] == 0.0 && after.grounded);

            // Held on a ladder that runs on above and below.
            let held = ActorState {
                position,
                mode: MorkMovementMode::Climb,
                ladder: Facing::of_shape(1),
                velocity: [0.0, 0.0, 0.5],
                ..ActorState::default()
            };
            // The voxel the body's far side along z is in.
            let run = Some((chunk[2] << 4) + voxel + 1);
            for forward in [127, -127] {
                let input = MoveInput { forward, ..MoveInput::neutral() };
                let after = stays_inside(&climber(), held, input, open.clone(), run);
                climbed +=
                    u32::from(after.mode == MorkMovementMode::Climb && position.to(&after.position)[1].abs() > 0.01);
            }
        }
    }
    assert_eq!((blocked, climbed), (32, 64), "walls that stop a jump and ladders that are climbed");
}
