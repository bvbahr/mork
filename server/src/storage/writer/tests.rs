use super::*;
use crate::block::{Block, test_options, test_shared};
use crate::storage::{Room, Seeds};
use mork_test_support::wall::HANG_GUARD;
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
    let room = Room::new(&options.content, options.spawn_kit.slots(), options.herd_table.any(), false);
    let (file, store, plants) = WorldFile::open(dir.path(), test_shared(), room, || Seeds {
        terrain: options.content.world.terrain_seed,
        secret: options.secret_seed,
    })
    .expect("open");
    let block = Block::from_world(&options, &[], &[], &[], store, plants, None).expect("new");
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
            let _serving = serve(scope, &shared);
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
        });
        assert!(shared.saves.finish(|| {}));
        let (file, _, _) = WorldFile::open(dir.path(), test_shared(), room, || unreachable!()).expect("reopen");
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
            let _serving = serve(scope, &shared);
            let mut saves = Saves::launch(&shared, file, start);
            *shared.saves.control.now.lock().expect("clock") = Some(before);
            assert!(saves.schedule.complete(before, false, None));
            if outstanding {
                assert!(saves.boundary(&mut sim, 1, before));
            }
            let stopped = saves.stop(&mut sim, 2);
            assert!(!stopped, "outstanding: {outstanding}");
            assert_eq!(shared.saves.watch.lock().expect("watch").deadline, Some(deadline));
            assert_eq!(shared.stats.confirmed_game_ms(), 0);
        });
    }
}

/// The block at its declared size, then every cut of a store with all its slots dirty again: the
/// sim's capture, the worker's encoding and publication and the handoff between them allocate
/// nothing, so the one image is reused and no live byte is gained, and the last cut has all of it.
#[test]
fn the_playable_block_and_repeated_full_cuts_stay_frozen() {
    use mork_core::world::VoxelPos;
    use mork_core::world::block::AIR;
    /// The cuts of the run, each after every slot was edited again; the stop takes one more.
    const CUTS: u32 = 4;
    let solid = crate::block::test_block("stone");
    let places = [VoxelPos::new(1, 100, 1), VoxelPos::new(33, 100, 1)];
    let dir = Scratch::new("writer-space");
    // Exercise paths long enough that a per-write native conversion needs heap scratch.
    let folder = dir.path().join("w".repeat(200)).join("x".repeat(200));
    std::fs::create_dir_all(&folder).expect("nested world");
    let options = test_options(|content| content.world.max_edited_chunks = 2);
    let room = Room::new(&options.content, options.spawn_kit.slots(), options.herd_table.any(), false);
    let content = test_shared();
    let before = thread_live_bytes();
    let (file, store, plants) = WorldFile::open(&folder, content, room, || Seeds {
        terrain: options.content.world.terrain_seed,
        secret: options.secret_seed,
    })
    .expect("open");
    let Block { shared, mut sim, workshops, .. } =
        Block::from_world(&options, content.payload(), &[], &[], store, plants, None).expect("new");
    let bytes = crate::block_bytes(
        &options.content,
        &options.habitus_table,
        &options.hunt_table,
        &options.herd_table,
        &options.spawn_kit,
        content.payload().len(),
        options.stage_ticks,
        None,
    ) + file.path_bytes();
    assert_eq!(usize::try_from(thread_live_bytes() - before).expect("live"), bytes);
    drop(workshops);
    std::thread::scope(|scope| {
        let worker = scope.spawn(|| {
            let before = thread_allocations();
            shared.saves.write(&shared);
            thread_allocations() - before
        });
        // The join below needs the close before the body ends; the guard covers an unwind first.
        let _serving = Serving { exchange: &shared.saves, gated: false };
        let start = Instant::now(); // wall: synthetic
        let mut saves = Saves::launch(&shared, file, start);
        let edit = |sim: &mut Sim, block| {
            for at in places {
                sim.edit_for_test(at, block, &shared).expect("room").expect("changed");
            }
        };
        // The first use of the slots is inside the window as the edits that follow are: each puts
        // every slot into the next cut, all dirty again.
        let (allocations, live) = (thread_allocations(), thread_live_bytes());
        edit(&mut sim, solid);
        for period in 1..=CUTS {
            assert!(saves.boundary(&mut sim, u64::from(period), start + saves.schedule.period * period));
            saves.await_result();
            assert!(saves.collect(None));
            edit(&mut sim, if period % 2 == 0 { solid } else { AIR });
        }
        assert!(saves.stop(&mut sim, u64::from(CUTS) + 1));
        shared.saves.close();
        assert_eq!(thread_allocations(), allocations);
        assert_eq!(thread_live_bytes(), live, "the one image is reused, not grown");
        assert_eq!(worker.join().expect("writer"), 0);
    });
    assert!(shared.saves.finish(|| {}));
    let cuts = u64::from(CUTS) + 1;
    assert_eq!(shared.stats.refreshed(), places.len() as u64 * cuts, "every cut copied every slot");
    let (_, store, _) = WorldFile::open(&folder, content, room, || unreachable!()).expect("reopen");
    assert_eq!(store.edited_chunks(), places.len());
    for at in places {
        assert_eq!(store.voxel(at).block(), solid, "the final cut has the last edit");
        assert_eq!(store.edited_state(at.chunk()).expect("saved").version, CUTS + 1);
    }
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
            let _serving = serve(scope, &shared);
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
        });
        assert!(shared.saves.finish(|| {}));
        let (file, _, _) = WorldFile::open(dir.path(), test_shared(), room, || unreachable!()).expect("reopen");
        assert_eq!(file.cut().stopped_at.is_some(), repair && !fail_stop);
        let tick = if fail_stop { 2 } else { 3 };
        let expected = options.day.game_ms(options.game_time_at_start_ms, options.content.tick_hz, tick);
        assert_eq!(u128::from(file.cut().game_ms), if repair { expected } else { 0 });
    }
}

