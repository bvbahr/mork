//! Hearing (slice/flow, step 1d): a hunter that lost sight of its target hears it walk on, and a mob that is not
//! hunting wakes to the nearest noise in earshot. The noises are made by the players' steps, landings and builds
//! as the sim steps them, so a course drives its players by their inputs, as a client does; and a hunt is staged
//! by what the mob sees, never by writing what it remembers.
use mork_core::build::{Look, eyes};
use mork_core::content::{KindContent, WANDER_ARRIVAL_M, WanderContent};
use mork_core::movement::{FULL_INPUT, MoveInput};
use mork_core::net::server::Input;
use mork_core::world::coords::VOXEL_METRES;

use super::tests::*;
use super::*;
use crate::block::test_block as block;
use crate::mobs::WanderPhase;

const NAVIGATOR: &str = "mork.test:navigator";
const DEAF: &str = "mork.test:deaf_navigator";

/// Facings, in the steps of a `MoveInput`'s yaw: 0 faces +z and a quarter turn faces +x.
const FACING_Z: u16 = 0;
const FACING_X: u16 = 1 << 14;
const FACING_NEG_X: u16 = 3 << 14;

/// What the player at `seat` does in the next tick: walks along `yaw` at `forward`, or stands still with 0.
pub(super) fn drive(arena: &Arena, seat: usize, yaw: u16, forward: i8, build: Option<Build>) {
    send(arena, seat, MoveInput { forward, yaw, ..MoveInput::default() }, build);
}

/// What the player at `seat` does in the next tick, whole: the keys and the actions of `input`.
pub(super) fn send(arena: &Arena, seat: usize, input: MoveInput, build: Option<Build>) {
    let tick = arena.tick + 1;
    let input = Input {
        seq: u32::try_from(tick).expect("few ticks"),
        placement: 0,
        tick,
        input,
        hand: None,
        build,
        mode: None,
    };
    assert!(arena.shared.lanes[seat].inputs.push(input));
}

/// One tick in which the player at `seat` walks along `yaw`.
fn walk(arena: &mut Arena, seat: usize, yaw: u16) {
    drive(arena, seat, yaw, FULL_INPUT, None);
    arena.step_tick();
}

/// One tick in which the players at `seats` stand still, each making `build` if it has one.
fn stand(arena: &mut Arena, seats: &[(usize, Option<Build>)]) {
    for &(seat, build) in seats {
        drive(arena, seat, FACING_Z, 0, build);
    }
    arena.step_tick();
}

pub(super) fn position_of(arena: &Arena, actor: ActorHandle) -> MorkPosition {
    arena.sim.actors.get(actor).expect("actor").state.position
}

/// Makes the player already walking along `yaw` at the kind's whole speed, as one that has walked for a while is.
pub(super) fn walking_already(arena: &mut Arena, player: ActorHandle, yaw: u16) {
    let speed = arena.shared.options.habitus_table.player().walk_speed;
    let state = &mut arena.sim.actors.get_mut(player).expect("player").state;
    let (sin, cos) = mork_core::movement::heading_sin_cos(yaw);
    state.velocity = [speed * sin, 0.0, speed * cos];
}

/// `ticks` as a count of ticks, as the sim counts them.
fn count(ticks: usize) -> u64 {
    u64::try_from(ticks).expect("a few ticks")
}

/// Whether `ticks` are no more than the `limit` of them.
fn within(ticks: usize, limit: f32) -> bool {
    f32::from(u16::try_from(ticks).expect("a few ticks")) <= limit
}

/// The target `mob` holds, as the player it hunts, where it last had it and how long it has been without it.
pub(super) fn hunted(arena: &Arena, mob: ActorHandle) -> Option<Target> {
    arena.sim.mobs.get(mob).expect("mob").target()
}

/// A placing of a block on the floor `ahead` voxels along x from the voxel under `player`.
fn placing(arena: &Arena, player: ActorHandle) -> Build {
    let feet = position_of(arena, player);
    let [x, y, z] = feet.moved([0.0, -0.25, 0.0]).expect("near").voxel();
    placing_against(arena, player, VoxelPos::new(x + 2, y, z), VoxelPos::new(x + 2, y + 1, z), "brick")
}

/// A placing by `player` of `name` at the voxel `at`, aimed at the face of the neighbouring voxel `against` that
/// faces it.
pub(super) fn placing_against(
    arena: &Arena,
    player: ActorHandle,
    against: VoxelPos,
    at: VoxelPos,
    name: &str,
) -> Build {
    let feet = position_of(arena, player);
    let centre = |voxel: VoxelPos| MorkPosition::of_voxel_centre([voxel.x, voxel.y, voxel.z]);
    let point = centre(against).moved(centre(against).to(&centre(at)).map(|part| part * 0.49)).expect("near");
    let eye = eyes(arena.shared.options.habitus_table.player(), &feet).expect("in the world");
    let look = Look::along(eye.to(&point)).expect("a direction");
    Build::Place { at, block: block(name), look }
}

pub(super) fn noises_made(arena: &Arena) -> u64 {
    arena.stats().noises_made
}

/// What the hearing kinds wander by in the courses that wake a wanderer: short legs, so that the arena's floor
/// holds the mob and the players beside it.
const WANDER: WanderContent = WanderContent { pace_m_per_s: 0.8, pause_min_s: 0.5, pause_max_s: 1.0, radius_m: 1.5 };

/// An arena whose navigator and deaf navigator wander, under a dark sky in which an empty-handed player is not seen,
/// so that only what a mob hears can wake it.
fn wandering_arena() -> Arena {
    Arena::open_with(|options| {
        options.day = dark_day();
        let wander = |kind: &mut KindContent| kind.wander = Some(WANDER);
        customize_kinds(options, [(NAVIGATOR, wander), (DEAF, wander)]);
    })
}

fn wander_phase(arena: &Arena, mob: ActorHandle) -> WanderPhase {
    arena.sim.mobs.get(mob).expect("mob").wander.expect("it wanders").phase
}

