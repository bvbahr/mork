//! Looks (slice/tiers, step 4): a player is looked at on one tick of every `world.look_every_ticks` that the sim runs,
//! by their actor id, and a mob holds a sight of one it saw at their last look. A course stages its ticks by the
//! players' looks and judges what the mob hunts, where it goes, how it moves, its count and what it heard.
use mork_core::movement::FULL_INPUT;
use mork_core::world::block::AIR;
use mork_core::world::coords::VOXEL_METRES;

use super::hearing::{drive, hunted, noises_made, position_of, walking_already};
use super::tests::*;
use super::*;
use crate::block::{test_block as block, test_shared};

const STEERER: &str = "mork.test:steerer";
const HUNTER: &str = "mork.test:hunter";

/// Intervals the guarantees over every phase are held at: the shortest, one that divides no power of two, and one that
/// does.
const INTERVALS: [u32; 3] = [1, 3, 4];

/// Out of the 12 m a hunter sees, and in the reach its ground is held in.
const AWAY: f32 = 15.0;

fn state_of(arena: &mut Arena, actor: ActorHandle) -> &mut ActorState {
    &mut arena.sim.actors.get_mut(actor).expect("actor").state
}

/// Puts `actor` at `dx`, `dz` metres from the arena's centre, at rest.
fn put(arena: &mut Arena, actor: ActorHandle, dx: f32, dz: f32) {
    let state = arena.standing_at(dx, dz);
    *state_of(arena, actor) = state;
}

/// Puts `player` out of every mob's sight, on a patch of floor past the arena's.
fn put_away(arena: &mut Arena, player: ActorHandle, dz: f32) {
    let state = arena.standing_past_the_floor_at(AWAY, dz);
    *state_of(arena, player) = state;
}

fn leaves(arena: &mut Arena, seat: usize, player: ActorHandle) {
    arena.sim.actors.despawn(player);
    arena.sim.clients[seat].actor = None;
}

/// The ticks that run before the one that looks at `player`: 0 where the next does.
fn ticks_to_look(arena: &Arena, player: ActorHandle) -> u32 {
    let every = arena.look_every();
    (0..every)
        .find(|ahead| (arena.sim.ran + u64::from(*ahead) + u64::from(player.id)).is_multiple_of(u64::from(every)))
        .expect("one tick of every interval looks")
}

/// An arena whose mobs look at a player every `every` ticks.
fn looking_every(every: u32) -> Arena {
    Arena::open_with(|options| options.content.world.look_every_ticks = every)
}

/// Steps until `ahead` ticks are left before the one that looks at `player`.
fn step_until_look_is(arena: &mut Arena, player: ActorHandle, ahead: u32) {
    arena.run_until_phase(|arena| ticks_to_look(arena, player) == ahead, Arena::step_tick);
}

/// A mob of the kind `key` at the arena's centre, with the test hunter's sight: 12 m all round.
fn all_round(arena: &mut Arena, key: &str) -> ActorHandle {
    let hunter = test_shared().actors().kind_number(HUNTER).expect("hunter");
    let sight = *arena.shared.options.sight_table.spec(hunter).expect("sight");
    let mob = arena.add_mob(key, 0.0, 0.0);
    arena.sim.mobs.get_mut(mob).expect("mob").sight = Some(sight);
    mob
}

/// One tick in which the players at `seats` stand still.
fn quiet(arena: &mut Arena, seats: &[usize]) {
    for &seat in seats {
        drive(arena, seat, 0, 0, None);
    }
    arena.step_tick();
}

/// One tick in which `player`, at `seat`, takes a step that is heard and stops dead, the players at `others`
/// standing; the place the noise was made.
fn noise(arena: &mut Arena, seat: usize, player: ActorHandle, others: &[usize]) -> MorkPosition {
    let heard = noises_made(arena);
    walking_already(arena, player, 0);
    drive(arena, seat, 0, FULL_INPUT, None);
    quiet(arena, others);
    assert_eq!(noises_made(arena), heard + 1, "a step at a walk is a noise, and the only one");
    state_of(arena, player).velocity = [0.0; 3];
    position_of(arena, player)
}

