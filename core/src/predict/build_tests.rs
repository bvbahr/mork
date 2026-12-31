//! The predictor's account of the builds a player sends, tested as a module: no server, no replica. A
//! `Field` stands for the world a replay reads, with a floor at 4 m, blocks that tests add, a seam
//! past which the client cannot vouch for what it reads, and the other actors of the newest frame.

use crate::actors::position::MorkPosition;
use crate::protocol::ChunkVersions;
use std::cell::Cell;

use super::*;
use crate::build::{self, Denied};
use crate::content::tests_support::{test_block, test_habitus, test_ladder, test_shared};
use crate::movement::MorkMovementMode;
use crate::world::block::{AIR, Facing, MorkBlockId};
use crate::world::voxel::RampMode;

const DT: f32 = 1.0 / 30.0;

fn bare(block: MorkBlockId) -> Voxel {
    Voxel::bare(block).expect("it fits")
}
const STALE: u32 = 8;
/// The tick the first base is after.
const S: u64 = 100;

/// The world a replay reads: stone below 4 m, or only under a platform.
struct Field {
    table: MorkBlockTable,
    stone: MorkBlockId,
    /// Where the floor is, as the voxels along x and along z it is under, inclusive; everywhere if `None`.
    platform: Option<([i32; 2], [i32; 2])>,
    /// Voxels from this z on are in a chunk the client cannot vouch for.
    seam_z: Option<i32>,
    /// Chunks the replica holds no more.
    gone: Vec<ChunkPos>,
    /// Chunks wanted by the replica and not yet resident.
    loading: Vec<ChunkPos>,
    /// The version of every chunk held.
    version: u32,
    /// When set, the contiguous heard version ahead of `version` (inflight/queued edits).
    heard: Option<u32>,
    others: Vec<(MorkHabitus, ActorState)>,
    /// How many ticks each of `others` was told before the newest tick, by position; none for an actor told in it.
    silent: Vec<u64>,
    /// The told set may have left an actor out.
    incomplete: bool,
    /// Whether the replica has a shown slot for a chunk.
    has_slot: Cell<bool>,
    /// Extra block edits laid over the flat floor, latest winning.
    edits: Vec<([i32; 3], MorkBlockId)>,
    /// The ramp modes of the voxels that have one.
    marks: Vec<([i32; 3], RampMode)>,
    gap: Cell<bool>,
}

impl Field {
    fn new() -> Self {
        let shared = test_shared();
        Self {
            table: shared.table(),
            stone: test_block("stone"),
            platform: None,
            seam_z: None,
            gone: Vec::new(),
            loading: Vec::new(),
            version: 0,
            heard: None,
            others: Vec::new(),
            silent: Vec::new(),
            incomplete: false,
            has_slot: Cell::new(true),
            edits: Vec::new(),
            marks: Vec::new(),
            gap: Cell::new(false),
        }
    }

    fn on_platform(x: [i32; 2], z: [i32; 2]) -> Self {
        Self { platform: Some((x, z)), ..Self::new() }
    }

    /// The block of the voxel, where the client holds its chunk.
    fn block(&self, at: VoxelPos) -> Option<MorkBlockId> {
        let chunk = at.chunk();
        (!self.gone.contains(&chunk) && !self.loading.contains(&chunk)).then(|| self.at([at.x, at.y, at.z]))
    }

    fn at(&self, voxel: [i32; 3]) -> MorkBlockId {
        if let Some(&(_, block)) = self.edits.iter().rev().find(|&&(at, _)| at == voxel) {
            return block;
        }
        let under =
            self.platform.is_none_or(|(x, z)| (x[0]..=x[1]).contains(&voxel[0]) && (z[0]..=z[1]).contains(&voxel[2]));
        if voxel[1] < 8 && under { self.stone } else { AIR }
    }

    fn word(&self, voxel: [i32; 3]) -> Voxel {
        let mode = self.marks.iter().find(|&&(at, _)| at == voxel).map_or(RampMode::Default, |&(_, mode)| mode);
        Voxel::new(self.at(voxel), mode).expect("it fits")
    }

    fn unready(&self, voxel: [i32; 3]) -> bool {
        let chunk = VoxelPos::new(voxel[0], voxel[1], voxel[2]).chunk();
        self.seam_z.is_some_and(|seam| voxel[2] >= seam) || self.loading.contains(&chunk) || self.gone.contains(&chunk)
    }
}

impl Solids for Field {
    fn solid(&self, voxel: [i32; 3]) -> bool {
        if self.unready(voxel) {
            self.gap.set(true);
            return true;
        }
        self.table.solid(self.at(voxel))
    }
}

impl Ladders for Field {
    fn ladder(&self, voxel: [i32; 3]) -> Option<Facing> {
        self.table.ladder(self.at(voxel))
    }
}

impl Terrain for Field {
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
        if self.unready(voxel) { Collision::Unready } else { Collision::Voxel(self.word(voxel)) }
    }

    fn voxel(&self, at: VoxelPos) -> Option<Voxel> {
        self.block(at).map(|_| self.word([at.x, at.y, at.z]))
    }

    fn chunk_held(&self, chunk: ChunkPos) -> ChunkHeld {
        if self.gone.contains(&chunk) {
            ChunkHeld::Absent
        } else if self.loading.contains(&chunk) {
            ChunkHeld::Loading
        } else {
            ChunkHeld::Resident(self.version)
        }
    }

    fn heard_version(&self, chunk: ChunkPos) -> Option<u32> {
        if self.gone.contains(&chunk) || self.loading.contains(&chunk) {
            None
        } else {
            Some(self.heard.unwrap_or(self.version))
        }
    }

    fn has_shown_slot(&self, _chunk: ChunkPos) -> bool {
        self.has_slot.get()
    }
}

impl Crowd for Field {
    fn others(&self) -> impl Iterator<Item = Other<'_>> {
        self.others.iter().enumerate().map(|(at, (habitus, state))| Other {
            habitus,
            state,
            silent_ticks: self.silent.get(at).copied().unwrap_or(0),
        })
    }

    fn told_incomplete(&self) -> bool {
        self.incomplete
    }
}

fn habitus() -> MorkHabitus {
    test_habitus()
}

/// The test content pack's crawler, a flightless kind that walks slower than the player flies.
fn crawler() -> MorkHabitus {
    test_shared().actors.kinds["mork.test:crawler"].habitus
}

fn rules(habitus: &MorkHabitus) -> Rules<'_> {
    Rules { habitus, step_seconds: DT, stale_after_ticks: STALE }
}

/// On the floor with its feet at the corner of four voxels, `z` metres along.
fn standing_at(z: f32) -> ActorState {
    let position = MorkPosition { chunk: [0, 0, 0], offset: [2.0, 4.0, z] };
    ActorState { position, grounded: true, ..ActorState::default() }
}

fn standing() -> ActorState {
    standing_at(2.0)
}

/// Standing elsewhere, as the actor of a frame.
fn actor_at(x: f32, z: f32) -> ActorState {
    let position = MorkPosition { chunk: [0, 0, 0], offset: [x, 4.0, z] };
    ActorState { position, grounded: true, ..ActorState::default() }
}

fn base(tick: u64, state: ActorState, applied_seq: u32) -> Base {
    Base { tick, state, held: Held::facing(0, 0), applied_seq, refused_seq: 0, stalled_seq: 0 }
}

fn voxel([x, y, z]: [i32; 3]) -> VoxelPos {
    VoxelPos::new(x, y, z)
}

/// The look from the eyes of the player standing at `feet` to the point `towards` of the way from the middle of
/// the voxel `from` to the middle of `to`.
fn look_from(feet: &ActorState, from: [i32; 3], to: [i32; 3], towards: f32) -> Look {
    let eye = build::eyes(&feet.position, habitus().eye_height).expect("in the world");
    let (from, to) = (MorkPosition::of_voxel_centre(from), MorkPosition::of_voxel_centre(to));
    let point = from.moved(from.to(&to).map(|part| part * towards)).expect("near");
    Look::along(eye.to(&point)).expect("a direction")
}

/// A break of `at`, aimed at its middle from the player standing at the origin of these tests.
fn breaking(at: [i32; 3]) -> Build {
    Build::Break { at: voxel(at), look: look_from(&standing(), at, at, 0.0) }
}

/// A placing of stone at `at`, aimed just inside the face of `against` that looks onto it.
fn placing(at: [i32; 3], against: [i32; 3]) -> Build {
    Build::Place { at: voxel(at), block: test_block("stone"), look: look_from(&standing(), against, at, 0.49) }
}

/// A predictor in a world of room for `capacity` builds, in the middle of a replay that began at `S`.
fn started(capacity: u32, field: &Field, rules: &Rules<'_>) -> Predictor {
    let mut predictor = Predictor::new();
    predictor.begin_world(capacity, &MorkBlockTable::default());
    predictor.rebase(&base(S, standing(), 0), S, rules, field);
    predictor
}

fn send(predictor: &mut Predictor, seq: u32, stamp: u64, build: Build) {
    predictor.record(Sent { seq, stamp, input: NO_INPUT, build: Some(build) });
}

fn judgement(predictor: &Predictor, seq: u32) -> Option<Judgement> {
    predictor.entry(seq).and_then(|entry| entry.judgement)
}

fn writes(predictor: &Predictor, seq: u32) -> bool {
    predictor.entry(seq).is_some_and(|entry| entry.writes())
}

fn replayed(predictor: &mut Predictor, field: &Field, habitus: &MorkHabitus, to: u64) -> Shown {
    predictor.rebase(&base(S, standing(), 0), to, &rules(habitus), field)
}

fn predicted(shown: Shown) -> ActorState {
    match shown {
        Shown::Predicted(state) => state,
        Shown::Authority(why) => panic!("the server's pose was shown: {why:?}"),
    }
}

/// What the server's own judge makes of `build` for a player whose state is `state`, told as `state` or
/// as the wire would have it, in `field`, among nobody else.
fn served(field: &Field, build: Build, state: &ActorState, told: bool) -> Result<MorkBlockId, Denied> {
    let habitus = habitus();
    let judged = if told { ActorState { position: told_position(&state.position), ..*state } } else { *state };
    let read = |at: VoxelPos| field.block(at);
    build::judge(&habitus, &field.table, build, &judged, read, std::iter::once((&habitus, state)))
}

fn verdict(result: Result<MorkBlockId, Denied>) -> Judgement {
    result.map_or_else(Judgement::Denied, |_| Judgement::Landed)
}

#[test]
fn a_sent_build_is_judged_where_the_replay_takes_it_and_waits_for_the_server_as_pending() {
    let (habitus, field) = (habitus(), Field::new());
    let rules = rules(&habitus);
    let mut predictor = started(8, &field, &rules);
    send(&mut predictor, 1, S + 3, placing([4, 8, 7], [4, 7, 7]));
    let entry = predictor.entry(1).expect("a build sent takes an entry");
    assert_eq!((entry.state, entry.judgement, entry.writes()), (State::Pending, None, false), "nothing guessed yet");
    replayed(&mut predictor, &field, &habitus, S + 2);
    assert_eq!(judgement(&predictor, 1), None, "the step that takes it is not reached");
    replayed(&mut predictor, &field, &habitus, S + 4);
    assert_eq!(judgement(&predictor, 1), Some(Judgement::Landed));
    assert_eq!(predictor.entry(1).map(|entry| entry.state), Some(State::Pending));
    assert!(writes(&predictor, 1), "a build that lands is drawn and collided with at once");
}

#[test]
fn a_build_the_servers_rules_deny_is_judged_denied_for_the_reason_and_writes_nothing() {
    let (habitus, field) = (habitus(), Field::new());
    let rules = rules(&habitus);
    let mut predictor = started(8, &field, &rules);
    send(&mut predictor, 1, S + 1, placing([4, 7, 7], [4, 7, 8]));
    send(&mut predictor, 2, S + 2, breaking([4, 9, 9]));
    send(&mut predictor, 3, S + 3, breaking([4, 7, 40]));
    replayed(&mut predictor, &field, &habitus, S + 4);
    assert_eq!(judgement(&predictor, 1), Some(Judgement::Denied(Denied::Taken)), "stone is there already");
    assert_eq!(judgement(&predictor, 2), Some(Judgement::Denied(Denied::Empty)), "nothing to break");
    assert_eq!(judgement(&predictor, 3), Some(Judgement::Denied(Denied::OutOfReach)));
    assert!(!(1..=3).any(|seq| writes(&predictor, seq)));
}

#[test]
fn a_refused_dig_gives_back_the_block_and_its_mark() {
    let (habitus, mut field) = (habitus(), Field::new());
    let at = [4, 7, 6];
    field.marks.push((at, RampMode::On(3)));
    let rules = rules(&habitus);
    let mut predictor = started(8, &field, &rules);
    send(&mut predictor, 1, S + 1, breaking(at));
    assert!(matches!(predictor.extend(S + 1, &rules, &field), Some(Shown::Predicted(_))));
    assert_eq!(judgement(&predictor, 1), Some(Judgement::Landed));
    let marked = Voxel::new(field.stone, RampMode::On(3)).expect("it fits");
    let seen = |predictor: &Predictor| {
        let view = view::Overlaid { terrain: &field, builds: &predictor.builds };
        (view.voxel(voxel(at)), view.collision(voxel(at)))
    };
    let dug = Voxel::new(AIR, RampMode::Off).expect("it fits");
    assert_eq!(seen(&predictor), (Some(dug), Collision::Voxel(dug)), "as the server would leave it");

    predictor.on_build_outcome(BuildOutcome::Denied { seq: 1, reason: Denied::Empty });
    assert_eq!(seen(&predictor), (Some(marked), Collision::Voxel(marked)));
}

