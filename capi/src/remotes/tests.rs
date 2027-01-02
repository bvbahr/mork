//! Stateful replicas through the same receive/advance/table path the client uses: two replicas fed the same
//! snapshot stream derive the same doll state, input and palette every frame, the pitch's bend and the build's
//! strike among them, and each row says the item its actor wields as last told.

use super::*;
use crate::told::Told;
use mork_core::actors::arena::{Arena, OwnedBlock};
use mork_core::actors::compose::{Action, DollInput, FigureInput};
use mork_core::actors::manifest::Manifest;
use mork_core::actors::motion::Support;
use mork_core::actors::position::MorkPosition;
use mork_core::actors::rigs::Figure;
use mork_core::actors::stamp::STAMP_FILE;
use mork_core::actors::table::{FirstPerson, MorkFirstPersonEye};
use mork_core::build::BuildKind;
use mork_core::content::SharedContent;
use mork_core::movement::{Collider, MAX_PITCH, MorkMovementMode, SKIN, pitch_radians};
use mork_core::protocol::INCARNATIONS;
use mork_core::protocol::{ActorsHeader, Departure, Part, ToldFlags, actors_in, encode_actors};
use mork_core::world::coords::VOXEL_METRES;

mod carried;
mod cost;
mod falls;
mod feet;
mod roofs;
mod walk;

const OWN: u16 = 99;
const TICK_HZ: u32 = 20;
const CAMERA: MorkPosition = MorkPosition { chunk: [100_000, 0, -50_000], offset: [4.0, 0.0, 4.0] };
const EASING: MorkRemoteEasing = MorkRemoteEasing { blend_per_s: 8, turn_left_percent: 5, step_ms: 200, snap_m: 3 };

/// The slots of the server the tests hear: the own actor's, `OWN`, is the last.
const SLOTS: usize = OWN as usize + 1;

/// Entries for a server of `SLOTS` slots of the base content's kinds, eased as `EASING` says, from a server ticking at
/// `tick_hz`. Their block is left to the process: a test is short, and a block of a few kilobytes.
fn eased(tick_hz: u32) -> Remotes<'static> {
    eased_to(SLOTS, tick_hz)
}

/// As `eased`, with room for `allowance` of the server's actors at once.
fn eased_to(allowance: usize, tick_hz: u32) -> Remotes<'static> {
    made(allowance, EASING, tick_hz)
}

/// As `eased`, eased as `easing` says.
fn eased_with(easing: MorkRemoteEasing, tick_hz: u32) -> Remotes<'static> {
    made(SLOTS, easing, tick_hz)
}

fn made(allowance: usize, easing: MorkRemoteEasing, tick_hz: u32) -> Remotes<'static> {
    let shared = crate::tests_support::base_shared();
    let habitus = shared.actors().habitus_table();
    let hunt = shared.actors().hunt_table();
    let bytes = Arena::measure(|arena| {
        Remotes::new(arena, SLOTS, allowance, Easing::new(easing), &habitus, &hunt, tick_hz).map(drop)
    })
    .expect("the footprint measures");
    let block = Box::leak(Box::new(OwnedBlock::new(bytes)));
    Remotes::new(&block.arena(), SLOTS, allowance, Easing::new(easing), &habitus, &hunt, tick_hz)
        .expect("the block is the footprint")
}

fn with_tables(run: impl FnOnce(&Rigs<'_>, &mut Table<'_>, &mut Table<'_>, u8)) {
    with_tables_of(2, run);
}

/// Two tables of `rows` actors each.
fn with_tables_of(rows: u32, run: impl FnOnce(&Rigs<'_>, &mut Table<'_>, &mut Table<'_>, u8)) {
    let assets = mork_test_support::assets::unpacked(STAMP_FILE);
    let shared = crate::tests_support::base_shared();
    let files = Manifest::load(&assets).expect("manifest").kind_files(&assets, shared).expect("kind files");
    let mut rigs_block = OwnedBlock::new(Rigs::footprint(&files, &[]).expect("rig footprint"));
    let rigs = Rigs::load(&rigs_block.arena(), &files, &[]).expect("rigs");
    let kind = u8::try_from(rigs.kinds.iter().position(|kind| matches!(kind.figure, Figure::Doll(_))).expect("doll"))
        .expect("wire kind");
    let bytes = Table::footprint(rows, &rigs).expect("table footprint");
    let mut left = OwnedBlock::new(bytes);
    let mut right = OwnedBlock::new(bytes);
    let mut a = Table::new(&left.arena(), rows, &rigs, 1).expect("first table");
    // Deliberately different handle generations: compare replicated semantics, not local identity.
    let mut b = Table::new(&right.arena(), rows, &rigs, 100).expect("second table");
    run(&rigs, &mut a, &mut b, kind);
}

fn snapshot(tick: u64, actors: &[ActorWire]) -> Vec<u8> {
    told(ActorsHeader { tick, ..ActorsHeader::default() }, actors)
}

/// A snapshot that says `header` of the client's inputs.
fn told(header: ActorsHeader, actors: &[ActorWire]) -> Vec<u8> {
    let mut bytes = Vec::new();
    encode_actors(&mut bytes, &header, actors, &[]);
    bytes
}

/// The voxels about the actors told, as far as a climber's ladder is read from them: the ladders `ladders` places,
/// a floor under the height the actors stand at and air about them, or, while their chunks are not held, what the replica answers for a chunk it lacks: solid, and no
/// ladder.
struct Voxels {
    ladders: Vec<([i32; 3], Facing)>,
    held: bool,
}

impl Solids for Voxels {
    fn solid(&self, [_, y, _]: [i32; 3]) -> bool {
        !self.held || y < 0
    }
}

impl Ladders for Voxels {
    fn ladder(&self, voxel: [i32; 3]) -> Option<Facing> {
        let found = self.ladders.iter().find(|(at, _)| *at == voxel).map(|&(_, facing)| facing);
        found.filter(|_| self.held)
    }
}

impl facets::Ground for Voxels {
    fn chunk(&self, _: ChunkPos) -> Option<&facets::ChunkGround> {
        None
    }
}

impl RemoteTerrain for Voxels {}

/// A snapshot as the client takes it: the own actor of its frame, and the others as a told set of it alone, every one
/// told at its tick.
fn receive(remotes: &mut Remotes, rigs: &Rigs<'_>, table: &mut Table<'_>, bytes: &[u8]) -> Option<ActorState> {
    receive_in(remotes, rigs, table, bytes, None::<&Voxels>)
}

/// As `receive`, the world about the actors read from `voxels` where they are given.
fn receive_in<S: RemoteTerrain>(
    remotes: &mut Remotes,
    rigs: &Rigs<'_>,
    table: &mut Table<'_>,
    bytes: &[u8],
    voxels: Option<&S>,
) -> Option<ActorState> {
    let (header, records) = actors_in(bytes).expect("valid snapshot");
    let actors = records.actors();
    remotes.begin_frame(header, u8::try_from(actors.len()).expect("wire count"));
    let mut own = None;
    for actor in actors {
        if let Some(state) = remotes.on_actor(rigs, table, &actor, OWN) {
            own = Some(state);
        }
    }
    let told: Vec<_> = records.actors().map(|wire| ToldActor { wire, silent: 0 }).collect();
    remotes.follow(rigs, table, &told, header.tick, OWN, voxels);
    own
}

fn advance(remotes: &mut Remotes, rigs: &Rigs<'_>, table: &mut Table<'_>, dt: f32) {
    // Match Actors::pump with no first-person eye, including its order.
    remotes.advance(table, dt, false, None::<&Voxels>);
    table.pump(rigs, dt, CAMERA, None).expect("pump");
}

/// As `advance`, the world of `ground` held.
fn advance_over<S: RemoteTerrain>(remotes: &mut Remotes, rigs: &Rigs<'_>, table: &mut Table<'_>, dt: f32, ground: &S) {
    remotes.advance(table, dt, false, Some(ground));
    table.pump(rigs, dt, CAMERA, None).expect("pump");
}

/// The entry of the actor of `id`.
fn entry<'a>(remotes: &'a Remotes, id: u16) -> &'a Remote {
    remotes.entries[usize::from(id)].as_ref().expect("an entry")
}

/// The row the table drew `handle` in.
fn row_of(table: &Table<'_>, handle: MorkActorHandle) -> usize {
    table.row_handles().iter().position(|row| *row == handle).expect("drawn")
}

#[test]
fn separate_replicas_keep_the_same_presentation_through_a_snapshot_stream() {
    with_tables(|rigs, a, b, kind| {
        let mut left = eased(TICK_HZ);
        let mut right = eased(TICK_HZ);
        let own = ActorWire {
            id: OWN,
            incarnation: 0,
            kind,
            state: ActorState::default(),
            last_deed: None,
            chasing: false,
            wielded: 1,
        };
        let mut state = ActorState { position: CAMERA, ..ActorState::default() };
        let (breaking, placing) = (BuildKind::Break, BuildKind::Place);
        let built = |kind, age| Some(LastDeed { deed: Deed::Build(kind), age });
        // A build lands at tick 1, a snapshot is lost, and one at tick 6 is told after its clip is over; a placing
        // lands at tick 7 under a pitch, and its saturated age at the end says it is long past.
        let stream = [
            ([0.0, 0.0, 0.0], true, 0, 0, None),
            ([0.0, 0.0, 1.5], true, 0, 4000, built(breaking, 0)),
            ([0.0, 0.0, 5.0], true, 0, MAX_PITCH, built(breaking, 2)),
            ([3.0, 4.0, 0.0], false, 16384, 2000, built(breaking, 3)),
            ([3.0, 0.0, 0.0], false, 16384, -6000, built(breaking, 4)),
            ([3.0, -4.0, 0.0], false, 16384, -MAX_PITCH, built(breaking, 5)),
            ([0.0, 0.0, -2.0], true, 0, -1, built(breaking, 10)),
            ([2.0, 0.0, 0.5], true, 0, 9000, built(placing, 0)),
            ([2.0, 0.0, 0.5], true, 0, 9000, built(placing, 1)),
            ([0.0, 0.0, 0.0], true, 32768, 0, built(placing, u16::MAX)),
        ];
        let (mut airborne, mut turned, mut pitched) = (false, false, false);
        let mut struck = Vec::new();
        for (tick, (velocity, grounded, yaw, pitch, last_deed)) in (0u64..).zip(stream) {
            state = ActorState { velocity, grounded, yaw, pitch, ..state };
            // The hand changes now and then, an empty one among them.
            let wielded = u8::try_from(tick / 3).expect("a short stream");
            let remote = ActorWire { id: 1, incarnation: 0, kind, state, last_deed, chasing: false, wielded };
            let bytes = snapshot(tick, &[own, remote]);
            assert_eq!(receive(&mut left, rigs, a, &bytes), Some(own.state));
            assert_eq!(receive(&mut right, rigs, b, &bytes), Some(own.state));
            let ah = entry(&left, 1).handle;
            let bh = entry(&right, 1).handle;
            assert_ne!(ah, bh);
            for frame in 1..=3u8 {
                advance(&mut left, rigs, a, 1.0 / 60.0);
                advance(&mut right, rigs, b, 1.0 / 60.0);
                assert_eq!(a.rows(), 2, "the own actor is drawn beside the other");
                assert_eq!(b.rows(), 2);
                assert_eq!(a.position_of(ah), b.position_of(bh), "position at tick {tick}");
                let (ar, br) = (row_of(a, ah), row_of(b, bh));
                assert_eq!(a.placements()[ar].yaw, heading_radians(yaw));
                assert_eq!(a.placements()[ar], b.placements()[br], "placements at tick {tick}");
                assert_eq!((a.row_wielded()[ar], b.row_wielded()[br]), (wielded, wielded), "at tick {tick}");
                assert_eq!(a.palette_row(ar), b.palette_row(br), "palettes at tick {tick}");
                let ai = a.input_of(rigs, ah).expect("left input");
                let bi = b.input_of(rigs, bh).expect("right input");
                let speed = f64::from(velocity[0]).hypot(f64::from(velocity[2]));
                assert_eq!(ai.common.speed, speed);
                assert_eq!(ai, bi, "the derived doll state at tick {tick}");
                let FigureInput::Doll(doll) = &ai.figure else { panic!("a doll's input") };
                airborne |= doll.airborne > 0.0;
                turned |= doll.lower_body_turn != 0.0;
                assert_eq!(doll.pitch, f64::from(pitch_radians(pitch)), "the pitch heard at tick {tick}");
                pitched |= doll.pitch != 0.0;
                // Anchored to the age told, and played on by frame time.
                let expected = last_deed.and_then(|last| {
                    let Deed::Build(built) = last.deed else { unreachable!("the stream builds only") };
                    let seconds = f64::from(last.ticks()?) / f64::from(TICK_HZ) + f64::from(frame) / 60.0;
                    let span = match &rigs.kinds[usize::from(kind)].figure {
                        Figure::Doll(doll) => doll.clips.action(built).span,
                        Figure::Mob { .. } => unreachable!("a doll"),
                    };
                    (seconds < span).then_some(built)
                });
                assert_eq!(doll.action.map(|action| action.kind), expected, "the build played at tick {tick}");
                if let Some(Action { kind, seconds, cut: None }) = doll.action {
                    struck.push((kind, (seconds * 60.0).round()));
                }
                assert_eq!(entry(&left, 1).told, entry(&right, 1).told);
            }
            state.position = state.position.moved(velocity.map(|v| v * 0.05)).expect("short step");
        }
        assert!(
            airborne && turned && pitched,
            "the stream reaches the airborne fade, the lower-body turn and the pitch"
        );
        assert!(struck.iter().any(|(kind, _)| *kind == breaking), "a break plays: {struck:?}");
        assert!(struck.iter().any(|(kind, _)| *kind == placing), "a placing plays: {struck:?}");
    });
}

/// A strike told as its age nears where it saturates plays on, through snapshots lost after it, to its clip's end and
/// no further; the saturated age, told next, plays nothing. Time scales with the tick rate, so the rate here, at which
/// the last age told lands inside the jab, stands for a clip as long as `LONGEST_BUILD_CLIP_SECONDS` at
/// `MAX_TICK_HZ`, which content may not exceed (`actors::doll`).
#[test]
#[allow(clippy::float_cmp)] // a time told exactly, and one played on by exact steps
fn a_strike_told_as_its_age_nears_its_limit_plays_on_through_lost_snapshots_to_its_clip_s_end() {
    with_tables(|rigs, table, _, kind| {
        let Figure::Doll(doll) = &rigs.kinds[usize::from(kind)].figure else { panic!("a doll") };
        let span = doll.clips.breaking.span;
        let last_told = u16::MAX - 1;
        // A rate at which the last age told is 8 ms short of the clip's end.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let tick_hz = (f64::from(last_told) / (span - 0.008)).round() as u32;
        let mut remotes = eased(tick_hz);
        let state = ActorState { position: CAMERA, grounded: true, ..ActorState::default() };
        let mut actor = ActorWire {
            id: 1,
            incarnation: 0,
            kind,
            state,
            last_deed: Some(LastDeed { deed: Deed::Build(BuildKind::Break), age: last_told }),
            chasing: false,
            wielded: 0,
        };
        receive(&mut remotes, rigs, table, &snapshot(1, &[actor]));
        let handle = entry(&remotes, 1).handle;
        let playing = |table: &Table<'_>| match table.input_of(rigs, handle).expect("a live doll").figure {
            FigureInput::Doll(doll) => doll.action,
            FigureInput::Mob(_) => unreachable!("a doll"),
        };
        let told = f64::from(last_told) / f64::from(tick_hz);
        assert!(span - told > 0.007, "told inside the clip: {told} s of {span} s");
        assert_eq!(playing(table), Some(Action::playing(BuildKind::Break, told)));
        // The snapshots after it are lost: it plays on by frame time.
        let dt = 1.0 / 512.0;
        let mut seconds = told;
        while seconds + f64::from(dt) < span {
            advance(&mut remotes, rigs, table, dt);
            seconds += f64::from(dt);
            assert_eq!(playing(table), Some(Action::playing(BuildKind::Break, seconds)), "on to its end");
        }
        advance(&mut remotes, rigs, table, dt);
        assert_eq!(playing(table), None, "and over with its clip");
        // Told again, with the age it saturated at: long past, nothing plays.
        actor.last_deed = Some(LastDeed { deed: Deed::Build(BuildKind::Break), age: u16::MAX });
        receive(&mut remotes, rigs, table, &snapshot(2, &[actor]));
        advance(&mut remotes, rigs, table, 0.0);
        assert_eq!(playing(table), None);
    });
}

#[test]
fn a_reused_actor_id_resets_motion_and_an_empty_snapshot_removes_it() {
    with_tables(|rigs, table, _, kind| {
        let mut remotes = eased(TICK_HZ);
        let mut actor = ActorWire {
            id: 1,
            incarnation: 0,
            kind,
            state: ActorState { position: CAMERA, velocity: [2.0, 3.0, -4.0], ..ActorState::default() },
            last_deed: None,
            chasing: false,
            wielded: 2,
        };
        receive(&mut remotes, rigs, table, &snapshot(0, &[actor]));
        advance(&mut remotes, rigs, table, 0.05);
        assert_eq!(table.row_wielded(), [2]);
        let old = entry(&remotes, 1).handle;
        actor.incarnation = 1;
        actor.state.velocity = [0.0; 3];
        actor.state.grounded = true;
        actor.state.yaw = 32768;
        actor.wielded = 0;
        receive(&mut remotes, rigs, table, &snapshot(1, &[actor]));
        let new = entry(&remotes, 1).handle;
        assert_ne!(old, new);
        assert!(table.position_of(old).is_err());
        advance(&mut remotes, rigs, table, 0.05);
        assert_eq!(table.position_of(new), Ok(CAMERA));
        assert_eq!(table.input_of(rigs, new).expect("new input").common.speed, 0.0);
        assert_eq!(table.placements()[0].yaw, heading_radians(actor.state.yaw));
        assert_eq!(table.row_wielded(), [0], "the actor given the id wields what it is told, not the one before");
        receive(&mut remotes, rigs, table, &snapshot(2, &[]));
        advance(&mut remotes, rigs, table, 0.05);
        assert_eq!(remotes.made().count(), 0);
        assert_eq!(table.rows(), 0);
        assert!(table.position_of(new).is_err());
    });
}

#[test]
fn the_server_s_actors_take_no_more_rows_than_the_allowance_and_a_freed_one_is_taken_again() {
    with_tables_of(3, |rigs, table, _, kind| {
        let mut remotes = eased_to(2, TICK_HZ);
        let actor = |id| ActorWire {
            id,
            incarnation: 0,
            kind,
            state: ActorState { position: CAMERA, ..ActorState::default() },
            last_deed: None,
            chasing: false,
            wielded: 0,
        };
        receive(&mut remotes, rigs, table, &snapshot(0, &[actor(1), actor(2), actor(3)]));
        advance(&mut remotes, rigs, table, 0.05);
        assert_eq!(remotes.made().count(), 2, "the third has no row");
        assert_eq!(table.rows(), 2);
        receive(&mut remotes, rigs, table, &snapshot(1, &[actor(1), actor(3)]));
        advance(&mut remotes, rigs, table, 0.05);
        receive(&mut remotes, rigs, table, &snapshot(2, &[actor(1), actor(3)]));
        advance(&mut remotes, rigs, table, 0.05);
        assert_eq!(remotes.made().count(), 2, "the one left makes room for the next");
        assert_eq!(table.rows(), 2);
    });
}