/// Steps the arena, its players standing, until `mob` is on a wander leg with some way yet to go, which it is
/// taking at its pace; the leg.
fn on_a_wander_leg(arena: &mut Arena, mob: ActorHandle) -> WanderPhase {
    for _ in 0..600 {
        arena.step_tick();
        let actor = arena.sim.actors.get(mob).expect("mob");
        let phase = wander_phase(arena, mob);
        if let WanderPhase::Walking { goal, .. } = phase {
            let [dx, _, dz] = actor.state.position.to(&goal);
            if dx.hypot(dz) > WANDER_ARRIVAL_M + 0.4 && actor.state.velocity[0].hypot(actor.state.velocity[2]) > 0.3 {
                assert!(!actor.chasing && hunted(arena, mob).is_none(), "a wanderer hunts nothing");
                return phase;
            }
        }
    }
    panic!("the mob never took a wander leg");
}

/// How a mob that wanders and hunts nothing fares with a player that walks along z from behind it, from `gap`
/// metres short of where the first step lands, which leaves the player's step noise `gap` metres from the mob, on
/// the tick after the mob took a wander leg. The target the mob holds then, if it does, and the leg it was on and
/// is on.
struct Wakes {
    target: Option<Target>,
    chasing: bool,
    before: WanderPhase,
    after: WanderPhase,
}

fn wakes(kind: &str, gap: f32) -> Wakes {
    let step = {
        // How far a tick of walking at the kind's speed takes the player.
        let mut probe = Arena::open();
        let player = probe.add_player(0, 0.0, -20.0);
        probe.settle();
        walking_already(&mut probe, player, FACING_Z);
        let before = position_of(&probe, player);
        walk(&mut probe, 0, FACING_Z);
        before.to(&position_of(&probe, player))[2]
    };
    let mut arena = wandering_arena();
    let player = arena.add_player(0, 0.0, -3.0);
    arena.settle();
    let mob = arena.add_mob(kind, 0.0, 0.0);
    let before = on_a_wander_leg(&mut arena, mob);
    // Behind the mob, wherever its leg has taken it.
    let at = position_of(&arena, mob);
    arena.sim.actors.get_mut(player).expect("player").state.position = at.moved([0.0, 0.0, -gap - step]).expect("near");
    walking_already(&mut arena, player, FACING_Z);
    let noises = noises_made(&arena);
    walk(&mut arena, 0, FACING_Z);
    assert_eq!(noises_made(&arena), noises + 1, "a step at the walk's speed is a noise");
    let target = hunted(&arena, mob);
    if let Some(target) = target {
        assert_eq!(target.handle, player, "it hunts who made the noise");
        assert_eq!(target.last_seen, position_of(&arena, player), "from where they made it");
        assert_eq!(target.ticks_unseen, 0);
    }
    Wakes { target, chasing: arena.sim.actors.get(mob).expect("mob").chasing, before, after: wander_phase(&arena, mob) }
}

#[test]
fn a_wandering_mob_wakes_to_a_step_a_centimetre_inside_its_range_and_not_a_centimetre_outside_it() {
    let radius = 6.0;
    // The noise takes the mob off its leg, which it neither takes up nor spends while it hunts.
    let woken = wakes(NAVIGATOR, radius - 0.01);
    assert!(woken.target.is_some() && woken.chasing, "woken a centimetre inside");
    assert_eq!(woken.after, woken.before, "the noise has it over the wander, which stands as it was");

    // What does not hear it goes on along its leg, towards the same goal and a tick nearer its end.
    let goes_on = |woken: &Wakes| {
        let (WanderPhase::Walking { goal, ticks_left, .. }, WanderPhase::Walking { goal: now, ticks_left: left, .. }) =
            (woken.before, woken.after)
        else {
            return false;
        };
        woken.target.is_none() && !woken.chasing && now == goal && left < ticks_left
    };
    assert!(goes_on(&wakes(NAVIGATOR, radius + 0.01)), "not woken a centimetre outside it, it wanders on");
    assert!(goes_on(&wakes(DEAF, 1.0)), "a deaf one is not woken at any range, and wanders on");
}

#[test]
fn a_character_rejoining_makes_no_landing_noise_standing_and_one_on_landing_where_its_ground_was_dug_away() {
    for dug in [false, true] {
        let mut arena = Arena::open();
        let player = arena.add_player(0, 0.0, 0.0);
        arena.settle();
        // As the character table keeps it: where it stood, at rest and not grounded, the ground a thing to find.
        let saved = ActorState { grounded: false, ..arena.sim.actors.get(player).expect("player").state };
        if dug {
            let (cx, cz) = arena.centre;
            for (dx, dz) in (-2..=2).flat_map(|dx| (-2..=2).map(move |dz| (dx, dz))) {
                let at = VoxelPos::new(cx + dx, arena.floor_y, cz + dz);
                assert!(arena.sim.edit(at, mork_core::world::block::AIR, &arena.shared).is_ok(), "an edit at {at:?}");
            }
        }
        let habitus = arena.shared.options.habitus_table.player();
        let rejoined = rejoin_state(saved, habitus, &arena.sim.store, &arena.shared.options.blocks);
        assert_eq!(rejoined.grounded, !dug, "grounded where there is ground under it");
        arena.sim.actors.get_mut(player).expect("player").state = rejoined;

        let grounded = |arena: &Arena| arena.sim.actors.get(player).expect("player").state.grounded;
        let mut ticks = 0;
        loop {
            stand(&mut arena, &[(0, None)]);
            ticks += 1;
            if grounded(&arena) {
                break;
            }
            assert_eq!(noises_made(&arena), 0, "no noise while it falls (tick {ticks})");
            assert!(ticks < 200, "it lands");
        }
        if dug {
            assert!(ticks > 1, "it fell for some ticks before it landed");
            assert_eq!(noises_made(&arena), 1, "and the landing is the one noise");
        } else {
            assert_eq!(
                (ticks, noises_made(&arena)),
                (1, 0),
                "standing where it was left, its first step is no landing"
            );
        }
    }
}

#[test]
fn a_mob_that_sees_a_player_hunts_the_one_it_sees_and_not_the_one_it_hears() {
    let mut arena = Arena::open();
    // The seen is 6 m ahead, in the mob's view, and the walker is 3 m behind, nearer but unseen.
    let seen = arena.add_player(0, 0.0, 6.0);
    let walker = arena.add_player(1, 0.0, -3.0);
    arena.settle();
    let mob = arena.add_mob(NAVIGATOR, 0.0, 0.0);
    // On the tick of the seen player's look, so that both reach the mob at once; the walker sets off on that tick, as
    // its steps before would reach the mob first.
    arena.run_until_look(seen, |arena| stand(arena, &[(0, None), (1, None)]));
    walking_already(&mut arena, walker, FACING_X);
    let noises = noises_made(&arena);
    drive(&arena, 0, FACING_Z, 0, None);
    walk(&mut arena, 1, FACING_X);
    assert_eq!(noises_made(&arena), noises + 1);
    assert_eq!(hunted(&arena, mob).map(|target| target.handle), Some(seen));
}