#[test]
fn a_replay_collides_with_the_builds_that_write_so_that_a_broken_floor_is_fallen_through_at_once() {
    let (habitus, field) = (habitus(), Field::on_platform([3, 4], [3, 4]));
    let rules = rules(&habitus);
    let floor = [[3, 7, 3], [4, 7, 3], [3, 7, 4], [4, 7, 4]];
    let mut breaking_it = started(8, &field, &rules);
    let mut leaving_it = started(8, &field, &rules);
    for (seq, at) in (1..).zip(floor) {
        send(&mut breaking_it, seq, S + u64::from(seq), breaking(at));
        leaving_it.record(Sent { seq, stamp: S + u64::from(seq), input: NO_INPUT, build: None });
    }
    let with = predicted(replayed(&mut breaking_it, &field, &habitus, S + 10));
    let without = predicted(replayed(&mut leaving_it, &field, &habitus, S + 10));
    assert!(
        (1..=4).all(|seq| judgement(&breaking_it, seq) == Some(Judgement::Landed)),
        "each is within reach and seen"
    );
    assert!(
        (without.position.offset[1] - 4.0).abs() < 0.01,
        "{:?}: the floor holds when nothing is broken",
        without.position
    );
    assert!(with.position.offset[1] < 3.9, "{:?}: it is falling where the floor was broken", with.position);
}

#[test]
fn a_chain_of_builds_unwinds_by_itself_when_the_one_it_rests_on_is_judged_denied_afresh() {
    let (habitus, field) = (habitus(), Field::new());
    let rules = rules(&habitus);
    let mut predictor = started(8, &field, &rules);
    // The second block is placed on the first, seen from the player where it stands.
    send(&mut predictor, 1, S + 1, placing([4, 8, 7], [4, 7, 7]));
    send(&mut predictor, 2, S + 2, placing([4, 9, 7], [4, 8, 7]));
    replayed(&mut predictor, &field, &habitus, S + 4);
    assert_eq!(
        (judgement(&predictor, 1), judgement(&predictor, 2)),
        (Some(Judgement::Landed), Some(Judgement::Landed))
    );
    // The server's word puts the player back, out of reach of the first, which is denied, and the second has
    // nothing to rest on.
    let back = ActorState { position: MorkPosition { chunk: [0, 0, -1], offset: [2.0, 4.0, 6.0] }, ..standing() };
    predictor.rebase(&base(S, back, 0), S + 4, &rules, &field);
    assert_eq!(judgement(&predictor, 1), Some(Judgement::Denied(Denied::OutOfReach)));
    assert_eq!(judgement(&predictor, 2), Some(Judgement::Denied(Denied::Floating)), "judged in the world without it");
    assert!(!writes(&predictor, 1) && !writes(&predictor, 2));
    predictor.rebase(&base(S, standing(), 0), S + 4, &rules, &field);
    assert_eq!(
        (judgement(&predictor, 1), judgement(&predictor, 2)),
        (Some(Judgement::Landed), Some(Judgement::Landed))
    );
    assert!(writes(&predictor, 1) && writes(&predictor, 2), "and back again, as the replay says");
}

#[test]
fn a_build_is_judged_from_the_position_the_server_is_told_and_not_the_one_the_replay_has() {
    let (habitus, field) = (habitus(), Field::new());
    let rules = rules(&habitus);
    // A floor voxel five or so voxels ahead, broken along a look that meets it from the player at the origin of
    // these tests: moving the player along z moves where the look meets the floor, across the edge of the voxel.
    let build = Build::Break { at: voxel([4, 7, 12]), look: look_from(&standing(), [4, 7, 12], [4, 8, 12], 0.49) };
    let wire = |z: f32| standing_at(z);
    let steps = 8192.0_f32;
    let ahead = |z: f32| served(&field, build, &wire(z), true);
    // Where the told position first judges the build another way than the one before it.
    let flip = (8192..24_576_u16)
        .map(|step| f32::from(step) / steps)
        .find(|&z| ahead(z) != ahead(z - 1.0 / steps))
        .expect("the look meets the voxel's edge as the player moves");
    let split: Vec<f32> = (1..10_u8)
        .map(|tenth| flip - 1.0 / steps + f32::from(tenth) / (10.0 * steps))
        .filter(|&z| served(&field, build, &wire(z), false) != served(&field, build, &wire(z), true))
        .collect();
    assert!(!split.is_empty(), "somewhere within a quantum of {flip} the told position and the exact one part ways");
    for z in split {
        let mut predictor = started(8, &field, &rules);
        send(&mut predictor, 1, S + 1, build);
        predictor.rebase(&base(S, wire(z), 0), S + 1, &rules, &field);
        let told = verdict(served(&field, build, &wire(z), true));
        assert_eq!(judgement(&predictor, 1), Some(told), "at {z}, as the server judges it");
        assert_ne!(Some(verdict(served(&field, build, &wire(z), false))), Some(told));
    }
}

#[test]
fn the_players_own_box_is_where_the_replay_has_it_exactly_and_a_placing_in_it_is_occupied() {
    let (habitus, field) = (habitus(), Field::new());
    let rules = rules(&habitus);
    // Voxel [4, 8, 5] has z-centre 2.75 m; with radius 0.3 m + half-voxel 0.25 m = 0.55 m,
    // z = 2.20001 lies inside the occupancy box while told_position rounds to 18022 / 8192 = 2.1999512 (outside).
    let exact = standing_at(2.20001);
    let told = ActorState { position: told_position(&exact.position), ..exact };
    let build = Build::Place {
        at: voxel([4, 8, 5]),
        block: test_block("stone"),
        look: look_from(&exact, [4, 7, 5], [4, 8, 5], 0.49),
    };
    let read = |at: VoxelPos| field.block(at);
    assert_eq!(
        build::judge(&habitus, &field.table, build, &told, read, std::iter::once((&habitus, &told))),
        Ok(test_block("stone")),
        "told_position alone would clear the occupancy box and land"
    );
    assert_eq!(
        build::judge(&habitus, &field.table, build, &told, read, std::iter::once((&habitus, &exact))),
        Err(Denied::Occupied),
        "the exact replay pose overlaps the voxel"
    );
    let mut predictor = Predictor::new();
    predictor.begin_world(8, &MorkBlockTable::default());
    predictor.rebase(&base(S, exact, 0), S, &rules, &field);
    send(&mut predictor, 1, S + 1, build);
    predictor.rebase(&base(S, exact, 0), S + 1, &rules, &field);
    assert_eq!(judgement(&predictor, 1), Some(Judgement::Denied(Denied::Occupied)));
}

#[test]
fn a_build_that_reads_what_the_client_cannot_vouch_for_is_not_guessed_and_is_never_taken_for_not_held() {
    let (habitus, mut field) = (habitus(), Field::new());
    let rules = rules(&habitus);
    field.seam_z = Some(6);
    let mut predictor = started(8, &field, &rules);
    send(&mut predictor, 1, S + 1, placing([4, 8, 7], [4, 7, 7]));
    send(&mut predictor, 2, S + 2, breaking([4, 7, 7]));
    send(&mut predictor, 3, S + 3, placing([4, 8, 5], [4, 7, 5]));
    replayed(&mut predictor, &field, &habitus, S + 4);
    assert_eq!(judgement(&predictor, 1), Some(Judgement::Unjudged(Cause::Unready)), "its voxel is past the seam");
    assert_eq!(judgement(&predictor, 2), Some(Judgement::Unjudged(Cause::Unready)), "a break as well");
    assert_eq!(judgement(&predictor, 3), Some(Judgement::Landed), "short of it, the world is held");
    assert!(!writes(&predictor, 1) && !writes(&predictor, 2));
    // The chunk comes in: what was not guessed stays so, as it was sent without the guess.
    field.seam_z = None;
    replayed(&mut predictor, &field, &habitus, S + 4);
    assert_eq!(judgement(&predictor, 1), Some(Judgement::Unjudged(Cause::Unready)));
    assert_eq!(judgement(&predictor, 2), Some(Judgement::Unjudged(Cause::Unready)));
}

#[test]
fn a_judged_build_whose_chunk_is_not_current_in_a_later_replay_keeps_its_judgement() {
    let (habitus, mut field) = (habitus(), Field::new());
    let rules = rules(&habitus);
    let mut predictor = started(8, &field, &rules);
    send(&mut predictor, 1, S + 1, placing([4, 8, 7], [4, 7, 7]));
    send(&mut predictor, 2, S + 2, breaking([4, 8, 9]));
    replayed(&mut predictor, &field, &habitus, S + 4);
    assert_eq!(
        (judgement(&predictor, 1), judgement(&predictor, 2)),
        (Some(Judgement::Landed), Some(Judgement::Denied(Denied::Empty)))
    );
    field.seam_z = Some(6);
    replayed(&mut predictor, &field, &habitus, S + 4);
    assert_eq!(judgement(&predictor, 1), Some(Judgement::Landed), "a chunk briefly behind flips no block");
    assert!(writes(&predictor, 1), "and it stays drawn");
    assert_eq!(judgement(&predictor, 2), Some(Judgement::Denied(Denied::Empty)), "a denial is kept too");
}

#[test]
fn a_placing_beside_where_another_actor_may_have_moved_is_not_guessed_by_how_stale_the_frame_is() {
    let (habitus, mut field) = (habitus(), Field::new());
    let rules = rules(&habitus);
    // The voxel's middle is at x 2.25 m, z 3.75 m; another player stands 1.3 m along x, clear of its box.
    field.others.push((habitus, actor_at(3.55, 3.75)));
    for (stamp, expected) in [(S + 1, Judgement::Landed), (S + 4, Judgement::Unjudged(Cause::Crowded))] {
        let mut predictor = started(8, &field, &rules);
        send(&mut predictor, 1, stamp, placing([4, 8, 7], [4, 7, 7]));
        replayed(&mut predictor, &field, &habitus, stamp);
        assert_eq!(judgement(&predictor, 1), Some(expected), "a frame {} ticks old", stamp - S);
        assert_eq!(writes(&predictor, 1), expected == Judgement::Landed);
    }
}

#[test]
fn how_far_another_actor_may_have_moved_is_its_kinds_highest_speed_over_the_modes_it_has() {
    let (habitus, mut field) = (habitus(), Field::new());
    let rules = rules(&habitus);
    let mut results = Vec::new();
    // A player flies at 8 m/s and a crawler walks at 2: six ticks on, 1.6 m and 0.4 m.
    for kind in [habitus, crawler()] {
        field.others = vec![(kind, actor_at(3.55, 3.75))];
        let mut predictor = started(8, &field, &rules);
        send(&mut predictor, 1, S + 6, placing([4, 8, 7], [4, 7, 7]));
        replayed(&mut predictor, &field, &habitus, S + 6);
        results.push(judgement(&predictor, 1));
    }
    assert_eq!(results, [Some(Judgement::Unjudged(Cause::Crowded)), Some(Judgement::Landed)]);
}

#[test]
fn the_staleness_is_counted_from_the_newest_frame_to_the_step_that_takes_the_build() {
    let (habitus, mut field) = (habitus(), Field::new());
    let rules = rules(&habitus);
    field.others.push((habitus, actor_at(3.55, 3.75)));
    // The same build, taken at the same step, from a frame that is older or newer.
    for (frame, expected) in [(S + 3, Judgement::Landed), (S - 3, Judgement::Unjudged(Cause::Crowded))] {
        let mut predictor = Predictor::new();
        predictor.begin_world(8, &MorkBlockTable::default());
        predictor.rebase(&base(frame, standing(), 0), frame, &rules, &field);
        send(&mut predictor, 1, S + 4, placing([4, 8, 7], [4, 7, 7]));
        predictor.rebase(&base(frame, standing(), 0), S + 4, &rules, &field);
        assert_eq!(judgement(&predictor, 1), Some(expected), "a frame at {}, a step at {}", frame, S + 4);
    }
}

#[test]
fn a_placing_among_actors_that_may_not_all_be_known_is_not_guessed_and_a_break_is() {
    let (habitus, mut field) = (habitus(), Field::new());
    let rules = rules(&habitus);
    field.incomplete = true;
    let mut predictor = started(8, &field, &rules);
    send(&mut predictor, 1, S + 1, placing([4, 8, 7], [4, 7, 7]));
    send(&mut predictor, 2, S + 2, breaking([4, 7, 7]));
    replayed(&mut predictor, &field, &habitus, S + 3);
    assert_eq!(judgement(&predictor, 1), Some(Judgement::Unjudged(Cause::FullFrame)));
    assert_eq!(judgement(&predictor, 2), Some(Judgement::Landed), "a break asks nothing of who stands where");
}