/// The player's own actor is a row like any other's; seen from its eyes it stands where the server last said, its
/// strike starts at the click and the server's echo of it does not start it again, a strike whose build did not take
/// effect is cut short once the server says so, and its head is not drawn. Up a step it walked, which the server lifts
/// it at once, it rises from where it stood to the step, steadily, within the content's time counted in frames, the
/// eye lowered by as much; a teleport, a rise past its step and a fall are not eased. Of a mob's kind, which hides
/// nothing from its eyes, none of it is drawn.
#[test]
#[allow(clippy::float_cmp)] // times stepped exactly, and a position placed as told
fn the_own_actor_is_drawn_stands_where_told_from_its_eyes_and_strikes_at_the_click() {
    with_tables(|rigs, table, other, kind| {
        let mut remotes = eased(TICK_HZ);
        let state = ActorState { position: CAMERA, velocity: [0.0, 0.0, 3.0], grounded: true, ..ActorState::default() };
        let mut own = ActorWire { id: OWN, incarnation: 0, kind, state, last_deed: None, chasing: false, wielded: 0 };
        assert_eq!(receive(&mut remotes, rigs, table, &snapshot(1, &[own])), Some(own.state));
        let handle = remotes.own().expect("the own actor has an entry");
        advance(&mut remotes, rigs, table, 0.05);
        assert_eq!(table.rows(), 1, "the own actor is drawn");
        assert_ne!(table.position_of(handle), Ok(CAMERA), "seen from outside, it is carried as any player");

        let Figure::Doll(doll) = &rigs.kinds[usize::from(kind)].figure else { panic!("a doll") };
        let eye =
            MorkFirstPersonEye { position: CAMERA.moved([0.0, 1.708, 0.0]).expect("a step"), yaw: 0.3, pitch: -0.4 };
        let from_its_eyes = |remotes: &mut Remotes, table: &mut Table<'_>, dt: f32| {
            remotes.advance(table, dt, true, None::<&Voxels>);
            let first_person = remotes.own().map(|actor| FirstPerson { actor, eye });
            table.pump(rigs, dt, CAMERA, first_person).expect("pump");
        };
        let playing = |table: &Table<'_>| match table.input_of(rigs, handle).expect("a live doll").figure {
            FigureInput::Doll(doll) => doll.action,
            FigureInput::Mob(_) => unreachable!("a doll"),
        };
        for _ in 0..3 {
            from_its_eyes(&mut remotes, table, 0.05);
            assert_eq!(table.position_of(handle), Ok(CAMERA), "where the server said, neither eased nor carried");
        }
        let row = table.palette_row(0);
        let head = doll.eye.bone;
        assert!(row[head * 12..][..12].iter().enumerate().all(|(at, value)| at % 4 == 3 || *value == 0.0));
        assert_eq!(table.placements()[0].yaw, eye.yaw, "it faces the eye's way");

        // The first judgement plays input 1's strike.
        remotes.start_own_action(table, BuildKind::Break, 1);
        assert_eq!(playing(table), Some(Action::playing(BuildKind::Break, 0.0)), "at the first judgement");
        from_its_eyes(&mut remotes, table, 0.0625);
        // The server's echo on the own actor is never played, and a Landed outcome lets the strike play on.
        own.last_deed = Some(LastDeed { deed: Deed::Build(BuildKind::Break), age: 2 });
        let applied =
            |tick, seq| ActorsHeader { tick, applied_seq: seq, applied_tick: tick, ..ActorsHeader::default() };
        receive(&mut remotes, rigs, table, &told(applied(4, 1), &[own]));
        remotes.keep_own_action(1);
        from_its_eyes(&mut remotes, table, 0.0625);
        assert_eq!(playing(table), Some(Action::playing(BuildKind::Break, 0.125)), "not started again");
        // Nor does a strike told of the own actor that this client did not start, say on rejoining.
        own.last_deed = Some(LastDeed { deed: Deed::Build(BuildKind::Place), age: 0 });
        receive(&mut remotes, rigs, table, &snapshot(5, &[own]));
        from_its_eyes(&mut remotes, table, 0.05);
        assert_eq!(playing(table).map(|action| action.kind), Some(BuildKind::Break));

        // A build the server denies (input 2) swings until the outcome cuts it, then fades out over the
        // layer's fade, and ends; an unrelated cut (seq 1) leaves it swinging.
        remotes.start_own_action(table, BuildKind::Place, 2);
        from_its_eyes(&mut remotes, table, 0.0625);
        remotes.cut_own_action(table, 1, 1);
        from_its_eyes(&mut remotes, table, 0.0);
        assert_eq!(playing(table), Some(Action::playing(BuildKind::Place, 0.0625)), "unrelated seq does not cut");
        remotes.cut_own_action(table, 2, 2);
        let cut = Action { cut: Some(0.0625), ..Action::playing(BuildKind::Place, 0.0625) };
        assert_eq!(playing(table), Some(cut), "cut where it was when the outcome came");
        let fade = doll.action.fade_seconds;
        #[allow(clippy::cast_possible_truncation)] // a fade's seconds
        let half_fade = (fade / 2.0) as f32;
        from_its_eyes(&mut remotes, table, half_fade);
        let span = doll.clips.action(BuildKind::Place).span;
        let (at_cut, fading) = (doll.action.weight(cut, span), playing(table).expect("fading out"));
        let weight = doll.action.weight(fading, span);
        assert!(at_cut > 0.0 && (weight - at_cut / 2.0).abs() < 1e-6, "half of {at_cut} half way through the fade");
        from_its_eyes(&mut remotes, table, half_fade);
        assert_eq!(playing(table), None, "over a fade from the cut, well before its clip of {span} s ends");
        // A span covering the active strike (dropped or refused) cuts it alike.
        remotes.start_own_action(table, BuildKind::Break, 3);
        from_its_eyes(&mut remotes, table, 0.0625);
        remotes.cut_own_action(table, 2, 4);
        assert_eq!(playing(table).and_then(|action| action.cut), Some(0.0625), "cut as its span comes");

        // A build that waits for the server's word when the server puts the player somewhere else is cut where it was,
        // and nothing the new placement says of inputs is read as that build's word.
        remotes.start_own_action(table, BuildKind::Break, 4);
        from_its_eyes(&mut remotes, table, 0.0625);
        assert_eq!(playing(table).and_then(|action| action.cut), None, "swinging");
        remotes.reset_own(table);
        assert_eq!(playing(table).and_then(|action| action.cut), Some(0.0625), "cut at the placement");
        assert!(remotes.own_build.is_none(), "nothing left to hear of it");

        rises_up_a_step_from_its_eyes(rigs, &mut remotes, table, own, &from_its_eyes);
        a_climb_shown_ahead_of_the_word_lags_the_eye_once(rigs, other, own);

        // An own actor of a mob's kind, whose content names nothing to hide from its eyes, is drawn from outside and
        // not at all from its eyes, inside which the camera stands.
        let mob = rigs.kinds.iter().position(|kind| matches!(kind.figure, Figure::Mob { .. })).expect("a mob kind");
        let mob = ActorWire { kind: u8::try_from(mob).expect("a wire kind"), ..own };
        let mut remotes = eased(TICK_HZ);
        receive(&mut remotes, rigs, other, &snapshot(1, &[mob]));
        advance(&mut remotes, rigs, other, 0.05);
        assert_eq!(other.rows(), 1, "seen from outside, the own mob is drawn");
        from_its_eyes(&mut remotes, other, 0.05);
        assert_eq!(other.rows(), 0, "seen from its eyes, none of it is");
        assert_eq!(other.position_of(remotes.own().expect("an entry")), Ok(CAMERA), "it stands where told");
    });
}

/// A climb the core shows ahead of the server's word lags the eye by its rise, and the word that tells of the same climb
/// later adds none: the lag follows the pose shown, once for each rise. A pose shown that the player could not have
/// walked to, a teleport, ends the lag; and a reset forgets what was shown, so that the word is heard as it was.
#[allow(clippy::float_cmp)] // lags set exactly
fn a_climb_shown_ahead_of_the_word_lags_the_eye_once(rigs: &Rigs<'_>, table: &mut Table<'_>, own: ActorWire) {
    let mut remotes = eased(TICK_HZ);
    let at =
        |metres: [f32; 3]| ActorState { position: CAMERA.moved(metres).expect("near"), grounded: true, ..own.state };
    let word = |tick, metres| snapshot(tick, &[ActorWire { state: at(metres), ..own }]);
    let up = [0.0, VOXEL_METRES, 0.2];
    receive(&mut remotes, rigs, table, &word(8, [0.0; 3]));
    assert_eq!(remotes.own_step_lag(), 0.0);
    remotes.show_own(table, &at(up), 0.1);
    assert_eq!(remotes.own_step_lag(), VOXEL_METRES, "the climb shown is lagged");
    receive(&mut remotes, rigs, table, &word(9, up));
    remotes.show_own(table, &at(up), 0.05);
    assert_eq!(remotes.own_step_lag(), VOXEL_METRES, "its echo adds none");
    // A second climb before the first is risen adds its own lag, once, and so does the word that tells of it.
    let up_again = [0.0, 2.0 * VOXEL_METRES, 0.4];
    remotes.show_own(table, &at(up_again), 0.05);
    assert_eq!(remotes.own_step_lag(), 2.0 * VOXEL_METRES, "the second climb is lagged by its own rise");
    receive(&mut remotes, rigs, table, &word(10, up_again));
    remotes.show_own(table, &at(up_again), 0.05);
    assert_eq!(remotes.own_step_lag(), 2.0 * VOXEL_METRES, "neither word adds more");
    remotes.show_own(table, &at([0.0, 3.0 * VOXEL_METRES, 20.0]), 0.05);
    assert_eq!(remotes.own_step_lag(), 0.0, "a teleport is not a climb");

    remotes.reset_own(table);
    receive(&mut remotes, rigs, table, &word(10, [0.0; 3]));
    receive(&mut remotes, rigs, table, &word(11, up));
    assert_eq!(remotes.own_step_lag(), VOXEL_METRES, "a word with nothing shown before it is heard as told");
    // The frame holds the own actor till the session ends: the table is left to the next test.
    table.despawn(entry(&remotes, OWN).handle).expect("the own actor's body is the table's");
}

/// The own actor `own`, standing at `CAMERA` as last told at tick 8 and seen `from_its_eyes`, up a step it walked a
/// tick on, which the server lifts it a voxel at once: drawn where it stood, it rises to the step steadily, each frame's
/// height the step less the lag the eye is lowered by, and stands on it within the content's time, counted in frames.
/// A flight and the coast of its landing, faster than a walk, leave the lag. A teleport is not eased, though it lands a
/// step up, nor midway up a step; a rise past the step from the ground is one too, and a fall is not eased either:
/// each is drawn where told at once.
#[allow(clippy::float_cmp)] // heights placed exactly
fn rises_up_a_step_from_its_eyes<'a>(
    rigs: &Rigs<'_>,
    remotes: &mut Remotes,
    table: &mut Table<'a>,
    own: ActorWire,
    from_its_eyes: &impl Fn(&mut Remotes, &mut Table<'a>, f32),
) {
    let handle = remotes.own().expect("the own actor has an entry");
    let frame = 1.0 / 64.0;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss)]
    let frames = (EASING.step_ms as f32 / 1000.0 / frame).ceil() as usize;
    let height = |table: &Table<'_>| CAMERA.to(&table.position_of(handle).expect("drawn"))[1];
    let at = |metres: [f32; 3]| ActorState { position: CAMERA.moved(metres).expect("near"), ..own.state };
    let mut walker = ActorWire { state: at([0.0, VOXEL_METRES, 0.2]), ..own };
    receive(remotes, rigs, table, &snapshot(9, &[walker]));
    assert_eq!(remotes.own_step_lag(), VOXEL_METRES, "the eye lags by the step");
    let mut risen = Vec::new();
    for _ in 0..frames {
        let lag = remotes.own_step_lag();
        from_its_eyes(remotes, table, frame);
        assert_eq!(height(table), VOXEL_METRES - lag, "the body lags as the eye over it does");
        risen.push(height(table));
    }
    assert_eq!(risen[0], 0.0, "drawn where it stood as the word comes");
    assert!(risen.windows(2).all(|pair| pair[0] < pair[1]), "rising steadily: {risen:?}");
    assert_eq!(remotes.own_step_lag(), 0.0, "risen within {frames} frames");
    from_its_eyes(remotes, table, frame);
    assert_eq!(height(table), VOXEL_METRES, "and standing on the step");

    walker.state = at([0.0, 2.0 * VOXEL_METRES, 0.4]);
    receive(remotes, rigs, table, &snapshot(10, &[walker]));
    from_its_eyes(remotes, table, frame);
    let midway = remotes.own_step_lag();
    assert!(midway > 0.0, "midway up a second step");
    // Farther across in a tick than the kind walks, and no farther than it flies: flying, flying through
    // blocks at its own, higher speed, and then coasting as it lands, none is a teleport.
    let habitus = *remotes.habitus.of(own.kind).expect("the own kind's habitus");
    let flight = habitus.flight().expect("the base's player flies");
    let through = habitus.fly_through().expect("the base's player flies through blocks");
    assert!(through.speed > flight.speed, "a speed a teleport test that reads the flight alone would refuse");
    #[allow(clippy::cast_precision_loss)] // a tick rate
    let tick_seconds = 1.0 / TICK_HZ as f32;
    let mut z = 0.4;
    for (tick, mode, speed, what) in [
        (11, MorkMovementMode::Fly, f32::midpoint(habitus.walk_speed, flight.speed), "a flight"),
        (12, MorkMovementMode::FlyThrough, through.speed, "a flight through blocks"),
        (13, MorkMovementMode::Walk, f32::midpoint(habitus.walk_speed, flight.speed), "a landing's coast"),
    ] {
        z += speed * tick_seconds;
        walker.state = ActorState { grounded: false, mode, ..at([0.0, 2.0 * VOXEL_METRES, z]) };
        receive(remotes, rigs, table, &snapshot(tick, &[walker]));
        assert_eq!(remotes.own_step_lag(), midway, "{what} is no teleport");
    }
    for (tick, metres, grounded, what) in [
        (14, [0.0, 3.0 * VOXEL_METRES, 20.0], true, "a teleport a step up"),
        (15, [0.0, 5.0 * VOXEL_METRES, 20.2], true, "a rise past the step"),
        (16, [0.0, 0.0, 20.2], false, "a fall"),
    ] {
        walker.state = ActorState { grounded, ..at(metres) };
        receive(remotes, rigs, table, &snapshot(tick, &[walker]));
        assert_eq!(remotes.own_step_lag(), 0.0, "{what} is not eased");
        from_its_eyes(remotes, table, frame);
        let told = entry(remotes, OWN).told.position;
        assert_eq!(table.position_of(handle), Ok(told), "{what} is drawn where told");
    }
}

/// Another actor put somewhere it could not have moved to in the ticks between two words, by the rule that ends the own
/// actor's step lag, is drawn there at once, in the pump the word is heard; one that moved there is eased toward it.
#[test]
fn a_remote_that_teleports_is_drawn_where_told_at_once_and_one_that_walks_is_eased() {
    with_tables(|rigs, table, _, kind| {
        let mut remotes = eased(TICK_HZ);
        let at = |metres: [f32; 3]| ActorState {
            position: CAMERA.moved(metres).expect("near"),
            grounded: true,
            ..ActorState::default()
        };
        let word = |tick, metres| {
            let other = ActorWire {
                id: 7,
                incarnation: 1,
                kind,
                state: at(metres),
                last_deed: None,
                chasing: false,
                wielded: 0,
            };
            snapshot(tick, &[other])
        };
        let handle = |remotes: &Remotes| entry(remotes, 7).handle;
        receive(&mut remotes, rigs, table, &word(1, [0.0; 3]));
        let walked = at([0.0, 0.0, 0.1]).position;
        receive(&mut remotes, rigs, table, &word(2, [0.0, 0.0, 0.1]));
        assert_eq!(table.position_of(handle(&remotes)), Ok(at([0.0; 3]).position), "a walk is not placed when heard");
        advance(&mut remotes, rigs, table, 1.0 / 60.0);
        let eased_to = table.position_of(handle(&remotes)).expect("drawn");
        let [_, _, behind] = eased_to.to(&walked);
        assert!(behind > 0.0 && behind < 0.1, "a walk is eased toward where told: {behind}");

        let teleported = at([0.0, 0.0, 20.0]).position;
        receive(&mut remotes, rigs, table, &word(3, [0.0, 0.0, 20.0]));
        assert_eq!(table.position_of(handle(&remotes)), Ok(teleported), "a teleport is drawn where told when heard");

        // A climb of more than a step, over ticks enough to climb it in, is a walk; one over fewer is not.
        let step = remotes.habitus.of(kind).expect("the kind's habitus").step_height;
        let (base, rise) = (20.0, 1.5 * step);
        receive(&mut remotes, rigs, table, &word(5, [0.0, rise, base + 0.1]));
        assert_eq!(table.position_of(handle(&remotes)), Ok(teleported), "a climb over two ticks is eased, not placed");
        receive(&mut remotes, rigs, table, &word(6, [0.0, 4.0 * step, base + 0.2]));
        let told = entry(&remotes, 7).told.position;
        assert_eq!(table.position_of(handle(&remotes)), Ok(told), "a rise past the ticks' steps is placed");
    });
}

#[test]
fn a_told_mob_kind_is_spawned_as_a_mob_figure_and_walks_while_moving() {
    with_tables(|rigs, table, _, _| {
        let mob_kind = rigs
            .kinds
            .iter()
            .position(|kind| matches!(kind.figure, Figure::Mob { .. }))
            .expect("base content has a mob kind");
        let Figure::Mob { humanoid, stride_metres, gait_period, .. } = &rigs.kinds[mob_kind].figure else {
            unreachable!();
        };
        let blend_speed = humanoid.walk.idle_blend_speed.expect("idleBlendSpeed");
        let kind = u8::try_from(mob_kind).expect("wire kind");
        let mut remotes = eased_with(SHIPPED_EASING, SHIPPED_TICK_HZ);
        let standing = ActorState { position: CAMERA, grounded: true, ..ActorState::default() };
        let moving = ActorState {
            position: CAMERA.moved([0.0, 0.0, 0.15]).expect("near"),
            velocity: [0.0, 0.0, 3.0],
            grounded: true,
            ..ActorState::default()
        };
        let idle =
            ActorWire { id: 7, incarnation: 1, kind, state: standing, last_deed: None, chasing: false, wielded: 0 };
        receive(&mut remotes, rigs, table, &snapshot(1, &[idle]));
        advance(&mut remotes, rigs, table, 1.0 / 60.0);
        let handle = entry(&remotes, 7).handle;
        assert!(matches!(rigs.kinds[mob_kind].figure, Figure::Mob { .. }));
        let idle_input = table.input_of(rigs, handle).expect("mob input");
        assert!(
            matches!(idle_input.figure, FigureInput::Mob(ref mob) if mob.gait_phase == 0.0 && !mob.chasing),
            "idle mob starts at rest: {idle_input:?}"
        );

        let walking = ActorWire { state: moving, ..idle };
        receive(&mut remotes, rigs, table, &snapshot(2, &[walking]));
        advance(&mut remotes, rigs, table, 1.0 / 30.0);
        let walk_input = table.input_of(rigs, handle).expect("mob input");
        assert!(
            matches!(walk_input.figure, FigureInput::Mob(ref mob) if mob.gait_phase > 0.0 && !mob.chasing),
            "moving mob advances its walk gait: {walk_input:?}"
        );

        // Along-travel teleport snap (+20 m along +Z while facing +Z) uses `place_at_once`: zero extra gait advance.
        let FigureInput::Mob(before_snap) = table.input_of(rigs, handle).expect("before snap").figure else {
            unreachable!();
        };
        let snapped_pos = table.position_of(handle).expect("pos").moved([0.0, 0.0, 20.0]).expect("snap");
        let snapped = ActorWire {
            state: ActorState {
                position: snapped_pos,
                velocity: [0.0, 0.0, 0.0],
                grounded: true,
                ..ActorState::default()
            },
            ..idle
        };
        receive(&mut remotes, rigs, table, &snapshot(3, &[snapped]));
        advance(&mut remotes, rigs, table, 1.0 / 60.0);
        let FigureInput::Mob(after_snap) = table.input_of(rigs, handle).expect("after snap").figure else {
            unreachable!();
        };
        assert!(
            (after_snap.gait_phase - before_snap.gait_phase).abs() < 1e-9,
            "along-travel teleport must not jump gait: before={} after={}",
            before_snap.gait_phase,
            after_snap.gait_phase
        );

        // A 35 ms late floor word past the 0.5 s carry limit stalls drawn position: intermediate stalled frames
        // advance gait by 0 while holding full walk weight (w = 1), and catch-up matches drawn distance.
        check_mob_carry_stall_and_catchup(
            &mut remotes,
            rigs,
            table,
            handle,
            idle,
            snapped_pos,
            (blend_speed, *stride_metres, *gait_period),
        );
    });
}

fn check_mob_carry_stall_and_catchup(
    remotes: &mut Remotes<'_>,
    rigs: &Rigs<'_>,
    table: &mut Table<'_>,
    handle: MorkActorHandle,
    idle: ActorWire,
    from: MorkPosition,
    walk: (f64, f64, f64),
) {
    let (blend_speed, stride_metres, gait_period) = walk;
    let dt = 1.0 / 60.0_f32;
    let speed = remotes.habitus.of(idle.kind).expect("mob habitus").walk_speed;
    let start_pos = from.moved([0.0, 0.0, 10.0]).expect("fresh start");
    let word_at = |tick: u64, dz: f32| {
        let state = ActorState {
            position: start_pos.moved([0.0, 0.0, dz]).expect("walk"),
            velocity: [0.0, 0.0, speed],
            grounded: true,
            ..ActorState::default()
        };
        snapshot(tick, &[ActorWire { state, ..idle }])
    };
    receive(remotes, rigs, table, &word_at(20, 0.0));
    // Walk steadily through 0.5 s carry (30 frames at 60 fps = 0.50 s), then 2 more stalled frames (~33.3 ms).
    let base_pos = table.position_of(handle).expect("base pos");
    let FigureInput::Mob(start_mob) = table.input_of(rigs, handle).expect("start").figure else {
        unreachable!();
    };
    let mut prev_pos = base_pos;
    let mut prev_phase = start_mob.gait_phase;
    let mut total_drawn_z = 0.0_f64;
    let mut stalled_frames = 0_u32;
    for frame in 0..32_u32 {
        advance(remotes, rigs, table, dt);
        let pos = table.position_of(handle).expect("pos");
        let dz = f64::from(prev_pos.to(&pos)[2]);
        total_drawn_z += dz.max(0.0);
        let input = table.input_of(rigs, handle).expect("input");
        let FigureInput::Mob(mob) = &input.figure else { unreachable!() };
        let dphase = (mob.gait_phase - prev_phase).rem_euclid(gait_period);
        if frame >= 30 && dz.abs() < 1e-6 {
            stalled_frames += 1;
            assert!(dphase < 1e-12, "stalled frame {frame} advanced gait by {dphase} rad");
            assert!(
                input.common.speed >= blend_speed,
                "stalled frame {frame} dipped walk weight below 1: speed {} < {blend_speed}",
                input.common.speed
            );
        }
        prev_pos = pos;
        prev_phase = mob.gait_phase;
    }
    assert!(stalled_frames >= 2, "expected >= 2 stalled frames past 0.5 s carry, saw {stalled_frames}");
    // Late word arrives 16 ticks on (~33.3 ms past the 0.5 s carry horizon); ease forward across the gap to catch up.
    receive(remotes, rigs, table, &word_at(36, speed * (16.0 / 30.0)));
    for _ in 0..30 {
        advance(remotes, rigs, table, dt);
        let pos = table.position_of(handle).expect("pos");
        total_drawn_z += f64::from(prev_pos.to(&pos)[2]).max(0.0);
        prev_pos = pos;
    }
    let FigureInput::Mob(end_mob) = table.input_of(rigs, handle).expect("end").figure else {
        unreachable!();
    };
    let expected_phase =
        (start_mob.gait_phase + total_drawn_z / stride_metres * std::f64::consts::TAU).rem_euclid(gait_period);
    let diff = (end_mob.gait_phase - expected_phase).rem_euclid(gait_period);
    let wrap_err = diff.min(gait_period - diff);
    assert!(
        wrap_err < 1e-4,
        "catch-up gait phase drifted from drawn distance: err={wrap_err:.6} rad (got {}, want {expected_phase})",
        end_mob.gait_phase
    );
}