#[test]
fn one_noise_wakes_a_mob_which_hunts_from_where_it_was_made_remembers_it_and_forgets_after_give_up() {
    let mut arena = wandering_arena();
    // 7 m behind the mob, which wanders and sees nothing in the dark, in earshot of a build (14 m) and not of a step
    // (6 m), and a wall across the arena behind the builder.
    let builder = arena.add_player(0, 0.0, -7.0);
    arena.settle();
    let (cx, cz) = arena.centre;
    for dx in -16..=16 {
        for dy in 1..=4 {
            let _ = arena.sim.edit(VoxelPos::new(cx + dx, arena.floor_y + dy, cz - 8), block("stone"), &arena.shared);
        }
    }
    let mob = arena.add_mob(NAVIGATOR, 0.0, 0.0);
    let give_up = arena.sim.mobs.get(mob).expect("mob").hunt.expect("it hunts").give_up_ticks;
    assert!(hunted(&arena, mob).is_none());
    let leg = on_a_wander_leg(&mut arena, mob);
    assert_eq!(noises_made(&arena), 0, "standing still is silent");

    let placing = placing(&arena, builder);
    let place = position_of(&arena, builder);
    stand(&mut arena, &[(0, Some(placing))]);
    assert!(
        arena.sim.actors.get(mob).expect("mob").chasing && wander_phase(&arena, mob) == leg,
        "the noise has it hunting over the leg it was on, which stands as it was"
    );
    let denials: Vec<_> = arena.stats().denials().collect();
    assert_eq!(arena.stats().placings_applied, 1, "{denials:?} {}", arena.stats().builds_stalled);
    assert_eq!(noises_made(&arena), 1, "one placing, one noise");
    let target = hunted(&arena, mob).expect("woken on the tick of the noise");
    assert_eq!((target.handle, target.last_seen, target.ticks_unseen), (builder, place, 0));
    assert_eq!(arena.stats().mobs_woken_by_hearing, 1);
    assert_eq!(arena.stats().noises_heard, 1, "the one noise was heard once");

    // Nothing more is heard, so what it remembers stays and runs out.
    for unseen in 1..give_up {
        stand(&mut arena, &[(0, None)]);
        let held = hunted(&arena, mob).expect("remembers until give_up_s");
        assert_eq!((held.last_seen, held.ticks_unseen), (place, unseen), "unseen tick {unseen}");
    }
    stand(&mut arena, &[(0, None)]);
    assert!(hunted(&arena, mob).is_none(), "forgets at give_up_s, within a tick");
    assert_eq!(arena.stats().noises_heard, 1);
    assert!(!arena.sim.actors.get(mob).expect("mob").chasing, "no longer chasing");
    on_a_wander_leg(&mut arena, mob);
}

#[test]
fn a_mob_woken_by_two_players_takes_the_nearer_and_at_equal_range_the_lower_actor_id_and_the_same_each_run() {
    // `seats` are the seats of the player created first and second: in order or reversed.
    let run = |dz: [f32; 2], seats: [usize; 2]| {
        let mut arena = Arena::open();
        let first = arena.add_player(seats[0], -1.0, dz[0]);
        let second = arena.add_player(seats[1], 1.0, dz[1]);
        assert!(first.id < second.id);
        arena.settle();
        let mob = arena.add_mob(NAVIGATOR, 0.0, 0.0);
        // Towards each other, so that a pair at one distance by z stays at one distance from the mob.
        walking_already(&mut arena, first, FACING_X);
        walking_already(&mut arena, second, FACING_NEG_X);
        drive(&arena, seats[1], FACING_NEG_X, FULL_INPUT, None);
        walk(&mut arena, seats[0], FACING_X);
        assert_eq!(noises_made(&arena), 2, "two noises in the tick");
        let target = hunted(&arena, mob).expect("woken");
        (target.handle == first, target.handle == second, target.last_seen)
    };
    // Behind the mob, at 4 m and 5 m by z, along which neither walks, so that each noise is as far as its player.
    let (nearer_first, _, _) = run([-4.0, -5.0], [0, 1]);
    assert!(nearer_first, "the nearer is the first");
    let (_, nearer_second, _) = run([-5.0, -4.0], [0, 1]);
    assert!(nearer_second, "the nearer is the second");
    // At the same distance from the mob (a mirror image about the line through it), the lower id wins, whichever
    // seat it has.
    let tied = run([-4.0, -4.0], [0, 1]);
    assert!(tied.0, "the lower id wins a tie");
    assert_eq!(tied, run([-4.0, -4.0], [0, 1]), "and the same each run");
    assert!(run([-4.0, -4.0], [1, 0]).0, "the lower id wins a tie though its seat is the later");
}