#[test]
fn a_judged_build_that_comes_out_crowded_in_a_later_replay_keeps_its_judgement_and_an_unjudged_one_stays_so() {
    let (habitus, mut field) = (habitus(), Field::new());
    let rules = rules(&habitus);
    let mut predictor = started(8, &field, &rules);
    send(&mut predictor, 1, S + 2, placing([4, 8, 7], [4, 7, 7]));
    replayed(&mut predictor, &field, &habitus, S + 3);
    assert_eq!(judgement(&predictor, 1), Some(Judgement::Landed));
    // Someone steps into the voxel: the server's rule would say occupied, and the client did not know.
    field.others.push((habitus, actor_at(2.25, 3.75)));
    replayed(&mut predictor, &field, &habitus, S + 3);
    assert_eq!(judgement(&predictor, 1), Some(Judgement::Landed), "a remote passing by flips no block");
    assert!(writes(&predictor, 1));
    // The other way round: sent when the voxel was crowded, and so never guessed.
    let mut unjudged = started(8, &field, &rules);
    send(&mut unjudged, 1, S + 2, placing([4, 8, 7], [4, 7, 7]));
    replayed(&mut unjudged, &field, &habitus, S + 3);
    assert_eq!(judgement(&unjudged, 1), Some(Judgement::Unjudged(Cause::Crowded)));
    field.others.clear();
    replayed(&mut unjudged, &field, &habitus, S + 3);
    assert_eq!(judgement(&unjudged, 1), Some(Judgement::Unjudged(Cause::Crowded)), "no guess is made of it later");
    assert!(!writes(&unjudged, 1));
}

#[test]
fn a_build_sent_while_the_server_is_shown_or_lost_to_the_ring_is_never_judged() {
    let (habitus, field) = (habitus(), Field::new());
    let rules = rules(&habitus);
    let mut fresh = Predictor::new();
    fresh.begin_world(8, &MorkBlockTable::default());
    send(&mut fresh, 1, S + 1, placing([4, 8, 7], [4, 7, 7]));
    assert_eq!(judgement(&fresh, 1), Some(Judgement::Unjudged(Cause::Fallback)), "no replay to judge it in");
    fresh.rebase(&base(S, standing(), 0), S + 2, &rules, &field);
    assert_eq!(judgement(&fresh, 1), Some(Judgement::Unjudged(Cause::Fallback)), "nor later");
    assert!(!writes(&fresh, 1));
    // A hole in the sequence leaves the player on the server's pose, and the build it is sent in with is not judged.
    let mut holed = started(8, &field, &rules);
    holed.record(Sent { seq: 1, stamp: S + 1, input: NO_INPUT, build: None });
    send(&mut holed, 3, S + 3, placing([4, 8, 7], [4, 7, 7]));
    assert_eq!(judgement(&holed, 3), Some(Judgement::Unjudged(Cause::Fallback)));
    // The ring full: the build that overflows it is lost to the replay.
    let mut full = started(8, &field, &rules);
    (1..=REPLAY_RING_TICKS).for_each(|seq| full.record(Sent { seq, stamp: S + 1, input: NO_INPUT, build: None }));
    send(&mut full, REPLAY_RING_TICKS + 1, S + 1, placing([4, 8, 7], [4, 7, 7]));
    assert_eq!(judgement(&full, REPLAY_RING_TICKS + 1), Some(Judgement::Unjudged(Cause::Fallback)));
}

#[test]
fn a_table_that_is_full_leaves_the_build_untracked_and_a_world_of_no_room_tracks_nothing() {
    let (habitus, field) = (habitus(), Field::new());
    let rules = rules(&habitus);
    let mut predictor = started(2, &field, &rules);
    for seq in 1..=3 {
        send(&mut predictor, seq, S + u64::from(seq), breaking([4, 7, 7]));
    }
    assert_eq!(
        (predictor.entry(1).is_some(), predictor.entry(2).is_some(), predictor.entry(3).is_some()),
        (true, true, false)
    );
    let mut none = started(0, &field, &rules);
    send(&mut none, 1, S + 1, breaking([4, 7, 7]));
    assert_eq!(none.entry(1), None);
    assert_eq!(none.pending(), 1, "the input is replayed all the same");
}

#[test]
fn a_build_the_server_applied_is_retired_from_the_ring_and_applies_from_the_base_until_its_outcome() {
    let (habitus, field) = (habitus(), Field::new());
    let rules = rules(&habitus);
    let mut predictor = started(8, &field, &rules);
    send(&mut predictor, 1, S + 1, placing([4, 8, 7], [4, 7, 7]));
    send(&mut predictor, 2, S + 2, placing([4, 9, 7], [4, 8, 7]));
    predictor.rebase(&base(S, standing(), 0), S + 4, &rules, &field);
    assert_eq!(predictor.pending(), 2);
    // The server applied the first: its word says so, and the replay goes on from it with the second.
    predictor.rebase(&base(S + 1, standing(), 1), S + 4, &rules, &field);
    assert_eq!(predictor.pending(), 1, "retired by sequence");
    let first = predictor.entry(1).expect("kept until its outcome");
    assert_eq!((first.state, first.judgement, first.writes()), (State::Applied, Some(Judgement::Landed), true));
    assert_eq!(judgement(&predictor, 2), Some(Judgement::Landed), "judged again, with the first in the world");
}

#[test]
fn a_landed_word_makes_an_entry_the_servers_until_the_replica_holds_the_version_and_a_chunk_gone_takes_every_entry() {
    let (habitus, mut field) = (habitus(), Field::new());
    let rules = rules(&habitus);
    let mut predictor = started(8, &field, &rules);
    send(&mut predictor, 1, S + 1, placing([4, 8, 7], [4, 7, 7]));
    send(&mut predictor, 2, S + 2, placing([4 + 16, 8, 7], [4 + 16, 7, 7]));
    predictor.rebase(&base(S, standing(), 0), S + 3, &rules, &field);
    assert!(predictor.land(1, 5), "an entry of that build");
    assert!(!predictor.land(9, 5), "no entry of that one");
    field.version = 4;
    predictor.rebase(&base(S + 1, standing(), 1), S + 3, &rules, &field);
    assert_eq!(predictor.entry(1).map(|entry| entry.state), Some(State::Landed { version: 5 }), "version 4 is behind");
    field.version = 5;
    predictor.rebase(&base(S + 2, standing(), 1), S + 3, &rules, &field);
    assert_eq!(predictor.entry(1), None, "the replica holds it now");
    assert!(predictor.entry(2).is_some());
    // Its chunk is let go as the player moves away: nothing it guesses can be drawn or collided with there.
    field.gone.push(ChunkPos::new(1, 0, 0));
    predictor.rebase(&base(S + 2, standing(), 1), S + 3, &rules, &field);
    assert_eq!(predictor.entry(2), None, "a pending entry goes with its chunk too");
    // A landed one whose edit was lost waits for a version that never comes, and goes the same way.
    let mut lost = started(8, &field, &rules);
    send(&mut lost, 1, S + 1, placing([4, 8, 7], [4, 7, 7]));
    lost.rebase(&base(S, standing(), 0), S + 2, &rules, &field);
    lost.land(1, 99);
    lost.rebase(&base(S + 1, standing(), 1), S + 2, &rules, &field);
    assert!(lost.entry(1).is_some());
    field.gone.push(ChunkPos::new(0, 0, 0));
    lost.rebase(&base(S + 2, standing(), 1), S + 3, &rules, &field);
    assert_eq!(lost.entry(1), None);
}

#[test]
fn a_placement_change_clears_the_pending_entries_and_a_world_ending_every_one() {
    let (habitus, field) = (habitus(), Field::new());
    let rules = rules(&habitus);
    let mut predictor = started(8, &field, &rules);
    for seq in 1..=3 {
        send(&mut predictor, seq, S + u64::from(seq), placing([4, 8, 7], [4, 7, 7]));
    }
    predictor.rebase(&base(S, standing(), 0), S + 4, &rules, &field);
    predictor.rebase(&base(S + 1, standing(), 1), S + 4, &rules, &field);
    predictor.land(2, 7);
    predictor.reset();
    let kept: Vec<_> = (1..=3).map(|seq| predictor.entry(seq).map(|entry| entry.state)).collect();
    assert_eq!(kept, [Some(State::Applied), Some(State::Landed { version: 7 }), None], "what the server has stays");
    predictor.end_world();
    assert_eq!((1..=3).filter_map(|seq| predictor.entry(seq)).count(), 0);
    send(&mut predictor, 4, S + 5, breaking([4, 7, 7]));
    assert_eq!(predictor.entry(4), None, "no world, no room");
    predictor.begin_world(8, &MorkBlockTable::default());
    send(&mut predictor, 5, S + 6, breaking([4, 7, 7]));
    predictor.begin_session();
    assert_eq!(predictor.entry(5), None, "a new session starts with nothing");
}

#[test]
fn the_aim_is_from_the_position_the_server_is_told_at_the_horizon() {
    let (habitus, field) = (habitus(), Field::new());
    let rules = rules(&habitus);
    let look = look_from(&standing(), [4, 7, 12], [4, 8, 12], 0.49);
    let aimed_from = |position: &MorkPosition| {
        build::aim_from(&habitus, &field.table, position, habitus.eye_height, look, |at| field.block(at))
    };
    // The pose a replay of one step shows, which the one step the player takes standing may move off the floor by a
    // hair.
    let horizon = |z: f32| step(&habitus, DT, &standing_at(z), NO_INPUT, &field).position;
    // Somewhere the exact pose and the told one see a different voxel along the look.
    let found = (8192..24_576_u16).map(|step| f32::from(step) / 8192.0).find_map(|z| {
        (1..10_u8).map(|tenth| z + f32::from(tenth) / 81_920.0).find(|&z| {
            let exact = horizon(z);
            aimed_from(&exact) != aimed_from(&told_position(&exact))
        })
    });
    let z = found.expect("a pose whose told position aims at another voxel than it");
    let mut predictor = Predictor::new();
    predictor.begin_world(8, &MorkBlockTable::default());
    let shown = predicted(predictor.rebase(&base(S, standing_at(z), 0), S + 1, &rules, &field));
    assert_eq!(shown.position, horizon(z));
    let told = told_position(&shown.position);
    assert_ne!(aimed_from(&shown.position), aimed_from(&told), "the two see different voxels");
    assert_eq!(
        predictor.aim(&habitus, look, &ActorState::default(), &field),
        aimed_from(&told),
        "not from the replay's own position, which no frame tells"
    );
}

#[test]
fn the_aim_is_from_the_server_pose_while_that_is_what_is_shown() {
    let (habitus, field) = (habitus(), Field::new());
    let look = look_from(&standing(), [4, 7, 7], [4, 8, 7], 0.5);
    let predictor = Predictor::new();
    let server = standing();
    let expected =
        build::aim_from(&habitus, &field.table, &server.position, habitus.eye_height, look, |at| field.block(at));
    assert!(expected.is_some(), "the look meets the floor");
    assert_eq!(predictor.aim(&habitus, look, &server, &field), expected, "no horizon, no replay");
}

#[test]
fn the_aim_sees_what_the_replay_draws_a_block_placed_and_a_block_broken() {
    let (habitus, field) = (habitus(), Field::new());
    let rules = rules(&habitus);
    let mut predictor = started(8, &field, &rules);
    let (ahead, floor) = ([4, 8, 7], [4, 7, 7]);
    let down = look_from(&standing(), floor, ahead, 0.49);
    let hit = |predictor: &Predictor| predictor.aim(&habitus, down, &standing(), &field).map(|aim| aim.hit);
    assert_eq!(hit(&predictor), Some(voxel(floor)), "the floor, as the replica has it");
    send(&mut predictor, 1, S + 1, placing(ahead, floor));
    replayed(&mut predictor, &field, &habitus, S + 2);
    assert_eq!(hit(&predictor), Some(voxel(ahead)), "the block just placed is aimed at, as it is drawn");
    send(&mut predictor, 2, S + 3, breaking(ahead));
    replayed(&mut predictor, &field, &habitus, S + 4);
    assert_eq!(judgement(&predictor, 2), Some(Judgement::Landed));
    assert_eq!(
        predictor.aim(&habitus, down, &standing(), &field).map(|aim| aim.hit),
        Some(voxel(floor)),
        "and not once it is broken"
    );
}

#[test]
fn a_replay_that_falls_back_keeps_pending_entries_last_judgement_and_writing() {
    let (habitus, mut field) = (habitus(), Field::new());
    let rules = rules(&habitus);
    let mut predictor = started(8, &field, &rules);
    let (ahead, floor) = ([4, 8, 7], [4, 7, 7]);
    send(&mut predictor, 1, S + 1, placing(ahead, floor));
    replayed(&mut predictor, &field, &habitus, S + 2);
    assert_eq!(judgement(&predictor, 1), Some(Judgement::Landed));
    assert!(writes(&predictor, 1));
    // A chunk the player's own step collides with becomes unready: the rebase falls back to the server's pose,
    // and the pending build keeps its last judgement and stays writing for aim and drawing.
    field.seam_z = Some(3);
    assert_eq!(replayed(&mut predictor, &field, &habitus, S + 2), Shown::Authority(Why::Missing));
    assert_eq!(judgement(&predictor, 1), Some(Judgement::Landed), "last judgement kept on fallback");
    assert!(writes(&predictor, 1), "entry stays writing while showing server's pose");
    let down = look_from(&standing(), floor, ahead, 0.49);
    assert_eq!(
        predictor.aim(&habitus, down, &standing(), &field).map(|aim| aim.hit),
        Some(voxel(ahead)),
        "aim still sees the drawn guess during fallback"
    );
}

