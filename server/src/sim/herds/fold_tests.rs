//! Folding tests on small fixed tables and crafted ground.
//!
//! Each test sets the content parameters it depends on and bounds every simulation loop so a
//! broken rule fails immediately rather than hanging.

use std::collections::BTreeMap;
use std::task::Poll;

use mork_core::actors::position::MorkPosition;
use mork_core::content::SharedContent;
use mork_core::movement::{ActorState, SKIN, duration_ticks};
use mork_core::net::MorkLinkStats;
use mork_core::net::trust::Fingerprint;
use mork_core::world::VoxelPos;
use mork_core::world::block::AIR;
use mork_core::world::coords::VOXEL_METRES;
use mork_test_support::{Scratch, thread_allocations};

use super::fold::within_join_radius;
use super::unfold::{PlayerPositions, UnfoldTick};
use super::unfold_tests::{
    FLAT_FLOOR_Y, FLAT_STAND_Y, build_options, edit_voxel, fill_flat_column_box, flat_herding_shared, flat_pos,
    herd_stats, hunter_kind, live_herded_snapshot, move_actor, new_block, open_saved, place_seed, poll_gate,
    pos_metres, spawn_player_at, step_run_tick, stone_block,
};
use super::{HerdId, HerdPos, HerdStream, SearchProgress};
use crate::actors::ActorHandle;
use crate::block::Block;
use crate::gate::Outcome;
use crate::mobs::{FoldBlock, HerdCounts};
use crate::stages::Stage;
use crate::stats::{HerdFolds, HerdStayedLive};
use crate::storage::Cut;

fn steerer_kind(shared: &SharedContent) -> u8 {
    shared.actors().kind_number("mork.test:steerer").expect("steerer")
}

fn crawler_kind(shared: &SharedContent) -> u8 {
    shared.actors().kind_number("mork.test:crawler").expect("crawler")
}

fn step_herds_at(block: &mut Block, tick: u64) -> UnfoldTick {
    block.sim.actors.begin_tick(tick);
    block.sim.step_herds(&block.shared)
}

fn herd_mobs(block: &Block, herd: HerdId) -> Vec<ActorHandle> {
    block
        .sim
        .actors
        .iter()
        .filter_map(|(handle, _)| (block.sim.mobs.herd_of(handle.id) == Some(herd)).then_some(handle))
        .collect()
}

fn spawn_unherded_at(block: &mut Block, kind: u8, pos: MorkPosition) -> ActorHandle {
    let handle = block.sim.spawn_mob(&block.shared, kind, 0, 0, 0.0).expect("spawn unherded").handle;
    let actor = block.sim.actors.get_mut(handle).expect("spawned mob");
    actor.state.position = pos;
    actor.state.velocity = [0.0; 3];
    actor.state.grounded = true;
    handle
}

fn assert_total_members(block: &Block, expected: u32, tick: u64) {
    let folded = block.sim.herds.as_ref().expect("herds").folded_total();
    let live = block.sim.mobs.live_herded();
    assert_eq!(folded + live, expected, "folded ({folded}) + live ({live}) must stay {expected} at tick {tick}");
    let stats = herd_stats(block);
    assert_eq!((stats.folded, stats.live), (folded, live), "stats match table at tick {tick}");
}

#[test]
fn forty_unfold_fold_and_unfold_again_keeping_sum_and_zero_allocs() {
    let shared = flat_herding_shared();
    let hunter = hunter_kind(shared);
    let mut options = build_options(shared, |content| {
        content.tick_hz = 10;
        content.capacity.actors = 64;
        let herds = content.world.herds.as_mut().expect("herds");
        herds.fold_after_s = 3;
        herds.edited_margin_m = 0;
    });
    options.stage_ticks = 32;
    let mut block = new_block(shared, &options, &[place_seed(hunter, 40, 120, 0)]);
    let player = spawn_player_at(&mut block, flat_pos(0.0, 0.0));
    assert!(block.shared.stats.record_stages());
    let mut tick = 0_u64;

    // 1. All 40 come out.
    while block.sim.herds.as_ref().expect("herds").folded_total() > 0 {
        tick += 1;
        assert!(tick <= 30, "40 folded members should unfold within 30 ticks");
        step_herds_at(&mut block, tick);
        assert_total_members(&block, 40, tick);
    }
    assert_eq!(block.sim.mobs.live_herded(), 40);

    // 2. Player leaves well past 224 m (staying on the flat slab): all 40 fold back with zero
    //    allocations and Stage::Herds recorded on an active folding tick.
    move_actor(&mut block, player, flat_pos(-200.0, 0.0));
    let mut lapped_fold_tick = false;
    while block.sim.mobs.live_herded() > 0 {
        tick += 1;
        assert!(tick <= 120, "all 40 should fold within 3 seconds + margin");
        let about_to_fold = block.sim.herds.as_ref().expect("herds").folded_total() > 0 && !lapped_fold_tick;
        if about_to_fold {
            let folded_before = block.sim.herds.as_ref().expect("herds").folded_total();
            step_run_tick(&mut block, tick);
            if block.sim.herds.as_ref().expect("herds").folded_total() > folded_before {
                lapped_fold_tick = true;
                assert_eq!(block.sim.laps.lapped[Stage::Herds as usize], 1, "run_tick must lap Stage::Herds");
                #[cfg(not(windows))]
                assert!(
                    block.sim.laps.cpu[Stage::Herds as usize] > std::time::Duration::ZERO,
                    "Stage::Herds must record non-zero CPU on an active folding tick"
                );
            }
        } else {
            let allocs_before = thread_allocations();
            step_herds_at(&mut block, tick);
            assert_eq!(thread_allocations(), allocs_before, "step_herds must not allocate at tick {tick}");
        }
        assert_total_members(&block, 40, tick);
    }
    assert!(lapped_fold_tick, "must exercise Stage::Herds during active folding");
    let snap = block.shared.stats.snapshot(MorkLinkStats::default(), Vec::new());
    assert_eq!(snap.herds.herds, 1);
    assert_eq!(snap.herds.folded, 40);
    assert_eq!(snap.herds.live, 0);
    assert_eq!(snap.herds.far_from_herd, 0);
    assert_eq!(snap.herds.folds, HerdFolds { own: 40, near: 0, new_line: 0 });
    assert_eq!(snap.herds.stayed_live, HerdStayedLive::default());
    let report = snap.to_string();
    assert!(
        report.contains("40 folded, 0 live (0 far)") && report.contains("folded 40 (own 40 near 0 new 0)"),
        "stop report must include folded, live, far and fold breakdown:\n{report}"
    );

    // 3. Player returns: all 40 come out again once despawn holds expire, sum 40 every tick.
    let hold = u64::from(options.content.expiry_ticks());
    move_actor(&mut block, player, flat_pos(0.0, 0.0));
    let mut back_ticks = 0_u64;
    while block.sim.herds.as_ref().expect("herds").folded_total() > 0 {
        tick += 1;
        back_ticks += 1;
        assert!(back_ticks <= hold + 30, "40 members should unfold again once holds clear");
        step_herds_at(&mut block, tick);
        assert_total_members(&block, 40, tick);
    }
    assert_eq!(block.sim.mobs.live_herded(), 40);
}