#[test]
fn a_hunter_keeps_its_target_when_another_player_it_never_saw_makes_the_nearer_noise_and_follows_its_own() {
    let mut arena = Arena::open();
    // The target is seen 2.5 m ahead, then goes where the mob will not see it again: behind it, 4 m off. The other
    // stands behind it too, nearer, and walks.
    let target_player = arena.add_player(0, 0.0, 2.5);
    let other = arena.add_player(1, 3.0, -3.0);
    arena.settle();
    let mob = arena.add_mob(NAVIGATOR, 0.0, 0.0);
    let ahead = position_of(&arena, target_player);
    {
        let state = &mut arena.sim.actors.get_mut(mob).expect("mob").state;
        state.yaw = steer_towards(&state.position, &ahead, 0.0, false, state.yaw).yaw;
    }
    arena.step_to_look(target_player);
    let held = hunted(&arena, mob).expect("seen");
    assert_eq!(held.handle, target_player);
    let seen_at = held.last_seen;

    arena.sim.actors.get_mut(target_player).expect("player").state = arena.standing_at(-4.0, -3.0);
    let ticks = 6;
    walking_already(&mut arena, other, FACING_X);
    // Until the look that fails the mob holds its sight; the count starts at that one.
    let mut walked = 0;
    arena.run_until_look(target_player, |arena| {
        drive(arena, 0, FACING_Z, 0, None);
        walk(arena, 1, FACING_X);
        walked += 1;
        let held = hunted(arena, mob).expect("still hunting");
        assert_eq!((held.handle, held.last_seen, held.ticks_unseen), (target_player, seen_at, 0), "held till the look");
    });
    for unseen in 1..=ticks {
        drive(&arena, 0, FACING_Z, 0, None);
        walk(&mut arena, 1, FACING_X);
        walked += 1;
        let held = hunted(&arena, mob).expect("still hunting");
        assert_eq!(held.handle, target_player);
        assert_eq!(
            (held.last_seen, held.ticks_unseen),
            (seen_at, unseen),
            "the other's noise is not heard: tick {unseen}"
        );
    }
    assert_eq!(noises_made(&arena), walked, "though it made one a tick, nearer than the target");
    assert_eq!(arena.stats().noises_heard, 0);

    // The target's own step moves the place and starts the count again.
    walking_already(&mut arena, target_player, FACING_X);
    drive(&arena, 1, FACING_Z, 0, None);
    walk(&mut arena, 0, FACING_X);
    let held = hunted(&arena, mob).expect("still hunting");
    assert_eq!(held.last_seen, position_of(&arena, target_player), "the place is where the step was made");
    assert_eq!(held.ticks_unseen, 0, "and the count starts again");
    assert_eq!(arena.stats().targets_reacquired_by_hearing, 1);
}

#[test]
fn a_hunter_that_hears_nothing_forgets_its_target_as_before_and_a_deaf_one_hears_nothing() {
    for kind in [NAVIGATOR, DEAF] {
        let mut arena = Arena::open();
        let player = arena.add_player(0, 0.0, 2.5);
        arena.settle();
        let mob = arena.add_mob(kind, 0.0, 0.0);
        let ahead = position_of(&arena, player);
        {
            let state = &mut arena.sim.actors.get_mut(mob).expect("mob").state;
            state.yaw = steer_towards(&state.position, &ahead, 0.0, false, state.yaw).yaw;
        }
        arena.step_to_look(player);
        assert!(hunted(&arena, mob).is_some());
        // Behind the mob and out of its view, walking in earshot for a while.
        arena.sim.actors.get_mut(player).expect("player").state = arena.standing_at(-3.0, -2.0);
        walking_already(&mut arena, player, FACING_X);
        // Through the look that fails, where the count starts, and four ticks after it.
        arena.run_until_look(player, |arena| walk(arena, 0, FACING_X));
        for _ in 0..5 {
            walk(&mut arena, 0, FACING_X);
        }
        let held = hunted(&arena, mob).expect("hunting");
        if kind == NAVIGATOR {
            assert_eq!(held.ticks_unseen, 0, "heard on the last tick");
        } else {
            assert_eq!(held.ticks_unseen, 5, "not heard");
        }
    }
}

/// The chunk the course's places lie in, as voxel offsets from the arena's centre, and voxels of its own.
struct Ground {
    /// The offsets of the chunk's low corner from the arena's centre.
    bx: i32,
    bz: i32,
}

impl Ground {
    fn of(arena: &Arena) -> Self {
        Self { bx: -arena.centre.0.rem_euclid(16), bz: -arena.centre.1.rem_euclid(16) }
    }

    /// Metres from the arena's centre of the middle of the voxel `u` along x and `v` along z from the chunk's corner.
    fn metres(&self, u: i32, v: i32) -> [f32; 2] {
        let m = |voxels: i32| f32::from(i16::try_from(voxels).expect("a few voxels")) * 0.5;
        [m(self.bx + u), m(self.bz + v)]
    }

    fn set(&self, arena: &mut Arena, u: i32, v: i32, y: i32, with: &str) {
        let at = VoxelPos::new(arena.centre.0 + self.bx + u, arena.floor_y + y, arena.centre.1 + self.bz + v);
        let block = if with.is_empty() { mork_core::world::block::AIR } else { block(with) };
        assert!(arena.sim.edit(at, block, &arena.shared).is_ok(), "an edit at {at:?}");
    }

    /// Where the voxel `u`, `v` of the floor's top is, as a place to stand.
    fn place(&self, arena: &Arena, u: i32, v: i32) -> MorkPosition {
        MorkPosition::of_voxel_centre([arena.centre.0 + self.bx + u, arena.floor_y + 1, arena.centre.1 + self.bz + v])
            .moved([0.0, 1e-3 - 0.25, 0.0])
            .expect("in world")
    }

    /// Where the point `at` of the floor is, in voxels from the middle of the chunk's corner voxel.
    fn spot(&self, arena: &Arena, at: [f32; 2]) -> MorkPosition {
        self.place(arena, 0, 0).moved([at[0] * VOXEL_METRES, 0.0, at[1] * VOXEL_METRES]).expect("in world")
    }
}

/// The pursuer's side of the wall and the hall behind it, in voxels of the chunk the places lie in: a wall along
/// x at -1 and 0 with a glass window at `WINDOW` and a doorway at `DOORWAY` (the way round), and in the hall a
/// second wall along z at `INNER` with a doorway at `INNER_DOORWAY`, beyond which the player's hiding place lies.
const WINDOW: [i32; 2] = [2, 3];
const DOORWAY: [i32; 2] = [6, 7];
const INNER: [i32; 2] = [8, 9];
const INNER_DOORWAY: [i32; 2] = [7, 8];
/// Where the mob waits, facing the hall through the window, and where the player is seen from.
const MOB_AT: [i32; 2] = [-6, 3];
const SEEN_AT: [i32; 2] = [8, 3];
/// Where the player is out of sight, and where it walks on to and stops.
const HIDDEN_AT: [i32; 2] = [10, 12];
const STOPS_AT: [i32; 2] = [3, 14];
/// Where a mob that is woken waits, with its back to the doorway.
const WAKER_AT: [i32; 2] = [-3, 7];
const BAFFLE_U: [i32; 2] = [3, 4];
const BAFFLE_V: [i32; 2] = [4, 8];
/// The walk's pace, in `MoveInput`'s units: 2.4 m/s, over the 2 m/s a step is heard from.
const PACE: i8 = 60;

struct Hall {
    arena: Arena,
    ground: Ground,
    player: ActorHandle,
    mob: ActorHandle,
    /// A mob of the hearing kind that waits behind the wall, out of the player's sight, if the course has one.
    waker: Option<ActorHandle>,
}