#[test]
fn an_entry_over_an_unready_chunk_still_stalls_the_replay_with_missing() {
    let (habitus, mut field) = (habitus(), Field::new());
    let rules = rules(&habitus);
    let mut predictor = started(8, &field, &rules);
    // Break a floor voxel ahead of the player so it is Landed and writing AIR.
    let target = [4, 7, 5];
    send(&mut predictor, 1, S + 1, breaking(target));
    replayed(&mut predictor, &field, &habitus, S + 1);
    assert_eq!(judgement(&predictor, 1), Some(Judgement::Landed));
    assert!(writes(&predictor, 1));
    // Now mark z >= 5 unready: the writing AIR entry must neither mask Unready nor answer non-solid.
    field.seam_z = Some(5);
    field.clear_gap();
    let overlaid = Overlaid { terrain: &field, builds: &predictor.builds };
    assert_eq!(overlaid.collision(voxel(target)), Collision::Unready);
    assert!(overlaid.solid(target), "an unready voxel stays solid even under a broken entry");
    assert!(field.gap(), "querying it records the gap");
    // Walking forward into z >= 5 stalls the replay with Missing.
    let forward = MoveInput { forward: 127, ..NO_INPUT };
    predictor.record(Sent { seq: 2, stamp: S + 2, input: forward, build: None });
    assert_eq!(replayed(&mut predictor, &field, &habitus, S + 10), Shown::Authority(Why::Missing));
}

#[test]
fn a_loading_chunk_keeps_its_entries_until_it_arrives_or_leaves() {
    let (habitus, mut field) = (habitus(), Field::new());
    let rules = rules(&habitus);
    // Stand near the boundary of chunk (0, 0, 0) looking into chunk (0, 0, 1), which is wanted and still loading.
    let near_edge = standing_at(7.0);
    let target = [4, 8, 16];
    let below = [4, 7, 16];
    field.loading.push(ChunkPos::new(0, 0, 1));
    let mut predictor = Predictor::new();
    predictor.begin_world(8, &MorkBlockTable::default());
    predictor.rebase(&base(S, near_edge, 0), S, &rules, &field);
    let build = Build::Place {
        at: voxel(target),
        block: test_block("stone"),
        look: look_from(&near_edge, below, target, 0.49),
    };
    send(&mut predictor, 1, S + 1, build);
    predictor.rebase(&base(S, near_edge, 0), S + 2, &rules, &field);
    assert_eq!(
        judgement(&predictor, 1),
        Some(Judgement::Unjudged(Cause::Unready)),
        "a wanted chunk still loading keeps its entry and marks it unready"
    );
    // Once the chunk is let go (Absent), the entry leaves.
    field.loading.clear();
    field.gone.push(ChunkPos::new(0, 0, 1));
    predictor.rebase(&base(S, near_edge, 0), S + 3, &rules, &field);
    assert_eq!(predictor.entry(1), None, "once the chunk leaves the replica, the entry leaves too");
}

#[test]
fn an_already_judged_overdue_build_keeps_writing_across_a_zero_step_rebase_and_an_extend_stall() {
    let (habitus, mut field) = (habitus(), Field::new());
    let rules = rules(&habitus);
    let mut predictor = started(8, &field, &rules);
    let (ahead, floor) = ([4, 8, 7], [4, 7, 7]);
    let (closer, closer_floor) = ([4, 8, 6], [4, 7, 6]);
    let down = look_from(&standing(), floor, ahead, 0.49);

    // Build 1 (at z=7) and build 2 (at z=6, blocking sight to z=7 from the player) are judged by extend.
    send(&mut predictor, 1, S + 1, placing(ahead, floor));
    send(&mut predictor, 2, S + 2, placing(closer, closer_floor));
    assert!(matches!(predictor.extend(S + 2, &rules, &field), Some(Shown::Predicted(_))));
    assert_eq!(
        (judgement(&predictor, 1), writes(&predictor, 1), judgement(&predictor, 2), writes(&predictor, 2)),
        (Some(Judgement::Landed), true, Some(Judgement::Landed), true)
    );

    // Actors(tick = S + 2, applied_seq = 0) runs a 0-step rebase: neither overdue build is reached by advance,
    // so both must keep their landed judgement and stay writing for aim and drawing.
    assert!(matches!(predictor.rebase(&base(S + 2, standing(), 0), S + 2, &rules, &field), Shown::Predicted(_)));
    assert_eq!(judgement(&predictor, 1), Some(Judgement::Landed));
    assert!(writes(&predictor, 1), "untaken landed build 1 must stay writing after a 0-step rebase");
    assert!(writes(&predictor, 2), "untaken landed build 2 must stay writing after a 0-step rebase");
    assert_eq!(
        predictor.aim(&habitus, down, &standing(), &field).map(|aim| aim.hit),
        Some(voxel(closer)),
        "aim must still hit the predicted blocks after a 0-step rebase"
    );

    // Extending one tick takes only build 1 (one build per tick): build 2 (still untaken) must not occlude
    // build 1 during build 1's step, and must be restored to writing once extend succeeds.
    assert!(matches!(predictor.extend(S + 3, &rules, &field), Some(Shown::Predicted(_))));
    assert_eq!(judgement(&predictor, 1), Some(Judgement::Landed), "later untaken build 2 must not occlude build 1");
    assert!(writes(&predictor, 1));
    assert_eq!(judgement(&predictor, 2), Some(Judgement::Landed));
    assert!(writes(&predictor, 2), "still-untaken build 2 stays writing after extend");

    // Multi-step extend that hits Why::Missing mid-way: build 2 was previously Landed, build 3 is unjudged None,
    // and walking forward hits seam_z = 5 on a later step after build 3 was touched. Restore puts both back.
    send(&mut predictor, 3, S + 4, placing([4, 8, 8], [4, 7, 8]));
    let forward = MoveInput { forward: 127, ..NO_INPUT };
    predictor.record(Sent { seq: 4, stamp: S + 5, input: forward, build: None });
    field.seam_z = Some(5);
    assert_eq!(predictor.extend(S + 10, &rules, &field), Some(Shown::Authority(Why::Missing)));
    assert_eq!(judgement(&predictor, 2), Some(Judgement::Landed), "build 2 keeps its prior judgement on extend stall");
    assert!(writes(&predictor, 2), "build 2 stays writing on extend stall");
    assert_eq!(judgement(&predictor, 3), None, "build 3 reverts to unjudged when the extend that touched it stalls");
    assert!(!writes(&predictor, 3));
}

#[test]
fn a_landed_entry_does_not_overwrite_a_newer_heard_edit_while_the_resident_chunk_is_behind() {
    let (habitus, mut field) = (habitus(), Field::new());
    let rules = rules(&habitus);
    let mut predictor = started(8, &field, &rules);
    let (ahead, floor) = ([4, 8, 7], [4, 7, 7]);
    let down = look_from(&standing(), floor, ahead, 0.49);

    // Our build 1 places stone at `ahead` and lands at V = 11.
    send(&mut predictor, 1, S + 1, placing(ahead, floor));
    predictor.rebase(&base(S, standing(), 0), S + 2, &rules, &field);
    assert!(predictor.land(1, 11));

    // Resident is still at 10 (worker hasn't installed V = 11 yet), while the replica already heard V = 11
    // and another player's Break at V = 12 (so `field` reads AIR at `ahead`, with heard version 12).
    field.version = 10;
    field.heard = Some(12);
    predictor.rebase(&base(S + 1, standing(), 1), S + 2, &rules, &field);

    // The landed entry stays in Builds until resident >= 11 (for sub-step 4's overlay),
    assert_eq!(predictor.entry(1).map(|e| e.state), Some(State::Landed { version: 11 }));
    // ...but Overlaid must not clobber V = 12's AIR back to V = 11's stone for aim, collision, or judging.
    assert_eq!(
        predictor.aim(&habitus, down, &standing(), &field).map(|aim| aim.hit),
        Some(voxel(floor)),
        "aim must see V = 12's AIR through the floor, not stale V = 11 stone"
    );
    let overlaid = Overlaid { terrain: &field, builds: &predictor.builds };
    assert_eq!(overlaid.collision(voxel(ahead)), Collision::Voxel(bare(AIR)));
    assert!(!overlaid.solid(ahead), "walk collision must see V = 12's AIR, not stale V = 11 stone");
    send(&mut predictor, 2, S + 3, placing(ahead, floor));
    predictor.rebase(&base(S + 1, standing(), 1), S + 3, &rules, &field);
    assert_eq!(
        judgement(&predictor, 2),
        Some(Judgement::Landed),
        "a new place at the broken voxel must land against V = 12, not be denied Taken by stale V = 11"
    );
}

#[test]
fn extending_evicts_entries_of_gone_chunks_and_reached_landed_versions() {
    let (habitus, mut field) = (habitus(), Field::new());
    let rules = rules(&habitus);
    let mut predictor = started(8, &field, &rules);
    send(&mut predictor, 1, S + 1, placing([4, 8, 7], [4, 7, 7]));
    send(&mut predictor, 2, S + 2, placing([4 + 16, 8, 7], [4 + 16, 7, 7]));
    assert!(matches!(predictor.extend(S + 2, &rules, &field), Some(Shown::Predicted(_))));
    assert!(predictor.land(1, 5));
    // Without another Actors frame (no rebase), chunk (0, 0, 0) reaches version 5 and chunk (1, 0, 0) leaves.
    field.version = 5;
    field.gone.push(ChunkPos::new(1, 0, 0));
    assert!(matches!(predictor.extend(S + 3, &rules, &field), Some(Shown::Predicted(_))));
    assert_eq!(predictor.entry(1), None, "landed entry leaves on extend once resident reaches its version");
    assert_eq!(predictor.entry(2), None, "entry in an absent chunk leaves on extend");
}

#[test]
fn the_predictor_is_its_ring_its_counts_its_table_and_a_few_hundred_bytes() {
    let ring = std::mem::size_of::<[Sent; REPLAY_RING]>();
    let counts = std::mem::size_of::<MorkPredictionCounts>() + std::mem::size_of::<MorkBuildCounts>();
    let table = std::mem::size_of::<Builds>();
    let whole = std::mem::size_of::<Predictor>();
    assert!(
        whole <= ring + counts + table + 512,
        "{whole} bytes for a ring of {ring}, counts of {counts}, a table of {table}"
    );
    assert!(table <= 64 * 96, "{table} bytes for the table: the replay asks it at every voxel it reads");
}

#[test]
fn every_outcome_kind_against_a_landed_judgement_matches_counts_and_ignores_repeats() {
    let field = Field::new();
    let habitus = habitus();
    let rules = rules(&habitus);
    let mut predictor = started(8, &field, &rules);

    // Send 5 builds judged Landed on consecutive ticks, spaced along x in front of the player.
    for seq in 1..=5_u32 {
        let x = 1 + seq.cast_signed();
        send(&mut predictor, seq, S + u64::from(seq), placing([x, 8, 6], [x, 7, 6]));
        assert!(matches!(predictor.extend(S + u64::from(seq), &rules, &field), Some(Shown::Predicted(_))));
        assert_eq!(judgement(&predictor, seq), Some(Judgement::Landed));
        assert_eq!(predictor.take_strike(), Some((seq, BuildKind::Place)));
    }
    assert_eq!(predictor.build_counts().sent, 5);
    assert_eq!(predictor.build_counts().judged_landed, 5);
    assert_eq!(predictor.build_counts().entries_high_water, 5);

    // Retire all 5 so they are Applied.
    predictor.rebase(&base(S + 5, standing(), 5), S + 5, &rules, &field);

    // 1: Landed -> stays writing, repeat ignored.
    assert!(!predictor.on_build_outcome(BuildOutcome::Landed { seq: 1, version: 3, others: ChunkVersions::NONE }));
    assert_eq!(predictor.entry(1).map(|e| (e.state, e.writes())), Some((State::Landed { version: 3 }, true)));
    assert!(!predictor.on_build_outcome(BuildOutcome::Landed { seq: 1, version: 3, others: ChunkVersions::NONE }));
    assert_eq!(predictor.build_counts().outcomes_landed, 1);

    // 2: Denied -> entry removed, misprediction + rollback counted, repeat ignored.
    assert!(!predictor.on_build_outcome(BuildOutcome::Denied { seq: 2, reason: Denied::Taken }));
    assert_eq!(predictor.entry(2), None);
    assert!(!predictor.on_build_outcome(BuildOutcome::Denied { seq: 2, reason: Denied::Taken }));

    // 3: Unstored -> entry removed, rollback counted.
    assert!(!predictor.on_build_outcome(BuildOutcome::Unstored { seq: 3 }));
    assert_eq!(predictor.entry(3), None);

    // 4: Dropped -> entry removed, rollback counted.
    assert!(!predictor.on_build_outcome(BuildOutcome::Dropped { first: 4, last: 4 }));
    assert_eq!(predictor.entry(4), None);

    // 5: Refused (already Applied) -> entry removed, rollback counted, no fence raised.
    assert!(!predictor.on_build_outcome(BuildOutcome::Refused { first: 5, last: 5 }));
    assert_eq!(predictor.entry(5), None);
    assert_eq!(predictor.counts().refusals, 0, "an already-applied refused entry does not fence");

    let counts = predictor.build_counts();
    assert_eq!(counts.outcomes_landed, 1);
    assert_eq!(counts.outcomes_denied[Denied::Taken.index()], 1);
    assert_eq!(counts.mispredicted_denied[Denied::Taken.index()], 1);
    assert_eq!(counts.outcomes_unstored, 1);
    assert_eq!(counts.outcomes_dropped, 1);
    assert_eq!(counts.outcomes_refused, 1);
    assert_eq!(counts.rollbacks, 4);
    assert_eq!(counts.outcomes_heard(), 5);
}