#[test]
fn away_look_threshold_to_and_fro_and_dash_between_looks() {
    let shared = flat_herding_shared();
    let hunter = hunter_kind(shared);
    let options = build_options(shared, |content| {
        content.tick_hz = 10;
        content.world.interest.horizontal_m = 96;
        let herds = content.world.herds.as_mut().expect("herds");
        herds.unfold_margin_m = 64;
        herds.fold_margin_m = 128; // fold reach = 224 m
        herds.fold_after_s = 4;
    });
    let mut block = new_block(shared, &options, &[place_seed(hunter, 1, 120, 0)]);
    let player = spawn_player_at(&mut block, flat_pos(0.0, 0.0));

    let mut tick = 1_u64;
    assert_eq!(step_herds_at(&mut block, tick).placed, 1);
    let herd_id = block.sim.herds.as_ref().expect("herds").rows[0].id;
    let mob = herd_mobs(&block, herd_id)[0];
    move_actor(&mut block, mob, flat_pos(120.0, 0.0));

    // Align right after a near look so the next look is `tick_hz` ticks away.
    let mut looked = false;
    for _ in 0..10 {
        tick += 1;
        if step_herds_at(&mut block, tick).looked == 1 {
            looked = true;
            break;
        }
    }
    assert!(looked, "mob must receive a look within tick_hz ticks");
    assert_eq!(block.sim.mobs.get(mob).expect("mob").away_looks, 0);

    // 1. One look short of `fold_after_s` (3 away looks) keeps it live; stepping right up to
    //    the tick before the 4th look keeps it live too.
    move_actor(&mut block, player, flat_pos(-120.0, 0.0)); // 240 m > 224 m
    for _ in 0..30 {
        tick += 1;
        assert_eq!(step_herds_at(&mut block, tick).folded, 0);
    }
    assert_eq!(block.sim.mobs.get(mob).expect("mob").away_looks, 3);
    for _ in 0..9 {
        tick += 1;
        let out = step_herds_at(&mut block, tick);
        assert_eq!((out.looked, out.folded), (0, 0));
    }

    // 2. Crossing back across the line on the 4th look resets the count to 0.
    move_actor(&mut block, player, flat_pos(-100.0, 0.0)); // 220 m <= 224 m
    tick += 1;
    let near_out = step_herds_at(&mut block, tick);
    assert_eq!((near_out.looked, near_out.folded), (1, 0));
    assert_eq!(block.sim.mobs.get(mob).expect("mob").away_looks, 0);

    // 3. Three away looks, then a player dashes right beside the mob and leaves again strictly
    //    between the 3rd and 4th looks: the dash does not count, so the 4th look folds it.
    move_actor(&mut block, player, flat_pos(-120.0, 0.0));
    for _ in 0..30 {
        tick += 1;
        assert_eq!(step_herds_at(&mut block, tick).folded, 0);
    }
    assert_eq!(block.sim.mobs.get(mob).expect("mob").away_looks, 3);

    // Dash in for ticks 1..=5 of the gap between looks, then back out before the look on tick 10.
    move_actor(&mut block, player, flat_pos(120.0, 0.0));
    for _ in 0..5 {
        tick += 1;
        let out = step_herds_at(&mut block, tick);
        assert_eq!((out.looked, out.folded), (0, 0));
    }
    move_actor(&mut block, player, flat_pos(-120.0, 0.0));
    for _ in 0..4 {
        tick += 1;
        let out = step_herds_at(&mut block, tick);
        assert_eq!((out.looked, out.folded), (0, 0));
    }
    assert_eq!(block.sim.mobs.get(mob).expect("mob").away_looks, 3, "dash between looks must not reset count");

    tick += 1;
    let fold_out = step_herds_at(&mut block, tick);
    assert_eq!((fold_out.looked, fold_out.folded), (1, 1), "4th away look folds the mob");
    assert_eq!(block.sim.herds.as_ref().expect("herds").rows[0].folded, 1);
    assert_eq!(block.sim.mobs.live_herded(), 0);
}

#[test]
fn strictly_farther_edge_and_vertical_column_nearness() {
    let shared = flat_herding_shared();
    let hunter = hunter_kind(shared);
    let options = build_options(shared, |content| {
        content.tick_hz = 10;
        content.world.interest.horizontal_m = 96;
        content.world.interest.vertical_m = 48;
        let herds = content.world.herds.as_mut().expect("herds");
        herds.unfold_margin_m = 64;
        herds.fold_margin_m = 128; // fold reach = 224 m
        herds.fold_after_s = 2;
    });
    let mut block = new_block(shared, &options, &[place_seed(hunter, 1, 0, 0)]);
    let player = spawn_player_at(&mut block, flat_pos(120.0, 0.0));

    let mut tick = 1_u64;
    assert_eq!(step_herds_at(&mut block, tick).placed, 1);
    let herd_id = block.sim.herds.as_ref().expect("herds").rows[0].id;
    let mob = herd_mobs(&block, herd_id)[0];
    #[allow(clippy::cast_precision_loss, reason = "FLAT_STAND_Y fits exact f32")]
    let stand_y = FLAT_STAND_Y as f32 * VOXEL_METRES + SKIN;
    move_actor(&mut block, mob, pos_metres(0.0, stand_y, 0.0));

    // Exact X edge (224 m), exact Chebyshev corner (224, 224), high above (+380 m), and deep below
    // (-400 m) in the same column must all count as near and keep the mob live.
    for (label, player_pos) in [
        ("exact X edge", pos_metres(224.0, stand_y, 0.0)),
        ("exact Chebyshev corner", pos_metres(224.0, stand_y, 224.0)),
        ("high above in column", pos_metres(0.0, 480.0, 0.0)),
        ("deep below in column", pos_metres(0.0, -400.0, 0.0)),
    ] {
        move_actor(&mut block, player, player_pos);
        for _ in 0..40 {
            tick += 1;
            let out = step_herds_at(&mut block, tick);
            assert_eq!(out.folded, 0, "{label}: player keeps mob live");
        }
        assert_eq!(block.sim.mobs.get(mob).expect("mob live").away_looks, 0, "{label}: away_looks stays 0");
    }

    // Strictly past 224 m on either horizontal axis folds after `fold_after_s` looks.
    move_actor(&mut block, player, pos_metres(224.01, stand_y, 0.0));
    let mut folded = false;
    for _ in 0..25 {
        tick += 1;
        if step_herds_at(&mut block, tick).folded == 1 {
            folded = true;
            break;
        }
    }
    assert!(folded, "player strictly farther than 224 m allows fold");
    assert_eq!(block.sim.herds.as_ref().expect("herds").rows[0].folded, 1);
    assert_eq!(block.sim.mobs.live_herded(), 0);
}

#[test]
fn empty_server_folds_all_and_restart_restarts_looks_losing_nobody() {
    let shared = flat_herding_shared();
    let hunter = hunter_kind(shared);
    let options = build_options(shared, |content| {
        content.tick_hz = 10;
        let herds = content.world.herds.as_mut().expect("herds");
        herds.fold_after_s = 4;
    });
    let seeds = [place_seed(hunter, 6, 120, 0)];
    let dir = Scratch::new("fold-empty-restart");
    let (mut file, mut block) = open_saved(dir.path(), shared, &options, &seeds);

    // Unfold all 6 mobs, then remove the player so nobody is on the server.
    let player = spawn_player_at(&mut block, flat_pos(0.0, 0.0));
    let mut tick = 0_u64;
    while block.sim.herds.as_ref().expect("herds").folded_total() > 0 {
        tick += 1;
        assert!(tick <= 20, "6 folded members on open ground should unfold within 20 ticks");
        step_herds_at(&mut block, tick);
    }
    block.sim.actors.despawn(player);
    assert_eq!(block.sim.mobs.live_herded(), 6);

    // Run 3 full seconds (3 looks per mob, 1 look short of `fold_after_s = 4`), then save and restart.
    for _ in 0..30 {
        tick += 1;
        assert_eq!(step_herds_at(&mut block, tick).folded, 0);
    }
    for (_, mob) in block.sim.mobs.iter() {
        assert_eq!(mob.away_looks, 3);
    }
    block.sim.capture(&mut file, tick, Cut::default());
    file.publish().expect("publish before restart");
    drop((file, block));

    let (mut file2, mut block2) = open_saved(dir.path(), shared, &options, &seeds);
    assert!(!file2.created);
    assert_eq!(block2.sim.herds.as_ref().expect("herds").folded_total(), 0);
    assert_eq!(block2.sim.mobs.live_herded(), 6);
    for (_, mob) in block2.sim.mobs.iter() {
        assert_eq!(mob.away_looks, 0, "away looks must not be saved across restart");
    }

    // 3 full seconds after restart: still nobody folded because looks started anew.
    let mut tick2 = 0_u64;
    for _ in 0..30 {
        tick2 += 1;
        assert_eq!(step_herds_at(&mut block2, tick2).folded, 0, "must not fold before fresh count completes");
        assert_total_members(&block2, 6, tick2);
    }

    // Step part-way into the 4th second until at least one mob has folded and at least one is still
    // live, then save and restart mid-fold to verify nobody is lost or doubled.
    while block2.sim.herds.as_ref().expect("herds").folded_total() == 0 {
        tick2 += 1;
        assert!(tick2 <= 40, "at least one of 6 away mobs should fold within 40 ticks after restart");
        step_herds_at(&mut block2, tick2);
        assert_total_members(&block2, 6, tick2);
    }
    let mid_folded = block2.sim.herds.as_ref().expect("herds").folded_total();
    let mid_live = block2.sim.mobs.live_herded();
    assert!(mid_folded > 0 && mid_live > 0, "mid-fold split has both folded ({mid_folded}) and live ({mid_live})");
    block2.sim.capture(&mut file2, tick2, Cut::default());
    file2.publish().expect("publish mid-fold");
    drop((file2, block2));

    let (_, mut block3) = open_saved(dir.path(), shared, &options, &seeds);
    assert_eq!(block3.sim.herds.as_ref().expect("herds").folded_total(), mid_folded);
    assert_eq!(block3.sim.mobs.live_herded(), mid_live);
    for tick3 in 1..=30_u64 {
        assert_eq!(step_herds_at(&mut block3, tick3).folded, 0, "remaining live mobs restart looks anew");
        assert_total_members(&block3, 6, tick3);
    }
    for tick3 in 31..=40_u64 {
        step_herds_at(&mut block3, tick3);
        assert_total_members(&block3, 6, tick3);
    }
    assert_eq!(block3.sim.herds.as_ref().expect("herds").folded_total(), 6);
    assert_eq!(block3.sim.mobs.live_herded(), 0);
}