/// Coordinates a test thread with the checkpoint worker at a named `WorldFile::at` hook without
/// sleeping or polling. Serialized by a mutex because `WorldFile::at` is a stateless fn pointer.
struct WriterGate {
    _serial: std::sync::MutexGuard<'static, ()>,
}

struct GateState {
    target: Option<&'static str>,
    fail: Option<&'static str>,
    script: std::collections::VecDeque<Option<&'static str>>,
    active: Option<&'static str>,
    arrived: bool,
    release: bool,
}

static GATE_SERIAL: Mutex<()> = Mutex::new(());
static GATE_STATE: Mutex<GateState> = Mutex::new(GateState {
    target: None,
    fail: None,
    script: std::collections::VecDeque::new(),
    active: None,
    arrived: false,
    release: true,
});
static GATE_WAKE: Condvar = Condvar::new();

impl WriterGate {
    fn new() -> Self {
        let serial = GATE_SERIAL.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut state = GATE_STATE.lock().expect("gate");
        *state = GateState {
            target: None,
            fail: None,
            script: std::collections::VecDeque::new(),
            active: None,
            arrived: false,
            release: true,
        };
        Self { _serial: serial }
    }

    fn hook(at: &str) -> std::io::Result<()> {
        let mut state = GATE_STATE.lock().expect("gate");
        if at == "partial" {
            state.active = state.script.pop_front().unwrap_or(state.fail);
        }
        if state.target == Some(at) {
            state.arrived = true;
            GATE_WAKE.notify_all();
            while !state.release {
                state = GATE_WAKE.wait(state).expect("gate");
            }
        }
        if state.active == Some(at) {
            return Err(std::io::Error::other(format!("injected fault at {at}")));
        }
        Ok(())
    }

    fn hold_at(at: &'static str) {
        let mut state = GATE_STATE.lock().expect("gate");
        state.target = Some(at);
        state.arrived = false;
        state.release = false;
    }

    fn wait_arrived() {
        let state = GATE_STATE.lock().expect("gate");
        let (state, timeout) = GATE_WAKE.wait_timeout_while(state, HANG_GUARD, |s| !s.arrived).expect("gate"); // wall: guard
        let target = state.target;
        drop(state);
        assert!(!timeout.timed_out(), "no write reached {target:?}");
    }

    fn release() {
        let mut state = GATE_STATE.lock().expect("gate");
        state.target = None;
        state.release = true;
        GATE_WAKE.notify_all();
    }

    fn fail_at(at: Option<&'static str>) {
        let mut state = GATE_STATE.lock().expect("gate");
        state.fail = at;
        state.script.clear();
    }

    fn script(faults: &[Option<&'static str>]) {
        let mut state = GATE_STATE.lock().expect("gate");
        state.fail = None;
        state.script = faults.iter().copied().collect();
    }
}

impl Drop for WriterGate {
    fn drop(&mut self) {
        let mut state = GATE_STATE.lock().expect("gate");
        state.target = None;
        state.fail = None;
        state.script.clear();
        state.active = None;
        state.release = true;
        GATE_WAKE.notify_all();
    }
}

fn before(deadline: Instant, seconds: u64) -> Instant {
    deadline.checked_sub(Duration::from_secs(seconds)).expect("before the deadline")
}

/// Closes the exchange when the scope's body ends or unwinds. The writer waits for a request or
/// a close, so a failed assertion without this would leave the scope's join waiting for ever.
/// A test that holds the gate also has the gate released: only the holder may touch it, as the
/// other tests run alongside.
struct Serving<'a> {
    exchange: &'a Exchange,
    gated: bool,
}