#[test]
fn outcomes_while_pending_keep_denied_build_slot_clear_dropped_build_and_fence_refused() {
    let field = Field::new();
    let habitus = habitus();
    let rules = rules(&habitus);

    // Denied/Unstored while pending: entry goes, Sent keeps its build (one build per tick), replay writes nothing.
    {
        let mut predictor = started(8, &field, &rules);
        send(&mut predictor, 1, S + 1, placing([4, 8, 6], [4, 7, 6]));
        send(&mut predictor, 2, S + 1, placing([5, 8, 6], [5, 7, 6]));
        assert!(matches!(predictor.extend(S + 1, &rules, &field), Some(Shown::Predicted(_))));
        assert_eq!(judgement(&predictor, 1), Some(Judgement::Landed));
        assert_eq!(judgement(&predictor, 2), None, "one build per tick: seq 2 waits for S + 2");

        // Deny seq 1 while still pending.
        assert!(!predictor.on_build_outcome(BuildOutcome::Denied { seq: 1, reason: Denied::Empty }));
        assert_eq!(predictor.entry(1), None);

        // Rebase to S + 1: seq 1 still consumes tick S + 1 as a build, so seq 2 still waits for S + 2.
        predictor.rebase(&base(S, standing(), 0), S + 1, &rules, &field);
        assert_eq!(judgement(&predictor, 2), None, "seq 1 kept its build bit, so seq 2 still waits");
        assert!(matches!(predictor.extend(S + 2, &rules, &field), Some(Shown::Predicted(_))));
        assert_eq!(judgement(&predictor, 2), Some(Judgement::Landed));
    }

    // Unstored while pending behaves the same way: keeps build slot, writes nothing.
    {
        let mut predictor = started(8, &field, &rules);
        send(&mut predictor, 1, S + 1, placing([4, 8, 6], [4, 7, 6]));
        send(&mut predictor, 2, S + 1, placing([5, 8, 6], [5, 7, 6]));
        assert!(matches!(predictor.extend(S + 1, &rules, &field), Some(Shown::Predicted(_))));
        assert!(!predictor.on_build_outcome(BuildOutcome::Unstored { seq: 1 }));
        predictor.rebase(&base(S, standing(), 0), S + 1, &rules, &field);
        assert_eq!(judgement(&predictor, 2), None, "unstored keeps its build bit in Sent");
    }

    // Dropped while pending: entry goes AND Sent.build is cleared, so seq 2 folds into tick S + 1!
    {
        let mut predictor = started(8, &field, &rules);
        send(&mut predictor, 1, S + 1, placing([4, 8, 6], [4, 7, 6]));
        send(&mut predictor, 2, S + 1, placing([5, 8, 6], [5, 7, 6]));
        assert!(matches!(predictor.extend(S + 1, &rules, &field), Some(Shown::Predicted(_))));
        assert_eq!(judgement(&predictor, 2), None, "before drop, seq 2 waited behind seq 1");

        assert!(!predictor.on_build_outcome(BuildOutcome::Dropped { first: 1, last: 1 }));
        assert_eq!(predictor.entry(1), None);

        // Rebase to S + 1: seq 1's build was cleared, so applied_at folds seq 1 + seq 2 onto S + 1!
        predictor.rebase(&base(S, standing(), 0), S + 1, &rules, &field);
        assert_eq!(judgement(&predictor, 2), Some(Judgement::Landed), "dropped cleared seq 1's build in Sent");
    }

    // Refused while pending: entry goes and raises the walk fence on rebase.
    {
        let mut predictor = started(8, &field, &rules);
        send(&mut predictor, 1, S + 1, placing([4, 8, 6], [4, 7, 6]));
        assert!(matches!(predictor.extend(S + 1, &rules, &field), Some(Shown::Predicted(_))));
        assert!(predictor.on_build_outcome(BuildOutcome::Refused { first: 1, last: 1 }));
        assert_eq!(predictor.entry(1), None);
        assert_eq!(predictor.counts().refusals, 1);
        assert_eq!(predictor.rebase(&base(S + 1, standing(), 0), S + 2, &rules, &field), Shown::Authority(Why::Fenced));
    }
}

#[test]
fn a_refusal_in_an_outcome_and_in_a_frame_for_the_same_seq_fences_only_once() {
    let field = Field::new();
    let habitus = habitus();
    let rules = rules(&habitus);

    // Order A: BuildOutcome::Refused arrives before the Actors frame carrying refused_seq.
    {
        let mut predictor = started(8, &field, &rules);
        send(&mut predictor, 1, S + 1, placing([4, 8, 6], [4, 7, 6]));
        assert!(matches!(predictor.extend(S + 1, &rules, &field), Some(Shown::Predicted(_))));

        predictor.on_build_outcome(BuildOutcome::Refused { first: 1, last: 1 });
        assert_eq!(predictor.counts().refusals, 1);

        // Frame arrives with the same refused_seq and applied_seq still below it: fences once, does not recount.
        let refused_frame = Base { refused_seq: 1, ..base(S + 1, standing(), 0) };
        assert_eq!(predictor.rebase(&refused_frame, S + 2, &rules, &field), Shown::Authority(Why::Fenced));
        assert_eq!(predictor.counts().refusals, 1, "same seq in frame does not recount");
        assert_eq!(predictor.counts().fenced, 1);

        // Server applies past seq 1 while still reporting refused_seq == 1: fence clears and does not re-fence.
        let cleared = Base { refused_seq: 1, ..base(S + 2, standing(), 1) };
        assert!(matches!(predictor.rebase(&cleared, S + 3, &rules, &field), Shown::Predicted(_)));
        assert_eq!(predictor.counts().refusals, 1);
        assert_eq!(predictor.counts().fenced, 1);
    }

    // Order B: Actors frame carrying refused_seq arrives before BuildOutcome::Refused.
    {
        let mut predictor = started(8, &field, &rules);
        send(&mut predictor, 1, S + 1, placing([4, 8, 6], [4, 7, 6]));
        assert!(matches!(predictor.extend(S + 1, &rules, &field), Some(Shown::Predicted(_))));

        let refused_frame = Base { refused_seq: 1, ..base(S + 1, standing(), 0) };
        assert_eq!(predictor.rebase(&refused_frame, S + 2, &rules, &field), Shown::Authority(Why::Fenced));
        assert_eq!(predictor.counts().refusals, 1);

        // Outcome arrives while entry is still pending (or after fence cleared): does not recount or re-fence.
        predictor.on_build_outcome(BuildOutcome::Refused { first: 1, last: 1 });
        assert_eq!(predictor.counts().refusals, 1, "same seq in outcome does not recount");

        let cleared = Base { refused_seq: 1, ..base(S + 2, standing(), 1) };
        assert!(matches!(predictor.rebase(&cleared, S + 3, &rules, &field), Shown::Predicted(_)));
        assert_eq!(predictor.counts().refusals, 1);
    }
}

#[test]
fn a_two_build_chain_unwinds_when_the_first_is_rolled_back_by_an_outcome() {
    let field = Field::new();
    let habitus = habitus();
    let rules = rules(&habitus);
    let mut predictor = started(8, &field, &rules);

    // Place block A on the floor, then block B on top of A.
    send(&mut predictor, 1, S + 1, placing([4, 8, 6], [4, 7, 6]));
    send(&mut predictor, 2, S + 2, placing([4, 9, 6], [4, 8, 6]));
    assert!(matches!(predictor.extend(S + 2, &rules, &field), Some(Shown::Predicted(_))));
    assert_eq!((judgement(&predictor, 1), writes(&predictor, 1)), (Some(Judgement::Landed), true));
    assert_eq!((judgement(&predictor, 2), writes(&predictor, 2)), (Some(Judgement::Landed), true));

    // Server denies block A; next rebase re-judges block B against the world without A -> Floating!
    predictor.on_build_outcome(BuildOutcome::Denied { seq: 1, reason: Denied::Taken });
    assert_eq!(predictor.entry(1), None);
    predictor.rebase(&base(S + 1, standing(), 1), S + 2, &rules, &field);
    assert_eq!(judgement(&predictor, 2), Some(Judgement::Denied(Denied::Floating)));
    assert!(!writes(&predictor, 2), "the dependent build stopped writing when its base rolled back");
}

#[test]
fn a_covered_build_with_no_outcome_is_missed_at_strictly_cover_plus_repeats_plus_one() {
    use crate::protocol::BUILD_OUTCOME_REPEATS;

    let field = Field::new();
    let habitus = habitus();
    let rules = rules(&habitus);
    let repeats = u64::from(BUILD_OUTCOME_REPEATS);

    // Covered by applied_seq >= seq.
    {
        let mut predictor = started(8, &field, &rules);
        send(&mut predictor, 1, S + 1, placing([4, 8, 6], [4, 7, 6]));
        assert!(matches!(predictor.extend(S + 1, &rules, &field), Some(Shown::Predicted(_))));

        let cover = S + 2;
        predictor.rebase(&base(cover, standing(), 1), cover, &rules, &field);
        assert_eq!(predictor.entry(1).and_then(|e| e.cover_tick()), u32::try_from(cover).ok());
        assert_eq!(predictor.build_counts().missed, 0);

        // Through cover + R: still held.
        predictor.rebase(&base(cover + repeats, standing(), 1), cover + repeats, &rules, &field);
        assert!(predictor.entry(1).is_some(), "still held at cover + R");
        assert_eq!(predictor.build_counts().missed, 0);

        // At cover + R + 1: missed and dropped.
        predictor.rebase(&base(cover + repeats + 1, standing(), 1), cover + repeats + 1, &rules, &field);
        assert_eq!(predictor.entry(1), None, "dropped at cover + R + 1");
        assert_eq!(predictor.build_counts().missed, 1);
    }

    // Covered by refused_seq == seq (while applied_seq < seq).
    {
        let mut predictor = started(8, &field, &rules);
        send(&mut predictor, 1, S + 1, placing([4, 8, 6], [4, 7, 6]));
        assert!(matches!(predictor.extend(S + 1, &rules, &field), Some(Shown::Predicted(_))));

        let cover = S + 2;
        let refused_base = |tick| Base { refused_seq: 1, ..base(tick, standing(), 0) };
        predictor.rebase(&refused_base(cover), cover, &rules, &field);
        assert_eq!(predictor.entry(1).and_then(|e| e.cover_tick()), u32::try_from(cover).ok());

        predictor.rebase(&refused_base(cover + repeats), cover + repeats, &rules, &field);
        assert!(predictor.entry(1).is_some(), "still held at cover + R");
        assert_eq!(predictor.build_counts().missed, 0);

        predictor.rebase(&refused_base(cover + repeats + 1), cover + repeats + 1, &rules, &field);
        assert_eq!(predictor.entry(1), None, "dropped at cover + R + 1");
        assert_eq!(predictor.build_counts().missed, 1);
    }
}

#[test]
fn strike_follows_first_judgement_and_denials_after_stamp_gap_and_mispredicted_landed_count() {
    let field = Field::new();
    let habitus = habitus();
    let rules = rules(&habitus);
    let mut predictor = started(8, &field, &rules);

    // Denied on first judgement (breaking air): no strike emitted, judged_denied counted.
    send(&mut predictor, 1, S + 1, breaking([4, 9, 6]));
    assert!(matches!(predictor.extend(S + 1, &rules, &field), Some(Shown::Predicted(_))));
    assert_eq!(judgement(&predictor, 1), Some(Judgement::Denied(Denied::Empty)));
    assert_eq!(predictor.take_strike(), None, "denied at send does not start a strike");
    assert_eq!(predictor.build_counts().judged_denied[Denied::Empty.index()], 1);

    // Server says seq 1 actually landed (misprediction): entry writes, mispredicted_landed counted.
    assert!(!predictor.on_build_outcome(BuildOutcome::Landed { seq: 1, version: 2, others: ChunkVersions::NONE }));
    assert_eq!(predictor.entry(1).map(|e| (e.state, e.writes())), Some((State::Landed { version: 2 }, true)));
    assert_eq!(predictor.build_counts().mispredicted_landed, 1);

    // Stamp gap: S + 1 -> S + 4 (gap > 1 tick). Build judged Landed, then denied by server.
    send(&mut predictor, 2, S + 4, placing([4, 8, 6], [4, 7, 6]));
    assert!(matches!(predictor.extend(S + 4, &rules, &field), Some(Shown::Predicted(_))));
    assert_eq!(predictor.take_strike(), Some((2, BuildKind::Place)));
    predictor.on_build_outcome(BuildOutcome::Denied { seq: 2, reason: Denied::OutOfReach });
    assert_eq!(predictor.build_counts().denials_after_stamp_gap, 1);

    // Denied where Denied was judged: no rollback.
    send(&mut predictor, 3, S + 5, breaking([4, 9, 6]));
    assert!(matches!(predictor.extend(S + 5, &rules, &field), Some(Shown::Predicted(_))));
    assert_eq!(predictor.take_strike(), None);
    let rollbacks_before = predictor.build_counts().rollbacks;
    assert!(!predictor.on_build_outcome(BuildOutcome::Denied { seq: 3, reason: Denied::Empty }));
    assert_eq!(predictor.build_counts().rollbacks, rollbacks_before);
    assert_eq!(predictor.build_counts().denials_after_stamp_gap, 1, "consecutive stamp did not add a gap denial");
}