impl Hall {
    fn built(kind: &str, waker: bool) -> Self {
        let mut arena = Arena::open();
        let ground = Ground::of(&arena);
        let [dx, dz] = ground.metres(SEEN_AT[0], SEEN_AT[1]);
        let player = arena.add_player(0, dx, dz);
        arena.settle();
        for u in -14..=18 {
            for v in -3..=18 {
                ground.set(&mut arena, u, v, 0, "stone");
                for y in 1..=8 {
                    ground.set(&mut arena, u, v, y, "");
                }
            }
        }
        let within = |at: i32, range: [i32; 2]| (range[0]..=range[1]).contains(&at);
        for v in -3..=18 {
            for u in [-1, 0] {
                let with = if within(v, WINDOW) {
                    "glass"
                } else if within(v, DOORWAY) {
                    ""
                } else {
                    "stone"
                };
                for y in 1..=4 {
                    ground.set(&mut arena, u, v, y, with);
                }
            }
        }
        for v in INNER[0]..=INNER[1] {
            for u in (1..=18).filter(|&u| !within(u, INNER_DOORWAY)) {
                for y in 1..=4 {
                    ground.set(&mut arena, u, v, y, "stone");
                }
            }
        }
        if waker {
            // A baffle behind the doorway, which hides the hall from whoever stands at it.
            for (u, v) in (BAFFLE_U[0]..=BAFFLE_U[1]).flat_map(|u| (BAFFLE_V[0]..=BAFFLE_V[1]).map(move |v| (u, v))) {
                for y in 1..=4 {
                    ground.set(&mut arena, u, v, y, "stone");
                }
            }
        }
        let [dx, dz] = ground.metres(MOB_AT[0], MOB_AT[1]);
        let mob = arena.add_mob(kind, dx, dz);
        arena.sim.actors.get_mut(mob).expect("mob").state.yaw = FACING_X;
        let waker = waker.then(|| {
            let [dx, dz] = ground.metres(WAKER_AT[0], WAKER_AT[1]);
            let waker = arena.add_mob(NAVIGATOR, dx, dz);
            arena.sim.actors.get_mut(waker).expect("mob").state.yaw = FACING_NEG_X;
            waker
        });
        Self { arena, ground, player, mob, waker }
    }
}

/// The most ticks a course stages while it waits for a first heading or route. Its ground is built beforehand or
/// part of it is, so it holds nothing of the budget on cold ground: `doorway.rs` does.
const STAGING_TICKS: u64 = 600;

/// One tick of a course after the player left the mob's sight.
#[derive(Clone, Copy, Debug)]
struct After {
    held: Option<Target>,
    /// Whether the mob heard a noise this tick.
    heard: bool,
    /// Whether this tick's look saw the player.
    saw: bool,
    mob: MorkPosition,
    player: MorkPosition,
    graph_units: u64,
}

/// What a course of the hall came to: the mob's places while the player was kept in its view, where the player
/// was last seen, and each tick after it left.
struct Course {
    staging: Vec<MorkPosition>,
    seen_at: MorkPosition,
    /// The place of the chunk's corner voxel, which the course's voxels count from.
    corner: MorkPosition,
    /// The work units navigation had spent on graphs when the player left sight.
    graph_units: u64,
    after: Vec<After>,
    /// The index in `after` of the tick the player first stood where it stops, if it moved on.
    stopped: Option<usize>,
    player: ActorHandle,
    reach: f32,
    arrive_m: f32,
    walk_speed: f32,
    give_up: u64,
    tick_hz: u32,
}

/// The course: a mob of `kind` that sees the player through the window until it has a route, the player then out of
/// its sight, from the first tick after which it walks on to where it stops if `moves_on`, and stands still if not;
/// for as long as the mob remembers, and a while after.
fn course(kind: &str, moves_on: bool) -> Course {
    let mut hall = Hall::built(kind, false);
    let (arena, ground, player, mob) = (&mut hall.arena, &hall.ground, hall.player, hall.mob);
    // A field is built only as far as its followers, so the course builds the ground it walks over beforehand: that
    // of a whole field for each place the mob, the player and where it stops stand at.
    let kind = arena.sim.actors.get(mob).expect("mob").kind;
    for [u, v] in [MOB_AT, SEEN_AT, STOPS_AT] {
        let at = ground.place(arena, u, v);
        arena.sim.navigation.as_mut().expect("navigation").warm_field(&arena.sim.residency, kind, &at);
    }
    let mut staging = Vec::new();
    // Until its first look at the player the mob has no sight of them.
    arena.run_until_look(player, |arena| {
        stand(arena, &[(0, None)]);
        staging.push(position_of(arena, mob));
    });
    while !arena.headed(mob) {
        assert!(
            arena.tick < STAGING_TICKS,
            "the mob has a heading while the player is in its sight, within {STAGING_TICKS} ticks"
        );
        stand(arena, &[(0, None)]);
        staging.push(position_of(arena, mob));
        let held = hunted(arena, mob).expect("it sees the player through the window");
        assert_eq!((held.handle, held.ticks_unseen), (player, 0), "the mob senses the player by sight, staged so");
    }
    let seen_at = position_of(arena, player);

    // The graphs a route over the places needs are built by now: those of the chunks the mob, the player and where
    // it stops stand in, and the work they took is not asked for again.
    let routes = arena.sim.navigation.as_ref().expect("navigation");
    for [u, v] in [MOB_AT, SEEN_AT, STOPS_AT] {
        let at = ground.place(arena, u, v);
        let [x, y, z] = at.voxel();
        let chunk = ChunkPos::new(x >> 4, y >> 4, z >> 4);
        let column = usize::try_from((z & 15) * 16 + (x & 15)).expect("a column");
        assert!(
            routes.cells_of(&arena.sim.residency, 0, chunk, column).is_some(),
            "the graph of the chunk of {u},{v} is built when the player leaves sight"
        );
    }
    let graph_units = arena.stats().nav.graph_units;

    let hidden = ground.place(arena, HIDDEN_AT[0], HIDDEN_AT[1]);
    arena.sim.actors.get_mut(player).expect("player").state.position = hidden;
    let goal = ground.place(arena, STOPS_AT[0], STOPS_AT[1]);
    let kind_number = arena.sim.actors.get(mob).expect("mob").kind;
    let habitus = arena.shared.options.habitus_table.of(kind_number).expect("habitus");
    let (reach, walk_speed) = (habitus.reach, habitus.walk_speed);
    let arrive_m = arena.shared.options.hunt_table.of(kind_number).expect("it hunts").arrive_m;
    let give_up = arena.sim.mobs.get(mob).expect("mob").hunt.expect("it hunts").give_up_ticks;
    let mut after = Vec::new();
    let mut stopped = None;
    // The mob holds its sight until the player's next look, which is the first that fails: what comes after the player
    // left is counted from it.
    arena.run_until_look(player, |arena| {
        drive(arena, 0, FACING_Z, 0, None);
        arena.step_tick();
        let held = hunted(arena, mob).expect("it holds its sight");
        assert_eq!((held.handle, held.last_seen, held.ticks_unseen), (player, seen_at, 0), "until the look");
    });
    for n in 0..give_up + 150 {
        let steer = steer_towards(&position_of(arena, player), &goal, 0.1, false, 0);
        if moves_on && n > 0 && steer.forward != 0 {
            drive(arena, 0, steer.yaw, PACE, None);
        } else {
            drive(arena, 0, FACING_Z, 0, None);
            if moves_on && n > 0 && stopped.is_none() {
                stopped = Some(after.len());
            }
        }
        let heard_before = arena.stats().noises_heard;
        arena.step_tick();
        after.push(After {
            held: hunted(arena, mob),
            heard: arena.stats().noises_heard > heard_before,
            saw: arena.saw_at(mob, player),
            mob: position_of(arena, mob),
            player: position_of(arena, player),
            graph_units: arena.stats().nav.graph_units,
        });
    }
    let tick_hz = arena.shared.options.content.tick_hz;
    let corner = ground.place(arena, 0, 0);
    Course {
        staging,
        seen_at,
        corner,
        graph_units,
        after,
        stopped,
        player,
        reach,
        arrive_m,
        walk_speed,
        give_up,
        tick_hz,
    }
}