#[test]
fn falling_mob_waits_to_land_while_in_block_folds_and_non_herding_never_folds() {
    let shared = flat_herding_shared();
    let hunter = hunter_kind(shared);
    let crawler = crawler_kind(shared);
    let stone = stone_block(shared);
    let options = build_options(shared, |content| {
        content.tick_hz = 20;
        content.world.max_edited_chunks = 8;
        let herds = content.world.herds.as_mut().expect("herds");
        herds.fold_after_s = 2;
        herds.edited_margin_m = 0;
    });
    assert!(options.herd_table.of(crawler).is_none(), "crawler must have no herd entry");

    // 1. Falling mob: drop height derived from the kind's habitus so it stays airborne past
    //    `fold_after_s`, keeping its away count and folding on the first look after landing.
    let habitus = options.habitus_table.of(hunter).expect("hunter habitus");
    let fall_time_s = 2.75_f32;
    let t_accel = fall_time_s.min(habitus.terminal_speed / habitus.gravity);
    let t_coast = (fall_time_s - t_accel).max(0.0);
    let drop_m = 0.5 * habitus.gravity * t_accel * t_accel + habitus.terminal_speed * t_coast + 2.0;
    #[allow(clippy::cast_precision_loss, reason = "FLAT_STAND_Y fits exact f32")]
    let start_y = FLAT_STAND_Y as f32 * VOXEL_METRES + SKIN + drop_m;

    let mut block = new_block(shared, &options, &[place_seed(hunter, 1, 120, 0)]);
    let player = spawn_player_at(&mut block, flat_pos(0.0, 0.0));
    step_herds_at(&mut block, 1);
    let herd_id = block.sim.herds.as_ref().expect("herds").rows[0].id;
    let faller = herd_mobs(&block, herd_id)[0];
    let actor = block.sim.actors.get_mut(faller).expect("faller");
    actor.state.position = pos_metres(120.0, start_y, 0.0);
    actor.state.velocity = [0.0; 3];
    actor.state.grounded = false;
    block.sim.actors.despawn(player);

    // Also spawn a non-herding crawler on the ground; it must never fold.
    let crawler_handle = spawn_unherded_at(&mut block, crawler, flat_pos(60.0, 0.0));

    let mut landed_at = None;
    let mut folded_at = None;
    let mut saw_airborne_at_count = false;
    for tick in 2..=120_u64 {
        step_run_tick(&mut block, tick);
        if block.sim.actors.get(faller).is_none() {
            folded_at = Some(tick);
            break;
        }
        let grounded = block.sim.actors.get(faller).expect("faller").state.grounded;
        let away = block.sim.mobs.get(faller).expect("mob").away_looks;
        if !grounded {
            assert_eq!(
                block.sim.herds.as_ref().expect("herds").rows[0].folded,
                0,
                "must not fold in air at tick {tick}"
            );
            assert_eq!(herd_stats(&block).stayed_live.total(), 0, "airborne wait is not counted as blocked");
            if away == 2 {
                saw_airborne_at_count = true;
            }
        } else if landed_at.is_none() {
            landed_at = Some(tick);
        }
    }
    assert!(saw_airborne_at_count, "faller must reach fold_after_s while still airborne");
    let landed_tick = landed_at.expect("faller lands on flat slab");
    let folded_tick = folded_at.expect("faller folds after landing");
    assert!(
        folded_tick > landed_tick && folded_tick <= landed_tick + 20,
        "kept away count must fold on the first look after landing (landed {landed_tick}, folded {folded_tick})"
    );
    assert!(block.sim.actors.get(crawler_handle).is_some(), "non-herding kind never folds");

    // 2. Mob with a solid block in its body folds like any other.
    let mut stuck_block = new_block(shared, &options, &[place_seed(hunter, 1, 120, 0)]);
    let p2 = spawn_player_at(&mut stuck_block, flat_pos(0.0, 0.0));
    step_herds_at(&mut stuck_block, 1);
    let stuck_herd = stuck_block.sim.herds.as_ref().expect("herds").rows[0].id;
    let stuck_mob = herd_mobs(&stuck_block, stuck_herd)[0];
    let voxel = stuck_block.sim.actors.get(stuck_mob).expect("mob").state.position.voxel();
    edit_voxel(&mut stuck_block, VoxelPos::new(voxel[0], voxel[1], voxel[2]), stone);
    stuck_block.sim.actors.despawn(p2);

    let mut stuck_folded = false;
    for tick in 2..=60_u64 {
        step_run_tick(&mut stuck_block, tick);
        if stuck_block.sim.actors.get(stuck_mob).is_none() {
            stuck_folded = true;
            break;
        }
    }
    assert!(stuck_folded, "mob with a block in its body must fold");
    assert_eq!(stuck_block.sim.herds.as_ref().expect("herds").rows[0].folded, 1);
}

fn check_full_table_near_herd_blocks(shared: &SharedContent, options: &crate::ServerOptions) {
    let hunter = hunter_kind(shared);
    let steerer = steerer_kind(shared);

    // Nearby herd of same kind is full (`folded + live == max_per_herd`).
    let mut full_near = new_block(shared, options, &[place_seed(hunter, 2, -120, 0), place_seed(hunter, 2, -20, 0)]);
    let p_near = spawn_player_at(&mut full_near, flat_pos(-240.0, 0.0));
    let mut tick = 1_u64;
    step_herds_at(&mut full_near, tick);
    let near_id1 = full_near.sim.herds.as_ref().expect("herds").rows[0].id;
    let near_id2 = full_near.sim.herds.as_ref().expect("herds").rows[1].id;
    full_near.sim.herds.as_mut().expect("herds").rows[1].folded = 1;
    let h2_live = spawn_unherded_at(&mut full_near, hunter, flat_pos(240.0, 0.0));
    full_near.sim.mobs.set_herd(h2_live, near_id2);
    let h1_mobs = herd_mobs(&full_near, near_id1);
    move_actor(&mut full_near, h1_mobs[0], flat_pos(-20.0, 0.0)); // right on herd 2's place
    move_actor(&mut full_near, h1_mobs[1], flat_pos(240.0, 0.0));
    move_actor(&mut full_near, p_near, flat_pos(240.0, 0.0)); // 260 m > 224 m from stray
    for _ in 0..40 {
        tick += 1;
        assert_eq!(step_herds_at(&mut full_near, tick).folded, 0, "full near herd (folded + live) must not accept");
    }
    assert_eq!(herd_stats(&full_near).stayed_live, HerdStayedLive { no_line: 1, no_room: 0 });

    // Nearby herd with room belongs to a different kind (`steerer` vs `hunter`).
    let mut wrong_kind = new_block(shared, options, &[place_seed(hunter, 2, -120, 0), place_seed(steerer, 1, -20, 0)]);
    let p_wk = spawn_player_at(&mut wrong_kind, flat_pos(-240.0, 0.0));
    let mut t2 = 1_u64;
    step_herds_at(&mut wrong_kind, t2);
    let wk_id1 = wrong_kind.sim.herds.as_ref().expect("herds").rows[0].id;
    let wk_mobs = herd_mobs(&wrong_kind, wk_id1);
    move_actor(&mut wrong_kind, wk_mobs[0], flat_pos(-20.0, 0.0));
    move_actor(&mut wrong_kind, wk_mobs[1], flat_pos(240.0, 0.0));
    move_actor(&mut wrong_kind, p_wk, flat_pos(240.0, 0.0));
    for _ in 0..40 {
        t2 += 1;
        assert_eq!(step_herds_at(&mut wrong_kind, t2).folded, 0, "hunter must not fold into steerer herd");
    }
    assert_eq!(herd_stats(&wrong_kind).stayed_live, HerdStayedLive { no_line: 1, no_room: 0 });
}

