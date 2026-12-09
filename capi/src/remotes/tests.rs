//! Stateful replicas through the same receive/advance/table path the client uses: two replicas fed the same
//! snapshot stream derive the same doll state, input and palette every frame, the pitch's bend among them.

use super::*;
use mork_core::actors::arena::OwnedBlock;
use mork_core::actors::compose::FigureInput;
use mork_core::actors::manifest::Manifest;
use mork_core::actors::position::MorkPosition;
use mork_core::actors::rigs::Figure;
use mork_core::content::{ActorsContent, AssetsContent, Content, DollsContent};
use mork_core::movement::{MAX_PITCH, pitch_radians};
use mork_core::protocol::{ActorsHeader, actors_in, encode_actors};

const OWN: u16 = 99;
const CAMERA: MorkPosition = MorkPosition { chunk: [100_000, 0, -50_000], offset: [4.0, 0.0, 4.0] };

fn with_tables(run: impl FnOnce(&Rigs<'_>, &mut Table<'_>, &mut Table<'_>, u8)) {
    let content = mork_test_support::content::compiled("base");
    let assets = mork_test_support::assets::unpacked();
    let actors = ActorsContent::load(&content).expect("base actors");
    let assets_content = AssetsContent::load(&content).expect("base assets content");
    let dolls = DollsContent::load(&content).expect("dolls");
    let files = Manifest::load(&assets)
        .expect("manifest")
        .kind_files(&assets, &actors, &assets_content, &dolls)
        .expect("kind files");
    let mut rigs_block = OwnedBlock::new(Rigs::footprint(&files).expect("rig footprint"));
    let rigs = Rigs::load(&rigs_block.arena(), &files).expect("rigs");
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
    let mut bytes = Vec::new();
    encode_actors(&mut bytes, &ActorsHeader { tick, ..ActorsHeader::default() }, actors);
    bytes
}

fn receive(remotes: &mut Remotes, rigs: &Rigs<'_>, table: &mut Table<'_>, bytes: &[u8]) -> Option<ActorState> {
    let (_, actors) = actors_in(bytes).expect("valid snapshot");
    remotes.begin_frame(table, u8::try_from(actors.len()).expect("wire count"));
    let mut own = None;
    for actor in actors {
        if let Some(state) = remotes.on_actor(rigs, table, &actor, OWN) {
            own = Some(state);
        }
    }
    own
}

fn advance(remotes: &mut Remotes, rigs: &Rigs<'_>, table: &mut Table<'_>, dt: f32) {
    // Match Actors::pump, including its order.
    remotes.advance(table, dt);
    table.pump(rigs, dt, CAMERA).expect("pump");
}

#[test]
fn separate_replicas_keep_the_same_presentation_through_a_snapshot_stream() {
    with_tables(|rigs, a, b, kind| {
        let easing = Easing::new(MorkRemoteEasing { blend_per_s: 8, carry_ms: 200 });
        let mut left = Remotes::new(2, easing);
        let mut right = Remotes::new(2, easing);
        let own = ActorWire { id: OWN, incarnation: 0, kind, state: ActorState::default() };
        let mut state = ActorState { position: CAMERA, ..ActorState::default() };
        let stream = [
            ([0.0, 0.0, 0.0], true, 0, 0),
            ([0.0, 0.0, 1.5], true, 0, 4000),
            ([0.0, 0.0, 5.0], true, 0, MAX_PITCH),
            ([3.0, 4.0, 0.0], false, 16384, 2000),
            ([3.0, 0.0, 0.0], false, 16384, -6000),
            ([3.0, -4.0, 0.0], false, 16384, -MAX_PITCH),
            ([0.0, 0.0, -2.0], true, 0, -1),
            ([2.0, 0.0, 0.5], true, 0, 9000),
            ([0.0, 0.0, 0.0], true, 32768, 0),
        ];
        let (mut airborne, mut turned, mut pitched) = (false, false, false);
        for (tick, (velocity, grounded, yaw, pitch)) in (0u64..).zip(stream) {
            state = ActorState { velocity, grounded, yaw, pitch, ..state };
            let remote = ActorWire { id: 1, incarnation: 0, kind, state };
            let bytes = snapshot(tick, &[own, remote]);
            assert_eq!(receive(&mut left, rigs, a, &bytes), Some(own.state));
            assert_eq!(receive(&mut right, rigs, b, &bytes), Some(own.state));
            let ah = left.entries[0].handle;
            let bh = right.entries[0].handle;
            assert_ne!(ah, bh);
            for _ in 0..3 {
                advance(&mut left, rigs, a, 1.0 / 60.0);
                advance(&mut right, rigs, b, 1.0 / 60.0);
                assert_eq!(a.rows(), 1, "own actor is not drawn");
                assert_eq!(b.rows(), 1);
                assert_eq!(a.position_of(ah), b.position_of(bh), "position at tick {tick}");
                assert_eq!(a.placements()[0].yaw, heading_radians(yaw));
                assert_eq!(a.placements(), b.placements(), "placements at tick {tick}");
                assert_eq!(a.palette_row(0), b.palette_row(0), "palettes at tick {tick}");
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
                assert_eq!(left.entries[0].told, right.entries[0].told);
            }
            state.position = state.position.moved(velocity.map(|v| v * 0.05)).expect("short step");
        }
        assert!(
            airborne && turned && pitched,
            "the stream reaches the airborne fade, the lower-body turn and the pitch"
        );
    });
}

#[test]
fn a_reused_actor_id_resets_motion_and_an_empty_snapshot_removes_it() {
    with_tables(|rigs, table, _, kind| {
        let mut remotes = Remotes::new(2, Easing::new(MorkRemoteEasing { blend_per_s: 8, carry_ms: 200 }));
        let mut actor = ActorWire {
            id: 1,
            incarnation: 0,
            kind,
            state: ActorState { position: CAMERA, velocity: [2.0, 3.0, -4.0], ..ActorState::default() },
        };
        receive(&mut remotes, rigs, table, &snapshot(0, &[actor]));
        advance(&mut remotes, rigs, table, 0.05);
        let old = remotes.entries[0].handle;
        actor.incarnation = 1;
        actor.state.velocity = [0.0; 3];
        actor.state.grounded = true;
        actor.state.yaw = 32768;
        receive(&mut remotes, rigs, table, &snapshot(1, &[actor]));
        let new = remotes.entries[0].handle;
        assert_ne!(old, new);
        assert!(table.position_of(old).is_err());
        advance(&mut remotes, rigs, table, 0.05);
        assert_eq!(table.position_of(new), Ok(CAMERA));
        assert_eq!(table.input_of(rigs, new).expect("new input").common.speed, 0.0);
        assert_eq!(table.placements()[0].yaw, heading_radians(actor.state.yaw));
        receive(&mut remotes, rigs, table, &snapshot(2, &[]));
        advance(&mut remotes, rigs, table, 0.05);
        assert!(remotes.entries.is_empty());
        assert_eq!(table.rows(), 0);
        assert!(table.position_of(new).is_err());
    });
}