#[test]
fn placement_reset_clears_pending_entries_while_applied_entries_still_resolve_on_outcome() {
    let field = Field::new();
    let habitus = habitus();
    let rules = rules(&habitus);
    let mut predictor = started(8, &field, &rules);

    send(&mut predictor, 1, S + 1, placing([4, 8, 6], [4, 7, 6]));
    send(&mut predictor, 2, S + 2, placing([5, 8, 6], [5, 7, 6]));
    assert!(matches!(predictor.extend(S + 2, &rules, &field), Some(Shown::Predicted(_))));
    // Retire seq 1 (Applied), leave seq 2 Pending.
    predictor.rebase(&base(S + 1, standing(), 1), S + 2, &rules, &field);
    assert_eq!(predictor.entry(1).map(|e| e.state), Some(State::Applied));
    assert_eq!(predictor.entry(2).map(|e| e.state), Some(State::Pending));

    // Placement change (Sim::place -> Predictor::reset): pending goes, applied stays.
    predictor.reset();
    assert_eq!(predictor.entry(2), None, "pending entry cleared by placement reset");
    assert_eq!(predictor.entry(1).map(|e| e.state), Some(State::Applied), "applied entry kept");

    // Outcome for applied seq 1 still resolves after the reset.
    assert!(!predictor.on_build_outcome(BuildOutcome::Landed { seq: 1, version: 4, others: ChunkVersions::NONE }));
    assert_eq!(predictor.entry(1).map(|e| e.state), Some(State::Landed { version: 4 }));
}

#[test]
fn a_build_sent_after_an_overtaking_base_is_judged() {
    let field = Field::new();
    let habitus = habitus();
    let rules = rules(&habitus);
    // Non-integer, wire-quantised position so `told_position` idempotence is exercised on fractional steps.
    let quantised = told_position(&MorkPosition { chunk: [0, 0, 0], offset: [2.123, 4.0, 2.345] });
    let pose = ActorState { position: quantised, grounded: true, ..ActorState::default() };

    let mut predictor = Predictor::new();
    predictor.begin_world(8, &MorkBlockTable::default());
    predictor.rebase(&base(S, pose, 0), S, &rules, &field);
    // Overtaking base: target S < base.tick S + 5.
    let shown = predictor.rebase(&base(S + 5, pose, 0), S, &rules, &field);
    assert_eq!(shown, Shown::Predicted(pose));

    // Aim from the zero-step horizon equals aim from `server_pose`.
    let down = look_from(&pose, [4, 7, 6], [4, 8, 6], 0.49);
    let expected_aim =
        build::aim_from(&habitus, field.table(), &quantised, habitus.eye_height, down, |at| field.block(at));
    assert!(expected_aim.is_some());
    assert_eq!(predictor.aim(&habitus, down, &pose, &field), expected_aim);

    // A build sent after the overtaking base is judged by extend, not sent unjudged_fallback.
    let build = Build::Place { at: voxel([4, 8, 6]), block: test_block("stone"), look: down };
    send(&mut predictor, 1, S + 6, build);
    assert!(matches!(predictor.extend(S + 6, &rules, &field), Some(Shown::Predicted(_))));
    assert_eq!(predictor.build_counts().judged_landed, 1);
    assert_eq!(predictor.build_counts().unjudged_fallback, 0);
}

#[test]
fn a_refused_outcome_without_an_actors_frame_fences_aim_record_and_extend() {
    let field = Field::new();
    let habitus = habitus();
    let rules = rules(&habitus);
    let mut predictor = started(8, &field, &rules);

    // Move forward so the predicted horizon is ahead of `server_pose`.
    let forward = MoveInput { forward: 127, ..NO_INPUT };
    for step in 1..=6u32 {
        predictor.record(Sent { seq: step, stamp: S + u64::from(step), input: forward, build: None });
    }
    let build = placing([4, 8, 6], [4, 7, 6]);
    send(&mut predictor, 7, S + 7, build);
    assert!(matches!(predictor.extend(S + 7, &rules, &field), Some(Shown::Predicted(_))));
    assert!(predictor.horizon().is_some());

    // Refused outcome arrives without an Actors frame in the same pump: raises the fence at once,
    // deferring fallback publication until the end of the pump.
    assert!(predictor.on_build_outcome(BuildOutcome::Refused { first: 7, last: 7 }));
    assert_eq!(predictor.horizon(), None, "fenced predictor reports no horizon");
    assert_eq!(predictor.counts().fallbacks_entered, 0, "fallback publication is deferred to end of pump");

    // Aim reads server_pose rather than the fenced horizon.
    let server_pose = standing().position;
    let look = look_from(&standing(), [4, 7, 6], [4, 8, 6], 0.49);
    let expected =
        build::aim_from(&habitus, field.table(), &server_pose, habitus.eye_height, look, |at| field.block(at));
    assert_eq!(predictor.aim(&habitus, look, &standing(), &field), expected);

    // End of pump with no Actors frame publishes the fenced fallback once.
    assert_eq!(predictor.fall_back_fenced(standing()), Shown::Authority(Why::Fenced));
    assert_eq!(predictor.counts().fallbacks_entered, 1, "deferred fallback enters fallback");
    assert_eq!(predictor.counts().fallback_jumps, 1, "snapping back from moved horizon counts as a fallback jump");

    // New build recorded while fenced is Unjudged(Fallback) and extend does not run.
    send(&mut predictor, 8, S + 8, build);
    assert_eq!(predictor.entry(8).and_then(|e| e.judgement), Some(Judgement::Unjudged(Cause::Fallback)));
    assert_eq!(predictor.build_counts().unjudged_fallback, 1);
    assert_eq!(predictor.extend(S + 8, &rules, &field), None, "extend does not run on a fenced horizon");
}

#[test]
fn end_world_keeps_refused_seen_across_world_sessions() {
    let field = Field::new();
    let habitus = habitus();
    let rules = rules(&habitus);
    let mut predictor = started(8, &field, &rules);

    // Refusal of seq 5 in the first world session.
    let first_refused = Base { refused_seq: 5, ..base(S + 1, standing(), 4) };
    assert_eq!(predictor.rebase(&first_refused, S + 2, &rules, &field), Shown::Authority(Why::Fenced));
    assert_eq!(predictor.counts().refusals, 1);

    // World session ends while the connection stays up; Pilot keeps echoing refused_seq = 5.
    predictor.end_world();
    predictor.begin_world(8, &MorkBlockTable::default());
    let next_world_base = Base { refused_seq: 5, ..base(S + 10, standing(), 4) };
    let shown = predictor.rebase(&next_world_base, S + 10, &rules, &field);
    assert_eq!(predictor.counts().refusals, 1, "end_world must not double-count an old refusal");
    assert_eq!(shown, Shown::Predicted(standing()), "old echoed refusal must not re-fence the new world");
}

#[test]
fn a_build_first_judged_unjudged_fallback_on_retire_or_outcome_still_starts_its_strike() {
    let habitus = habitus();
    let rules = rules(&habitus);

    // Path A: extend stalls on Why::Missing (restore_pending keeps judgement None), then retire marks Unjudged(Fallback).
    let mut field = Field::new();
    let mut predictor = started(8, &field, &rules);
    send(&mut predictor, 1, S + 1, placing([4, 8, 6], [4, 7, 6]));
    field.seam_z = Some(3);
    assert_eq!(predictor.extend(S + 1, &rules, &field), Some(Shown::Authority(Why::Missing)));
    assert_eq!(predictor.entry(1).and_then(|e| e.judgement), None, "restore_pending leaves judgement None");
    assert_eq!(predictor.take_strike(), None, "no strike started when extend stalled");
    field.seam_z = None;
    predictor.rebase(&base(S + 1, standing(), 1), S + 1, &rules, &field);
    assert_eq!(predictor.entry(1).and_then(|e| e.judgement), Some(Judgement::Unjudged(Cause::Fallback)));
    assert_eq!(predictor.build_counts().unjudged_fallback, 1, "counted once on retire, not again in commit");
    assert_eq!(
        predictor.take_strike(),
        Some((1, BuildKind::Place)),
        "retire starts the strike for newly unjudged build"
    );
    // A subsequent rebase must neither re-count nor re-start the strike for the already-applied entry.
    predictor.rebase(&base(S + 2, standing(), 1), S + 2, &rules, &field);
    assert_eq!(predictor.build_counts().unjudged_fallback, 1);
    assert_eq!(predictor.take_strike(), None);

    // Path B: extend stalls on Why::Missing, then Landed outcome arrives before retire.
    let mut field = Field::new();
    let mut predictor = started(8, &field, &rules);
    send(&mut predictor, 1, S + 1, placing([4, 8, 6], [4, 7, 6]));
    field.seam_z = Some(3);
    assert_eq!(predictor.extend(S + 1, &rules, &field), Some(Shown::Authority(Why::Missing)));
    assert_eq!(predictor.take_strike(), None);
    predictor.on_build_outcome(BuildOutcome::Landed { seq: 1, version: 2, others: ChunkVersions::NONE });
    assert_eq!(predictor.entry(1).and_then(|e| e.judgement), Some(Judgement::Unjudged(Cause::Fallback)));
    assert_eq!(
        predictor.take_strike(),
        Some((1, BuildKind::Place)),
        "Landed outcome starts the strike for a build first judged Unjudged(Fallback)"
    );
}

#[test]
fn a_build_with_no_free_shown_slot_goes_unpredicted_and_an_already_judged_build_keeps_its_judgement() {
    let habitus = habitus();
    let rules = rules(&habitus);
    let field = Field::new();
    field.has_slot.set(false);
    let mut predictor = started(8, &field, &rules);

    // No free shown slot: build is sent unpredicted as Cause::NoSlot, writes nothing, strike still starts.
    send(&mut predictor, 1, S + 1, placing([4, 8, 6], [4, 7, 6]));
    predictor.extend(S + 1, &rules, &field);
    assert_eq!(predictor.entry(1).and_then(|e| e.judgement), Some(Judgement::Unjudged(Cause::NoSlot)));
    assert_eq!(predictor.entry(1).map(|e| e.writes()), Some(false));
    assert_eq!(predictor.build_counts().unjudged_no_slot, 1);
    assert_eq!(predictor.take_strike(), Some((1, BuildKind::Place)));

    // Now a slot is free: next build is judged Landed and writes.
    field.has_slot.set(true);
    send(&mut predictor, 2, S + 2, placing([5, 8, 6], [5, 7, 6]));
    predictor.extend(S + 2, &rules, &field);
    assert_eq!(predictor.entry(2).and_then(|e| e.judgement), Some(Judgement::Landed));
    assert_eq!(predictor.entry(2).map(|e| e.writes()), Some(true));
    assert_eq!(predictor.build_counts().judged_landed, 1);

    // If the pool later empties, replaying seq 2 keeps its Landed judgement.
    field.has_slot.set(false);
    predictor.rebase(&base(S + 1, standing(), 1), S + 2, &rules, &field);
    assert_eq!(predictor.entry(2).and_then(|e| e.judgement), Some(Judgement::Landed));
    assert_eq!(predictor.entry(2).map(|e| e.writes()), Some(true));
    assert_eq!(predictor.build_counts().unjudged_no_slot, 1);
}

