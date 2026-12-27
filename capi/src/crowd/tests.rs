//! The crowd the core scripts: the same count and kind make the same crowd, its shares come out as drawn, its
//! attacks and flinches fire on their phases, its heads face the camera, and it never touches an actor that is
//! not its own.

use std::f32::consts::FRAC_PI_2;

use super::*;
use crate::actors::{Actors, near_lit, told_near_own};
use mork_core::actors::arena::OwnedBlock;
use mork_core::actors::compose::{ActorInput, FigureInput};
use mork_core::actors::manifest::Manifest;
use mork_core::actors::rigs::Figure;
use mork_core::actors::stamp::STAMP_FILE;
use mork_core::content::{
    ActorLodLevel, ActorPoseRate, ClientContent, CrowdBandsContent, Local, ServerContent, SharedContent, ViewContent,
};

const CORNER: MorkPosition = MorkPosition { chunk: [100_000, 0, -50_000], offset: [4.0, 0.0, 4.0] };
const FRAME: f32 = 1.0 / 60.0;

/// A table of `capacity` over the base kinds with room for a crowd as large, and the number of the first of the
/// kinds that is a mob.
fn with_table(capacity: u32, first_generation: u32, run: impl FnOnce(&Rigs<'_>, &mut Table<'_>, &mut Crowd<'_>, u32)) {
    with_drawn_table(capacity, first_generation, &[], None, run);
}

/// `with_table`, its rigs drawing `lods`' levels and posing as `pose` says.
fn with_drawn_table(
    capacity: u32,
    first_generation: u32,
    lods: &[ActorLodLevel],
    pose: Option<ActorPoseRate>,
    run: impl FnOnce(&Rigs<'_>, &mut Table<'_>, &mut Crowd<'_>, u32),
) {
    let content = mork_test_support::content::compiled("base");
    let assets = mork_test_support::assets::unpacked(STAMP_FILE);
    let shared = SharedContent::load(&content).expect("the base shared content loads");
    let files = Manifest::load(&assets).expect("manifest").kind_files(&assets, &shared).expect("kind files");
    let mut rigs_block = OwnedBlock::new(Rigs::footprint(&files, lods).expect("rig footprint"));
    let rigs = Rigs::load(&rigs_block.arena(), &files, lods).expect("rigs");
    let rigs = match pose {
        Some(pose) => rigs.with_far_pose(pose),
        None => rigs,
    };
    let mob = rigs.kinds.iter().position(|kind| matches!(kind.figure, Figure::Mob { .. })).expect("a mob kind");
    let drawn = crate::actors::Drawn { crowd: capacity, remotes: 0 };
    let footprint =
        Arena::measure(|arena| Actors::lay(arena, drawn, &rigs, first_generation).map(drop)).expect("footprint");
    let mut block = OwnedBlock::new(footprint);
    let (mut table, mut crowd) = Actors::lay(&block.arena(), drawn, &rigs, first_generation).expect("table");
    run(&rigs, &mut table, &mut crowd, u32::try_from(mob).expect("a kind number"));
}

/// The number of the players' kind: the first that is a doll.
fn doll_kind(rigs: &Rigs<'_>) -> u8 {
    let doll = rigs.kinds.iter().position(|kind| matches!(kind.figure, Figure::Doll(_))).expect("a doll kind");
    u8::try_from(doll).expect("a wire kind")
}

fn mob_input(table: &Table<'_>, rigs: &Rigs<'_>, handle: MorkActorHandle) -> mork_core::actors::compose::MobInput {
    let ActorInput { figure: FigureInput::Mob(mob), .. } = table.input_of(rigs, handle).expect("a live actor") else {
        panic!("a mob kind's actor is a mob");
    };
    mob
}

fn drawn(count: u32, kind: Option<u32>) -> Vec<Member> {
    let columns = count.isqrt() + u32::from(count.isqrt().pow(2) < count);
    (0..count).map(|index| Member::drawn(index, columns, 3, kind)).collect()
}

fn share(members: &[Member], of: impl Fn(&Member) -> bool) -> f32 {
    #[allow(clippy::cast_precision_loss)] // a few thousand
    let share = members.iter().filter(|member| of(member)).count() as f32 / members.len() as f32;
    share
}

#[test]
fn the_same_count_and_kind_make_the_same_crowd() {
    assert_eq!(drawn(200, None), drawn(200, None));
    assert_ne!(drawn(200, None), drawn(226, None)[..200], "a grid of another side stands its actors elsewhere");
    with_table(64, 1, |rigs, first, ours, mob| {
        with_table(64, 77, |rigs_again, second, theirs, _| {
            let our_side = ours.stand(first, rigs, 40, Some(mob), &CORNER, None).expect("room");
            let their_side = theirs.stand(second, rigs_again, 40, Some(mob), &CORNER, None).expect("room");
            assert_eq!(our_side, their_side);
            for (ours, theirs) in ours.actors().iter().zip(theirs.actors()) {
                assert_eq!(ours.member, theirs.member);
                assert_eq!(first.position_of(ours.handle), second.position_of(theirs.handle));
            }
        });
    });
}

/// The members of index 0, 1 and 127 of a mixed crowd of 128 over three kinds, as the actors trial's client drew
/// them before the core ran its crowd: the draw of `crowd_spawn` in `client/src/crowd.c` at 9f014f6a, before that
/// file was retired, compiled on its own and printed with nine digits, which an
/// f32 reads back exactly. The bench's figures stay comparable with those taken then only while these hold.
#[test]
#[allow(clippy::excessive_precision)] // the digits are the C program's, which an f32 reads back exactly
fn the_draw_is_the_one_the_client_made() {
    let member = |index| Member::drawn(index, 12, 3, None);
    assert_eq!(
        member(0),
        Member {
            at: [1.233_381_75, 1.578_663_23],
            kind: 2,
            seed: 333_028_350,
            heading: -1.033_351_42,
            turn_rate: -0.700_841_129,
            speed: 1.189_831_5,
            attack_every: 0.0,
            flinch_every: 0.0,
            phase: 3.764_744_28,
        }
    );
    assert_eq!(
        member(1),
        Member {
            at: [3.777_718_31, 1.001_016_14],
            kind: 2,
            seed: 3_928_539_482,
            heading: 2.446_881_53,
            turn_rate: 0.0,
            speed: 0.0,
            attack_every: 0.0,
            flinch_every: 0.0,
            phase: 8.698_252_68,
        }
    );
    assert_eq!(
        member(127),
        Member {
            at: [19.326_833_7, 27.452_426_9],
            kind: 1,
            seed: 2_362_314_204,
            heading: -1.249_306_08,
            turn_rate: 0.912_538_946,
            speed: 1.459_295_27,
            attack_every: 2.602_724_31,
            flinch_every: 0.0,
            phase: 3.953_659_06,
        }
    );
}

#[test]
fn a_crowd_of_one_kind_moves_as_the_mixed_one_of_its_count() {
    let mixed = drawn(300, None);
    let one = drawn(300, Some(2));
    assert!(mixed.iter().any(|member| member.kind != 2));
    assert!(one.iter().all(|member| member.kind == 2));
    for (mixed, one) in mixed.iter().zip(&one) {
        assert_eq!(Member { kind: 2, ..*mixed }, *one);
    }
}

#[test]
fn the_shares_come_out_as_drawn() {
    let crowd = drawn(4096, None);
    let near = |found: f32, wanted: f32| (found - wanted).abs() < 0.03;
    assert!(near(share(&crowd, |member| member.speed == 0.0), STANDING_SHARE));
    assert!(near(share(&crowd, |member| member.attack_every > 0.0), ATTACKER_SHARE));
    assert!(near(share(&crowd, |member| member.flinch_every > 0.0), FLINCHER_SHARE));
    for member in &crowd {
        assert!((SPEED.0..=SPEED.1).contains(&member.speed) || member.speed == 0.0);
        assert!(member.attack_every == 0.0 || (ATTACK_EVERY.0..=ATTACK_EVERY.1).contains(&member.attack_every));
        assert!(member.flinch_every == 0.0 || (FLINCH_EVERY.0..=FLINCH_EVERY.1).contains(&member.flinch_every));
        assert!((PHASE.0..=PHASE.1).contains(&member.phase));
        assert_eq!(member.turn_rate == 0.0, member.speed == 0.0, "only a walker turns");
    }
}

#[test]
fn an_event_fires_once_as_time_passes_its_multiples() {
    assert!(fires(2.0, 1.9, 2.1));
    assert!(fires(2.0, 1.9, 2.0), "the end of the window is in it");
    assert!(!fires(2.0, 2.0, 2.1), "and its start is not");
    assert!(!fires(2.0, 2.1, 3.9));
    assert!(!fires(0.0, 0.0, 100.0), "none that is never");
    let fired = (0..600).filter(|step| fires(2.5, f64::from(*step) * 0.01, f64::from(*step + 1) * 0.01)).count();
    assert_eq!(fired, 2, "in six seconds, at 2.5 and 5");
}

#[test]
fn a_glance_turns_the_head_to_the_camera_from_the_body() {
    let at = |offset: [f32; 3], yaw| glance(&MorkPlacement { offset, yaw });
    assert!(at([0.0, 0.0, 5.0], PI).abs() < 1e-6, "an actor facing the camera looks straight on");
    assert!((at([0.0, 0.0, 5.0], FRAC_PI_2) - FRAC_PI_2).abs() < 1e-6, "a body turned right looks back left");
    assert!((at([0.0, 0.0, 5.0], -FRAC_PI_2) + FRAC_PI_2).abs() < 1e-6);
    assert!((-PI..PI).contains(&at([0.0, 0.0, 5.0], 0.0)), "wrapped");
}

#[test]
fn a_crowd_stands_on_the_stepped_ground_under_its_feet() {
    with_table(64, 1, |rigs, table, crowd, mob| {
        crowd.stand(table, rigs, 64, Some(mob), &CORNER, None).expect("room");
        let [x, _, z] = CORNER.voxel();
        // Its floor a voxel under the crowd's plane, as content lays it, over the grid's near part.
        let ground = MorkSteppedGround { x, z, reach: 24, floor: -1, tile: 4, ..MorkSteppedGround::default() };
        let mut stand = |handle, at: &mut MorkPosition| crowd.stand_on(&ground, handle, at);
        table.pump_standing(rigs, 0.0, CORNER, None, Some(&mut stand)).expect("a pump");
        let (mut off, mut low, mut high) = (0, 0, 0);
        for Placed { handle, .. } in crowd.actors() {
            let at = table.position_of(*handle).expect("a live actor");
            let [vx, vy, vz] = at.voxel();
            let Some(top) = ground.top(vx, vz) else {
                off += 1;
                continue;
            };
            assert!(vy > top, "no feet in the ground under its middle: {vy} on {top}");
            assert!(vy <= 1, "no higher than a step");
            assert_eq!(at.offset[1] % VOXEL_METRES, 0.0, "on a voxel's face");
            (low, high) = (low + i32::from(vy == 0), high + i32::from(vy == 1));
        }
        assert!(off > 0 && low > 0 && high > 0, "{off} off the ground, {low} low, {high} raised");
    });
}

#[test]
fn attacks_and_flinches_start_on_their_phases() {
    with_table(32, 1, |rigs, table, crowd, mob| {
        crowd.stand(table, rigs, 32, Some(mob), &CORNER, None).expect("room");
        let attacker = crowd.actors().iter().find(|placed| placed.member.attack_every > 0.0).copied().expect("one");
        let flincher = crowd.actors().iter().find(|placed| placed.member.flinch_every > 0.0).copied().expect("one");
        let mut time = 0.0_f64;
        let (mut attack_seen, mut flinch_seen) = (false, false);
        for _ in 0..1200 {
            let next = time + f64::from(FRAME);
            let (starts_attack, starts_flinch) = (
                fires(
                    attacker.member.attack_every,
                    time + f64::from(attacker.member.phase),
                    next + f64::from(attacker.member.phase),
                ),
                fires(
                    flincher.member.flinch_every,
                    time + f64::from(flincher.member.phase),
                    next + f64::from(flincher.member.phase),
                ),
            );
            crowd.script(table, FRAME).expect("live actors");
            time = next;
            // An attack and a flinch run for seconds, so the first of each shows by the step that starts it.
            if starts_attack && !attack_seen {
                attack_seen = true;
                let mob = mob_input(table, rigs, attacker.handle);
                assert!((mob.attack_windup_seconds - f64::from(ATTACK_WINDUP)).abs() < 1e-6);
            }
            if starts_flinch && !flinch_seen {
                flinch_seen = true;
                assert_eq!(mob_input(table, rigs, flincher.handle).hit_flinch_time, Some(0.0));
            }
            if !attack_seen {
                assert_eq!(mob_input(table, rigs, attacker.handle).attack_windup_seconds, 0.0, "none before its time");
            }
            if !flinch_seen {
                assert_eq!(mob_input(table, rigs, flincher.handle).hit_flinch_time, None, "none before its time");
            }
        }
        assert!(attack_seen && flinch_seen, "twenty seconds hold an attack and a flinch of each");
    });
}

#[test]
fn walkers_walk_their_circles_and_attackers_hold_the_aggravated_stance() {
    with_table(32, 1, |rigs, table, crowd, mob| {
        crowd.stand(table, rigs, 32, Some(mob), &CORNER, None).expect("room");
        crowd.script(table, FRAME).expect("live actors");
        for Placed { handle, member } in crowd.actors() {
            let input = table.input_of(rigs, *handle).expect("a live actor");
            assert!((input.common.speed - f64::from(member.speed)).abs() < 1e-6);
            assert_eq!(mob_input(table, rigs, *handle).chasing, member.attack_every > 0.0);
        }
    });
}

#[test]
fn every_head_turns_toward_the_camera_and_none_but_the_crowds() {
    with_table(40, 1, |rigs, table, crowd, mob| {
        let early = table.spawn(rigs, mob, 1, CORNER, 0.0).expect("room");
        let side = crowd.stand(table, rigs, 32, Some(mob), &CORNER, None).expect("room");
        let late = table.spawn(rigs, mob, 2, CORNER, 0.0).expect("room");
        // The camera at the grid's middle, so that the heads have somewhere to look.
        let middle = CORNER.moved([side / 2.0, 0.0, side / 2.0]).expect("in the world");
        table.pump(rigs, FRAME, middle, None).expect("a pump");
        // Where each of the crowd's heads is asked to turn, as the script reads the rows the pump placed.
        let wanted: Vec<_> = table
            .row_handles()
            .iter()
            .zip(table.placements())
            .filter(|(handle, _)| crowd.is_ours(**handle))
            .map(|(handle, placement)| (*handle, glance(placement)))
            .collect();
        crowd.script(table, FRAME).expect("live actors");
        assert_eq!(wanted.len(), 32, "one for each of the crowd's own");
        assert!(wanted.iter().all(|(handle, _)| ![early, late].contains(handle)));
        table.pump(rigs, 10.0, middle, None).expect("a pump");
        let mut turned = 0;
        for (handle, wanted) in &wanted {
            let head = mob_input(table, rigs, *handle).head_yaw;
            assert!(
                head == 0.0 || head.signum() == f64::from(*wanted).signum(),
                "toward the camera, as far as it goes"
            );
            turned += usize::from(head != 0.0);
        }
        assert!(turned > 16, "most of the crowd turned its head: {turned}");
        for stranger in [early, late] {
            let mob = mob_input(table, rigs, stranger);
            assert_eq!((mob.head_yaw, mob.attack_windup_seconds, mob.hit_flinch_time), (0.0, 0.0, None));
            assert_eq!(table.input_of(rigs, stranger).expect("live").common.speed, 0.0, "it stands where it was put");
            assert!(!crowd.is_ours(stranger));
        }
        let first = crowd.actors()[0].handle;
        let ghost = MorkActorHandle { generation: first.generation + 1, ..first };
        assert!(!crowd.is_ours(ghost), "a slot's next incarnation is not the crowd's");
    });
}

#[test]
fn a_table_with_no_room_for_the_crowd_is_left_as_it_was() {
    with_table(8, 1, |rigs, table, crowd, mob| {
        for count in [9, u32::MAX] {
            assert_eq!(
                crowd.stand(table, rigs, count, Some(mob), &CORNER, None),
                Err(CrowdError::Actor(ActorError::Full))
            );
        }
        // A table with a server's actor in it holds fewer than the room does: the crowd that fits the room but not
        // the table is left out of it as well.
        table.spawn(rigs, mob, 0, CORNER, 0.0).expect("room");
        assert_eq!(crowd.stand(table, rigs, 8, Some(mob), &CORNER, None), Err(CrowdError::Actor(ActorError::Full)));
        assert!(crowd.is_empty());
        for _ in 0..7 {
            table.spawn(rigs, mob, 0, CORNER, 0.0).expect("every other slot is free again");
        }
    });
}

#[test]
fn an_unknown_kind_or_a_second_crowd_is_refused() {
    with_table(8, 1, |rigs, table, crowd, mob| {
        let unknown = u32::try_from(rigs.kinds.len()).expect("a count");
        assert_eq!(
            crowd.stand(table, rigs, 0, Some(unknown), &CORNER, None),
            Err(CrowdError::Actor(ActorError::UnknownKind))
        );
        crowd.stand(table, rigs, 4, Some(mob), &CORNER, None).expect("room");
        assert_eq!(crowd.stand(table, rigs, 4, Some(mob), &CORNER, None), Err(CrowdError::Stood));
    });
}

#[test]
fn standing_and_scripting_the_crowd_allocate_nothing() {
    with_table(64, 1, |rigs, table, crowd, mob| {
        let before = mork_test_support::thread_allocations();
        crowd.stand(table, rigs, 64, Some(mob), &CORNER, None).expect("room");
        for _ in 0..30 {
            crowd.script(table, FRAME).expect("live actors");
            table.pump(rigs, FRAME, CORNER, None).expect("a pump");
        }
        assert_eq!(mork_test_support::thread_allocations() - before, 0);
    });
}

/// Counts for the base kinds: a handful of each of the first and the last, and none between.
fn counts_over(rigs: &Rigs<'_>, first: u32, last: u32) -> Vec<u32> {
    let mut counts = vec![0; rigs.kinds.len()];
    counts[0] = first;
    *counts.last_mut().expect("kinds") = last;
    counts
}

#[test]
fn a_crowd_stated_by_kind_stands_each_kind_as_counted_and_the_same_every_time() {
    with_table(64, 1, |rigs, first, ours, _| {
        with_table(64, 77, |rigs_again, second, theirs, _| {
            let counts = counts_over(rigs, 37, 11);
            let our_side = ours.stand_counts(first, rigs, &counts, &CORNER, None).expect("room");
            let their_side = theirs.stand_counts(second, rigs_again, &counts, &CORNER, None).expect("room");
            assert_eq!(our_side, their_side);
            let mut found = vec![0; counts.len()];
            for placed in ours.actors() {
                found[placed.member.kind as usize] += 1;
            }
            assert_eq!(found, counts, "each kind's count is as counted");
            assert_eq!(ours.actors().len(), 48);
            for (ours, theirs) in ours.actors().iter().zip(theirs.actors()) {
                assert_eq!(ours.member, theirs.member);
                assert_eq!(first.position_of(ours.handle), second.position_of(theirs.handle));
            }
        });
    });
}

#[test]
fn a_counted_crowd_moves_as_the_mixed_one_of_its_count_and_mixes_its_kinds_through_the_grid() {
    let columns = 7;
    let mut remaining = Remaining::new(&[30, 0, 19]);
    let counted: Vec<_> = (0..49).map(|index| Member::counted(index, columns, &mut remaining)).collect();
    for (index, member) in (0..).zip(&counted) {
        assert_eq!(Member { kind: 0, ..*member }, Member { kind: 0, ..Member::drawn(index, columns, 3, None) });
    }
    let leading = counted[..24].iter().filter(|member| member.kind == 0).count();
    assert!((10..=20).contains(&leading), "the first half holds about its share of the kind: {leading}");
}

#[test]
fn counts_of_kinds_the_rigs_lack_or_a_second_crowd_are_refused_and_the_table_is_left_as_it_was() {
    with_table(8, 1, |rigs, table, crowd, _| {
        let mut unknown = counts_over(rigs, 1, 0);
        unknown.push(1);
        assert_eq!(
            crowd.stand_counts(table, rigs, &unknown, &CORNER, None),
            Err(CrowdError::Actor(ActorError::UnknownKind))
        );
        let too_many = counts_over(rigs, 5, 4);
        assert_eq!(crowd.stand_counts(table, rigs, &too_many, &CORNER, None), Err(CrowdError::Actor(ActorError::Full)));
        assert_eq!(
            crowd.stand_counts(table, rigs, &[u32::MAX, 1], &CORNER, None),
            Err(CrowdError::Actor(ActorError::Full))
        );
        assert!(crowd.is_empty());
        crowd.stand_counts(table, rigs, &counts_over(rigs, 3, 3), &CORNER, None).expect("room");
        assert_eq!(crowd.stand_counts(table, rigs, &[1], &CORNER, None), Err(CrowdError::Stood));
    });
}

#[test]
fn standing_and_scripting_a_counted_crowd_allocate_nothing() {
    with_table(64, 1, |rigs, table, crowd, _| {
        let counts = counts_over(rigs, 40, 24);
        let before = mork_test_support::thread_allocations();
        crowd.stand_counts(table, rigs, &counts, &CORNER, None).expect("room");
        for _ in 0..30 {
            crowd.script(table, FRAME).expect("live actors");
            table.pump(rigs, FRAME, CORNER, None).expect("a pump");
        }
        assert_eq!(mork_test_support::thread_allocations() - before, 0);
    });
}

/// The kinds of the crowd the workload sets (`content/sets/trial.ts`) state, drawn as they are counted: the
/// milestone's mobs and the one crowd doll by day, and by night the mobs alone, the second player being the doll.
#[test]
fn the_workload_sets_stand_the_crowd_the_milestone_counts() {
    let shared = SharedContent::load(&mork_test_support::content::compiled("base")).expect("the base shared content");
    let kind_of = |key: &str| usize::from(shared.actors().kind_number(key).expect("a kind of the set"));
    let (zombie, doll) = (kind_of("mork.bestiary:zombie_1"), kind_of(&shared.actors().player));
    for (set, zombies, dolls) in [
        ("trial-crowd-d128", 126, 1),
        ("trial-crowd-d128-night", 126, 0),
        ("trial-crowd-d256", 254, 1),
        ("trial-crowd-d256-night", 254, 0),
    ] {
        let client = ClientContent::load(&mork_test_support::content::compiled(set)).expect(set);
        let counts = client.actor_counts(shared.actors()).expect(set);
        let mut wanted = [0; MORK_MAX_ACTOR_KINDS];
        (wanted[zombie], wanted[doll]) = (zombies, dolls);
        assert_eq!(counts, wanted, "{set}");
        assert_eq!(client.world.actors, zombies + dolls, "{set}");
        with_table(256, 1, |rigs, table, crowd, _| {
            crowd.stand_counts(table, rigs, &counts[..rigs.kinds.len()], &CORNER, None).expect("room");
            let mut found = [0; MORK_MAX_ACTOR_KINDS];
            for placed in crowd.actors() {
                found[placed.member.kind as usize] += 1;
            }
            assert_eq!(found, wanted, "{set}");
        });
    }
}

#[test]
fn a_framed_crowd_is_drawn_and_posed_in_its_bands_shares() {
    const COUNT: u32 = 40;
    let client = ClientContent::load(&mork_test_support::content::compiled("base")).expect("the base client content");
    let (lods, pose) = (client.world.actor_lod, client.world.actor_pose);
    let stated = CrowdBandsContent { percent: vec![50, 30, 20], ..client.world.crowd_bands };
    let framing = stated.framing(&lods, pose).expect("fits the base's distances").expect("framed");
    // The eye a player's height over where the crowd is stood, as the near framing's viewpoint is.
    let eye = CORNER.moved([0.0, 1.6, 0.0]).expect("in the world");
    // Where each is to stand: the stated share within the arc in front, the rest in the half behind.
    let centres: Vec<[f32; 2]> = (0..COUNT).map(|index| framed_at(&framing, COUNT, index)).collect();
    #[allow(clippy::cast_precision_loss)] // an arc's degrees
    let half_arc = (framing.front_degrees as f32 / 2.0).to_radians();
    let (front, behind): (Vec<[f32; 2]>, _) =
        centres.iter().partition(|at| at[0].atan2(at[1]).abs() <= half_arc + 1e-3);
    let stated: u32 = framing.bands(COUNT).map(|band| band.count * framing.front_percent / 100).sum();
    assert_eq!(front.len(), stated as usize);
    assert!(behind.iter().all(|at: &[f32; 2]| at[0].atan2(at[1]).abs() >= FRAC_PI_2 - 1e-3), "{behind:?}");
    with_drawn_table(COUNT, 1, &lods, Some(pose), |rigs, table, crowd, mob| {
        crowd.stand(table, rigs, COUNT, Some(mob), &CORNER, Some(&framing)).expect("room");
        let mut expected = vec![0; rigs.levels()];
        let (mut near, mut far) = (0, 0);
        for band in framing.bands(COUNT) {
            expected[lods.iter().filter(|level| level.from_m <= band.from_m).count()] += band.count;
            if band.from_m < pose.far_from_m { near += band.count } else { far += band.count }
        }
        let posed = (near + far / pose.every) as usize..=(near + far.div_ceil(pose.every)) as usize;
        // Long enough for every walker to go round its circle.
        for pump in 0..200 {
            crowd.script(table, 0.1).expect("a script");
            table.pump(rigs, 0.1, eye, None).expect("a pump");
            let view = table.view();
            let drawn: Vec<u32> =
                (0..rigs.levels()).map(|level| table.ranges()[mob as usize * rigs.levels() + level].rows).collect();
            assert_eq!(drawn, expected, "pump {pump}");
            // The first pump poses everybody, holding no pose yet.
            if pump > 0 {
                assert!(posed.contains(&(view.posed as usize)), "pump {pump}: {} posed, {posed:?}", view.posed);
            }
            // Each walks about one of the centres, no farther from it than its circle is wide.
            for (handle, at) in table.row_handles().iter().zip(table.placements()) {
                let placed = crowd.actors().iter().find(|placed| placed.handle == *handle).expect("one of the crowd");
                let member = placed.member;
                let radius = if member.speed > 0.0 { member.speed / member.turn_rate } else { 0.0 };
                let centre =
                    [member.at[0] + radius * member.heading.cos(), member.at[1] - radius * member.heading.sin()];
                let near = |to: [f32; 2], x: f32, z: f32| (to[0] - x).hypot(to[1] - z);
                assert!(centres.iter().any(|&stood| near(stood, centre[0], centre[1]) < 1e-2), "{centre:?}");
                let strayed = near(centre, at.offset[0], at.offset[2]);
                // The table walks its circle a pump's step at a time, which may take it that far past it.
                let step = member.speed * 0.1;
                assert!(strayed <= radius.abs() + step + 1e-2, "pump {pump}: {strayed} m off a circle of {radius} m");
            }
        }
    });
}

/// The horde the told near sets (`content/sets/horde-near.ts`) place is this framing's: zombie for actor, in the voxel
/// of the place its actor is centred at, so that it meets the eye as the client's own crowd does.
#[test]
fn the_told_horde_stands_where_the_framed_crowd_does() {
    for set in ["trial-told-d256-near", "trial-told-d256-night-near-lit"] {
        let folder = mork_test_support::content::compiled(set);
        let world = ClientContent::load(&folder).expect(set).world;
        let framing = world.crowd_bands.framing(&world.actor_lod, world.actor_pose).expect(set).expect("framed");
        let [x, _, z] = ViewContent::load(&folder).expect(set).camera.viewpoints[0].eye_m;
        let mobs = ServerContent::load(&folder).expect(set).world.mobs;
        assert_eq!(mobs.len(), 254, "{set}");
        let count = u32::try_from(mobs.len()).expect("a few hundred");
        for (key, mob) in &mobs {
            // Numbered from 1 in the order they are placed in, which their keys' order is not.
            let (_, number) = key.rsplit_once('_').expect("a numbered key");
            let index = number.parse::<u32>().expect("a numbered key") - 1;
            let place = framed_at(&framing, count, index);
            #[expect(clippy::cast_precision_loss, reason = "a voxel some hundred metres off")]
            let middle = |voxel: i32| (voxel as f32 + 0.5) * VOXEL_METRES;
            #[expect(clippy::cast_possible_truncation, reason = "metres of the framing")]
            let off = [middle(mob.x) - x as f32 - place[0], middle(mob.z) - z as f32 - place[1]];
            assert!(off.iter().all(|off| off.abs() <= VOXEL_METRES / 2.0 + 1e-3), "{set}: {key} is {off:?} m off");
        }
    }
}

#[test]
fn the_server_s_actors_near_the_player_s_own_are_counted_level_and_without_it_or_the_crowd() {
    with_table(8, 1, |rigs, table, crowd, mob| {
        crowd.stand(table, rigs, 1, Some(mob), &CORNER, None).expect("room");
        let here = table.position_of(crowd.actors()[0].handle).expect("one of the crowd");
        let mut stand =
            |kind, offset| table.spawn(rigs, kind, 1, here.moved(offset).expect("near"), 0.0).expect("room");
        let own = stand(0, [0.0; 3]);
        stand(mob, [0.0, 0.0, 2.9]);
        stand(mob, [-2.0, 5.0, 2.0]);
        stand(mob, [2.2, 0.0, 2.2]);
        assert_eq!(told_near_own(table, crowd, own, 3.0), 0, "none is drawn before a pump");
        table.pump(rigs, 0.1, CORNER, None).expect("a pump");
        assert_eq!(told_near_own(table, crowd, own, 3.0), 2, "one 2.9 m off, and one 2.8 m off level and 5 m up");
        assert_eq!(told_near_own(table, crowd, own, 3.2), 3);
        table.despawn(own).expect("the player's own");
        table.pump(rigs, 0.1, CORNER, None).expect("a pump");
        assert_eq!(told_near_own(table, crowd, own, 3.0), 0, "the player's own is not drawn");
    });
}

#[test]
fn a_lit_actor_the_renderer_left_out_is_counted_apart() {
    const COUNT: u32 = 16;
    let client = ClientContent::load(&mork_test_support::content::compiled("base")).expect("the base client content");
    let (lods, pose) = (client.world.actor_lod, client.world.actor_pose);
    with_drawn_table(COUNT, 1, &lods, Some(pose), |rigs, table, crowd, mob| {
        crowd.stand(table, rigs, COUNT, Some(mob), &CORNER, None).expect("room");
        crowd.script(table, 0.1).expect("a script");
        table.pump(rigs, 0.1, CORNER, None).expect("a pump");
        let near: Vec<usize> = {
            let range = table.ranges()[mob as usize * rigs.levels()];
            (range.first_row..range.first_row + range.rows).map(|row| row as usize).collect()
        };
        assert!(near.len() > 1, "the crowd stands about the eye: {near:?}");
        let count = u32::try_from(near.len()).expect("a few");
        let lit = |_: &MorkPosition| true;
        let mut submitted = vec![1; COUNT as usize];
        assert_eq!(near_lit(table, crowd, None, &CORNER, lit, &submitted), (count, 0));
        assert_eq!(near_lit(table, crowd, None, &CORNER, |_| false, &submitted), (0, 0));
        submitted[near[1]] = 0;
        assert_eq!(near_lit(table, crowd, None, &CORNER, lit, &submitted), (count, 1), "one short");
        assert_eq!(near_lit(table, crowd, None, &CORNER, lit, &submitted[..near[0]]).1, count, "rows past the end");
    });
}

#[test]
fn near_lit_counts_the_server_s_actors_and_no_player_when_no_crowd_stands() {
    let client = ClientContent::load(&mork_test_support::content::compiled("base")).expect("the base client content");
    let (lods, pose) = (client.world.actor_lod, client.world.actor_pose);
    with_drawn_table(8, 1, &lods, Some(pose), |rigs, table, crowd, mob| {
        assert!(crowd.is_empty());
        let players = doll_kind(rigs);
        for beside in [0.0, 2.0] {
            let at = CORNER.moved([beside, 0.0, 0.0]).expect("near");
            table.spawn(rigs, u32::from(players), 1, at, 0.0).expect("a player");
        }
        let first = table.spawn(rigs, mob, 2, CORNER.moved([0.0, 0.0, 4.0]).expect("near"), 0.0).expect("mob");
        let second = table.spawn(rigs, mob, 3, CORNER.moved([1.0, 0.0, 6.0]).expect("near"), 0.0).expect("mob");
        #[expect(clippy::cast_precision_loss, reason = "tens of metres")]
        let next_level = CORNER.moved([0.0, 0.0, lods[0].from_m as f32 + 1.0]).expect("near");
        table.spawn(rigs, mob, 4, next_level, 0.0).expect("mob");
        table.pump(rigs, 0.1, CORNER, None).expect("a pump");
        assert_eq!(table.rows(), 5);
        let lit = |_: &MorkPosition| true;
        let mut submitted = vec![1; 8];
        let counted = |submitted: &[u32]| near_lit(table, crowd, Some(players), &CORNER, lit, submitted);
        assert_eq!(counted(&submitted), (2, 0), "without the players' dolls and the one at the next level");
        let second_row = table.row_handles().iter().position(|&handle| handle == second).expect("row");
        let first_row = table.row_handles().iter().position(|&handle| handle == first).expect("row");
        assert_ne!(first_row, second_row);
        submitted[second_row] = 0;
        assert_eq!(counted(&submitted), (2, 1), "unsubmitted remote flagged");
    });
}
