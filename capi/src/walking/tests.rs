//! The walk's tests: what it shows the player for the server's words, on a floor of its own.

use std::cell::Cell;

use mork_core::build::Build;
use mork_core::movement::{Action, Ladders, MoveInput, Solids};
use mork_core::predict::State;
use mork_core::protocol::{ActorWire, ActorsHeader, ExactBody, Message, told_position};
use mork_core::replica::{ChunkHeld, Collision};
use mork_core::world::block::{AIR, MorkBlockId};
use mork_core::world::block::{Facing, MORK_SHAPE_LADDER_FIRST};
use mork_core::world::voxel::Voxel;
use mork_core::world::{ChunkPos, VoxelPos};

use super::*;

mod ladder;

struct Floor {
    table: MorkBlockTable,
    stone: MorkBlockId,
    gap: Cell<bool>,
    /// The block of the run of ladder that stands in the voxel column (8, 8), facing +z, over `run`'s rows, if one does.
    ladder: Option<MorkBlockId>,
    run: std::ops::Range<i32>,
    /// A wall of stone behind the run, as high as it is: a roof for a climber to walk off onto.
    walled: bool,
    /// The floor is a chunk the client does not hold yet.
    unready: bool,
}

impl Floor {
    fn new(table: &MorkBlockTable, stone: MorkBlockId, ladder: Option<MorkBlockId>) -> Self {
        Self { table: *table, stone, gap: Cell::new(false), ladder, run: 8..16, walled: false, unready: false }
    }

    fn at(&self, at: VoxelPos) -> MorkBlockId {
        let on_the_run = at.x == 8 && at.z == 8 && self.run.contains(&at.y);
        let in_the_wall = self.walled && (4..12).contains(&at.x) && (9..13).contains(&at.z) && (8..16).contains(&at.y);
        match self.ladder {
            Some(rung) if on_the_run => rung,
            _ if at.y < 8 || in_the_wall => self.stone,
            _ => AIR,
        }
    }

    /// Reads a voxel as a replay does: a gap, where the floor is not held.
    fn read(&self, at: VoxelPos) -> Collision {
        if self.unready && at.y < 8 {
            self.gap.set(true);
            return Collision::Unready;
        }
        Collision::Voxel(Voxel::bare(self.at(at)).expect("it fits"))
    }
}

impl Solids for Floor {
    fn solid(&self, voxel: [i32; 3]) -> bool {
        match self.read(VoxelPos::new(voxel[0], voxel[1], voxel[2])) {
            Collision::Voxel(voxel) => self.table.solid(voxel.block()),
            _ => true,
        }
    }
}

impl Ladders for Floor {
    fn ladder(&self, voxel: [i32; 3]) -> Option<Facing> {
        match self.read(VoxelPos::new(voxel[0], voxel[1], voxel[2])) {
            Collision::Voxel(voxel) => self.table.ladder(voxel.block()),
            _ => None,
        }
    }
}

impl Terrain for Floor {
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
        self.read(at)
    }

    fn voxel(&self, at: VoxelPos) -> Option<Voxel> {
        Voxel::bare(self.at(at))
    }

    fn chunk_held(&self, _chunk: ChunkPos) -> ChunkHeld {
        ChunkHeld::Resident(0)
    }

    fn heard_version(&self, _chunk: ChunkPos) -> Option<u32> {
        Some(0)
    }
}

impl Crowd for Floor {
    fn others(&self) -> impl Iterator<Item = mork_core::predict::Other<'_>> {
        std::iter::empty()
    }

    fn told_incomplete(&self) -> bool {
        false
    }
}

#[test]
fn the_lead_margin_is_the_clients_own_and_outlasts_a_session() {
    let (rtt, allowed, hz) = (Some(100_000_000), 8, 30);
    let mut plain = Walking::new(0);
    let mut margined = Walking::new(2);
    assert_eq!(plain.claim(10, allowed, hz, rtt), Stamp::At(14));
    assert_eq!(margined.claim(10, allowed, hz, rtt), Stamp::At(16));
    margined.end_session();
    assert_eq!(margined.claim(10, allowed, hz, rtt), Stamp::At(16), "the next session leads as long");
    margined.begin_session(8);
    assert_eq!(margined.claim(10, allowed, hz, rtt), Stamp::At(16), "and so does a join");
}