impl Drop for Serving<'_> {
    fn drop(&mut self) {
        if self.gated {
            let mut state = GATE_STATE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            state.target = None;
            state.release = true;
            GATE_WAKE.notify_all();
        }
        self.exchange.close();
    }
}

fn serve<'scope, 'env>(scope: &'scope std::thread::Scope<'scope, 'env>, shared: &'env Shared) -> Serving<'env> {
    scope.spawn(|| shared.saves.write(shared));
    Serving { exchange: &shared.saves, gated: false }
}

/// `serve` for the test that holds `gate`.
fn serve_gated<'scope, 'env>(
    scope: &'scope std::thread::Scope<'scope, 'env>,
    shared: &'env Shared,
    _gate: &WriterGate,
) -> Serving<'env> {
    scope.spawn(|| shared.saves.write(shared));
    Serving { exchange: &shared.saves, gated: true }
}

fn world_with(dir: &Scratch, change: impl FnOnce(&mut mork_core::content::ServerConfig)) -> (WorldFile, Block, Room) {
    let options = test_options(change);
    let room = Room::new(&options.content, options.spawn_kit.slots(), options.herd_table.any(), false);
    let (file, store, plants) = WorldFile::open(dir.path(), test_shared(), room, || Seeds {
        terrain: options.content.world.terrain_seed,
        secret: options.secret_seed,
    })
    .expect("open");
    let block = Block::from_world(&options, &[], &[], &[], store, plants, None).expect("new");
    (file, block, room)
}

#[test]
fn period_extremes_skipped_periods_and_busy_coalescing() {
    let gate = WriterGate::new();
    for checkpoint_s in [10_u32, 30] {
        let dir = Scratch::new("writer-periods");
        let (mut file, Block { shared, mut sim, .. }, room) = world_with(&dir, |content| {
            content.world.checkpoint_s = checkpoint_s;
            content.world.max_edited_chunks = 2;
        });
        file.publish().expect("initial");
        file.at = WriterGate::hook;
        let period = Duration::from_secs(u64::from(checkpoint_s));
        let start = Instant::now(); // wall: synthetic
        std::thread::scope(|scope| {
            let _serving = serve_gated(scope, &shared, &gate);
            let mut saves = Saves::launch(&shared, file, start);
            assert_eq!(saves.schedule.period, period);
            // Boundary strictly before period triggers nothing; exact period dispatches cut 1.
            let just_before = (start + period).checked_sub(Duration::from_millis(1)).expect("before the period");
            *shared.saves.control.now.lock().expect("clock") = Some(just_before);
            assert!(saves.admit(just_before).is_some());
            assert!(saves.boundary(&mut sim, 1, just_before));
            assert!(saves.file.is_some(), "no capture before period elapses");
            assert!(saves.admit(start + WINDOW).is_none(), "deadline equality refused");

            // Hold cut 1 in the writer while multiple further periods elapse; they must coalesce.
            WriterGate::hold_at("partial");
            let cut1_at = start + period;
            *shared.saves.control.now.lock().expect("clock") = Some(cut1_at);
            assert!(saves.boundary(&mut sim, 10, cut1_at));
            assert!(saves.file.is_none());
            WriterGate::wait_arrived();

            // Boundaries while it is busy, whatever the period, stay coalesced without dispatching.
            // The next period is due a period after cut 1's capture. Only where that is inside the
            // window, before cut 1 can have been missed, can a due boundary come while it is busy;
            // at the 30 s period it falls on the 60 s deadline itself.
            let due = cut1_at + period;
            let reachable = due < start + WINDOW;
            let ack1 = if reachable { due + Duration::from_secs(1) } else { start + Duration::from_secs(35) };
            let (mut busy, mut busy_and_due) = (0, 0);
            for busy_at in [cut1_at + Duration::from_secs(1), cut1_at + Duration::from_secs(2), due] {
                if busy_at < ack1 {
                    *shared.saves.control.now.lock().expect("clock") = Some(busy_at);
                    assert!(saves.boundary(&mut sim, 11, busy_at));
                    assert!(saves.file.is_none(), "a busy writer takes no second cut");
                    busy += 1;
                    busy_and_due += usize::from(busy_at >= due);
                }
            }
            assert!(busy >= 2, "at least two boundaries came while the writer was busy");
            assert_eq!(busy_and_due > 0, reachable, "a due boundary was skipped wherever one can be");

            // Release cut 1 so it completes late (at `ack1`), still before the 60 s deadline, and
            // let the tick that sees it collect it before the next boundary arrives.
            *shared.saves.control.now.lock().expect("clock") = Some(ack1);
            WriterGate::release();
            saves.await_result();
            assert!(saves.admit(ack1).is_some());
            // Collecting cut 1 confirmed cut1_at (NOT ack1); the first boundary due after it
            // dispatches exactly one coalesced cut for all the periods that passed.
            let skipped_boundary = ack1 + period;
            *shared.saves.control.now.lock().expect("clock") = Some(skipped_boundary);
            assert!(saves.boundary(&mut sim, 490, skipped_boundary));
            assert_eq!(saves.schedule.confirmed, cut1_at, "confirmed tracks capture, not ack");
            assert_eq!(saves.schedule.deadline(), cut1_at + WINDOW);
            assert_eq!(saves.schedule.captured, skipped_boundary, "captured tracks boundary, not finished wall time");
            assert!(saves.file.is_none(), "one coalesced cut dispatched");
            saves.await_result();
            let after_coalesced = skipped_boundary + Duration::from_secs(1);
            *shared.saves.control.now.lock().expect("clock") = Some(after_coalesced);
            assert!(saves.boundary(&mut sim, 510, after_coalesced));
            assert_eq!(saves.schedule.confirmed, skipped_boundary);
            assert!(saves.file.is_some(), "no second back-to-back cut after coalescing");
            assert_eq!(
                shared.stats.confirmed_game_ms(),
                u64::try_from(shared.options.day.game_ms(
                    shared.options.game_time_at_start_ms,
                    shared.options.content.tick_hz,
                    490,
                ))
                .expect("fits")
            );
            assert!(saves.stop(&mut sim, 510));
        });
        assert!(shared.saves.finish(|| {}));
        let (reopened, _, _) = WorldFile::open(dir.path(), test_shared(), room, || unreachable!()).expect("reopen");
        assert!(reopened.cut().stopped_at.is_some());
    }

    // Overflowing `u64` game milliseconds fails capture cleanly instead of truncating.
    let dir = Scratch::new("writer-game-ms-overflow");
    let mut options = test_options(|content| content.world.max_edited_chunks = 1);
    options.game_time_at_start_ms = u64::MAX;
    let room = Room::new(&options.content, options.spawn_kit.slots(), options.herd_table.any(), false);
    let (file, store, plants) = WorldFile::open(dir.path(), test_shared(), room, || Seeds {
        terrain: options.content.world.terrain_seed,
        secret: options.secret_seed,
    })
    .expect("open");
    let Block { shared, mut sim, .. } = Block::from_world(&options, &[], &[], &[], store, plants, None).expect("new");
    let start = Instant::now(); // wall: synthetic
    let mut saves = Saves::launch(&shared, file, start);
    let at = start + saves.schedule.period;
    *shared.saves.control.now.lock().expect("clock") = Some(at);
    assert!(!saves.boundary(&mut sim, 10, at), "overflowing game_ms refuses capture");
    assert!(saves.file.is_some(), "image not dispatched on overflow");
}