#[test]
fn full_table_with_only_far_herd_or_full_near_herds_stays_live_and_counts() {
    let shared = flat_herding_shared();
    let hunter = hunter_kind(shared);
    let options = build_options(shared, |content| {
        content.tick_hz = 10;
        let herds = content.world.herds.as_mut().expect("herds");
        herds.max_herds = 2;
        herds.max_per_herd = 2;
        herds.max_members = 16;
        herds.join_radius_m = 64;
        herds.fold_after_s = 2;
    });

    // Full table, only a far herd has room: mob stays live, is counted as `no_line` and
    // `far_from_herd`, far herd stays untouched, and mob folds on its next look once a line frees.
    let mut far_block = new_block(shared, &options, &[place_seed(hunter, 2, -120, 0), place_seed(hunter, 1, 220, 0)]);
    let player = spawn_player_at(&mut far_block, flat_pos(-240.0, 0.0));
    let mut tick = 1_u64;
    let id1 = far_block.sim.herds.as_ref().expect("herds").rows[0].id;
    let id2 = far_block.sim.herds.as_ref().expect("herds").rows[1].id;
    step_herds_at(&mut far_block, tick);
    let mut h1_mobs = herd_mobs(&far_block, id1);
    assert_eq!(h1_mobs.len(), 2);
    let straggler = h1_mobs.remove(0);
    let keeper = h1_mobs.remove(0);
    move_actor(&mut far_block, straggler, flat_pos(-20.0, 0.0)); // 100 m from herd 1, 240 m from herd 2
    move_actor(&mut far_block, keeper, flat_pos(240.0, 0.0));
    move_actor(&mut far_block, player, flat_pos(420.0, 0.0)); // keeps keeper live, > 160 m from herd 2
    for _ in 0..40 {
        tick += 1;
        assert_eq!(step_herds_at(&mut far_block, tick).folded, 0);
    }
    assert!(far_block.sim.actors.get(straggler).is_some(), "straggler must stay live");
    assert_eq!(far_block.sim.mobs.get(straggler).expect("mob").away_looks, 2, "count caps at fold_after_s");
    assert_eq!(far_block.sim.herds.as_ref().expect("herds").get(id2).expect("herd 2").folded, 1, "far herd untouched");
    let stats = herd_stats(&far_block);
    assert_eq!(stats.stayed_live, HerdStayedLive { no_line: 1, no_room: 0 });
    assert_eq!(stats.far_from_herd, 2, "both straggler and keeper are beyond join_radius_m from herd 1");
    let report = far_block.shared.stats.snapshot(MorkLinkStats::default(), Vec::new()).to_string();
    assert!(report.contains("stayed live 1 (no line 1 no room 0)"), "report missing stayed_live:\n{report}");

    // Free herd 2 on the flat slab with player 360 m from straggler: straggler retries and folds on
    // its very next look (<= tick_hz ticks).
    move_actor(&mut far_block, player, flat_pos(340.0, 0.0));
    tick += 1;
    step_herds_at(&mut far_block, tick);
    let h2_mob = herd_mobs(&far_block, id2)[0];
    far_block.sim.despawn_mob(h2_mob).expect("despawn removes herd 2");
    assert_eq!(far_block.sim.herds.as_ref().expect("herds").len(), 1);
    let mut retried_fold = false;
    for _ in 0..10 {
        tick += 1;
        if step_herds_at(&mut far_block, tick).folded == 1 {
            retried_fold = true;
            break;
        }
    }
    assert!(retried_fold, "blocked mob must fold on its next look once a line opens");
    assert_eq!(herd_stats(&far_block).stayed_live, HerdStayedLive::default());

    check_full_table_near_herd_blocks(shared, &options);
}

/// Places drawn on the flat slab, wide enough that a player at one end leaves mobs at the other past folding reach.
fn drawn_metres(draws: &mut HerdStream) -> (i32, i32) {
    let mut along = |half: u32| {
        let metres = i64::try_from(draws.below(2 * u64::from(half) + 1)).expect("fits") - i64::from(half);
        i32::try_from(metres).expect("fits")
    };
    (along(240), along(40))
}

/// Does one drawn act between two ticks: moves the player, a mob or a herd's place, or spawns or despawns a mob.
fn drawn_act(block: &mut Block, kind: u8, player: ActorHandle, draws: &mut HerdStream) {
    let (x, z) = drawn_metres(draws);
    #[allow(clippy::cast_precision_loss, reason = "hundreds of metres fit exact f32")]
    let place = flat_pos(x as f32, z as f32);
    let mobs: Vec<u16> = block.sim.mobs.iter().map(|(id, _)| id).collect();
    let mob = (!mobs.is_empty()).then(|| {
        let id = mobs[usize::try_from(draws.below(mobs.len() as u64)).expect("fits")];
        block.sim.actors.occupant(id).expect("mob slot holds an actor").0
    });
    let rows = &mut block.sim.herds.as_mut().expect("herds").rows;
    let row = (!rows.is_empty()).then(|| usize::try_from(draws.below(rows.len() as u64)).expect("fits"));
    match (draws.below(6), mob, row) {
        (0, _, _) => move_actor(block, player, place),
        (1, Some(mob), _) => move_actor(block, mob, place),
        (2, _, Some(row)) => rows[row].place = HerdPos::from_metres(x, z),
        (3, Some(mob), _) => block.sim.despawn_mob(mob).expect("a live mob despawns"),
        (4, _, _) if mobs.len() < 12 => {
            spawn_unherded_at(block, kind, place);
        }
        // A member out of its herd, as a coming out has it, but anywhere.
        (5, _, Some(row)) if mobs.len() < 12 && rows[row].folded > 0 => {
            rows[row].folded -= 1;
            let herd = rows[row].id;
            let state = ActorState { position: place, ..block.sim.actors.get(player).expect("player").state };
            block.sim.register_mob(&block.shared, kind, Some(herd), |_, _, _, _| Ok(state)).expect("mob slot");
        }
        _ => {}
    }
}