#[test]
fn a_build_after_actors_overtake_the_schedule_horizon_is_judged() {
    use mork_core::build::Build;
    use mork_core::movement::MoveInput;

    let shared = crate::tests_support::base_shared();
    let habitus = shared.actors().habitus_table();
    let player_kind = shared.actors().player_kind();
    let table = shared.table();
    let stone = (1..table.kinds)
        .map(|id| MorkBlockId::try_from(id).expect("block id fits"))
        .find(|&id| table.solid(id))
        .expect("base content has a solid block");
    let floor = Floor::new(&table, stone, None);
    let feet = MorkPosition { chunk: [0, 0, 0], offset: [2.0, 4.0, 2.0] };
    let standing = ActorState { position: feet, grounded: true, ..ActorState::default() };

    let mut walking = Walking::new(0);
    walking.begin_session(8);
    walking.hear_kind(player_kind);
    walking.begin_world(8, &MorkBlockTable::default());
    let rules = walking.rules(&habitus, 30).expect("player rules");

    let header = |tick, applied_seq| ActorsHeader {
        tick,
        applied_seq,
        exact: ExactBody::of(&standing),
        ..ActorsHeader::default()
    };
    // Seed on tick 100, then walk once (claiming stamp 101).
    walking.heard(&header(100, 0), standing, &rules, &floor);
    let Stamp::At(first_stamp) = walking.claim(100, 8, 30, None) else { panic!("first claim") };
    walking.record(Sent { seq: 1, stamp: first_stamp, input: MoveInput::default(), build: None });
    assert!(walking.extend(first_stamp, &rules, &floor).is_some());

    // Feed Actors frames past the schedule horizon without walking (more than lead ticks).
    for tick in (first_stamp + 1)..=(first_stamp + 10) {
        walking.heard(&header(tick, 1), standing, &rules, &floor);
    }

    // Now walk with a build: it must be judged, not sent unjudged_fallback.
    let clock = first_stamp + 10;
    let Stamp::At(build_stamp) = walking.claim(clock, 8, 30, None) else { panic!("build claim") };
    let look = Look::along([0.0, -0.5, 1.0]).expect("a downward look");
    let there = ActorState { position: feet, ..standing };
    let aim = walking.aim(&habitus, look, &there, &floor).expect("aims at floor");
    let build = Build::Place { at: aim.before.expect("placeable"), block: stone, look: aim.look };
    walking.record(Sent { seq: 2, stamp: build_stamp, input: MoveInput::default(), build: Some(build) });
    assert!(walking.extend(build_stamp, &rules, &floor).is_some());

    let builds = walking.prediction(None).builds;
    assert_eq!(builds.judged_landed, 1, "build after idle actors frames is judged: {builds:?}");
    assert_eq!(builds.unjudged_fallback, 0, "no fallback after idle actors frames: {builds:?}");
}

#[test]
fn aim_uses_the_heard_actor_kinds_habitus_and_falls_back_to_player() {
    let shared = crate::tests_support::base_shared();
    let habitus = shared.actors().habitus_table();
    let player_kind = shared.actors().player_kind();
    let other_kind = (0..shared.actors().kinds.len())
        .map(|i| u8::try_from(i).expect("kind index fits u8"))
        .find(|&kind| {
            kind != player_kind
                && habitus.of(kind).is_some_and(|h| {
                    (h.eye_height - habitus.player().eye_height).abs() > 1e-3
                        || (h.reach - habitus.player().reach).abs() > 1e-3
                })
        })
        .expect("base content has another kind with different eye height or reach");
    let table = shared.table();
    let stone = (1..table.kinds)
        .map(|id| MorkBlockId::try_from(id).expect("block id fits"))
        .find(|&id| table.solid(id))
        .expect("base content has a solid block");
    let floor = Floor::new(&table, stone, None);
    let feet = MorkPosition { chunk: [0, 0, 0], offset: [2.0, 4.0, 2.0] };
    let look = Look::along([0.0, -0.5, 1.0]).expect("a downward look");

    let mut walking = Walking::new(0);
    let read = |at| Some(floor.at(at));
    let aimed = |habitus: &mork_core::content::MorkHabitus| {
        mork_core::build::aim_from(habitus, &floor.table, &feet, habitus.eye_height, look, read)
    };
    let expected_player = aimed(habitus.player());
    let expected_other = aimed(habitus.of(other_kind).expect("other kind exists"));
    let there = ActorState { position: feet, ..ActorState::default() };
    assert_ne!(expected_player, expected_other, "the two kinds aim at different floor voxels along this look");
    assert_eq!(walking.aim(&habitus, look, &there, &floor), expected_player, "falls back to player when unset");
    walking.hear_kind(other_kind);
    assert_eq!(walking.aim(&habitus, look, &there, &floor), expected_other, "uses the heard kind's habitus");
}