/// The length in metres of the way the mob takes from `from`, in voxels from the chunk's corner, to where the player
/// stops, worked by hand: out through the doorway of the wall and in through that of the hall's, each by its middle.
fn hand_measured_metres(from: [f32; 2]) -> f32 {
    let middle = |range: [i32; 2]| f32::from(i16::try_from(range[0] + range[1]).expect("a few voxels")) / 2.0;
    let voxel = |at: i32| f32::from(i16::try_from(at).expect("a few voxels"));
    // A voxel's middle is its number: its edges are half a voxel to either side.
    let doorway = [-0.5, middle(DOORWAY)];
    let inner = [middle(INNER_DOORWAY), middle(INNER)];
    let end = [voxel(STOPS_AT[0]), voxel(STOPS_AT[1])];
    let leg = |a: [f32; 2], b: [f32; 2]| (b[0] - a[0]).hypot(b[1] - a[1]);
    (leg(from, doorway) + leg(doorway, inner) + leg(inner, end)) * VOXEL_METRES
}

impl Course {
    /// Whether the mob came within `within` metres of `place` across the floor at the tick `at`.
    fn near(&self, at: usize, place: &MorkPosition, within: f32) -> bool {
        let d = self.after[at].mob.to(place);
        d[0].hypot(d[2]) <= within
    }

    /// The first tick the mob came within `within` metres of `place`.
    fn arrived(&self, place: &MorkPosition, within: f32) -> Option<usize> {
        (0..self.after.len()).find(|&at| self.near(at, place, within))
    }

    /// What a mob that hears nothing does from the tick the player left: stands before where it last saw it, and
    /// forgets at `give_up_s`, within a tick.
    fn forgets_at_give_up(&self) {
        let give_up = usize::try_from(self.give_up).expect("a few ticks");
        let first = self.after[0].held.expect("it holds its target on the first tick it is unseen");
        assert_eq!((first.handle, first.last_seen, first.ticks_unseen), (self.player, self.seen_at, 1));
        assert!(self.after.iter().all(|tick| !tick.heard), "it hears nothing");
        for (n, tick) in self.after.iter().enumerate() {
            let unseen = n + 1;
            match (unseen < give_up, tick.held) {
                (true, Some(held)) => assert_eq!((held.last_seen, held.ticks_unseen), (self.seen_at, count(unseen))),
                (false, None) if unseen >= give_up => {}
                (remembers, held) => panic!("unseen tick {unseen}: remembers {remembers}, holds {held:?}"),
            }
        }
        let stood = self.arrived(&self.seen_at, self.arrive_m).expect("it went where it last saw the player");
        assert!(stood < give_up, "and stood there before it forgot");
    }

    /// What a mob that hears its target walk on does: the place it remembers is each noise's, the count starts
    /// again with it, and by the time it sees the target again it has gone round the wall to where it stopped.
    fn follows_the_steps(&self, goal: &MorkPosition) {
        let first = self.after[0].held.expect("it holds its target on the first tick it is unseen");
        assert_eq!((first.handle, first.last_seen, first.ticks_unseen), (self.player, self.seen_at, 1));
        let stopped = self.stopped.expect("the player moves on and stops");
        let first_heard = self.after.iter().position(|tick| tick.heard).expect("it hears the player walk on");
        assert!(first_heard > 0, "not on the first unseen tick, which the player spends standing");

        let mut place = self.seen_at;
        let mut unseen = 0;
        let mut last_heard = first_heard;
        for (n, tick) in self.after.iter().enumerate().take(stopped) {
            let held = tick.held.expect("it holds its target for as long as the player walks");
            assert_eq!(held.handle, self.player);
            if tick.heard {
                (place, unseen, last_heard) = (tick.player, 0, n);
            } else {
                unseen += 1;
            }
            assert_eq!(
                (held.last_seen, held.ticks_unseen),
                (place, unseen),
                "at tick {n} after leaving, heard {}",
                tick.heard
            );
        }
        assert!(self.after[first_heard].mob != self.after[first_heard - 1].mob, "it is walking when it first hears");
        let heard = self.after.iter().filter(|tick| tick.heard).count();
        assert!(heard >= 10, "it hears the steps a good while: {heard}");
        assert_eq!(last_heard + 1, stopped, "it hears the last step the player takes");

        // From then on it remembers the last place it heard, until it sees the player.
        let seen = (stopped..self.after.len()).find(|&n| self.after[n].saw).expect("it sees the player again");
        for tick in &self.after[stopped..seen] {
            let held = tick.held.expect("it holds its target until it sees the player");
            assert!(!tick.heard);
            assert_eq!(held.last_seen, place, "the place stays at the last noise");
            assert!(held.ticks_unseen < self.give_up);
        }
        assert!(self.after[..seen].iter().all(|tick| !tick.saw), "sight returns only once it has gone round the wall");
        let arrived = self.arrived(goal, self.reach).expect("it came within reach of where the player stopped");
        let ticks = |seconds: f32| seconds * f32::from(u16::try_from(self.tick_hz).expect("a rate"));
        let from = self.corner.to(&self.after[first_heard].mob);
        let length = hand_measured_metres([from[0] * 2.0, from[2] * 2.0]);
        let allowed = ticks(1.5 * length / self.walk_speed + 2.0);
        assert!(
            within(arrived - first_heard, allowed),
            "within 1.5 x {length} m / {} m/s + 2 s of the first heard tick: arrived {} after {allowed}",
            self.walk_speed,
            arrived - first_heard
        );
        assert!(
            self.after.iter().all(|tick| tick.graph_units == self.graph_units),
            "no graph is built from the player leaving"
        );
    }
}

