use super::*;
use crate::block::{Block, test_options, test_shared};
use crate::storage::{Room, Seeds};
use mork_test_support::Scratch;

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
    assert!(!schedule.complete(deadline, true));
    assert_eq!(schedule.deadline(), deadline, "late acknowledgement");
    assert!(schedule.complete(early, false));
    assert!(schedule.requested(early));
    assert_eq!(schedule.deadline(), deadline);
    assert!(!schedule.complete(early, false), "no third attempt");
    assert!(schedule.complete(early + period, true));
    assert_eq!(schedule.deadline(), early + WINDOW);
    assert!(schedule.requested(early + period), "busy requests coalesce from capture");
}

#[test]
fn a_periodic_error_retries_once_but_final_publication_is_required() {
    for (repair, fail_stop) in [(false, false), (true, false), (true, true)] {
        let dir = Scratch::new("checkpoint-failure");
        let options = test_options(|content| content.world.max_edited_chunks = 1);
        let room = Room::new(&options.content, options.spawn_kit.slots());
        let (mut file, store) = WorldFile::open(dir.path(), test_shared(), room, || Seeds {
            terrain: options.content.world.terrain_seed,
            secret: options.secret_seed,
        })
        .expect("open");
        let Block { shared, mut sim, .. } = Block::from_world(&options, &[], &[], store, None).expect("new");
        file.publish().expect("initial");
        let draft = dir.path().join("world.tmp");
        std::fs::create_dir(&draft).expect("block draft creation");
        std::thread::scope(|scope| {
            scope.spawn(|| shared.saves.write(&shared));
            let start = Instant::now(); // wall: synthetic
            let mut saves = Saves::launch(&shared, file, start);
            let at = start + saves.schedule.period;
            assert!(saves.boundary(&mut sim, 1, at));
            assert!(saves.collect(true));
            assert!(saves.schedule.retry);
            assert_eq!(saves.schedule.confirmed, start);
            if repair {
                std::fs::remove_dir(&draft).expect("repair");
            }
            assert!(saves.boundary(&mut sim, 2, at));
            assert_eq!(saves.collect(true), repair);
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
        let (file, _) = WorldFile::open(dir.path(), test_shared(), room, || unreachable!()).expect("reopen");
        assert_eq!(file.cut().stopped_at.is_some(), repair && !fail_stop);
        let tick = if fail_stop { 2 } else { 3 };
        let expected = options.day.game_ms(options.game_time_at_start_ms, options.content.tick_hz, tick);
        assert_eq!(u128::from(file.cut().game_ms), if repair { expected } else { 0 });
    }
}
