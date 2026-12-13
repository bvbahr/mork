use super::*;
use crate::block::{Block, test_options, test_shared};
use crate::storage::{Room, Seeds};
use mork_test_support::{Scratch, thread_allocations, thread_live_bytes};

#[test]
fn only_an_in_time_success_extends_admission_and_only_from_capture() {
    let start = Instant::now(); // wall: synthetic
    let period = Duration::from_secs(20);
    let mut schedule = Schedule { confirmed: start, captured: start, period, retry: false };
    let deadline = start + WINDOW;
    let early = start + period;
    assert!(schedule.admit(early, early));
    assert!(!schedule.admit(early, deadline));
    assert!(!schedule.admit(deadline, early));
    assert!(!schedule.admit(deadline + period, early));
    assert!(!schedule.in_time(deadline), "overrunning the admission ends play");
    assert!(schedule.requested(early));
    schedule.captured = early;
    assert_eq!(schedule.deadline(), deadline, "pending publication");
    assert!(schedule.complete(early, false, None));
    assert!(schedule.requested(early));
    assert_eq!(schedule.deadline(), deadline);
    assert!(schedule.complete(early + period, true, None));
    assert_eq!(schedule.deadline(), early + WINDOW);
    assert!(schedule.requested(early + period), "busy requests coalesce from capture");
}

fn world(dir: &Scratch) -> (WorldFile, Block, Room) {
    let options = test_options(|content| content.world.max_edited_chunks = 1);
    let room = Room::new(&options.content, options.spawn_kit.slots());
    let (file, store) = WorldFile::open(dir.path(), test_shared(), room, || Seeds {
        terrain: options.content.world.terrain_seed,
        secret: options.secret_seed,
    })
    .expect("open");
    let block = Block::from_world(&options, &[], &[], store, None).expect("new");
    (file, block, room)
}

#[test]
fn a_retry_must_fit_at_both_ends_of_capture() {
    for expired_before_copy in [true, false] {
        let dir = Scratch::new("retry-deadline");
        let (file, Block { mut shared, mut sim, .. }, _) = world(&dir);
        let start = Instant::now(); // wall: synthetic
        let deadline = start + WINDOW;
        let control = &mut std::sync::Arc::get_mut(&mut shared).expect("alone").saves.control;
        control.after_capture = Some(deadline);
        let mut saves = Saves::launch(&shared, file, start);
        let before = deadline.checked_sub(Duration::from_millis(1)).expect("before deadline");
        assert!(saves.schedule.complete(before, false, None));
        *shared.saves.control.now.lock().expect("clock") = Some(if expired_before_copy { deadline } else { before });
        assert!(!saves.boundary(&mut sim, 1, before));
        assert_eq!(saves.file.as_ref().expect("not dispatched").cut().game_ms == 0, expired_before_copy);
        assert!(!shared.saves.slot.lock().expect("slot").requested);
    }
}

#[test]
fn an_outstanding_success_after_play_expiry_only_counts_during_a_timely_drain() {
    for stopping in [false, true] {
        let dir = Scratch::new("drain-deadline");
        let (file, Block { mut shared, mut sim, .. }, room) = world(&dir);
        let start = Instant::now(); // wall: synthetic
        let deadline = start + WINDOW;
        let control = &mut std::sync::Arc::get_mut(&mut shared).expect("alone").saves.control;
        control.after_receive = Some(deadline + Duration::from_secs(1));
        std::thread::scope(|scope| {
            scope.spawn(|| shared.saves.write(&shared));
            let mut saves = Saves::launch(&shared, file, start);
            let before = deadline.checked_sub(Duration::from_secs(1)).expect("before deadline");
            *shared.saves.control.now.lock().expect("clock") = Some(before);
            assert!(saves.boundary(&mut sim, 1, before));
            if stopping {
                assert!(saves.stop(&mut sim, 2));
            } else {
                saves.await_result();
                assert!(saves.admit(before).is_none());
                assert_eq!(saves.schedule.confirmed, start);
            }
            shared.saves.close();
        });
        assert!(shared.saves.finish(|| {}));
        let (file, _) = WorldFile::open(dir.path(), test_shared(), room, || unreachable!()).expect("reopen");
        assert_eq!(file.cut().stopped_at.is_some(), stopping);
    }
}