/// The number of the base content's zombie, which bashes, and the wind-up it states.
fn zombie() -> (u8, f32) {
    let shared = crate::tests_support::base_shared();
    let kind = shared.actors().kind_number("mork.bestiary:zombie_1").expect("the base zombie");
    (kind, shared.actors().hunt_table().bash(kind).expect("it bashes").windup_s)
}

/// A word of the actor `id` of `kind`, standing at the camera, its last deed `deed` `age` ticks old.
fn doing(id: u16, kind: u8, deed: Deed, age: u16) -> ActorWire {
    let state = ActorState { position: CAMERA, grounded: true, ..ActorState::default() };
    let last_deed = Some(LastDeed { deed, age });
    ActorWire { id, incarnation: 1, kind, state, last_deed, chasing: false, wielded: 0 }
}

/// How long the attack the mob of `id` plays has run, and its wind-up; `None` where it plays none.
fn attack(remotes: &Remotes, rigs: &Rigs<'_>, table: &Table<'_>, id: u16) -> Option<(f64, f64)> {
    let input = table.input_of(rigs, entry(remotes, id).handle).expect("drawn");
    let FigureInput::Mob(mob) = input.figure else { panic!("a mob: {input:?}") };
    mob.attack_cooldown.zip(mob.attack_wait).map(|(cooldown, wait)| (cooldown - wait, mob.attack_windup_seconds))
}

#[test]
fn a_mob_told_a_swing_plays_its_attack_from_the_age_told_and_once() {
    with_tables(|rigs, table, _, _| {
        let (kind, windup) = zombie();
        let mut remotes = eased(TICK_HZ);
        let word = |tick, age| snapshot(tick, &[doing(7, kind, Deed::Bash, age)]);
        let played = |remotes: &Remotes, table: &Table<'_>| {
            let (elapsed, told_windup) = attack(remotes, rigs, table, 7).expect("an attack");
            assert_eq!(told_windup.to_bits(), f64::from(windup).to_bits(), "the wind-up its content states");
            elapsed
        };
        // The table is given its times in f32.
        let near = |elapsed: f64, want: f64| assert!((elapsed - want).abs() < 1e-6, "{elapsed} s in, not {want}");
        receive(&mut remotes, rigs, table, &word(10, 4));
        near(played(&remotes, table), 4.0 / f64::from(TICK_HZ));
        let dt = 1.0 / 64.0;
        advance(&mut remotes, rigs, table, dt);
        let on = 4.0 / f64::from(TICK_HZ) + f64::from(dt);
        near(played(&remotes, table), on);
        // Words that tell the same swing again, their ages a tick and three on, leave it as it plays.
        receive(&mut remotes, rigs, table, &word(11, 5));
        near(played(&remotes, table), on);
        receive(&mut remotes, rigs, table, &word(13, 7));
        near(played(&remotes, table), on);
        advance(&mut remotes, rigs, table, 2.0);
        assert_eq!(attack(&remotes, rigs, table, 7), None, "over with its clip");
        receive(&mut remotes, rigs, table, &word(14, 8));
        assert_eq!(attack(&remotes, rigs, table, 7), None, "and not begun again by a word that tells it");
        receive(&mut remotes, rigs, table, &word(30, 0));
        near(played(&remotes, table), 0.0);
        // A word two ticks old when it is heard is that much further in.
        let silent = ToldActor { wire: doing(7, kind, Deed::Bash, 1), silent: 2 };
        remotes.follow(rigs, table, &[silent], 62, OWN, None::<&Voxels>);
        near(played(&remotes, table), 3.0 / f64::from(TICK_HZ));
    });
}

#[test]
fn a_swing_long_past_or_told_to_a_doll_and_a_build_told_to_a_mob_play_nothing() {
    with_tables_of(3, |rigs, table, _, doll| {
        let (kind, _) = zombie();
        let mut remotes = eased(TICK_HZ);
        let actors = [
            doing(1, kind, Deed::Bash, u16::MAX),
            doing(2, kind, Deed::Build(BuildKind::Break), 0),
            doing(3, doll, Deed::Bash, 0),
        ];
        receive(&mut remotes, rigs, table, &snapshot(100_000, &actors));
        assert_eq!(attack(&remotes, rigs, table, 1), None, "a saturated age");
        assert_eq!(attack(&remotes, rigs, table, 2), None, "a build");
        let input = table.input_of(rigs, entry(&remotes, 3).handle).expect("drawn");
        assert!(matches!(input.figure, FigureInput::Doll(ref doll) if doll.action.is_none()), "{input:?}");
    });
}

/// A told chase bit chooses the aggravated stance's clip at rest: its weight cross-fades to 1 while the mob is told
/// chasing, shifting its composed palette off a calm replica driven in lockstep, and fades back to 0 and an equal
/// palette once it is told not.
#[test]
fn a_mob_told_chasing_takes_the_aggravated_stance_and_leaves_it_when_told_not() {
    with_tables(|rigs, a, b, _| {
        let kind = u8::try_from(
            rigs.kinds.iter().position(|kind| matches!(kind.figure, Figure::Mob { .. })).expect("a mob kind"),
        )
        .expect("wire kind");
        let mut left = eased(TICK_HZ);
        let mut right = eased(TICK_HZ);
        let standing = ActorState { position: CAMERA, grounded: true, ..ActorState::default() };
        let actor =
            |chasing| ActorWire { id: 7, incarnation: 1, kind, state: standing, last_deed: None, chasing, wielded: 0 };
        let stance = |remotes: &Remotes, table: &Table<'_>| {
            let input = table.input_of(rigs, entry(remotes, 7).handle).expect("mob input");
            let FigureInput::Mob(mob) = input.figure else { panic!("a mob figure") };
            (mob.chasing, mob.stance_weight.expect("the table states its stance"))
        };
        let step = |left: &mut Remotes, a: &mut Table<'_>, right: &mut Remotes, b: &mut Table<'_>, frames| {
            for _ in 0..frames {
                advance(left, rigs, a, 1.0 / 60.0);
                advance(right, rigs, b, 1.0 / 60.0);
            }
        };

        receive(&mut left, rigs, a, &snapshot(1, &[actor(false)]));
        receive(&mut right, rigs, b, &snapshot(1, &[actor(false)]));
        step(&mut left, a, &mut right, b, 1);
        assert_eq!(stance(&right, b), (false, 0.0), "told calm: the slack stance");
        assert_eq!(a.palette_row(0), b.palette_row(0), "calm replicas compose the same palette");

        receive(&mut left, rigs, a, &snapshot(2, &[actor(false)]));
        receive(&mut right, rigs, b, &snapshot(2, &[actor(true)]));
        step(&mut left, a, &mut right, b, 15);
        let (chasing, mid_up) = stance(&right, b);
        assert!(chasing, "told chasing: mid-fade");
        assert!((mid_up - 0.5).abs() < 1e-6, "halfway through the 0.5 s fade up: {mid_up}");
        assert_ne!(a.palette_row(0), b.palette_row(0), "mid-fade up shifts the palette off calm");
        step(&mut left, a, &mut right, b, 45);
        assert_eq!(stance(&right, b), (true, 1.0), "told chasing: the aggravated stance");
        assert_ne!(a.palette_row(0), b.palette_row(0), "aggravated stance differs from calm palette");

        receive(&mut left, rigs, a, &snapshot(3, &[actor(false)]));
        receive(&mut right, rigs, b, &snapshot(3, &[actor(false)]));
        step(&mut left, a, &mut right, b, 15);
        let (chasing, mid_down) = stance(&right, b);
        assert!(!chasing, "told calm again: mid-fade");
        assert!((mid_down - 0.5).abs() < 1e-6, "halfway through the 0.5 s fade down: {mid_down}");
        assert_ne!(a.palette_row(0), b.palette_row(0), "mid-fade down still differs from calm");
        step(&mut left, a, &mut right, b, 45);
        assert_eq!(stance(&right, b), (false, 0.0), "told calm again: back to the slack stance");
        assert_eq!(a.palette_row(0), b.palette_row(0), "once faded out, palettes match calm again");
    });
}

/// A server's session as the client's pump takes it: the told set heard part by part, the remote table following it
/// after each, retired actors first, as `CoreApi::pump_untimed` does.
struct Trace<'a> {
    told: Told<'a>,
    remotes: Remotes<'static>,
    /// The parts `pump_parts` delivered, by tick and index: the receiver takes none twice, so a script cannot send one.
    delivered: Vec<(u64, u8)>,
}

/// A part as the pump takes it: its tick, its place (`index`, `last`), the others it tells and the departures.
type Delivery<'a> = (u64, (u8, u8), &'a [ActorWire], &'a [Departure]);

impl<'a> Trace<'a> {
    fn new(arena: &Arena<'a>) -> Self {
        let mut told = Told::new(arena, SLOTS).expect("the block is the footprint");
        told.begin_session(30, 0, 48);
        Self { told, remotes: eased(30), delivered: Vec::new() }
    }

    /// Part `index` of `last + 1` of `tick`, of `actors` and `departures`, heard whole and followed: a pump of it
    /// alone.
    fn part(
        &mut self,
        rigs: &Rigs<'_>,
        table: &mut Table<'_>,
        tick: u64,
        (index, last): (u8, u8),
        actors: &[ActorWire],
        departures: &[Departure],
    ) {
        self.hear(rigs, table, tick, (index, last), actors, departures);
        self.reconcile(table, rigs);
    }

    /// One pump of whole ticks, each of one part with `own` and `others` and `gone`: every tick is heard before the
    /// table follows the set, as `CoreApi::pump_untimed` reads its events before it reconciles.
    fn pump(
        &mut self,
        rigs: &Rigs<'_>,
        table: &mut Table<'_>,
        own: ActorWire,
        ticks: &[(u64, &[ActorWire], &[Departure])],
    ) {
        let parts: Vec<_> = ticks.iter().map(|&(tick, others, gone)| (tick, (0, 0), others, gone)).collect();
        self.pump_parts(rigs, table, own, &parts);
    }

    /// One pump of parts, each `(tick, (index, last), others, gone)`, heard before the table follows the set. The
    /// own actor is part 0's alone. A part is heard once, as the receiver takes no part twice.
    fn pump_parts(&mut self, rigs: &Rigs<'_>, table: &mut Table<'_>, own: ActorWire, parts: &[Delivery]) {
        for &(tick, (index, last), others, gone) in parts {
            assert!(!self.delivered.contains(&(tick, index)), "part {index} of tick {tick} is delivered twice");
            self.delivered.push((tick, index));
            let first = (index == 0).then_some(own);
            let actors: Vec<_> = first.into_iter().chain(others.iter().copied()).collect();
            self.hear(rigs, table, tick, (index, last), &actors, gone);
        }
        self.reconcile(table, rigs);
    }

    /// The ticks `ticks` of the own actor alone, each its own pump: the own actor is told every tick, so the clock of
    /// the set runs.
    fn own_ticks(&mut self, rigs: &Rigs<'_>, table: &mut Table<'_>, own: ActorWire, ticks: std::ops::Range<u64>) {
        for tick in ticks {
            self.pump(rigs, table, own, &[(tick, &[], &[])]);
        }
    }

    /// Hears a part, as `CoreApi::hear_part` does, and follows nothing yet.
    fn hear(
        &mut self,
        rigs: &Rigs<'_>,
        table: &mut Table<'_>,
        tick: u64,
        (index, last): (u8, u8),
        actors: &[ActorWire],
        departures: &[Departure],
    ) {
        let header = (index == 0).then_some(ToldFlags::default());
        let (count, gone) = (u8::try_from(actors.len()).expect("few"), u8::try_from(departures.len()).expect("few"));
        self.told.begin_part(tick, Part { index, last }, header, count, gone);
        for actor in actors {
            self.told.hear_actor(*actor);
        }
        for departure in departures {
            self.told.hear_departure(*departure);
        }
        if index == 0 {
            // The frame of part 0 is the own actor's.
            let header = ActorsHeader { tick, ..ActorsHeader::default() };
            self.remotes.begin_frame(header, count);
            for actor in actors {
                self.remotes.on_actor(rigs, table, actor, OWN);
            }
        }
    }

    /// What the pump does after its events: the actors the set let go are retired first, then the others follow it.
    fn reconcile(&mut self, table: &mut Table<'_>, rigs: &Rigs<'_>) {
        let remotes = &mut self.remotes;
        self.told.drain_retired(|id| remotes.retire(table, id));
        let (newest, told) = self.told.told();
        // A world of air is held, so that the reads of it are under the allocation test too.
        remotes.follow(rigs, table, told, newest, OWN, Some(&Voxels { ladders: Vec::new(), held: true }));
    }

    fn drawn(&self) -> Vec<u16> {
        self.remotes.made().map(|remote| remote.id).collect()
    }
}