#[test]
fn a_hunter_that_lost_sight_follows_the_steps_of_its_target_round_the_wall_to_where_it_stops() {
    let hearing = course(NAVIGATOR, true);
    let deaf = course(DEAF, true);
    let silent = course(NAVIGATOR, false);
    assert_eq!(hearing.staging, deaf.staging, "the staging is the same tick for tick for the deaf one");
    assert_eq!(hearing.staging, silent.staging, "and for the same one when the player stays");
    let goal = hearing.after.last().expect("ticks").player;
    hearing.follows_the_steps(&goal);

    // The same walk, heard by none, goes where the player was seen and no farther; and a hunter that hears the
    // player stand still goes there too.
    deaf.forgets_at_give_up();
    assert!(deaf.arrived(&goal, deaf.reach).is_none(), "the deaf one does not come within reach of where it stops");
    silent.forgets_at_give_up();
}

/// Where the woken mob's way to the last place it hears the player at turns: the doorway of the wall and the baffle's
/// south corner, in voxels from the chunk's corner.
const WAKER_WAY: [[f32; 2]; 2] = [[-0.5, 6.5], [2.5, 3.0]];
/// The waking walk: in along the south of the baffle, where the player is out of the doorway's view, as far as it
/// is heard, and then back out along it, to out of the woken mob's earshot.
const WAKING_WALK: [[f32; 2]; 3] = [[14.0, 1.0], [6.0, 1.0], [17.0, 1.0]];
/// How many ticks the player walks on past the last noise the waker hears, before it is gone from the floor.
const UNHEARD_STEPS: usize = 12;
/// Where the player is put then, out of sight of anywhere the woken mob goes: where a player who walked on would be
/// by the time the mob came round the baffle and saw it.
const HIDING_AT: [i32; 2] = [17, 14];

/// One tick of the waking course.
struct Woken {
    held: Option<Target>,
    heard: bool,
    saw: bool,
    route: bool,
    mob: MorkPosition,
    player: MorkPosition,
    units: u64,
}

impl Woken {
    /// The waker's tick that `arena` just stepped, with the noises heard before it at `heard_before`.
    fn of(arena: &Arena, waker: ActorHandle, player: ActorHandle, heard_before: u64) -> Self {
        Self {
            held: hunted(arena, waker),
            heard: arena.stats().noises_heard > heard_before,
            saw: arena.saw_at(waker, player),
            route: arena.sim.navigation.as_ref().expect("navigation").route_of(usize::from(waker.id)).is_some(),
            mob: position_of(arena, waker),
            player: position_of(arena, player),
            units: arena.stats().nav.graph_units,
        }
    }
}

/// Where the waking walk ends, as a voxel of the floor.
const WAKING_END: [i32; 2] = [6, 1];

/// The waker's graphs for the waking course: a deaf navigator takes a route to the player it sees through the window,
/// then forgets it and its field is released, with the player standing out of earshot where it stops.
fn warm_the_graphs(hall: &mut Hall, waker: ActorHandle) {
    let (ground, player, deaf) = (&hall.ground, hall.player, hall.mob);
    let arena = &mut hall.arena;
    // A field is built only as far as its followers, so the ground the walk goes over is built beforehand.
    let kind = arena.sim.actors.get(waker).expect("mob").kind;
    for [u, v] in [WAKER_AT, WAKING_END, STOPS_AT] {
        let at = ground.place(arena, u, v);
        arena.sim.navigation.as_mut().expect("navigation").warm_field(&arena.sim.residency, kind, &at);
    }
    while arena.stats().nav.routes_adopted == 0 {
        assert!(arena.tick < STAGING_TICKS, "the deaf mob has a route within {STAGING_TICKS} ticks of sight");
        stand(arena, &[(0, None)]);
        assert!(hunted(arena, waker).is_none(), "the waker is not woken by a player standing still");
    }
    let stops = ground.place(arena, STOPS_AT[0], STOPS_AT[1]);
    arena.sim.actors.get_mut(player).expect("player").state.position = stops;
    while hunted(arena, deaf).is_some() || arena.stats().nav.slots_in_use > 0 {
        assert!(arena.tick < 2 * STAGING_TICKS, "the deaf mob forgets and its field is released");
        stand(arena, &[(0, None)]);
    }
    let routes = arena.sim.navigation.as_ref().expect("navigation");
    for [u, v] in [WAKER_AT, WAKING_END, STOPS_AT] {
        let [x, y, z] = ground.place(arena, u, v).voxel();
        let column = usize::try_from((z & 15) * 16 + (x & 15)).expect("a column");
        assert!(
            routes.cells_of(&arena.sim.residency, 0, ChunkPos::new(x >> 4, y >> 4, z >> 4), column).is_some(),
            "the graph of the chunk of {u},{v} is built before the player walks"
        );
    }
    assert_eq!(hunted(arena, waker).map(|t| t.handle), None);
    assert!(routes.route_of(usize::from(waker.id)).is_none());
}

