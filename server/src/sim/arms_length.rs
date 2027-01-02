//! The horde the lit bench at arm's length measures (`content/sets/trial-horde-d256-night-lit.content.ts`): on the
//! set's slope every zombie in sight of the player who holds the flashlight, whose light shows them to it, hunts them,
//! and the horde closes in to arm's length.
use super::tests::*;
use super::*;

/// The kit's slot the bench's player takes into the hand (`--hand 1`), the flashlight's.
const FLASHLIGHT_SLOT: usize = 1;
/// Ticks the server runs before the player joins, as on the reference machine, whose client takes 4 s to start.
const BEFORE_THE_JOIN: u32 = 135;
/// Ticks from the flashlight's lighting in which the whole horde has seen the player: 3 s.
const TO_HUNT: u32 = 90;
/// Ticks more in which most of it has come: 3 s.
const TO_ARRIVE: u32 = 90;
/// Ticks it is watched for after: 20 s, the bench's window.
const WATCHED: u32 = 600;
/// The last of those ticks, in which the horde has arrived: 5 s, where the window's dearest frames lie.
const ARRIVED_FOR: u32 = 150;
/// Those of the 248 that stand farther from the player than a zombie sees, up the slope ahead: 10 to 11 m on and 5 m
/// higher, where its 12 m end. They wander and never hunt.
const UNSEEING: u64 = 3;
/// How many of the 248 have come to the player when the horde has arrived: more than the nine in ten the bench's run
/// wants in a tenth of its frames (`frame_gates::drawn_lit` of the harness).
const ARRIVED: usize = 230;
/// What counts as come to the player (the client's `ARRIVED_M`), measured level.
const ARRIVED_M: f32 = 3.0;

#[test]
fn the_lit_bench_s_horde_in_sight_hunts_its_player_and_closes_in_on_them() {
    let mut arena = Arena::generated("trial-horde-d256-night-lit");
    for _ in 0..BEFORE_THE_JOIN {
        arena.step_tick();
    }
    let kit = arena.shared.options.spawn_kit;
    let player = arena.join(0);
    // A new character holds the first slot until its first input takes up another.
    arena.sim.actors.get_mut(player).expect("player").wielded = kit.items()[0];
    arena.settle();
    arena.sim.actors.get_mut(player).expect("player").wielded = kit.items()[FLASHLIGHT_SLOT];
    let mobs = arena.sim.actors.iter().filter(|(handle, _)| arena.sim.mobs.is_mob(handle.id));
    let zombies: Vec<ActorHandle> = mobs.map(|(handle, _)| handle).collect();
    assert_eq!(zombies.len(), 248);
    let arrived = |arena: &Arena| {
        let at = |actor| arena.sim.actors.get(actor).expect("actor").state.position;
        let offsets = zombies.iter().map(|&zombie| at(player).to(&at(zombie)));
        offsets.filter(|[dx, _, dz]| dx.hypot(*dz) <= ARRIVED_M).count()
    };

    for _ in 0..TO_HUNT {
        arena.step_tick();
    }
    let mut hunted = arena.stats().mobs_hunting;
    for tick in 0..TO_ARRIVE + WATCHED {
        arena.step_tick();
        let hunting = arena.stats().mobs_hunting - hunted;
        hunted += hunting;
        assert_eq!(hunting, 248 - UNSEEING, "the zombies hunting, {tick} ticks on");
        let near = arrived(&arena);
        assert!(tick < TO_ARRIVE || near > zombies.len() / 2, "{near} have come, {tick} ticks on");
        assert!(tick < TO_ARRIVE + WATCHED - ARRIVED_FOR || near >= ARRIVED, "{near} have come, {tick} ticks on");
    }
}