/// What the tests of the server's stalls and refusals stand on: the base content's world, a floor and a ladder, and
/// a walk that has heard the server's word on its player.
struct Scene {
    floor: Floor,
    habitus: MorkHabitusTable,
    kind: u8,
    stone: MorkBlockId,
    walking: Walking,
}

/// A body on the floor 0.5 m before the panel of the floor's ladder, which it looks at, as the wire tells it.
fn before_the_ladder() -> ActorState {
    let position = MorkPosition { chunk: [0, 0, 0], offset: [4.25, 4.0, 3.9] };
    ActorState { position: told_position(&position), grounded: true, ..ActorState::default() }
}

const GRAB: MoveInput = MoveInput { action: Action::Grab, grabbing: true, ..MoveInput::neutral() };
/// The key of a grab, held on after its press.
const HELD: MoveInput = MoveInput { grabbing: true, ..MoveInput::neutral() };

impl Scene {
    fn new() -> Self {
        let shared = crate::tests_support::base_shared();
        let table = shared.table();
        let stone = (1..table.kinds)
            .map(|id| MorkBlockId::try_from(id).expect("block id fits"))
            .find(|&id| table.solid(id))
            .expect("base content has a solid block");
        let mut walking = Walking::new(12);
        walking.begin_session(8);
        walking.hear_kind(shared.actors().player_kind());
        walking.begin_world(8, &MorkBlockTable::default());
        let rung = (1..table.kinds)
            .map(|id| MorkBlockId::try_from(id).expect("block id fits"))
            .find(|&id| table.ladder(id) == Facing::of_shape(MORK_SHAPE_LADDER_FIRST))
            .expect("base content has a ladder facing the first way");
        let floor = Floor::new(&table, stone, Some(rung));
        Self { floor, habitus: shared.actors().habitus_table(), kind: shared.actors().player_kind(), stone, walking }
    }

    /// The server's word at `tick`, as it comes off the wire with the player's own actor beside its header, and
    /// what the player is shown for it. The climb the header tells is not `told`'s to say.
    fn hears(&mut self, header: ActorsHeader, told: ActorState) -> Showing {
        let own = ActorWire { id: 1, incarnation: 1, kind: self.kind, state: told, ..ActorWire::default() };
        let header = ActorsHeader { exact: ExactBody::of(&told), ..header };
        let words = Message::Actors { header, actors: vec![own], departures: Vec::new() };
        let Some(Message::Actors { header, actors, .. }) = Message::decode(&words.encode()) else {
            panic!("an own actor survives the wire with its header");
        };
        let rules = self.walking.rules(&self.habitus, 30).expect("player rules");
        self.walking.heard(&header, actors[0].state, &rules, &self.floor)
    }

    /// The player's pose, replayed to the horizon of the inputs stamped.
    fn extends(&mut self, tick: u64) -> Showing {
        let rules = self.walking.rules(&self.habitus, 30).expect("player rules");
        self.walking.extend(tick, &rules, &self.floor).expect("a pose to go on from")
    }

    /// The tick the next input is stamped for, from a clock at `clock`.
    fn stamps(&mut self, clock: u64) -> u64 {
        let Stamp::At(stamp) = self.walking.claim(clock, 8, 30, None) else { panic!("a claim") };
        stamp
    }

    /// What `inputs` do to the body from `from`, one a tick, on this floor.
    fn by_hand(&self, from: ActorState, inputs: &[MoveInput]) -> ActorState {
        let habitus = self.habitus.player();
        let dt = step_seconds(30);
        inputs.iter().fold(from, |state, &input| mork_core::movement::step(habitus, dt, &state, input, &self.floor))
    }
}

fn at(tick: u64, applied_seq: u32) -> ActorsHeader {
    ActorsHeader { tick, applied_seq, ..ActorsHeader::default() }
}

fn sent(seq: u32, stamp: u64, input: MoveInput) -> Sent {
    Sent { seq, stamp, input, build: None }
}

