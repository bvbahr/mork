//! The horde the told near runs measure (`content/sets/horde-near.ts`): on the open field every zombie they place
//! walks about where it stands, in the band of distance from the camera it was placed in, and hunts neither player.
use super::tests::*;
use super::*;
use mork_core::content::{ClientContent, Local, ViewContent};

const SETS: [&str; 2] = ["trial-told-d256-near", "trial-told-d256-night-near-lit"];
const ZOMBIES: usize = 254;
/// Ticks the server runs before the players join: on the reference machine, whose client takes 4 s to start, and where
/// it starts at once.
const BEFORE_THE_JOIN: [u32; 2] = [135, 3];
/// Ticks they are watched for: 30 s, longer than the bench's warm-up and window together when both run at their pace.
const WATCHED: u32 = 900;
/// The slowest pace that counts as walking, in metres a second (the client's `SLOWEST_WALK_MPS`).
const WALKS_MPS: f32 = 0.2;
/// How many of them walk at any time: four fifths, as of the client's own crowd.
const WALKING: usize = 204;
/// The least and most a zombie stands over the bench's player, in metres: the field is level within a voxel about the
/// players (places.ts), and the far bands, which reach past its level square, stand on ground up to 1.3 m higher.
const OVER_M: [f32; 2] = [-0.5, 1.5];

/// Which of the bands that end at `ends` a distance falls in.
fn band(ends: &[f32], metres: f32) -> usize {
    ends.iter().filter(|&&end| metres >= end).count()
}

fn holds_its_bands(set: &str, before: u32) {
    let folder = mork_test_support::content::compiled(set);
    let view = ViewContent::load(&folder).expect("the set's view loads");
    let camera = MorkPosition::at_metres(view.camera.viewpoints[0].eye_m).expect("in the world");
    let client = ClientContent::load(&folder).expect("the set's client content loads");
    #[expect(clippy::cast_precision_loss, reason = "tens of metres")]
    let ends: Vec<f32> = client.world.actor_lod.iter().map(|level| level.from_m as f32).collect();

    let mut arena = Arena::generated(set);
    for _ in 0..before {
        arena.step_tick();
    }
    let players = [0, 1].map(|n| arena.join(n));
    arena.settle();
    let at = |arena: &Arena, actor| arena.sim.actors.get(actor).expect("actor").state;
    let banded = |arena: &Arena, actor| {
        let offset = camera.to(&at(arena, actor).position);
        band(&ends, offset.iter().map(|d| d * d).sum::<f32>().sqrt())
    };
    let feet = at(&arena, players[1]).position;
    // The players stand among the nearest, whom they may be in the way of, a metre either side of the view's middle.
    let stood = players.map(|player| (player, at(&arena, player).position));
    for (_, place) in &stood {
        let [beside, _, ahead] = camera.to(place);
        assert!((0.5..=1.5).contains(&beside.abs()) && (2.5..=3.5).contains(&ahead), "{set}: {beside}, {ahead} m");
    }
    let mobs = arena.sim.actors.iter().filter(|(handle, _)| arena.sim.mobs.is_mob(handle.id));
    let zombies: Vec<ActorHandle> = mobs.map(|(handle, _)| handle).collect();
    assert_eq!(zombies.len(), ZOMBIES, "{set}");
    let bands: Vec<usize> = zombies.iter().map(|&zombie| banded(&arena, zombie)).collect();
    let counts = [0, 1, 2].map(|of| bands.iter().filter(|&&band| band == of).count());
    assert_eq!(counts, [127, 76, 51], "{set}, {before} ticks before the join");

    for tick in 0..WATCHED {
        arena.step_tick();
        let mut walking = 0;
        for (&zombie, &band) in zombies.iter().zip(&bands) {
            assert_eq!(banded(&arena, zombie), band, "{set}: the band of {zombie:?}, {tick} ticks on");
            let state = at(&arena, zombie);
            let over = feet.to(&state.position)[1];
            assert!(
                (OVER_M[0] - 0.01..=OVER_M[1] + 0.01).contains(&over),
                "{set}: {zombie:?} is {over} m over the player, {tick} ticks on"
            );
            walking += usize::from(state.velocity[0].hypot(state.velocity[2]) >= WALKS_MPS);
        }
        assert!(walking >= WALKING, "{set}: {walking} walk, {tick} ticks on");
        for (player, place) in &stood {
            assert_eq!(at(&arena, *player).position, *place, "{set}: a player is jostled, {tick} ticks on");
        }
    }
    assert_eq!(arena.stats().mobs_hunting, 0, "{set}: a zombie hunts");
}

#[test]
fn the_told_near_horde_walks_about_in_its_bands_and_hunts_nobody() {
    for set in SETS {
        for before in BEFORE_THE_JOIN {
            holds_its_bands(set, before);
        }
    }
}