/// What a course judges of a mob after a tick.
#[derive(Debug, PartialEq)]
struct Judged {
    /// Who it hunts, the place it goes to and its count.
    target: Option<(ActorHandle, MorkPosition, u64)>,
    /// How far it has come since `from`, in metres over the ground.
    moved: f32,
}

fn judged(arena: &Arena, mob: ActorHandle, from: &MorkPosition) -> Judged {
    let [dx, _, dz] = from.to(&position_of(arena, mob));
    Judged {
        target: hunted(arena, mob).map(|held| (held.handle, held.last_seen, held.ticks_unseen)),
        moved: dx.hypot(dz),
    }
}

/// How much nearer `mob` is to `place` than `from` was.
fn gained(arena: &Arena, mob: ActorHandle, from: &MorkPosition, place: &MorkPosition) -> f32 {
    let distance = |at: &MorkPosition| {
        let [dx, _, dz] = at.to(place);
        dx.hypot(dz)
    };
    distance(from) - distance(&position_of(arena, mob))
}

/// The noises heard, the targets found again by ear and the mobs woken.
fn heard(arena: &Arena) -> (u64, u64, u64) {
    let stats = arena.stats();
    (stats.noises_heard, stats.targets_reacquired_by_hearing, stats.mobs_woken_by_hearing)
}

/// The verdict `Sim::perception` answers of `player`, and the tick of the look it is of.
fn verdict(arena: &Arena, mob: ActorHandle, player: ActorHandle) -> Option<(u64, Verdict)> {
    match arena.sim.perception(mob, player).state {
        PerceptionState::Evaluated { look, verdict, .. } => Some((look, verdict)),
        _ => None,
    }
}

/// Which mobs the courses have: none, one that is stepped, or one that never is.
#[derive(Clone, Copy, Debug)]
enum Table {
    Empty,
    Stepped,
    Stalled,
}

/// A look left out of one tick could be made up in another, and a total would not tell: every handle is checked on
/// every tick against its own phase of the count of ticks run.
#[test]
fn a_player_is_looked_at_in_its_own_phase_of_the_ticks_run_with_mobs_or_without_and_from_a_restart() {
    for (every, table) in INTERVALS
        .into_iter()
        .flat_map(|every| [Table::Empty, Table::Stepped, Table::Stalled].map(|table| (every, table)))
    {
        // A server started anew counts its ticks run from 0 whatever its ticks are numbered; the other count is one a
        // server comes to past what 32 bits hold.
        for (first_tick, first_run) in [(0, 0), (1002, 0), (0, u64::from(u32::MAX) - 20)] {
            let mut arena = Arena::open_with(|options| {
                options.content.world.look_every_ticks = every;
                options.content.capacity.players = 5;
            });
            arena.tick = first_tick;
            let players: Vec<_> =
                (0..5_u8).map(|seat| arena.add_player(usize::from(seat), f32::from(seat), 3.0)).collect();
            match table {
                Table::Empty => {}
                Table::Stepped => {
                    arena.add_mob(HUNTER, 0.0, 0.0);
                }
                Table::Stalled => {
                    let mob = arena.add_mob(HUNTER, 0.0, 0.0);
                    put(&mut arena, mob, 500.0, 0.0);
                }
            }
            assert_eq!(arena.sim.ran, 0, "a server started anew");
            arena.sim.ran = first_run;
            let unwanted = arena.stats().mobs_unwanted;
            for run in first_run..first_run + 48 {
                // A period the sim overran is skipped and keeps its number.
                arena.tick += run % 3;
                arena.step_tick();
                for player in &players {
                    let due = (run + u64::from(player.id)).is_multiple_of(u64::from(every));
                    let looked = arena.sim.looks.of(*player).is_some_and(|look| look.tick == arena.tick);
                    assert_eq!(
                        looked, due,
                        "every {every}, {table:?} from {first_tick}: player {} on tick run {run}",
                        player.id
                    );
                }
            }
            let stalled = arena.stats().mobs_unwanted - unwanted;
            assert_eq!(stalled > 0, matches!(table, Table::Stalled), "{table:?}: {stalled} steps not wanted");
        }
    }
}