#[test]
fn a_rebase_goes_on_from_the_grab_the_header_tells_pending_and_from_none() {
    use mork_core::protocol::HeldIntent;

    // The key the grab waits on is held, as the server holds it, for ticks the replay goes on through.
    let held = HeldIntent { grabbing: true, remaining_ticks: 8, ..HeldIntent::default() };
    let before = before_the_ladder();
    let after = |grab_pending: bool| {
        let mut scene = Scene::new();
        scene.hears(at(100, 0), before);
        let horizon = scene.stamps(100);
        let header = ActorsHeader { held, grab_pending, ..at(100, 0) };
        (scene.hears(header, before).pose, horizon)
    };
    let (waiting, horizon) = after(true);
    let ticks = usize::try_from(horizon - 100).expect("a few ticks");
    let scene = Scene::new();
    assert_eq!(waiting.mode, MorkMovementMode::Climb, "the held key takes the ladder the grab waited for");
    assert_eq!(waiting, scene.by_hand(ActorState { grab_pending: true, ..before }, &vec![HELD; ticks]));
    let (none, _) = after(false);
    assert_eq!((none.mode, none.grab_pending), (MorkMovementMode::Walk, false), "a held key alone grabs nothing");
}

#[test]
fn a_refused_input_that_carries_a_grab_is_shown_as_the_server_has_it() {
    let mut scene = Scene::new();
    let before = before_the_ladder();
    scene.hears(at(100, 0), before);
    let stamp = scene.stamps(100);
    scene.walking.record(sent(1, stamp, GRAB));
    let predicted = scene.hears(at(101, 0), before);
    assert_eq!(predicted.pose.mode, MorkMovementMode::Climb, "the replay takes the grab the server has not refused");

    let refused = ActorsHeader { refused_seq: 1, ..at(102, 0) };
    let shown = scene.hears(refused, before);
    assert_eq!(shown.pose, before, "the fence shows the pose the server told, which grabbed nothing");
    assert_eq!(scene.walking.prediction(None).counts.refusals, 1);

    let past = scene.hears(ActorsHeader { refused_seq: 1, ..at(103, 1) }, before);
    assert_eq!(past.pose.mode, MorkMovementMode::Walk, "applied past the refusal, nothing of it is replayed");
}

#[test]
fn a_rebase_during_a_stall_does_not_attach_on_the_stripped_grab_and_a_later_action_survives_and_acts() {
    let mut scene = Scene::new();
    let before = before_the_ladder();
    scene.hears(at(100, 0), before);
    let horizon = scene.stamps(100);
    assert!(horizon >= 104, "the lead leaves room for the inputs: {horizon}");
    let (first, second) = (101, 103);
    scene.walking.record(sent(1, first, GRAB));
    scene.walking.record(sent(2, second, GRAB));

    // The server's stall took the first grab: its key is still down, and no grab pends.
    let stalled = ActorsHeader { stalled_seq: 1, ..at(100, 0) };
    let shown = scene.hears(stalled, before);
    let ticks = usize::try_from(horizon - 100).expect("a few ticks");
    let mut expected = vec![HELD, HELD, GRAB];
    expected.resize(ticks, HELD);
    assert_eq!(shown.pose, scene.by_hand(before, &expected), "the stripped grab is held and the later one acts");
    assert_eq!(shown.pose.mode, MorkMovementMode::Climb);

    let mut told_nothing = Scene::new();
    told_nothing.hears(at(100, 0), before);
    told_nothing.stamps(100);
    told_nothing.walking.record(sent(1, first, GRAB));
    told_nothing.walking.record(sent(2, second, GRAB));
    let unstripped = told_nothing.hears(at(100, 0), before);
    let mut early = vec![GRAB];
    early.resize(ticks, HELD);
    assert_eq!(unstripped.pose, scene.by_hand(before, &early), "without the stall's word the first grab attaches");
}

/// A placing of stone on the floor ahead of the body at `feet`, as the walk aims it.
fn placing_ahead(scene: &Scene, feet: &MorkPosition) -> Build {
    let look = Look::along([0.0, -0.8, 0.6]).expect("a downward look");
    let there = ActorState { position: *feet, ..ActorState::default() };
    let aim = scene.walking.aim(&scene.habitus, look, &there, &scene.floor).expect("aims at the floor");
    Build::Place { at: aim.before.expect("placeable"), block: scene.stone, look: aim.look }
}