#[test]
fn edits_during_write_travel_in_the_next_cut_or_retry() {
    use mork_core::world::VoxelPos;
    use mork_core::world::block::AIR;
    let gate = WriterGate::new();
    let dir = Scratch::new("writer-edits-in-flight");
    let (mut file, Block { shared, mut sim, .. }, room) = world_with(&dir, |content| {
        content.world.max_edited_chunks = 4;
    });
    file.publish().expect("initial");
    file.at = WriterGate::hook;
    let stone = crate::block::test_block("stone");
    let a = VoxelPos::new(1, 100, 1);
    let b = VoxelPos::new(33, 100, 1);
    let c = VoxelPos::new(-17, 100, 1);
    let d = VoxelPos::new(-33, 100, 1);
    let start = Instant::now(); // wall: synthetic
    std::thread::scope(|scope| {
        let _serving = serve_gated(scope, &shared, &gate);
        let mut saves = Saves::launch(&shared, file, start);
        let period = saves.schedule.period;

        // Cut 1 captures A=stone (v1); while writing, edit A->AIR (v2) and B->stone (v1).
        sim.edit_for_test(a, stone, &shared).expect("room").expect("A v1");
        WriterGate::hold_at("partial");
        let t1 = start + period;
        *shared.saves.control.now.lock().expect("clock") = Some(t1);
        assert!(saves.boundary(&mut sim, 1, t1));
        WriterGate::wait_arrived();
        sim.edit_for_test(a, AIR, &shared).expect("room").expect("A v2");
        sim.edit_for_test(b, stone, &shared).expect("room").expect("B v1");
        WriterGate::release();
        saves.await_result();
        assert!(saves.collect(None));

        // Committed cut 1 holds ONLY A v1, never B or A v2.
        let (_, store1, _) = WorldFile::inspect(dir.path(), test_shared(), room).expect("inspect cut 1");
        assert_eq!(store1.voxel(a).block(), stone);
        assert_eq!(store1.edited_state(a.chunk()).expect("A").version, 1);
        assert_eq!(store1.edited_state(b.chunk()), None);

        // Cut 2 publishes both A v2 and B v1.
        let t2 = t1 + period;
        *shared.saves.control.now.lock().expect("clock") = Some(t2);
        assert!(saves.boundary(&mut sim, 2, t2));
        saves.await_result();
        assert!(saves.collect(None));
        let (_, store2, _) = WorldFile::inspect(dir.path(), test_shared(), room).expect("inspect cut 2");
        assert_eq!(store2.voxel(a).block(), AIR);
        assert_eq!(store2.edited_state(a.chunk()).expect("A").version, 2);
        assert_eq!(store2.voxel(b).block(), stone);
        assert_eq!(store2.edited_state(b.chunk()).expect("B").version, 1);

        // Cut 3 captures C=stone (clearing C's dirty flag in ChunkStore) then fails mid-write while D is edited.
        sim.edit_for_test(c, stone, &shared).expect("room").expect("C v1");
        WriterGate::hold_at("partial");
        WriterGate::fail_at(Some("partial"));
        let t3 = t2 + period;
        *shared.saves.control.now.lock().expect("clock") = Some(t3);
        assert!(saves.boundary(&mut sim, 3, t3));
        WriterGate::wait_arrived();
        sim.edit_for_test(d, stone, &shared).expect("room").expect("D v1");
        WriterGate::release();
        saves.await_result();
        assert!(saves.collect(None));
        assert!(saves.schedule.retry);
        // Disk still holds cut 2 (neither C nor D).
        let (_, store_after_fail, _) = WorldFile::inspect(dir.path(), test_shared(), room).expect("inspect failed");
        assert_eq!(store_after_fail.edited_state(c.chunk()), None);
        assert_eq!(store_after_fail.edited_state(d.chunk()), None);

        // Retry publishes BOTH C (retained in returned image) and D (newly dirty).
        WriterGate::fail_at(None);
        let t3_retry = t3 + Duration::from_secs(1);
        *shared.saves.control.now.lock().expect("clock") = Some(t3_retry);
        assert!(saves.boundary(&mut sim, 4, t3_retry));
        saves.await_result();
        assert!(saves.collect(None));
        assert!(!saves.schedule.retry);
        let (_, store_retried, _) = WorldFile::inspect(dir.path(), test_shared(), room).expect("inspect retried");
        assert_eq!(store_retried.voxel(c).block(), stone);
        assert_eq!(store_retried.voxel(d).block(), stone);
    });
    assert!(shared.saves.finish(|| {}));
}