#[test]
fn a_player_shown_for_an_interval_is_noticed_from_every_phase_and_for_fewer_ticks_from_as_many_phases() {
    for every in INTERVALS {
        for (shown, ahead) in (1..=every).flat_map(|shown| (0..every).map(move |ahead| (shown, ahead))) {
            let mut arena = looking_every(every);
            let player = arena.add_player(0, 0.0, 0.0);
            put_away(&mut arena, player, 0.0);
            arena.settle();
            let mobs = [-1.0, 0.0, 1.0].map(|dz| arena.add_mob(HUNTER, 0.0, dz));
            step_until_look_is(&mut arena, player, ahead);
            put(&mut arena, player, 3.0, 0.0);
            let mut noticed = Vec::new();
            for tick in 0..shown + every {
                if tick == shown {
                    put_away(&mut arena, player, 0.0);
                }
                arena.step_tick();
                let saw = mobs.map(|mob| arena.saw_at(mob, player));
                assert!(saw.iter().all(|one| *one == saw[0]), "shown {shown}, look {ahead} ahead: {saw:?}");
                if saw[0] {
                    noticed.push(tick);
                }
            }
            // The look falls `ahead` ticks into the showing, so of the interval's phases as many notice as it lasts.
            let expected: &[u32] = if ahead < shown { &[ahead] } else { &[] };
            assert_eq!(noticed, expected, "every {every}: shown {shown} ticks, the look {ahead} ahead");
            for mob in mobs {
                assert_eq!(hunted(&arena, mob).map(|held| held.handle), (ahead < shown).then_some(player));
            }
        }
    }
}

#[test]
fn one_who_takes_the_seat_or_the_slot_of_one_who_left_is_not_hunted_unseen() {
    for wait in [false, true] {
        let mut arena = Arena::open();
        let first = arena.add_player(0, 3.0, 0.0);
        arena.settle();
        let mob = arena.add_mob(HUNTER, 0.0, 0.0);
        arena.step_to_look(first);
        assert_eq!(hunted(&arena, mob).map(|held| held.handle), Some(first));
        leaves(&mut arena, 0, first);
        if wait {
            arena.wait_out_the_hold();
        }
        let second = arena.add_player(0, 0.0, 0.0);
        put_away(&mut arena, second, 0.0);
        assert_eq!(second.id == first.id, wait, "the slot is held a while after one leaves");
        for tick in 0..2 * arena.look_every() {
            arena.step_tick();
            assert_eq!(hunted(&arena, mob), None, "waited {wait}, tick {tick}: nobody is in sight");
        }
    }
}

#[test]
fn a_mob_not_stepped_at_a_look_has_no_sight_until_the_next_and_one_stepped_at_it_keeps_its_own() {
    // A tick left out and the one after it both lie between two looks only at an interval of three at least.
    let mut arena = looking_every(4);
    let player = arena.add_player(0, 3.0, 0.0);
    arena.settle();
    let mob = arena.add_mob(HUNTER, 0.0, 0.0);
    let (near, far) = (arena.standing_at(0.0, 0.0), arena.standing_at(500.0, 0.0));
    let not_stepped = |arena: &mut Arena| {
        let before = arena.stats().mobs_unwanted;
        *state_of(arena, mob) = far;
        arena.step_tick();
        assert_eq!(arena.stats().mobs_unwanted, before + 1, "the mob is not stepped");
        *state_of(arena, mob) = near;
    };

    step_until_look_is(&mut arena, player, 0);
    not_stepped(&mut arena);
    for _ in 1..arena.look_every() {
        assert_eq!(arena.sim.perception(mob, player).state, PerceptionState::NotEvaluated);
        arena.step_tick();
        assert_eq!(hunted(&arena, mob), None, "no sight till the next look");
    }
    arena.step_to_look(player);
    let look = arena.tick;
    assert_eq!(verdict(&arena, mob, player), Some((look, Verdict::Seen)));
    assert_eq!(hunted(&arena, mob).map(|held| held.handle), Some(player));

    // Only ticks between two looks are missed.
    not_stepped(&mut arena);
    arena.step_tick();
    assert_eq!(verdict(&arena, mob, player), Some((look, Verdict::Seen)), "its sight is of its last look");
    assert_eq!(hunted(&arena, mob).map(|held| (held.handle, held.ticks_unseen)), Some((player, 0)));

    // A mob that has seen them and misses a look holds no sight of them from it on, and counts.
    step_until_look_is(&mut arena, player, 0);
    not_stepped(&mut arena);
    assert_eq!(verdict(&arena, mob, player), None);
    arena.step_tick();
    // The tick it was not stepped on counts too.
    assert_eq!(hunted(&arena, mob).map(|held| (held.handle, held.ticks_unseen)), Some((player, 2)));
}