fn with_trace(run: impl FnOnce(&Rigs<'_>, &mut Table<'_>, &mut Trace<'_>, u8)) {
    with_tables_of(4, |rigs, table, _, kind| {
        let mut block = OwnedBlock::new(Told::footprint(SLOTS));
        run(rigs, table, &mut Trace::new(&block.arena()), kind);
    });
}

fn at(id: u16, incarnation: u8, kind: u8, x: f32) -> ActorWire {
    let position = CAMERA.moved([x, 0.0, 0.0]).expect("near");
    ActorWire { id, incarnation, kind, state: ActorState { position, ..ActorState::default() }, ..ActorWire::default() }
}

#[test]
fn others_stay_drawn_across_parts_and_silent_turns_until_the_server_lets_them_go() {
    with_trace(|rigs, table, trace, kind| {
        let (own, hunter) = (at(OWN, 0, kind, 0.0), at(5, 0, kind, 1.0));
        // The frame of part 0 names the own actor alone, as a part 0 of a full tick does; the hunter is told in part 1.
        trace.part(rigs, table, 1, (0, 1), &[own], &[]);
        assert_eq!(trace.drawn(), [OWN]);
        trace.part(rigs, table, 1, (1, 1), &[hunter], &[]);
        assert_eq!(trace.drawn(), [5, OWN], "told in the later part, and drawn");
        let body = entry(&trace.remotes, 5).handle;
        // Its turn is not every tick's: ticks of the own actor alone leave it drawn, ageing in the told set, to the
        // last tick of its horizon.
        for tick in 2..=49 {
            trace.part(rigs, table, tick, (0, 0), &[own], &[]);
            assert_eq!(trace.drawn(), [5, OWN], "silent for {} ticks, held for 48", tick - 1);
            assert_eq!(entry(&trace.remotes, 5).handle, body, "the same body throughout");
        }
        trace.part(rigs, table, 50, (0, 0), &[own], &[]);
        assert_eq!(trace.drawn(), [OWN], "silent past the horizon: gone");
        advance(&mut trace.remotes, rigs, table, 0.0);
        assert_eq!(table.rows(), 1);
        // The server's word on it, when it comes, brings it back.
        trace.part(rigs, table, 51, (0, 0), &[own, at(5, 0, kind, 2.0)], &[]);
        assert_eq!(trace.drawn(), [5, OWN]);
    });
}

#[test]
fn a_departure_lets_an_actor_go_and_a_word_older_than_the_one_drawn_changes_nothing() {
    with_trace(|rigs, table, trace, kind| {
        let own = at(OWN, 0, kind, 0.0);
        trace.part(rigs, table, 10, (0, 0), &[own, at(5, 0, kind, 3.0)], &[]);
        let body = entry(&trace.remotes, 5).handle;
        // A tick before, reordered behind it, tells it elsewhere: the word drawn by is the newer.
        trace.part(rigs, table, 9, (0, 0), &[own, at(5, 0, kind, 1.0)], &[]);
        assert_eq!(entry(&trace.remotes, 5).told, at(5, 0, kind, 3.0).state, "the older word is not heard");
        assert_eq!(entry(&trace.remotes, 5).told_tick, 10);
        assert_eq!(entry(&trace.remotes, 5).handle, body);
        // A departure the server stamped before the word it came after does not undo the word; one after does.
        trace.part(rigs, table, 11, (0, 0), &[own], &[Departure { slot: 5, tick: 9 }]);
        assert_eq!(trace.drawn(), [5, OWN]);
        trace.part(rigs, table, 12, (0, 0), &[own], &[Departure { slot: 5, tick: 12 }]);
        assert_eq!(trace.drawn(), [OWN]);
        assert!(table.position_of(body).is_err(), "its body is the table's no more");
    });
}

#[test]
fn a_word_past_the_horizon_of_the_held_one_retires_the_body_though_the_incarnation_came_round() {
    with_trace(|rigs, table, trace, kind| {
        let own = at(OWN, 0, kind, 0.0);
        trace.part(rigs, table, 1, (0, 0), &[own, at(5, 7, kind, 1.0)], &[]);
        let before = entry(&trace.remotes, 5).handle;
        // Within the horizon the same incarnation is the same actor, told on.
        trace.part(rigs, table, 49, (0, 0), &[own, at(5, 7, kind, 2.0)], &[]);
        assert_eq!(entry(&trace.remotes, 5).handle, before, "49 - 1 is within the 48 held");
        // Past it, with every tick of the actor's silence unheard, the same incarnation is another actor's: its body
        // is let go and a new one drawn, and the light of the old with it.
        trace.part(rigs, table, 98, (0, 0), &[own, at(5, 7, kind, 3.0)], &[]);
        let after = entry(&trace.remotes, 5).handle;
        assert_ne!(after, before, "a new body for the actor that came since");
        assert!(table.position_of(before).is_err());
        assert_eq!(entry(&trace.remotes, 5).told_tick, 98);
        advance(&mut trace.remotes, rigs, table, 0.0);
        assert_eq!(table.rows(), 2, "the own and the new one, no more");
    });
}

#[test]
fn a_part_of_an_older_tick_behind_the_newest_draws_the_actors_it_tells_of_that_the_set_has_no_word_of() {
    with_trace(|rigs, table, trace, kind| {
        let own = at(OWN, 0, kind, 0.0);
        trace.part(rigs, table, 20, (0, 1), &[own], &[]);
        trace.part(rigs, table, 21, (0, 0), &[own], &[]);
        // Part 1 of tick 20, behind tick 21: it tells of an actor no other word has.
        // Standing, so that an old first word of it is drawn where it says.
        let mut unheard = at(6, 0, kind, 1.0);
        unheard.state.grounded = true;
        trace.part(rigs, table, 20, (1, 1), &[unheard], &[]);
        assert_eq!(trace.drawn(), [6, OWN], "a reordered part is heard");
        assert_eq!(entry(&trace.remotes, 6).told_tick, 20);
        let drawn = table.position_of(entry(&trace.remotes, 6).handle).expect("drawn");
        assert_eq!(drawn, CAMERA.moved([1.0, 0.0, 0.0]).expect("near"), "where it was told, to ease from");
        // The age is the told set's ticks at the server's rate, no clock.
        // wall: count
        let ticks_old = (entry(&trace.remotes, 6).age * 30.0).round();
        assert_eq!(ticks_old.to_bits(), 1.0_f32.to_bits(), "a tick old when the newest is 21");
    });
}

#[test]
fn an_actor_expired_or_departed_and_told_again_in_the_pump_it_went_in_is_a_new_body_not_a_continuation() {
    with_trace(|rigs, table, trace, kind| {
        let own = at(OWN, 0, kind, 0.0);
        let hunter = at(5, 7, kind, 1.0);
        trace.pump(rigs, table, own, &[(1, &[hunter], &[])]);
        let first = entry(&trace.remotes, 5).handle;
        // Silent past its horizon, 1 + 48, and told again with the number come round, all before the table follows.
        trace.own_ticks(rigs, table, own, 2..50);
        trace.pump(rigs, table, own, &[(50, &[], &[]), (51, &[hunter], &[])]);
        let second = entry(&trace.remotes, 5).handle;
        assert_ne!(second, first, "the expiry is not lost to the word that fills the slot after it");
        assert!(table.position_of(first).is_err());
        assert_eq!(trace.told.pops(), 1);
        // A departure and the actor again, in one pump.
        trace.pump(rigs, table, own, &[(52, &[], &[Departure { slot: 5, tick: 52 }]), (53, &[hunter], &[])]);
        let third = entry(&trace.remotes, 5).handle;
        assert_ne!(third, second, "nor the departure");
        assert!(table.position_of(second).is_err());
        // An actor that is told on is the one body.
        trace.pump(rigs, table, own, &[(54, &[hunter], &[])]);
        assert_eq!(entry(&trace.remotes, 5).handle, third);
        assert_eq!(trace.told.pops(), 1, "a departure is not a pop");
    });
}

#[test]
fn the_covered_loss_and_delay_trace_keeps_the_actors_it_covers_and_lets_the_ghost_of_a_lost_departure_expire() {
    with_trace(|rigs, table, trace, kind| {
        let own = at(OWN, 0, kind, 0.0);
        let (hunter, ghost, unseen) = (at(5, 1, kind, 1.0), at(6, 2, kind, 3.0), at(7, 3, kind, 2.0));
        trace.pump(rigs, table, own, &[(1, &[hunter, ghost, unseen], &[])]);
        let (body, ghost_body) = (entry(&trace.remotes, 5).handle, entry(&trace.remotes, 6).handle);
        // A sender of K = 0 from a fresh start, N = 15 classes, tells the slots 5, 7 and 6 on the turns of the classes
        // 0, 1 and 2 (the rank is by nearness among equals: the hunter at 1 m, the unseen actor at 2, the ghost at 3): `turn(class, k)` is the tick of the class's k-th turn after the first telling at 1. A record
        // rides the packet of its tick with the own actor, so a lost record is a whole packet lost.
        let turn = |class: u64, k: u64| 1 + class + 15 * k;
        // The hunter (class 0) loses its updates of 16 and 31 (L = 2) and is heard at 46, three ticks late, with tick 49
        // heard before it. The ghost (class 2) departed at 2, and every send of its departure is lost: the first and
        // its turns 3, 18, 33 and 48; it is a ghost until its horizon, 1 + 48, is past. A third actor (class 1) loses
        // every update up to 32 and its update of 47 comes after the expiry of its actor (a delay past the trace).
        let lost = [
            turn(1, 0),
            turn(2, 0),
            turn(0, 1),
            turn(1, 1),
            turn(2, 1),
            turn(0, 2),
            turn(1, 2),
            turn(2, 2),
            turn(2, 3),
        ];
        let (delayed_hunter, delayed_unseen) = (turn(0, 3), turn(1, 3));
        assert_eq!([lost[0], lost[8], delayed_hunter, delayed_unseen], [2, 48, 46, 47]);
        for tick in (2..=48).filter(|tick| !lost.contains(tick) && ![delayed_hunter, delayed_unseen].contains(tick)) {
            trace.pump(rigs, table, own, &[(tick, &[], &[])]);
            assert_eq!(trace.drawn(), [5, 6, 7, OWN], "held at {tick}: silent for {} of 48", tick - 1);
        }
        trace.pump_parts(rigs, table, own, &[(49, (0, 0), &[], &[]), (delayed_hunter, (0, 0), &[hunter], &[])]);
        assert_eq!(
            trace.drawn(),
            [5, 6, 7, OWN],
            "a word at exactly the horizon keeps its actor: the ghost holds at 49 - 1"
        );
        trace.pump(rigs, table, own, &[(50, &[], &[])]);
        assert_eq!(trace.drawn(), [5, OWN], "the ghost expired, its departure never heard");
        assert!(table.position_of(ghost_body).is_err());
        assert_eq!(entry(&trace.remotes, 5).handle, body, "the hunter, three updates apart, is the one body");
        assert_eq!(entry(&trace.remotes, 5).told_tick, 46);
        assert_eq!(trace.told.pops(), 0, "nothing in the covered trace pops");
        // A word sent before the horizon, 47, and heard after the expiry cannot bring its actor back.
        trace.pump_parts(rigs, table, own, &[(51, (0, 0), &[], &[]), (delayed_unseen, (0, 0), &[unseen], &[])]);
        assert_eq!(trace.drawn(), [5, OWN]);
    });
}

#[test]
fn replacements_the_client_never_heard_are_one_new_actor_though_the_incarnation_came_round() {
    with_trace(|rigs, table, trace, kind| {
        let own = at(OWN, 0, kind, 0.0);
        // The occupant as many spawns on as the wire tells apart, its incarnation round to the first's, after that
        // many holds of more than the horizon each.
        let occupant = at(5, 7, kind, 1.0);
        trace.pump(rigs, table, own, &[(1, &[occupant], &[])]);
        let first = entry(&trace.remotes, 5).handle;
        let tick = 1 + u64::from(INCARNATIONS) * 49;
        trace.own_ticks(rigs, table, own, 2..tick);
        trace.pump(rigs, table, own, &[(tick, &[occupant], &[])]);
        let last = entry(&trace.remotes, 5).handle;
        assert_ne!(last, first, "taken as a new actor");
        assert!(table.position_of(first).is_err());
        assert_eq!(trace.told.pops(), 1);
        // The same as the first packet after complete silence: the clock has not moved since the first.
        let mut silent_block = OwnedBlock::new(Told::footprint(SLOTS));
        let mut silent = Trace::new(&silent_block.arena());
        silent.pump(rigs, table, own, &[(1, &[at(6, 7, kind, 1.0)], &[])]);
        let before = entry(&silent.remotes, 6).handle;
        silent.pump(rigs, table, own, &[(tick, &[at(6, 7, kind, 1.0)], &[])]);
        assert_ne!(entry(&silent.remotes, 6).handle, before);
    });
}

#[test]
fn a_late_repeat_of_a_departure_removes_neither_the_actor_told_again_nor_the_new_occupant_of_the_slot() {
    with_trace(|rigs, table, trace, kind| {
        let own = at(OWN, 0, kind, 0.0);
        let departed = Departure { slot: 5, tick: 10 };
        trace.pump(rigs, table, own, &[(1, &[at(5, 1, kind, 1.0)], &[])]);
        trace.own_ticks(rigs, table, own, 2..10);
        trace.pump(rigs, table, own, &[(10, &[], &[departed])]);
        assert_eq!(trace.drawn(), [OWN], "the departure takes it");
        // A sender of K = 0 from a fresh start tells the lone actor on the turns of class 0, `turn(k)` 15 ticks apart
        // from the first telling at 1. Its departure, first sent at 10, repeats on the turns 16 and 31 and stops once the
        // actor is told again, at 41. A departure rides part 0 with the own actor, so the repeats are whole packets,
        // delayed, their ticks not heard when they were sent: the first comes after the re-entry, the second after the
        // slot's reuse.
        let turn = |k: u64| 1 + 15 * k;
        let (first_repeat, second_repeat) = (turn(1), turn(2));
        for tick in (11..41).filter(|&tick| tick != first_repeat && tick != second_repeat) {
            trace.pump(rigs, table, own, &[(tick, &[], &[])]);
        }
        trace.pump(rigs, table, own, &[(41, &[at(5, 1, kind, 2.0)], &[])]);
        let again = entry(&trace.remotes, 5).handle;
        trace.pump_parts(rigs, table, own, &[(42, (0, 0), &[], &[]), (first_repeat, (0, 0), &[], &[departed])]);
        assert_eq!(trace.drawn(), [5, OWN], "a repeat of a departure from before its word removes nothing");
        assert_eq!(entry(&trace.remotes, 5).handle, again);
        // The returning actor despawns at 43: its departure is first sent then and repeats on the turns 46, 61, 76 and
        // 91, every send lost. The slot is reused after its hold, and the second repeat comes in the pump of the
        // occupant's word.
        let occupant = at(5, 2, kind, 3.0);
        let lost: Vec<u64> = std::iter::once(43).chain((3..7).map(turn)).collect();
        assert_eq!(lost, [43, 46, 61, 76, 91]);
        for tick in (43..100).filter(|tick| !lost.contains(tick)) {
            trace.pump(rigs, table, own, &[(tick, &[], &[])]);
        }
        trace.pump_parts(
            rigs,
            table,
            own,
            &[(100, (0, 0), &[occupant], &[]), (second_repeat, (0, 0), &[], &[departed])],
        );
        assert_eq!(trace.drawn(), [5, OWN]);
        assert_eq!(entry(&trace.remotes, 5).told, occupant.state, "the new occupant, drawn from its own word");
        assert_ne!(entry(&trace.remotes, 5).handle, again, "a new body, the repeat having taken nothing of it");
    });
}

#[test]
fn drawing_the_told_set_through_arrivals_expiries_retirements_and_departures_allocates_nothing() {
    use mork_test_support::{thread_allocations, thread_live_bytes};

    with_trace(|rigs, table, trace, kind| {
        let own = at(OWN, 0, kind, 0.0);
        // Falling, so that `fallen` is carried through the ground each frame and as a word is heard.
        let hunter = |x| {
            let mut actor = at(5, 7, kind, x);
            actor.state.velocity = [0.0, -6.0, 0.0];
            actor
        };
        let air = Voxels { ladders: Vec::new(), held: true };
        let (allocations, live) = (thread_allocations(), thread_live_bytes());
        for round in 0..4u8 {
            let base = u64::from(round) * 200;
            // A hunter arrives, is silent to its expiry, comes round again past its horizon with the same incarnation,
            // is put far off, and a departure takes it.
            trace.part(rigs, table, base + 1, (0, 0), &[own, hunter(1.0)], &[]);
            for tick in base + 2..base + 60 {
                trace.part(rigs, table, tick, (0, 0), &[own], &[]);
            }
            trace.part(rigs, table, base + 100, (0, 0), &[own, hunter(2.0)], &[]);
            advance_over(&mut trace.remotes, rigs, table, 0.25, &air);
            trace.part(rigs, table, base + 101, (0, 0), &[own, hunter(40.0)], &[]);
            trace.part(rigs, table, base + 102, (0, 0), &[own], &[Departure { slot: 5, tick: base + 102 }]);
            advance_over(&mut trace.remotes, rigs, table, 0.05, &air);
        }
        assert_eq!(thread_allocations(), allocations, "no word, expiry, retirement or departure allocates");
        assert_eq!(thread_live_bytes(), live, "and none grows the heap");
        assert_eq!(trace.remotes.made().count(), 1, "the own actor alone is left");
    });
}

/// Each facing a ladder has, in quarter turns from +z: +z, +x, -z, -x.
fn facings() -> Vec<Facing> {
    Facing::all().collect()
}

/// The heading the row of `handle` is turned by, and what its doll is composed of.
fn body_and_doll(rigs: &Rigs<'_>, table: &Table<'_>, handle: MorkActorHandle) -> (f32, DollInput) {
    let yaw = table.placements()[row_of(table, handle)].yaw;
    match table.input_of(rigs, handle).expect("a live doll").figure {
        FigureInput::Doll(doll) => (yaw, doll),
        FigureInput::Mob(_) => unreachable!("a doll"),
    }
}

/// The heading the row of `handle` is turned by, and the head's turn from it toward the look.
fn body_and_head(rigs: &Rigs<'_>, table: &Table<'_>, handle: MorkActorHandle) -> (f32, f64) {
    let (yaw, doll) = body_and_doll(rigs, table, handle);
    (yaw, doll.head_yaw)
}

/// Another player climbing at a corner of two runs, `CAMERA` at its feet: one facing +x in its feet's column and one
/// facing +z beside it, four rows high.
fn corner() -> Voxels {
    let [x, y, z] = CAMERA.voxel();
    let [toward_z, toward_x, ..] = facings()[..] else { unreachable!("four facings") };
    let ladders = (y..y + 4).flat_map(|row| [([x, row, z], toward_x), ([x - 1, row, z], toward_z)]).collect();
    Voxels { ladders, held: true }
}

/// Another player climbs where the voxels about it say: its body turns to the wall of the run it holds and its head
/// toward its look; at a corner of two runs, to the run facing nearer its look; and where no chunk about it is held,
/// or no world at all, its body faces its look, as one that does not climb does. Pulled sideways along its wall, its
/// legs stay straight under it whether its wall is known or not.
#[test]
fn another_climber_faces_the_ladder_read_about_it_and_its_look_where_none_can_be_read() {
    with_tables(|rigs, table, _, kind| {
        let mut remotes = eased(TICK_HZ);
        let quarter = std::f32::consts::FRAC_PI_2;
        let unheld = Voxels { held: false, ..corner() };
        // The look's yaw, the voxels, and the heading its body turns to.
        let cases: [(u16, Option<&Voxels>, f32); 5] = [
            (0x3000, Some(&corner()), quarter),
            (0x1000, Some(&corner()), 0.0),
            (0x8000, Some(&corner()), quarter),
            (0x3000, Some(&unheld), heading_radians(0x3000)),
            (0x3000, None, heading_radians(0x3000)),
        ];
        for (id, (yaw, voxels, body)) in (1..).zip(cases) {
            let mode = MorkMovementMode::Climb;
            let state = ActorState { position: CAMERA, mode, yaw, velocity: [1.5, 0.0, 0.0], ..ActorState::default() };
            let climber = ActorWire { id, incarnation: 1, kind, state, ..ActorWire::default() };
            receive_in(&mut remotes, rigs, table, &snapshot(u64::from(id), &[climber]), voxels);
            for _ in 0..10 {
                advance(&mut remotes, rigs, table, 0.1);
            }
            let (drawn, doll) = body_and_doll(rigs, table, entry(&remotes, id).handle);
            let head = doll.head_yaw;
            assert_eq!(doll.lower_body_turn, 0.0, "looking at yaw {yaw:#x}, the legs straight under it");
            let look = f64::from(heading_radians(yaw));
            assert!((drawn - body).abs() < 1e-6, "looking at yaw {yaw:#x}, the body faces {drawn}, not {body}");
            let turn = (look - f64::from(body) + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU)
                - std::f64::consts::PI;
            assert!((head - turn).abs() < 1e-6, "looking at yaw {yaw:#x}, the head turns {head}, not {turn}");
        }
    });
}

/// The player's own body turns to the ladder the core shows it holding, from the replay of its own grab, before the
/// server's word tells of the grab: the word that comes after, of the tick before it, leaves it on the wall, and the
/// pose shown letting go turns it back to the look. So it is seen from its eyes and from outside alike.
#[test]
fn the_own_body_turns_to_a_predicted_capture_before_the_server_tells_of_it() {
    with_tables(|rigs, table, _, kind| {
        let toward_x = facings()[1];
        let wall = heading_radians(toward_x.yaw());
        let state = ActorState { position: CAMERA, grounded: true, velocity: [0.0, 0.0, 3.0], ..ActorState::default() };
        let own = ActorWire { id: OWN, incarnation: 0, kind, state, ..ActorWire::default() };
        let climbing = ActorState {
            mode: MorkMovementMode::Climb,
            ladder: Some(toward_x),
            grounded: false,
            velocity: [0.0, 1.5, 0.0],
            ..state
        };
        let eye = MorkFirstPersonEye { position: CAMERA, yaw: 0.0, pitch: 0.0 };
        for seen_from_its_eyes in [true, false] {
            let mut remotes = eased(TICK_HZ);
            let frame = |remotes: &mut Remotes, table: &mut Table<'_>| {
                let dt = 0.05;
                remotes.advance(table, dt, seen_from_its_eyes, None::<&Voxels>);
                let first_person = remotes.own().filter(|_| seen_from_its_eyes).map(|actor| FirstPerson { actor, eye });
                table.pump(rigs, dt, CAMERA, first_person).expect("pump");
            };
            receive(&mut remotes, rigs, table, &snapshot(1, &[own]));
            let handle = remotes.own().expect("the own actor has an entry");
            remotes.show_own(table, &state, 0.05);
            frame(&mut remotes, table);
            assert_eq!(body_and_head(rigs, table, handle).0, 0.0, "walking, the body faces the look");
            remotes.show_own(table, &climbing, 0.05);
            frame(&mut remotes, table);
            let (turning, _) = body_and_head(rigs, table, handle);
            assert!(turning > 0.0 && turning < wall, "it turns toward the wall at once: {turning}");
            // The server's word of the tick before the grab, walking still.
            receive(&mut remotes, rigs, table, &snapshot(2, &[own]));
            remotes.show_own(table, &climbing, 0.05);
            let gait = body_and_doll(rigs, table, handle).1.gait_phase;
            for _ in 0..10 {
                frame(&mut remotes, table);
            }
            let (on_the_wall, doll) = body_and_doll(rigs, table, handle);
            assert_eq!(on_the_wall, wall, "seen from its eyes {seen_from_its_eyes}: on the wall before the word");
            assert!((doll.head_yaw + f64::from(wall)).abs() < 1e-6, "its head on the look: {doll:?}");
            assert_eq!(doll.support, Support::Rising, "off the ground as the climb is shown, not as told walking");
            assert_eq!(doll.airborne, 1.0, "in the airborne pose: {doll:?}");
            assert_eq!(doll.gait_phase, gait, "its walking gait held: {doll:?}");
            remotes.show_own(table, &state, 0.05);
            for _ in 0..10 {
                frame(&mut remotes, table);
            }
            assert_eq!(body_and_head(rigs, table, handle), (0.0, 0.0), "let go, back on the look");
            table.despawn(handle).expect("a live doll");
        }
    });
}

/// The server puts the player's own actor somewhere while its body faces the wall of a ladder it was shown holding,
/// apart from its look: put there, the body faces its look at once rather than turning to it from the old wall, and the
/// first pose shown at the new place stands on that place's wall at once.
#[test]
fn a_relocated_climber_faces_as_it_is_put_not_turning_from_its_old_wall() {
    with_tables(|rigs, table, _, kind| {
        let [toward_z, toward_x, ..] = facings()[..] else { unreachable!("four facings") };
        let look = heading_radians(0x8000);
        let state = ActorState { position: CAMERA, yaw: 0x8000, grounded: true, ..ActorState::default() };
        let own = ActorWire { id: OWN, incarnation: 0, kind, state, ..ActorWire::default() };
        let climbing =
            |ladder| ActorState { mode: MorkMovementMode::Climb, ladder: Some(ladder), grounded: false, ..state };
        let mut remotes = eased(TICK_HZ);
        let frame = |remotes: &mut Remotes, table: &mut Table<'_>| {
            remotes.advance(table, 0.05, false, None::<&Voxels>);
            table.pump(rigs, 0.05, CAMERA, None).expect("pump");
        };
        receive(&mut remotes, rigs, table, &snapshot(1, &[own]));
        let handle = remotes.own().expect("the own actor has an entry");
        remotes.show_own(table, &climbing(toward_x), 0.05);
        frame(&mut remotes, table);
        assert_eq!(body_and_head(rigs, table, handle).0, heading_radians(toward_x.yaw()), "on the wall shown at once");
        remotes.reset_own(table);
        frame(&mut remotes, table);
        assert_eq!(body_and_head(rigs, table, handle), (look, 0.0), "put somewhere, it faces its look");
        remotes.show_own(table, &climbing(toward_z), 0.05);
        frame(&mut remotes, table);
        assert_eq!(body_and_head(rigs, table, handle).0, heading_radians(toward_z.yaw()), "and the new wall at once");
    });
}

/// An actor heard at a word other than its first: the tick, how far it was drawn from where the word put it as the
/// word came, and whether hearing the word moved it there, which only placing it does; easing waits for a frame.
#[derive(Debug)]
struct Heard {
    tick: u64,
    off_m: f32,
    placed: bool,
}

/// Plays an actor of `kind` in slot 5 against a 30 Hz server, a tick at a time and two frames to the tick: `moved`
/// gives its place along z and its velocity at each tick, and `told` the ticks whose word of it reaches the client.
/// The own actor is told every tick, so the set's clock runs.
fn play(
    rigs: &Rigs<'_>,
    table: &mut Table<'_>,
    trace: &mut Trace<'_>,
    kind: u8,
    ticks: impl IntoIterator<Item = u64>,
    moved: impl Fn(u64) -> (f32, f32),
    told: impl Fn(u64) -> bool,
) -> Vec<Heard> {
    let own = at(OWN, 0, kind, 0.0);
    let mut heard = Vec::new();
    for tick in ticks {
        let (z, speed) = moved(tick);
        let state = ActorState {
            position: CAMERA.moved([0.0, 0.0, z]).expect("near"),
            velocity: [0.0, 0.0, speed],
            grounded: true,
            ..ActorState::default()
        };
        let actor = ActorWire { state, ..at(5, 0, kind, 0.0) };
        let word = told(tick).then_some(actor);
        let drawn = |trace: &Trace<'_>, table: &Table<'_>| {
            let remote = trace.remotes.entries[5].as_ref()?;
            Some(table.position_of(remote.handle).expect("drawn"))
        };
        let before = drawn(trace, table);
        trace.pump(rigs, table, own, &[(tick, word.as_slice(), &[])]);
        if let (Some(before), Some(_)) = (before, word) {
            let [x, y, off] = before.to(&state.position);
            let off_m = x.hypot(y).hypot(off);
            heard.push(Heard { tick, off_m, placed: drawn(trace, table) != Some(before) });
        }
        for _ in 0..2 {
            advance(&mut trace.remotes, rigs, table, 1.0 / 60.0);
        }
    }
    heard
}

/// The kind of the base content whose fastest is `speed`: a walker's, which neither flies nor climbs.
fn kind_of_speed(rigs: &Rigs<'_>, trace: &Trace<'_>, speed: f32) -> u8 {
    let kinds = 0..u8::try_from(rigs.kinds.len()).expect("wire kinds");
    let mut found = kinds.filter(|&kind| {
        trace.remotes.habitus.of(kind).is_some_and(|habitus| (habitus.highest_speed() - speed).abs() < f32::EPSILON)
    });
    found.next().expect("a kind of that speed")
}

/// The place along z and the velocity, at `tick` of a 30 Hz server, of an actor that walks at `speed` from tick
/// `from` on.
fn walking_from(from: u64, speed: f32) -> impl Fn(u64) -> (f32, f32) {
    move |tick| {
        #[allow(clippy::cast_precision_loss)] // a few hundred ticks
        let seconds = tick.saturating_sub(from) as f32 / 30.0;
        (speed * seconds, if tick >= from { speed } else { 0.0 })
    }
}

/// A zombie told in its turn, once each floor interval, two of whose words are lost: it has walked 4.5 m between the
/// words that arrive, which it could have, and is drawn 1.5 m past the first of them, where its carry ended.
#[test]
fn a_walker_out_of_word_until_it_is_metres_from_where_it_is_drawn_is_placed() {
    with_trace(|rigs, table, trace, _| {
        let kind = kind_of_speed(rigs, trace, 3.0);
        trace.remotes = eased_with(MorkRemoteEasing { snap_m: 2, ..EASING }, 30);
        let told = |tick: u64| tick.is_multiple_of(15) && tick != 60 && tick != 75;
        let heard = play(rigs, table, trace, kind, 15..=90, walking_from(0, 3.0), told);
        let last = heard.last().expect("words");
        assert_eq!(last.tick, 90);
        assert!(last.off_m > 2.0, "{last:?}");
        assert!(last.placed, "drawn {} m from where it is told, after 45 ticks without word", last.off_m);
    });
}

/// What `play` heard with a placement among it.
fn placed(heard: &[Heard]) -> Vec<&Heard> {
    heard.iter().filter(|word| word.placed).collect()
}

/// A walker's words as an impaired link and the sender's turns bring them: every tick with two lost in a row, or each
/// floor interval with one lost. None leaves it far enough behind to be placed.
#[test]
fn a_walker_that_loses_a_word_or_two_is_eased() {
    with_trace(|rigs, table, trace, _| {
        let kind = kind_of_speed(rigs, trace, 3.0);
        let told = |tick: u64| tick != 40 && tick != 41;
        let heard = play(rigs, table, trace, kind, 1..=60, walking_from(0, 3.0), told);
        assert!(placed(&heard).is_empty(), "told every tick: {:?}", placed(&heard));
    });
    with_trace(|rigs, table, trace, _| {
        let kind = kind_of_speed(rigs, trace, 3.0);
        let told = |tick: u64| tick.is_multiple_of(15) && tick != 60;
        let heard = play(rigs, table, trace, kind, 15..=120, walking_from(0, 3.0), told);
        let late = heard.iter().find(|word| word.tick == 75).expect("the word after the lost one");
        assert!(late.off_m > 1.0, "silence past the floor interval leaves it well behind: {late:?}");
        assert!(placed(&heard).is_empty(), "told in its turn: {:?}", placed(&heard));
    });
}

