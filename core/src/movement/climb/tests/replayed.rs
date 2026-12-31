//! A climb as the predictor replays it, through `Predictor`, its bases and its rebases: the state the server steps to
//! against the state the client shows, which must be the same to the bit where the client has the server's word.

use std::cell::Cell;

use super::*;
use crate::build::{self, Build, Look};
use crate::content::MorkHabitus;
use crate::content::tests_support::{test_block, test_shared};
use crate::held::Held;
use crate::predict::{Base, Crowd, Other, Predictor, Rules, Sent, Shown, Terrain};
use crate::replica::{ChunkHeld, Collision};
use crate::world::block::{AIR, MorkBlockId, MorkBlockTable};
use crate::world::voxel::Voxel;
use crate::world::{ChunkPos, VoxelPos};

/// The tick the first base is after.
const FIRST: u64 = 100;

/// The world a replay reads: the rig, and voxels the client cannot vouch for.
pub(super) struct Replayed<'a> {
    rig: &'a Rig,
    table: MorkBlockTable,
    stone: MorkBlockId,
    unready: Vec<[i32; 3]>,
    gap: Cell<bool>,
}

impl<'a> Replayed<'a> {
    pub(super) fn of(rig: &'a Rig) -> Self {
        Self {
            rig,
            table: test_shared().table(),
            stone: test_block("stone"),
            unready: Vec::new(),
            gap: Cell::new(false),
        }
    }

    fn at(&self, voxel: [i32; 3]) -> MorkBlockId {
        if self.rig.scene.solid(voxel) { self.stone } else { AIR }
    }
}

impl Solids for Replayed<'_> {
    fn solid(&self, voxel: [i32; 3]) -> bool {
        if self.unready.contains(&voxel) {
            self.gap.set(true);
            return true;
        }
        self.rig.solid(voxel)
    }
}

impl Ladders for Replayed<'_> {
    fn ladder(&self, voxel: [i32; 3]) -> Option<Facing> {
        self.rig.ladder(voxel)
    }
}

impl Terrain for Replayed<'_> {
    fn gap(&self) -> bool {
        self.gap.get()
    }

    fn clear_gap(&self) {
        self.gap.set(false);
    }

    fn table(&self) -> &MorkBlockTable {
        &self.table
    }

    fn collision(&self, at: VoxelPos) -> Collision {
        let voxel = [at.x, at.y, at.z];
        if self.unready.contains(&voxel) {
            Collision::Unready
        } else {
            Collision::Voxel(Voxel::bare(self.at(voxel)).expect("it fits"))
        }
    }

    fn voxel(&self, at: VoxelPos) -> Option<Voxel> {
        Voxel::bare(self.at([at.x, at.y, at.z]))
    }

    fn chunk_held(&self, _chunk: ChunkPos) -> ChunkHeld {
        ChunkHeld::Resident(0)
    }

    fn heard_version(&self, _chunk: ChunkPos) -> Option<u32> {
        Some(0)
    }
}

impl Crowd for Replayed<'_> {
    fn others(&self) -> impl Iterator<Item = Other<'_>> {
        std::iter::empty()
    }

    fn told_incomplete(&self) -> bool {
        false
    }
}

fn rules(habitus: &MorkHabitus) -> Rules<'_> {
    Rules { habitus, step_seconds: DT, stale_after_ticks: 8 }
}

fn base(tick: u64, state: ActorState, held: Held, applied_seq: u32) -> Base {
    Base { tick, state, held, applied_seq, refused_seq: 0, stalled_seq: 0 }
}

fn predicted(shown: Shown) -> ActorState {
    match shown {
        Shown::Predicted(state) => state,
        Shown::Authority(why) => panic!("the server's pose was shown: {why:?}"),
    }
}

/// A player's course through ticks: the server's state, stepped from its own exact numbers, and a predictor that
/// is told the server's state after each tick as a snapshot tells it, and replays the input sent for the next.
pub(super) struct Course {
    predictor: Predictor,
    habitus: MorkHabitus,
    pub(super) server: ActorState,
    held: Held,
    ticks: u32,
}

impl Course {
    pub(super) fn begin(habitus: MorkHabitus, start: ActorState) -> Self {
        let mut predictor = Predictor::new();
        predictor.begin_world(8, &MorkBlockTable::default());
        Self { predictor, habitus, server: start, held: Held::facing(0, 0), ticks: 0 }
    }

    /// One tick on: the server's state and the one the client shows of it, from the base the server's word before it
    /// makes.
    pub(super) fn next(&mut self, world: &Replayed<'_>, input: MoveInput) -> (ActorState, ActorState) {
        let seq = self.ticks + 1;
        let tick = FIRST + u64::from(self.ticks);
        let rules = rules(&self.habitus);
        self.predictor.rebase(&base(tick, self.server, self.held, self.ticks), tick, &rules, world);
        self.predictor.record(Sent { seq, stamp: tick + 1, input, build: None });
        let shown =
            predicted(self.predictor.rebase(&base(tick, self.server, self.held, self.ticks), tick + 1, &rules, world));
        self.server = step(&self.habitus, DT, &self.server, input, world);
        self.held.apply(input);
        self.ticks += 1;
        (self.server, shown)
    }