#[test]
fn failures_before_and_after_replacement_respect_retry_limits_and_never_claim_unconfirmed_cuts() {
    use mork_core::world::VoxelPos;
    let gate = WriterGate::new();
    let stone = crate::block::test_block("stone");
    let a = VoxelPos::new(1, 100, 1);
    let b = VoxelPos::new(33, 100, 1);

    // 1. Failure before replacement: one retry succeeds in window 1, then window 2 gets its own
    // single retry before a second consecutive failure terminates play.
    {
        let dir = Scratch::new("writer-fail-before");
        let (mut file, Block { shared, mut sim, .. }, room) = world_with(&dir, |c| c.world.max_edited_chunks = 2);
        file.publish().expect("initial");
        file.at = WriterGate::hook;
        let start = Instant::now(); // wall: synthetic
        std::thread::scope(|scope| {
            let _serving = serve_gated(scope, &shared, &gate);
            let mut saves = Saves::launch(&shared, file, start);
            let period = saves.schedule.period;
            sim.edit_for_test(a, stone, &shared).expect("room").expect("A");

            // Window 1: first failure before replacement, then retry succeeds.
            WriterGate::fail_at(Some("partial"));
            let t1 = start + period;
            *shared.saves.control.now.lock().expect("clock") = Some(t1);
            assert!(saves.boundary(&mut sim, 10, t1));
            saves.await_result();
            assert!(saves.collect(None));
            assert!(saves.schedule.retry);
            assert_eq!(saves.schedule.confirmed, start);
            assert_eq!(shared.stats.confirmed_game_ms(), 0);
            assert_eq!(
                WorldFile::inspect(dir.path(), test_shared(), room).expect("old").1.edited_state(a.chunk()),
                None
            );

            WriterGate::fail_at(None);
            let t1_retry = t1 + Duration::from_secs(5);
            *shared.saves.control.now.lock().expect("clock") = Some(t1_retry);
            assert!(saves.boundary(&mut sim, 20, t1_retry));
            saves.await_result();
            assert!(saves.collect(None));
            assert!(!saves.schedule.retry);
            assert_eq!(saves.schedule.confirmed, t1_retry);
            let confirmed_after_w1 = shared.stats.confirmed_game_ms();
            assert!(confirmed_after_w1 > 0);

            // Window 2: first failure allowed, second consecutive failure stops play.
            sim.edit_for_test(b, stone, &shared).expect("room").expect("B");
            WriterGate::fail_at(Some("partial"));
            let t2 = t1_retry + period;
            *shared.saves.control.now.lock().expect("clock") = Some(t2);
            assert!(saves.boundary(&mut sim, 30, t2));
            saves.await_result();
            assert!(saves.collect(None), "new window permits one retry");
            assert!(saves.schedule.retry);
            assert_eq!(shared.stats.confirmed_game_ms(), confirmed_after_w1);

            let t2_retry = t2 + Duration::from_secs(1);
            *shared.saves.control.now.lock().expect("clock") = Some(t2_retry);
            assert!(saves.boundary(&mut sim, 40, t2_retry));
            saves.await_result();
            assert!(!saves.collect(None), "second consecutive failure is terminal");
            assert_eq!(saves.schedule.confirmed, t1_retry);
            assert_eq!(shared.stats.confirmed_game_ms(), confirmed_after_w1);
        });
        assert!(shared.saves.finish(|| {}));
        let (_, reread, _) = WorldFile::open(dir.path(), test_shared(), room, || unreachable!()).expect("reopen");
        assert_eq!(reread.voxel(a).block(), stone);
        assert_eq!(reread.edited_state(b.chunk()), None);
    }

    // 2. Failure after replacement: error never advances confirmed cut or claims clean stop,
    // while restart always finds one complete publication.
    {
        let dir = Scratch::new("writer-fail-after");
        let (mut file, Block { shared, mut sim, .. }, room) = world_with(&dir, |c| c.world.max_edited_chunks = 2);
        file.publish().expect("initial");
        file.at = WriterGate::hook;
        let start = Instant::now(); // wall: synthetic
        std::thread::scope(|scope| {
            let _serving = serve_gated(scope, &shared, &gate);
            let mut saves = Saves::launch(&shared, file, start);
            let period = saves.schedule.period;
            sim.edit_for_test(a, stone, &shared).expect("room").expect("A");

            WriterGate::fail_at(Some("replaced"));
            let t1 = start + period;
            *shared.saves.control.now.lock().expect("clock") = Some(t1);
            assert!(saves.boundary(&mut sim, 10, t1));
            saves.await_result();
            assert!(saves.collect(None));
            assert!(saves.schedule.retry);
            assert_eq!(saves.schedule.confirmed, start, "post-replace error must not advance confirmed");
            assert_eq!(shared.stats.confirmed_game_ms(), 0, "post-replace error must not claim newer cut");

            // Final stop also failing after replacement must report failure without advancing confirmed_game_ms.
            sim.edit_for_test(b, stone, &shared).expect("room").expect("B");
            assert!(!saves.stop(&mut sim, 20), "unconfirmed final cut cannot claim clean stop");
            assert_eq!(shared.stats.confirmed_game_ms(), 0);
        });
        assert!(shared.saves.finish(|| {}));
        // Atomic replacement succeeded before the post-replace error, so restart sees one complete cut.
        let (reopened, reread, _) =
            WorldFile::open(dir.path(), test_shared(), room, || unreachable!()).expect("reopen");
        assert_eq!(reread.voxel(a).block(), stone);
        assert_eq!(reread.voxel(b).block(), stone);
        assert!(reopened.cut().stopped_at.is_some());
    }
}