/// An actor at rest, told in its turn, that starts to walk between two of its words, and one whose first moving word is
/// lost: neither is drawn far enough from the next to be placed. Nor is one that stayed where it was through lost words,
/// however long the silence.
#[test]
fn an_actor_at_rest_that_starts_to_walk_is_eased() {
    for lost in [None, Some(60)] {
        with_trace(|rigs, table, trace, _| {
            let kind = kind_of_speed(rigs, trace, 3.0);
            let told = |tick: u64| tick.is_multiple_of(15) && Some(tick) != lost;
            let heard = play(rigs, table, trace, kind, 15..=105, walking_from(46, 3.0), told);
            assert!(placed(&heard).is_empty(), "with {lost:?} lost: {:?}", placed(&heard));
        });
    }
    with_trace(|rigs, table, trace, _| {
        let kind = kind_of_speed(rigs, trace, 3.0);
        let told = |tick: u64| tick == 15 || tick == 60;
        let heard = play(rigs, table, trace, kind, 15..=60, walking_from(1000, 3.0), told);
        assert!(placed(&heard).is_empty(), "at rest: {:?}", placed(&heard));
    });
}

/// An actor that moves at `speed` from the start and whose words tell no velocity, as one that sets off anew after each:
/// nothing carries it on, so it is drawn as far behind as it moved since its last word.
fn unforeseen(speed: f32) -> impl Fn(u64) -> (f32, f32) {
    move |tick| (walking_from(0, speed)(tick).0, 0.0)
}

/// An actor heard on schedule that moved as it can is eased however far behind it is drawn, whatever `snap_m`
/// content sets: here the tightest, with a flier at its fastest and a walker, each told once a floor interval.
#[test]
fn a_flier_and_a_runner_told_on_schedule_are_eased_however_far_they_are_drawn() {
    for speed in [10.0, 20.0, 3.0] {
        with_trace(|rigs, table, trace, player| {
            // The player's kind flies at 10 m/s, and at 20 through blocks.
            let kind = if speed > 3.0 { player } else { kind_of_speed(rigs, trace, speed) };
            trace.remotes = eased_with(MorkRemoteEasing { snap_m: 1, ..EASING }, 30);
            let told = |tick: u64| tick.is_multiple_of(15);
            let heard = play(rigs, table, trace, kind, 15..=120, unforeseen(speed), told);
            // The flier is drawn past the snap distance at every word, so only its schedule keeps it from being placed.
            assert!(speed <= 3.0 || heard.iter().all(|word| word.off_m > 1.0), "past the snap distance: {heard:?}");
            assert!(placed(&heard).is_empty(), "at {speed} m/s: {:?}", placed(&heard));
        });
    }
}

/// A flier that loses one word of its turns is metres from where it is drawn, and placed.
#[test]
fn a_flier_that_loses_a_word_is_placed() {
    with_trace(|rigs, table, trace, player| {
        let told = |tick: u64| tick.is_multiple_of(15) && tick != 60;
        let heard = play(rigs, table, trace, player, 15..=75, walking_from(0, 10.0), told);
        let last = heard.last().expect("words");
        assert!(last.placed && last.off_m > 3.0, "{last:?}");
    });
}

/// A flier misses a turn, moves in short hops that leave it at rest at each word, then flies for an interval: its body
/// is still settling from each hop when the next is told, and the flight, told on schedule, is eased.
#[test]
fn a_missed_turn_does_not_count_against_later_words() {
    with_trace(|rigs, table, trace, player| {
        let moved = |tick: u64| match tick {
            0..=15 => (0.0, 0.0),
            45 | 75 => (2.0, 0.0),
            60 | 90 => (3.0, 0.0),
            _ => (9.0, 10.0),
        };
        let told = |tick: u64| tick.is_multiple_of(15) && tick != 30;
        let heard = play(rigs, table, trace, player, 15..=105, moved, told);
        let flight = heard.iter().find(|word| word.tick == 105).expect("the word of the flight");
        assert!(flight.off_m > 3.0, "past the snap distance on schedule: {flight:?}");
        assert!(placed(&heard).is_empty(), "{:?}", placed(&heard));
    });
}

/// A server that skips a period numbers it without issuing it, so that two words of one turn and the next lie one tick
/// farther apart: the fastest flier, drawn past the snap distance at each of its words, is still eased.
#[test]
fn a_skipped_period_is_not_a_silence() {
    with_trace(|rigs, table, trace, player| {
        // Tick 31 is skipped: nothing is sent of it and nothing moves in it.
        let flown = unforeseen(20.0);
        let moved = |tick: u64| flown(tick - u64::from(tick > 31));
        let told = |tick: u64| [15, 30, 46, 61].contains(&tick);
        let heard = play(rigs, table, trace, player, (15..=61).filter(|&tick| tick != 31), moved, told);
        let across = heard.iter().find(|word| word.tick == 46).expect("the word after the skip");
        assert!(across.off_m > 3.0, "past the snap distance: {across:?}");
        assert!(placed(&heard).is_empty(), "{:?}", placed(&heard));
    });
}

/// A word some ticks old when it is heard puts its actor where its velocity carries it by now, which is what is judged
/// and where it is placed: a flier whose old word is 2.8 m from where it is drawn is 4.8 m off by now.
#[test]
fn an_aged_word_is_judged_and_placed_where_easing_would_take_the_body() {
    with_trace(|rigs, table, trace, player| {
        let own = at(OWN, 0, player, 0.0);
        let rest = at(5, 0, player, 0.0);
        trace.pump(rigs, table, own, &[(15, &[rest], &[])]);
        advance(&mut trace.remotes, rigs, table, 0.5);
        let handle = entry(&trace.remotes, 5).handle;
        let mut flying = at(5, 0, player, 2.8);
        flying.state.velocity = [10.0, 0.0, 0.0];
        // Tick 45's word, heard in one pump with the twenty ticks after it, after the word of tick 30 was lost.
        let told = [flying];
        let ticks: Vec<(u64, &[ActorWire], &[Departure])> =
            (45..=65).map(|tick| (tick, if tick == 45 { &told[..] } else { &[] }, &[][..])).collect();
        trace.pump(rigs, table, own, &ticks);
        // Carried until the next turn was due, half a second on, not the whole 20 ticks.
        let goal = flying.state.position.moved([5.0, 0.0, 0.0]).expect("near");
        let placed = table.position_of(handle).expect("drawn");
        // Within the millimetre it stands off the floor.
        assert!(metres_between(&placed, &goal) < 2e-3, "placed where easing would take it: {placed:?}");
    });
}

/// Boxes of solid ground in `CAMERA`'s chunk, each the metres it spans across and up, the same all along z. No
/// ladders.
struct Ground(Vec<[[f32; 2]; 2]>);

impl Solids for Ground {
    fn solid(&self, [x, y, _]: [i32; 3]) -> bool {
        let base = MorkPosition { offset: [0.0; 3], ..CAMERA }.voxel();
        #[allow(clippy::cast_precision_loss)] // voxels a few chunks off
        let middle = |voxel: i32, base: i32| (voxel - base) as f32 * VOXEL_METRES + VOXEL_METRES / 2.0;
        let (x, y) = (middle(x, base[0]), middle(y, base[1]));
        self.0.iter().any(|[across, up]| (across[0]..across[1]).contains(&x) && (up[0]..up[1]).contains(&y))
    }
}

impl Ladders for Ground {
    fn ladder(&self, _: [i32; 3]) -> Option<Facing> {
        None
    }
}

impl facets::Ground for Ground {
    fn chunk(&self, _: ChunkPos) -> Option<&facets::ChunkGround> {
        None
    }
}

impl RemoteTerrain for Ground {}

const ALL_ALONG: [f32; 2] = [f32::MIN, f32::MAX];

/// Everything under `top`.
const fn below(top: f32) -> [[f32; 2]; 2] {
    [ALL_ALONG, [f32::MIN, top]]
}

/// The height of the floor most falls are over, and how far across the chunk the ground changes.
const NEAR_TOP: f32 = 10.0 * VOXEL_METRES;
const EDGE_X: f32 = 6.0;

/// A floor at `NEAR_TOP` short of `EDGE_X`, and one `step` voxels above it from there on.
fn floors(step: i32) -> Ground {
    let far = NEAR_TOP + metres_up(step);
    Ground(vec![[[f32::MIN, EDGE_X], [f32::MIN, NEAR_TOP]], [[EDGE_X, f32::MAX], [f32::MIN, far]]])
}

/// Ground that is all `layers` high.
fn flat(layers: i32) -> Ground {
    Ground(vec![below(metres_up(layers))])
}

/// The layers of voxels whose tops lie at or under `height`.
fn layers_under(height: f32) -> i32 {
    #[allow(clippy::cast_possible_truncation)] // a few metres
    let layers = (height / VOXEL_METRES).floor() as i32;
    layers
}

fn metres_up(layers: i32) -> f32 {
    #[allow(clippy::cast_precision_loss)] // a few layers
    let layers = layers as f32;
    layers * VOXEL_METRES
}

/// An actor on nothing, `x` metres across `CAMERA`'s chunk and `y` up from its floor, moving at `velocity`.
fn falling(kind: u8, x: f32, y: f32, velocity: [f32; 3]) -> ActorWire {
    let corner = MorkPosition { offset: [0.0, 0.0, CAMERA.offset[2]], ..CAMERA };
    let position = corner.moved([x, y, 0.0]).expect("near");
    let state = ActorState { position, velocity, ..ActorState::default() };
    ActorWire { id: 1, incarnation: 1, kind, state, ..ActorWire::default() }
}

/// As `falling`, standing there.
fn standing(kind: u8, x: f32, y: f32) -> ActorWire {
    let mut actor = falling(kind, x, y, [0.0; 3]);
    actor.state.grounded = true;
    actor
}

/// How high over the floor of `CAMERA`'s chunk `position` is.
fn height(position: MorkPosition) -> f32 {
    CAMERA.to(&position)[1]
}

/// One actor heard alike by a client that holds the ground and by one that holds none, and drawn frame by frame by
/// both: the ground moves the height drawn, and across only holds back a body whose fall a wall stops (`walled`), which
/// `drawn` checks.
struct Pair<'p, 'r, 'a, 'b> {
    rigs: &'p Rigs<'r>,
    held: &'p mut Table<'a>,
    none: &'p mut Table<'b>,
    over: Remotes<'static>,
    free: Remotes<'static>,
    /// Whether the fall comes up against a wall on the way, which lies to +x.
    walled: bool,
}

impl Pair<'_, '_, '_, '_> {
    fn hear(&mut self, ground: &Ground, tick: u64, actor: ActorWire) {
        receive_in(&mut self.over, self.rigs, self.held, &snapshot(tick, &[actor]), Some(ground));
        receive(&mut self.free, self.rigs, self.none, &snapshot(tick, &[actor]));
    }

    /// The told set following `wire`, `silent` ticks old at `newest`.
    fn follow(&mut self, ground: &Ground, wire: ActorWire, silent: u64, newest: u64) {
        let told = [ToldActor { wire, silent }];
        self.over.follow(self.rigs, self.held, &told, newest, OWN, Some(ground));
        self.free.follow(self.rigs, self.none, &told, newest, OWN, None::<&Ground>);
    }

    fn frame(&mut self, ground: &Ground, dt: f32) -> MorkPosition {
        advance_over(&mut self.over, self.rigs, self.held, dt, ground);
        advance(&mut self.free, self.rigs, self.none, dt);
        self.drawn()
    }

    /// Where the client without the ground draws it.
    fn as_free(&self) -> MorkPosition {
        self.none.position_of(entry(&self.free, 1).handle).expect("drawn")
    }

    #[track_caller]
    fn drawn(&self) -> MorkPosition {
        let drawn = self.held.position_of(entry(&self.over, 1).handle).expect("drawn");
        // The fall adds its steps up, which across is the straight carry to a rounding.
        let [x, _, z] = self.as_free().to(&drawn);
        let held_back = self.walled && x < 0.0;
        assert!((held_back || x.abs() < 1e-4) && z.abs() < 1e-4, "the ground moved it sideways, by {x} and {z}");
        drawn
    }
}

/// The easing and the tick rate the game ships.
const SHIPPED_EASING: MorkRemoteEasing =
    MorkRemoteEasing { blend_per_s: 12, turn_left_percent: 5, step_ms: 200, snap_m: 3 };
const SHIPPED_TICK_HZ: u32 = 30;

fn with_pair(easing: MorkRemoteEasing, tick_hz: u32, run: impl FnOnce(&mut Pair<'_, '_, '_, '_>, &MorkHabitus, u8)) {
    with_tables(|rigs, held, none, kind| {
        let (over, free) = (eased_with(easing, tick_hz), eased_with(easing, tick_hz));
        let habitus = *over.habitus.of(kind).expect("the player's habitus");
        run(&mut Pair { rigs, held, none, over, free, walled: false }, &habitus, kind);
    });
}

/// Whether the box of an actor of `habitus` at `drawn` is in the ground of `ground`.
#[track_caller]
fn assert_clear(habitus: &MorkHabitus, drawn: MorkPosition, ground: &Ground, frame: u32) {
    let inside = Collider::of(habitus, drawn.chunk, ground).overlaps(drawn.offset);
    assert!(!inside, "frame {frame}: drawn in the ground, at {} up", height(drawn));
}

#[track_caller]
fn assert_rests_at(drawn: MorkPosition, top: f32) {
    let rest = height(drawn);
    assert!((rest - top).abs() < 0.01, "at rest at {rest}, not at {top}");
}

/// Tells a fall of a player from `from` of its radius at `velocity`, then nothing for the frames `frames` long: its body
/// is never drawn in the ground nor rises, and ends at rest on a floor whose top is `top`.
#[track_caller]
fn comes_to_rest(
    (easing, tick_hz): (MorkRemoteEasing, u32),
    ground: &Ground,
    from: impl Fn(f32) -> [f32; 2],
    velocity: [f32; 3],
    frames: impl IntoIterator<Item = f32>,
    top: f32,
) {
    with_pair(easing, tick_hz, |pair, habitus, kind| {
        let [x, y] = from(habitus.radius);
        pair.hear(ground, 1, falling(kind, x, y, velocity));
        let mut last = pair.drawn();
        for (frame, dt) in (1..).zip(frames) {
            let drawn = pair.frame(ground, dt);
            assert_clear(habitus, drawn, ground, frame);
            // The core puts a box nearer a face than a skin back a skin from it: no more of a rise than that.
            assert!(height(drawn) <= height(last) + SKIN + 1e-4, "frame {frame}: rose to {}", height(drawn));
            last = drawn;
        }
        assert_rests_at(last, top);
    });
}

const SECOND: [f32; 60] = [1.0 / 60.0; 60];

#[test]
fn a_fall_told_just_above_a_floor_comes_to_rest_on_it() {
    let from = |_| [5.0, NEAR_TOP + 0.1];
    comes_to_rest((EASING, TICK_HZ), &floors(0), from, [0.0, -6.0, 0.0], SECOND, NEAR_TOP);
}

/// The carry ends half a metre above the floor, and the table's pump takes the body on past it.
#[test]
fn a_fall_told_higher_than_its_carry_reaches_still_comes_to_rest_on_the_floor() {
    let from = |_| [5.0, NEAR_TOP + 1.7];
    comes_to_rest((EASING, TICK_HZ), &floors(0), from, [0.0, -6.0, 0.0], SECOND, NEAR_TOP);
}

/// A chunk is 8 m: its floor is where a height rounds into another chunk's numbers.
#[test]
fn a_fall_onto_a_floor_at_a_chunk_s_border_comes_to_rest_on_it() {
    let ground = flat(16);
    comes_to_rest((EASING, TICK_HZ), &ground, |_| [5.0, 8.1], [0.0, -6.0, 0.0], SECOND, 8.0);
    comes_to_rest((EASING, TICK_HZ), &flat(0), |_| [5.0, 8.5], [0.0, -30.0, 0.0], SECOND, 0.0);
}

/// A fall told below the top of a higher floor is on its way under it: the floor's face holds it off.
#[test]
fn a_fall_told_below_a_higher_floor_s_top_comes_to_rest_on_the_lower_one() {
    with_pair(EASING, TICK_HZ, |pair, habitus, kind| {
        let ground = floors(1);
        pair.walled = true;
        pair.hear(&ground, 1, falling(kind, EDGE_X - habitus.radius - 0.1, NEAR_TOP + 0.3, [4.0, -4.0, 0.0]));
        for _ in SECOND {
            pair.frame(&ground, 1.0 / 60.0);
        }
        assert_rests_at(pair.drawn(), NEAR_TOP);
    });
}

/// Four centimetres above a ledge and ten short of clearing it, a body falls while it has not come far enough
/// across: it lands on the ledge, and goes on from there to the floor below.
#[test]
fn a_fall_a_hair_short_of_clearing_a_ledge_does_not_cut_its_corner() {
    let from = |radius| [EDGE_X + radius - 0.1, NEAR_TOP + 0.04];
    let below = NEAR_TOP - 2.0 * VOXEL_METRES;
    comes_to_rest((SHIPPED_EASING, SHIPPED_TICK_HZ), &floors(-2), from, [4.0, -6.0, 0.0], SECOND, below);
}

/// A body drawn on a platform its actor has already fallen past goes down through it.
#[test]
fn a_platform_the_actor_has_passed_does_not_keep_its_body() {
    with_pair(SHIPPED_EASING, SHIPPED_TICK_HZ, |pair, _, kind| {
        let ground = Ground(vec![below(0.0), [[f32::MIN, 4.0], [9.5, 10.0]]]);
        pair.hear(&ground, 1, standing(kind, 4.29, 10.001));
        for _ in 0..42 {
            pair.frame(&ground, 1.0 / 60.0);
        }
        pair.hear(&ground, 22, falling(kind, 4.281, 3.841, [0.0, -16.8, 0.0]));
        for _ in SECOND {
            pair.frame(&ground, 1.0 / 60.0);
        }
        assert_rests_at(pair.drawn(), 0.0);
    });
}

/// A jump onto a block, told before it and then over it.
#[test]
fn a_jump_onto_a_block_rises_onto_it_and_rests_there() {
    with_pair(SHIPPED_EASING, SHIPPED_TICK_HZ, |pair, _, kind| {
        let ground = Ground(vec![below(0.0), [[6.0, f32::MAX], [0.0, 0.5]]]);
        pair.hear(&ground, 1, standing(kind, 5.0, 0.001));
        for _ in 0..30 {
            pair.frame(&ground, 1.0 / 60.0);
        }
        pair.hear(&ground, 16, falling(kind, 6.4, 0.801, [5.0, -4.0, 0.0]));
        let mut last = pair.drawn();
        for _ in SECOND {
            let drawn = pair.frame(&ground, 1.0 / 60.0);
            assert!(height(drawn) >= height(last) - 1e-4, "dropped to {}", height(drawn));
            last = drawn;
        }
        assert_rests_at(last, 0.5);
    });
}

/// A fall that flies into a wall goes down beside it: the body goes down at the actor's pace, not held by the wall.
#[test]
fn a_body_falling_against_a_thick_wall_goes_on_down_beside_it() {
    with_pair(SHIPPED_EASING, SHIPPED_TICK_HZ, |pair, habitus, kind| {
        let ground = Ground(vec![below(0.0), [[4.0, 6.0], [0.0, 10.0]]]);
        pair.walled = true;
        pair.hear(&ground, 1, falling(kind, 4.0 - habitus.radius - 0.01, 9.1, [5.0, -6.0, 0.0]));
        let mut last = pair.drawn();
        for _ in SECOND {
            let drawn = pair.frame(&ground, 1.0 / 60.0);
            assert!(height(drawn) <= height(last) + SKIN + 1e-4, "rose to {}", height(drawn));
            last = drawn;
        }
        // Half a second's fall from 6 m/s under the zombie's gravity, as the server's ticks take it: 6.2 m.
        assert!((height(last) - 2.9).abs() < 0.05, "at {}", height(last));
    });
}

/// One frame of a quarter second, then short ones: the body is in the ground at the end of none, and does not rise
/// back to the floor it came down to.
#[test]
fn a_long_frame_draws_no_falling_body_in_the_ground() {
    let shipped = (SHIPPED_EASING, SHIPPED_TICK_HZ);
    let frames = || std::iter::once(0.25).chain(SECOND);
    let from = |radius| [EDGE_X + radius - 1.0, NEAR_TOP + 0.1];
    comes_to_rest(shipped, &floors(0), from, [0.0, -6.0, 0.0], frames(), NEAR_TOP);
    let from = |radius| [EDGE_X + radius - 0.1, NEAR_TOP + 0.04];
    comes_to_rest(shipped, &floors(-2), from, [4.0, -6.0, 0.0], frames(), NEAR_TOP - 2.0 * VOXEL_METRES);
}

/// A jumper still drawn on the floor when its next word has it on the way down: its body waits for the fall to come to
/// it, and is not taken down through the floor meanwhile.
#[test]
fn a_body_below_its_falling_word_is_not_taken_through_the_floor() {
    with_pair(SHIPPED_EASING, SHIPPED_TICK_HZ, |pair, habitus, kind| {
        let ground = flat(0);
        pair.hear(&ground, 1, standing(kind, 5.0, 0.001));
        for _ in 0..36 {
            pair.frame(&ground, 1.0 / 60.0);
        }
        pair.hear(&ground, 19, falling(kind, 5.0, 0.241, [0.0, -6.4, 0.0]));
        let mut last = pair.drawn();
        for (frame, dt) in (1..).zip(SECOND) {
            let drawn = pair.frame(&ground, dt);
            assert_clear(habitus, drawn, &ground, frame);
            assert!(height(drawn) >= height(last) - 1e-4, "frame {frame}: dropped to {}", height(drawn));
            last = drawn;
        }
        assert_rests_at(last, 0.0);
        assert_clear(habitus, last, &ground, 60);
    });
}