#[test]
fn the_nearer_of_two_in_view_is_hunted_whatever_their_ids_and_seats_and_the_lower_id_of_two_as_near() {
    for seats in [[0, 1], [1, 0]] {
        for distances in [[3.0, 5.0], [5.0, 3.0], [4.0, 4.0]] {
            // A tick that looks at neither of two players takes an interval of three at least.
            let mut arena = looking_every(4);
            let first = arena.add_player(seats[0], distances[0], 0.0);
            let second = arena.add_player(seats[1], -distances[1], 0.0);
            assert!(first.id < second.id);
            arena.settle();
            let mob = arena.add_mob(HUNTER, 0.0, 0.0);
            for _ in 0..arena.look_every() {
                arena.step_tick();
            }
            // Between looks, so that it chooses by the sights it holds, from where it stands now.
            arena.run_until_phase(|arena| !arena.looks_next(first) && !arena.looks_next(second), Arena::step_tick);
            put(&mut arena, mob, 0.0, 0.0);
            arena.step_tick();
            let nearer = if distances[1] < distances[0] { second } else { first };
            let hunts = |arena: &Arena| hunted(arena, mob).map(|held| held.handle);
            assert_eq!(hunts(&arena), Some(nearer), "seats {seats:?} at {distances:?}");

            // It comes nearer to the other between looks, and turns then.
            let (other, at) = if nearer == first { (second, -distances[1] + 1.0) } else { (first, distances[0] - 1.0) };
            arena.run_until_phase(|arena| !arena.looks_next(first) && !arena.looks_next(second), Arena::step_tick);
            put(&mut arena, mob, at, 0.0);
            arena.step_tick();
            assert_eq!(hunts(&arena), Some(other), "seats {seats:?} at {distances:?}, the mob at {at}");
        }
    }
}

#[test]
fn of_two_in_different_phases_the_first_looked_at_is_hunted_until_the_nearer_one_s_own_look() {
    for stays in [true, false] {
        // Two players are in different phases only at an interval of two at least.
        let mut arena = looking_every(4);
        let far = arena.add_player(0, -5.0, 0.0);
        let near = arena.add_player(1, 3.0, 0.0);
        arena.settle();
        step_until_look_is(&mut arena, far, 0);
        assert!(!arena.looks_next(near), "the two are in different phases");
        let mob = arena.add_mob(HUNTER, 0.0, 0.0);
        arena.step_tick();
        let hunts = |arena: &Arena| hunted(arena, mob).map(|held| held.handle);
        assert_eq!(hunts(&arena), Some(far), "the only one looked at");
        if !stays {
            put_away(&mut arena, near, 0.0);
        }
        arena.run_until_look(near, |arena| {
            arena.step_tick();
            assert_eq!(hunts(arena), Some(far), "no sight of the other yet");
        });
        arena.step_tick();
        assert_eq!(hunts(&arena), Some(if stays { near } else { far }), "the nearer stays in view: {stays}");
    }
}

/// A wall 4 m long each side of the mob, 2.5 m behind it, taller than a player.
fn wall_behind(arena: &mut Arena) {
    let (cx, cz) = arena.centre;
    for dx in -8..=8 {
        for dy in 1..=6 {
            let at = VoxelPos::new(cx + dx, arena.floor_y + dy, cz - 5);
            arena.sim.edit(at, block("stone"), &arena.shared).expect("an edit of the world");
        }
    }
}

