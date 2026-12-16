//! Stateful replicas through the same receive/advance/table path the client uses: two replicas fed the same
//! snapshot stream derive the same doll state, input and palette every frame, the pitch's bend and the build's
//! strike among them, and each row says the item its actor wields as last told.

use super::*;
use mork_core::actors::arena::OwnedBlock;
use mork_core::actors::compose::{Action, FigureInput};
use mork_core::actors::manifest::Manifest;
use mork_core::actors::position::MorkPosition;
use mork_core::actors::rigs::Figure;
use mork_core::actors::stamp::STAMP_FILE;
use mork_core::actors::table::{FirstPerson, MorkFirstPersonEye};
use mork_core::build::BuildKind;
use mork_core::content::SharedContent;
use mork_core::movement::{MAX_PITCH, MorkMovementMode, pitch_radians};
use mork_core::protocol::{ActorsHeader, LastBuild, actors_in, encode_actors};
use mork_core::world::coords::VOXEL_METRES;

const OWN: u16 = 99;
const TICK_HZ: u32 = 20;
const CAMERA: MorkPosition = MorkPosition { chunk: [100_000, 0, -50_000], offset: [4.0, 0.0, 4.0] };
const EASING: MorkRemoteEasing = MorkRemoteEasing { blend_per_s: 8, carry_ms: 200, step_ms: 200 };

/// Entries for two actors of the base content's kinds, eased as `EASING` says, from a server ticking at `tick_hz`.
fn eased(tick_hz: u32) -> Remotes {
    let shared = SharedContent::load(&mork_test_support::content::compiled("base")).expect("the base content loads");
    Remotes::new(2, Easing::new(EASING), &shared.actors().habitus_table(), tick_hz)
}