/// The herd gauges are counted as mobs change and never by a walk over them, so every way a mob's part in them can
/// change is drawn here, and the counts held against the walk after each step of it.
#[test]
fn counted_gauges_are_what_a_walk_over_every_mob_finds() {
    let shared = flat_herding_shared();
    let hunter = hunter_kind(shared);
    let options = build_options(shared, |content| {
        content.tick_hz = 10;
        let herds = content.world.herds.as_mut().expect("herds");
        herds.max_herds = 3;
        herds.max_per_herd = 3;
        herds.max_members = 6;
        herds.join_radius_m = 48;
        herds.fold_after_s = 2;
    });
    let join_radius_m = options.content.world.herds.expect("herds").join_radius_m;
    let mut block = new_block(shared, &options, &[place_seed(hunter, 2, -120, 0), place_seed(hunter, 2, 120, 0)]);
    let player = spawn_player_at(&mut block, flat_pos(0.0, 0.0));
    let mut draws = HerdStream::for_herd(11, block.sim.herds.as_ref().expect("herds").rows[0].id, 0);
    // Whether each mob was far from its herd's place when it was last looked at.
    let mut far: BTreeMap<(u16, u32), bool> = BTreeMap::new();
    let (mut most, mut folds_back) = (HerdCounts::default(), 0_u32);
    for tick in 1..=20_000_u64 {
        let phase = block.sim.herds.as_ref().expect("herds").look_phase;
        let out = step_herds_at(&mut block, tick);
        folds_back += out.folded;
        for acted in [false, true] {
            if acted {
                if draws.below(3) > 0 {
                    continue;
                }
                drawn_act(&mut block, hunter, player, &mut draws);
            }
            let mut walked = HerdCounts::default();
            for (id, mob) in block.sim.mobs.iter() {
                walked.stayed_live.no_line += u32::from(mob.fold_block() == Some(FoldBlock::NoLine));
                walked.stayed_live.no_room += u32::from(mob.fold_block() == Some(FoldBlock::NoRoom));
                let Some(herd) = mob.herd() else { continue };
                walked.live += 1;
                let (handle, actor) = block.sim.actors.occupant(id).expect("mob slot holds an actor");
                let looked_at = !acted && u32::from(id) % options.content.tick_hz == phase;
                let mob = (handle.id, handle.generation);
                if looked_at || !far.contains_key(&mob) {
                    let place = block.sim.herds.as_ref().expect("herds").get(herd).expect("its herd").place;
                    let is_far = !within_join_radius(&actor.state.position, &place.to_position(), join_radius_m);
                    far.insert(mob, is_far);
                }
                walked.far += u32::from(far[&mob]);
            }
            assert_eq!(block.sim.mobs.herd_counts(), walked, "at tick {tick}, after the act between ticks: {acted}");
            most.live = most.live.max(walked.live);
            most.far = most.far.max(walked.far);
            most.stayed_live.no_line = most.stayed_live.no_line.max(walked.stayed_live.no_line);
            most.stayed_live.no_room = most.stayed_live.no_room.max(walked.stayed_live.no_room);
        }
    }
    let seen = [most.live, most.far, most.stayed_live.no_line, most.stayed_live.no_room, folds_back];
    assert!(seen.iter().all(|&count| count > 0), "the run must draw each gauge: {seen:?}");
}

#[test]
fn last_member_away_from_herd_on_full_table_takes_the_line_it_empties() {
    let shared = flat_herding_shared();
    let hunter = hunter_kind(shared);
    let options = build_options(shared, |content| {
        content.tick_hz = 10;
        let herds = content.world.herds.as_mut().expect("herds");
        herds.max_herds = 2;
        herds.max_per_herd = 4;
        herds.max_members = 8;
        herds.join_radius_m = 64;
        herds.fold_after_s = 2;
    });
    let mut block = new_block(shared, &options, &[place_seed(hunter, 1, 100, 0), place_seed(hunter, 1, 400, 0)]);
    let old_id = block.sim.herds.as_ref().expect("herds").rows[0].id;
    let old_home = block.sim.herds.as_ref().expect("herds").rows[0].home;
    let player = spawn_player_at(&mut block, flat_pos(0.0, 0.0));

    let mut tick = 1_u64;
    assert_eq!(step_herds_at(&mut block, tick).placed, 1);
    let sole_mob = herd_mobs(&block, old_id)[0];
    let target_pos = flat_pos(200.0, 12.0);
    move_actor(&mut block, sole_mob, target_pos);
    block.sim.actors.despawn(player);

    for _ in 0..25 {
        tick += 1;
        step_herds_at(&mut block, tick);
        if block.sim.mobs.live_herded() == 0 {
            break;
        }
    }
    assert_eq!(block.sim.mobs.live_herded(), 0, "last member must take the line it empties");
    let herds = block.sim.herds.as_ref().expect("herds");
    assert_eq!(herds.len(), 2);
    assert!(herds.get(old_id).is_none(), "emptied old line must be removed");
    let new_row = herds.rows[1];
    assert_eq!(new_row.id.get(), 3, "herd ids are never reused");
    assert!(herds.rows[0].id < new_row.id, "table stays in ascending HerdId order");
    assert_eq!(new_row.folded, 1);
    assert_eq!(new_row.kind, hunter);
    assert_eq!(new_row.place, HerdPos::from_position(&target_pos));
    assert_eq!(new_row.home, old_home, "new line keeps old herd's home");
    assert_eq!(new_row.goal, new_row.place);
    assert_eq!(new_row.trips, 0);
    assert_eq!(new_row.wait_ticks, 0);
    assert_eq!(new_row.search, SearchProgress::ZERO);
    assert_eq!(new_row.quiet_ticks, 0);

    let kind_herd = options.herd_table.of(hunter).expect("hunter herd");
    let rest_min = u32::try_from(duration_ticks(kind_herd.rest_min_s, options.content.tick_hz)).expect("fits");
    let rest_max = u32::try_from(duration_ticks(kind_herd.rest_max_s, options.content.tick_hz)).expect("fits");
    let mut stream = HerdStream::for_herd(options.secret_seed, new_row.id, 0);
    let expected_rest = u32::try_from(stream.range_u64(u64::from(rest_min), u64::from(rest_max))).expect("fits");
    assert_eq!(new_row.rest_ticks, expected_rest, "new folded line rests from HerdStream(secret, id, 0)");

    let stats = herd_stats(&block);
    assert_eq!(stats.folds, HerdFolds { own: 0, near: 0, new_line: 1 });
    assert_eq!(stats.stayed_live, HerdStayedLive::default());
}

#[test]
fn full_member_sum_moves_herded_mobs_and_blocks_unherded() {
    let shared = flat_herding_shared();
    let hunter = hunter_kind(shared);
    let options = build_options(shared, |content| {
        content.tick_hz = 10;
        let herds = content.world.herds.as_mut().expect("herds");
        herds.max_herds = 4;
        herds.max_per_herd = 4;
        herds.max_members = 4;
        herds.join_radius_m = 64;
        herds.fold_after_s = 2;
    });
    let mut block = new_block(shared, &options, &[place_seed(hunter, 2, 0, 0), place_seed(hunter, 2, 200, 0)]);
    let id1 = block.sim.herds.as_ref().expect("herds").rows[0].id;
    let id2 = block.sim.herds.as_ref().expect("herds").rows[1].id;
    let player = spawn_player_at(&mut block, flat_pos(-120.0, 0.0));
    let mut tick = 1_u64;
    step_herds_at(&mut block, tick);
    let h1_mobs = herd_mobs(&block, id1);
    assert_eq!(h1_mobs.len(), 2);

    // Move herd 1's members: one beside herd 2 (rule 2), one alone far away (rule 3).
    move_actor(&mut block, h1_mobs[0], flat_pos(200.0, 0.0));
    move_actor(&mut block, h1_mobs[1], flat_pos(-200.0, 0.0));
    // Spawn two unherded mobs: one beside herd 2 (which has line room), one far away (free lines).
    let unherded_near = spawn_unherded_at(&mut block, hunter, flat_pos(205.0, 0.0));
    let unherded_alone = spawn_unherded_at(&mut block, hunter, flat_pos(400.0, 0.0));
    block.sim.actors.despawn(player);

    for _ in 0..35 {
        tick += 1;
        step_herds_at(&mut block, tick);
        assert_total_members(&block, 4, tick);
    }
    assert!(block.sim.actors.get(h1_mobs[0]).is_none(), "herded member joins nearby herd when sum is full");
    assert!(block.sim.actors.get(h1_mobs[1]).is_none(), "herded member opens new line when sum is full");
    assert!(block.sim.herds.as_ref().expect("herds").get(id1).is_none(), "emptied herd 1 removed");
    assert_eq!(block.sim.herds.as_ref().expect("herds").get(id2).expect("herd 2").folded, 3);
    assert_eq!(block.sim.herds.as_ref().expect("herds").len(), 2);

    assert!(block.sim.actors.get(unherded_near).is_some(), "unherded mob blocked from nearby herd when sum full");
    assert!(block.sim.actors.get(unherded_alone).is_some(), "unherded mob blocked from new line when sum full");
    let stats = herd_stats(&block);
    assert_eq!(stats.folds, HerdFolds { own: 0, near: 1, new_line: 1 });
    assert_eq!(stats.stayed_live, HerdStayedLive { no_line: 0, no_room: 2 });

    // With room in `max_members`, an unherded mob opens a line whose `home == place`.
    let room_opts = build_options(shared, |content| {
        content.tick_hz = 10;
        let herds = content.world.herds.as_mut().expect("herds");
        herds.max_herds = 4;
        herds.max_members = 8;
        herds.fold_after_s = 2;
    });
    let mut room_block = new_block(shared, &room_opts, &[]);
    let alone_pos = flat_pos(150.0, -30.0);
    spawn_unherded_at(&mut room_block, hunter, alone_pos);
    for t in 1..=25_u64 {
        step_herds_at(&mut room_block, t);
    }
    let rows = &room_block.sim.herds.as_ref().expect("herds").rows;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].place, HerdPos::from_position(&alone_pos));
    assert_eq!(rows[0].home, rows[0].place, "unherded mob sets home to where it folded");
}