#[test]
fn a_target_that_slips_behind_a_wall_is_followed_to_its_one_noise_and_a_silent_one_to_its_pose_at_the_look() {
    for noisy in [true, false] {
        // The noise falls between two looks only at an interval of two at least.
        let mut arena = looking_every(4);
        let player = arena.add_player(0, 0.0, 5.0);
        arena.settle();
        wall_behind(&mut arena);
        let mob = all_round(&mut arena, STEERER);
        arena.step_to_look(player);
        let seen_at = position_of(&arena, player);
        assert_eq!(hunted(&arena, mob).map(|held| (held.handle, held.last_seen)), Some((player, seen_at)));

        put(&mut arena, player, 0.0, -4.0);
        let place = if noisy {
            noise(&mut arena, 0, player, &[])
        } else {
            quiet(&mut arena, &[0]);
            seen_at
        };
        for tick in 0..2 * arena.look_every() {
            let from = position_of(&arena, mob);
            let held = hunted(&arena, mob).expect("still hunting");
            assert_eq!((held.handle, held.last_seen), (player, place), "noisy {noisy}, quiet tick {tick}");
            quiet(&mut arena, &[0]);
            assert!(gained(&arena, mob, &from, &place) > 0.0, "noisy {noisy}, tick {tick}: it goes there");
        }
        assert_eq!(heard(&arena), (u64::from(noisy), 0, 0));
    }
}

#[test]
fn the_count_is_1_at_the_look_that_fails_and_0_again_on_a_noise() {
    let mut arena = Arena::open();
    let player = arena.add_player(0, 0.0, 5.0);
    arena.settle();
    wall_behind(&mut arena);
    let mob = all_round(&mut arena, STEERER);
    arena.step_to_look(player);
    put(&mut arena, player, 0.0, -4.0);
    let count = |arena: &Arena| hunted(arena, mob).map(|held| held.ticks_unseen);
    for _ in 1..arena.look_every() {
        quiet(&mut arena, &[0]);
        assert_eq!(count(&arena), Some(0), "its sight holds till the look");
    }
    for unseen in 1..=3 {
        quiet(&mut arena, &[0]);
        assert_eq!(count(&arena), Some(unseen));
    }
    noise(&mut arena, 0, player, &[]);
    assert_eq!(count(&arena), Some(0), "a noise starts it again");
    assert_eq!(heard(&arena), (1, 1, 0));
}

/// Steps through the ticks up to the look after the one just run, asserting that the mob's verdict stays that
/// look's until then, and is `then` at it.
fn assert_seen_until_the_next_look(arena: &mut Arena, mob: ActorHandle, player: ActorHandle, then: Verdict) {
    let look = arena.tick;
    for _ in 1..arena.look_every() {
        arena.step_tick();
        assert_eq!(verdict(arena, mob, player), Some((look, Verdict::Seen)), "the change is not seen before its look");
    }
    arena.step_tick();
    assert_eq!(verdict(arena, mob, player), Some((arena.tick, then)), "and is seen at it");
}

#[test]
fn a_wall_put_up_after_a_look_changes_the_verdict_at_the_next_and_not_before() {
    let mut arena = Arena::open();
    let player = arena.add_player(0, 4.0, 0.0);
    arena.settle();
    let mob = arena.add_mob(HUNTER, 0.0, 0.0);
    arena.step_to_look(player);
    assert_eq!(verdict(&arena, mob, player), Some((arena.tick, Verdict::Seen)));
    let (cx, cz) = arena.centre;
    for dz in -8..=8 {
        for dy in 1..=8 {
            let at = VoxelPos::new(cx + 4, arena.floor_y + dy, cz + dz);
            arena.sim.edit(at, block("stone"), &arena.shared).expect("an edit of the world");
        }
    }
    assert_seen_until_the_next_look(&mut arena, mob, player, Verdict::Hidden);
}

#[test]
fn a_light_put_out_after_a_look_changes_the_verdict_at_the_next_and_not_before() {
    let mut arena = Arena::open_with(|options| options.day = dark_day());
    let player = arena.add_player(0, 4.0, 0.0);
    arena.settle();
    let (cx, cz) = arena.centre;
    #[allow(clippy::cast_possible_truncation)] // a few metres
    let lamp = VoxelPos::new(cx + (4.0 / VOXEL_METRES) as i32 + 1, arena.floor_y + 1, cz);
    arena.sim.edit(lamp, block("lamp"), &arena.shared).expect("a lamp beside the player");
    let mob = arena.add_mob(HUNTER, 0.0, 0.0);
    arena.step_to_look(player);
    assert_eq!(verdict(&arena, mob, player), Some((arena.tick, Verdict::Seen)));
    arena.sim.edit(lamp, AIR, &arena.shared).expect("the lamp goes");
    assert_seen_until_the_next_look(&mut arena, mob, player, Verdict::Dark);
}