fn with_tables(run: impl FnOnce(&Rigs<'_>, &mut Table<'_>, &mut Table<'_>, u8)) {
    let content = mork_test_support::content::compiled("base");
    let assets = mork_test_support::assets::unpacked(STAMP_FILE);
    let shared = SharedContent::load(&content).expect("the base shared content loads");
    let files = Manifest::load(&assets).expect("manifest").kind_files(&assets, &shared).expect("kind files");
    let mut rigs_block = OwnedBlock::new(Rigs::footprint(&files, &[]).expect("rig footprint"));
    let rigs = Rigs::load(&rigs_block.arena(), &files, &[]).expect("rigs");
    let kind = u8::try_from(rigs.kinds.iter().position(|kind| matches!(kind.figure, Figure::Doll(_))).expect("doll"))
        .expect("wire kind");
    let bytes = Table::footprint(2, &rigs).expect("table footprint");
    let mut left = OwnedBlock::new(bytes);
    let mut right = OwnedBlock::new(bytes);
    let mut a = Table::new(&left.arena(), 2, &rigs, 1).expect("first table");
    // Deliberately different handle generations: compare replicated semantics, not local identity.
    let mut b = Table::new(&right.arena(), 2, &rigs, 100).expect("second table");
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

fn receive(remotes: &mut Remotes, rigs: &Rigs<'_>, table: &mut Table<'_>, bytes: &[u8]) -> Option<ActorState> {
    let (header, records) = actors_in(bytes).expect("valid snapshot");
    let actors = records.actors();
    remotes.begin_frame(table, header, u8::try_from(actors.len()).expect("wire count"));
    let mut own = None;
    for actor in actors {
        if let Some(state) = remotes.on_actor(rigs, table, &actor, OWN) {
            own = Some(state);
        }
    }
    own
}

fn advance(remotes: &mut Remotes, rigs: &Rigs<'_>, table: &mut Table<'_>, dt: f32) {
    // Match Actors::pump with no first-person eye, including its order.
    remotes.advance(table, dt, false);
    table.pump(rigs, dt, CAMERA, None).expect("pump");
}

/// The entry of the actor of `id`.
fn entry(remotes: &Remotes, id: u16) -> &Remote {
    remotes.entries.iter().find(|remote| remote.id == id).expect("an entry")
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
            last_build: None,
            chasing: false,
            wielded: 1,
        };
        let mut state = ActorState { position: CAMERA, ..ActorState::default() };
        let (breaking, placing) = (BuildKind::Break, BuildKind::Place);
        let built = |kind, age| Some(LastBuild { kind, age });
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
        for (tick, (velocity, grounded, yaw, pitch, last_build)) in (0u64..).zip(stream) {
            state = ActorState { velocity, grounded, yaw, pitch, ..state };
            // The hand changes now and then, an empty one among them.
            let wielded = u8::try_from(tick / 3).expect("a short stream");
            let remote = ActorWire { id: 1, incarnation: 0, kind, state, last_build, chasing: false, wielded };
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
                let expected = last_build.and_then(|last| {
                    let seconds = f64::from(last.ticks()?) / f64::from(TICK_HZ) + f64::from(frame) / 60.0;
                    let span = match &rigs.kinds[usize::from(kind)].figure {
                        Figure::Doll(doll) => doll.clips.action(last.kind).span,
                        Figure::Mob { .. } => unreachable!("a doll"),
                    };
                    (seconds < span).then_some(last.kind)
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
            last_build: Some(LastBuild { kind: BuildKind::Break, age: last_told }),
            chasing: false,
            wielded: 0,
        };
        receive(&mut remotes, rigs, table, &snapshot(1, &[actor]));
        let handle = remotes.entries[0].handle;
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
        actor.last_build = Some(LastBuild { kind: BuildKind::Break, age: u16::MAX });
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
            last_build: None,
            chasing: false,
            wielded: 2,
        };
        receive(&mut remotes, rigs, table, &snapshot(0, &[actor]));
        advance(&mut remotes, rigs, table, 0.05);
        assert_eq!(table.row_wielded(), [2]);
        let old = remotes.entries[0].handle;
        actor.incarnation = 1;
        actor.state.velocity = [0.0; 3];
        actor.state.grounded = true;
        actor.state.yaw = 32768;
        actor.wielded = 0;
        receive(&mut remotes, rigs, table, &snapshot(1, &[actor]));
        let new = remotes.entries[0].handle;
        assert_ne!(old, new);
        assert!(table.position_of(old).is_err());
        advance(&mut remotes, rigs, table, 0.05);
        assert_eq!(table.position_of(new), Ok(CAMERA));
        assert_eq!(table.input_of(rigs, new).expect("new input").common.speed, 0.0);
        assert_eq!(table.placements()[0].yaw, heading_radians(actor.state.yaw));
        assert_eq!(table.row_wielded(), [0], "the actor given the id wields what it is told, not the one before");
        receive(&mut remotes, rigs, table, &snapshot(2, &[]));
        advance(&mut remotes, rigs, table, 0.05);
        assert!(remotes.entries.is_empty());
        assert_eq!(table.rows(), 0);
        assert!(table.position_of(new).is_err());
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
        let mut own = ActorWire { id: OWN, incarnation: 0, kind, state, last_build: None, chasing: false, wielded: 0 };
        assert_eq!(receive(&mut remotes, rigs, table, &snapshot(1, &[own])), Some(own.state));
        let handle = remotes.own().expect("the own actor has an entry");
        advance(&mut remotes, rigs, table, 0.05);
        assert_eq!(table.rows(), 1, "the own actor is drawn");
        assert_ne!(table.position_of(handle), Ok(CAMERA), "seen from outside, it is carried as any player");

        let Figure::Doll(doll) = &rigs.kinds[usize::from(kind)].figure else { panic!("a doll") };
        let eye =
            MorkFirstPersonEye { position: CAMERA.moved([0.0, 1.708, 0.0]).expect("a step"), yaw: 0.3, pitch: -0.4 };
        let from_its_eyes = |remotes: &mut Remotes, table: &mut Table<'_>, dt: f32| {
            remotes.advance(table, dt, true);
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
        own.last_build = Some(LastBuild { kind: BuildKind::Break, age: 2 });
        let applied =
            |tick, seq| ActorsHeader { tick, applied_seq: seq, applied_tick: tick, ..ActorsHeader::default() };
        receive(&mut remotes, rigs, table, &told(applied(4, 1), &[own]));
        remotes.keep_own_action(1);
        from_its_eyes(&mut remotes, table, 0.0625);
        assert_eq!(playing(table), Some(Action::playing(BuildKind::Break, 0.125)), "not started again");
        // Nor does a strike told of the own actor that this client did not start, say on rejoining.
        own.last_build = Some(LastBuild { kind: BuildKind::Place, age: 0 });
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
    remotes.show_own(&at(up), 0.1);
    assert_eq!(remotes.own_step_lag(), VOXEL_METRES, "the climb shown is lagged");
    receive(&mut remotes, rigs, table, &word(9, up));
    remotes.show_own(&at(up), 0.05);
    assert_eq!(remotes.own_step_lag(), VOXEL_METRES, "its echo adds none");
    // A second climb before the first is risen adds its own lag, once, and so does the word that tells of it.
    let up_again = [0.0, 2.0 * VOXEL_METRES, 0.4];
    remotes.show_own(&at(up_again), 0.05);
    assert_eq!(remotes.own_step_lag(), 2.0 * VOXEL_METRES, "the second climb is lagged by its own rise");
    receive(&mut remotes, rigs, table, &word(10, up_again));
    remotes.show_own(&at(up_again), 0.05);
    assert_eq!(remotes.own_step_lag(), 2.0 * VOXEL_METRES, "neither word adds more");
    remotes.show_own(&at([0.0, 3.0 * VOXEL_METRES, 20.0]), 0.05);
    assert_eq!(remotes.own_step_lag(), 0.0, "a teleport is not a climb");

    remotes.reset_own(table);
    receive(&mut remotes, rigs, table, &word(10, [0.0; 3]));
    receive(&mut remotes, rigs, table, &word(11, up));
    assert_eq!(remotes.own_step_lag(), VOXEL_METRES, "a word with nothing shown before it is heard as told");
    receive(&mut remotes, rigs, table, &snapshot(12, &[]));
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

#[test]
fn a_told_mob_kind_is_spawned_as_a_mob_figure_and_walks_while_moving() {
    with_tables(|rigs, table, _, _| {
        let mob_kind = rigs
            .kinds
            .iter()
            .position(|kind| matches!(kind.figure, Figure::Mob { .. }))
            .expect("base content has a mob kind");
        let kind = u8::try_from(mob_kind).expect("wire kind");
        let mut remotes = eased(TICK_HZ);
        let standing = ActorState { position: CAMERA, grounded: true, ..ActorState::default() };
        let moving = ActorState {
            position: CAMERA.moved([0.0, 0.0, 0.15]).expect("near"),
            velocity: [0.0, 0.0, 3.0],
            grounded: true,
            ..ActorState::default()
        };
        let idle =
            ActorWire { id: 7, incarnation: 1, kind, state: standing, last_build: None, chasing: false, wielded: 0 };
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
            |chasing| ActorWire { id: 7, incarnation: 1, kind, state: standing, last_build: None, chasing, wielded: 0 };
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