fn check_newcomer_resets_widened_herd(join_own: bool) {
    let shared = flat_herding_shared();
    let hunter = hunter_kind(shared);
    let options = build_options(shared, |content| {
        content.tick_hz = 10;
        content.world.max_edited_chunks = 16;
        let herds = content.world.herds.as_mut().expect("herds");
        herds.near_radius_m = 4;
        herds.wide_radius_m = 16;
        herds.widen_after_s = 5; // 50 ticks
        herds.fold_after_s = 6; // 60 ticks
        herds.edited_margin_m = 0;
    });
    let mut block = new_block(shared, &options, &[place_seed(hunter, 3, 120, 0)]);
    let player = spawn_player_at(&mut block, flat_pos(0.0, 0.0));
    let mut tick = 1_u64;
    let herd_id = block.sim.herds.as_ref().expect("herds").rows[0].id;

    let newcomer = if join_own {
        step_herds_at(&mut block, tick);
        let mobs = herd_mobs(&block, herd_id);
        // Leave 2 folded and keep 1 live as the newcomer that stays away while the herd widens.
        for &extra in &mobs[1..] {
            block.sim.despawn_mob(extra).expect("trim extra");
        }
        block.sim.herds.as_mut().expect("herds").rows[0].folded = 2;
        mobs[0]
    } else {
        spawn_unherded_at(&mut block, hunter, flat_pos(360.0, 0.0))
    };

    // Block all near spots (<= 4 m) around (120, 0), leaving wide spots (5..16 m) open.
    fill_flat_column_box(&mut block, 120, 0, 5, FLAT_FLOOR_Y, AIR);
    move_actor(&mut block, newcomer, flat_pos(240.0, 240.0)); // > 224 m from player at (0, 0)

    // Run 50 ticks: herd reaches `widen_after_s` (wait_ticks == 50) while newcomer racks up 5 looks.
    for _ in 0..50 {
        tick += 1;
        assert_eq!(step_herds_at(&mut block, tick).placed, 0);
    }
    assert_eq!(block.sim.herds.as_ref().expect("herds").rows[0].wait_ticks, 50);
    assert_ne!(block.sim.herds.as_ref().expect("herds").rows[0].search, SearchProgress::ZERO);
    assert_eq!(block.sim.mobs.get(newcomer).expect("newcomer").away_looks, 5);

    // Player leaves well past 224 m; newcomer is within `join_radius_m` of the herd and folds on
    // its next look (quiet_ticks stays << fold_after_s = 60).
    move_actor(&mut block, player, flat_pos(-180.0, 0.0));
    move_actor(&mut block, newcomer, flat_pos(120.0, 0.0));
    let mut folded = false;
    for _ in 0..10 {
        tick += 1;
        if step_herds_at(&mut block, tick).folded == 1 {
            folded = true;
            break;
        }
    }
    assert!(folded, "newcomer must fold into widened herd within one look period");
    let row = block.sim.herds.as_ref().expect("herds").rows[0];
    assert_eq!((row.wait_ticks, row.search, row.quiet_ticks), (0, SearchProgress::ZERO, 0));
    let folds = herd_stats(&block).folds;
    if join_own {
        assert_eq!(folds.own, 1);
    } else {
        assert_eq!(folds.near, 1);
    }

    // Player returns immediately (well within `fold_after_s`): nothing unfolds beyond
    // `near_radius_m` before the full `widen_after_s` (50 ticks) elapse again.
    move_actor(&mut block, player, flat_pos(0.0, 0.0));
    for wait in 0..50_u32 {
        tick += 1;
        assert_eq!(step_herds_at(&mut block, tick).placed, 0, "must not widen early at tick {wait}");
    }
    assert_eq!(herd_stats(&block).unfolded_wide, 0);
    let mut placed_wide = false;
    for _ in 0..5 {
        tick += 1;
        if step_herds_at(&mut block, tick).placed > 0 {
            placed_wide = true;
            break;
        }
    }
    assert!(placed_wide, "herd must widen again once full widen_after_s elapses");
    assert!(herd_stats(&block).unfolded_wide > 0);
}

#[test]
fn newcomer_resets_widened_herd_wait_search_and_quiet_within_minute() {
    check_newcomer_resets_widened_herd(true);
    check_newcomer_resets_widened_herd(false);
}

fn check_no_circle_boundary(shared: &SharedContent, options: &crate::ServerOptions, unfold_reach: f32) {
    let hunter = hunter_kind(shared);
    let player_kind = options.habitus_table.player_kind();
    // Exact ULP boundary check: herd at exactly 160 m (unfolding) vs both an owned member and an
    // unherded mob at `224.0.next_up()` (strictly past fold_reach) must NOT join the 160 m herd.
    let mut edge = new_block(shared, options, &[place_seed(hunter, 2, 160, 0)]);
    let edge_limits = edge.sim.herds.as_ref().expect("herds").limits;
    let edge_herd = edge.sim.herds.as_ref().expect("herds").rows[0].id;
    spawn_player_at(&mut edge, flat_pos(0.0, 0.0));
    let boundary_owned = spawn_unherded_at(&mut edge, hunter, flat_pos(224.0_f32.next_up(), 0.0));
    edge.sim.mobs.set_herd(boundary_owned, edge_herd);
    let boundary_free = spawn_unherded_at(&mut edge, hunter, flat_pos(224.0_f32.next_up(), 0.0));
    let edge_players = PlayerPositions::gather(&edge.sim.actors, player_kind);
    for tick in 1..=15_u64 {
        edge.sim.actors.begin_tick(tick);
        edge.sim.step_fold(&edge.shared, &edge_players, edge_limits);
    }
    assert!(edge.sim.actors.get(boundary_owned).is_none() && edge.sim.actors.get(boundary_free).is_none());
    let edge_rows = &edge.sim.herds.as_ref().expect("herds").rows;
    assert_eq!(edge_rows.len(), 2, "must open a new line rather than join the unfolding herd at 160 m");
    assert_eq!(edge_rows[0].folded, 2, "unfolding herd at 160 m must receive no fold");
    assert_eq!(edge_rows[1].folded, 2);
    assert_eq!(edge.sim.herd_stats().folds, HerdFolds { own: 0, near: 1, new_line: 1 });
    assert!(
        !edge_players.any_within(&edge_rows[1].place.to_position(), unfold_reach),
        "new line at fold boundary must lie strictly outside unfold_reach"
    );
}