/// Between two looks at A the mob turns to the nearer B, who then leaves: it goes to where A stood at their look.
#[test]
fn a_mob_that_turns_back_goes_to_the_pose_of_its_prey_s_look_and_keeps_no_place_of_the_other_s() {
    // A's look, B's and the tick B is gone come before A's next only at an interval of three at least.
    let mut arena = looking_every(4);
    let b = arena.add_player(1, 0.0, 0.0);
    put_away(&mut arena, b, 0.0);
    // A's look comes a tick before B's.
    let a = arena.add_player(0, 0.0, 6.0);
    assert_eq!((b.id, a.id), (0, 1));
    arena.settle();
    step_until_look_is(&mut arena, a, 0);
    let mob = all_round(&mut arena, STEERER);
    quiet(&mut arena, &[0, 1]);
    let a_at_look = position_of(&arena, a);
    assert_eq!(hunted(&arena, mob).map(|held| (held.handle, held.last_seen)), Some((a, a_at_look)));

    // B comes nearer, and A goes where the mob will not see them.
    put(&mut arena, b, -3.0, 0.0);
    put_away(&mut arena, a, 3.0);
    let from = position_of(&arena, mob);
    quiet(&mut arena, &[0, 1]);
    let b_at_look = position_of(&arena, b);
    assert_eq!(judged(&arena, mob, &from).target, Some((b, b_at_look, 0)), "turned to the nearer at their look");
    assert!(gained(&arena, mob, &from, &b_at_look) > 0.0);

    leaves(&mut arena, 1, b);
    let from = position_of(&arena, mob);
    quiet(&mut arena, &[0]);
    assert_eq!(judged(&arena, mob, &from).target, Some((a, a_at_look, 0)), "back to A, from A's look");
    assert!(gained(&arena, mob, &from, &a_at_look) > 0.0);
    // Through A's next look, which fails: the place stands and the count starts.
    step_until_look_is(&mut arena, a, 0);
    let from = position_of(&arena, mob);
    quiet(&mut arena, &[0]);
    assert_eq!(judged(&arena, mob, &from).target, Some((a, a_at_look, 1)));
    assert!(gained(&arena, mob, &from, &a_at_look) > 0.0);
    assert_eq!(heard(&arena), (0, 0, 0));
}

#[test]
fn a_mob_that_heard_its_prey_and_turned_never_goes_back_to_where_it_saw_them_before() {
    // The noise, the turn and B's leaving are the three ticks between two looks at A: an interval of four.
    let mut arena = looking_every(4);
    let a = arena.add_player(0, 0.0, 4.0);
    // B's look comes a tick before A's, and B stands farther off.
    let b = arena.add_player(1, -6.0, 0.0);
    arena.settle();
    step_until_look_is(&mut arena, b, 0);
    let mob = all_round(&mut arena, STEERER);
    quiet(&mut arena, &[0, 1]);
    assert!(arena.looks_next(a));
    quiet(&mut arena, &[0, 1]);
    let (look, a_at_look) = (arena.tick, position_of(&arena, a));
    assert_eq!(hunted(&arena, mob).map(|held| (held.handle, held.last_seen)), Some((a, a_at_look)));

    // A is heard elsewhere.
    put(&mut arena, a, 0.0, -4.0);
    let from = position_of(&arena, mob);
    let place = noise(&mut arena, 0, a, &[1]);
    assert_eq!(judged(&arena, mob, &from).target, Some((a, place, 0)));
    assert!(gained(&arena, mob, &from, &place) > 0.0);
    assert_eq!(heard(&arena), (1, 0, 0), "heard under its sight, and not found again");

    // It comes by B, turns to them, and B leaves.
    put(&mut arena, mob, -5.0, 0.0);
    let from = position_of(&arena, mob);
    quiet(&mut arena, &[0, 1]);
    let b_pose = position_of(&arena, b);
    assert_eq!(judged(&arena, mob, &from).target, Some((b, b_pose, 0)));
    leaves(&mut arena, 1, b);
    let from = position_of(&arena, mob);
    quiet(&mut arena, &[0]);
    assert_eq!(judged(&arena, mob, &from), Judged { target: None, moved: 0.0 }, "it stands: A's old sight is spent");
    assert_eq!(verdict(&arena, mob, a), Some((look, Verdict::Seen)), "the desk is still told what the look saw");

    // A's next look sees them where they are.
    assert!(arena.looks_next(a));
    let from = position_of(&arena, mob);
    quiet(&mut arena, &[0]);
    let a_now = position_of(&arena, a);
    assert_eq!(judged(&arena, mob, &from).target, Some((a, a_now, 0)));
    assert!(gained(&arena, mob, &from, &a_now) > 0.0);
    assert_eq!(heard(&arena), (1, 0, 0));
}