#[test]
#[allow(clippy::too_many_lines)] // covers every writer phase at stop under controlled synthetic instants
fn stop_handles_every_writer_phase_within_bounds() {
    #[derive(Clone, Copy, Debug)]
    enum Case {
        IdleSuccess,
        IdleFinalFailBeforeReplace,
        IdleFinalFailAfterReplace,
        BusyOrdinaryFailBeforeDeadlineRetryOk,
        BusyOrdinaryFailBeforeDeadlineRetryFail,
        BusyOrdinaryFailAfterDeadline,
        IdlePendingRetryOk,
        IdlePendingRetryFail,
        BusyRetrySucceedsThenFinalOk,
        BusyRetrySucceedsThenFinalFail,
        BusyRetryFails,
    }

    let gate = WriterGate::new();
    let cases = [
        Case::IdleSuccess,
        Case::IdleFinalFailBeforeReplace,
        Case::IdleFinalFailAfterReplace,
        Case::BusyOrdinaryFailBeforeDeadlineRetryOk,
        Case::BusyOrdinaryFailBeforeDeadlineRetryFail,
        Case::BusyOrdinaryFailAfterDeadline,
        Case::IdlePendingRetryOk,
        Case::IdlePendingRetryFail,
        Case::BusyRetrySucceedsThenFinalOk,
        Case::BusyRetrySucceedsThenFinalFail,
        Case::BusyRetryFails,
    ];

    for case in cases {
        let dir = Scratch::new("writer-stop-phase");
        let (mut file, Block { mut shared, mut sim, .. }, room) = world(&dir);
        file.publish().expect("initial");
        file.at = WriterGate::hook;
        let start = Instant::now(); // wall: synthetic
        let deadline = start + WINDOW;
        if matches!(case, Case::BusyOrdinaryFailAfterDeadline) {
            std::sync::Arc::get_mut(&mut shared).expect("alone").saves.control.after_receive =
                Some(deadline + Duration::from_secs(1));
        }
        let game_ms = |tick| {
            u64::try_from(shared.options.day.game_ms(
                shared.options.game_time_at_start_ms,
                shared.options.content.tick_hz,
                tick,
            ))
            .expect("fits")
        };

        std::thread::scope(|scope| {
            let _serving = serve_gated(scope, &shared, &gate);
            let mut saves = Saves::launch(&shared, file, start);
            let period = saves.schedule.period;
            WriterGate::fail_at(None);

            match case {
                Case::IdleSuccess => {
                    *shared.saves.control.now.lock().expect("clock") = Some(start + Duration::from_secs(5));
                    assert!(saves.stop(&mut sim, 10));
                    assert_eq!(shared.stats.confirmed_game_ms(), game_ms(10));
                }
                Case::IdleFinalFailBeforeReplace => {
                    WriterGate::fail_at(Some("partial"));
                    *shared.saves.control.now.lock().expect("clock") = Some(start + Duration::from_secs(5));
                    assert!(!saves.stop(&mut sim, 10));
                    assert_eq!(shared.stats.confirmed_game_ms(), 0);
                }
                Case::IdleFinalFailAfterReplace => {
                    WriterGate::fail_at(Some("replaced"));
                    *shared.saves.control.now.lock().expect("clock") = Some(start + Duration::from_secs(5));
                    assert!(!saves.stop(&mut sim, 10));
                    assert_eq!(shared.stats.confirmed_game_ms(), 0);
                }
                Case::BusyOrdinaryFailBeforeDeadlineRetryOk | Case::BusyOrdinaryFailBeforeDeadlineRetryFail => {
                    let retry_ok = matches!(case, Case::BusyOrdinaryFailBeforeDeadlineRetryOk);
                    WriterGate::script(&[Some("partial"), if retry_ok { None } else { Some("partial") }]);
                    WriterGate::hold_at("partial");
                    *shared.saves.control.now.lock().expect("clock") = Some(start + period);
                    assert!(saves.boundary(&mut sim, 10, start + period));
                    WriterGate::wait_arrived();
                    *shared.saves.control.now.lock().expect("clock") = Some(before(deadline, 5));
                    let stopper = scope.spawn(|| saves.stop(&mut sim, 20));
                    WriterGate::release();
                    assert_eq!(stopper.join().expect("stop"), retry_ok, "{case:?}");
                    assert_eq!(shared.stats.confirmed_game_ms(), if retry_ok { game_ms(20) } else { 0 });
                }
                Case::BusyOrdinaryFailAfterDeadline => {
                    WriterGate::script(&[Some("partial"), None]);
                    WriterGate::hold_at("partial");
                    *shared.saves.control.now.lock().expect("clock") = Some(start + period);
                    assert!(saves.boundary(&mut sim, 10, start + period));
                    WriterGate::wait_arrived();
                    // Stop begins before the play deadline; `after_receive` advances past it as the failed write returns.
                    *shared.saves.control.now.lock().expect("clock") = Some(before(deadline, 1));
                    let stopper = scope.spawn(|| saves.stop(&mut sim, 20));
                    WriterGate::release();
                    assert!(!stopper.join().expect("stop"), "failed ordinary write past play deadline cannot retry");
                    assert_eq!(shared.stats.confirmed_game_ms(), 0);
                    assert_eq!(
                        GATE_STATE.lock().expect("gate").script.len(),
                        1,
                        "no final cut dispatched after deadline expiry"
                    );
                }
                Case::IdlePendingRetryOk | Case::IdlePendingRetryFail => {
                    let retry_ok = matches!(case, Case::IdlePendingRetryOk);
                    WriterGate::script(&[Some("partial"), if retry_ok { None } else { Some("partial") }]);
                    *shared.saves.control.now.lock().expect("clock") = Some(start + period);
                    assert!(saves.boundary(&mut sim, 10, start + period));
                    saves.await_result();
                    assert!(saves.collect(None));
                    assert!(saves.schedule.retry && saves.file.is_some());
                    *shared.saves.control.now.lock().expect("clock") = Some(before(deadline, 5));
                    assert_eq!(saves.stop(&mut sim, 20), retry_ok, "{case:?}");
                    assert_eq!(shared.stats.confirmed_game_ms(), if retry_ok { game_ms(20) } else { 0 });
                }
                Case::BusyRetrySucceedsThenFinalOk | Case::BusyRetrySucceedsThenFinalFail | Case::BusyRetryFails => {
                    let second = match case {
                        Case::BusyRetrySucceedsThenFinalOk | Case::BusyRetrySucceedsThenFinalFail => None,
                        Case::BusyRetryFails => Some("partial"),
                        _ => unreachable!(),
                    };
                    let third = match case {
                        Case::BusyRetrySucceedsThenFinalOk => None,
                        Case::BusyRetrySucceedsThenFinalFail | Case::BusyRetryFails => Some("partial"),
                        _ => unreachable!(),
                    };
                    WriterGate::script(&[Some("partial"), second, third]);
                    *shared.saves.control.now.lock().expect("clock") = Some(start + period);
                    assert!(saves.boundary(&mut sim, 10, start + period));
                    saves.await_result();
                    assert!(saves.collect(None));
                    assert!(saves.schedule.retry);
                    // Dispatch the outstanding retry and hold it in the writer while stop starts.
                    WriterGate::hold_at("partial");
                    let retry_at = start + period + Duration::from_secs(2);
                    *shared.saves.control.now.lock().expect("clock") = Some(retry_at);
                    assert!(saves.boundary(&mut sim, 15, retry_at));
                    WriterGate::wait_arrived();
                    *shared.saves.control.now.lock().expect("clock") = Some(before(deadline, 5));
                    let stopper = scope.spawn(|| saves.stop(&mut sim, 20));
                    WriterGate::release();
                    let ok = stopper.join().expect("stop");
                    match case {
                        Case::BusyRetrySucceedsThenFinalOk => {
                            assert!(ok);
                            assert_eq!(shared.stats.confirmed_game_ms(), game_ms(20));
                        }
                        Case::BusyRetrySucceedsThenFinalFail => {
                            assert!(!ok);
                            assert_eq!(shared.stats.confirmed_game_ms(), game_ms(15));
                        }
                        Case::BusyRetryFails => {
                            assert!(!ok);
                            assert_eq!(shared.stats.confirmed_game_ms(), 0);
                        }
                        _ => unreachable!(),
                    }
                }
            }
        });
        assert!(shared.saves.finish(|| {}));
        // Restart always sees one complete publication matching the committed disk state.
        let (reopened, _, _) = WorldFile::open(dir.path(), test_shared(), room, || unreachable!()).expect("reopen");
        match case {
            Case::IdleSuccess
            | Case::BusyOrdinaryFailBeforeDeadlineRetryOk
            | Case::IdlePendingRetryOk
            | Case::BusyRetrySucceedsThenFinalOk => {
                assert!(reopened.cut().stopped_at.is_some(), "{case:?}");
                assert!(reopened.cut().game_ms > 0, "{case:?}");
            }
            Case::IdleFinalFailAfterReplace => {
                assert!(reopened.cut().stopped_at.is_some(), "atomic replace landed before post-replace error");
                assert_eq!(reopened.cut().game_ms, game_ms(10));
            }
            Case::BusyRetrySucceedsThenFinalFail => {
                assert_eq!(reopened.cut().stopped_at, None);
                assert_eq!(reopened.cut().game_ms, game_ms(15));
            }
            Case::IdleFinalFailBeforeReplace
            | Case::BusyOrdinaryFailBeforeDeadlineRetryFail
            | Case::BusyOrdinaryFailAfterDeadline
            | Case::IdlePendingRetryFail
            | Case::BusyRetryFails => {
                assert_eq!(reopened.cut().stopped_at, None, "{case:?}");
                assert_eq!(reopened.cut().game_ms, 0, "{case:?}");
            }
        }
    }
}