#[test]
fn shutdown_does_not_extend_an_outstanding_or_final_retry() {
    for outstanding in [true, false] {
        let dir = Scratch::new("retry-drain");
        let (file, Block { mut shared, mut sim, .. }, _) = world(&dir);
        let start = Instant::now(); // wall: synthetic
        let deadline = start + WINDOW;
        let before = deadline.checked_sub(Duration::from_secs(1)).expect("before deadline");
        let control = &mut std::sync::Arc::get_mut(&mut shared).expect("alone").saves.control;
        control.after_receive = Some(deadline);
        std::thread::scope(|scope| {
            scope.spawn(|| shared.saves.write(&shared));
            let mut saves = Saves::launch(&shared, file, start);
            *shared.saves.control.now.lock().expect("clock") = Some(before);
            assert!(saves.schedule.complete(before, false, None));
            if outstanding {
                assert!(saves.boundary(&mut sim, 1, before));
            }
            let stopped = saves.stop(&mut sim, 2);
            shared.saves.close();
            assert!(!stopped, "outstanding: {outstanding}");
            assert_eq!(shared.saves.watch.lock().expect("watch").deadline, Some(deadline));
            assert_eq!(shared.stats.confirmed_game_ms(), 0);
        });
    }
}

#[test]
fn the_playable_block_and_repeated_worker_handoffs_stay_frozen() {
    let dir = Scratch::new("writer-space");
    // Exercise paths long enough that a per-write native conversion needs heap scratch.
    let folder = dir.path().join("w".repeat(200)).join("x".repeat(200));
    std::fs::create_dir_all(&folder).expect("nested world");
    let options = test_options(|content| content.world.max_edited_chunks = 2);
    let room = Room::new(&options.content, options.spawn_kit.slots());
    let content = test_shared();
    let before = thread_live_bytes();
    let (file, store) = WorldFile::open(&folder, content, room, || Seeds {
        terrain: options.content.world.terrain_seed,
        secret: options.secret_seed,
    })
    .expect("open");
    let Block { shared, mut sim, workshops } =
        Block::from_world(&options, content.payload(), &[], store, None).expect("new");
    let bytes = crate::block_bytes(&options.content, &options.spawn_kit, content.payload().len()) + file.path_bytes();
    assert_eq!(usize::try_from(thread_live_bytes() - before).expect("live"), bytes);
    drop(workshops);
    std::thread::scope(|scope| {
        let worker = scope.spawn(|| {
            let before = thread_allocations();
            shared.saves.write(&shared);
            thread_allocations() - before
        });
        let start = Instant::now(); // wall: synthetic
        let mut saves = Saves::launch(&shared, file, start);
        let before = thread_allocations();
        for period in 1..=3 {
            assert!(saves.boundary(&mut sim, u64::from(period), start + saves.schedule.period * period));
            saves.await_result();
            assert!(saves.collect(None));
        }
        assert!(saves.stop(&mut sim, 4));
        shared.saves.close();
        assert_eq!(thread_allocations(), before);
        assert_eq!(worker.join().expect("writer"), 0);
    });
    assert!(shared.saves.finish(|| {}));
}

#[test]
fn a_periodic_error_retries_once_but_final_publication_is_required() {
    for (repair, fail_stop) in [(false, false), (true, false), (true, true)] {
        let dir = Scratch::new("checkpoint-failure");
        let (mut file, Block { shared, mut sim, .. }, room) = world(&dir);
        let options = &shared.options;
        file.publish().expect("initial");
        let draft = dir.path().join("world.tmp");
        std::fs::create_dir(&draft).expect("block draft creation");
        std::thread::scope(|scope| {
            scope.spawn(|| shared.saves.write(&shared));
            let start = Instant::now(); // wall: synthetic
            let mut saves = Saves::launch(&shared, file, start);
            let at = start + saves.schedule.period;
            assert!(saves.boundary(&mut sim, 1, at));
            saves.await_result();
            assert!(saves.collect(None));
            assert!(saves.schedule.retry);
            assert_eq!(saves.schedule.confirmed, start);
            if repair {
                std::fs::remove_dir(&draft).expect("repair");
            }
            assert!(saves.boundary(&mut sim, 2, at));
            saves.await_result();
            assert_eq!(saves.collect(None), repair);
            if repair {
                assert_eq!(saves.schedule.confirmed, at);
                assert!(!saves.schedule.retry);
                if fail_stop {
                    std::fs::create_dir(&draft).expect("block final draft");
                }
                assert_eq!(saves.stop(&mut sim, 3), !fail_stop);
            }
            shared.saves.close();
        });
        assert!(shared.saves.finish(|| {}));
        let (file, _) = WorldFile::open(dir.path(), test_shared(), room, || unreachable!()).expect("reopen");
        assert_eq!(file.cut().stopped_at.is_some(), repair && !fail_stop);
        let tick = if fail_stop { 2 } else { 3 };
        let expected = options.day.game_ms(options.game_time_at_start_ms, options.content.tick_hz, tick);
        assert_eq!(u128::from(file.cut().game_ms), if repair { expected } else { 0 });
    }
}