/// A block placed under a body already falling bears it, with no further word.
#[test]
fn a_block_placed_under_a_falling_body_bears_it() {
    with_pair(EASING, TICK_HZ, |pair, habitus, kind| {
        let deep = flat(0);
        pair.hear(&deep, 1, falling(kind, 5.0, NEAR_TOP + 3.0, [0.0, -6.0, 0.0]));
        for _ in 0..3 {
            pair.frame(&deep, 1.0 / 60.0);
        }
        let under = layers_under(height(pair.drawn()) - 0.3);
        let placed = flat(under);
        for frame in 1..=60 {
            let drawn = pair.frame(&placed, 1.0 / 60.0);
            assert_clear(habitus, drawn, &placed, frame);
        }
        assert_rests_at(pair.drawn(), metres_up(under));
    });
}

/// A block placed into a falling body lets it no deeper than the voxel layer its feet are in, and the next word of
/// it standing on the block draws it there.
#[test]
fn a_body_a_block_is_placed_into_sinks_no_deeper_and_a_grounded_word_frees_it() {
    with_pair(EASING, TICK_HZ, |pair, habitus, kind| {
        let deep = flat(0);
        pair.hear(&deep, 1, falling(kind, 5.0, NEAR_TOP + 3.0, [0.0, -6.0, 0.0]));
        for _ in 0..3 {
            pair.frame(&deep, 1.0 / 60.0);
        }
        let feet = layers_under(height(pair.drawn()));
        let placed = flat(feet + 1);
        for frame in 1..=30 {
            let y = height(pair.frame(&placed, 1.0 / 60.0));
            assert!(y >= metres_up(feet), "frame {frame}: at {y}, in a layer it was not in");
        }
        let top = metres_up(feet + 1);
        pair.hear(&placed, 30, standing(kind, 5.0, top + 0.001));
        for _ in SECOND {
            pair.frame(&placed, 1.0 / 60.0);
        }
        assert_clear(habitus, pair.drawn(), &placed, 0);
        assert_rests_at(pair.drawn(), top);
    });
}

/// A word that ends a silence puts a falling body far off at once, where its age carries it, and not in the ground
/// there.
#[test]
fn a_falling_body_put_far_off_at_once_is_not_put_in_the_ground() {
    with_pair(EASING, TICK_HZ, |pair, habitus, kind| {
        let ground = floors(0);
        pair.hear(&ground, 1, standing(kind, 1.0, NEAR_TOP + 0.001));
        pair.follow(&ground, falling(kind, 5.0, NEAR_TOP + 0.1, [0.0, -6.0, 0.0]), 5, 65);
        let put = pair.drawn();
        assert!((put.offset[0] - 5.0).abs() < 0.01, "put at once: {}", put.offset[0]);
        assert_clear(habitus, put, &ground, 0);
        assert_rests_at(put, NEAR_TOP);
    });
}

/// On facets, a word that ends a silence puts a falling body far off at once, on the ground its age has brought it
/// down to: not at the height it was told at, over it.
#[test]
fn a_falling_body_put_far_off_on_facets_is_put_where_its_age_has_it_fall() {
    with_tables(|rigs, table, _, kind| {
        // Level ground at 8.36 voxels, 4.18 m: a quarter of a second's fall from 4.4 m at rest ends on it.
        let flat = FacetGround::around_camera(|_, _| 8.36);
        let mut remotes = eased(TICK_HZ);
        remotes.set_walk(Some(facets::Limit::FIFTY_DEGREES));
        receive_in(&mut remotes, rigs, table, &snapshot(1, &[standing(kind, 1.0, 4.181)]), Some(&flat));
        let told = [ToldActor { wire: falling(kind, 5.0, 4.4, [0.0; 3]), silent: 5 }];
        remotes.follow(rigs, table, &told, 65, OWN, Some(&flat));
        let put = table.position_of(entry(&remotes, 1).handle).expect("drawn");
        assert!((CAMERA.to(&put)[0] - (5.0 - CAMERA.offset[0])).abs() < 0.01, "put at once: {put:?}");
        assert!((height(put) - 4.18).abs() < 0.005, "put at {}, ground at 4.18", height(put));
    });
}

#[test]
fn a_walker_a_climber_and_a_flier_are_drawn_as_with_no_world() {
    for mode in [MorkMovementMode::Walk, MorkMovementMode::Climb, MorkMovementMode::Fly] {
        with_pair(EASING, TICK_HZ, |pair, _, kind| {
            let ground = floors(-1);
            let mut actor = falling(kind, EDGE_X - 0.1, NEAR_TOP + 0.1, [4.0, -6.0, 0.0]);
            actor.state.mode = mode;
            if mode == MorkMovementMode::Walk {
                // A walker on flat ground, clear of the edge, whose way the ground has no say in.
                actor = standing(kind, 1.0, NEAR_TOP + 0.001);
                actor.state.velocity = [2.0, 0.0, 0.0];
            }
            pair.hear(&ground, 1, actor);
            for _ in 0..30 {
                advance_over(&mut pair.over, pair.rigs, pair.held, 1.0 / 60.0, &ground);
                advance(&mut pair.free, pair.rigs, pair.none, 1.0 / 60.0);
                let drawn = pair.held.position_of(entry(&pair.over, 1).handle).expect("drawn");
                // The carry through the ground adds its parts up, which is the straight one to a rounding.
                assert!(metres_between(&drawn, &pair.as_free()) < 1e-4, "{mode:?}: {drawn:?}");
            }
        });
    }
}

/// Faceted terrain around `CAMERA`'s chunk for testing remote actors on slanted facets, cold
/// chunks, and ladders.
struct FacetGround {
    chunks: std::collections::BTreeMap<ChunkPos, facets::ChunkGround>,
    ladders: Vec<([i32; 3], Facing)>,
    walk: facets::Limit,
}

impl FacetGround {
    fn around_camera(height_voxels: impl Fn(f64, f64) -> f64) -> Self {
        use mork_core::movement::facets::{CELL_VOXELS, ChunkGround, NODES, NODES_A_SIDE};
        use mork_core::world::coords::EDGE;
        let base = ChunkPos::new(CAMERA.chunk[0], CAMERA.chunk[1], CAMERA.chunk[2]);
        let mut chunks = std::collections::BTreeMap::new();
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    let pos = ChunkPos::new(base.x + dx, base.y + dy, base.z + dz);
                    let mut nodes = [0_i16; NODES];
                    for ny in 0..NODES_A_SIDE {
                        for nz in 0..NODES_A_SIDE {
                            for nx in 0..NODES_A_SIDE {
                                let vx = f64::from(
                                    dx * i32::try_from(EDGE).expect("edge")
                                        + i32::try_from(nx * CELL_VOXELS).expect("cell"),
                                );
                                let vy = f64::from(
                                    dy * i32::try_from(EDGE).expect("edge")
                                        + i32::try_from(ny * CELL_VOXELS).expect("cell"),
                                );
                                let vz = f64::from(
                                    dz * i32::try_from(EDGE).expect("edge")
                                        + i32::try_from(nz * CELL_VOXELS).expect("cell"),
                                );
                                let depth = height_voxels(vx, vz) - vy;
                                #[allow(clippy::cast_possible_truncation)]
                                let q = (depth * 256.0).floor().clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16;
                                nodes[(ny * NODES_A_SIDE + nz) * NODES_A_SIDE + nx] = q;
                            }
                        }
                    }
                    chunks.insert(pos, ChunkGround::new(nodes));
                }
            }
        }
        Self { chunks, ladders: Vec::new(), walk: facets::Limit::FIFTY_DEGREES }
    }
}

impl Solids for FacetGround {
    fn solid(&self, _: [i32; 3]) -> bool {
        // Deliberately false everywhere to prove faceted remotes never fall back to cube `Solids`.
        false
    }
}

impl Ladders for FacetGround {
    fn ladder(&self, voxel: [i32; 3]) -> Option<Facing> {
        self.ladders.iter().find(|(at, _)| *at == voxel).map(|&(_, facing)| facing)
    }
}

impl facets::Ground for FacetGround {
    fn chunk(&self, at: ChunkPos) -> Option<&facets::ChunkGround> {
        self.chunks.get(&at)
    }
}

impl RemoteTerrain for FacetGround {
    fn walk_limit(&self) -> Option<facets::Limit> {
        Some(self.walk)
    }
}

/// A falling remote on a slanted facet is drawn on the slope under where it has come to (not on a 0.5 m
/// cube plane), holds cleanly above a cold faceted chunk, and allocates nothing per frame.
#[test]
fn falling_remote_on_faceted_slope_lands_on_facet_height_holds_above_cold_chunk_and_allocates_nothing() {
    use mork_test_support::{thread_allocations, thread_live_bytes};

    with_tables(|rigs, table, _, kind| {
        // A slope that falls toward +x, under a body that moves along it as it falls, so that the ground it lands on
        // is lower than the ground under where it was told.
        let ground = FacetGround::around_camera(|vx, _| 8.36 - 0.5 * (vx - 8.0));
        let shared = crate::tests_support::base_shared();
        let habitus = *shared.actors().habitus_table().of(kind).expect("a falling kind");
        let mut remotes = eased(TICK_HZ);
        remotes.set_walk(Some(facets::Limit::FIFTY_DEGREES));

        let actor = falling(kind, 4.0, 4.9, [1.0, -6.0, 0.0]);
        let told = [ToldActor { wire: actor, silent: 0 }];
        let (allocs_before, live_before) = (thread_allocations(), thread_live_bytes());
        remotes.follow(rigs, table, &told, 1, OWN, Some(&ground));
        let mut drawn = actor.state.position;
        for frame in 0..40 {
            advance_over(&mut remotes, rigs, table, 1.0 / 60.0, &ground);
            drawn = rendered_position(table, entry(&remotes, 1).handle);
            let under = drawn_ground_height(&ground, &habitus, drawn);
            assert!(height(drawn) >= under - 0.005, "frame {frame}: drawn at {} under {under}", height(drawn));
        }
        assert_eq!(thread_allocations(), allocs_before, "faceted follow/advance allocates nothing");
        assert_eq!(thread_live_bytes(), live_before, "faceted follow/advance grows no heap");

        let under = drawn_ground_height(&ground, &habitus, drawn);
        let told_under = drawn_ground_height(&ground, &habitus, actor.state.position);
        assert!(drawn.offset[0] > 4.4 && under < told_under - 0.2, "moved along the slope: {}", drawn.offset[0]);
        assert!((height(drawn) - under).abs() < 0.005, "feet drawn at {} on ground at {under}", height(drawn));

        // On level ground at 8.36 voxels the landing's height is known without asking the ground: 4.18 m.
        let flat = FacetGround::around_camera(|_, _| 8.36);
        let mut level = eased(TICK_HZ);
        level.set_walk(Some(facets::Limit::FIFTY_DEGREES));
        receive_in(&mut level, rigs, table, &snapshot(1, &[falling(kind, 4.0, 4.53, [0.0, -6.0, 0.0])]), Some(&flat));
        for _ in 0..40 {
            advance_over(&mut level, rigs, table, 1.0 / 60.0, &flat);
        }
        let landed = height(rendered_position(table, entry(&level, 1).handle));
        assert!((landed - 4.18).abs() < 0.005, "feet drawn at {landed} on ground at 4.18");

        // Cold faceted chunk below: `ChunkGround` missing -> falling remote stops above cold chunk
        // rather than falling through `Solids::solid == false`.
        let mut cold = FacetGround::around_camera(|_, _| 2.0);
        cold.chunks.remove(&ChunkPos::new(CAMERA.chunk[0], CAMERA.chunk[1], CAMERA.chunk[2]));
        let actor_cold = falling(kind, 4.0, 4.0, [0.0, -6.0, 0.0]);
        receive_in(&mut remotes, rigs, table, &snapshot(2, &[actor_cold]), Some(&cold));
        for _ in 0..10 {
            advance_over(&mut remotes, rigs, table, 1.0 / 60.0, &cold);
        }
        let stopped = height(entry(&remotes, 1).fall.at);
        assert!((stopped - 4.0).abs() < 0.01, "cold faceted chunk stops fall cleanly, got {stopped}");
    });
}

/// A body is drawn down onto a slope its world walks up, and left where it is told over a steeper one.
#[test]
fn a_standing_remote_follows_only_a_slope_its_world_walks_up() {
    with_tables(|rigs, table, _, kind| {
        // 40 degrees, rising toward +x.
        let slope = |vx: f64, _| 8.0 + 0.839 * (vx - 8.0);
        let shared = crate::tests_support::base_shared();
        let habitus = *shared.actors().habitus_table().of(kind).expect("a kind");
        // Told standing with its uphill edge on the slope, as a step leaves a body.
        let told = 4.0 + 0.839 * habitus.radius;
        let drawn = [facets::Limit::FIFTY_DEGREES, facets::Limit::new(21_846).expect("30 degrees")].map(|walk| {
            let ground = FacetGround { walk, ..FacetGround::around_camera(slope) };
            let mut remotes = eased(TICK_HZ);
            receive_in(&mut remotes, rigs, table, &snapshot(1, &[standing(kind, 4.0, told)]), Some(&ground));
            for _ in 0..40 {
                advance_over(&mut remotes, rigs, table, 1.0 / 60.0, &ground);
            }
            height(rendered_position(table, entry(&remotes, 1).handle))
        });
        assert!(drawn[0] < told - 0.15, "lowered to the slope under its middle: {drawn:?}");
        assert!((drawn[1] - told).abs() < 0.01, "left where it is told: {drawn:?}");
    });
}

/// On the steepest slope a world may name, the search for the ground under a walker of the content's greatest box fits
/// its cells wherever in them that ground is.
#[test]
fn a_remote_of_the_greatest_box_finds_its_ground_on_the_steepest_slope() {
    use mork_core::content::MAX_BODY_METRES;

    let steepest = facets::Limit::new(facets::Limit::MOST_SQUARED_TANGENT).expect("the steepest");
    let shared = crate::tests_support::base_shared();
    let table = shared.actors().habitus_table();
    let giant = MorkHabitus { radius: MAX_BODY_METRES / 2.0, height: MAX_BODY_METRES, ..*table.player() };
    let mut cells = facets::Cells::new(steepest);
    // Level ground a sixteenth of a voxel higher each time, over a cell, under a box that lies across three cells
    // each way.
    for i in 0..64_u8 {
        let height_voxels = 8.0 + f64::from(i) / 16.0;
        let ground = FacetGround { walk: steepest, ..FacetGround::around_camera(move |_, _| height_voxels) };
        #[allow(clippy::cast_possible_truncation)]
        let stood = MorkPosition { chunk: CAMERA.chunk, offset: [3.0, height_voxels as f32 * VOXEL_METRES, 3.0] };
        // The frame's step is long, so that the search goes as far as it ever does.
        let found =
            probe_faceted_walker(&mut cells, &giant, &ground, stood, stood, MAX_TOLD_ANCHOR_M, Some((stood, 2.0)));
        assert!(found.is_some(), "ground {height_voxels} voxels up");
    }
}

/// On faceted terrain `teleported` allows a 2-voxel step rise (`<= 2 * VOXEL_METRES`) and sideways
/// slide speed up to `terminal_speed / 2.0`, while non-faceted keeps `step_height`/`highest_speed`.
#[test]
fn faceted_teleported_allows_two_voxel_step_and_slide_speed_and_rejects_beyond() {
    let shared = crate::tests_support::base_shared();
    let table = shared.actors().habitus_table();
    let habitus = table.player();
    let base_pos = MorkPosition { chunk: [0, 0, 0], offset: [2.0, 2.0, 2.0] };
    let from = ActorState { position: base_pos, grounded: true, ..ActorState::default() };

    // A 0.95 m grounded rise in 1 tick exceeds 0.5 m `step_height` on cubes, but fits 2 voxels on facets.
    let rise_ok = ActorState { position: base_pos.moved([0.0, 0.95, 0.0]).expect("moved"), grounded: true, ..from };
    assert!(teleported(habitus, &from, &rise_ok, 0.05, 1, false), "cube mode rejects > step_height rise");
    assert!(!teleported(habitus, &from, &rise_ok, 0.05, 1, true), "faceted mode allows 2-voxel step rise");

    let rise_too_high =
        ActorState { position: base_pos.moved([0.0, 1.15, 0.0]).expect("moved"), grounded: true, ..from };
    assert!(teleported(habitus, &from, &rise_too_high, 0.05, 1, true), "faceted mode rejects > 2-voxel rise");

    // Sideways slide at `0.45 * terminal_speed` exceeds `highest_speed`, fits `terminal_speed / 2.0`.
    let dt = 0.1_f32;
    let slide_dx = habitus.terminal_speed * 0.45 * dt;
    let slid = ActorState { position: base_pos.moved([slide_dx, 0.0, 0.0]).expect("moved"), grounded: false, ..from };
    assert!(teleported(habitus, &from, &slid, dt, 1, false), "cube mode rejects slide faster than highest_speed");
    assert!(!teleported(habitus, &from, &slid, dt, 1, true), "faceted mode allows slide up to terminal_speed/2");

    let too_fast = ActorState {
        position: base_pos.moved([habitus.terminal_speed * 0.6 * dt, 0.0, 0.0]).expect("moved"),
        grounded: false,
        ..from
    };
    assert!(teleported(habitus, &from, &too_fast, dt, 1, true), "faceted mode rejects > terminal_speed/2");
}

/// A climbing remote actor on faceted terrain reads its ladder through `facets::ladder_seen` and
/// turns its body to face the ladder wall. The rung stands beside its feet, not under them, about as far off as its
/// reach goes: a few of the wire's steps nearer it is held, and a few farther it is not.
#[test]
fn climbing_remote_on_faceted_terrain_faces_its_ladder() {
    with_tables(|rigs, table, _, kind| {
        let shared = crate::tests_support::base_shared();
        let habitus = *shared.actors().habitus_table().of(kind).expect("a climbing kind");
        let part = habitus.climbing().expect("it climbs");
        let body = facets::BodyBox::new(habitus.radius, habitus.height);
        #[allow(clippy::cast_possible_truncation)] // a reach of a metre or two
        let reach = (f64::from(part.reach) * f64::from(facets::METRE)).ceil() as i32;

        let mut ground = FacetGround::around_camera(|_, _| 0.0);
        let [vx, vy, vz] = CAMERA.voxel();
        let facing = Facing::all().nth(1).expect("+x facing");
        for row in vy..vy + 4 {
            ground.ladders.push(([vx + 3, row, vz], facing));
        }
        let feet = facets::feet_of(&CAMERA);
        // The feet's x from which the box's side and its reach end at the rung's own side.
        let edge = feet[0] + 3 * facets::VOXEL - body.radius - reach;
        // Half a millimetre: a few of the wire's steps.
        let step = facets::METRE / 2000;
        for (tick, (x, seen)) in [(edge + step, Some(facing)), (edge - step, None)].into_iter().enumerate() {
            let mut remotes = eased(TICK_HZ);
            remotes.set_walk(Some(facets::Limit::FIFTY_DEGREES));
            let mut climber = standing(kind, CAMERA.offset[0], CAMERA.offset[1]);
            climber.state.position = facets::position_of(CAMERA.chunk, [x, feet[1], feet[2]]);
            climber.state.mode = MorkMovementMode::Climb;
            climber.state.grounded = false;
            receive_in(&mut remotes, rigs, table, &snapshot(tick as u64 + 1, &[climber]), Some(&ground));
            assert_eq!(entry(&remotes, 1).ladder, seen, "at {} units from the reach's edge", x - edge);
        }
    });
}

/// Exact drawn ground height (in metres relative to `CAMERA.chunk`) directly under `at`'s
/// horizontal footprint (`habitus.radius`), swept downward from open air above on `ground`.
fn drawn_ground_height(ground: &FacetGround, habitus: &MorkHabitus, at: MorkPosition) -> f32 {
    let mut cells = facets::Cells::new(facets::Limit::FIFTY_DEGREES);
    let feet = facets::feet_of(&at);
    let body = facets::BodyBox::new(habitus.radius, habitus.height);
    let top_y = feet[1] + 6 * facets::VOXEL;
    let bot_y = feet[1] - 6 * facets::VOXEL;
    let bounds = facets::Aabb {
        low: [feet[0] - body.radius, bot_y, feet[2] - body.radius],
        high: [feet[0] + body.radius, top_y + body.height, feet[2] + body.radius],
    };
    let origin = ChunkPos::new(at.chunk[0], at.chunk[1], at.chunk[2]);
    cells.gather(ground, origin, &bounds).expect("slope probe fits in cells");
    let start = body.at([feet[0], top_y, feet[2]]);
    assert!(!cells.overlaps(&start), "probe start above slope must be clear");
    let drop = cells.sweep(&start, facets::Axis::Y, bot_y - top_y);
    assert!(drop.met.is_some(), "slope probe must hit ground under {at:?}");
    let hit = facets::position_of(at.chunk, [feet[0], top_y + drop.moved, feet[2]]);
    height(hit)
}

/// Rendered position of `handle` from `table`'s last pumped `placements()` row.
fn rendered_position(table: &Table<'_>, handle: MorkActorHandle) -> MorkPosition {
    let row = table.row_handles().iter().position(|&h| h == handle).expect("actor has a pumped placement row");
    CAMERA.moved(table.placements()[row].offset).expect("rendered position valid")
}

struct SlopeWalkCase {
    label: &'static str,
    start_xz: [f32; 2],
    yaw: u16,
    vel_xz: [f32; 2],
    base_vox_y: f64,
    grad_xz: [f64; 2],
}