#[test]
fn a_final_publication_that_lands_after_the_supervisor_gave_up_is_not_a_clean_stop() {
    let gate = WriterGate::new();
    let dir = Scratch::new("writer-stop-supervised");
    let (mut file, Block { shared, mut sim, .. }, room) = world(&dir);
    file.publish().expect("initial");
    file.at = WriterGate::hook;
    let start = Instant::now(); // wall: synthetic
    std::thread::scope(|scope| {
        let _serving = serve_gated(scope, &shared, &gate);
        let saves = Saves::launch(&shared, file, start);
        *shared.saves.control.now.lock().expect("clock") = Some(start + Duration::from_secs(5));
        WriterGate::hold_at("partial");
        let stopper = scope.spawn(|| saves.stop(&mut sim, 10));
        WriterGate::wait_arrived();
        shared.saves.fail();
        WriterGate::release();
        assert!(!stopper.join().expect("stop"), "the process is already being ended as failed");
    });
    assert_eq!(shared.stats.confirmed_game_ms(), 0);
    assert!(!shared.saves.finish(|| {}));
    // The write itself completed: restart sees the whole final cut, which only is not claimed.
    let (reopened, _, _) = WorldFile::open(dir.path(), test_shared(), room, || unreachable!()).expect("reopen");
    assert!(reopened.cut().stopped_at.is_some());
}