    /// Every tick of `inputs`, and the first where the client shows other than the server has.
    pub(super) fn through(&mut self, world: &Replayed<'_>, inputs: &[MoveInput]) -> Option<String> {
        for (at, &input) in inputs.iter().enumerate() {
            let (server, shown) = self.next(world, input);
            if server != shown {
                return Some(format!("tick {at} with {input:?}:\n  server {server:?}\n  shown  {shown:?}"));
            }
        }
        None
    }
}

/// What the client shows one tick after a snapshot of `state`, which tells its player's exact state, for `input`.
pub(super) fn replayed(rig: &Rig, state: ActorState, input: MoveInput) -> ActorState {
    Course::begin(habitus(), state).next(&Replayed::of(rig), input).1
}

fn neutral(yaw: u16) -> MoveInput {
    MoveInput { yaw, ..MoveInput::neutral() }
}

/// `grab` then `count` ticks of holding still.
fn grab_and_hold(yaw: u16, count: usize) -> Vec<MoveInput> {
    std::iter::once(GRAB(yaw)).chain(std::iter::repeat_n(neutral(yaw), count)).collect()
}

/// A body of `habitus` stood at `at` (x, y, z) metres.
fn stood_at(at: [f32; 3]) -> ActorState {
    ActorState { position: MorkPosition::at_metres(at.map(f64::from)).expect("a place"), ..standing_at(at[X], at[Z]) }
}

/// A grab in the corner a ceiling makes with the run's wall: the pull reaches its line and the replay shows the server's.
#[test]
fn a_grab_in_the_plus_x_corner_of_a_ceiling_pulls_to_its_line_and_the_replay_shows_what_the_server_did() {
    let mut rig = tall(1);
    rig.scene.solid.push(([8, 12, 7], [8, 12, 7]));
    let world = Replayed::of(&rig);
    let mut course = Course::begin(habitus(), stood_at([3.701_06, 4.200_995, 4.25]));
    let disagreed = course.through(&world, &grab_and_hold(yaw_of(1), 20));
    let (line, _) = near(1, COLUMN, habitus().radius);
    let held = course.server;
    assert_eq!(held.mode, MorkMovementMode::Climb, "it keeps hold: {held:?}");
    assert!((metres(&held)[X] - line).abs() < 0.001, "the pull reached its line {line}: {:?}", metres(&held));
    assert!(!overlaps_solid(&habitus(), &held.position, &world), "and it is not embedded: {:?}", metres(&held));
    assert_eq!(disagreed, None);
}

/// A body whose radius leaves a skin's room to each of the shaft's walls, told a few quanta off its middle: taking
/// hold, and held.
#[test]
fn a_climb_in_a_shaft_a_skin_wider_than_the_body_stays_clear_of_both_walls_and_the_replay_shows_the_server() {
    let narrow = MorkHabitus { radius: 0.250_55, ..habitus() };
    let mut rig = tall(0);
    for column in [COLUMN[0] - 1, COLUMN[0] + 1] {
        rig.scene.solid.push(([column, BASE_ROW, COLUMN[1] - 2], [column, BASE_ROW + 11, COLUMN[1]]));
    }
    let world = Replayed::of(&rig);
    let x = at(COLUMN[0]) + 0.250_44;
    let (_, z) = near(0, COLUMN, 0.5);
    let line = at(COLUMN[1] + 1) - narrow.radius;
    let held = ActorState { position: stood_at([x, FLOOR_Y + 0.5, line]).position, ..held_at(0.0) };
    for (name, start, script) in
        [("taking hold", stood_at([x, FLOOR_Y, z]), grab_and_hold(0, 20)), ("held", held, vec![up(0); 20])]
    {
        let mut course = Course::begin(narrow, start);
        assert!(
            !overlaps_solid(&narrow, &course.server.position, &world),
            "{name}: the body fits the shaft as it stands"
        );
        let mut embedded = None;
        let mut disagreed = None;
        for &input in &script {
            let (server, shown) = course.next(&world, input);
            if overlaps_solid(&narrow, &shown.position, &world) {
                embedded.get_or_insert(format!("{:?}", metres(&shown)));
            }
            if server != shown {
                disagreed.get_or_insert(format!("server {server:?}\n  shown  {shown:?}"));
            }
        }
        assert_eq!(course.server.mode, MorkMovementMode::Climb, "{name}: it keeps hold");
        assert_eq!(
            (embedded, disagreed),
            (None, None),
            "{name}: embedded in a wall in the replay, or disagreed with the server"
        );
    }
}

/// A grab under a ceiling from a body just clear of it: the replay starts from the server's exact state and comes to
/// it.
#[test]
fn a_grab_under_a_ceiling_is_shown_as_the_server_stepped_it() {
    let mut rig = tall(0);
    rig.scene.solid.push(([7, 12, 7], [7, 12, 8]));
    let world = Replayed::of(&rig);
    let mut course = Course::begin(habitus(), stood_at([4.25, 4.200_995, 3.700_995]));
    assert_eq!(course.through(&world, &grab_and_hold(0, 3)), None);
    assert_eq!(course.server.mode, MorkMovementMode::Climb, "it took hold");
}