fn run_slope_walk_case(
    case: &SlopeWalkCase,
    kind: u8,
    walk_habitus: &MorkHabitus,
    rigs: &Rigs<'_>,
    table: &mut Table<'_>,
    free_table: &mut Table<'_>,
) -> f32 {
    use mork_core::movement::{FULL_INPUT, MoveInput};
    use mork_test_support::{thread_allocations, thread_live_bytes};

    let hz = SHIPPED_TICK_HZ;
    let fps = 60_u16;
    let dt = 1.0 / f32::from(fps);
    let word_gap_ticks = hz / 2; // 2 words/s = every 15 ticks at 30 Hz
    let total_ticks = 90_u32; // 3.0 s = 9 m along the 30-degree slope
    let reach = facets::Reach::of(walk_habitus, hz, facets::Limit::FIFTY_DEGREES);

    let [start_x, start_z] = case.start_xz;
    let [vx0, vz0] = case.vel_xz;
    let [gx, gz] = case.grad_xz;
    let ox = f64::from(start_x / VOXEL_METRES);
    let oz = f64::from(start_z / VOXEL_METRES);
    let base_vox_y = case.base_vox_y;
    let height_vox = move |vx: f64, vz: f64| base_vox_y + gx * (vx - ox) + gz * (vz - oz);
    let ground = FacetGround::around_camera(height_vox);
    let mut sim_cells = facets::Cells::new(facets::Limit::FIFTY_DEGREES);
    #[allow(clippy::cast_possible_truncation)]
    let approx_y = (base_vox_y as f32) * VOXEL_METRES;
    let start_probe = MorkPosition { chunk: CAMERA.chunk, offset: [start_x, approx_y, start_z] };
    let start_y = drawn_ground_height(&ground, walk_habitus, start_probe);
    let mut state = ActorState {
        position: MorkPosition { chunk: CAMERA.chunk, offset: [start_x, start_y, start_z] },
        velocity: [vx0, 0.0, vz0],
        grounded: true,
        ..ActorState::default()
    };
    let input = MoveInput { forward: FULL_INPUT, yaw: case.yaw, ..MoveInput::neutral() };
    let mut ticks = Vec::with_capacity(total_ticks as usize + 1);
    ticks.push(state);
    for _ in 0..total_ticks {
        state = facets::step(&mut sim_cells, &reach, &state, input, &ground, &mut ());
        assert!(state.grounded, "{}: sim zombie must stay grounded on 30-degree slope", case.label);
        ticks.push(state);
    }

    let mut remotes = eased_with(SHIPPED_EASING, hz);
    remotes.set_walk(Some(facets::Limit::FIFTY_DEGREES));
    let mut straight = eased_with(SHIPPED_EASING, hz);
    straight.set_walk(Some(facets::Limit::FIFTY_DEGREES));

    let first = ActorWire { id: 1, incarnation: 1, kind, state: ticks[0], ..ActorWire::default() };
    remotes.follow(rigs, table, &[ToldActor { wire: first, silent: 0 }], 1, OWN, Some(&ground));
    straight.follow(rigs, free_table, &[ToldActor { wire: first, silent: 0 }], 1, OWN, None::<&FacetGround>);

    let (allocs_before, live_before) = (thread_allocations(), thread_live_bytes());
    let mut worst_m = 0.0_f32;
    let mut last_tick_heard = 0_u32;
    for frame in 1..=(total_ticks * u32::from(fps) / hz) {
        let tick = frame * hz / u32::from(fps);
        if tick > last_tick_heard && tick.is_multiple_of(word_gap_ticks) {
            last_tick_heard = tick;
            let wire = ActorWire { id: 1, incarnation: 1, kind, state: ticks[tick as usize], ..ActorWire::default() };
            let told = [ToldActor { wire, silent: 0 }];
            remotes.follow(rigs, table, &told, u64::from(tick) + 1, OWN, Some(&ground));
            straight.follow(rigs, free_table, &told, u64::from(tick) + 1, OWN, None::<&FacetGround>);
        }
        advance_over(&mut remotes, rigs, table, dt, &ground);
        advance(&mut straight, rigs, free_table, dt);

        let handle = entry(&remotes, 1).handle;
        let carried = table.position_of(handle).expect("carried");
        let baseline = free_table.position_of(entry(&straight, 1).handle).expect("straight");
        // The slope takes nothing off its way across, and its body is carried up and down the slope itself: the
        // correction of its drawn height has nothing of the slope's to add.
        let [off_x, _, off_z] = baseline.to(&carried);
        assert!(off_x.hypot(off_z) < 1e-4, "{} frame {frame}: {off_x}, {off_z} m off its way across", case.label);
        let off_y = height(carried) - drawn_ground_height(&ground, walk_habitus, carried);
        assert!(off_y.abs() < 1e-3, "{} frame {frame}: its body is carried {off_y} m off the slope", case.label);

        let rendered = rendered_position(table, handle);
        let [rel_x, _, rel_z] = MorkPosition { chunk: CAMERA.chunk, offset: [0.0; 3] }.to(&rendered);
        #[allow(clippy::cast_possible_truncation)]
        let plane_y = (height_vox(f64::from(rel_x / VOXEL_METRES), f64::from(rel_z / VOXEL_METRES))
            * f64::from(VOXEL_METRES)) as f32;
        worst_m = worst_m.max((height(rendered) - plane_y).abs());
    }
    assert_eq!(thread_allocations(), allocs_before, "{}: faceted walk allocates nothing per frame", case.label);
    assert_eq!(thread_live_bytes(), live_before, "{}: faceted walk grows no heap", case.label);
    eprintln!("{} 30deg @ 3 m/s, 2 words/s: worst middle-to-plane distance = {:.2} cm", case.label, worst_m * 100.0);

    remotes.follow(rigs, table, &[], u64::from(total_ticks) + 2, OWN, Some(&ground));
    straight.follow(rigs, free_table, &[], u64::from(total_ticks) + 2, OWN, None::<&FacetGround>);
    worst_m
}

/// Disproval bound (brief): a walking zombie's rendered middle stays within 5 cm (`0.05 m`) of the
/// laid-out analytical 30-degree slope plane at every 60 Hz frame at 3 m/s with 2 words/s (every
/// 15 ticks at 30 Hz), straight uphill, straight downhill, and at a 45-degree slant, while its body
/// is carried across as on the flat and up and down with the slope, un-lowered, and zero heap
/// allocations happen per frame.
#[test]
fn walking_zombie_feet_stay_within_5cm_of_30_degree_slope_at_3_mps_and_2_words_per_s() {
    const LIMIT_M: f32 = 0.05;
    let shared = crate::tests_support::base_shared();
    let kind = shared.actors().kind_number("mork.bestiary:zombie_1").expect("zombie");
    let base_habitus = *shared.actors().habitus_table().of(kind).expect("zombie habitus");
    let walk_habitus = MorkHabitus { walk_speed: 3.0, ..base_habitus };
    let tan30 = 30.0_f64.to_radians().tan();
    let inv_sqrt2 = std::f64::consts::FRAC_1_SQRT_2;

    let cases = [
        SlopeWalkCase {
            label: "uphill",
            start_xz: [1.0, 4.0],
            yaw: 16384,
            vel_xz: [3.0, 0.0],
            base_vox_y: 2.0,
            grad_xz: [tan30, 0.0],
        },
        SlopeWalkCase {
            label: "downhill",
            start_xz: [1.0, 4.0],
            yaw: 16384,
            vel_xz: [3.0, 0.0],
            base_vox_y: 14.0,
            grad_xz: [-tan30, 0.0],
        },
        SlopeWalkCase {
            label: "diagonal uphill 45",
            start_xz: [1.0, 1.0],
            yaw: 8192,
            vel_xz: [2.121_320_3, 2.121_320_3],
            base_vox_y: 2.0,
            grad_xz: [tan30 * inv_sqrt2, tan30 * inv_sqrt2],
        },
        SlopeWalkCase {
            label: "diagonal downhill 45",
            start_xz: [1.0, 1.0],
            yaw: 8192,
            vel_xz: [2.121_320_3, 2.121_320_3],
            base_vox_y: 14.0,
            grad_xz: [-tan30 * inv_sqrt2, -tan30 * inv_sqrt2],
        },
        SlopeWalkCase {
            label: "slant 45 across",
            start_xz: [1.0, 1.0],
            yaw: 8192,
            vel_xz: [2.121_320_3, 2.121_320_3],
            base_vox_y: 2.0,
            grad_xz: [tan30, 0.0],
        },
    ];

    with_tables(|rigs, table, free_table, _| {
        let mut worst_overall = 0.0_f32;
        for case in &cases {
            let worst_m = run_slope_walk_case(case, kind, &walk_habitus, rigs, table, free_table);
            worst_overall = worst_overall.max(worst_m);
        }
        assert!(
            worst_overall <= LIMIT_M,
            "walking zombie rendered middle was {:.2} cm off the 30-degree slope plane (limit {:.1} cm)",
            worst_overall * 100.0,
            LIMIT_M * 100.0,
        );
    });
}

/// Centre-of-body lowering applies only on continuous walkable slanted natural facets: standing on
/// a roof (`Face::Cube`) or a dug pit rim (`Face::Cut`) leaves the figure un-lowered.
#[test]
fn faceted_slope_lowering_spares_roofs_and_pit_rims() {
    use mork_core::movement::facets::Mark;

    let shared = crate::tests_support::base_shared();
    let kind = shared.actors().kind_number("mork.bestiary:zombie_1").expect("zombie");
    let habitus = *shared.actors().habitus_table().of(kind).expect("zombie habitus");
    let dt = 1.0 / 60.0;
    let base_chunk = ChunkPos::new(CAMERA.chunk[0], CAMERA.chunk[1], CAMERA.chunk[2]);
    let tan30 = 30.0_f64.to_radians().tan();

    with_tables(|rigs, table, _, _| {
        // 1. Roof (`Mark::Whole`) above a 30-degree slope: standing on the roof does NOT sink into the slope.
        let mut roof_ground = FacetGround::around_camera(|vx, _| 4.0 + (vx - 6.0) * tan30);
        let rcg = roof_ground.chunks.get_mut(&base_chunk).expect("base chunk");
        for vx in 6..=10 {
            for vz in 6..=10 {
                rcg.set_mark([vx, 6, vz], Some(Mark::Whole)); // top at y = 3.5 m
            }
        }
        let mut remotes = eased_with(SHIPPED_EASING, SHIPPED_TICK_HZ);
        remotes.set_walk(Some(facets::Limit::FIFTY_DEGREES));
        let on_roof = standing(kind, 4.0, 3.5);
        remotes.follow(rigs, table, &[ToldActor { wire: on_roof, silent: 0 }], 1, OWN, Some(&roof_ground));
        for _ in 0..15 {
            advance_over(&mut remotes, rigs, table, dt, &roof_ground);
        }
        let roof_y = height(rendered_position(table, entry(&remotes, 1).handle));
        assert!((roof_y - 3.5).abs() < 0.005, "actor on roof must stay at 3.5 m, got {roof_y}");

        // 2. Dug pit rim on a 30-degree slope: uphill edge on natural slope, centre over dug pit -> no lowering.
        let mut rim_ground = FacetGround::around_camera(|vx, _| 6.0 + (vx - 8.0) * tan30);
        let pcg = rim_ground.chunks.get_mut(&base_chunk).expect("base chunk");
        for vx in 5..=7 {
            for vz in 5..=10 {
                pcg.set_mark([vx, 5, vz], Some(Mark::Nothing));
                pcg.set_mark([vx, 6, vz], Some(Mark::Nothing));
            }
        }
        let rim_x = 3.85_f32;
        let rim_box_y =
            drawn_ground_height(&rim_ground, &habitus, MorkPosition { chunk: CAMERA.chunk, offset: [rim_x, 3.0, 4.0] });
        let on_rim = standing(kind, rim_x, rim_box_y);
        remotes.follow(rigs, table, &[], 2, OWN, Some(&rim_ground));
        remotes.follow(rigs, table, &[ToldActor { wire: on_rim, silent: 0 }], 3, OWN, Some(&rim_ground));
        for _ in 0..15 {
            advance_over(&mut remotes, rigs, table, dt, &rim_ground);
        }
        let rim_rendered_y = height(rendered_position(table, entry(&remotes, 1).handle));
        assert!(
            (rim_rendered_y - rim_box_y).abs() < 0.005,
            "actor on pit rim must stay at box height {rim_box_y}, got {rim_rendered_y}",
        );
    });
}

/// Landing on and jumping off a 30-degree slope eases centre lowering over ~0.1 s without jerking,
/// and the own first-person camera/row stays bit-for-bit untouched.
#[test]
fn faceted_slope_lowering_eases_landing_takeoff_and_spares_first_person() {
    let shared = crate::tests_support::base_shared();
    let kind = shared.actors().kind_number("mork.bestiary:zombie_1").expect("zombie");
    let habitus = *shared.actors().habitus_table().of(kind).expect("zombie habitus");
    let dt = 1.0 / 60.0;
    let tan30 = 30.0_f64.to_radians().tan();

    with_tables(|rigs, table, free_table, doll_kind| {
        let slope = FacetGround::around_camera(|vx, _| 6.0 + (vx - 8.0) * tan30);
        let box_y =
            drawn_ground_height(&slope, &habitus, MorkPosition { chunk: CAMERA.chunk, offset: [4.0, 3.0, 4.0] });
        let plane_y = 3.0_f32;
        let mut remotes = eased_with(SHIPPED_EASING, SHIPPED_TICK_HZ);
        remotes.set_walk(Some(facets::Limit::FIFTY_DEGREES));

        // Spawn airborne just above the slope so it lands via `carry_fallen_faceted` with slope_drop == 0.
        let air = falling(kind, 4.0, box_y + 0.02, [0.0, -1.0, 0.0]);
        remotes.follow(rigs, table, &[ToldActor { wire: air, silent: 0 }], 1, OWN, Some(&slope));
        for _ in 0..4 {
            advance_over(&mut remotes, rigs, table, dt, &slope);
        }
        let before_land = height(rendered_position(table, entry(&remotes, 1).handle));
        assert!((before_land - box_y).abs() < 0.02, "airborne landing stops at box_y {box_y}, got {before_land}");

        // Server now tells grounded on the 30-degree slope -> lowering eases in gradually, not in one frame.
        let landed = standing(kind, 4.0, box_y);
        remotes.follow(rigs, table, &[ToldActor { wire: landed, silent: 0 }], 2, OWN, Some(&slope));
        advance_over(&mut remotes, rigs, table, dt, &slope);
        let drop_f1 = box_y - height(rendered_position(table, entry(&remotes, 1).handle));
        assert!(
            drop_f1 > 0.01 && drop_f1 < 0.06,
            "landing frame 1 eases in smoothly (1..6 cm), dropped {:.2} cm",
            drop_f1 * 100.0,
        );
        for _ in 1..6 {
            advance_over(&mut remotes, rigs, table, dt, &slope);
        }
        let drop_100ms = box_y - height(rendered_position(table, entry(&remotes, 1).handle));
        assert!(
            drop_100ms > 0.10 && drop_100ms < 0.17,
            "landing at 0.10 s is partway through ~20 cm drop, got {:.2} cm",
            drop_100ms * 100.0,
        );
        for _ in 6..30 {
            advance_over(&mut remotes, rigs, table, dt, &slope);
        }
        let settled = height(rendered_position(table, entry(&remotes, 1).handle));
        assert!((settled - plane_y).abs() < 0.02, "settled after landing onto slope plane {plane_y}, got {settled}");

        // Jump off the 30-degree slope (`grounded = false`, vy = 0): lowering eases out smoothly, no jump.
        let takeoff = falling(kind, 4.0, box_y, [0.0, 0.0, 0.0]);
        remotes.follow(rigs, table, &[ToldActor { wire: takeoff, silent: 0 }], 3, OWN, Some(&slope));
        let mut prev_y = settled;
        let mut max_jump_step = 0.0_f32;
        for _ in 0..12 {
            advance_over(&mut remotes, rigs, table, dt, &slope);
            let cur_y = height(rendered_position(table, entry(&remotes, 1).handle));
            max_jump_step = max_jump_step.max((cur_y - prev_y).abs());
            prev_y = cur_y;
        }
        assert!(
            max_jump_step < 0.06,
            "takeoff eases slope drop out smoothly without jerk, max step = {:.2} cm",
            max_jump_step * 100.0,
        );
        assert!(
            entry(&remotes, 1).slope_drop < 0.04,
            "slope drop eases out after takeoff (0.20 s), left = {:.2} cm",
            entry(&remotes, 1).slope_drop * 100.0,
        );

        // Own first-person camera/row on a 30-degree slope stays untouched compared to non-faceted.
        remotes.follow(rigs, table, &[], 4, OWN, Some(&slope));
        let mut plain = eased_with(SHIPPED_EASING, SHIPPED_TICK_HZ);
        let mut own_wire = standing(doll_kind, 4.0, box_y);
        own_wire.id = OWN;
        let bytes = snapshot(5, &[own_wire]);
        receive_in(&mut remotes, rigs, table, &bytes, Some(&slope));
        receive_in(&mut plain, rigs, free_table, &bytes, None::<&FacetGround>);
        let eye_pos = own_wire.state.position.moved([0.0, habitus.eye_height, 0.0]).expect("eye");
        let fp_eye = MorkFirstPersonEye { position: eye_pos, yaw: 0.0, pitch: 0.0 };
        let own_a = remotes.own().expect("own a");
        let own_b = plain.own().expect("own b");
        remotes.advance(table, dt, true, Some(&slope));
        table.pump(rigs, dt, CAMERA, Some(FirstPerson { actor: own_a, eye: fp_eye })).expect("pump a");
        plain.advance(free_table, dt, true, None::<&FacetGround>);
        free_table.pump(rigs, dt, CAMERA, Some(FirstPerson { actor: own_b, eye: fp_eye })).expect("pump b");
        assert_eq!(
            table.placements()[0].offset,
            free_table.placements()[0].offset,
            "own first-person placement must stay bit-for-bit untouched on faceted slopes",
        );
    });
}

type NoLeapsHook<'a> = &'a mut dyn FnMut(u32, &mut FacetGround, f32, bool);

struct NoLeapsRun<'a> {
    label: &'static str,
    kind: u8,
    words: &'a [(u32, ActorState)],
    total_frames: u32,
}

fn run_no_leaps_course(
    run: &NoLeapsRun<'_>,
    rigs: &Rigs<'_>,
    table: &mut Table<'_>,
    ground: &mut FacetGround,
    mut on_frame: Option<NoLeapsHook<'_>>,
) -> f32 {
    let dt = 1.0 / 60.0;
    let mut remotes = eased_with(SHIPPED_EASING, SHIPPED_TICK_HZ);
    remotes.set_walk(Some(facets::Limit::FIFTY_DEGREES));
    let mut next_word = 0_usize;
    let first = ActorWire { id: 1, incarnation: 1, kind: run.kind, state: run.words[0].1, ..ActorWire::default() };
    remotes.follow(rigs, table, &[ToldActor { wire: first, silent: 0 }], 1, OWN, Some(&*ground));
    next_word += 1;
    advance_over(&mut remotes, rigs, table, dt, &*ground);
    let mut prev_y = height(rendered_position(table, entry(&remotes, 1).handle));
    let mut worst_here = 0.0_f32;
    for frame in 1..=run.total_frames {
        while next_word < run.words.len() && run.words[next_word].0 == frame {
            let wire = ActorWire {
                id: 1,
                incarnation: 1,
                kind: run.kind,
                state: run.words[next_word].1,
                ..ActorWire::default()
            };
            let tick = u64::from(frame / 2) + 2;
            remotes.follow(rigs, table, &[ToldActor { wire, silent: 0 }], tick, OWN, Some(&*ground));
            next_word += 1;
        }
        advance_over(&mut remotes, rigs, table, dt, &*ground);
        let cur_y = height(rendered_position(table, entry(&remotes, 1).handle));
        let is_told_fall = airborne(&entry(&remotes, 1).told);
        if !is_told_fall {
            worst_here = worst_here.max((cur_y - prev_y).abs());
        }
        if let Some(cb) = on_frame.as_mut() {
            cb(frame, ground, cur_y, is_told_fall);
        }
        prev_y = cur_y;
    }
    eprintln!("no-leaps course [{}]: worst single-frame grounded move = {:.2} cm", run.label, worst_here * 100.0);
    remotes.follow(rigs, table, &[], u64::from(run.total_frames) + 10, OWN, Some(&*ground));
    worst_here
}

fn doorstep_worst(kind: u8, rigs: &Rigs<'_>, table: &mut Table<'_>) -> f32 {
    use mork_core::movement::facets::Mark;

    let base_chunk = ChunkPos::new(CAMERA.chunk[0], CAMERA.chunk[1], CAMERA.chunk[2]);
    let mut doorstep = FacetGround::around_camera(|_, _| 5.0);
    let dcg = doorstep.chunks.get_mut(&base_chunk).expect("base chunk");
    for vx in 7..=12 {
        for vz in 5..=11 {
            dcg.set_mark([vx, 5, vz], Some(Mark::Whole));
        }
    }
    let walk = |x: f32, y: f32| ActorState {
        position: MorkPosition { chunk: CAMERA.chunk, offset: [x, y, 4.0] },
        velocity: [3.0, 0.0, 0.0],
        grounded: true,
        ..ActorState::default()
    };
    let words = [(0, walk(2.8, 2.5)), (16, walk(3.6, 3.0)), (46, walk(5.1, 3.0))];
    run_no_leaps_course(
        &NoLeapsRun { label: "doorstep", kind, words: &words, total_frames: 60 },
        rigs,
        table,
        &mut doorstep,
        None,
    )
}

fn cliff_edge_worst(kind: u8, habitus: &MorkHabitus, rigs: &Rigs<'_>, table: &mut Table<'_>) -> f32 {
    use mork_core::movement::facets::Mark;

    let base_chunk = ChunkPos::new(CAMERA.chunk[0], CAMERA.chunk[1], CAMERA.chunk[2]);
    let tan30 = 30.0_f64.to_radians().tan();
    let mut cliff =
        FacetGround::around_camera(|vx, _| if vx <= 8.0 { 8.0 + (vx - 8.0) * tan30 } else { 4.0 + (vx - 12.0) * 0.25 });
    let ccg = cliff.chunks.get_mut(&base_chunk).expect("base chunk");
    for vx in 8..=15 {
        for vy in 5..=10 {
            for vz in 0..16 {
                ccg.set_mark([vx, vy, vz], Some(Mark::Nothing));
            }
        }
    }
    let start_y = drawn_ground_height(&cliff, habitus, MorkPosition { chunk: CAMERA.chunk, offset: [3.0, 3.5, 4.0] });
    let lower_y = drawn_ground_height(&cliff, habitus, MorkPosition { chunk: CAMERA.chunk, offset: [6.0, 2.0, 4.0] });
    let words = [
        (
            0,
            ActorState {
                position: MorkPosition { chunk: CAMERA.chunk, offset: [3.0, start_y, 4.0] },
                velocity: [3.0, 0.0, 0.0],
                grounded: true,
                ..ActorState::default()
            },
        ),
        (
            35,
            ActorState {
                position: MorkPosition { chunk: CAMERA.chunk, offset: [4.75, 3.8, 4.0] },
                velocity: [3.0, -2.5, 0.0],
                grounded: false,
                ..ActorState::default()
            },
        ),
        (
            65,
            ActorState {
                position: MorkPosition { chunk: CAMERA.chunk, offset: [6.0, lower_y, 4.0] },
                velocity: [3.0, 0.0, 0.0],
                grounded: true,
                ..ActorState::default()
            },
        ),
    ];
    let mut cliff_check = |frame: u32, _: &mut FacetGround, y: f32, is_fall: bool| {
        if frame < 35 {
            assert!(!is_fall);
            assert!(y >= 3.2, "cliff frame {frame}: must stay on upper cliff while grounded, got {y}");
        }
    };
    run_no_leaps_course(
        &NoLeapsRun { label: "cliff-edge", kind, words: &words, total_frames: 85 },
        rigs,
        table,
        &mut cliff,
        Some(&mut cliff_check),
    )
}

