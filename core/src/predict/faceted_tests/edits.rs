//! Agreement over an act that marks voxels of two chunks at once: what the replay lays over the
//! ground is stepped on exactly as the server steps on the ground with the marks made.

use super::*;
use crate::actors::position::MorkPosition;

/// How many ticks the act and the walk after it take.
const TICKS: u32 = 24;

/// Ground rising eastward by 1 in 4, on which voxel `(8, 15, 8)` is filled to its middle and its
/// surface goes on into the voxel over it, across a chunk's border.
fn slope() -> FacetScene {
    FacetScene::from_height([-1, 0, -1], [1, 1, 1], |x, _| 16.0 + 0.25 * (x - 8.7))
}

/// What is sent at tick `seq` of the walk: the act first, then eastward.
fn sent(seq: u32, act: Build) -> Sent {
    let (input, build) = if seq == 1 {
        (MoveInput::neutral(), Some(act))
    } else {
        (MoveInput { forward: 127, yaw: EAST, ..MoveInput::neutral() }, None)
    };
    Sent { seq, stamp: START_TICK + u64::from(seq), input, build }
}

/// Where the server has the body after each tick of the walk on `scene`.
fn stepped(scene: &FacetScene, habitus: &MorkHabitus, start: ActorState, act: Build) -> Vec<ActorState> {
    let reach = Reach::of(habitus, TICK_HZ, Limit::FIFTY_DEGREES);
    let mut cells = Cells::new(Limit::FIFTY_DEGREES);
    let mut state = start;
    (1..=TICKS)
        .map(|seq| {
            state = step_actor(&mut cells, &reach, &state, sent(seq, act).input, scene).state;
            state
        })
        .collect()
}

#[test]
fn an_act_over_two_chunks_is_replayed_as_the_server_steps_on_it_also_after_a_chunk_was_missing() {
    // Narrower than a voxel, as a player's box bridges a hole of one.
    let habitus = MorkHabitus { radius: 0.125, ..player_habitus() };
    let r = rules(&habitus);
    let mut scene = slope();
    let start = scene.stand_at(&habitus, [2.8, 9.5, 4.25]);
    let feet = MorkPosition::default().to(&start.position);
    let eye = [feet[0], feet[1] + habitus.eye_height, feet[2]];
    let at = VoxelPos::new(8, 15, 8);
    let look = Look::along([4.1 - eye[0], 7.9 - eye[1], 4.25 - eye[2]]).expect("a look");
    let act = Build::Break { at, look };

    let told = ActorState { position: told_position(&start.position), ..start };
    let standing = std::iter::once((&habitus, &start));
    let plan = plan_faceted(&habitus, scene.table(), act, &told, &scene, |v| scene.voxel(v), standing).expect("a dig");
    let marks: Vec<_> = plan.iter().collect();
    let chunks: BTreeSet<ChunkPos> = marks.iter().map(|edit| edit.at.chunk()).collect();
    assert!(chunks.len() > 1, "the act's marks lie in two chunks: {marks:?}");

    // The server's ground with every mark, and the walk on it. Each mark tells: without it the walk goes otherwise.
    let made = |left_out: Option<usize>| {
        let mut ground = scene.clone();
        for (k, edit) in marks.iter().enumerate() {
            if Some(k) != left_out {
                ground.apply_edit(edit.at, edit.voxel);
            }
        }
        stepped(&ground, &habitus, start, act)
    };
    let server = made(None);
    for (k, mark) in marks.iter().enumerate() {
        assert!(made(Some(k)) != server, "the walk tells nothing of {mark:?}");
    }

    let base =
        Base { tick: START_TICK, state: start, held: Held::default(), applied_seq: 0, refused_seq: 0, stalled_seq: 0 };
    // A client that has the whole walk sent and has replayed none of it.
    let sent_all = |scene: &FacetScene| {
        let mut predictor = Predictor::new();
        predictor.begin_world(16, &scene.table);
        assert_eq!(predictor.rebase(&base, START_TICK, &r, scene), Shown::Predicted(start));
        for seq in 1..=TICKS {
            predictor.record(sent(seq, act));
        }
        predictor
    };
    let judged = |predictor: &Predictor| predictor.entry(1).and_then(|e| e.judgement);
    // The replay from the same earlier state to each tick of the walk, so that no difference is walked off.
    let agrees = |predictor: &mut Predictor, scene: &FacetScene, label: ChunkPos| {
        for (tick, &there) in (START_TICK + 1..).zip(&server) {
            assert_eq!(predictor.rebase(&base, tick, &r, scene), Shown::Predicted(there), "{label:?}, tick {tick}");
        }
        assert_eq!(judged(predictor), Some(Judgement::Landed));
    };
    agrees(&mut sent_all(&scene), &scene, at.chunk());

    // One of the two chunks is not there: the replay is broken off and leaves the act unjudged and laid over nothing,
    // and once the chunk is there the replay from the same earlier state is the server's.
    for &cold in &chunks {
        let mut predictor = sent_all(&scene);
        scene.cold_ground.insert(cold);
        let end = START_TICK + u64::from(TICKS);
        assert_eq!(predictor.rebase(&base, end, &r, &scene), Shown::Authority(Why::Missing), "{cold:?}");
        assert_eq!(judged(&predictor), None, "{cold:?}");
        assert!(written_overlays(&predictor, &scene).is_empty(), "{cold:?}");
        scene.cold_ground.remove(&cold);
        agrees(&mut predictor, &scene, cold);
    }
}