/// The waking walk, from a place the waker is out of earshot of, in and back out, ending `UNHEARD_STEPS` ticks of
/// walking after the last noise the waker hears; one `Woken` a tick.
fn walk_in_and_out(arena: &mut Arena, ground: &Ground, player: ActorHandle, waker: ActorHandle) -> Vec<Woken> {
    arena.sim.actors.get_mut(player).expect("player").state.position = ground.spot(arena, WAKING_WALK[0]);
    let mut ticks: Vec<Woken> = Vec::new();
    let mut unheard = 0;
    for goal in &WAKING_WALK[1..] {
        let goal = ground.spot(arena, *goal);
        while unheard < UNHEARD_STEPS {
            let steer = steer_towards(&position_of(arena, player), &goal, 0.1, false, 0);
            if steer.forward == 0 {
                break;
            }
            drive(arena, 0, steer.yaw, FULL_INPUT, None);
            let heard_before = arena.stats().noises_heard;
            arena.step_tick();
            ticks.push(Woken::of(arena, waker, player, heard_before));
            assert!(ticks.len() < 600, "the walk ends");
            let heard = ticks.last().is_some_and(|tick| tick.heard);
            unheard = if heard || !ticks.iter().any(|tick| tick.heard) { 0 } else { unheard + 1 };
        }
    }
    ticks
}

#[test]
fn an_idle_navigator_woken_by_steps_walks_to_the_last_it_hears_on_the_graphs_already_built_and_forgets() {
    let mut hall = Hall::built(DEAF, true);
    let waker = hall.waker.expect("a waker");
    warm_the_graphs(&mut hall, waker);
    let (ground, player) = (&hall.ground, hall.player);
    let arena = &mut hall.arena;
    let units = arena.stats().nav.graph_units;
    let woken_before = arena.stats().mobs_woken_by_hearing;

    let mut ticks = walk_in_and_out(arena, ground, player, waker);
    // The player walked on, out of the waker's earshot, for a good while; it is then gone out of its sight, which
    // it would have come into on coming round the baffle, and stands still.
    let walked = ticks.len();
    let hiding = ground.place(arena, HIDING_AT[0], HIDING_AT[1]);
    arena.sim.actors.get_mut(player).expect("player").state.position = hiding;
    let give_up = arena.sim.mobs.get(waker).expect("mob").hunt.expect("it hunts").give_up_ticks;
    let first_heard = ticks.iter().position(|tick| tick.heard).expect("the waker hears the walk");
    let last_heard = ticks.iter().rposition(|tick| tick.heard).expect("a last noise");
    for _ in 0..give_up + 150 {
        let heard_before = arena.stats().noises_heard;
        stand(arena, &[(0, None)]);
        ticks.push(Woken::of(arena, waker, player, heard_before));
    }
    let moving = |n: usize| ticks[n].player != ticks[n - 1].player;
    assert_eq!(
        (last_heard + 1..walked).filter(|&n| moving(n)).count(),
        walked - last_heard - 1,
        "the player walks every tick after its last audible step"
    );
    assert_eq!(walked - last_heard - 1, UNHEARD_STEPS, "for as many ticks as it is meant to");

    // Before the first noise it stands idle, as this course keeps its routes' length known (the wandering is the
    // arena courses'), without a target or a route, and woken by it hunts from where the noise was.
    for tick in &ticks[..first_heard] {
        assert!(tick.held.is_none() && !tick.route, "the waker holds nothing until it hears the player");
    }
    let woken = &ticks[first_heard];
    let held = woken.held.expect("it hunts on the tick it hears the first noise");
    assert_eq!((held.handle, held.last_seen, held.ticks_unseen), (player, woken.player, 0));
    assert!(!woken.route, "it holds no route on the tick it wakes: the sound is not a route");
    assert_eq!(arena.stats().mobs_woken_by_hearing, woken_before + 1, "one waking");

    // While the steps sound its place follows them; once they are out of earshot, and while the player still walks,
    // the place stays at the last heard and the count runs on, to give_up, and it never sees the player.
    let mut place = woken.player;
    let mut unseen = 0;
    let remembers = usize::try_from(give_up).expect("a few ticks");
    for (n, tick) in ticks.iter().enumerate().skip(first_heard) {
        if tick.heard {
            (place, unseen) = (tick.player, 0);
        } else {
            unseen += 1;
        }
        match (unseen < count(remembers), tick.held) {
            (true, Some(held)) => assert_eq!((held.last_seen, held.ticks_unseen), (place, unseen), "tick {n}"),
            (false, None) => {}
            (keeps, held) => panic!("tick {n}: unseen {unseen}, remembers {keeps}, holds {held:?}"),
        }
    }
    let in_sight = ticks.iter().position(|tick| tick.saw);
    assert_eq!(in_sight, None, "never in sight (first heard {first_heard}, last {last_heard}, ticks {})", ticks.len());

    // From the last noise it walks to where it was, on the graphs already built, within the time its way takes and
    // a margin, and forgets at give_up after it.
    let last = &ticks[last_heard];
    let corner = ground.place(arena, 0, 0);
    let from = corner.to(&last.mob);
    let start = [from[0] / VOXEL_METRES, from[2] / VOXEL_METRES];
    let mut at = start;
    let mut length = 0.0;
    let end = corner.to(&last.player);
    let end = [end[0] / VOXEL_METRES, end[2] / VOXEL_METRES];
    for way in WAKER_WAY.iter().filter(|way| way[0] > start[0]).chain([&end]) {
        length += (way[0] - at[0]).hypot(way[1] - at[1]) * VOXEL_METRES;
        at = *way;
    }
    let kind = arena.sim.actors.get(waker).expect("mob").kind;
    let habitus = arena.shared.options.habitus_table.of(kind).expect("habitus");
    let arrive_m = arena.shared.options.hunt_table.of(kind).expect("it hunts").arrive_m;
    let allowed = (1.5 * length / habitus.walk_speed + 2.0)
        * f32::from(u16::try_from(arena.shared.options.content.tick_hz).expect("a rate"));
    let arrived = (last_heard..ticks.len())
        .find(|&n| {
            let d = ticks[n].mob.to(&last.player);
            d[0].hypot(d[2]) <= arrive_m
        })
        .expect("it comes to where it heard the player last");
    assert!(
        within(arrived - last_heard, allowed),
        "arrived after {} ticks, within {allowed} of {length} m",
        arrived - last_heard
    );
    assert!(arrived - last_heard < remembers, "and before it forgot");
    assert!(ticks.iter().all(|tick| tick.units == units), "no graph is built from the first step to the end");
}