fn low_roof_worst(kind: u8, habitus: &MorkHabitus, rigs: &Rigs<'_>, table: &mut Table<'_>) -> f32 {
    use mork_core::movement::facets::Mark;

    let base_chunk = ChunkPos::new(CAMERA.chunk[0], CAMERA.chunk[1], CAMERA.chunk[2]);
    let tan30 = 30.0_f64.to_radians().tan();
    let mut low_roof = FacetGround::around_camera(|vx, _| 3.0 + (vx - 2.0) * tan30);
    let lcg = low_roof.chunks.get_mut(&base_chunk).expect("base chunk");
    for vx in 6..=10 {
        for vz in 5..=11 {
            lcg.set_mark([vx, 7, vz], Some(Mark::Whole));
        }
    }
    let start_y =
        drawn_ground_height(&low_roof, habitus, MorkPosition { chunk: CAMERA.chunk, offset: [1.5, 1.5, 4.0] });
    let end_y = drawn_ground_height(&low_roof, habitus, MorkPosition { chunk: CAMERA.chunk, offset: [4.5, 3.0, 4.0] });
    let walk = |x: f32, y: f32| ActorState {
        position: MorkPosition { chunk: CAMERA.chunk, offset: [x, y, 4.0] },
        velocity: [3.0, 0.0, 0.0],
        grounded: true,
        ..ActorState::default()
    };
    let words = [(0, walk(1.5, start_y)), (30, walk(3.0, start_y + 0.85)), (60, walk(4.5, end_y))];
    let mut roof_check = |frame: u32, _: &mut FacetGround, y: f32, _: bool| {
        assert!(y < 3.9, "low-roof frame {frame}: must never snap onto roof top (4.0 m), got {y}");
    };
    run_no_leaps_course(
        &NoLeapsRun { label: "low-roof", kind, words: &words, total_frames: 75 },
        rigs,
        table,
        &mut low_roof,
        Some(&mut roof_check),
    )
}

fn cold_border_worst(kind: u8, habitus: &MorkHabitus, rigs: &Rigs<'_>, table: &mut Table<'_>) -> f32 {
    let next_chunk = ChunkPos::new(CAMERA.chunk[0] + 1, CAMERA.chunk[1], CAMERA.chunk[2]);
    let tan30 = 30.0_f64.to_radians().tan();
    #[allow(clippy::cast_possible_truncation)]
    let tan30_f32 = tan30 as f32;

    let mut cold_border = FacetGround::around_camera(|vx, _| 12.0 - (vx - 12.0) * tan30);
    let saved_next = cold_border.chunks.remove(&next_chunk).expect("next chunk");
    let start_y =
        drawn_ground_height(&cold_border, habitus, MorkPosition { chunk: CAMERA.chunk, offset: [6.4, 6.0, 4.0] });
    let at = |dx: f32| ActorState {
        position: MorkPosition { chunk: CAMERA.chunk, offset: [6.4, start_y - dx * tan30_f32, 4.0] }
            .moved([dx, 0.0, 0.0])
            .expect("along border"),
        velocity: [3.0, 0.0, 0.0],
        grounded: true,
        ..ActorState::default()
    };
    let words = [(0, at(0.0)), (30, at(1.5)), (60, at(3.0))];
    let mut restored = Some(saved_next);
    let mut cold_cb = |frame: u32, g: &mut FacetGround, _: f32, _: bool| {
        if frame == 45
            && let Some(chunk) = restored.take()
        {
            g.chunks.insert(next_chunk, chunk);
        }
    };
    run_no_leaps_course(
        &NoLeapsRun { label: "cold-chunk-border", kind, words: &words, total_frames: 75 },
        rigs,
        table,
        &mut cold_border,
        Some(&mut cold_cb),
    )
}

/// Disproval bound (brief, point 2): over a course with a doorstep (`Face::Cube`), a sheer cliff's
/// edge (1.5 m drop onto a walkable lower slope), a low roof, and the border of a cold (unheld)
/// chunk, a grounded walker's drawn height moves by at most 12 cm (`0.12 m`) in any single frame at
/// 60 fps, except for a fall the server has told (`airborne(&told)`).
#[test]
fn faceted_walker_drawn_height_never_leaps_past_12cm_across_obstacles_and_cold_chunk() {
    const MAX_FRAME_MOVE_M: f32 = 0.12;
    let shared = crate::tests_support::base_shared();
    let kind = shared.actors().kind_number("mork.bestiary:zombie_1").expect("zombie");
    let habitus = *shared.actors().habitus_table().of(kind).expect("zombie habitus");

    with_tables(|rigs, table, _, _| {
        let worst_delta_m = doorstep_worst(kind, rigs, table)
            .max(cliff_edge_worst(kind, &habitus, rigs, table))
            .max(low_roof_worst(kind, &habitus, rigs, table))
            .max(cold_border_worst(kind, &habitus, rigs, table));
        assert!(
            worst_delta_m <= MAX_FRAME_MOVE_M,
            "worst single-frame grounded height move was {:.2} cm (limit {:.1} cm)",
            worst_delta_m * 100.0,
            MAX_FRAME_MOVE_M * 100.0,
        );
    });
}

/// Ground drawn otherwise than it is held, as it is until the mesh of an edit is there.
struct SplitFacetGround {
    auth: FacetGround,
    drawn: FacetGround,
}

impl Solids for SplitFacetGround {
    fn solid(&self, v: [i32; 3]) -> bool {
        self.auth.solid(v)
    }
}

impl Ladders for SplitFacetGround {
    fn ladder(&self, v: [i32; 3]) -> Option<Facing> {
        self.auth.ladder(v)
    }
}

impl facets::Ground for SplitFacetGround {
    fn chunk(&self, at: ChunkPos) -> Option<&facets::ChunkGround> {
        facets::Ground::chunk(&self.auth, at)
    }
}

impl RemoteTerrain for SplitFacetGround {
    fn walk_limit(&self) -> Option<facets::Limit> {
        Some(facets::Limit::FIFTY_DEGREES)
    }

    fn drawn_chunk(&self, at: ChunkPos) -> Option<&facets::ChunkGround> {
        facets::Ground::chunk(&self.drawn, at)
    }
}

/// Only grounded walker placement reads drawn ground (`RemoteTerrain::drawn_chunk`); airborne falls
/// read authoritative `facets::Ground` (`ReplicaTerrain`), keeping falls unchanged by predicted
/// shown overlays.
#[test]
fn falling_remote_reads_auth_ground_while_grounded_walker_reads_drawn_ground() {
    let shared = crate::tests_support::base_shared();
    let kind = shared.actors().kind_number("mork.bestiary:zombie_1").expect("zombie");
    let dt = 1.0 / 60.0;
    let tan30 = 30.0_f64.to_radians().tan();

    with_tables(|rigs, table, _, _| {
        // Authoritative ground has a flat floor at y = 4.0 m; drawn ground has a flat floor at 2.5 m
        // in test 1 (simulating a predicted dig that has not yet been confirmed on auth).
        let split_fall = SplitFacetGround {
            auth: FacetGround::around_camera(|_, _| 8.0),
            drawn: FacetGround::around_camera(|_, _| 5.0),
        };
        let mut remotes = eased_with(SHIPPED_EASING, SHIPPED_TICK_HZ);
        remotes.set_walk(Some(facets::Limit::FIFTY_DEGREES));
        let dropper = falling(kind, 4.0, 4.35, [0.0, -6.0, 0.0]);
        remotes.follow(rigs, table, &[ToldActor { wire: dropper, silent: 0 }], 1, OWN, Some(&split_fall));
        for _ in 0..30 {
            advance_over(&mut remotes, rigs, table, dt, &split_fall);
        }
        let landed = height(entry(&remotes, 1).fall.at);
        assert!(
            (landed - 4.0).abs() < 0.01,
            "airborne fall must land on auth ground (4.0 m), not drawn ground (2.5 m); got {landed}",
        );

        // Grounded walker on a drawn 30-degree slope (plane at y = 3.0 m at x = 4.0 m, box at 3.20 m)
        // while auth is flat at 3.20 m: walker placement reads `drawn_chunk` and lowers to 3.0 m!
        let habitus = *shared.actors().habitus_table().of(kind).expect("zombie habitus");
        let drawn_slope = FacetGround::around_camera(|vx, _| 6.0 + (vx - 8.0) * tan30);
        let box_y =
            drawn_ground_height(&drawn_slope, &habitus, MorkPosition { chunk: CAMERA.chunk, offset: [4.0, 3.0, 4.0] });
        let split_walk = SplitFacetGround {
            auth: FacetGround::around_camera(|_, _| f64::from(box_y / VOXEL_METRES)),
            drawn: drawn_slope,
        };
        remotes.follow(rigs, table, &[], 2, OWN, Some(&split_walk));
        let walker = standing(kind, 4.0, box_y);
        remotes.follow(rigs, table, &[ToldActor { wire: walker, silent: 0 }], 3, OWN, Some(&split_walk));
        advance_over(&mut remotes, rigs, table, dt, &split_walk);
        let drawn_y = height(rendered_position(table, entry(&remotes, 1).handle));
        assert!(
            (drawn_y - 3.0).abs() < 0.02,
            "grounded walker must read drawn slope (3.0 m), not flat auth ({box_y} m); got {drawn_y}",
        );
    });
}

/// Walking remotes on faceted ground wait for the server's word before dropping into a freshly dug
/// pit (no 50 cm single-frame leap) and follow a sloped floor beneath a low tunnel roof without
/// jumping onto the roof above.
#[test]
fn walking_zombie_on_faceted_ground_follows_dug_floor_and_stays_below_tunnel_roof() {
    use mork_core::movement::facets::Mark;
    use mork_test_support::{thread_allocations, thread_live_bytes};

    let shared = crate::tests_support::base_shared();
    let kind = shared.actors().kind_number("mork.bestiary:zombie_1").expect("zombie");
    let habitus = *shared.actors().habitus_table().of(kind).expect("zombie habitus");
    let dt = 1.0 / 60.0;

    with_tables(|rigs, table, _, _| {
        // 1. Floor dug a moment ago under a grounded zombie: does NOT snap 50 cm in one frame before
        //    the server tells the fall; once the server tells the lower floor, it eases smoothly down.
        let mut ground = FacetGround::around_camera(|_, _| 6.0); // flat floor at y = 3.0 m (voxel y = 5)
        let mut remotes = eased_with(SHIPPED_EASING, SHIPPED_TICK_HZ);
        remotes.set_walk(Some(facets::Limit::FIFTY_DEGREES));
        let mut walker = standing(kind, 4.0, 3.0);
        walker.state.velocity = [1.0, 0.0, 0.0];
        let told = [ToldActor { wire: walker, silent: 0 }];
        remotes.follow(rigs, table, &told, 1, OWN, Some(&ground));
        advance_over(&mut remotes, rigs, table, dt, &ground);
        let before_dig = height(rendered_position(table, entry(&remotes, 1).handle));
        assert!((before_dig - 3.0).abs() < 0.01, "standing on floor before dig: {before_dig}");

        // Dig a patch at voxel y = 5 around x = 4.0 m -> pit floor at y = 2.5 m (`Face::Cut`).
        let base_chunk = ChunkPos::new(CAMERA.chunk[0], CAMERA.chunk[1], CAMERA.chunk[2]);
        let cg = ground.chunks.get_mut(&base_chunk).expect("base chunk");
        for vx in 6..=10 {
            for vz in 6..=10 {
                cg.set_mark([vx, 5, vz], Some(Mark::Nothing));
            }
        }
        let (allocs_before, live_before) = (thread_allocations(), thread_live_bytes());
        advance_over(&mut remotes, rigs, table, dt, &ground);
        assert_eq!(thread_allocations(), allocs_before, "dug floor check allocates nothing");
        assert_eq!(thread_live_bytes(), live_before, "dug floor check grows no heap");
        let after_dig = height(rendered_position(table, entry(&remotes, 1).handle));
        assert!(
            (after_dig - 3.0).abs() < 0.01,
            "grounded walker waits for server word instead of leaping into dug pit, got {after_dig}",
        );

        // Once the server confirms the walker is on the dug floor (2.5 m), it eases smoothly down.
        let mut on_pit = standing(kind, 4.0, 2.5);
        on_pit.state.velocity = [1.0, 0.0, 0.0];
        remotes.follow(rigs, table, &[ToldActor { wire: on_pit, silent: 0 }], 2, OWN, Some(&ground));
        let mut prev_y = after_dig;
        for _ in 0..30 {
            advance_over(&mut remotes, rigs, table, dt, &ground);
            let cur_y = height(rendered_position(table, entry(&remotes, 1).handle));
            assert!((cur_y - prev_y).abs() <= 0.12, "descent into dug pit must not leap: {prev_y} -> {cur_y}");
            prev_y = cur_y;
        }
        assert!((prev_y - 2.5).abs() < 0.05, "reaches dug floor 2.5 m smoothly, got {prev_y}");

        // 2. Low tunnel roof (2.5 m above floor) on a 30-deg slope:
        //    rendered middle follows the slope plane and never jumps onto the roof above.
        let tan30 = 30.0_f64.to_radians().tan();
        let mut tunnel = FacetGround::around_camera(|vx, _| 2.0 + (vx - 2.0) * tan30);
        let t_start =
            drawn_ground_height(&tunnel, &habitus, MorkPosition { chunk: CAMERA.chunk, offset: [1.5, 1.0, 4.0] });
        let tcg = tunnel.chunks.get_mut(&base_chunk).expect("base chunk");
        for vx in 0..16 {
            for vz in 0..16 {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let floor_vy = (2.0 + (f64::from(u32::try_from(vx).expect("vx")) - 2.0) * tan30).ceil() as usize;
                for dy in 5..=6 {
                    if floor_vy + dy < 16 {
                        tcg.set_mark([vx, floor_vy + dy, vz], Some(Mark::Whole));
                    }
                }
            }
        }
        let mut t_walker = standing(kind, 1.5, t_start);
        t_walker.state.velocity = [3.0, 0.0, 0.0];
        remotes.follow(rigs, table, &[], 3, OWN, Some(&tunnel));
        remotes.follow(rigs, table, &[ToldActor { wire: t_walker, silent: 0 }], 4, OWN, Some(&tunnel));
        for frame in 1..=20 {
            advance_over(&mut remotes, rigs, table, dt, &tunnel);
            let rendered = rendered_position(table, entry(&remotes, 1).handle);
            let drawn_y = height(rendered);
            assert!(
                drawn_y < t_start + 1.5,
                "tunnel frame {frame}: walker must not jump onto roof (y = {drawn_y}, start = {t_start})",
            );
            let [rel_x, _, _] = MorkPosition { chunk: CAMERA.chunk, offset: [0.0; 3] }.to(&rendered);
            #[allow(clippy::cast_possible_truncation)]
            let plane_y = ((2.0 + (f64::from(rel_x / VOXEL_METRES) - 2.0) * tan30) * f64::from(VOXEL_METRES)) as f32;
            assert!(
                (drawn_y - plane_y).abs() <= 0.05,
                "tunnel frame {frame}: rendered middle {drawn_y} vs slope plane {plane_y} (> 5 cm)",
            );
        }
    });
}

/// Walking remotes on faceted ground never climb onto a 2 m wall or a cold chunk boundary, and
/// leave airborne and climbing actors bit-for-bit untouched.
#[test]
fn walking_zombie_on_faceted_ground_is_not_lifted_by_walls_or_cold_chunks_nor_one_off_its_feet() {
    use mork_core::movement::facets::Mark;

    let shared = crate::tests_support::base_shared();
    let kind = shared.actors().kind_number("mork.bestiary:zombie_1").expect("zombie");
    let dt = 1.0 / 60.0;
    let base_chunk = ChunkPos::new(CAMERA.chunk[0], CAMERA.chunk[1], CAMERA.chunk[2]);

    with_tables(|rigs, table, free_table, _| {
        let mut remotes = eased_with(SHIPPED_EASING, SHIPPED_TICK_HZ);
        remotes.set_walk(Some(facets::Limit::FIFTY_DEGREES));

        // 1. Solid 2 m wall directly ahead (x = 5.0..5.5 m, y = 2.0..4.0 m): the zombie stops before
        //    it and is NOT lifted onto its top.
        let mut walled = FacetGround::around_camera(|_, _| 4.0);
        let wcg = walled.chunks.get_mut(&base_chunk).expect("base chunk");
        for vy in 4..8 {
            for vz in 0..16 {
                wcg.set_mark([10, vy, vz], Some(Mark::Whole));
            }
        }
        let mut wall_walker = standing(kind, 4.6, 2.0);
        wall_walker.state.velocity = [3.0, 0.0, 0.0];
        remotes.follow(rigs, table, &[ToldActor { wire: wall_walker, silent: 0 }], 1, OWN, Some(&walled));
        for _ in 0..15 {
            advance_over(&mut remotes, rigs, table, dt, &walled);
            let y = height(table.position_of(entry(&remotes, 1).handle).expect("drawn"));
            assert!(y < 2.2, "walker hitting 2 m wall must not teleport onto top of wall, got y = {y}");
        }

        // 2. Cold chunk ahead: missing ChunkGround leaves walker height untouched rather than snapping.
        let mut cold = FacetGround::around_camera(|_, _| 4.0);
        cold.chunks.remove(&base_chunk);
        let mut cold_walker = standing(kind, 4.0, 2.0);
        cold_walker.state.velocity = [2.0, 0.0, 0.0];
        remotes.follow(rigs, table, &[ToldActor { wire: cold_walker, silent: 0 }], 2, OWN, Some(&cold));
        for _ in 0..10 {
            advance_over(&mut remotes, rigs, table, dt, &cold);
            let y = height(table.position_of(entry(&remotes, 1).handle).expect("drawn"));
            assert!((y - 2.0).abs() < 0.01, "cold chunk must not displace walker height, got y = {y}");
        }

        // 3. Jumping (grounded == false, vy > 0) and climbing (mode == Climb) stay untouched vs straight carry.
        let flat = FacetGround::around_camera(|_, _| 4.0);
        remotes.follow(rigs, table, &[], 3, OWN, Some(&flat));
        let mut straight = eased_with(SHIPPED_EASING, SHIPPED_TICK_HZ);
        straight.set_walk(Some(facets::Limit::FIFTY_DEGREES));
        let mut climber = standing(kind, 4.0, 2.5);
        climber.state.mode = MorkMovementMode::Climb;
        climber.state.grounded = false;
        climber.state.velocity = [0.0, 2.0, 0.0];
        remotes.follow(rigs, table, &[ToldActor { wire: climber, silent: 0 }], 4, OWN, Some(&flat));
        straight.follow(rigs, free_table, &[ToldActor { wire: climber, silent: 0 }], 4, OWN, None::<&FacetGround>);
        for _ in 0..15 {
            advance_over(&mut remotes, rigs, table, dt, &flat);
            advance(&mut straight, rigs, free_table, dt);
            let a = table.position_of(entry(&remotes, 1).handle).expect("a");
            let b = free_table.position_of(entry(&straight, 1).handle).expect("b");
            assert_eq!(a, b, "climber on faceted ground must be bit-for-bit untouched");
        }
    });
}

/// An actor told in turn closes on its word so that the content's share of the gap is left when its next word is due.
#[test]
fn an_actor_told_in_turn_has_the_content_s_share_left_when_its_next_word_is_due() {
    for percent in [5_u8, 50] {
        with_tables(|rigs, table, _, kind| {
            let easing = MorkRemoteEasing { turn_left_percent: u32::from(percent), ..SHIPPED_EASING };
            let mut remotes = eased_with(easing, SHIPPED_TICK_HZ);
            let word = |tick, x| {
                let state = ActorState {
                    position: CAMERA.moved([x, 0.0, 0.0]).expect("near"),
                    grounded: true,
                    ..ActorState::default()
                };
                snapshot(tick, &[ActorWire { id: 5, incarnation: 1, kind, state, ..ActorWire::default() }])
            };
            let gap = 1.0_f32;
            receive(&mut remotes, rigs, table, &word(1, 0.0));
            // A floor interval on (15 ticks at 30 Hz): told in turn, neither missed nor a teleport.
            receive(&mut remotes, rigs, table, &word(16, gap));
            assert!(entry(&remotes, 5).in_turn, "told a floor interval after its last word");
            let handle = entry(&remotes, 5).handle;
            let goal = CAMERA.moved([gap, 0.0, 0.0]).expect("near");
            assert_eq!(table.position_of(handle), Ok(CAMERA), "not snapped when heard");
            // One floor interval (0.5 s) in 60 Hz frames: when the next word is due.
            for _ in 0..30 {
                advance(&mut remotes, rigs, table, 1.0 / 60.0);
            }
            let left = metres_between(&table.position_of(handle).expect("drawn"), &goal) / gap;
            let expected = f32::from(percent) / 100.0;
            assert!(
                (left - expected).abs() < 1e-4,
                "turn_left_percent {percent}: {left} of the gap left, not {expected}"
            );
        });
    }
}