#[test]
fn every_outcome_against_every_judgement_matrix() {
    use crate::protocol::BuildOutcome;

    let habitus = habitus();
    let rules = rules(&habitus);

    // Part 1: every Denied reason against Judgement::Landed (mispredicted + rollback),
    // and against Judgement::Denied (matched, no misprediction, no rollback).
    for reason in Denied::all() {
        let field = Field::new();
        let mut predictor = started(16, &field, &rules);
        send(&mut predictor, 1, S + 1, placing([4, 8, 6], [4, 7, 6]));
        predictor.extend(S + 1, &rules, &field);
        assert_eq!(judgement(&predictor, 1), Some(Judgement::Landed));
        let _ = predictor.take_strike();

        assert!(!predictor.on_build_outcome(BuildOutcome::Denied { seq: 1, reason }));
        assert!(predictor.entry(1).is_none());
        let c = predictor.build_counts();
        assert_eq!(c.outcomes_denied[reason.index()], 1, "denied outcome counted for {reason:?}");
        assert_eq!(c.mispredicted_denied[reason.index()], 1, "mispredicted denied counted for {reason:?}");
        assert_eq!(c.rollbacks, 1, "landed guess rolled back on {reason:?}");

        // Now judged Denied(Taken): server Denied(reason) must NOT count as mispredicted or rollback.
        send(&mut predictor, 2, S + 2, placing([4, 7, 6], [4, 6, 6]));
        predictor.extend(S + 2, &rules, &field);
        assert_eq!(judgement(&predictor, 2), Some(Judgement::Denied(Denied::Taken)));
        let _ = predictor.take_strike();

        assert!(!predictor.on_build_outcome(BuildOutcome::Denied { seq: 2, reason }));
        assert!(predictor.entry(2).is_none());
        let c = predictor.build_counts();
        assert_eq!(c.outcomes_denied[reason.index()], 2);
        assert_eq!(c.mispredicted_denied[reason.index()], 1, "judged-denied build is not mispredicted on {reason:?}");
        assert_eq!(c.rollbacks, 1, "judged-denied build does not roll back on {reason:?}");
    }

    // Part 2: all 5 outcomes against Judgement::Denied(Taken).
    {
        let field = Field::new();
        let mut predictor = started(16, &field, &rules);
        for seq in 1..=5_u32 {
            send(&mut predictor, seq, S + u64::from(seq), placing([4, 7, 6], [4, 6, 6]));
            predictor.extend(S + u64::from(seq), &rules, &field);
            assert_eq!(judgement(&predictor, seq), Some(Judgement::Denied(Denied::Taken)));
        }
        // Landed against Denied -> mispredicted_landed, entry becomes Landed { version } and writes!
        assert!(!predictor.on_build_outcome(BuildOutcome::Landed { seq: 1, version: 5, others: ChunkVersions::NONE }));
        assert_eq!(predictor.entry(1).map(|e| e.state), Some(builds::State::Landed { version: 5 }));
        assert!(writes(&predictor, 1), "server Landed overrules Denied judgement and writes");
        // Denied against Denied -> removed, no rollback, no misprediction.
        assert!(!predictor.on_build_outcome(BuildOutcome::Denied { seq: 2, reason: Denied::Taken }));
        assert!(predictor.entry(2).is_none());
        // Unstored against Denied -> removed, no rollback.
        assert!(!predictor.on_build_outcome(BuildOutcome::Unstored { seq: 3 }));
        assert!(predictor.entry(3).is_none());
        // Dropped against Denied -> removed, clears Sent.build, no rollback.
        assert!(!predictor.on_build_outcome(BuildOutcome::Dropped { first: 4, last: 4 }));
        assert!(predictor.entry(4).is_none());
        assert!(predictor.ring.iter().find(|s| s.seq == 4).is_some_and(|s| s.build.is_none()));
        // Refused against Denied -> removed, fences, no rollback.
        assert!(predictor.on_build_outcome(BuildOutcome::Refused { first: 5, last: 5 }));
        assert!(predictor.entry(5).is_none());
        assert_eq!(predictor.horizon(), None, "Refused fences even against Denied judgement");

        let c = predictor.build_counts();
        assert_eq!(c.outcomes_landed, 1);
        assert_eq!(c.mispredicted_landed, 1);
        assert_eq!(c.outcomes_denied[Denied::Taken.index()], 1);
        assert_eq!(c.outcomes_unstored, 1);
        assert_eq!(c.outcomes_dropped, 1);
        assert_eq!(c.outcomes_refused, 1);
        assert_eq!(c.rollbacks, 0, "no Denied-judged build ever rolls back");
    }

    // Part 3: all 5 outcomes against Judgement::Unjudged(Cause::FullFrame).
    {
        let mut field = Field::new();
        field.incomplete = true;
        let mut predictor = started(16, &field, &rules);
        for seq in 1..=5_u32 {
            send(&mut predictor, seq, S + u64::from(seq), placing([4, 8, 6], [4, 7, 6]));
            predictor.extend(S + u64::from(seq), &rules, &field);
            assert_eq!(judgement(&predictor, seq), Some(Judgement::Unjudged(Cause::FullFrame)));
            assert!(!writes(&predictor, seq));
        }
        // Landed against Unjudged -> becomes Landed { version } and writes; NOT mispredicted.
        assert!(!predictor.on_build_outcome(BuildOutcome::Landed { seq: 1, version: 3, others: ChunkVersions::NONE }));
        assert_eq!(predictor.entry(1).map(|e| e.state), Some(builds::State::Landed { version: 3 }));
        assert!(writes(&predictor, 1));
        // Denied, Unstored, Dropped, Refused against Unjudged -> removed, no misprediction, no rollback.
        assert!(!predictor.on_build_outcome(BuildOutcome::Denied { seq: 2, reason: Denied::Occupied }));
        assert!(!predictor.on_build_outcome(BuildOutcome::Unstored { seq: 3 }));
        assert!(!predictor.on_build_outcome(BuildOutcome::Dropped { first: 4, last: 4 }));
        assert!(predictor.ring.iter().find(|s| s.seq == 4).is_some_and(|s| s.build.is_none()));
        assert!(predictor.on_build_outcome(BuildOutcome::Refused { first: 5, last: 5 }));
        assert_eq!(predictor.horizon(), None, "Refused fences against Unjudged");

        let c = predictor.build_counts();
        assert_eq!(c.unjudged_full_frame, 5);
        assert_eq!(c.outcomes_landed, 1);
        assert_eq!(c.outcomes_denied[Denied::Occupied.index()], 1);
        assert_eq!(c.outcomes_unstored, 1);
        assert_eq!(c.outcomes_dropped, 1);
        assert_eq!(c.outcomes_refused, 1);
        assert_eq!(c.mispredicted_landed, 0);
        assert_eq!(c.mispredicted_denied, [0; 9]);
        assert_eq!(c.rollbacks, 0, "no Unjudged build ever rolls back");
    }
}

#[test]
fn every_unjudged_cause_is_counted_separately_and_writes_nothing() {
    let habitus = habitus();
    let rules = rules(&habitus);
    // Capacity 5 so the 6th build hits unjudged_table_full.
    let mut field = Field::new();
    let mut predictor = Predictor::new();
    predictor.begin_world(5, &MorkBlockTable::default());

    // 1. Cause::Fallback: build sent while no horizon (server pose shown), then retired on rebase.
    send(&mut predictor, 1, S + 1, placing([4, 8, 6], [4, 7, 6]));
    predictor.rebase(&base(S + 1, standing(), 1), S + 1, &rules, &field);
    assert_eq!(judgement(&predictor, 1), Some(Judgement::Unjudged(Cause::Fallback)));
    assert!(!writes(&predictor, 1));

    // 2. Cause::Unready: build reads across unready seam.
    field.seam_z = Some(6);
    send(&mut predictor, 2, S + 2, placing([4, 8, 6], [4, 7, 6]));
    predictor.extend(S + 2, &rules, &field);
    assert_eq!(judgement(&predictor, 2), Some(Judgement::Unjudged(Cause::Unready)));
    assert!(!writes(&predictor, 2));
    field.seam_z = None;

    // 3. Cause::Crowded: remote actor beside placed voxel.
    field.others.push((habitus, actor_at(2.25, 3.25)));
    send(&mut predictor, 3, S + 3, placing([4, 8, 6], [4, 7, 6]));
    predictor.extend(S + 3, &rules, &field);
    assert_eq!(judgement(&predictor, 3), Some(Judgement::Unjudged(Cause::Crowded)));
    assert!(!writes(&predictor, 3));
    field.others.clear();

    // 4. Cause::FullFrame: the told set may have left an actor out.
    field.incomplete = true;
    send(&mut predictor, 4, S + 4, placing([4, 8, 6], [4, 7, 6]));
    predictor.extend(S + 4, &rules, &field);
    assert_eq!(judgement(&predictor, 4), Some(Judgement::Unjudged(Cause::FullFrame)));
    assert!(!writes(&predictor, 4));
    field.incomplete = false;

    // 5. Cause::NoSlot: no free shown slot for chunk.
    field.has_slot.set(false);
    send(&mut predictor, 5, S + 5, placing([4, 8, 6], [4, 7, 6]));
    predictor.extend(S + 5, &rules, &field);
    assert_eq!(judgement(&predictor, 5), Some(Judgement::Unjudged(Cause::NoSlot)));
    assert!(!writes(&predictor, 5));
    field.has_slot.set(true);

    // 6. Table full: 5 entries already tracked, 6th is untracked.
    send(&mut predictor, 6, S + 6, placing([4, 8, 6], [4, 7, 6]));
    assert!(predictor.entry(6).is_none());

    let c = predictor.build_counts();
    assert_eq!(c.sent, 6);
    assert_eq!(c.unjudged_fallback, 1);
    assert_eq!(c.unjudged_unready, 1);
    assert_eq!(c.unjudged_crowded, 1);
    assert_eq!(c.unjudged_full_frame, 1);
    assert_eq!(c.unjudged_no_slot, 1);
    assert_eq!(c.unjudged_table_full, 1);
    assert_eq!(c.entries_high_water, 5);
}

#[test]
fn capacity_edges_full_table_recovery_whole_lead_stall_and_refusal_burst() {
    use crate::content::MAX_PREDICTED_BUILDS;
    use crate::protocol::BuildOutcome;

    let habitus = habitus();
    let rules = rules(&habitus);
    let field = Field::new();

    // (a) Fill table to MAX_PREDICTED_BUILDS (64), overflow once, resolve one, then track again.
    {
        let mut predictor = started(MAX_PREDICTED_BUILDS, &field, &rules);
        for seq in 1..=MAX_PREDICTED_BUILDS {
            send(&mut predictor, seq, S + u64::from(seq), placing([4, 8, 6], [4, 7, 6]));
        }
        assert_eq!(predictor.pending_builds(), MAX_PREDICTED_BUILDS as usize);
        assert_eq!(predictor.build_counts().entries_high_water, MAX_PREDICTED_BUILDS);

        // 65th build overflows the table.
        send(
            &mut predictor,
            MAX_PREDICTED_BUILDS + 1,
            S + u64::from(MAX_PREDICTED_BUILDS) + 1,
            placing([4, 8, 6], [4, 7, 6]),
        );
        assert_eq!(predictor.build_counts().unjudged_table_full, 1);
        assert!(predictor.entry(MAX_PREDICTED_BUILDS + 1).is_none());

        // Resolving seq 1 frees a slot so seq 66 is tracked.
        assert!(!predictor.on_build_outcome(BuildOutcome::Denied { seq: 1, reason: Denied::Taken }));
        send(
            &mut predictor,
            MAX_PREDICTED_BUILDS + 2,
            S + u64::from(MAX_PREDICTED_BUILDS) + 2,
            placing([4, 8, 6], [4, 7, 6]),
        );
        assert!(predictor.entry(MAX_PREDICTED_BUILDS + 2).is_some());
        assert_eq!(predictor.pending_builds(), MAX_PREDICTED_BUILDS as usize);
    }

    // (b) A stall dropping a whole lead's builds (12 > BUILD_OUTCOME_RING = 8) in one Dropped span.
    {
        let mut predictor = started(32, &field, &rules);
        let lead_builds: u32 = 12;
        for seq in 1..=lead_builds {
            let i = (seq - 1).cast_signed();
            let x = 3 + (i % 4);
            let z = 8 - (i / 4);
            send(&mut predictor, seq, S + u64::from(seq), placing([x, 8, z], [x, 7, z]));
            predictor.extend(S + u64::from(seq), &rules, &field);
            assert_eq!(judgement(&predictor, seq), Some(Judgement::Landed), "seq {seq} judged landed");
        }
        assert!(!predictor.on_build_outcome(BuildOutcome::Dropped { first: 1, last: lead_builds }));
        assert_eq!(predictor.pending_builds(), 0, "all dropped builds removed");
        assert_eq!(predictor.build_counts().outcomes_dropped, u64::from(lead_builds));
        assert_eq!(predictor.build_counts().rollbacks, u64::from(lead_builds));
        for sent in &predictor.ring {
            assert!(sent.build.is_none(), "Dropped span cleared Sent.build for seq {}", sent.seq);
        }
    }

    // (c) A burst of 10 refusals arriving in one Refused span rolls back all 10 and fences once.
    {
        let mut predictor = started(32, &field, &rules);
        let burst: u32 = 10;
        for seq in 1..=burst {
            let i = (seq - 1).cast_signed();
            let x = 3 + (i % 4);
            let z = 8 - (i / 4);
            send(&mut predictor, seq, S + u64::from(seq), placing([x, 8, z], [x, 7, z]));
            predictor.extend(S + u64::from(seq), &rules, &field);
            assert_eq!(judgement(&predictor, seq), Some(Judgement::Landed));
        }
        assert!(predictor.on_build_outcome(BuildOutcome::Refused { first: 1, last: burst }));
        assert_eq!(predictor.pending_builds(), 0);
        assert_eq!(predictor.build_counts().outcomes_refused, u64::from(burst));
        assert_eq!(predictor.build_counts().rollbacks, u64::from(burst));
        assert_eq!(predictor.horizon(), None, "Refused burst raises walk fence");
    }
}