#[test]
fn no_circle_every_fold_target_stays_outside_unfold_reach() {
    let shared = flat_herding_shared();
    let hunter = hunter_kind(shared);
    // Tightest legal margins: `fold_margin_m == unfold_margin_m + join_radius_m` (128 == 64 + 64).
    let options = build_options(shared, |content| {
        content.tick_hz = 10;
        content.world.interest.horizontal_m = 96;
        let herds = content.world.herds.as_mut().expect("herds");
        herds.max_herds = 16;
        herds.max_per_herd = 32;
        herds.max_members = 128;
        herds.unfold_margin_m = 64; // unfold reach = 160 m
        herds.join_radius_m = 64;
        herds.fold_margin_m = 128; // fold reach = 224 m
        herds.fold_after_s = 1;
    });
    let unfold_reach = 160.0_f32;
    let player_kind = options.habitus_table.player_kind();
    check_no_circle_boundary(shared, &options, unfold_reach);

    // Sweep with multiple players and herds around 160 m..230 m covering rules 1, 2, and 3:
    // call `step_fold` alone so no same-tick unfolding can mask a forbidden fold into an active
    // line, and judge every line that gained.
    let seeds = [
        place_seed(hunter, 2, 158, 0),
        place_seed(hunter, 2, 160, 0),
        place_seed(hunter, 2, 161, 0),
        place_seed(hunter, 2, 180, 0),
        place_seed(hunter, 2, 230, 10),
    ];
    let mut block = new_block(shared, &options, &seeds);
    let sweep_limits = block.sim.herds.as_ref().expect("herds").limits;
    let id_at_160 = block.sim.herds.as_ref().expect("herds").rows[1].id;
    let id_at_230 = block.sim.herds.as_ref().expect("herds").rows[4].id;
    spawn_player_at(&mut block, flat_pos(0.0, 0.0));
    spawn_player_at(&mut block, flat_pos(0.0, 250.0));

    for x in [223.9_f32, 224.0, 224.01, 225.0, 240.0, 290.0] {
        spawn_unherded_at(&mut block, hunter, flat_pos(x, 0.0));
        spawn_unherded_at(&mut block, hunter, flat_pos(x, 60.0));
    }
    let owned_near_edge = spawn_unherded_at(&mut block, hunter, flat_pos(224.01, 0.0));
    block.sim.mobs.set_herd(owned_near_edge, id_at_160);
    let owned_far_herd = spawn_unherded_at(&mut block, hunter, flat_pos(230.0, 10.0));
    block.sim.mobs.set_herd(owned_far_herd, id_at_230);

    let mut total_folded = 0_u32;
    for tick in 1..=30_u64 {
        block.sim.actors.begin_tick(tick);
        let before: Vec<(HerdId, u16)> =
            block.sim.herds.as_ref().expect("herds").rows.iter().map(|r| (r.id, r.folded)).collect();
        let players = PlayerPositions::gather(&block.sim.actors, player_kind);
        let out = block.sim.step_fold(&block.shared, &players, sweep_limits);
        total_folded += out.folded;
        if out.folded > 0 {
            let mut gained = 0_u32;
            for row in &block.sim.herds.as_ref().expect("herds").rows {
                let prev = before.iter().find(|(id, _)| *id == row.id).map_or(0, |(_, f)| *f);
                if row.folded > prev {
                    gained += u32::from(row.folded - prev);
                    assert!(
                        !players.any_within(&row.place.to_position(), unfold_reach),
                        "herd {:?} at {:?} received a fold while inside unfold_reach at tick {tick}",
                        row.id,
                        row.place
                    );
                }
            }
            assert_eq!(gained, out.folded, "every fold at tick {tick} must appear as a gained line");
        }
    }
    assert!(total_folded >= 6, "sweep must fold multiple mobs across the boundary");
    let sweep_folds = block.sim.herd_stats().folds;
    assert!(
        sweep_folds.own > 0 && sweep_folds.near > 0 && sweep_folds.new_line > 0,
        "sweep must exercise own, near, and new_line folds: {sweep_folds:?}"
    );
}

#[test]
fn two_on_one_tick_start_one_line_together_and_exact_tie_takes_first_in_table() {
    let shared = flat_herding_shared();
    let hunter = hunter_kind(shared);
    let options = build_options(shared, |content| {
        content.tick_hz = 10;
        let herds = content.world.herds.as_mut().expect("herds");
        herds.max_herds = 4;
        herds.max_members = 32;
        herds.join_radius_m = 64;
        herds.fold_after_s = 2;
    });

    // 1. Place two mobs in slots `0` and `10` (same look phase modulo tick_hz = 10), 40 m apart,
    //    with no herd near: both fold on the same tick into ONE line at slot 0's position.
    let mut pair = new_block(shared, &options, &[]);
    let mut handles = Vec::new();
    for _ in 0..11 {
        handles.push(spawn_unherded_at(&mut pair, hunter, flat_pos(100.0, 0.0)));
    }
    for &extra in &handles[1..10] {
        pair.sim.despawn_mob(extra).expect("remove middle slots");
    }
    let first_slot = handles[0];
    let second_slot = handles[10];
    assert_eq!(first_slot.id % 10, second_slot.id % 10, "both mobs must share one look phase");
    let first_pos = flat_pos(100.0, 0.0);
    let second_pos = flat_pos(140.0, 0.0);
    move_actor(&mut pair, first_slot, first_pos);
    move_actor(&mut pair, second_slot, second_pos);

    let mut fold_tick = None;
    for tick in 1..=25_u64 {
        let out = step_herds_at(&mut pair, tick);
        if out.folded > 0 {
            fold_tick = Some((tick, out));
            break;
        }
    }
    let (_, out) = fold_tick.expect("both mobs fold on one tick");
    assert_eq!((out.looked, out.folded), (2, 2), "both mobs must fold on the exact same tick");
    let rows = &pair.sim.herds.as_ref().expect("herds").rows;
    assert_eq!(rows.len(), 1, "second mob must join the line the first mob just opened");
    assert_eq!(rows[0].place, HerdPos::from_position(&first_pos), "new line stands where lower-slot mob stood");
    assert_eq!(rows[0].folded, 2);
    assert_eq!(herd_stats(&pair).folds, HerdFolds { own: 0, near: 1, new_line: 1 });

    // 2. Two equally near herds: exact tie takes the first in the table; strictly nearer second
    //    herd wins over the first.
    let mut tie = new_block(shared, &options, &[place_seed(hunter, 1, 100, 0), place_seed(hunter, 1, 160, 0)]);
    spawn_unherded_at(&mut tie, hunter, flat_pos(130.0, 0.0)); // 30 m from both -> joins row 0
    spawn_unherded_at(&mut tie, hunter, flat_pos(130.5, 0.0)); // 29.5 m from row 1 -> joins row 1
    for tick in 1..=25_u64 {
        step_herds_at(&mut tie, tick);
    }
    let tie_rows = &tie.sim.herds.as_ref().expect("herds").rows;
    assert_eq!(tie_rows[0].folded, 2, "exact tie must join the first herd in the table");
    assert_eq!(tie_rows[1].folded, 2, "strictly nearer second herd wins over the first");
}

fn send_fold_wave(block: &mut Block, wave_mobs: &[ActorHandle], wave: usize, to: MorkPosition) {
    for &handle in &wave_mobs[wave * 10..(wave + 1) * 10] {
        let actor = block.sim.actors.get_mut(handle).expect("wave mob live");
        actor.state.position = to;
        actor.state.velocity = [0.0; 3];
        actor.state.grounded = true;
        // Clear any reduced-tier wander leg planned at the old position so `walk_reduced` does not
        // snap the teleported mob back beside the players on the next tick.
        let (mob, way) = block.sim.mobs.with_way(handle).expect("wave mob entry");
        *way = crate::mobs::Way::NONE;
        if let Some(wander) = mob.wander.as_mut() {
            wander.reset_at(to);
        }
    }
}