/// A build the replay has yet to take is not in its world at the base, whatever it has judged of it: the base is the
/// server's, not the world's to move.
#[test]
fn a_base_inside_a_build_the_replay_has_yet_to_take_is_shown_as_it_was_told() {
    let rig = Rig { scene: floor(), ladders: Vec::new() };
    let world = Replayed::of(&rig);
    let habitus = habitus();
    let rules = rules(&habitus);
    let standing = standing_at(2.0, 2.0);
    let eye = build::eyes(&standing.position, habitus.eye_height).expect("in the world");
    let (from, to) = (MorkPosition::of_voxel_centre([4, 7, 7]), MorkPosition::of_voxel_centre([4, 8, 7]));
    let point = from.moved(from.to(&to).map(|part| part * 0.49)).expect("near");
    let look = Look::along(eye.to(&point)).expect("a direction");
    let mut predictor = Predictor::new();
    predictor.begin_world(8, &MorkBlockTable::default());
    let held = Held::facing(0, 0);
    predictor.rebase(&base(FIRST, standing, held, 0), FIRST, &rules, &world);
    let place = Build::Place { at: VoxelPos::new(4, 8, 7), block: test_block("stone"), look };
    predictor.record(Sent { seq: 1, stamp: FIRST + 3, input: MoveInput::neutral(), build: Some(place) });
    predictor.rebase(&base(FIRST, standing, held, 0), FIRST + 4, &rules, &world);
    assert!(
        predictor.entry(1).is_some_and(|entry| entry.writes()),
        "the build landed in the replay and is laid over it"
    );
    // A base 1.1 mm, past the skin, into the face of the block that build places.
    let x = 2.0011 - habitus.radius;
    let overlapping = stood_at([x, 4.0, 3.75]);
    let shown = predicted(predictor.rebase(&base(FIRST + 4, overlapping, held, 0), FIRST + 4, &rules, &world));
    assert_eq!(shown, overlapping, "the base is shown as it was told");
}

/// A voxel the client cannot vouch for is answered as solid, and a replay of no steps reads none of it: it moves nothing.
#[test]
fn a_base_inside_a_voxel_the_client_cannot_vouch_for_is_shown_as_it_was_told() {
    let rig = Rig { scene: floor(), ladders: Vec::new() };
    let mut world = Replayed::of(&rig);
    world.unready.push([4, 8, 7]);
    let habitus = habitus();
    let overlapping = stood_at([2.0011 - habitus.radius, 4.0, 3.75]);
    let mut predictor = Predictor::new();
    predictor.begin_world(8, &MorkBlockTable::default());
    let shown =
        predicted(predictor.rebase(&base(FIRST, overlapping, Held::facing(0, 0), 0), FIRST, &rules(&habitus), &world));
    assert_eq!(shown, overlapping, "the base is shown as it was told");
}

/// A body that flies through solids is held to none, so a base inside one is where the server held it.
#[test]
fn a_base_flying_through_a_solid_is_shown_as_it_was_told() {
    let mut rig = Rig { scene: floor(), ladders: Vec::new() };
    rig.scene.solid.push(([4, 8, 7], [4, 8, 7]));
    let world = Replayed::of(&rig);
    let habitus = habitus();
    let flying = ActorState { mode: MorkMovementMode::FlyThrough, ..stood_at([2.0011 - habitus.radius, 4.0, 3.75]) };
    let mut predictor = Predictor::new();
    predictor.begin_world(8, &MorkBlockTable::default());
    let shown =
        predicted(predictor.rebase(&base(FIRST, flying, Held::facing(0, 0), 0), FIRST, &rules(&habitus), &world));
    assert_eq!(shown, flying, "the base is shown as it was told");
}

/// A grab by a body a hair from a ledge's face, as a body stood clear of it can be: the pull along the ledge's face
/// keeps it clear, and the replay shows what the server did.
#[test]
fn a_grab_beside_a_ledge_s_face_is_shown_as_the_server_stepped_it() {
    let mut rig = tall(0);
    rig.scene.solid.push(([COLUMN[0] + 1, BASE_ROW + 2, COLUMN[1]], [COLUMN[0] + 1, BASE_ROW + 2, COLUMN[1]]));
    let world = Replayed::of(&rig);
    let (x, z) = near(0, COLUMN, 0.6);
    let state = ActorState { position: standing_at(4.200_995, z).position, ..standing_at(x, z) };
    let mut course = Course::begin(habitus(), state);
    let disagreed = course.through(&world, &grab_and_hold(0, 0));
    assert_eq!(course.server.mode, MorkMovementMode::Climb, "it took hold");
    assert!(!overlaps_solid(&habitus(), &course.server.position, &world), "and stands clear of the ledge");
    assert_eq!(disagreed, None);
}