#[test]
fn fence_and_fallback_keep_existing_entries_and_send_new_builds_unjudged() {
    use crate::protocol::BuildOutcome;

    let habitus = habitus();
    let rules = rules(&habitus);
    let field = Field::new();
    let mut predictor = started(16, &field, &rules);

    // Seq 1 applied (retired from ring, awaiting outcome) and seq 2 pending, both writing.
    send(&mut predictor, 1, S + 1, placing([4, 8, 6], [4, 7, 6]));
    send(&mut predictor, 2, S + 2, placing([5, 8, 6], [5, 7, 6]));
    predictor.extend(S + 2, &rules, &field);
    predictor.rebase(&base(S + 1, standing(), 1), S + 2, &rules, &field);
    assert_eq!(predictor.entry(1).map(|e| e.state), Some(builds::State::Applied));
    assert_eq!(predictor.entry(2).map(|e| e.state), Some(builds::State::Pending));
    assert!(writes(&predictor, 1) && writes(&predictor, 2));

    // Raise a fence via lose(): existing applied and pending entries stay writing; new build goes Unjudged(Fallback).
    predictor.lose(2);
    assert!(writes(&predictor, 1) && writes(&predictor, 2), "fenced predictor keeps existing entries writing");
    send(&mut predictor, 3, S + 3, placing([6, 8, 6], [6, 7, 6]));
    assert_eq!(predictor.extend(S + 3, &rules, &field), None, "extend does nothing while fenced");

    // Rebase still fenced (applied_seq = 1 < fence 2): fallback shown, existing entries still write.
    let shown = predictor.rebase(&base(S + 2, standing(), 1), S + 3, &rules, &field);
    assert!(matches!(shown, Shown::Authority(Why::Fenced)));
    assert!(writes(&predictor, 1) && writes(&predictor, 2));

    // Server catches up past fence (applied_seq = 3): seq 3 retired without replay judgement -> Unjudged(Fallback),
    // seq 1 resolves on outcome, and seq 2 resolves on outcome.
    let shown = predictor.rebase(&base(S + 3, standing(), 3), S + 3, &rules, &field);
    assert!(matches!(shown, Shown::Predicted(_)));
    assert_eq!(judgement(&predictor, 3), Some(Judgement::Unjudged(Cause::Fallback)));
    assert_eq!(predictor.build_counts().unjudged_fallback, 1);
    assert!(!predictor.on_build_outcome(BuildOutcome::Landed { seq: 1, version: 2, others: ChunkVersions::NONE }));
    assert!(!predictor.on_build_outcome(BuildOutcome::Denied { seq: 2, reason: Denied::Taken }));
    assert!(!predictor.on_build_outcome(BuildOutcome::Landed { seq: 3, version: 3, others: ChunkVersions::NONE }));
    assert_eq!(predictor.build_counts().rollbacks, 1);
}

#[test]
fn a_gap_under_a_placed_entry_stalls_replay_with_missing_and_absent_chunk_drops_entries() {
    let habitus = habitus();
    let rules = rules(&habitus);
    let mut field = Field::new();
    let mut predictor = started(16, &field, &rules);

    let target = [4, 8, 6];
    send(&mut predictor, 1, S + 1, placing(target, [4, 7, 6]));
    predictor.extend(S + 1, &rules, &field);
    assert_eq!(judgement(&predictor, 1), Some(Judgement::Landed));
    assert!(writes(&predictor, 1));

    // A gap opens under the placed entry: collision must stay Unready (never masked by the placed block)
    // and walking into it stalls replay with Why::Missing.
    field.seam_z = Some(target[2]);
    let overlaid = Overlaid { terrain: &field, builds: &predictor.builds };
    assert_eq!(overlaid.collision(voxel(target)), Collision::Unready);
    assert!(overlaid.solid(target), "unready voxel stays solid even under a placed entry");

    let forward = MoveInput { forward: 127, ..MoveInput::default() };
    for step in 2..=15_u32 {
        predictor.record(Sent { seq: step, stamp: S + u64::from(step), input: forward, build: None });
    }
    let shown = predictor.rebase(&base(S, standing(), 0), S + 15, &rules, &field);
    assert_eq!(shown, Shown::Authority(Why::Missing), "a gap under a placed entry stalls replay with Missing");

    // When the chunk leaves the replica (Absent), its entries are dropped.
    field.gone.push(voxel(target).chunk());
    predictor.leave(|c| field.chunk_held(c));
    assert_eq!(predictor.pending_builds(), 0, "entries leave when their chunk becomes Absent");
}

#[test]
fn each_other_actor_is_as_uncertain_as_its_own_age_and_an_incomplete_told_set_is_not_guessed_at() {
    let player_h = habitus();
    let rules = rules(&player_h);
    let mut field = Field::new();
    // Told in the newest tick: past the reach of the 4 ticks the placing is after it, so the build is judged.
    let remote = actor_at(2.5 + player_h.radius + 0.50, 3.25);
    let place = placing([4, 8, 6], [4, 7, 6]);
    field.others.push((player_h, remote));
    let mut predictor = started(16, &field, &rules);
    send(&mut predictor, 1, S + 4, place);
    predictor.extend(S + 4, &rules, &field);
    assert_eq!(judgement(&predictor, 1), Some(Judgement::Unjudged(Cause::Crowded)), "within 4 ticks' reach");
    // The same actor, told no nearer than that, but a bystander the same distance told by a word long ago, and one
    // told now: only the old one's reach grows with its age.
    let mut far_off = Field::new();
    let distant = actor_at(2.5 + player_h.radius + 1.60, 3.25);
    far_off.others.push((player_h, distant));
    let mut predictor = started(16, &far_off, &rules);
    send(&mut predictor, 1, S + 4, place);
    predictor.extend(S + 4, &rules, &far_off);
    assert_eq!(judgement(&predictor, 1), Some(Judgement::Landed), "told now, it cannot reach the voxel by then");
    far_off.silent.push(60);
    let mut predictor = started(16, &far_off, &rules);
    send(&mut predictor, 1, S + 4, place);
    predictor.extend(S + 4, &rules, &far_off);
    assert_eq!(
        judgement(&predictor, 1),
        Some(Judgement::Unjudged(Cause::Crowded)),
        "unheard for 60 ticks, it may have come that far"
    );
    // An incomplete or overloaded told set may have left anyone out.
    far_off.silent.clear();
    far_off.incomplete = true;
    let mut predictor = started(16, &far_off, &rules);
    send(&mut predictor, 1, S + 4, place);
    predictor.extend(S + 4, &rules, &far_off);
    assert_eq!(judgement(&predictor, 1), Some(Judgement::Unjudged(Cause::FullFrame)));
}

#[test]
fn a_remote_and_a_mob_near_a_placed_voxel_make_place_crowded_while_break_still_judges() {
    let player_h = habitus();
    let mob_h = crawler();
    let rules = rules(&player_h);
    let mut field = Field::new();
    let mut predictor = started(16, &field, &rules);

    // 1. Remote player outside raw box of [4, 8, 6] (x in [2.0, 2.5]) but within highest_speed() * (4 * DT) ≈ 1.07 m.
    let remote = actor_at(2.5 + player_h.radius + 0.50, 3.25);
    assert!(!build::stands_within(&player_h, &remote.position, voxel([4, 8, 6]), 0.0));
    field.others.push((player_h, remote));
    send(&mut predictor, 1, S + 4, placing([4, 8, 6], [4, 7, 6]));
    predictor.extend(S + 4, &rules, &field);
    assert_eq!(judgement(&predictor, 1), Some(Judgement::Unjudged(Cause::Crowded)));

    // 2. Break at [4, 7, 6] with the remote player still nearby -> still judged Landed.
    send(&mut predictor, 2, S + 5, breaking([4, 7, 6]));
    predictor.extend(S + 5, &rules, &field);
    assert_eq!(judgement(&predictor, 2), Some(Judgement::Landed));

    // 3. Mob (crawler, highest_speed = 2 m/s) outside raw box of [5, 8, 6] (x in [2.5, 3.0])
    //    but within highest_speed() * (6 * DT) = 0.40 m -> Place is Crowded.
    field.others.clear();
    let mob = actor_at(3.0 + mob_h.radius + 0.20, 3.25);
    assert!(!build::stands_within(&mob_h, &mob.position, voxel([5, 8, 6]), 0.0));
    field.others.push((mob_h, mob));
    send(&mut predictor, 3, S + 6, placing([5, 8, 6], [5, 7, 6]));
    predictor.extend(S + 6, &rules, &field);
    assert_eq!(judgement(&predictor, 3), Some(Judgement::Unjudged(Cause::Crowded)));

    // 4. Break at [5, 7, 6] with the mob still nearby -> still judged Landed.
    send(&mut predictor, 4, S + 7, breaking([5, 7, 6]));
    predictor.extend(S + 7, &rules, &field);
    assert_eq!(judgement(&predictor, 4), Some(Judgement::Landed));

    assert_eq!(predictor.build_counts().unjudged_crowded, 2);
    assert_eq!(predictor.build_counts().judged_landed, 2);
}

#[test]
fn another_players_edit_into_a_predicted_chunk_rejudges_pending_and_keeps_unrelated_edit() {
    let habitus = habitus();
    let rules = rules(&habitus);
    let mut field = Field::new();
    let mut predictor = started(16, &field, &rules);
    let stone = field.stone;

    // Two pending predicted places in the same chunk: X = [4, 8, 6], Y = [5, 8, 6].
    send(&mut predictor, 1, S + 1, placing([4, 8, 6], [4, 7, 6]));
    send(&mut predictor, 2, S + 2, placing([5, 8, 6], [5, 7, 6]));
    predictor.extend(S + 2, &rules, &field);
    assert_eq!(judgement(&predictor, 1), Some(Judgement::Landed));
    assert_eq!(judgement(&predictor, 2), Some(Judgement::Landed));

    // Another player places at an unrelated voxel Z = [6, 8, 6] in the same chunk.
    field.edits.push(([6, 8, 6], stone));
    field.version = 2;
    predictor.rebase(&base(S, standing(), 0), S + 2, &rules, &field);
    assert_eq!(judgement(&predictor, 1), Some(Judgement::Landed));
    assert_eq!(judgement(&predictor, 2), Some(Judgement::Landed));
    let overlaid = Overlaid { terrain: &field, builds: &predictor.builds };
    let placed = Voxel::new(stone, RampMode::Off).expect("it fits");
    assert_eq!(overlaid.voxel(voxel([4, 8, 6])), Some(placed));
    assert_eq!(overlaid.voxel(voxel([5, 8, 6])), Some(placed));
    assert_eq!(overlaid.voxel(voxel([6, 8, 6])), Some(bare(stone)));

    // Another player now places at X = [4, 8, 6] before our seq 1 applies: on rebase,
    // seq 1 re-judges Denied(Taken) and stops writing, while seq 2 stays Landed.
    field.edits.push(([4, 8, 6], stone));
    field.version = 3;
    predictor.rebase(&base(S, standing(), 0), S + 2, &rules, &field);
    assert_eq!(judgement(&predictor, 1), Some(Judgement::Denied(Denied::Taken)));
    assert!(!writes(&predictor, 1));
    assert_eq!(judgement(&predictor, 2), Some(Judgement::Landed));
    assert!(writes(&predictor, 2));
}

/// A solid placed over the rung a climber stands at the top of removes the run from the world the replay reads, so
/// the climber's jump, replayed with that placement, is a plain let-go; without it, it is the ladder's jump.
#[test]
fn a_jump_replayed_after_a_predicted_placement_over_its_rung_is_a_plain_let_go() {
    let (habitus, mut field) = (habitus(), Field::new());
    field.edits.extend((8..10).map(|row| ([8, row, 8], test_ladder(0))));
    field.edits.extend((8..11).map(|row| ([8, row, 9], test_block("stone"))));
    let rules = rules(&habitus);
    let position = MorkPosition { chunk: [0, 0, 0], offset: [4.25, 5.0 + 0.001, 4.5 - habitus.radius] };
    let held =
        ActorState { position, mode: MorkMovementMode::Climb, ladder: Facing::of_shape(1), ..ActorState::default() };
    let jump = MoveInput { jump: true, ..NO_INPUT };
    let over_the_rung = Build::Place {
        at: voxel([8, 9, 8]),
        block: test_block("stone"),
        look: look_from(&held, [8, 9, 9], [8, 9, 8], 0.49),
    };
    let replay = |build: Option<Build>| {
        let mut predictor = Predictor::new();
        predictor.begin_world(8, &MorkBlockTable::default());
        predictor.rebase(&base(S, held, 0), S, &rules, &field);
        predictor.record(Sent { seq: 1, stamp: S + 1, input: jump, build });
        let shown = predictor.rebase(&base(S, held, 0), S + 1, &rules, &field);
        (predicted(shown), judgement(&predictor, 1))
    };
    let (kept, _) = replay(None);
    let (removed, judged) = replay(Some(over_the_rung));
    assert_eq!(judged, Some(Judgement::Landed), "the placement is a legal one");
    assert!(kept.velocity[1] > 0.0, "the ladder gives its jump");
    assert!(removed.mode == MorkMovementMode::Walk && removed.velocity[1] <= 0.0, "no run, no impulse: {removed:?}");
}