#[test]
fn a_mob_whose_target_leaves_stands_and_hears_nobody_that_tick_and_wakes_to_a_noise_on_the_next() {
    let mut arena = Arena::open();
    let target = arena.add_player(0, 0.0, 5.0);
    let other = arena.add_player(1, 0.0, -3.0);
    arena.settle();
    // It sees ahead only, so the other, behind it, is heard and not seen.
    let mob = arena.add_mob(STEERER, 0.0, 0.0);
    arena.step_to_look(target);
    assert_eq!(hunted(&arena, mob).map(|held| held.handle), Some(target));
    state_of(&mut arena, mob).velocity = [0.0; 3];

    leaves(&mut arena, 0, target);
    let from = position_of(&arena, mob);
    noise(&mut arena, 1, other, &[]);
    assert_eq!(judged(&arena, mob, &from), Judged { target: None, moved: 0.0 });
    assert_eq!(heard(&arena), (0, 0, 0));

    let from = position_of(&arena, mob);
    let place = noise(&mut arena, 1, other, &[]);
    assert_eq!(judged(&arena, mob, &from).target, Some((other, place, 0)), "woken on the next");
    assert!(gained(&arena, mob, &from, &place) > 0.0);
    assert_eq!(heard(&arena), (1, 0, 1));
}

#[test]
fn a_mob_that_holds_a_sight_stops_at_its_reach_from_where_its_target_is_heard() {
    // The tick after the noise is heard is between two looks only at an interval of two at least.
    let mut arena = looking_every(4);
    let player = arena.add_player(0, 0.0, 5.0);
    arena.settle();
    let mob = all_round(&mut arena, STEERER);
    arena.step_to_look(player);
    assert_eq!(hunted(&arena, mob).map(|held| held.handle), Some(player));
    let steerer = test_shared().actors().kind_number(STEERER).expect("steerer");
    let reach = arena.shared.options.habitus_table.of(steerer).expect("habitus").reach;

    put(&mut arena, mob, 0.0, 0.0);
    put(&mut arena, player, 0.0, -0.8 * reach);
    let from = position_of(&arena, mob);
    let place = noise(&mut arena, 0, player, &[]);
    assert_eq!(judged(&arena, mob, &from), Judged { target: Some((player, place, 0)), moved: 0.0 });
    quiet(&mut arena, &[0]);
    assert_eq!(judged(&arena, mob, &from), Judged { target: Some((player, place, 0)), moved: 0.0 });
    assert_eq!(heard(&arena), (1, 0, 0), "heard, and not a target found again");
}

#[test]
fn a_mob_hears_nothing_of_its_target_on_the_tick_of_a_look_that_sees_them() {
    let mut arena = Arena::open();
    let player = arena.add_player(0, 0.0, 5.0);
    arena.settle();
    let mob = all_round(&mut arena, STEERER);
    arena.step_to_look(player);
    step_until_look_is(&mut arena, player, 0);
    let from = position_of(&arena, mob);
    let place = noise(&mut arena, 0, player, &[]);
    assert!(arena.saw_at(mob, player), "the noise was made on the tick of a look that sees them");
    assert_eq!(judged(&arena, mob, &from).target, Some((player, place, 0)));
    assert!(gained(&arena, mob, &from, &place) > 0.0);
    assert_eq!(heard(&arena), (0, 0, 0));
}