#[test]
fn player_knocks_while_full_table_folds_and_unfolds_every_tick() {
    let shared = flat_herding_shared();
    let hunter = hunter_kind(shared);
    let hold = u64::from(build_options(shared, |c| c.tick_hz = 10).content.expiry_ticks());
    assert!(hold >= 2, "test relies on a multi-tick despawn hold");
    let mob_room = usize::try_from(hold / 10 + 4).expect("few waves") * 10;
    let total_actors = u32::try_from(mob_room + 2).expect("fits");

    // Keep every actor on the flat slab `[-256 m, +256 m]^2`: players at (-220, 0), Herd A
    // unfolding at (-100, 0) (120 m away), and Herd B absorbing folding mobs at (200, 0) (420 m away).
    let options = build_options(shared, |content| {
        content.tick_hz = 10;
        content.capacity.players = 2;
        content.capacity.actors = total_actors;
        content.capacity.characters = 4;
        content.players.spawn_x = -440; // -220 m
        content.players.spawn_z = 0;
        content.players.spawn_spacing_voxels = 0;
        let herds = content.world.herds.as_mut().expect("herds");
        herds.max_herds = 4;
        herds.max_per_herd = 256;
        herds.max_members = 256;
        herds.fold_after_s = 1;
        herds.edited_margin_m = 0;
    });
    let mut block = new_block(shared, &options, &[place_seed(hunter, 120, -100, 0), place_seed(hunter, 1, 200, 0)]);

    let mut wave_mobs = Vec::with_capacity(mob_room);
    for i in 0..mob_room {
        let h = spawn_unherded_at(&mut block, hunter, flat_pos(-240.0, 60.0));
        assert_eq!(usize::from(h.id), i, "contiguous mob slots cover every look phase per wave");
        wave_mobs.push(h);
    }
    assert!(block.shared.gates[0].claim(Fingerprint([1; 32])));
    step_run_tick(&mut block, 1);
    assert!(matches!(poll_gate(&block.shared.gates[0]), Poll::Ready(Outcome::Admitted { seat: 0, .. })));
    assert!(block.shared.gates[0].claim(Fingerprint([2; 32])));
    step_run_tick(&mut block, 2);
    assert!(matches!(poll_gate(&block.shared.gates[0]), Poll::Ready(Outcome::Admitted { seat: 1, .. })));
    assert_eq!(block.sim.actors.iter().count(), mob_room + 2);
    assert_eq!(herd_stats(&block).unfolded, 0);

    let (t0, fold_spot) = (3_u64, flat_pos(200.0, 0.0));
    let mut next_wave = 0_usize;
    let mut prev = herd_stats(&block);
    let step_with_wave = |block: &mut Block, tick: u64, next_wave: &mut usize| {
        if (tick - t0).is_multiple_of(10) {
            send_fold_wave(block, &wave_mobs, *next_wave, fold_spot);
            *next_wave += 1;
        }
        step_run_tick(block, tick);
        herd_stats(block)
    };

    for tick in t0..=t0 + hold + 3 {
        let now = step_with_wave(&mut block, tick, &mut next_wave);
        assert_eq!(now.folds.total() - prev.folds.total(), 1, "one mob folds at tick {tick}");
        if tick <= t0 + hold {
            assert_eq!(now.unfolded, 0, "folded mob's slot stays held through tick {tick}");
        } else {
            assert_eq!(now.unfolded - prev.unfolded, 1, "one mob unfolds as hold clears at tick {tick}");
        }
        prev = now;
    }

    let t_leave = t0 + hold + 4;
    block.shared.lanes[1].leave();
    let after_leave = step_with_wave(&mut block, t_leave, &mut next_wave);
    assert_eq!((after_leave.folds.total() - prev.folds.total(), after_leave.unfolded - prev.unfolded), (1, 1));
    assert!(block.sim.actors.vacancy().is_err(), "table stays full (occupied + held) after t_leave");

    // Player 3 knocks; `t_leave + 1` is the first tick with a slot free of its hold.
    assert!(block.shared.gates[0].claim(Fingerprint([3; 32])));
    let after_admit = step_with_wave(&mut block, t_leave + 1, &mut next_wave);
    assert!(
        matches!(poll_gate(&block.shared.gates[0]), Poll::Ready(Outcome::Admitted { seat: 1, .. })),
        "knocking player must be admitted on the first tick with a slot free of its hold"
    );
    assert_eq!(after_admit.folds.total() - after_leave.folds.total(), 1, "folding still runs on admit tick");
    assert_eq!(after_admit.unfolded, after_leave.unfolded, "herd must not steal the slot from the waiting player");
    assert_eq!(block.shared.stats.snapshot(MorkLinkStats::default(), Vec::new()).spawns_held, 0);

    let after_resume = step_with_wave(&mut block, t_leave + 2, &mut next_wave);
    assert_eq!(
        (after_resume.folds.total() - after_admit.folds.total(), after_resume.unfolded - after_admit.unfolded),
        (1, 1)
    );
}

#[test]
fn same_seed_and_inputs_with_skipped_clock_ticks_match_lines_and_bodies() {
    let shared = flat_herding_shared();
    let hunter = hunter_kind(shared);
    // Seed 2 stands 90 m (> join_radius_m = 64 m) from seed 1 so a member of seed 1 moved beside
    // seed 2 misses rule 1 and transfers by rule 2, while both sit within 160 m of (0, 0).
    let seeds = [place_seed(hunter, 6, 115, 0), place_seed(hunter, 4, 115, 90)];
    let tick_hz = 10_u32;
    let fold_after_s = 2_u32;
    let hold = usize::from(build_options(shared, |c| c.tick_hz = tick_hz).content.expiry_ticks());
    let leave_step = 8_usize;
    let return_step = leave_step + usize::try_from(fold_after_s * tick_hz).expect("fits") + hold + 2;

    let run = |secret_seed: u64, tick_numbers: &[u64]| {
        let mut options = build_options(shared, |content| {
            content.tick_hz = tick_hz;
            content.capacity.actors = 64;
            let herds = content.world.herds.as_mut().expect("herds");
            herds.max_herds = 8;
            herds.max_per_herd = 16;
            herds.max_members = 64;
            herds.join_radius_m = 64;
            herds.fold_after_s = fold_after_s;
        });
        options.secret_seed = secret_seed;
        let mut block = new_block(shared, &options, &seeds);
        let p1 = spawn_player_at(&mut block, flat_pos(0.0, 0.0));
        // Unherded mob starts far away and will open a new line with a secret-seeded rest timer.
        spawn_unherded_at(&mut block, hunter, flat_pos(0.0, 240.0));

        let mut log = Vec::with_capacity(tick_numbers.len());
        for (step_idx, &tick) in tick_numbers.iter().enumerate() {
            if step_idx == leave_step {
                // Move one member of herd 1 beside herd 2 (rule 2: 90 m from herd 1) and one far
                // off (rule 3), leaving the rest beside herd 1 (rule 1), then move the player away.
                let id1 = block.sim.herds.as_ref().expect("herds").rows[0].id;
                let mobs = herd_mobs(&block, id1);
                move_actor(&mut block, mobs[0], flat_pos(115.0, 90.0));
                move_actor(&mut block, mobs[1], flat_pos(220.0, 0.0));
                move_actor(&mut block, p1, flat_pos(-140.0, 0.0));
            } else if step_idx == return_step {
                // Return after all holds (`expiry_ticks`) have expired in both runs.
                move_actor(&mut block, p1, flat_pos(0.0, 0.0));
            }
            let out = step_herds_at(&mut block, tick);
            log.push((step_idx, out, live_herded_snapshot(&block)));
        }
        (log, block.sim.herds.as_ref().expect("herds").rows.clone(), herd_stats(&block))
    };

    let steps = u64::try_from(return_step + 15).expect("fits");
    let contiguous: Vec<u64> = (1..=steps).collect();
    // Every skipped clock number is a multiple of `tick_hz = 10`, so any clock-based look phase
    // (`tick % tick_hz`) would miss 9 of every 10 slots.
    let skipped: Vec<u64> = (1..=steps).map(|i| i * u64::from(tick_hz)).collect();

    let (log_a, rows_a, stats_a) = run(0x1122_3344_5566_7788, &contiguous);
    let (log_b, rows_b, stats_b) = run(0x1122_3344_5566_7788, &skipped);
    assert_eq!(log_a, log_b, "same seed and inputs must match even when clock ticks skip");
    assert_eq!(rows_a, rows_b, "herd table rows must match identically");
    assert_eq!(stats_a, stats_b, "herd stats must match identically");
    assert!(stats_a.folds.own > 0 && stats_a.folds.near > 0 && stats_a.folds.new_line >= 2);

    let (_, rows_other, _) = run(0x8877_6655_4433_2211, &contiguous);
    let folded_rests =
        |rows: &[super::Herd]| -> Vec<u32> { rows.iter().filter(|r| r.id.get() > 2).map(|r| r.rest_ticks).collect() };
    let rests_a = folded_rests(&rows_a);
    let rests_other = folded_rests(&rows_other);
    assert!(rests_a.len() >= 2, "folding must open new lines");
    assert_ne!(rests_a, rests_other, "rest timers of newly folded lines follow secret_seed");
}