#[test]
fn a_stall_over_a_build_and_an_action_leaves_the_server_s_tick_to_the_surviving_action_and_the_late_outcome_counts() {
    let mut scene = Scene::new();
    let before = before_the_ladder();
    scene.hears(at(99, 0), before);
    let build = placing_ahead(&scene, &before.position);
    // The server stalled at tick 100 over the first two, which were due, and the third is due on the tick after:
    // the pilot takes all three as one step then, and the grab it keeps acts (the pilot's own test of it).
    scene.walking.record(Sent { seq: 1, stamp: 99, input: MoveInput::neutral(), build: Some(build) });
    scene.walking.record(sent(2, 100, GRAB));
    scene.walking.record(sent(3, 101, GRAB));
    assert_eq!(scene.stamps(93), 101, "the schedule goes as far as the survivor's tick and no further");

    let stalled = ActorsHeader { stalled_seq: 2, ..at(100, 0) };
    let shown = scene.hears(stalled, before);
    assert_eq!(
        shown.pose,
        scene.by_hand(before, &[GRAB]),
        "the survivor acts on the first tick, the stripped two with it"
    );
    let entry = scene.walking.entry(1).expect("the build is tracked until its outcome");
    assert!(!entry.writes() && entry.state == State::Stalled, "it writes nothing now: {entry:?}");

    scene.walking.on_build_outcome(BuildOutcome::Dropped { first: 1, last: 1 });
    let counts = scene.walking.prediction(None).builds;
    assert_eq!((counts.outcomes_dropped, scene.walking.entry(1)), (1, None), "the outcome settles it, counted");
}

#[test]
fn a_stalled_build_judged_landed_never_returns_to_predicted_collision_before_its_dropped_outcome() {
    let standing = ActorState {
        position: told_position(&MorkPosition { chunk: [0, 0, 0], offset: [2.0, 4.0, 4.3] }),
        grounded: true,
        ..ActorState::default()
    };
    let walk = MoveInput { forward: 127, ..MoveInput::neutral() };
    // The build lands ahead on the path, as the replay judges it, then the player walks on into it.
    let judged = || {
        let mut scene = Scene::new();
        scene.hears(at(100, 0), standing);
        let horizon = scene.stamps(100);
        let build = placing_ahead(&scene, &standing.position);
        scene.walking.record(Sent { seq: 1, stamp: 101, input: MoveInput::neutral(), build: Some(build) });
        scene.walking.record(sent(2, 102, walk));
        scene.extends(horizon);
        assert_eq!(scene.walking.prediction(None).builds.judged_landed, 1, "the replay judged it landed");
        (scene, horizon)
    };
    let (mut scene, horizon) = judged();
    let ticks = usize::try_from(horizon - 100).expect("a few ticks");
    let mut path = vec![MoveInput::neutral()];
    path.resize(ticks, walk);
    let open = scene.by_hand(standing, &path);

    let (mut served, _) = judged();
    let blocked = served.hears(at(100, 0), standing);
    assert_ne!(blocked.pose, open, "the block that lands stops the walk it is on the path of");

    let stalled = ActorsHeader { stalled_seq: 1, ..at(100, 0) };
    assert_eq!(scene.hears(stalled, standing).pose, open, "the stalled build is not laid under the walk");
    // The next base applies beyond it, and the build still writes nothing until its outcome says it is dropped.
    let beyond = ActorsHeader { stalled_seq: 1, ..at(102, 2) };
    let entry_after = |scene: &Scene| scene.walking.entry(1).expect("tracked until its outcome");
    scene.hears(beyond, scene.by_hand(standing, &[MoveInput::neutral(), walk]));
    assert!(!entry_after(&scene).writes() && entry_after(&scene).state == State::Stalled);
    scene.walking.on_build_outcome(BuildOutcome::Dropped { first: 1, last: 1 });
    assert_eq!(scene.walking.entry(1), None);
    assert_eq!(scene.walking.prediction(None).builds.outcomes_dropped, 1);
}

/// A body off the grid the wire rounds to, shown as the server holds it, is shown where it was when a refusal fences
/// the replay: the fallback is the exact pose the replay published, so it is no jump.
#[test]
fn an_off_grid_body_entering_a_fenced_fallback_is_shown_where_it_was_and_counts_no_jump() {
    let mut scene = Scene::new();
    let exact = ActorState {
        position: MorkPosition { chunk: [0, 0, 0], offset: [4.25 + 0.000_031, 4.0, 3.9 + 0.000_047] },
        velocity: [0.003, 0.0, 0.0],
        grounded: true,
        ..ActorState::default()
    };
    assert_ne!(told_position(&exact.position), exact.position, "off the grid");
    let shown = scene.hears(at(100, 0), exact);
    assert_eq!(shown.pose.position, exact.position, "the replay shows it where the server holds it");
    let fallen = scene.walking.fenced_fallback().expect("a pose was heard");
    assert_eq!(fallen.pose, shown.pose, "the fallback is the pose that was shown");
    assert_eq!(scene.walking.prediction(None).counts.fallback_jumps, 0);
}
