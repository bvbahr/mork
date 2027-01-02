//! The world tests: several scripted clients stream a held volume of the server's world, the
//! server edits it, and every client must end up holding exactly the server's chunks, clean link or
//! lossy. Agreement is judged on hashes of the voxels each client really holds, not on what it was
//! told. The bandwidth and tick figures are printed for the unit's evidence; the measured scenarios
//! judge them against the budgets (D-CBCY4M2MH23FPM7A), and the suite holds only the tick's CPU to
//! its period (`assert_tick_budget`).

mod support;

use std::collections::HashMap;
use std::time::{Duration, Instant};

use mork_capi::plan::{MorkSessionLimits, MorkViewBound};
use mork_capi::state::{MorkConnState, MorkResult};
use mork_capi::timings::MorkTiming;
use mork_core::build::{Build, Look};
use mork_core::movement::MoveInput;
use mork_core::net::LinkConditions;
use mork_core::replica::{MorkViewDistance, MorkWorldStats};
use mork_core::session::MorkSessionSpec;
use mork_core::view_choice::MorkViewSetting;
use mork_core::world::block::MorkBlockId;
use mork_core::world::coords::{EDGE, SHIFT, VOLUME, VOXEL_METRES, local_index};
use mork_core::world::store::{ChunkState, EditEvent};
use mork_core::world::voxel::{RampMode, Voxel};
use mork_core::world::{ChunkPos, VoxelPos};
use mork_server::stats::{EditCause, ServerStats};
use mork_test_support::CountingAllocator;
use mork_test_support::wall::{HangGuard, Kbit, Laps, Stopwatch, Wall, report, rise};
use support::Server;
use support::world::{self, Checks, Crowd, Kind, Opening, Viewer, WalkFloor, phase};
use support::{
    PeakRate, ScriptedClient, assert_tick_budget, generation_work, start_server, start_server_with, tick_busy, wait_for,
};

/// Counts the network's live bytes over the measured walk (`scenario::world`). It is the whole
/// binary's allocator, every test's. What the world's tests time on the server and in the pump
/// allocates nothing (D-PSG42SGCEEZ762OS), so the count adds nothing to the tick and pump figures.
/// It does cost what allocates: a handful of relaxed atomics and two thread-local writes on each
/// allocation and one on each free, on the clients' and the network's threads among others, which
/// `players_limit`'s `process_cpu` takes in with the rest of the process. That trial's CPU figure
/// is read under this allocator, not the system's alone (`heap::bench` gives the difference per
/// call).
#[global_allocator]
static COUNTING: CountingAllocator = CountingAllocator;

const CLIENTS: usize = 3;
/// The held volume: wide enough to stream a burst, small enough to keep the suite short.
const SIDE: i32 = 4;
const HEIGHT: i32 = 3;
const SPEC: MorkSessionSpec = MorkSessionSpec {
    squares: 0,
    square_buildings: 0,
    square_doors: 0,
    resident_chunks: 64,
    spare_slots: 16,
    actors: 0,
    remote_actors: 0,
    columns: 64,
    mesh_pages: 1024,
    predicted_builds: 0,
    predicted_slots: 0,
};
const TICK_HZ: u32 = 30;
/// A generation thread's job, on its CPU (`generation_work`): a chunk generated and hashed for an
/// answer or loaded for the sim, or an edited chunk encoded for an answer. It runs beside the tick,
/// on a thread of its own, so the limit bounds a job's CPU apart from the tick's budget; the one
/// deadline a job has, a load's, is held by the sim (`load_overruns`, `assert_tick_budget`). The
/// suite's limit, in any build, is a coarse empirical guard against a gross regression, not a
/// portable guarantee, as thread CPU follows the host's speed too; it stays at least three times the
/// worst debug p99 recorded (D-XZPKTZAKR3B25SHE). The budget itself, `world.generation` in
/// trials.json, is the measured run's to judge. Judged on Linux; Windows counts this clock per
/// scheduler tick (D-NBONQOCRU2UWE2FN).
const GENERATION_WORK_P99_LIMIT: Duration = Duration::from_millis(100);
/// Edits one chunk takes within one tick, which the clients chain instead of fetching the chunk again.
const EDITS_IN_ONE_TICK: i32 = 3;
/// Frames of 2 ms a burst's rate is read over: 20 ms at the least. A burst peak is judged in the
/// measured scenario; the suite prints it (D-XZPKTZAKR3B25SHE).
const PEAK_FRAMES: u32 = 10;
/// Frames of 5 ms the roof's steady rate is read over: a second at the least, printed as a burst's is.
const STEADY_FRAMES: u32 = 200;

fn held_volume() -> Vec<ChunkPos> {
    (0..SIDE).flat_map(|x| (0..SIDE).flat_map(move |z| (0..HEIGHT).map(move |y| ChunkPos::new(x, y, z)))).collect()
}

/// A lossless link may need many retry rounds; reusing one voxel keeps every edit inside its chunk however long the dice take.
fn voxel_in(pos: ChunkPos, salt: i32) -> VoxelPos {
    let place = usize::try_from(3 + salt).expect("a salt is small");
    assert!(place < EDGE, "the opening edits must fit in one row");
    pos.voxel(local_index(place, 5, 7))
}

/// Sets each voxel to a lamp from a thread of its own, so that they are asked for at the same
/// moment and reach the sim in the same tick; returns the edits that changed something.
fn edit_together(server: &Server, voxels: impl IntoIterator<Item = VoxelPos>) -> Vec<EditEvent> {
    std::thread::scope(|scope| {
        let edits: Vec<_> = voxels
            .into_iter()
            .map(|at| scope.spawn(move || server.edit(at, support::lamp()).expect("the edit is allowed")))
            .collect();
        edits.into_iter().filter_map(|edit| edit.join().expect("an edit does not panic")).collect()
    })
}

/// Joins `client` to `server`, asks for the whole held volume, and waits until it holds it.
fn join_and_stream(client: &mut ScriptedClient, server: &Server) {
    client.enter(server.local_addr());
    client.begin_world(&SPEC);
    for pos in held_volume() {
        client.want(pos);
    }
    let all = held_volume().len();
    client.pump_until_with(
        "every chunk",
        |view| (u64::from(view.world.chunks_resident), all as u64),
        |view| view.world.chunks_resident as usize == all,
    );
}

struct Scenario {
    server: Server,
    clients: Vec<ScriptedClient>,
    /// What the server holds, kept up to date from the edits it reports.
    truth: HashMap<ChunkPos, ChunkState>,
    peak: Kbit,
}

impl Scenario {
    fn start(link: impl Fn(u64) -> Option<LinkConditions>) -> Self {
        let server = start_server_with(TICK_HZ, link(100), |mut content| {
            // Two metres apart, so that the dig phase that follows builds in one another's reach.
            content.players.spawn_spacing_voxels = 4;
            content
        });
        let clients = (0..CLIENTS as u64).map(|seed| ScriptedClient::start(link(seed))).collect();
        Self { server, clients, truth: HashMap::new(), peak: Kbit::default() }
    }

    fn join_and_want(&mut self) {
        for client in &mut self.clients {
            client.enter(self.server.local_addr());
            client.begin_world(&SPEC);
            for pos in held_volume() {
                client.want(pos);
            }
        }
        let server = &self.server;
        self.truth.extend(support::read_together(&held_volume(), |&pos| (pos, server.chunk_state(pos))));
    }

    /// Pumps every client until each holds every chunk of the held volume as the server has it, and
    /// samples the server's sending rate while it waits.
    fn settle(&mut self, what: &str) -> Wall {
        let mut guard = HangGuard::start();
        let mut rate = PeakRate::start(&self.server, PEAK_FRAMES);
        loop {
            for client in &mut self.clients {
                client.view();
            }
            let agreed = self
                .clients
                .iter_mut()
                .map(|client| {
                    held_volume()
                        .into_iter()
                        .all(|pos| client.held(pos) == Some((self.truth[&pos], self.truth[&pos].hash)))
                })
                .filter(|&agrees| agrees)
                .count();
            if agreed == self.clients.len() {
                self.peak = self.peak.peak(rate.peak());
                return guard.wall();
            }
            guard.saw((agreed as u64, self.clients.len() as u64));
            guard.check(format_args!("the clients to agree with the server after {what}"));
            rate.frame(&self.server);
            std::thread::sleep(Duration::from_millis(2)); // wall: pace
        }
    }

    /// Edits one voxel in each of `count` chunks of the held volume, asked together as a desk's
    /// tick takes them.
    fn edit_chunks(&mut self, count: usize, salt: i32, block: MorkBlockId) -> usize {
        let chunks: Vec<ChunkPos> =
            held_volume().into_iter().step_by(held_volume().len() / count).take(count).collect();
        let server = &self.server;
        let edits = support::read_together(&chunks, |&pos| {
            (pos, server.edit(voxel_in(pos, salt), block).expect("the edit is allowed"))
        });
        let mut applied = 0;
        for (pos, edit) in edits {
            if let Some(edit) = edit {
                self.truth.insert(pos, ChunkState { version: edit.version, hash: edit.hash });
                applied += 1;
            }
        }
        applied
    }

    /// Edits `EDITS_IN_ONE_TICK` voxels of one chunk back to back, faster than a tick, so a client
    /// hears of a chunk's next version while it is still building the one before.
    fn edit_chunk_in_one_tick(&mut self, pos: ChunkPos, first_salt: i32) -> usize {
        let edits =
            edit_together(&self.server, (first_salt..first_salt + EDITS_IN_ONE_TICK).map(|salt| voxel_in(pos, salt)));
        if let Some(last) = edits.iter().max_by_key(|edit| edit.version) {
            self.truth.insert(pos, ChunkState { version: last.version, hash: last.hash });
        }
        edits.len()
    }

    /// Runs the whole script and returns what it measured, for the caller to judge. Edits go on,
    /// round after round, until `enough` holds of what was measured: a link's dice decide what a
    /// run loses, so a scenario that needs a loss goes on until it has one rather than hope for it.
    fn run(&mut self, enough: impl Fn(&Measured) -> bool) -> Measured {
        self.join_and_want();
        let streamed_in = self.settle("streaming the held volume");
        let mut edits = self.edit_chunks(12, 0, support::lamp());
        self.settle("the first edits");
        // The same chunks again: each is now at version 1 on every client, so these edits chain.
        edits += self.edit_chunks(12, 1, support::lamp());
        self.settle("the second edits");
        edits += self.edit_chunk_in_one_tick(held_volume()[0], 2);
        self.settle("the edits made within one tick");
        let mut measured = self.measure(edits, streamed_in);
        let guard = HangGuard::start();
        let mut block = support::rock();
        while !enough(&measured) {
            guard.check("the lossy link to cause an edit refetch and a differing digest");
            edits += self.edit_chunks(12, 0, block);
            block = if block == support::rock() { support::lamp() } else { support::rock() };
            self.settle("the edits made until enough");
            measured = self.measure(edits, streamed_in);
        }
        let (service, latency) = self.clients[0].worker_timings();
        println!(
            "workers: job [{}] {service}; request to done [{}] {latency}",
            MorkTiming::WorkerJob.clock(),
            MorkTiming::WorkerLatency.clock()
        );
        assert_eq!(service.count(), latency.count(), "a worker's CPU went unread on some jobs");
        measured
    }

    /// What the clients hold and counted, once they agree with the server.
    fn measure(&mut self, edits: usize, streamed_in: Wall) -> Measured {
        let books: Vec<_> = self.truth.iter().map(|(&pos, &state)| (pos, state)).collect();
        let server = &self.server;
        for (held, booked) in support::read_together(&books, |&(pos, booked)| (server.chunk_state(pos), booked)) {
            assert_eq!(held, booked, "the scenario's own books and the server disagree");
        }
        let (mut applied, mut refetches, mut differing) = (0, 0, 0);
        for client in &mut self.clients {
            let view = client.view();
            let (world, workers) = (view.world, view.workers);
            (applied, refetches, differing) =
                (applied + world.edits_applied, refetches + world.refetches, differing + world.digests_differing);
            assert_eq!(world.chunks_resident as usize, held_volume().len());
            assert_eq!(world.wants_refused, 0, "the held volume is inside the world and the limits");
            // No chunk came out with a hash other than the server's, and none was malformed.
            assert_eq!((workers.mismatched, workers.failed), (0, 0), "{workers:?}");
        }
        Measured { edits, applied, refetches, differing, streamed_in }
    }
}

struct Measured {
    edits: usize,
    applied: u64,
    refetches: u64,
    differing: u64,
    streamed_in: Wall,
}

impl Scenario {
    /// Judges the run, its rate printed as the figure `<name>.peak`.
    fn finish(self, name: &str, measured: &Measured) {
        let stats = self.server.stop();
        let work_p99 = stats.generation_work.percentile(0.99);
        println!(
            "world: {} chunks x {CLIENTS} clients streamed in {}; peak {}; \
             {}; {}; edits {} applied by clients {}, refetches {}, digests differing {}",
            held_volume().len(),
            measured.streamed_in,
            self.peak,
            tick_busy(&stats),
            generation_work(&stats),
            measured.edits,
            measured.applied,
            measured.refetches,
            measured.differing
        );
        assert_tick_budget(&stats, TICK_HZ);
        assert_eq!(
            stats.generation_work.count(),
            stats.generation_jobs,
            "a generation thread's CPU went unread on some jobs: {}",
            generation_work(&stats)
        );
        assert!(
            work_p99 <= GENERATION_WORK_P99_LIMIT,
            "generation work p99 is {work_p99:?}: {}",
            generation_work(&stats)
        );
        self.peak.report(&format!("{name}.peak"));
    }
}

impl Scenario {
    /// Sets voxels of the chunk at `pos` to each kind of mark, from `first` along it, and returns
    /// what each was set to.
    fn mark(&mut self, pos: ChunkPos, first: usize) -> Vec<(VoxelPos, Voxel)> {
        let block = support::rock();
        [RampMode::Off, RampMode::On(1), RampMode::On(15)]
            .into_iter()
            .zip(first..)
            .map(|(mode, place)| {
                let at = pos.voxel(place % VOLUME);
                if let Some(edit) = self.server.set_voxel(at, block, mode).expect("the edit is allowed") {
                    self.truth.insert(pos, ChunkState { version: edit.version, hash: edit.hash });
                }
                (at, Voxel::new(block, mode).expect("it fits"))
            })
            .collect()
    }

    fn assert_held(&mut self, marked: &[(VoxelPos, Voxel)]) {
        for client in &mut self.clients {
            for &(at, word) in marked {
                assert_eq!(client.held_voxel(at), Some(word), "at {at:?}");
            }
        }
    }
}

/// A phase: a player who leaves and joins again is answered each chunk whole, marks included.
fn a_player_who_rejoins_holds_the_marks_it_left(scenario: &mut Scenario) {
    let marked = scenario.mark(held_volume()[1], 0);
    scenario.settle("the marks");
    let client = &mut scenario.clients[0];
    client.disconnect();
    client.pump_until("the session to close", |view| view.state == MorkConnState::Closed);
    client.end_world();
    let server = &scenario.server;
    wait_for("the seat to be free", || server.stats(), |stats| stats.seats_taken == CLIENTS as u64 - 1);
    join_and_stream(&mut scenario.clients[0], &scenario.server);
    scenario.settle("a player joining again");
    scenario.assert_held(&marked);
}

/// A phase on a lossy link: a chunk whose edit was lost on the way is fetched whole, and the marks
/// come with it.
fn a_chunk_mended_after_a_lost_edit_holds_its_marks(scenario: &mut Scenario) {
    let refetches = |scenario: &mut Scenario| -> u64 {
        scenario.clients.iter_mut().map(|client| client.view().world.refetches).sum()
    };
    let before = refetches(scenario);
    let mut marked = Vec::new();
    let guard = HangGuard::start();
    // Which datagrams are lost is the dice's, so marks go on until one was.
    while refetches(scenario) == before {
        guard.check("the lossy link to lose an edit");
        marked.extend(scenario.mark(held_volume()[1], marked.len()));
        scenario.settle("the marks");
    }
    scenario.assert_held(&marked);
}

/// The horde's retry of a spawn that finds only held slots, with a scripted spawn and no server: it
/// takes the answer given on the last ask it is allowed (the hold's ticks and one more), gives up
/// after that with what it was told, and counts each wait with a frame of the players.
#[test]
fn a_spawn_finding_only_held_slots_is_asked_again_for_the_hold_and_one_tick_more() {
    use mork_server::SpawnMobError::{Held, NoRoom};
    use support::world::spawn_through_the_hold;

    let hold = 3;
    let run = |held_asks: u64, then: Result<u8, mork_server::SpawnMobError>| {
        let (mut asks, mut frames, mut retries) = (0, 0, 0);
        let answer = spawn_through_the_hold(
            hold,
            &mut retries,
            || {
                asks += 1;
                if asks <= held_asks { Err(Held) } else { then }
            },
            || frames += 1,
        );
        (answer, asks, frames, retries)
    };

    assert_eq!(run(0, Ok(7)), (Ok(7), 1, 0, 0), "a free slot is taken at once");
    assert_eq!(run(hold + 1, Ok(7)), (Ok(7), hold + 2, hold + 1, hold + 1), "served on the last ask allowed");
    assert_eq!(run(hold + 2, Ok(7)), (Err(Held), hold + 2, hold + 1, hold + 1), "held past it: given up");
    assert_eq!(run(2, Err(NoRoom)), (Err(NoRoom), 3, 2, 2), "another refusal ends the waiting");
}

#[test]
fn clients_agree_on_every_chunk_after_edits_on_a_clean_link() {
    let mut scenario = Scenario::start(|_| None);
    let measured = scenario.run(|_| true);
    // Nothing was lost, so every edit is applied where it arrives and no chunk is fetched twice.
    assert_eq!(measured.applied, (measured.edits * CLIENTS) as u64);
    assert_eq!(measured.refetches, 0);
    a_player_who_rejoins_holds_the_marks_it_left(&mut scenario);
    let (seen, last_walked, centre) = dig::run_on(&scenario.server, &mut scenario.clients, true);
    assert_eq!(seen.refetches, 0, "nothing was lost, so every edit is applied where it arrives");
    dig::contested(&scenario.server, &mut scenario.clients, &last_walked, centre);
    scenario.finish("world.edits.clean", &measured);
}

#[test]
fn clients_agree_on_every_chunk_after_edits_on_a_lossy_link() {
    let mut scenario = Scenario::start(|seed| LinkConditions::new(Duration::from_millis(10), 0.2, seed));
    // A fifth of the datagrams are lost, which the dice decide edit by edit: a run of the script
    // may lose none (one in some hundreds did), so edits go on until one went missing and a digest
    // found it out, and a link that never loses one is a hang.
    let measured = scenario.run(|measured| measured.refetches > 0 && measured.differing > 0);
    a_chunk_mended_after_a_lost_edit_holds_its_marks(&mut scenario);
    dig::run_on(&scenario.server, &mut scenario.clients, false);
    scenario.finish("world.edits.lossy", &measured);
}

/// Edits every chunk of the held volume, so that each is answered whole and so paced. Asked of the
/// desk together, as each edit alone would wait a tick for the sim.
fn edit_window(server: &Server) {
    let voxels: Vec<_> = held_volume().into_iter().map(|pos| voxel_in(pos, 0)).collect();
    support::fill(server, &voxels, support::lamp());
}

/// A client whose chunk asks are pushed back, its control stream unread while the sim's one answer
/// slot crawls down a slow wire, still has its inputs taken in time, and a build among them
/// applies (they come on a stream of their own); and leaving while still pushed back frees its seat.
#[test]
fn a_pushed_back_client_s_inputs_arrive_in_time_and_its_builds_apply() {
    const TICKS: u64 = 30;
    let server = start_server_with(TICK_HZ, None, |mut content| {
        content.capacity.players = 1;
        content.capacity.input_ring = 1;
        (content.capacity.answers_in_flight, content.capacity.chunk_answers_in_flight) = (1, 1);
        content.world.stream_kbit_per_s = 50;
        content
    });
    edit_window(&server);
    let mut client = ScriptedClient::start(None);
    client.enter(server.local_addr());
    // Its builds wait, as its steps do, until the chunks around it are held.
    client.stepping();
    // Something to break straight below the player's eyes, whatever the terrain has there.
    let [x, y, z] = client.player().position.moved([0.0, -VOXEL_METRES / 2.0, 0.0]).expect("a short move").voxel();
    let under = VoxelPos::new(x, y, z);
    server.edit(under, support::lamp()).expect("the edit is allowed");
    client.begin_world(&SPEC);
    for pos in held_volume() {
        client.want(pos);
    }
    client.pump_until("the ring of wants to fill", |_| server.stats().want_pushbacks > 0);

    // Each input is stamped a tick inside the lead past the last tick heard, about the most a client
    // may stamp ahead, so only an input that waited behind the chunk asks for nearly the whole lead
    // comes late. A margin, not a bound: a host that starves the loopback that long fails it too.
    let ahead = u64::from(client.view().input_lead_ticks) - 1;
    let first = client.view().last_server_tick + ahead;
    let look = Look::along([0.0, -1.0, 0.0]).expect("a direction");
    let mut last = client.build_at(first, Build::Break { at: under, look });
    for tick in first + 1..first + TICKS {
        client.pump_until("the tick to draw near", |view| view.last_server_tick + ahead >= tick);
        last = client.send_input(tick, MoveInput::default());
    }
    client.pump_until("the inputs to be applied", |view| view.player.applied_seq >= last);

    let stats = server.stats();
    assert!(
        (client.view().world.chunks_resident as usize) < held_volume().len(),
        "the held volume arrived before the inputs were applied, so nothing was pushed back"
    );
    assert_eq!((stats.inputs_late, stats.inputs_refused), (0, 0), "an input waited behind the chunk asks");
    assert_eq!(stats.breaks_applied, 1, "the break was not applied: {:?}", stats.denials().collect::<Vec<_>>());

    // Still pushed back on its slow wire, disconnecting frees the sole seat for the next client.
    client.disconnect();
    client.pump_until("the session to close", |view| view.state == MorkConnState::Closed);
    wait_for("the seat to be free", || server.stats(), |stats| stats.seats_taken == 0);
    let mut takes_over = ScriptedClient::start(None);
    takes_over.enter(server.local_addr());
}

/// The content's stream rate spaces a client's chunk answers however many it asks for at once.
///
/// A timing smoke check of the pacer (server/src/pacer.rs), whose arithmetic its unit tests hold on
/// synthetic instants: it shows, on the host it runs on, that the answers were spaced. It proves
/// nothing of every host, as a host slow enough stretches an unpaced stream past the bound too. The
/// rate a stream reached over a window is judged in the measured scenario and only printed here
/// (D-XZPKTZAKR3B25SHE).
///
/// The bound is the pacer's own. An answer is charged the time its bytes take at the rate when it
/// is sent, from when it was due, or from then if that is later (`charge`), so each charge runs on
/// from the end of the one before. An answer goes once it is due within the timer's grain
/// (`is_due`), so it leaves at most a grain early, and the grain does not add up over the answers,
/// as the next charge still runs from the due time. A charge's time is cut to whole microseconds
/// (`time_of`), at most one an answer. What the wire carried beyond the charges only puts the due
/// time later; a reading that would pull it back is taken only once the due time is past
/// (`observe`), as `rest`'s is, and a past due time gives way to the time of sending in the next
/// charge, so neither brings an answer forward. So the last answer of a stream leaves no earlier
/// than the first plus the time at the rate of every byte served before it, less a grain and a
/// microsecond an answer.
///
/// The clock starts before the first want and stops when a probe's answer is held: a chunk wanted
/// once every other chunk is held, never edited, and above the volume, so that it has no column the
/// volume's chunks do not follow. The bytes served are read before the first want and again before
/// the probe's, so every byte counted was served before the probe was answered; answers still
/// queued then, or served after it, only leave the bound lower.
#[test]
fn a_low_stream_rate_holds_for_a_client_that_asks_for_everything_at_once() {
    const STREAM_KBIT: u64 = 300;
    /// The pacer's timer grain (pacer.rs's `TIMER_GRAIN`).
    const GRAIN: Duration = Duration::from_millis(1);
    /// Frames of 2 ms the printed peak is read over, half a second at the least: long enough for a
    /// whole answer to be a small part of it.
    const WINDOW_FRAMES: u32 = 250;
    let server = start_server_with(TICK_HZ, None, |mut content| {
        // Also tests want pushback (a ring smaller than the 48-chunk burst) and pacing answers
        // that take longer than a tick to pace. Twelve ring/answer slots let an unpaced 48-chunk
        // stream finish in ~4 ticks (~0.13 s, far below `spaced`), so a broken pacer fails below.
        content.capacity.input_ring = 12;
        (content.capacity.answers_in_flight, content.capacity.chunk_answers_in_flight) = (12, 12);
        content.world.stream_kbit_per_s = u32::try_from(STREAM_KBIT).expect("a small rate");
        content
    });
    // Only edited chunks are answered whole: enough of them that the bound is most of a second at
    // the least, far more than an unpaced stream of them takes on loopback.
    edit_window(&server);
    let chunks = held_volume();
    let probe = ChunkPos::new(1, HEIGHT, 1);
    let mut client = ScriptedClient::start(None);
    client.enter(server.local_addr());
    client.begin_world(&SPEC);
    let answers_sent = |server: &Server| {
        let stats = server.stats();
        (stats.chunks_served, stats.chunk_bytes_served)
    };

    let (before, started) = (answers_sent(&server), Instant::now()); // wall: guard
    for pos in &chunks {
        client.want(*pos);
    }
    let (mut rate, mut guard) = (PeakRate::start(&server, WINDOW_FRAMES), HangGuard::start());
    let all = chunks.len() + 1;
    let mut before_probe = None;
    loop {
        let resident = client.view().world.chunks_resident as usize;
        if resident == all {
            break;
        }
        if resident == chunks.len() && before_probe.is_none() {
            before_probe = Some(answers_sent(&server));
            client.want(probe);
        }
        guard.saw((resident as u64, all as u64));
        guard.check("the chunks and then the probe to arrive");
        rate.frame(&server);
        std::thread::sleep(Duration::from_millis(2)); // wall: pace
    }
    let took = started.elapsed(); // wall: guard
    let after = before_probe.expect("the probe was wanted");
    let (answers, bytes) = (after.0 - before.0, after.1 - before.1);
    let spaced =
        Duration::from_micros(bytes * 8000 / STREAM_KBIT).saturating_sub(GRAIN + Duration::from_micros(answers));
    let world = client.view().world;
    println!(
        "streamed {} chunks and a probe, {answers} answers of {bytes} bytes before the probe's, in {took:?}, \
         spaced by at least {spaced:?}; peak {}; the client fetched {} chunks again, {} digests differing",
        chunks.len(),
        rate.peak(),
        world.refetches,
        world.digests_differing
    );
    rate.peak().report("world.low_rate.peak");
    assert!(server.stats().want_pushbacks > 0, "the ring never filled, so pushback was not exercised");
    assert_eq!(world.wants_refused, 0, "every chunk and probe was served whole");
    assert!(took >= spaced, "the stream took {took:?}, less than the pacer spaces it by, {spaced:?}");
}

#[test]
fn a_client_past_its_limit_is_refused_the_extra_chunks_and_stays_while_the_others_are_unaffected() {
    // A view distance that reaches only the chunk of the client, and the ring of eight kept around
    // it.
    const LIMIT: usize = 9;
    let server = start_server_with(TICK_HZ, None, |mut content| {
        content.world.view_distance.horizontal_m = 0;
        content.world.view_distance.vertical_m = 0;
        // Also tests serving edited chunks through a single chunk buffer while column answers and
        // refusals go on through the remaining answer slots (`answers_in_flight > 1`).
        content.capacity.chunk_answers_in_flight = 1;
        assert!(content.capacity.answers_in_flight > 1, "more answers than chunk buffers");
        assert_eq!(content.world.max_subscriptions() as usize, LIMIT);
        content
    });
    let chunks = held_volume();
    let edited: Vec<_> = chunks[..LIMIT].iter().map(|&pos| voxel_in(pos, 0)).collect();
    support::fill(&server, &edited, support::lamp());
    let mut greedy = ScriptedClient::start(None);
    let mut modest = ScriptedClient::start(None);
    for client in [&mut greedy, &mut modest] {
        client.enter(server.local_addr());
        client.begin_world(&SPEC);
    }
    for pos in &chunks[..LIMIT + 2] {
        greedy.want(*pos);
    }
    for pos in &chunks[..LIMIT] {
        modest.want(*pos);
    }
    // The limit is each client's own: the modest one holds what the greedy one holds, whole.
    modest.pump_until("the modest client's chunks", |view| view.world.chunks_resident as usize == LIMIT);
    greedy.pump_until("the refusals and the chunks", |view| {
        view.world.wants_refused == 2 && view.world.chunks_resident as usize == LIMIT
    });
    let view = greedy.view();
    assert_eq!(view.world.chunks_resident as usize, LIMIT);
    assert_eq!(view.state, MorkConnState::Connected, "a refusal is an answer, not a violation");
    assert_eq!(modest.view().world.wants_refused, 0);
    assert_eq!(server.stats().sessions_ended_lost, 0);

    for client in [&mut greedy, &mut modest] {
        client.disconnect();
        client.pump_until("the session to close", |view| view.state == MorkConnState::Closed);
    }
    wait_for("greedy and modest seats to be free", || server.stats(), |stats| stats.seats_taken == 0);

    a_client_planned_for_a_server_that_sees_no_farther_holds_all_it_wants(&server);
    a_chunk_whose_neighbours_are_refused_is_meshed_without_them(&server);
}

/// A client whose content offers farther than the server sees plans no farther than it, and so wants no chunk it
/// is refused.
fn a_client_planned_for_a_server_that_sees_no_farther_holds_all_it_wants(server: &Server) {
    const DRAWS_NOTHING: MorkSessionLimits = MorkSessionLimits {
        allowance_bytes: u64::MAX,
        client_bytes_per_page: 0,
        client_bytes_per_chunk: 0,
        client_bytes_per_actor: 0,
        client_bytes_of_kinds: 0,
        gpu_mesh_pages: u32::MAX,
        least_horizontal_m: 0,
    };
    use mork_core::content::{ClientContent, Local as _};
    let offered = ClientContent::load(&support::content_folder()).expect("the client content loads");
    assert!(offered.world.view_distance.default_view().horizontal > 0, "it offers more than the server sees");
    let mut client = ScriptedClient::start(None);
    client.enter(server.local_addr());
    let plan = client.plan_session(&DRAWS_NOTHING).expect("a session that fits");
    assert_eq!((plan.view.horizontal, plan.view.vertical, plan.bound), (0, 0, MorkViewBound::Server));
    client.begin_planned_world(&plan);
    client.look_from(ChunkPos::new(0, 0, 0), plan.view_chunks);
    client.pump_until("every chunk it wants", |view| {
        let world = &view.world;
        world.view_distance_chunks > 0
            && world.chunks_resident == world.chunks_wanted
            && world.view_distance_resident == world.view_distance_chunks
    });
    let world = client.view().world;
    assert_eq!(world.wants_refused, 0, "{world:?}");
    // Every offer is farther than this server sees, so picking one is refused and the client's follows stay.
    for offer in 0..offered.world.view_distance.offers.len() {
        let offer = u32::try_from(offer).expect("a list of a few");
        assert_eq!(client.core().choose_view(MorkViewSetting::Distance, offer), MorkResult::BadArgument, "{offer}");
    }
    let after = client.view().world;
    assert_eq!(
        (after.chunks_wanted, after.view_distance_chunks, after.wants_refused),
        (world.chunks_wanted, world.view_distance_chunks, 0),
        "{after:?}"
    );
    client.disconnect();
    client.pump_until("the session to close", |view| view.state == MorkConnState::Closed);
    wait_for("the planned client's seat to be free", || server.stats(), |stats| stats.seats_taken == 0);
}

/// A chunk whose neighbours are refused after it arrives is meshed without them.
fn a_chunk_whose_neighbours_are_refused_is_meshed_without_them(server: &Server) {
    use mork_core::world::light::NEIGHBOUR_COLUMNS;
    const CENTRE: ChunkPos = ChunkPos::new(0, 0, 0);
    const RADIUS: i32 = 1;
    const MESH_SPEC: MorkSessionSpec = MorkSessionSpec {
        squares: 0,
        square_buildings: 0,
        square_doors: 0,
        resident_chunks: 27,
        spare_slots: 8,
        actors: 0,
        remote_actors: 0,
        columns: 25,
        mesh_pages: 1024,
        predicted_builds: 0,
        predicted_slots: 0,
    };
    const FRAME: Duration = Duration::from_micros(16_667);
    const SETTLE_FRAMES: u32 = 600;
    let mut meshed = ScriptedClient::start(None);
    meshed.enter(server.local_addr());
    meshed.begin_world(&MESH_SPEC);
    let served_before = server.stats().chunks_served;
    meshed.want(CENTRE);
    meshed.view();
    wait_for(
        "the centre's answers to be sent",
        || server.stats().chunks_served - served_before,
        |&served| served == 1 + NEIGHBOUR_COLUMNS as u64,
    );
    let neighbours: Vec<ChunkPos> = (-RADIUS..=RADIUS)
        .flat_map(|dx| {
            (-RADIUS..=RADIUS).flat_map(move |dy| {
                (-RADIUS..=RADIUS).map(move |dz| ChunkPos::new(CENTRE.x + dx, CENTRE.y + dy, CENTRE.z + dz))
            })
        })
        .collect();
    for pos in neighbours.iter().copied().filter(|pos| *pos != CENTRE) {
        meshed.want(pos);
    }
    meshed.frames_until(FRAME, SETTLE_FRAMES, |client| client.mesh_version(CENTRE).is_some());
    let off_the_layer = neighbours.iter().filter(|pos| pos.y != CENTRE.y).count();
    assert_eq!(
        meshed.view().world.wants_refused as usize,
        off_the_layer,
        "the wants past the nine followed, as many as lie off the layer, were refused"
    );
}

/// The voxel an edit of a pass makes: a chunk of the pass's own for each, or a row of voxels that
/// share chunks.
type PassVoxel = fn(i32) -> VoxelPos;

const EDIT_HEIGHT: i32 = 36;
/// Where the edits of fresh chunks are made, over the land of the new ground.
const FRESH_HEIGHT: i32 = EDIT_HEIGHT + 64;
/// The rows of fresh chunks lie from here down the square, far from every other scenario's chunks, so that each is
/// untouched until a pass edits it.
const FRESH_Z: i32 = 1900;

/// The voxel column (`x`, `z`) of the map's square that the spawn is in. A server of the new ground takes an edit
/// only where it holds the map's square, which is the spawn's from its start.
fn in_the_spawn_square(x: i32, z: i32) -> [i32; 2] {
    let [spawn_x, spawn_z] = support::ground::spawn();
    let square = i32::try_from(mork_core::world::map::SQUARE).expect("a square's edge");
    [spawn_x.div_euclid(square) * square + x, spawn_z.div_euclid(square) * square + z]
}

/// The chunk columns a square has a side, a row of fresh chunks.
const FRESH_ROW: i32 = 128;

fn in_a_fresh_chunk(n: i32) -> VoxelPos {
    let [x, z] = in_the_spawn_square((n % FRESH_ROW) << SHIFT, FRESH_Z - ((n / FRESH_ROW) << SHIFT));
    VoxelPos::new(x, FRESH_HEIGHT, z)
}

fn in_a_row(n: i32) -> VoxelPos {
    let [x, z] = in_the_spawn_square(n, 0);
    VoxelPos::new(x, EDIT_HEIGHT, z)
}

/// What one edit costs the tick, with no client following: the edits of a pass fill the ticks the
/// desk takes them in and nothing else does, so the sim thread's CPU on those ticks above an idle
/// tick's, spread over the edits, is the edit's own cost. It must fit the tick's budget shared
/// among the requests a tick takes, which is how the cap is sized: an edit of a chunk never edited
/// has the chunk generated first, and that is the worst of them.
///
/// The suite holds an edit, in any build, to a coarse empirical guard against a gross regression,
/// not a portable guarantee, as thread CPU follows the host's speed too: the share of the period, or
/// three times the worst debug mean D-RST3TMLDWCF77PJZ records (D-XZPKTZAKR3B25SHE), whichever is
/// more. The share of the budget itself is the measured run's to judge (`desk.full_tick.cpu`).
///
/// An idle tick's cost is read over ticks after a lead-in, as the server's first ticks may cost
/// more than its steady idle ones.
#[test]
fn an_edit_costs_the_tick_no_more_than_its_share_of_the_budget() {
    use mork_core::world::block::AIR;

    /// Edits a pass makes: enough for a mean.
    const EDITS: i32 = 64;
    /// Ticks after the server starts before an idle tick's cost is read.
    const LEAD_IN_TICKS: u64 = 30;
    /// Ticks with no edit in them, for an idle tick's cost.
    const IDLE_TICKS: u64 = 60;
    /// The least an edit is held to: three times D-RST3TMLDWCF77PJZ's worst debug mean of one, 0.52 ms.
    const LEAST_EDIT_LIMIT: Duration = Duration::from_micros(1_560);
    /// Rounds of full-tick fresh-chunk edits checked against the tick budget.
    const ROUNDS: i32 = 12;
    let rock = support::rock();
    let passes: [(&str, PassVoxel, u16); 4] = [
        ("a fresh chunk each", in_a_fresh_chunk, rock),
        ("first placing in a row", in_a_row, rock),
        ("taking away", in_a_row, AIR),
        ("placing again", in_a_row, rock),
    ];
    let share = support::tick_p99_limit(TICK_HZ) / support::desk_requests_per_tick();
    let limit = share.max(LEAST_EDIT_LIMIT);

    let server = start_server(TICK_HZ, None);
    let read = |server: &Server| {
        let busy = server.stats().busy_cpu;
        (busy.total(), busy.count())
    };
    let ticks_past = |ticks: u64| {
        let busy = wait_for("idle ticks", || server.stats().busy_cpu, |busy| busy.count() >= ticks);
        (busy.total(), busy.count())
    };
    let (lead_in, lead_in_ticks) = ticks_past(LEAD_IN_TICKS);
    let (idled, idled_ticks) = ticks_past(lead_in_ticks + IDLE_TICKS);
    let idle = idled.saturating_sub(lead_in) / u32::try_from(idled_ticks - lead_in_ticks).expect("few ticks");
    for (what, voxel, block) in passes {
        let ((before, ticks_before), started) = (read(&server), Stopwatch::start());
        support::fill(&server, &(0..EDITS).map(voxel).collect::<Vec<_>>(), block);
        let ((after, ticks_after), took) = (read(&server), started.wall());
        let ticks = u32::try_from(ticks_after - ticks_before).expect("few ticks");
        let cost = after.saturating_sub(before).saturating_sub(idle * ticks) / EDITS.unsigned_abs();
        println!(
            "edit cost: {what}: {cost:?} an edit over an idle tick's {idle:?}, its share of the budget {share:?}, \
             held to {limit:?}; {EDITS} edits in {took}"
        );
        assert!(cost <= limit, "an edit costs {cost:?}, more than {limit:?}");
    }
    // The worst tick the desk allows: as many edits as it takes, each to a chunk never edited, made
    // together so that they share ticks.
    let at_once = i32::try_from(support::desk_requests_per_tick()).expect("a small cap");
    let before_burst = server.stats().busy_cpu;
    for round in 0..ROUNDS {
        support::fill(
            &server,
            &(0..at_once).map(|n| in_a_fresh_chunk(EDITS + round * at_once + n)).collect::<Vec<_>>(),
            rock,
        );
    }
    let stats = server.stop();
    let burst = stats.busy_cpu.since(&before_burst);
    let (burst_p99, p99_limit) = (burst.percentile(0.99), support::tick_p99_limit(TICK_HZ));
    println!("edit cost: fresh chunks {at_once} at once: {}; burst {burst}", tick_busy(&stats));
    assert!(burst_p99 <= p99_limit, "fresh-chunk burst tick p99 is {burst_p99:?}, over {p99_limit:?}: {burst}");
    assert_tick_budget(&stats, TICK_HZ);
}

/// The skylight: a roof above what a client follows, which no chunk of it is ever sent for, darkens
/// the client's terrain, and taking it away lights the terrain again, by the server's summaries
/// and deltas of the column heights alone. Its world is its own, a server whose desk lays the roof
/// and a client that follows a few chunks under it, on a clean link and on a lossy one. The suite's
/// two tests and the measured scenario (`scenario::world`) run it as a phase, which says its checks
/// as the shared world's phases do (`support::world`).
mod roof {
    use mork_core::world::ColumnPos;
    use mork_core::world::block::AIR;
    use mork_core::world::sky::UNTOUCHED;

    use super::*;

    /// The links the roof is laid over, each its own phase.
    #[derive(Clone, Copy)]
    pub(super) enum Link {
        Clean,
        /// 10 ms late and a fifth lost, as the lossy world tests' links are
        /// (`clients_agree_on_every_chunk_after_edits_on_a_lossy_link`): enough loss that columns go
        /// missing and are known again by their digests. Its seed is the one the roof's test has
        /// always used.
        Lossy,
    }

    impl Link {
        pub(super) const ALL: [Self; 2] = [Self::Clean, Self::Lossy];

        fn conditions(self) -> Option<LinkConditions> {
            match self {
                Self::Clean => None,
                Self::Lossy => {
                    Some(LinkConditions::new(Duration::from_millis(10), 0.2, 7).expect("the lossy link is valid"))
                }
            }
        }

        /// Its phase's name, which names the phase's checks and figures.
        pub(super) fn phase(self) -> &'static str {
            match self {
                Self::Clean => "roof.clean",
                Self::Lossy => "roof.lossy",
            }
        }
    }

    /// The roof's world: a server on its link whose desk lays the roof.
    pub(super) struct World {
        pub(super) server: Server,
        pub(super) link: Link,
    }

    /// The chunks the client follows: three columns a side at the surface, a chunk above and below.
    const RADIUS: i32 = 1;
    const SPEC: MorkSessionSpec = MorkSessionSpec {
        squares: 0,
        square_buildings: 0,
        square_doors: 0,
        resident_chunks: 27,
        spare_slots: 8,
        actors: 0,
        remote_actors: 0,
        columns: 25,
        mesh_pages: 1024,
        predicted_builds: 0,
        predicted_slots: 0,
    };
    /// The roof's height: in the chunk above the followed ones.
    const ROOF_Y: i32 = 36;
    /// How far the roof reaches past the followed columns, so that the light that floods in from its
    /// edge is mostly spent before it reaches them.
    const ROOF_REACH: i32 = 8;
    /// The roof's edge, in voxels.
    pub(super) const ROOF_EDGE: i32 = 2 * (16 * RADIUS + ROOF_REACH) + 16;
    const FRAME: Duration = Duration::from_millis(5);

    /// The chunk column the roof is over: on the new ground the spawn's, whose square alone the server holds; on the
    /// old ground the origin's, where the surface lies within the followed chunks.
    fn middle() -> [i32; 2] {
        let faceted = support::shared().worldgen().is_faceted();
        if faceted { support::ground::spawn().map(|voxel| voxel >> SHIFT) } else { [0, 0] }
    }

    fn followed() -> impl Iterator<Item = ChunkPos> {
        let ([cx, cz], span) = (middle(), -RADIUS..=RADIUS);
        span.clone().flat_map(move |x| {
            let span = span.clone();
            span.clone().flat_map(move |y| span.clone().map(move |z| ChunkPos::new(cx + x, y, cz + z)))
        })
    }

    /// The columns the followed chunks are lit from: theirs and the ring around them.
    fn lit_from() -> impl Iterator<Item = ColumnPos> {
        let ([cx, cz], span) = (middle(), -RADIUS - 1..=RADIUS + 1);
        span.clone().flat_map(move |x| span.clone().map(move |z| ColumnPos::new(cx + x, cz + z)))
    }

    /// Sets the roof's layer to `block`, as many voxels a tick as the server's laying desk takes.
    fn lay_roof(server: &Server, block: u16) {
        let (first, last) = (-16 * RADIUS - ROOF_REACH, 16 * RADIUS + 15 + ROOF_REACH);
        let [cx, cz] = middle().map(|chunk| chunk << SHIFT);
        let voxels: Vec<VoxelPos> =
            (first..=last).flat_map(|x| (first..=last).map(move |z| VoxelPos::new(cx + x, ROOF_Y, cz + z))).collect();
        support::lay(server, &voxels, block);
    }

    /// Pumps until the client holds the server's heights for every column it lights from, has drawn
    /// every chunk, and is at rest, so that the light it draws is that of what it holds, with no
    /// relight left under way to count in what comes after; at `expected` when that is known
    /// beforehand. Returns that light, and how long it took since `since` was started. The step's
    /// limit counts from the call, since the edits before it are a step of their own.
    fn settled_light(
        client: &mut ScriptedClient,
        server: &Server,
        what: &str,
        since: &Stopwatch,
        expected: Option<u64>,
    ) -> (u64, Wall) {
        // Read once, together: each read waits for the sim's next tick, and the edits are all made
        // by now.
        let columns: Vec<_> = lit_from().collect();
        let truth = support::read_together(&columns, |&column| (column, server.column_state(column)));
        let guard = HangGuard::start();
        loop {
            client.view();
            let agreed = truth.iter().all(|&(column, state)| client.column_state(column) == Some(state))
                && followed().all(|pos| client.mesh_version(pos).is_some());
            let (at_rest, light) = (client.is_at_rest(), client.sky_light().0);
            if agreed && at_rest && expected.is_none_or(|expected| light == expected) {
                return (light, since.wall());
            }
            guard.check(format_args!(
                "the client to settle after {what}: it draws light {light} where {expected:?} is expected, {} the \
                 server's heights and a mesh of every chunk, and is {}at rest",
                if agreed { "holds" } else { "does not yet hold" },
                if at_rest { "" } else { "not " },
            ));
            std::thread::sleep(FRAME); // wall: pace
        }
    }

    impl World {
        pub(super) fn start(link: Link) -> Self {
            Self { server: start_server_with(TICK_HZ, link.conditions(), support::laying_desk), link }
        }

        /// A client on the world's link follows the chunks under where the server lays the roof,
        /// takes it away, and lays one voxel of it again, the client's light settling after each.
        /// Reports the rate the roof streamed at until the client settled, `<phase>.burst`, and the
        /// client's while the roof stood, `<phase>.steady`, which the measured run holds to the
        /// budgets (trials.json).
        pub(super) fn lay_and_lift(&self, checks: &mut Checks) {
            let (server, name) = (&self.server, self.link.phase());
            let mut client = ScriptedClient::start(self.link.conditions());
            client.enter(server.local_addr());
            client.begin_world(&SPEC);
            // Facets refuse a want from a client that has not looked from anywhere.
            let [cx, cz] = middle();
            client.look_from(ChunkPos::new(cx, 0, cz), MorkViewDistance::cube(RADIUS.unsigned_abs()));
            for pos in followed() {
                client.want(pos);
            }
            let (open, _) = settled_light(&mut client, server, "the open sky", &Stopwatch::start(), None);
            checks.check(name, open > 0, || "the sky does not light the surface".to_owned());

            let sent = |server: &Server| server.stats().connections[0].sent_bytes;
            let (before, started) = (sent(server), Stopwatch::start());
            lay_roof(server, support::rock());
            let edited = started.wall();
            let (roofed, took) = settled_light(&mut client, server, "the roofed sky", &started, None);
            let roof_bytes = sent(server) - before;
            checks.check(name, roofed < open, || format!("the roof leaves the surface's light {roofed} of {open}"));
            checks.check(
                name,
                client.column_state(ColumnPos::new(cx, cz)).is_some_and(|state| state != UNTOUCHED),
                || "the client does not hold the changed heights".to_owned(),
            );
            checks.check(name, client.mesh_version(ChunkPos::new(cx, 2, cz)).is_none(), || {
                "the client holds a chunk of the roof".to_owned()
            });

            // The roof stands: its columns' digests are all the server says of it now.
            // The client's player stands, sending its input each tick as a player at rest does, so
            // that what the server receives from it is what it receives from a player.
            let (steady_before, span, sent_before) = (server.stats(), Stopwatch::start(), client.inputs_sent());
            for _ in 0..STEADY_FRAMES {
                client.stand();
                client.view();
                std::thread::sleep(FRAME); // wall: pace
            }
            let (steady_after, over) = (server.stats(), span.wall());
            let steady = support::busiest(&steady_before.connections, &steady_after.connections, over);
            let sent = [(client.identity(), client.inputs_sent() - sent_before)];
            support::report_uplink(name, &steady_before, &steady_after, &sent, checks);

            // Taking the roof away lights the surface as it was.
            lay_roof(server, AIR);
            settled_light(&mut client, server, "the sky open again", &Stopwatch::start(), Some(open));

            // What one edit costs the client's workers: the column's tops found anew and the chunks
            // its light reaches meshed again.
            let jobs = |client: &mut ScriptedClient| (client.column_timing(), client.mesh_timing());
            let (columns_before, meshes_before) = jobs(&mut client);
            server.edit(VoxelPos::new(cx << SHIFT, ROOF_Y, cz << SHIFT), support::rock()).expect("the edit is allowed");
            settled_light(&mut client, server, "one voxel of roof", &Stopwatch::start(), None);
            let (columns_after, meshes_after) = jobs(&mut client);
            // Job counts only grow; the work is the run's mean cost of a job times how many one edit made.
            let (columns_made, meshes_made) = (
                columns_after.count.saturating_sub(columns_before.count),
                meshes_after.count.saturating_sub(meshes_before.count),
            );
            println!(
                "roof: one edit made {columns_made} column jobs and {meshes_made} mesh jobs, about {} us of work; over the \
             run a column job took [{}] {columns_after} and a mesh job [{}] {meshes_after}",
                columns_made * columns_after.mean_us + meshes_made * meshes_after.mean_us,
                MorkTiming::ColumnJob.clock(),
                MorkTiming::MeshJob.clock(),
            );

            let world = client.view().world;
            println!(
                "roof: {} voxels in {edited}, the client settled {took} after the first; the wire carried \
             {roof_bytes} bytes; steady {steady} with the roof standing; the client applied {} deltas, \
             fetched {} columns again, held {}",
                ROOF_EDGE * ROOF_EDGE,
                world.column_edits_applied,
                world.column_refetches,
                world.columns_held,
            );
            let stats = server.stats();
            let roof_rate = Kbit::of(roof_bytes, took);
            println!("roof: {} edits; the roof streamed at {roof_rate}; {}", stats.edits_applied, tick_busy(&stats));
            roof_rate.report(&format!("{name}.burst"));
            steady.report(&format!("{name}.steady"));
            if matches!(self.link, Link::Clean) {
                // Datagrams may be lost, reordered or evicted even on a clean link, and the server's outbox
                // drops one it has no room for, as a client's network task late under host load leaves it
                // none: a column's delta is then lost, a later one is a gap, and the client fetches the
                // column again (`Lane::outbox`). That repair is the protocol working, so how often it ran
                // is reported and judged nowhere (D-XZPKTZAKR3B25SHE); the drop count, which holds ticks and
                // digests too, proves no delivery. A client never applies more deltas than there were edits.
                let missed = stats.edits_applied.saturating_sub(world.column_edits_applied);
                report(&format!("{name}.datagrams_dropped"), stats.datagrams_dropped, "datagrams");
                report(&format!("{name}.column_refetches"), world.column_refetches, "columns");
                report(&format!("{name}.column_edits_missed"), missed, "edits");
                checks.check(name, world.column_edits_applied <= stats.edits_applied, || {
                    format!(
                        "the client applied {} deltas for {} edits",
                        world.column_edits_applied, stats.edits_applied
                    )
                });
            }
        }
    }

    /// The roof on `link` in the suite: its phase, and the tick budget over its server's run.
    fn suite(link: Link) {
        let (world, mut checks) = (World::start(link), Checks::default());
        phase(world.link.phase(), Kind::Measuring, || world.lay_and_lift(&mut checks));
        checks.tick_budget(&world.server.stop());
        checks.assert_all();
    }

    #[test]
    fn a_roof_above_the_interest_volume_darkens_the_client_below_it_and_removing_it_lights_it_again() {
        suite(Link::Clean);
    }

    #[test]
    fn the_roof_is_known_on_a_lossy_link_by_its_digests() {
        suite(Link::Lossy);
    }
}

/// The crowd (`support::world`): eight players at a short view distance join, as strangers and as
/// players the server knows, open their views at once, see the last of them leave and another join
/// among them, build about one another at every tick, gather and outlast a daylight hunt, walk
/// apart into ground no one held, and leave. The tick budget holds over the whole run.
#[test]
#[ignore = "see ope_0401"]
fn crowd() {
    let server = world::start_world_server();
    let mut checks = Checks::default();
    let mut crowd = Crowd::start(&server, world::CROWD);
    phase("join", Kind::Measuring, || crowd.join(&mut checks));
    phase("open", Kind::Measuring, || crowd.open());
    phase("join_among", Kind::Measuring, || crowd.join_last_among_the_others());
    phase("build", Kind::Measuring, || crowd.build(world::SUITE.build, &mut checks));
    // Gather and hunt while the crowd is still near spawn, before `walk` spreads them apart,
    // avoiding a second 8-player join and view opening.
    crowd.gather();
    phase("hunt", Kind::Measuring, || crowd.hunt(world::SUITE.hunt, &mut checks));
    phase("hunt_all_round", Kind::Measuring, || crowd.hunt_all_round(world::SUITE.hunt, &mut checks));
    phase("walk", Kind::Measuring, || {
        let _ = crowd.walk(world::SUITE.walk, &mut checks);
    });
    phase("leave", Kind::Measuring, || crowd.leave());
    drop(crowd);
    checks.tick_budget(&server.stop());
    checks.assert_all();
}

/// The viewer (`support::world`): one client at the client's own view distance joins to playable,
/// walks six chunks in a straight line, and draws an edit within a few frames of its arrival. The
/// tick budget holds over the whole run. Where the suite selects the measured view, 128 m by 48 m with
/// coarse steps from 48 and 96 m (`content/measured/reference-machine.ts`), the viewer follows 16 by 6 chunks with
/// steps from 6 and 12, which its pinned target is of and a shipped default of another size must not move; a run
/// that selects none, an archive's, reads the shipped view and pins nothing.
#[test]
fn viewer() {
    let server = world::start_world_server();
    let (mut checks, mut viewer) = (Checks::default(), Viewer::start());
    let (.., view_distance) = viewer.view;
    if mork_test_support::content::measured_view().as_deref() == Some("reference-machine") {
        assert_eq!(
            view_distance,
            MorkViewDistance { horizontal: 16, vertical: 6, coarse_beyond: [6, 12] },
            "the suite runs the measured view (scripts/test.sh selects it)"
        );
    }
    phase("join", Kind::Measuring, || viewer.join(&server));
    phase("walk", Kind::Measuring, || viewer.walk(&server, &mut checks, || {}));
    phase("edit_drawn", Kind::Measuring, || viewer.edit_drawn(&server, &mut checks));
    drop(viewer);
    checks.tick_budget(&server.stop());
    checks.assert_all();
}

/// The world measured: the scenarios' figures, printed for `scripts/world.sh` to report and asserting
/// nothing it measures (D-XZPKTZAKR3B25SHE). The server's figures are judged under the scenario's own
/// load, seven light players in this process and one full viewer, as the single-player server shares
/// its machine with a client (D-B55FU43Y54ZJ5EEM); the per-client figures are the viewer's alone, as
/// D-CBCY4M2MH23FPM7A states them for one client. The server seats eight, the count it is sized
/// for. The shared world's last phases are the eight players' own: standing, the hunt of one
/// hunter, hordes of thirty-two and of a hundred and twenty-eight hunters (`hunt32`, `hunt128`),
/// and standing again at the client's own view distance (`full8`), where R128 follows with the
/// 120 mobs concentrated and spread (`r128.concentrated`, `r128.spread`). The roof's phases follow on worlds of their own (`roof`), one a link, each judged as a phase
/// of the shared world is, the told wire's data limit at 256 actors (`r256`, `r256.without` with slice/told-close's
/// two changes off, and `r256.spread` evenly placed cell by cell), and L512 (`l512`, plus the unjudged four-close-groups
/// stress `l512.close`), followed by the dearest cut of the save (`checkpoint`) and the
/// two-player `rtt-100` predicted-build phase (`predict_build`), each on a world of its own. Run by
/// name: `world.sh --ignored --exact scenario::world`.
mod scenario {
    /// Returns what does not hold, as `assert!` panics with it: the searches for spawns ask the guards' conditions.
    macro_rules! ensure {
        ($holds:expr, $($why:tt)+) => {
            let holds: bool = $holds;
            if !holds {
                return Err(format!($($why)+));
            }
        };
    }

    use std::collections::HashSet;
    use std::ops::RangeInclusive;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

    use mork_core::content::{CHECKPOINT_SECONDS, ServerContent};
    use mork_core::metrics::Distribution;
    use mork_core::world::block::AIR;
    use mork_test_support::account::{self, wrapper};
    use mork_test_support::{Group, GroupNames, group_allocations, group_live_bytes, name_groups};
    use support::world::Kind::{Measuring, SetUp};
    use support::world::StopOnDrop;
    use support::world::besieged::Besieged;
    use support::world::besieged::downlink::Gathered;
    use support::world::pursuit::{Asking, Pursuers};

    use super::*;

    /// The rounds of the desk's phase, each as many edits to fresh chunks as the desk takes in a tick.
    const DESK_ROUNDS: i32 = 12;
    /// Rounds of the desk's edits, a tick each: enough that their p95 is not the worst tick alone.
    const EDIT_ROUNDS: i32 = 20;
    /// Ticks a phase needs for its tick p99 (DESIGN, sample counts); a shorter one gives its p95.
    const TICKS_FOR_A_P99: u64 = 1000;
    /// The span of an edit burst, long enough for its busiest player's rate to settle.
    const EDIT_BURST_TICKS: u64 = 300;
    /// The span of the burst on natural ground, a build a tick: a builder has not the voxels in reach for more, each
    /// being built on once.
    const NATURAL_BURST_TICKS: u64 = 60;
    /// The pace before each phase of the pursuit's edits, over the ground as it was: the window its burst's hunt is
    /// compared with.
    const BEFORE_BURST_TICKS: u64 = 150;
    /// Room for the ticks of a horde's raising and its hold, which the raising of the largest passes by far.
    const STAGE_TICKS: u32 = 10_000;

    #[test]
    #[ignore = "a measurement, run by name through scripts/world.sh"]
    fn world() {
        // Timed by a clock of its own, to hold the sums of the phases' account to.
        let whole = Stopwatch::start();
        account::begin();
        let checks = scenario();
        account::report(whole.wall());
        // The scenario is to get no longer, so what reading its floors back costs it is told.
        report("floors.read_ticks", support::floor_read_ticks(), "ticks");
        report("floors.relaid_rounds", support::floor_relaid_rounds(), "rounds");
        checks.print();
    }

    fn scenario() -> Checks {
        name_groups(GroupNames {
            sim: mork_server::threads::SIM,
            generation: mork_server::threads::GENERATION,
            network: mork_server::threads::NETWORK,
            client_network: mork_capi::state::NET_THREADS,
        });
        let alone = std::env::var(ALONE).ok();
        // Its own content, chosen before anything reads it.
        match alone.as_deref() {
            Some("b256") => support::choose_content("besieged"),
            Some("r256.besieged") => support::choose_content("besieged-downlink"),
            _ => {}
        }
        phase("run.content", Measuring, report_block);
        if let Some(alone) = alone {
            return run_alone(&alone);
        }
        // Room for the largest horde beside the players, from the first phase on, so that no
        // phase differs from the others in the table it runs in.
        let server = phase("shared.start", SetUp, || {
            world::start_world_server_for(world::HORDES.into_iter().max().expect("a horde"), STAGE_TICKS)
        });
        let mut checks = Checks::of_measured_run();
        let (mut crowd, mut viewer) =
            phase("shared.clients", SetUp, || (Crowd::start(&server, world::CROWD - 1), Viewer::start()));
        measured(&server, "join", || crowd.join(&mut checks));
        measured(&server, "open", || crowd.open());
        // Each of the crowd's connections has so far only joined and opened its view.
        world::report_join_rates("open.join.rate", &server.stats().connections);
        let stood = measured(&server, "stand", || crowd.stand(world::MEASURED.walk, &mut checks));
        let built = measured(&server, "build", || crowd.build(world::MEASURED.build, &mut checks));
        let mut network_growth = None;
        let walked = measured(&server, "walk", || network_growth = crowd.walk(world::MEASURED.walk, &mut checks));
        if let Some(growth) = network_growth {
            report("walk.network.live_bytes_growth", rise(growth), "bytes");
        }
        for (phase, ticks) in [("stand", stood), ("build", built), ("walk", walked)] {
            checks.check(phase, ticks >= TICKS_FOR_A_P99, || {
                format!("{ticks} ticks, fewer than its tick p99 needs ({TICKS_FOR_A_P99})")
            });
        }
        let fixture = phase("desk.fixture", SetUp, || lay_spawn_fixture(&server));
        let returner = phase("desk.returner", SetUp, || wall_a_player_in(&server));
        // Phases of their own, as a tick full of edits has a budget of its own and one with a spawn in it has not.
        measured(&server, "desk.edits", || desk_edits(&server, &mut checks));
        measured(&server, "desk.spawns", || desk_spawns(&server, fixture, returner, &mut checks));
        // The viewer joins last, among the others, so that none of the crowd's long phases leaves it
        // unpumped past the server's patience.
        measured(&server, "viewer.join", || {
            crowd.join_among(&mut viewer.client, viewer.view).report_viewer();
        });
        viewer.joined();
        // wall: measure
        let youngest = server.stats().connections.into_iter().min_by_key(|connection| connection.age);
        world::report_join_rates("viewer.join.rate", &[youngest.expect("the viewer's connection")]);
        measured(&server, "viewer.walk", || viewer.walk(&server, &mut checks, || crowd.frame()));
        measured(&server, "viewer.edit_drawn", || viewer.edit_drawn(&server, &mut checks));
        // The hunt comes last, with a crowd of its own: eight fresh players near the spawn, as the
        // walkers are far apart and cannot be gathered, and the phases before keep their setup. Their
        // joins are no measurement.
        phase("shared.leave", SetUp, || {
            viewer.leave();
            crowd.leave();
            drop((crowd, viewer));
        });
        let mut hunters = Crowd::start(&server, world::CROWD);
        hunters.seat("hunters");
        phase("hunters.gather", SetUp, || hunters.gather());
        phase("hunters.hands", SetUp, || hunters.empty_hands());
        let stood8 = measured(&server, "stand8", || hunters.stand_named(world::MEASURED.walk, "stand8", &mut checks));
        let hunted = measured(&server, "hunt", || hunters.hunt(world::MEASURED.hunt, &mut checks));
        let mut counted = vec![("stand8".to_owned(), stood8), ("hunt".to_owned(), hunted)];
        // Each horde is spawned through the desk, held while the crowd paces among it (a spread horde's stands), and
        // despawned, so that no mob of the world's content is in an earlier phase or the control.
        for count in world::HORDES {
            counted.push(hunt_horde(&server, &mut hunters, count, &mut checks));
        }
        phase("hunters.leave", SetUp, || {
            hunters.leave();
            drop(hunters);
        });
        // The crowd's reduced view stays the control, set up as it is: here all eight stand gathered,
        // their hands empty, at the client's own view distance, and the busiest is read once their
        // views are drawn and the server holds the ground.
        let mut full = Crowd::start_full_view(&server, world::CROWD);
        full.seat("full8");
        phase("full8.gather", SetUp, || full.gather());
        phase("full8.hands", SetUp, || full.empty_hands());
        let stood_full = measured(&server, "full8", || full.stand_named(world::MEASURED.walk, "full8", &mut checks));
        counted.push(("full8".to_owned(), stood_full));
        // R128, the replication workload of the horde: 120 mobs and the eight at the full view, once
        // spread through the interest, where the mobs stroll, while the crowd still stands where it
        // gathered, and then concentrated within the sim's reach, where the crowd paces, each raised
        // through the desk, held and dispersed as the hordes above are.
        for (name, layout) in [("r128.spread", world::Layout::Spread), ("r128.concentrated", world::Layout::Reached)] {
            let mut horde = phase(&format!("{name}.raise"), Measuring, || full.raise_horde(world::R128_MOBS, layout));
            let held = measured(&server, name, || full.hold_horde(&mut horde, world::MEASURED.hunt, name, &mut checks));
            phase(&format!("{name}.disperse"), Measuring, || full.disperse_horde(horde, name));
            counted.push((name.to_owned(), held));
        }
        phase("full8.leave", SetUp, || {
            full.leave();
            drop(full);
        });
        edit_bursts(&server, &mut checks);
        for (phase, ticks) in counted {
            checks.check(&phase, ticks >= TICKS_FOR_A_P99, || {
                format!("{ticks} ticks, fewer than its tick p99 needs ({TICKS_FOR_A_P99})")
            });
        }
        let stats = phase("shared.stop", Measuring, || server.stop());
        ticks("run", &ServerStats::default(), &stats);
        lifetime(&stats);
        own_worlds(&mut checks);
        checks
    }

    /// The phases on worlds of their own, which come after the shared one.
    fn own_worlds(checks: &mut Checks) {
        // The roof's worlds come after the shared one, so that no phase shares the machine with
        // another server.
        for link in roof::Link::ALL {
            let roof = phase(&format!("{}.start", link.phase()), SetUp, || roof::World::start(link));
            measured(&roof.server, roof.link.phase(), || roof.lay_and_lift(checks));
            phase(&format!("{}.stop", link.phase()), SetUp, || roof.server.stop());
        }
        wrapper("p256", || pursuit(checks));
        data_limit(checks);
        l512(checks);
        checkpoint(checks);
        predict_build(checks);
    }

    /// The phase `hunt<count>`: a concentrated horde of `count` raised about `hunters`, held and dispersed; its
    /// name and the ticks its figures are of.
    fn hunt_horde(server: &Server, hunters: &mut Crowd<'_>, count: usize, checks: &mut Checks) -> (String, u64) {
        let name = format!("hunt{count}");
        // Kept from before the raising, where hunters that navigate get their first routes.
        server.record_stages();
        let mut horde =
            phase(&format!("{name}.raise"), Measuring, || hunters.raise_horde(count, world::Layout::Concentrated));
        let (held, over) = measured_over(server, &name, || {
            hunters.hold_horde(&mut horde, world::MEASURED.hunt, &name, checks);
        });
        phase(&format!("{name}.judge"), Measuring, || {
            let log = server.take_stages().expect("kept");
            world::report_stages(&name, &log, over, held, checks);
        });
        phase(&format!("{name}.disperse"), Measuring, || hunters.disperse_horde(horde, &name));
        (name, held)
    }

    /// Names one group of phases for `world` to run alone, to look into it without the half hour before it: `p256`,
    /// `r256` for the data limit's worlds, `r256.spread` among them, or `l512` with `l512.close`; `hordes` for the
    /// hordes gate on the base content; or `b256` or `r256.besieged`, which only such a run takes, each on
    /// content of its own, which a process has one of. Such a run is no measurement of the scenario.
    const ALONE: &str = "MORK_WORLD_ALONE";

    fn run_alone(group: &str) -> Checks {
        let mut checks = Checks::of_measured_run();
        match group {
            "p256" => wrapper("p256", || pursuit(&mut checks)),
            "r256" => data_limit(&mut checks),
            "l512" => l512(&mut checks),
            "b256" => besieged(&mut checks),
            "r256.besieged" => besieged_downlink(&mut checks),
            "hordes" => world::hordes::run(&mut checks),
            other => panic!("{ALONE} names no group of phases: {other}"),
        }
        checks
    }

    /// The edit bursts of the eight players and the desk, gathered and then spread. They come after the horde's, so
    /// that no phase stands in what they edit, and with a crowd of their own: one that paced among the horde may stand
    /// in a hole `build` dug, too deep to jump out of and gather.
    fn edit_bursts(server: &Server, checks: &mut Checks) {
        let mut full = Crowd::start_full_view(server, world::CROWD);
        full.seat("edits");
        phase("edits.gather", SetUp, || full.gather());
        // The ground about the crowd is what earlier phases dug, and the new one leaves a builder too few voxels.
        phase("edits.floors", SetUp, || full.level_gathered_dug());
        for burst in [world::Burst::Gathered, world::Burst::Spread] {
            let name = burst.name();
            let edits = world::EditBurst { name, burst, desk: true, horde: None, laid: true, natural: false };
            let mut holes = None;
            measured(server, name, || holes = Some(full.edit_burst(&edits, EDIT_BURST_TICKS, checks)));
            phase(&format!("{name}.refill"), SetUp, || full.refill(holes.expect("the burst ran")));
        }
        phase("edits.leave", SetUp, || full.leave());
    }

    /// B256, bashing's tick (`support::world::besieged`), on a server of its own: `b256.siege`, judged as every
    /// phase of the tick is, and by each of its fifths.
    fn besieged(checks: &mut Checks) {
        let server = phase("b256.start", SetUp, || world::pursuit::start_server(STAGE_TICKS));
        let mut siege = wrapper("b256.raise", || Besieged::raise(&server));
        let volume = usize::try_from(roof::ROOF_EDGE * roof::ROOF_EDGE).expect("the roof's volume");
        let name = "b256.siege";
        // One recording over all that is reported, so that no tick of it is in none.
        let log = world::pursuit::recorded(&server, name, checks, || {
            measured(&server, name, || siege.besiege(volume, world::MEASURED.hunt));
        });
        phase("b256.judge", Measuring, || siege.report(&log, volume, checks));
        phase("b256.leave", SetUp, || drop(siege));
        phase("b256.stop", SetUp, || server.stop());
    }

    /// R256 besieging, the downlink (`support::world::besieged::downlink`), on a server of its own.
    fn besieged_downlink(checks: &mut Checks) {
        let server = phase("r256.besieged.start", SetUp, || world::pursuit::start_server(STAGE_TICKS));
        let mut siege = wrapper("r256.besieged.raise", || Gathered::raise(&server));
        let name = "r256.besieged";
        let log = world::pursuit::recorded(&server, name, checks, || {
            phase(name, Measuring, || siege.besiege(world::MEASURED.hunt));
        });
        phase("r256.besieged.judge", Measuring, || siege.report(&log, checks));
        phase("r256.besieged.leave", SetUp, || drop(siege));
        phase("r256.besieged.stop", SetUp, || server.stop());
    }

    /// P256, the horde milestone's pursuit (`support::world::pursuit`), on a server of its own: `p256.burst`, the
    /// roof's volume of edits laid as walls in the hunters' way, queued ahead at the laying desk's cap, is judged
    /// as every phase of the tick is. `p256.control` asks the same as the roof is laid, a thread for each request in
    /// flight, and `p256.every_tick` edits in every tick: their figures are reported and not judged.
    fn pursuit(checks: &mut Checks) {
        let server = phase("p256.start", SetUp, || world::pursuit::start_server(STAGE_TICKS));
        let mut pursuers = wrapper("p256.raise", || Pursuers::raise(&server));
        let volume = usize::try_from(roof::ROOF_EDGE * roof::ROOF_EDGE).expect("the roof's volume");
        for (name, asking) in
            [("p256.burst", Asking::Queued), ("p256.control", Asking::Together), ("p256.every_tick", Asking::EveryTick)]
        {
            phase(&format!("{name}.check"), Measuring, || pursuers.check_placement(name, checks));
            let mut asked = None;
            // One log from the pace on, so that no tick up to the first edit is in none.
            let log = world::pursuit::recorded(&server, name, checks, || {
                // Part of the hunt's figures, so measuring though it lies outside the burst's phase.
                phase(&format!("{name}.pace"), Measuring, || pursuers.pace(BEFORE_BURST_TICKS));
                let voxels = phase(&format!("{name}.walls"), Measuring, || pursuers.walls(volume));
                let before = server.stats();
                let mut edit = || pursuers.edit(asking, &voxels, world::MEASURED.hunt);
                if asking == Asking::Queued {
                    measured(&server, name, edit);
                } else {
                    phase(name, Measuring, &mut edit);
                }
                asked = Some((voxels, before));
            });
            let (voxels, before) = asked.expect("the run lays the walls");
            phase(&format!("{name}.judge"), Measuring, || {
                checks.check(name, voxels.len() == volume, || format!("{} voxels of walls for {volume}", voxels.len()));
                pursuers.report(name, asking, &voxels, &before, &log, checks);
                world::pursuit::check_hunt(name, asking, &voxels, &log, pursuers.centres(), checks);
                pursuers.check_placement(name, checks);
            });
            phase(&format!("{name}.lift"), SetUp, || pursuers.lift(&voxels));
        }
        phase("p256.leave", SetUp, || drop(pursuers));
        phase("p256.stop", SetUp, || server.stop());
    }

    /// The mobs of the data limit: with the crowd's eight players, 256 actors in every client's interest.
    const R256_MOBS: usize = 248;

    /// The spawn of `r256.spread` on faceted ground, at the set's seed: found by `search_the_r256_spread_spawn` and
    /// held by `r256_spread_spawn_has_ground_in_every_cell`.
    const R256_SPREAD_SPAWN: [i32; 2] = [-705, 331];

    /// The spawn of `l512` and `l512.close` on faceted ground, at the set's seed: found by `search_the_l512_spawn`
    /// and held by `l512_spawn_holds_every_site_in_interest` and `l512_close_centres_stay_within_beside_players`.
    const L512_SPAWN: [i32; 2] = [-705, 331];

    /// A terrain seed and a spawn on it, for `r256.spread` and for `l512` on block ground, where the faceted places
    /// are too rough for the crowd to gather; found on that ground's generator and held by the `_on_blocks` guards.
    const R256_SPREAD_ON_BLOCKS: (u64, [i32; 2]) = (1_692, [0, -256]);
    const L512_ON_BLOCKS: (u64, [i32; 2]) = (117_879_616, [0, 0]);

    /// Spawns the players at `faceted` on faceted ground, else at the seed and spawn of `blocks`.
    fn place_on_the_ground(content: &mut ServerContent, faceted: [i32; 2], (seed, spawn): (u64, [i32; 2])) {
        let spawn = if support::shared().worldgen().is_faceted() {
            faceted
        } else {
            content.world.terrain_seed = seed;
            spawn
        };
        [content.players.spawn_x, content.players.spawn_z] = spawn;
    }
    /// The ticks `l512` and `l512.close` run before their figures are taken, and the ticks those are of.
    const L512_WARM_UP_TICKS: u64 = 300;
    const L512_MEASURED_TICKS: u64 = 1000;

    /// The data limit of 256 actors (D-CBCY4M2MH23FPM7A), on servers of their own as the roof's worlds are: the crowd
    /// standing at the full view among 248 mobs that hunt it, placed where the sim steps them as `r128.concentrated`'s
    /// are. `r256` runs the content's told wire, and its busiest connection is held to the steady downlink's limit;
    /// `r256.without` drops the near players' rank and the close repeats (keeping hunters' rank), and its figure
    /// stands beside it;
    /// `r256.spread` runs 248 mobs placed evenly cell by cell through player A's interest on its own server and is
    /// held to the same steady downlink limit. No tick figure is taken: the tick's budget is set for 128.
    fn data_limit(checks: &mut Checks) {
        for (name, changed) in [("r256", true), ("r256.without", false)] {
            with_gathered_crowd(name, changed, |crowd| {
                // Level ground, so that the bursts' builders have some in reach wherever the gathering left them.
                phase(&format!("{name}.floors"), SetUp, || crowd.level_gathered());
                let mut horde =
                    phase(&format!("{name}.raise"), Measuring, || crowd.raise_horde(R256_MOBS, world::Layout::Stood));
                phase(&format!("{name}.check"), Measuring, || crowd.check_concentrated_placement(&horde, name, checks));
                phase(name, Measuring, || crowd.hold_horde(&mut horde, world::MEASURED.hunt, name, checks));
                // The edit bursts beside the 256, on the content's told wire: the eight players building, then with
                // the desk at its cap too, its columns gathered and then spread. No tick figure is taken.
                if changed {
                    for (burst_name, burst, desk) in [
                        ("r256.edits.gathered", world::Burst::Gathered, false),
                        ("r256.edits.desk.gathered", world::Burst::Gathered, true),
                        ("r256.edits.desk.spread", world::Burst::Spread, true),
                    ] {
                        let edits = world::EditBurst {
                            name: burst_name,
                            burst,
                            desk,
                            horde: Some(&horde),
                            laid: true,
                            natural: false,
                        };
                        if desk {
                            // The burst before dug out what the players have in reach.
                            phase(&format!("{burst_name}.floors"), SetUp, || crowd.relay_floors());
                        }
                        let holes = phase(burst_name, Measuring, || crowd.edit_burst(&edits, EDIT_BURST_TICKS, checks));
                        phase(&format!("{burst_name}.refill"), SetUp, || crowd.refill(holes));
                    }
                }
                phase(&format!("{name}.disperse"), Measuring, || crowd.disperse_horde(horde, name));
            });
        }
        // The players' builds on natural ground, the players apart as below and the horde about them, for players build
        // there and each such build changes several voxels. On a world of its own, where nothing is laid or dug.
        with_gathered_crowd("r256.natural", true, |crowd| {
            phase("r256.natural.scatter", SetUp, || crowd.scatter());
            let horde =
                phase("r256.natural.raise", Measuring, || crowd.raise_horde(R256_MOBS, world::Layout::StoodApart));
            phase("r256.natural.settle", Measuring, || {
                crowd.stand_named(APART_SETTLE_TICKS, "r256.natural", checks);
            });
            let edits = world::EditBurst {
                name: "r256.edits.natural",
                burst: world::Burst::Spread,
                desk: false,
                horde: Some(&horde),
                laid: false,
                natural: true,
            };
            let _ = phase("r256.edits.natural", Measuring, || crowd.edit_burst(&edits, NATURAL_BURST_TICKS, checks));
            phase("r256.natural.disperse", Measuring, || crowd.disperse_horde(horde, "r256.natural"));
        });
        // The players' builds alone spread: the players standing apart, each in a chunk of its own, on ground none
        // has dug, and the horde raised about them there. It stands there unjudged, for no hunter need see a player
        // over the ground between.
        with_gathered_crowd("r256.apart", true, |crowd| {
            phase("r256.apart.scatter", SetUp, || crowd.scatter());
            phase("r256.apart.floors", SetUp, || crowd.level_apart());
            let horde =
                phase("r256.apart.raise", Measuring, || crowd.raise_horde(R256_MOBS, world::Layout::StoodApart));
            phase("r256.apart.settle", Measuring, || crowd.stand_named(APART_SETTLE_TICKS, "r256.apart", checks));
            let edits = world::EditBurst {
                name: "r256.edits.spread",
                burst: world::Burst::Spread,
                desk: false,
                horde: Some(&horde),
                laid: true,
                natural: false,
            };
            let holes = phase("r256.edits.spread", Measuring, || crowd.edit_burst(&edits, EDIT_BURST_TICKS, checks));
            phase("r256.edits.spread.refill", SetUp, || crowd.refill(holes));
            phase("r256.apart.disperse", Measuring, || crowd.disperse_horde(horde, "r256.apart"));
        });
        // R256 spread: 248 hunters placed evenly cell by cell through player A's interest on its own server.
        let spread_total = Stopwatch::start();
        let server = phase("r256.spread.start", SetUp, || {
            world::start_world_server_over(R256_MOBS, STAGE_TICKS, |mut content| {
                place_on_the_ground(&mut content, R256_SPREAD_SPAWN, R256_SPREAD_ON_BLOCKS);
                content
            })
        });
        let mut crowd = Crowd::start_full_view(&server, world::CROWD);
        crowd.seat("r256.spread");
        phase("r256.spread.gather", SetUp, || crowd.gather());
        phase("r256.spread.hands", SetUp, || crowd.empty_hands());
        let mut horde =
            phase("r256.spread.raise", Measuring, || crowd.raise_horde(R256_MOBS, world::Layout::SpreadEven));
        phase("r256.spread.check", Measuring, || crowd.check_spread_evenness(&horde, "r256.spread", checks));
        phase("r256.spread", Measuring, || {
            crowd.hold_horde(&mut horde, world::MEASURED.hunt, "r256.spread", checks);
        });
        phase("r256.spread.disperse", Measuring, || crowd.disperse_horde(horde, "r256.spread"));
        phase("r256.spread.leave", SetUp, || {
            crowd.leave();
            drop(crowd);
        });
        phase("r256.spread.stop", SetUp, || server.stop());
        println!("r256.spread: whole phase took {}", spread_total.wall());
    }

    /// The ticks a horde raised about players standing apart stands before the burst beside it: every client is then
    /// told of each of its mobs.
    const APART_SETTLE_TICKS: u64 = 150;

    /// Runs `run` with the data limit's crowd gathered and empty handed, on a server of its own with room for the
    /// limit's mobs; without `changed` the told wire drops the near players' rank and the close repeats (hunters
    /// keep their rank). `group` names the phases that bring it there and take it down.
    fn with_gathered_crowd(group: &str, changed: bool, run: impl FnOnce(&mut Crowd<'_>)) {
        let server = phase(&format!("{group}.start"), SetUp, || {
            world::start_world_server_over(R256_MOBS, STAGE_TICKS, |mut content| {
                if !changed {
                    content.world.told.close_hunter_m = 0;
                    content.world.told.near_player_m = 0;
                }
                content
            })
        });
        let mut crowd = Crowd::start_full_view(&server, world::CROWD);
        crowd.seat(group);
        phase(&format!("{group}.gather"), SetUp, || crowd.gather());
        phase(&format!("{group}.hands"), SetUp, || crowd.empty_hands());
        run(&mut crowd);
        phase(&format!("{group}.leave"), SetUp, || {
            crowd.leave();
            drop(crowd);
        });
        phase(&format!("{group}.stop"), SetUp, || server.stop());
    }

    /// L512, on a world of its own: 504 mobs and eight players at four sites 200 m apart, of which each client's
    /// interest holds its own site's 126 mobs and two players (`l512`), beside 16 travelling hidden herds of 128
    /// (2,048 folded members) on the ±2,000 m perimeter. The players pace, the mobs hunt as they will, and the
    /// figures are the 1,000 ticks' after a warm-up of 300: the reduced tier's stage beside the others
    /// (`l512.reduced.p99`), with its turns, reads, metres and longest wait.
    ///
    /// Once `l512`'s hunters are dispersed, the four-close-groups stress (`l512.close`) runs on the same server:
    /// 126 hunters raised within the sim's reach of each site's two players, reported beside the others and never
    /// judged (no `.ticks` or `.tick.cpu.*` figure and a discarded `Checks`).
    fn l512(checks: &mut Checks) {
        let (_, herd_kind_key) = support::herding_kind();
        let herd_table = support::shared().actors().herd_table().with_rest(1.0, 1.0);
        let overrides =
            support::StagedOverrides { herd_table: Some(herd_table), ..support::StagedOverrides::default() };
        let server = phase("l512.start", SetUp, || {
            world::start_world_server_custom(4 * world::SITE_HUNTERS, STAGE_TICKS, overrides, |mut content| {
                place_on_the_ground(&mut content, L512_SPAWN, L512_ON_BLOCKS);
                world::hordes::seed_fixed_herds(
                    &mut content,
                    "l512",
                    &herd_kind_key,
                    world::hordes::L512_HERD_SIZE,
                    &world::hordes::L512_HERD_PLACES,
                );
                content
            })
        });
        let herds_start = server.stats().herds;
        let mut crowd = Crowd::start(&server, world::CROWD);
        crowd.seat("l512");
        phase("l512.hands", SetUp, || crowd.empty_hands());
        let mut sites = crowd.raise_sites();
        phase("l512.check", Measuring, || crowd.check_sites_placement(&sites, "l512", checks));
        // Its figures are reported, and judged nowhere.
        phase("l512.warm_up", Measuring, || {
            crowd.hold_sites(&mut sites, L512_WARM_UP_TICKS, "l512.warm_up", &mut Checks::default());
        });
        let herds_before = phase("l512.sync", Measuring, || {
            world::pump_current(&server, &mut crowd.players);
            let herds = server.stats().herds;
            server.record_stages();
            herds
        });
        let (held, over) = measured_over(&server, "l512", || {
            crowd.hold_sites(&mut sites, L512_MEASURED_TICKS, "l512", checks);
        });
        phase("l512.judge", Measuring, || {
            let herds_after = server.stats().herds;
            let log = server.take_stages().expect("kept");
            let measured_ticks: Vec<&mork_server::stages::TickStages> =
                log.ticks().iter().filter(|tick| over.contains(&tick.tick)).collect();
            world::report_stages("l512", &log, over, held, checks);
            world::hordes::judge_idle_herds(
                "l512",
                &measured_ticks,
                world::hordes::tick_budget(),
                world::hordes::HERDS_IDLE_P99_LIMIT,
                checks,
            );
            check_l512_hidden_herds(herds_start, herds_before, herds_after, checks);
        });

        // Four close groups (`l512.close`), unjudged: disperse `l512`'s hunters and wait out their expiry hold,
        // then raise 126 close hunters at each site on the same server. Everything after `l512`'s own figures
        // runs under one `catch_unwind` (taking ownership of `crowd` and `sites` so unwinding drops every client
        // cleanly before `server.stop()`), so a panic here prints one line and never loses a judged run.
        let close = catch_l512_close(std::panic::AssertUnwindSafe(|| l512_close(&server, crowd, sites)));
        if let Err(why) = close {
            let one_line = why.lines().map(str::trim).filter(|line| !line.is_empty()).collect::<Vec<_>>().join("; ");
            println!("l512.close gave no figures: {one_line}");
        }
        phase("l512.stop", SetUp, || server.stop());
    }

    /// `l512.close` on `l512`'s server, from its crowd and the sites its hunters were raised at.
    fn l512_close(server: &Server, mut crowd: Crowd<'_>, sites: world::Sites) {
        let centres = phase("l512.close.level", SetUp, || {
            world::level_close_centres(&support::ground::here(server.terrain_seed()), sites.centres())
        });
        let mut close = wrapper("l512.close.raise", || {
            phase("l512.close.disperse", SetUp, || crowd.disperse_sites(sites));
            crowd.raise_sites_close(centres)
        });
        phase("l512.close.warm_up", Measuring, || {
            crowd.hold_sites(&mut close, L512_WARM_UP_TICKS, "l512.close.warm_up", &mut Checks::default());
        });
        phase("l512.close.sync", Measuring, || {
            world::pump_current(server, &mut crowd.players);
            server.record_stages();
        });
        let before = server.stats().last_tick();
        phase("l512.close", Measuring, || {
            crowd.hold_sites(&mut close, L512_MEASURED_TICKS, "l512.close", &mut Checks::default());
        });
        let after = server.stats().last_tick();
        phase("l512.close.judge", Measuring, || {
            let log = server.take_stages().expect("kept");
            world::report_unjudged_times("l512.close", &log, before + 1..=after);
        });
        phase("l512.close.leave", SetUp, || {
            crowd.leave();
            drop(crowd);
        });
    }

    /// Reports and checks the hidden travelling herds seeded on L512's perimeter.
    fn check_l512_hidden_herds(
        herds_start: mork_server::stats::HerdStats,
        herds_before: mork_server::stats::HerdStats,
        herds_after: mork_server::stats::HerdStats,
        checks: &mut Checks,
    ) {
        report("l512.herds.folded_start", herds_start.folded, "members");
        report("l512.herds.folded_end", herds_after.folded, "members");
        report("l512.herds.unfolded", herds_after.unfolded, "members");
        report("l512.herds.travelling", herds_after.travelling, "herds");
        let expected_herds = u32::try_from(world::hordes::L512_HIDDEN_HERDS).expect("herd count fits u32");
        let expected_folded = world::hordes::L512_HIDDEN_TOTAL;
        checks.check("l512", herds_start.herds == expected_herds && herds_after.herds == expected_herds, || {
            format!(
                "expected {expected_herds} hidden herds throughout, got {} at start and {} at end",
                herds_start.herds, herds_after.herds
            )
        });
        checks.check(
            "l512",
            herds_start.folded == expected_folded
                && herds_before.folded == expected_folded
                && herds_after.folded == expected_folded,
            || {
                format!(
                    "expected {expected_folded} folded members throughout, got start {}, before {}, after {}",
                    herds_start.folded, herds_before.folded, herds_after.folded
                )
            },
        );
        checks.check(
            "l512",
            herds_after.unfolded == 0 && herds_after.folds.total() == 0 && herds_after.live == 0,
            || {
                let (unfolded, folds, live) = (herds_after.unfolded, herds_after.folds.total(), herds_after.live);
                format!(
                    "hidden herds must stay folded with no live herded mobs: \
                     unfolded {unfolded}, folds {folds}, live {live}"
                )
            },
        );
        checks.check("l512", herds_before.travelling > 0 || herds_before.trips_completed > 0, || {
            format!(
                "hidden herds were not travelling before the measured window (travelling {}, trips {})",
                herds_before.travelling, herds_before.trips_completed
            )
        });
        checks.check("l512", herds_after.travelling > 0 || herds_after.trips_completed > 0, || {
            format!(
                "hidden herds were not travelling after the measured window (travelling {}, trips {})",
                herds_after.travelling, herds_after.trips_completed
            )
        });
    }

    thread_local! {
        /// True on the thread executing `l512.close` inside `catch_l512_close`, so `mork_core::panic_hook`'s
        /// abort-on-panic hook lets that thread unwind into `catch_unwind` while keeping abort-on-panic active on
        /// every server and client worker thread.
        static UNWIND_CLOSE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    /// Runs `run` under `std::panic::catch_unwind`, temporarily letting panics on the calling thread unwind past
    /// `mork_core::panic_hook`'s abort hook while delegating every other thread's panic to the installed hook.
    fn catch_l512_close(run: impl FnOnce() + std::panic::UnwindSafe) -> Result<(), String> {
        type PanicHook = dyn Fn(&std::panic::PanicHookInfo<'_>) + Sync + Send + 'static;
        struct HookGuard {
            previous: Option<std::sync::Arc<PanicHook>>,
        }
        impl Drop for HookGuard {
            fn drop(&mut self) {
                UNWIND_CLOSE.with(|flag| flag.set(false));
                if let Some(previous) = self.previous.take() {
                    std::panic::set_hook(Box::new(move |info| previous(info)));
                }
            }
        }
        let previous: std::sync::Arc<PanicHook> = std::sync::Arc::from(std::panic::take_hook());
        let fallback = std::sync::Arc::clone(&previous);
        std::panic::set_hook(Box::new(move |info| {
            if !UNWIND_CLOSE.with(std::cell::Cell::get) {
                fallback(info);
            }
        }));
        UNWIND_CLOSE.with(|flag| flag.set(true));
        let _guard = HookGuard { previous: Some(previous) };
        std::panic::catch_unwind(run).map_err(|payload| {
            if let Some(text) = payload.downcast_ref::<&str>() {
                (*text).to_owned()
            } else if let Some(text) = payload.downcast_ref::<String>() {
                text.clone()
            } else {
                "non-string panic".to_owned()
            }
        })
    }

    /// The shortest period content allows a periodic cut: the phase waits for its first cut, so the
    /// shortest period saves the most of the run, and the fill (about 1.4 s on the reference machine)
    /// has a margin of about seven times to beat it.
    const CHECKPOINT_S: u32 = *CHECKPOINT_SECONDS.start();

    /// The dearest cut (DESIGN, A cut the writer owns), on a server of its own as the roof's worlds
    /// are, so that no earlier cut has taken the marks of the edits the shared world made: the desk
    /// edits a fresh chunk into every slot of the store before the first period is due, so the
    /// first periodic cut copies every slot and writes the whole store. The phase ends when the sim
    /// has collected that cut. Its figures are the cut's and the sim's own, over the phase; the sim's
    /// tick budgets judge the phase as they judge every other, and the capture, which runs after a
    /// tick is recorded, is judged by its own figures and the lateness of the ticks after it.
    fn checkpoint(checks: &mut Checks) {
        let mut chunks = 0;
        let server = phase("checkpoint.start", SetUp, || {
            let server = start_server_with(TICK_HZ, None, |mut content| {
                content.world.checkpoint_s = CHECKPOINT_S;
                chunks = content.world.max_edited_chunks;
                content
            });
            // The sim's own start (it launches the writer) is not the phase's to count.
            wait_for("the sim's first tick", || server.stats(), |stats| stats.ticks > 0);
            server
        });
        let (allocations, live) = (group_allocations(Group::Sim), group_live_bytes(Group::Sim));
        let (rock, before) = (support::rock(), server.stats());
        measured(&server, "checkpoint", || {
            // Above the terrain, so that every edit changes its chunk and takes a slot of its own.
            let voxels: Vec<_> = (0..i32::try_from(chunks).expect("a few chunks"))
                .map(|n| {
                    let [x, z] = in_the_spawn_square((n % FRESH_ROW) << SHIFT, (n / FRESH_ROW) << SHIFT);
                    VoxelPos::new(x, mork_core::world::coords::MAX_Y - 1, z)
                })
                .collect();
            let fill = Instant::now(); // wall: measure
            support::fill(&server, &voxels, rock);
            // wall: measure
            report("checkpoint.fill", fill.elapsed().as_secs_f64(), "s");
            let changed = world::edits_between(&before, &server.stats(), EditCause::Desk);
            report("checkpoint.desk_voxels", changed, "voxels");
            checks.check("checkpoint", changed == voxels.len() as u64, || {
                format!("the desk asked for {} edits and {changed} voxels changed", voxels.len())
            });
            checks.check("checkpoint", server.stats().checkpoint_refreshed == 0, || {
                "the store was not filled before the first period was due".into()
            });
            // The age is taken as the sim collects the cut's result, which it then confirms; the
            // startup cut, before the scheduler, takes none.
            wait_for(
                "the first periodic cut to reach the sim",
                || server.stats(),
                |stats| stats.checkpoint_age.count() >= 1,
            );
        });
        let after = server.stats();
        cuts("checkpoint", &after);
        // wall: measure
        report("checkpoint.tick.lateness.max", after.lateness.since(&before.lateness).max().as_micros(), "us");
        report("checkpoint.sim.allocations", group_allocations(Group::Sim) - allocations, "allocations");
        report("checkpoint.sim.live_bytes_growth", rise(group_live_bytes(Group::Sim) - live), "bytes");
        checks.check("checkpoint", after.checkpoint_refreshed_max == u64::from(chunks), || {
            format!("the first cut copied {} slots of {chunks}", after.checkpoint_refreshed_max)
        });
        checks.check("checkpoint", after.checkpoint_failures == 0, || "a cut failed".into());
        phase("checkpoint.stop", SetUp, || server.stop());
    }

    /// The owner's `prediction-latency: rtt-100` impairment: 50 ms latency and 2% loss per sending end.
    const RTT_100_LATENCY: Duration = Duration::from_millis(50);
    const RTT_100_LOSS: f64 = 0.02;
    const RTT_100_SEEDS: [u64; 3] = [1, 2, 3];
    /// Ticks in the `predict_build` timed window (5 s at 30 Hz), enough for dozens of predicted builds
    /// and `Builds` datagrams from both players without bloating `scenario-world`.
    const PREDICT_BUILD_TICKS: u64 = 150;
    /// Beat in ticks between builds per player in `predict_build`.
    const PREDICT_BUILD_EVERY: u64 = 9;
    /// Pitch below level (turns) for `predict_build`, matching `dig.c`'s scripted builder.
    const PREDICT_BUILD_PITCH_RAD: f32 = -0.1 * std::f32::consts::TAU;
    /// Horizontal spawn spacing (voxels) for `predict_build`: both players share one `cube(1)` view
    /// while aiming away keeps each target outside the other's grown occupancy box.
    const PREDICT_BUILD_SPAWN_SPACING: i32 = 12;

    /// Session spec for `predict_build`: client content's prediction capacities narrowed to the
    /// 1-chunk arena bounds.
    fn predict_build_spec() -> MorkSessionSpec {
        MorkSessionSpec {
            resident_chunks: 27,
            spare_slots: 8,
            columns: 25,
            mesh_pages: 1024,
            ..support::client_view_distance().0
        }
    }

    fn rtt_100_end(seed: u64) -> LinkConditions {
        LinkConditions::new(RTT_100_LATENCY, RTT_100_LOSS, seed).expect("rtt-100 link is valid")
    }

    /// Checks the `predict_build` timed window: rejects any run where either player predicted no
    /// build, ran no overlay job, or had no build outcome land, or where the server applied no
    /// edits or sent no `Builds` datagram bytes.
    fn check_predict_build_window(
        checks: &mut Checks,
        deltas: &[mork_core::predict::MorkBuildCounts; 2],
        builds_bytes: u64,
        edits_applied: u64,
    ) {
        for (seat, delta) in deltas.iter().enumerate() {
            checks.check("predict_build", delta.judged_landed > 0, || {
                format!("seat {seat} predicted no build in the timed window (sent {})", delta.sent)
            });
            checks.check("predict_build", delta.overlay_jobs > 0, || {
                format!("seat {seat} ran no overlay job in the timed window")
            });
            checks.check("predict_build", delta.outcomes_landed > 0, || {
                format!("seat {seat} had no build outcome land in the timed window (sent {})", delta.sent)
            });
        }
        checks
            .check("predict_build", edits_applied > 0, || "the server applied no edits in the timed window".to_owned());
        checks.check("predict_build", builds_bytes > 0, || {
            "no Builds datagram bytes were sent in the timed window".to_owned()
        });
    }

    /// Connects both `rtt-100` builders, levels a flat floor around them, opens their views and warms
    /// them up until both are grounded, applying inputs, and at rest, then clears their prediction
    /// counts.
    fn open_predict_build_clients(server: &Server) -> [ScriptedClient; 2] {
        use mork_core::movement::MoveInput;

        let mut c0 = ScriptedClient::start(Some(rtt_100_end(RTT_100_SEEDS[1])));
        c0.enter(server.local_addr());
        let s0 = c0.stepping();
        let [x0, y0, z0] = s0.position.voxel();
        let floor_y = y0 - 1;
        // Level a flat arena covering both seats and their reach before seat 1 joins so both spawn
        // on the same floor (L-K4KMHLRHVYSYNFWS: terrain near spawn is sloped).
        support::lay_level(server, x0 - 12..=x0 + PREDICT_BUILD_SPAWN_SPACING + 12, z0 - 12..=z0 + 12, floor_y, 24);
        let mut c1 = ScriptedClient::start(Some(rtt_100_end(RTT_100_SEEDS[2])));
        c1.enter(server.local_addr());
        let s1 = c1.stepping();
        let mut clients = [c0, c1];
        let standings = [s0, s1];
        let spec = predict_build_spec();
        let view_dist = MorkViewDistance::cube(1);
        for (client, standing) in clients.iter_mut().zip(&standings) {
            let [cx, cy, cz] = standing.position.chunk;
            client.begin_world(&spec);
            client.look_from(ChunkPos::new(cx, cy, cz), view_dist);
        }
        let [c0, c1] = &mut clients;
        let mut guard = HangGuard::start();
        loop {
            let drawn = |v: &mork_capi::state::MorkView| {
                v.world.view_distance_chunks > 0 && world::is_drawn(&v.world) && v.player.tick > 0
            };
            let (ready0, meshed0, pumps0) = {
                let v0 = c0.view();
                (drawn(v0), v0.world.view_distance_meshed, v0.pumps)
            };
            let (ready1, meshed1, pumps1) = {
                let v1 = c1.view();
                (drawn(v1), v1.world.view_distance_meshed, v1.pumps)
            };
            if ready0 && ready1 && c0.is_at_rest() && c1.is_at_rest() && server.stats().residency_settled {
                break;
            }
            guard.saw((u64::from(meshed0 + meshed1), pumps0 + pumps1));
            guard.check("predict_build chunks to be drawn, at rest, and residency settled");
            std::thread::sleep(Duration::from_millis(2)); // wall: pace
        }
        let start_seqs = [c0.view().player.applied_seq, c1.view().player.applied_seq];
        let mut guard = HangGuard::start();
        loop {
            let _ = c0.play(MoveInput::default());
            let _ = c1.play(MoveInput::default());
            let ready = |v: &mork_capi::state::MorkView, seq: u32| v.player.applied_seq > seq && v.player.grounded != 0;
            let (ready0, clock0, pumps0) = {
                let v0 = c0.view();
                (ready(v0, start_seqs[0]), v0.clock_tick, v0.pumps)
            };
            let (ready1, clock1, pumps1) = {
                let v1 = c1.view();
                (ready(v1, start_seqs[1]), v1.clock_tick, v1.pumps)
            };
            if ready0 && ready1 && c0.is_at_rest() && c1.is_at_rest() {
                break;
            }
            guard.saw((clock0 + clock1, pumps0 + pumps1));
            guard.check("predict_build warm-up inputs applied and at rest");
            std::thread::sleep(Duration::from_millis(2)); // wall: pace
        }
        c0.clear_prediction_counts();
        c1.clear_prediction_counts();
        clients
    }

    /// Two players building through `CoreApi::walk` under `rtt-100` (50 ms + 2% loss each way), on a
    /// server of their own with a levelled floor so both reliably hit solid ground outside each other's
    /// grown occupancy box. Records `MorkBuildCounts` and `Builds` datagram bytes per tick over the
    /// timed window, and fails its check if either player predicts no build in the window.
    fn predict_build(checks: &mut Checks) {
        use mork_core::build::Build;
        use mork_core::movement::MoveInput;

        let (server, mut clients) = phase("predict_build.start", SetUp, || {
            let server = start_server_with(TICK_HZ, Some(rtt_100_end(RTT_100_SEEDS[0])), |content| {
                let mut content = support::laying_desk(content);
                content.players.spawn_spacing_voxels = PREDICT_BUILD_SPAWN_SPACING;
                content
            });
            let clients = open_predict_build_clients(&server);
            (server, clients)
        });

        // Aim each player horizontally away from the other, pitched down at `dig.c`'s angle, so the
        // target voxel is within reach of self and outside the other player's grown occupancy box.
        let p0 = clients[0].player().told_position;
        let p1 = clients[1].player().told_position;
        let [dx, _, dz] = p1.to(&p0);
        let dist = dx.hypot(dz);
        let (hx, hz) = if dist > 0.01 { (dx / dist, dz / dist) } else { (0.0, 1.0) };
        let (sp, cp) = PREDICT_BUILD_PITCH_RAD.sin_cos();
        let looks = [[hx * cp, sp, hz * cp], [-hx * cp, sp, -hz * cp]];
        let placed = support::placed_block();

        let counts_before = [clients[0].view().prediction.builds, clients[1].view().prediction.builds];
        let mut last_clock = [clients[0].view().clock_tick, clients[1].view().clock_tick];
        let server_before = server.stats();
        let target_tick = server_before.last_tick() + PREDICT_BUILD_TICKS;

        let window_ticks = measured(&server, "predict_build", || {
            let mut step = [0_u64, 0_u64];
            let mut guard = HangGuard::start();
            loop {
                let now_tick = server.stats().last_tick();
                if now_tick >= target_tick {
                    break;
                }
                for i in 0..2 {
                    let clock = clients[i].view().clock_tick;
                    if clock > last_clock[i] {
                        last_clock[i] = clock;
                        step[i] += 1;
                        let build = if (step[i] - 1).is_multiple_of(PREDICT_BUILD_EVERY) {
                            let place = ((step[i] - 1) / PREDICT_BUILD_EVERY).is_multiple_of(2);
                            clients[i].aim(looks[i]).and_then(|aim| {
                                if place {
                                    aim.before.map(|at| Build::Place { at, look: aim.look, block: placed })
                                } else {
                                    Some(Build::Break { at: aim.hit, look: aim.look })
                                }
                            })
                        } else {
                            None
                        };
                        match build {
                            Some(build) => {
                                let _ = clients[i].play_build(MoveInput::default(), build);
                            }
                            None => {
                                let _ = clients[i].play(MoveInput::default());
                            }
                        }
                    }
                }
                guard.saw((now_tick, last_clock[0].saturating_add(last_clock[1])));
                guard.check("predict_build timed window to advance");
                std::thread::sleep(Duration::from_millis(1)); // wall: pace
            }
        });

        let server_after = server.stats();
        let counts_after = [clients[0].view().prediction.builds, clients[1].view().prediction.builds];
        let window_deltas = [counts_after[0].since(&counts_before[0]), counts_after[1].since(&counts_before[1])];
        let builds_datagrams = server_after.builds_datagrams_sent.saturating_sub(server_before.builds_datagrams_sent);
        let builds_bytes = server_after.builds_bytes_sent.saturating_sub(server_before.builds_bytes_sent);
        let edits_applied = server_after.edits_applied.saturating_sub(server_before.edits_applied);

        report_predict_build(&window_deltas, builds_datagrams, builds_bytes, edits_applied, window_ticks);
        let (builds, voxels) = world::builds_between(&server_before, &server_after);
        report("predict_build.player_builds", builds, "builds");
        report("predict_build.player_voxels", voxels, "voxels");
        check_predict_build_window(checks, &window_deltas, builds_bytes, edits_applied);

        phase("predict_build.stop", SetUp, || {
            for client in &mut clients {
                client.disconnect();
                client.pump_until("predict_build client to close", |view| view.state == MorkConnState::Closed);
            }
            drop(clients);
            server.stop();
        });
    }

    /// Prints `BuildReportLine` per seat and reports `MorkBuildCounts` and `Builds` bytes per tick
    /// figures for the `predict_build` timed window.
    fn report_predict_build(
        deltas: &[mork_core::predict::MorkBuildCounts; 2],
        builds_datagrams: u64,
        builds_bytes: u64,
        edits_applied: u64,
        window_ticks: u64,
    ) {
        use mork_core::predict::BuildReportLine;

        for (seat, delta) in deltas.iter().enumerate() {
            print!("predict_build seat {seat}: {}", BuildReportLine(delta));
        }
        println!(
            "predict_build: the wire carried {builds_bytes} Builds bytes in {builds_datagrams} datagrams over \
             {window_ticks} ticks ({edits_applied} server edits)"
        );
        let r0 = deltas[0].rollup();
        let r1 = deltas[1].rollup();
        report("predict_build.sent", deltas[0].sent + deltas[1].sent, "builds");
        report("predict_build.judged_landed", deltas[0].judged_landed + deltas[1].judged_landed, "builds");
        report("predict_build.judged_denied", r0.judged_denied + r1.judged_denied, "builds");
        report("predict_build.unjudged", r0.unjudged + r1.unjudged, "builds");
        report("predict_build.outcomes_landed", deltas[0].outcomes_landed + deltas[1].outcomes_landed, "builds");
        report("predict_build.outcomes_denied", r0.outcomes_denied + r1.outcomes_denied, "builds");
        report("predict_build.rollbacks", deltas[0].rollbacks + deltas[1].rollbacks, "builds");
        report("predict_build.mispredicted", r0.mispredicted + r1.mispredicted, "builds");
        report("predict_build.missed", deltas[0].missed + deltas[1].missed, "builds");
        report("predict_build.overlay_jobs", deltas[0].overlay_jobs + deltas[1].overlay_jobs, "jobs");
        report("predict_build.shown_remeshes", deltas[0].shown_remeshes + deltas[1].shown_remeshes, "meshes");
        report(
            "predict_build.shown_slots_peak",
            deltas[0].shown_slots_high_water.max(deltas[1].shown_slots_high_water),
            "slots",
        );
        report("predict_build.shown_slot_waits", deltas[0].shown_slot_waits + deltas[1].shown_slot_waits, "waits");
        report("predict_build.builds_datagrams", builds_datagrams, "datagrams");
        #[allow(clippy::cast_precision_loss)]
        let bytes_per_tick = builds_bytes as f64 / window_ticks.max(1) as f64;
        report("predict_build.builds_bytes_per_tick", bytes_per_tick, "bytes/tick");
    }

    /// Whether a square body of `radius` gets from `middle` to `far` from it on either axis without overlapping a
    /// column of `walls`, all in tenths of a voxel, which it moves by.
    fn gets_away(walls: &HashSet<[i32; 2]>, radius: i32, middle: [i32; 2], far: i32) -> bool {
        let covered = |at: i32| (at - radius).div_euclid(10)..=(at + radius - 1).div_euclid(10);
        let free = |[x, z]: [i32; 2]| covered(x).all(|x| covered(z).all(|z| !walls.contains(&[x, z])));
        assert!(free(middle), "the body starts clear of the walls");
        let mut seen = HashSet::from([middle]);
        let mut next = vec![middle];
        while let Some([x, z]) = next.pop() {
            for to in [[x - 1, z], [x + 1, z], [x, z - 1], [x, z + 1]] {
                if free(to) && seen.insert(to) {
                    if (to[0] - middle[0]).abs().max((to[1] - middle[1]).abs()) >= far {
                        return true;
                    }
                    next.push(to);
                }
            }
        }
        false
    }

    #[test]
    fn a_tick_of_a_burst_is_short_where_the_desk_took_fewer_edits_than_the_callers_could_have_asked() {
        let cap = support::laying_desk_requests_per_tick();
        let full = [cap; 6];
        for (what, first, last, short) in [
            ("a burst that ends evenly", vec![1], vec![3], 0),
            ("an idle desk before it and after", vec![0, 0, 1], vec![3, 0, 0], 0),
            ("each caller's last edit late", vec![1], vec![cap - 4, 4], 0),
            ("one late with just over a tick's edits left", vec![1], vec![cap - 1, 2], 0),
            ("the last edits late, one after another", vec![1], vec![3, 1, 0, 1], 0),
            ("one edit more late than there are callers", vec![1], vec![cap - 5, 5], 1),
            ("a caller that kept its last edits back", vec![1], vec![cap - 8, 12], 1),
            ("an idle tick with a tick's edits left", vec![1], vec![0, cap, 4], 1),
            ("idle ticks with a few edits left", vec![1], vec![0, 0, 5], 2),
            ("a tick short of one edit", vec![1, cap - 1], vec![3], 1),
            ("a tick with none, then a short one", vec![1, 0, 5], vec![3], 2),
        ] {
            let taken = [&first[..], &full, &last].concat();
            assert_eq!(world::pursuit::short_ticks(&taken), short, "{what}");
        }
    }

    #[test]
    #[allow(clippy::cast_possible_truncation)] // metres to tenths of a voxel
    fn a_room_of_the_pursuit_grid_holds_a_hunter_though_a_column_of_its_walls_is_left_out() {
        // Two players' legs as a site's pair walk them: from two voxels either side of its centre.
        let legs = [[[-1.5, 0.5], [-1.5, 12.5]], [[2.5, 0.5], [10.5, 8.5]]];
        let columns = world::pursuit::grid_columns([0, 0], &legs);
        let grid: HashSet<[i32; 2]> = columns.iter().copied().collect();
        assert_eq!(grid.len(), columns.len(), "a column comes twice");
        assert!(!grid.contains(&[0, 8]) && !grid.contains(&[4, 2]), "a leg's ground is taken");
        let kind = support::straight_kind();
        let radius_m = support::shared().actors().habitus_table().of(kind).expect("the hunter's habitus").radius;
        let radius = (radius_m / VOXEL_METRES * 10.0).round() as i32;
        // The room between the grid's lines at 16 and 20 either way, clear of both legs. To be 4 voxels from its
        // middle is to be through a wall.
        let (middle, away) = ([185, 185], 40);
        let of_the_room: Vec<[i32; 2]> =
            columns.iter().copied().filter(|at| at.iter().all(|at| (16..=20).contains(at))).collect();
        assert_eq!(of_the_room.len(), 16, "the room's walls are whole");
        assert!(!gets_away(&grid, radius, middle, away), "out of a whole room");
        for &out in &of_the_room {
            let mut gapped = grid.clone();
            gapped.remove(&out);
            assert!(!gets_away(&gapped, radius, middle, away), "out by the gap at {out:?}");
        }
        let mut wide = grid.clone();
        assert!(wide.remove(&[18, 20]) && wide.remove(&[19, 20]));
        assert!(gets_away(&wide, radius, middle, away), "a gap two columns wide lets it out");
    }

    #[test]
    fn a_hunter_with_a_wall_inside_its_body_at_any_reading_is_buried_and_not_stopped() {
        use mork_core::actors::position::MorkPosition;
        use mork_server::ActorHandle;
        use mork_server::stages::Obstruction;

        let habitus_table = support::shared().actors().habitus_table();
        let habitus = habitus_table.of(support::straight_kind()).expect("the hunter's habitus");
        let wall = VoxelPos::new(0, 8, 0);
        let wall_ahead = VoxelPos::new(-2, 8, 0);
        let other = VoxelPos::new(9, 8, 9);
        // A body about the middle of the column `x`: `wall` is inside it in column 0, and neither wall voxel is
        // inside it in column 2; `wall_ahead` is outside a body in column 0 too.
        let read = |tick, id, x, voxel| Obstruction {
            tick,
            mob: ActorHandle { id, generation: 1 },
            voxel,
            body: MorkPosition::of_voxel_centre([x, 8, 0]),
        };
        let obstructions = [
            read(30, 1, 2, wall),
            read(30, 2, 0, wall),
            // Buried at a later reading by a wall voxel inside its body.
            read(30, 3, 2, wall),
            read(45, 3, 0, wall),
            // Stopped by a wall at one reading, then standing where that wall's voxel was with a non-wall block
            // in its way: the hole is not a solid block inside the body.
            read(30, 4, 2, wall),
            read(45, 4, 0, other),
            // Standing where a wall's voxel was, stopped by another voxel of the wall ahead of it.
            read(30, 6, 0, wall_ahead),
            // Before the walls were done.
            read(15, 1, 0, wall),
            read(15, 5, 2, wall),
        ];
        let [stopped, buried] = world::pursuit::held_by_walls(
            &obstructions,
            &HashSet::from([30, 45]),
            &HashSet::from([wall, wall_ahead]),
            habitus,
            [[0, 0], [400, 0], [0, 400], [400, 400]],
        );
        assert_eq!(stopped, HashSet::from([(0, 1), (0, 4), (0, 6)]));
        assert_eq!(buried, HashSet::from([(0, 2), (0, 3)]));
    }

    #[test]
    #[allow(clippy::cast_precision_loss)] // a few hundred steps
    fn a_body_no_deeper_in_a_wall_than_the_sim_lets_it_be_is_in_none_where_a_client_is_told_it_stands() {
        use mork_core::actors::position::MorkPosition;
        use mork_core::movement::SKIN;
        use mork_core::protocol::{OFFSET_QUANTUM_METRES, told_position};
        use support::world::besieged::depth_in;

        let habitus_table = support::shared().actors().habitus_table();
        let habitus = habitus_table.of(support::straight_kind()).expect("the hunter's habitus");
        // The voxel spans [4, 4.5] on each axis; the body stands at its floor's height, in the middle of its side.
        let wall = VoxelPos::new(8, 8, 8);
        let told = |x: f32| told_position(&MorkPosition { chunk: [0; 3], offset: [x, 4.0, 4.25] });
        for deep in (0..=400).map(|part| SKIN * part as f32 / 400.0) {
            for x in [4.0 - habitus.radius + deep, 4.5 + habitus.radius - deep] {
                assert_eq!(depth_in(habitus, &told(x), wall), None, "{deep} m deep, from {x}");
            }
        }
        let deep = SKIN + 2.0 * OFFSET_QUANTUM_METRES;
        for x in [4.0 - habitus.radius + deep, 4.5 + habitus.radius - deep] {
            let read = depth_in(habitus, &told(x), wall).expect("deeper than the sim allows");
            assert!((read - deep).abs() < OFFSET_QUANTUM_METRES, "{read} m read of {deep}, from {x}");
        }
    }

    #[test]
    fn an_edit_burst_that_leaves_out_more_than_one_build_in_60_is_refused() {
        let refused = |fewest: u64, applied: u64, ticked: u64| {
            let mut answered = [ticked; world::CROWD];
            answered[0] = fewest;
            let mut checks = Checks::default();
            world::check_share("burst", &answered, applied, ticked, &mut checks);
            checks.failed().len()
        };
        assert_eq!(refused(295, 2360, 300), 0);
        assert_eq!(refused(294, 2360, 300), 1, "a player left unanswered 6 builds");
        assert_eq!(refused(295, 2359, 300), 1, "the crowd changed the world 41 times too few");
        assert_eq!(refused(284, 2392, 301), 1, "a player short as the build host under load has been");
    }

    #[test]
    fn predict_build_window_rejects_a_run_with_no_predicted_build() {
        use mork_core::predict::MorkBuildCounts;

        let active =
            MorkBuildCounts { sent: 4, judged_landed: 4, outcomes_landed: 4, overlay_jobs: 4, ..MorkBuildCounts::NONE };
        let empty = MorkBuildCounts::NONE;

        let mut ok = Checks::default();
        check_predict_build_window(&mut ok, &[active, active], 44, 8);
        ok.assert_all();

        let mut no_build = Checks::default();
        check_predict_build_window(&mut no_build, &[active, empty], 44, 8);
        let err = std::panic::catch_unwind(|| no_build.assert_all()).expect_err("zero judged_landed must fail");
        let msg = err.downcast_ref::<String>().expect("panic string");
        assert!(msg.contains("seat 1 predicted no build in the timed window"), "{msg}");

        let mut no_overlay = Checks::default();
        let unlaid = MorkBuildCounts { overlay_jobs: 0, ..active };
        check_predict_build_window(&mut no_overlay, &[active, unlaid], 44, 8);
        let err = std::panic::catch_unwind(|| no_overlay.assert_all()).expect_err("zero seat overlay_jobs must fail");
        let msg = err.downcast_ref::<String>().expect("panic string");
        assert!(msg.contains("seat 1 ran no overlay job"), "{msg}");

        let mut no_outcome = Checks::default();
        let unlanded = MorkBuildCounts { outcomes_landed: 0, ..active };
        check_predict_build_window(&mut no_outcome, &[active, unlanded], 44, 8);
        let err =
            std::panic::catch_unwind(|| no_outcome.assert_all()).expect_err("zero seat outcomes_landed must fail");
        let msg = err.downcast_ref::<String>().expect("panic string");
        assert!(msg.contains("seat 1 had no build outcome land"), "{msg}");

        let mut no_edits = Checks::default();
        check_predict_build_window(&mut no_edits, &[active, active], 44, 0);
        let err = std::panic::catch_unwind(|| no_edits.assert_all()).expect_err("zero server edits must fail");
        let msg = err.downcast_ref::<String>().expect("panic string");
        assert!(msg.contains("the server applied no edits"), "{msg}");

        let mut no_bytes = Checks::default();
        check_predict_build_window(&mut no_bytes, &[active, active], 0, 8);
        let err = std::panic::catch_unwind(|| no_bytes.assert_all()).expect_err("zero builds bytes must fail");
        let msg = err.downcast_ref::<String>().expect("panic string");
        assert!(msg.contains("no Builds datagram bytes"), "{msg}");
    }

    /// Matches `server/src/actors.rs::search_columns`: how many columns either side of a seat's own its spawn searches.
    fn spawn_search_columns(spacing_voxels: i32, habitus: &mork_core::content::MorkHabitus) -> i32 {
        let clear = 2 * mork_core::movement::reach_columns(habitus) + 1;
        let short_of_half = spacing_voxels.unsigned_abs().saturating_sub(1) / 2;
        if spacing_voxels == 0 { clear } else { clear.min(i32::try_from(short_of_half).expect("half an i32 fits")) }
    }

    /// Computes the crowd's spawn midpoint for `spawn` on `ground`, matching `Crowd::seat` and `Crowd::midpoint`.
    fn crowd_midpoint_on_terrain(
        ground: &support::ground::Ground,
        shared: &mork_core::content::SharedContent,
        spawn: [i32; 2],
    ) -> Result<mork_core::actors::position::MorkPosition, String> {
        use mork_core::actors::position::MorkPosition;

        let hab = shared.actors().player_habitus();
        let search = spawn_search_columns(world::SPAWN_SPACING_VOXELS, &hab);
        let voxels: Vec<[i32; 3]> = (0..i32::try_from(world::CROWD).expect("small"))
            .map(|seat| {
                let x = spawn[0] + seat * world::SPAWN_SPACING_VOXELS;
                let stood = ground.stand(&hab, x, spawn[1], search);
                stood.map(|at| at.voxel()).ok_or_else(|| format!("seat {seat} has no place at ({x}, {})", spawn[1]))
            })
            .collect::<Result<_, _>>()?;
        let lo_x = voxels.iter().map(|v| v[0]).min().expect("seats");
        let hi_x = voxels.iter().map(|v| v[0]).max().expect("seats");
        let lo_z = voxels.iter().map(|v| v[2]).min().expect("seats");
        let hi_z = voxels.iter().map(|v| v[2]).max().expect("seats");
        Ok(MorkPosition::of_voxel_centre([i32::midpoint(lo_x, hi_x), voxels[0][1], i32::midpoint(lo_z, hi_z)]))
    }

    /// The new ground's content and its ground at the set's seed, as the guards of the searched spawns read them.
    struct OfGuard {
        shared: mork_core::content::SharedContent,
        /// The set's spawn, in voxels.
        spawn: [i32; 2],
        interest: mork_core::content::ExtentContent,
        ground: support::ground::Ground,
    }

    impl OfGuard {
        /// The faceted set at its own seed.
        fn new() -> Self {
            Self::of("new-ground", None)
        }

        fn of(set: &str, seed: Option<u64>) -> Self {
            use mork_core::content::{ServerLocal, SharedContent};

            let folder = mork_test_support::content::compiled(set);
            let shared = SharedContent::load(&folder).expect("the set's shared content");
            let local = ServerLocal::load(&folder, &shared).expect("the set's server content");
            let seed = seed.unwrap_or(local.server.world.terrain_seed);
            let ground = support::ground::Ground::of(&shared, seed);
            let players = local.server.players;
            let spawn = [players.spawn_x, players.spawn_z];
            Self { shared, spawn, interest: local.server.world.interest, ground }
        }

        /// The straight hunter, its search's half width as the server's, and its wander radius.
        fn hunter(&self) -> (mork_core::content::MorkHabitus, i32, f32) {
            let actors = self.shared.actors();
            let kind = actors.straight_kind().expect("a straight hunter");
            let habitus = *actors.habitus_table().of(kind).expect("hunter habitus");
            let wander_m = actors.wander_table().of(kind).map_or(0.0, |w| w.radius_m);
            let search = if self.ground.faceted() {
                FACETED_MOB_SEARCH
            } else {
                2 * mork_core::movement::reach_columns(&habitus) + 1
            };
            (habitus, search, wander_m)
        }
    }

    /// Fails with what does not hold of `spawn` for `l512`: every one of the 504 grid hunters stands within ±48 m
    /// horizontally of its site centre, and every single column that any hunter placed within ±48 m can stroll to
    /// (±54 m = ±(48 m + wander radius)) is within ±48 m of vertical interest of every single column the pacing
    /// players can stand on (within landing radius plus one pace leg of the site centre).
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)] // voxels and small site indices
    fn l512_holds_every_site(of: &OfGuard, spawn: [i32; 2]) -> Result<(), String> {
        let (ground, shared) = (&of.ground, &of.shared);
        let player_hab = shared.actors().player_habitus();
        let (hunter_hab, hunter_search, wander_m) = of.hunter();
        let vert_m = of.interest.vertical_m as f32;
        let half_site = world::SITE_SIDE_M / 2.0;
        let pace_m = world::GATHER_RADIUS_M + player_hab.walk_speed * world::PACE_LEG_TICKS as f32 / TICK_HZ as f32;
        let pace_vox = (pace_m / VOXEL_METRES).ceil() as i32;
        let stroll_reach_vox = ((half_site + wander_m) / VOXEL_METRES).ceil() as i32;

        let midpoint = crowd_midpoint_on_terrain(ground, shared, spawn)?;
        let cell = [world::SITE_SIDE_M / world::SITE_COLUMNS as f32, world::SITE_SIDE_M / world::SITE_ROWS as f32];
        for (site, [sx, sz]) in world::SITE_CENTRES.into_iter().enumerate() {
            let centre = midpoint.moved([sx, 0.0, sz]).expect("site in world");
            let [cx, _, cz] = centre.voxel();
            // Single stride-1 pass over every column a hunter placed within ±48 m can stroll to (±54 m), tracking
            // both the pacing players' patch (±pace_vox, landing radius plus one 30-tick pace leg) and the full
            // stroll square's extremes.
            let (mut pace_lo, mut pace_hi) = (i32::MAX, i32::MIN);
            let (mut site_lo, mut site_hi) = (i32::MAX, i32::MIN);
            let (mut site_lo_at, mut site_hi_at) = ((cx, cz), (cx, cz));
            for dx in -stroll_reach_vox..=stroll_reach_vox {
                for dz in -stroll_reach_vox..=stroll_reach_vox {
                    let top = ground.top(cx + dx, cz + dz) + 1;
                    if dx.abs() <= pace_vox && dz.abs() <= pace_vox {
                        pace_lo = pace_lo.min(top);
                        pace_hi = pace_hi.max(top);
                    }
                    if top < site_lo {
                        site_lo = top;
                        site_lo_at = (cx + dx, cz + dz);
                    }
                    if top > site_hi {
                        site_hi = top;
                        site_hi_at = (cx + dx, cz + dz);
                    }
                }
            }
            let above_m = (site_hi - pace_lo) as f32 * VOXEL_METRES;
            let below_m = (pace_hi - site_lo) as f32 * VOXEL_METRES;
            ensure!(
                above_m <= vert_m,
                "site {site} column {site_hi_at:?} at y={site_hi} stands {above_m:.1} m above lowest pacing \
                 y={pace_lo}, past ±{vert_m:.1} m interest",
            );
            ensure!(
                below_m <= vert_m,
                "site {site} column {site_lo_at:?} at y={site_lo} lies {below_m:.1} m below highest pacing \
                 y={pace_hi}, past ±{vert_m:.1} m interest",
            );
            for n in 0..world::SITE_HUNTERS {
                let at = |share: usize, side: f32| (share as f32 + 0.5) * side - half_site;
                let [dx, dz] = [at(n % world::SITE_COLUMNS, cell[0]), at(n / world::SITE_COLUMNS, cell[1])];
                let pos = world::SITE_PLACE_OFFSETS
                    .iter()
                    .find_map(|&off| {
                        let x = cx + ((dx + off) / VOXEL_METRES).round() as i32;
                        let z = cz + (dz / VOXEL_METRES).round() as i32;
                        ground.stand(&hunter_hab, x, z, hunter_search)
                    })
                    .ok_or_else(|| format!("site {site} hunter {n} at ({dx:.2}, {dz:.2}) m has no standing ground"))?;
                let [rx, _, rz] = centre.to(&pos);
                let horiz = rx.abs().max(rz.abs());
                ensure!(
                    horiz <= half_site,
                    "site {site} hunter {n} stood {horiz:.2} m from centre, past {half_site:.1} m"
                );
                let [hx, hy, hz] = pos.voxel();
                let gap_m = ((hy - pace_lo).max(pace_hi - hy)) as f32 * VOXEL_METRES;
                ensure!(
                    gap_m <= vert_m,
                    "site {site} hunter {n} at ({hx},{hy},{hz}) has vertical gap {gap_m:.1} m against pacing \
                     y={pace_lo}..={pace_hi}, past ±{vert_m:.1} m interest"
                );
            }
        }
        Ok(())
    }

    /// Guards `L512_SPAWN` without starting a server.
    #[test]
    fn l512_spawn_holds_every_site_in_interest() {
        l512_holds_every_site(&OfGuard::new(), L512_SPAWN).unwrap();
    }

    #[test]
    fn l512_spawn_holds_every_site_in_interest_on_blocks() {
        let (seed, spawn) = L512_ON_BLOCKS;
        l512_holds_every_site(&OfGuard::of("base", Some(seed)), spawn).unwrap();
    }

    /// Fails with what does not hold of `spawn` for `r256.spread`, without a server: derives every post-gather
    /// midpoint and the largest `margin` `Crowd::gather` + `Crowd::midpoint` + `Crowd::raise_horde` can produce,
    /// and asks that every one of the 248 `spread_cells` hold a standing candidate whose actual standing column
    /// keeps all wander ground inside both vertical interest bounds.
    ///
    /// Midpoint shift derivation from code:
    /// - `Crowd::gather` stops every player grounded with horizontal distance `<= GATHER_RADIUS_M` (0.5 m = 1 voxel)
    ///   from `MorkPosition::of_voxel_centre([mid_x, _, mid_z])`, whose centre is `(mid + 0.5) * VOXEL_METRES`.
    /// - Each player's voxel coordinate `floor(pos / VOXEL_METRES)` lies in `mid + shift_lo ..= mid + shift_hi`
    ///   (`shift_lo = floor(0.5 - GATHER_RADIUS_M / VOXEL_METRES) = -1`, `shift_hi = floor(0.5 + GATHER_RADIUS_M /
    ///   VOXEL_METRES) = +1`), and `hypot(0.35, 0.35) < 0.5` reaches all 9 pairs `(dx, dz) in -1..=1`.
    /// - `Crowd::midpoint` computes `i32::midpoint(lo, hi)` on X and Z and takes player 0's gathered feet voxel `y0`,
    ///   so any `(mid_x + dx, y0, mid_z + dz)` with `dx, dz in -1..=1` and `y0` any standing height in the gather
    ///   disk can be the grid's centre.
    /// - `Crowd::raise_horde` takes `stand = max_{player, axis} |centre.to(player)[axis]|`: horizontally at most
    ///   `GATHER_RADIUS_M + max(|dx|, |dz|) * VOXEL_METRES` (at most 1.0 m; 0.75 m exact under `i32::midpoint`), and
    ///   vertically `max(|lo_feet - centre_y|, |hi_feet - centre_y|)` over the gather disk's standing heights.
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)] // metres to voxels
    fn r256_spread_has_ground_in_every_cell(of: &OfGuard, spawn: [i32; 2]) -> Result<(), String> {
        use mork_core::actors::position::MorkPosition;
        use mork_core::movement::SKIN;

        let (ground, shared, interest) = (&of.ground, &of.shared, of.interest);
        let player_hab = shared.actors().player_habitus();
        let (hunter_hab, hunter_search, wander_m) = of.hunter();

        let pre_gather = crowd_midpoint_on_terrain(ground, shared, spawn)?;
        let [mid_x, _, mid_z] = pre_gather.voxel();
        let radius_vox = world::GATHER_RADIUS_M / VOXEL_METRES;
        let shift_lo = (0.5 - radius_vox).floor() as i32;
        let shift_hi = (0.5 + radius_vox).floor() as i32;
        let max_shift = shift_lo.abs().max(shift_hi.abs()) as f32;

        // Standing feet heights where players can come to rest inside the gather disk.
        let (mut gather_y_lo, mut gather_y_hi) = (i32::MAX, i32::MIN);
        for px in shift_lo..=shift_hi {
            for pz in shift_lo..=shift_hi {
                if let Some(pos) = ground.stand(&player_hab, mid_x + px, mid_z + pz, 0) {
                    let y = pos.voxel()[1];
                    gather_y_lo = gather_y_lo.min(y);
                    gather_y_hi = gather_y_hi.max(y);
                }
            }
        }
        ensure!(gather_y_lo <= gather_y_hi, "gather disk at ({mid_x}, {mid_z}) has no standing ground");

        let lo_feet_y = gather_y_lo as f32 * VOXEL_METRES + SKIN;
        let hi_feet_y = gather_y_hi as f32 * VOXEL_METRES + SKIN;
        let max_horiz_stand = world::GATHER_RADIUS_M + max_shift * VOXEL_METRES;
        let max_vert_stand = (gather_y_lo..=gather_y_hi)
            .map(|y0| {
                let centre_y = (y0 as f32 + 0.5) * VOXEL_METRES;
                (lo_feet_y - centre_y).abs().max((hi_feet_y - centre_y).abs())
            })
            .fold(0.0_f32, f32::max);
        let margin = max_horiz_stand.max(max_vert_stand) + world::SPREAD_SLACK_M + wander_m;
        let max_vert = interest.vertical_m as f32 - margin;
        let cells = world::spread_cells_for(R256_MOBS, margin, interest.horizontal_m);
        assert_eq!(cells.len(), R256_MOBS);
        let mut column_tops: HashMap<(i32, i32), i32> = HashMap::new();

        for dx_shift in shift_lo..=shift_hi {
            for dz_shift in shift_lo..=shift_hi {
                for y0 in gather_y_lo..=gather_y_hi {
                    let centre = MorkPosition::of_voxel_centre([mid_x + dx_shift, y0, mid_z + dz_shift]);
                    let [cx, _, cz] = centre.voxel();
                    for (index, &cell) in cells.iter().enumerate() {
                        let found = (0..world::SPREAD_CANDIDATES).any(|k| {
                            let [dx, dz] = cell.candidate(k);
                            let column =
                                [cx + (dx / VOXEL_METRES).round() as i32, cz + (dz / VOXEL_METRES).round() as i32];
                            let Some(pos) = ground.stand(&hunter_hab, column[0], column[1], hunter_search) else {
                                return false;
                            };
                            let offset = centre.to(&pos);
                            let [hx, _, hz] = pos.voxel();
                            offset[1].abs() <= max_vert
                                && world::spread_cell_of(&cells, offset) == Some(index)
                                && world::ground_stays_within_with(
                                    &centre,
                                    [hx, hz],
                                    (interest.vertical_m, margin, wander_m),
                                    |x, z| *column_tops.entry((x, z)).or_insert_with(|| ground.top(x, z)),
                                )
                        });
                        ensure!(
                            found,
                            "r256.spread cell {index} at {:?} (side {:.2} m) has no valid standing ground within \
                             ±{max_vert:.1} m at gathered midpoint ({cx}, {y0}, {cz}) (shift ({dx_shift}, {dz_shift}), \
                             margin {margin:.2} m)",
                            cell.min,
                            cell.side
                        );
                    }
                }
            }
        }
        Ok(())
    }

    /// Guards `R256_SPREAD_SPAWN` without starting a server.
    #[test]
    fn r256_spread_spawn_has_ground_in_every_cell() {
        r256_spread_has_ground_in_every_cell(&OfGuard::new(), R256_SPREAD_SPAWN).unwrap();
    }

    #[test]
    fn r256_spread_spawn_has_ground_in_every_cell_on_blocks() {
        let (seed, spawn) = R256_SPREAD_ON_BLOCKS;
        r256_spread_has_ground_in_every_cell(&OfGuard::of("base", Some(seed)), spawn).unwrap();
    }

    /// Fails with what does not hold of `l512.close`'s level centres at `spawn`, without a server.
    ///
    /// Bound derived from `Crowd::beside_players` (`(position.chunk[axis] - own.chunk[axis]).abs() <= 1`):
    /// a vertical chunk is `EDGE` voxels (`16` voxels = `8.0 m`). Writing a player's standing height at the close
    /// centre as `cy = c * EDGE + r` (`0 <= r < EDGE`), any hunter standing at height `y` with `|y - cy| <= EDGE`
    /// (`±8.0 m`) satisfies `(c - 1) * EDGE <= cy - EDGE <= y <= cy + EDGE < (c + 2) * EDGE`, so
    /// `(y.div_euclid(EDGE) - c).abs() <= 1` holds regardless of chunk-boundary alignment `r` (whereas `EDGE + 1`
    /// voxels crosses into `c ± 2` at `r = 0` or `r = EDGE - 1`). Every column in each chosen centre's `HORDE_FAR_M`
    /// ring must stay within `±EDGE` (`±8.0 m`, total relief `<= 2 * EDGE = 16.0 m`) of `centre_y` and within one
    /// vertical chunk (`chunk_gap <= 1`), while each chosen centre stays within `±CLOSE_SEARCH_M` (24 m) of its site
    /// centre so close rings remain past `interest.horizontal_m` (96 m) apart.
    #[allow(clippy::cast_precision_loss)] // EDGE = 16
    fn l512_close_stays_beside_players(of: &OfGuard, spawn: [i32; 2]) -> Result<(), String> {
        let midpoint = crowd_midpoint_on_terrain(&of.ground, &of.shared, spawn)?;
        let site_centres = world::SITE_CENTRES.map(|[sx, sz]| midpoint.moved([sx, 0.0, sz]).expect("site in world"));
        let close_centres = world::level_close_centres(&of.ground, site_centres);
        let max_from_centre_vox = i32::try_from(EDGE).expect("chunk edge fits");
        let max_from_centre_m = max_from_centre_vox as f32 * VOXEL_METRES;

        for (site, (site_centre, close_centre)) in site_centres.iter().zip(&close_centres).enumerate() {
            let [dx, _, dz] = site_centre.to(close_centre);
            ensure!(
                dx.abs() <= world::CLOSE_SEARCH_M && dz.abs() <= world::CLOSE_SEARCH_M,
                "site {site} close centre moved ({dx:+.1}, {dz:+.1}) m, past ±{:.1} m",
                world::CLOSE_SEARCH_M,
            );
            let [cx, _, cz] = close_centre.voxel();
            let ring = world::close_ring_at(&of.ground, [cx, cz]);
            close_ring_is_beside_players(site, ring, max_from_centre_vox, max_from_centre_m)?;
        }
        let interest_horiz_m = of.interest.horizontal_m as f32;
        for a in 0..close_centres.len() {
            for b in (a + 1)..close_centres.len() {
                let [dx, _, dz] = close_centres[a].to(&close_centres[b]);
                let edge_gap_m = dx.abs().max(dz.abs()) - 2.0 * world::HORDE_FAR_M;
                ensure!(
                    edge_gap_m > interest_horiz_m,
                    "close groups {a} and {b} have ring edge gap {edge_gap_m:.1} m, not past {interest_horiz_m:.1} m \
                     interest",
                );
            }
        }
        Ok(())
    }

    /// Guards `l512.close`'s level centres at `L512_SPAWN` without starting a server.
    #[test]
    fn l512_close_centres_stay_within_beside_players() {
        l512_close_stays_beside_players(&OfGuard::new(), L512_SPAWN).unwrap();
    }

    #[test]
    fn l512_close_centres_stay_within_beside_players_on_blocks() {
        let (seed, spawn) = L512_ON_BLOCKS;
        l512_close_stays_beside_players(&OfGuard::of("base", Some(seed)), spawn).unwrap();
    }

    /// The spawns a search looks at: on a grid this many voxels apart, out to this many of its steps from the set's
    /// spawn, nearest first.
    const SPAWN_GRID_VOXELS: i32 = 256;
    const SPAWN_GRID_STEPS: i32 = 24;
    /// The spawns a search names, the first of which is taken: the share of the mob-ticks that `l512` steps in full
    /// is a run's to say, so a place further down may be needed.
    const SPAWNS_NAMED: usize = 4;

    /// Names the first spawns at which `holds` does, or fails with what it looked for.
    fn search_spawns(what: &str, holds: impl Fn([i32; 2]) -> Result<(), String>) {
        let [from_x, from_z] = OfGuard::new().spawn;
        let mut steps: Vec<(i32, i32)> = (-SPAWN_GRID_STEPS..=SPAWN_GRID_STEPS)
            .flat_map(|x| (-SPAWN_GRID_STEPS..=SPAWN_GRID_STEPS).map(move |z| (x, z)))
            .collect();
        steps.sort_by_key(|&(x, z)| (x * x + z * z, x, z));
        let mut named = 0;
        let mut last = String::new();
        for (x, z) in steps {
            let spawn = [from_x + x * SPAWN_GRID_VOXELS, from_z + z * SPAWN_GRID_VOXELS];
            match holds(spawn) {
                Ok(()) => {
                    println!("{what}: {spawn:?} holds");
                    named += 1;
                    if named == SPAWNS_NAMED {
                        return;
                    }
                }
                Err(why) => last = why,
            }
        }
        assert!(
            named > 0,
            "{what}: no spawn on a grid of {SPAWN_GRID_VOXELS} voxels, {SPAWN_GRID_STEPS} steps about \
             [{from_x}, {from_z}], holds its conditions; the last: {last}"
        );
    }

    #[test]
    #[ignore = "a search for a constant, run by name"]
    fn search_the_l512_spawn() {
        let of = OfGuard::new();
        search_spawns("l512", |spawn| {
            l512_holds_every_site(&of, spawn)?;
            l512_close_stays_beside_players(&of, spawn)
        });
    }

    #[test]
    #[ignore = "a search for a constant, run by name"]
    fn search_the_r256_spread_spawn() {
        let of = OfGuard::new();
        search_spawns("r256.spread", |spawn| r256_spread_has_ground_in_every_cell(&of, spawn));
    }

    #[allow(clippy::cast_precision_loss)]
    fn close_ring_is_beside_players(
        site: usize,
        ring: world::CloseRing,
        max_from_centre_vox: i32,
        max_from_centre_m: f32,
    ) -> Result<(), String> {
        let from_centre_vox = ring.max_from_centre();
        let chunk_gap = ring.chunk_gap();
        ensure!(
            from_centre_vox <= max_from_centre_vox && chunk_gap <= 1,
            "site {site} close centre {:?} (y={}) has ring y={}..={} (relief {:.1} m, max {:.1} m from centre, \
             chunk gap {chunk_gap}), past ±{max_from_centre_m:.1} m (±1 chunk) allowed by beside_players",
            ring.column,
            ring.centre_y,
            ring.lowest_y,
            ring.highest_y,
            ring.relief() as f32 * VOXEL_METRES,
            from_centre_vox as f32 * VOXEL_METRES,
        );
        Ok(())
    }

    #[test]
    fn site_hearing_counts_only_newer_ticks_and_bounds_silence() {
        let expected = [(1_u16, 0_u8), (2, 0)];
        let mut hearing = world::SiteHearing::new(100);
        // Repeating the starting tick or an older tick does not count as a sample.
        hearing.note(100, expected.iter().copied(), &expected);
        hearing.note(99, expected.iter().copied(), &expected);
        assert_eq!((hearing.samples, hearing.longest_silence), (0, 0));

        // Hearing a newer tick counts once; repeating that tick does not count again.
        hearing.note(101, expected.iter().copied(), &expected);
        hearing.note(101, expected.iter().copied(), &expected);
        assert_eq!((hearing.samples, hearing.longest_silence, hearing.lacking, hearing.foreign), (1, 1, 0, 0));

        // A gap across ticks records the silence, and finish records trailing silence to the hold's end.
        hearing.note(120, [(1, 0)].into_iter(), &expected);
        hearing.finish(200);
        assert_eq!((hearing.samples, hearing.longest_silence, hearing.lacking, hearing.foreign), (2, 80, 1, 0));
    }

    #[test]
    fn spread_cell_counting_catches_duplicates_gaps_and_outliers() {
        let cells = vec![
            world::Cell { min: [0.0, 0.0], side: 4.0 },
            world::Cell { min: [4.0, 0.0], side: 4.0 },
            world::Cell { min: [0.0, 4.0], side: 4.0 },
        ];
        // One hunter in each cell, with cell 1's hunter standing on the shared border x=4.0 (counted once, in cell 1)
        // and cell 2's hunter standing on the far outer edge z=8.0.
        let even = world::count_spread_cells(&cells, &[[2.0, 0.0, 2.0], [4.0, 0.0, 2.0], [2.0, 0.0, 8.0]]);
        assert_eq!(even.holding_one(), 3);
        assert_eq!((even.empty(), even.overfull(), even.outside), (0, 0, 0));

        // Two hunters in cell 0 and cell 1 empty.
        let dup = world::count_spread_cells(&cells, &[[1.0, 0.0, 1.0], [3.0, 0.0, 2.0], [2.0, 0.0, 6.0]]);
        assert_eq!((dup.holding_one(), dup.empty(), dup.overfull(), dup.outside), (1, 1, 1, 0));

        // One hunter outside every cell.
        let out = world::count_spread_cells(&cells, &[[2.0, 0.0, 2.0], [6.0, 0.0, 2.0], [-1.0, 0.0, 2.0]]);
        assert_eq!((out.holding_one(), out.empty(), out.overfull(), out.outside), (2, 1, 0, 1));
    }

    fn make_herd_tick(
        tick: u64,
        busy_cpu: Duration,
        herds_cpu: Duration,
        herds: mork_server::stages::HerdCounts,
    ) -> mork_server::stages::TickStages {
        use mork_server::stages::{BashCounts, EditCounts, RouteAges, Stage, TickStages};
        let mut cpu = [Duration::ZERO; Stage::COUNT];
        cpu[Stage::Herds as usize] = herds_cpu;
        TickStages {
            tick,
            busy_cpu,
            spin: Duration::from_micros(20),
            cpu,
            routes: RouteAges::default(),
            lit: 0,
            told: 0,
            edits: EditCounts::default(),
            answers_started: 0,
            chunks_sent: 0,
            squares: mork_server::stages::SquareTick::default(),
            bashes: BashCounts::default(),
            herds,
            herd_parts: mork_server::stages::HerdParts::default(),
            full_care_checks: 0,
            edited_chunks: 0,
            states: mork_server::stats::MobStates::default(),
        }
    }

    #[test]
    fn herd_try_classification_separates_placing_and_refused_and_drops_idle() {
        use mork_server::stages::HerdCounts;
        let us = Duration::from_micros;
        let ticks = [
            make_herd_tick(1, us(500), us(10), HerdCounts::default()),
            make_herd_tick(
                2,
                us(500),
                us(10),
                HerdCounts { tries: 0, reads: 0, placed: 0, folded: 3, ..HerdCounts::default() },
            ),
            make_herd_tick(
                3,
                us(600),
                us(80),
                HerdCounts { tries: 8, reads: 40, placed: 0, folded: 0, ..HerdCounts::default() },
            ),
            make_herd_tick(
                4,
                us(700),
                us(90),
                HerdCounts { tries: 5, reads: 60, placed: 2, folded: 0, ..HerdCounts::default() },
            ),
            make_herd_tick(
                5,
                us(800),
                us(100),
                HerdCounts { tries: 10, reads: 80, placed: 1, folded: 2, ..HerdCounts::default() },
            ),
        ];
        let classified = world::hordes::classify_try_ticks(&ticks);
        let placing_ids: Vec<u64> = classified.placing.iter().map(|t| t.tick).collect();
        let refused_ids: Vec<u64> = classified.refused.iter().map(|t| t.tick).collect();
        assert_eq!(placing_ids, vec![4, 5]);
        assert_eq!(refused_ids, vec![3]);
    }

    #[test]
    fn herd_try_judge_requires_at_least_1000_ticks_of_its_kind() {
        use mork_server::stages::HerdCounts;
        let placing = HerdCounts { tries: 4, reads: 32, placed: 1, folded: 0, ..HerdCounts::default() };
        let ticks: Vec<_> = (0..world::hordes::REQUIRED_KIND_TICKS as u64)
            .map(|i| make_herd_tick(i + 1, Duration::from_micros(1_000), Duration::from_micros(50), placing))
            .collect();
        let refs: Vec<&_> = ticks.iter().collect();
        let tick_limit = Duration::from_micros(10_000);

        let mut short_checks = Checks::of_measured_run();
        let short_summary = world::hordes::judge_try_kind(
            "test.short",
            &refs[..world::hordes::REQUIRED_KIND_TICKS - 1],
            world::hordes::REQUIRED_KIND_TICKS,
            tick_limit,
            world::hordes::HERDS_ACTIVE_P99_LIMIT,
            &mut short_checks,
        )
        .expect("non-empty subset summarizes");
        assert_eq!(short_summary.count, world::hordes::REQUIRED_KIND_TICKS - 1);
        assert_eq!(short_checks.failed().len(), 1);

        let mut full_checks = Checks::of_measured_run();
        let full_summary = world::hordes::judge_try_kind(
            "test.full",
            &refs,
            world::hordes::REQUIRED_KIND_TICKS,
            tick_limit,
            world::hordes::HERDS_ACTIVE_P99_LIMIT,
            &mut full_checks,
        )
        .expect("full subset summarizes");
        assert_eq!(full_summary.count, world::hordes::REQUIRED_KIND_TICKS);
        assert!(full_checks.failed().is_empty(), "{:?}", full_checks.failed());

        let mut empty_optional = Checks::of_measured_run();
        assert!(
            world::hordes::judge_try_kind(
                "test.opt",
                &[],
                0,
                tick_limit,
                world::hordes::HERDS_ACTIVE_P99_LIMIT,
                &mut empty_optional,
            )
            .is_none()
        );
        assert!(empty_optional.failed().is_empty(), "{:?}", empty_optional.failed());
    }

    #[test]
    fn herd_try_judge_holds_tick_and_herds_p99_to_their_exact_limits() {
        use mork_server::stages::{HerdCounts, Stage};
        let placing = HerdCounts { tries: 2, reads: 16, placed: 1, folded: 0, ..HerdCounts::default() };
        let tick_limit = Duration::from_micros(8_000);
        let herds_limit = world::hordes::HERDS_ACTIVE_P99_LIMIT;
        assert_eq!(herds_limit, Duration::from_micros(500));

        // With 100 samples, nearest-rank p99 is index 98; a single higher outlier at index 99 stays in the 1% tail.
        let mut at_limit: Vec<_> =
            (0..99).map(|i| make_herd_tick(i, tick_limit, Duration::from_micros(500), placing)).collect();
        at_limit.push(make_herd_tick(99, tick_limit * 5, herds_limit * 4, placing));
        let refs: Vec<&_> = at_limit.iter().collect();
        let mut ok_checks = Checks::of_measured_run();
        let summary = world::hordes::judge_try_kind("test.at", &refs, 100, tick_limit, herds_limit, &mut ok_checks)
            .expect("summary");
        assert_eq!((summary.tick_p99, summary.herds_p99), (tick_limit, Duration::from_micros(500)));
        assert!(ok_checks.failed().is_empty(), "{:?}", ok_checks.failed());

        let mut tick_over = at_limit.clone();
        tick_over[98].busy_cpu = Duration::from_nanos(8_000_001);
        let tick_refs: Vec<&_> = tick_over.iter().collect();
        let mut tick_checks = Checks::of_measured_run();
        world::hordes::judge_try_kind("test.tick", &tick_refs, 100, tick_limit, herds_limit, &mut tick_checks);
        assert_eq!(tick_checks.failed().len(), 1);
        assert!(tick_checks.failed()[0].contains("8000.001 us"), "{:?}", tick_checks.failed());

        let mut herds_over = at_limit;
        herds_over[98].cpu[Stage::Herds as usize] = Duration::from_nanos(500_001);
        let herds_refs: Vec<&_> = herds_over.iter().collect();
        let mut herds_checks = Checks::of_measured_run();
        world::hordes::judge_try_kind("test.herds", &herds_refs, 100, tick_limit, herds_limit, &mut herds_checks);
        assert_eq!(herds_checks.failed().len(), 1);
        assert!(herds_checks.failed()[0].contains("500.001 us"), "{:?}", herds_checks.failed());
    }

    #[test]
    fn idle_herds_judge_holds_limits_and_rejects_any_unfold_or_fold_activity() {
        use mork_server::stages::{HerdCounts, Stage};
        let (tick_limit, herds_limit) = (Duration::from_micros(5_000), world::hordes::HERDS_IDLE_P99_LIMIT);
        let idle: Vec<_> =
            (0..100).map(|i| make_herd_tick(i, tick_limit, herds_limit, HerdCounts::default())).collect();
        let refs: Vec<&_> = idle.iter().collect();

        let mut ok_checks = Checks::of_measured_run();
        let summary = world::hordes::judge_idle_herds("idle.ok", &refs, tick_limit, herds_limit, &mut ok_checks)
            .expect("summary");
        assert_eq!((summary.tick_p99, summary.herds_p99), (tick_limit, herds_limit));
        assert!(ok_checks.failed().is_empty(), "{:?}", ok_checks.failed());

        let mut over_tick = idle.clone();
        over_tick[98].busy_cpu = tick_limit + Duration::from_nanos(1);
        over_tick[99].busy_cpu = tick_limit + Duration::from_nanos(1);
        let over_tick_refs: Vec<&_> = over_tick.iter().collect();
        let mut over_tick_checks = Checks::of_measured_run();
        world::hordes::judge_idle_herds("idle.tick", &over_tick_refs, tick_limit, herds_limit, &mut over_tick_checks);
        assert_eq!(over_tick_checks.failed().len(), 1);
        assert!(over_tick_checks.failed()[0].contains("tick CPU"), "{:?}", over_tick_checks.failed());
        assert!(over_tick_checks.failed()[0].contains("5000.001 us"), "{:?}", over_tick_checks.failed());

        let mut over_herds = idle.clone();
        over_herds[98].cpu[Stage::Herds as usize] = herds_limit + Duration::from_nanos(1);
        over_herds[99].cpu[Stage::Herds as usize] = herds_limit + Duration::from_nanos(1);
        let over_refs: Vec<&_> = over_herds.iter().collect();
        let mut over_checks = Checks::of_measured_run();
        world::hordes::judge_idle_herds("idle.over", &over_refs, tick_limit, herds_limit, &mut over_checks);
        assert_eq!(over_checks.failed().len(), 1);
        assert!(over_checks.failed()[0].contains("100.001 us"), "{:?}", over_checks.failed());

        for activity in [
            HerdCounts { tries: 1, reads: 0, placed: 0, folded: 0, ..HerdCounts::default() },
            HerdCounts { tries: 0, reads: 0, placed: 1, folded: 0, ..HerdCounts::default() },
            HerdCounts { tries: 0, reads: 0, placed: 0, folded: 1, ..HerdCounts::default() },
        ] {
            let mut active = idle.clone();
            active[50].herds = activity;
            let active_refs: Vec<&_> = active.iter().collect();
            let mut active_checks = Checks::of_measured_run();
            world::hordes::judge_idle_herds("idle.active", &active_refs, tick_limit, herds_limit, &mut active_checks);
            assert_eq!(active_checks.failed().len(), 1, "expected failure for {activity:?}");
        }

        let mut empty_checks = Checks::of_measured_run();
        let empty = world::hordes::judge_idle_herds("idle.empty", &[], tick_limit, herds_limit, &mut empty_checks);
        assert!(empty.is_none());
        assert_eq!(empty_checks.failed().len(), 1);
    }

    #[test]
    fn table_occupancy_partition_enforces_424_live_floor() {
        use mork_server::stages::HerdCounts;
        use mork_server::stats::{MobState, MobStates};
        assert_eq!(world::hordes::TABLE_MIN_LIVE, 424);

        let placing = HerdCounts { tries: 4, reads: 32, placed: 1, folded: 0, ..HerdCounts::default() };
        let with_live = |tick, states| {
            let mut row = make_herd_tick(tick, Duration::from_micros(1_000), Duration::from_micros(50), placing);
            row.states = states;
            row
        };

        let sample = [
            with_live(1, MobStates::default().with(MobState::OnItsWay, 423)),
            with_live(2, MobStates::default().with(MobState::OnItsWay, 424)),
            with_live(3, MobStates::default().with(MobState::OnItsWay, 200).with(MobState::Far, 224)),
        ];
        let sample_refs: Vec<&_> = sample.iter().collect();
        let (kept, below) = world::hordes::partition_placing_by_occupancy(&sample_refs, world::hordes::TABLE_MIN_LIVE);
        let kept_ticks: Vec<u64> = kept.iter().map(|t| t.tick).collect();
        assert_eq!((kept_ticks, below), (vec![2, 3], 1));

        let full_state = MobStates::default().with(MobState::OnItsWay, 424);
        let short_state = MobStates::default().with(MobState::OnItsWay, 423);
        let need = world::hordes::REQUIRED_KIND_TICKS;
        let mut mixed: Vec<_> = (0..need as u64).map(|i| with_live(i + 1, full_state)).collect();
        mixed[need - 1].states = short_state;
        let mixed_refs: Vec<&_> = mixed.iter().collect();
        let (mixed_kept, mixed_below) =
            world::hordes::partition_placing_by_occupancy(&mixed_refs, world::hordes::TABLE_MIN_LIVE);
        assert_eq!((mixed_kept.len(), mixed_below), (need - 1, 1));

        let tick_limit = Duration::from_micros(10_000);
        let mut short_checks = Checks::of_measured_run();
        world::hordes::judge_try_kind(
            "table.short",
            &mixed_kept,
            need,
            tick_limit,
            world::hordes::HERDS_ACTIVE_P99_LIMIT,
            &mut short_checks,
        );
        assert_eq!(short_checks.failed().len(), 1);

        mixed[need - 1].states = full_state;
        let full_refs: Vec<&_> = mixed.iter().collect();
        let (full_kept, full_below) =
            world::hordes::partition_placing_by_occupancy(&full_refs, world::hordes::TABLE_MIN_LIVE);
        assert_eq!((full_kept.len(), full_below), (need, 0));
        let mut full_checks = Checks::of_measured_run();
        world::hordes::judge_try_kind(
            "table.full",
            &full_kept,
            need,
            tick_limit,
            world::hordes::HERDS_ACTIVE_P99_LIMIT,
            &mut full_checks,
        );
        assert!(full_checks.failed().is_empty(), "{:?}", full_checks.failed());
    }

    #[test]
    fn edge_distance_judge_holds_each_links_bound_and_min_seen() {
        use world::hordes::{EDGE_CLEAN, EDGE_IMPAIRED, Sighting, judge_edge_distances};
        let min_seen = world::hordes::EDGE_MIN_SEEN;
        // Each zombie on a tick of its own, then those `near` sets apart on the ticks they name.
        let flight = |near: &[(u64, f32)]| -> Vec<Sighting> {
            let far = (near.len()..min_seen).map(|tick| Sighting { tick: 1_000 + tick as u64, distance_m: 95.0 });
            near.iter().map(|&(tick, distance_m)| Sighting { tick, distance_m }).chain(far).collect()
        };
        let judge = |sightings: &[Sighting], bound, skipped| {
            let mut checks = Checks::of_measured_run();
            let verdict = judge_edge_distances("edge", sightings, bound, min_seen, skipped, &mut checks);
            (verdict, checks.failed().to_vec())
        };

        for (bound, skipped) in [(EDGE_CLEAN, 0), (EDGE_CLEAN, 2), (EDGE_IMPAIRED, 0)] {
            let exact = flight(&[(1, world::hordes::EDGE_MIN_DISTANCE_M)]);
            let (verdict, failed) = judge(&exact, bound, skipped);
            assert_eq!((verdict.seen, verdict.under_limit, verdict.near_ticks), (min_seen, 0, 0));
            assert!(verdict.min_m.is_some_and(|m| (m - 91.0).abs() < 1e-6));
            assert!(failed.is_empty(), "{failed:?}");
        }

        let (_, failed) = judge(&flight(&[])[1..], EDGE_CLEAN, 0);
        assert_eq!(failed.len(), 1, "{failed:?}");

        // Two ticks with several zombies each, down to the impaired link's bound, are what loss may add.
        let two = [(1, 89.0), (1, 89.5), (1, 90.9), (2, 88.0), (2, 90.0)];
        let (verdict, failed) = judge(&flight(&two), EDGE_IMPAIRED, 0);
        assert_eq!((verdict.under_limit, verdict.near_ticks), (0, 2));
        assert!(failed.is_empty(), "{failed:?}");
        let (verdict, failed) = judge(&flight(&[(1, 89.0), (2, 89.0), (2, 89.0), (3, 90.0)]), EDGE_IMPAIRED, 0);
        assert_eq!((verdict.under_limit, verdict.near_ticks, failed.len()), (0, 3, 1), "{failed:?}");
        let msg = &failed[0];
        assert!(msg.contains("4 zombies seen under 91 m on 3 ticks, more than the 2 allowed"), "{msg:?}");
        assert!(msg.contains("89.00 m") && !msg.contains("skipped"), "{msg:?}");

        let (verdict, failed) = judge(&flight(&[(1, 87.9)]), EDGE_IMPAIRED, 0);
        assert_eq!((verdict.under_limit, verdict.near_ticks, failed.len()), (1, 0, 1), "{failed:?}");
        assert!(failed[0].contains("under 88 m (nearest 87.90 m)"), "{failed:?}");

        let (verdict, failed) = judge(&flight(&[(1, 89.0)]), EDGE_CLEAN, 0);
        assert_eq!((verdict.under_limit, failed.len()), (1, 1), "{failed:?}");
        assert!(failed[0].contains("under 91 m (nearest 89.00 m)") && !failed[0].contains("skipped"), "{failed:?}");
        let (verdict, failed) = judge(&flight(&[(1, 89.0), (1, 90.0)]), EDGE_CLEAN, 2);
        assert_eq!((verdict.under_limit, failed.len()), (2, 1), "{failed:?}");
        let msg = &failed[0];
        assert!(msg.contains("2 zombies") && msg.contains("89.00 m") && msg.contains("skipped 2"), "{msg:?}");

        for bound in [EDGE_CLEAN, EDGE_IMPAIRED] {
            let (verdict, failed) = judge(&flight(&[(1, f32::NAN)]), bound, 0);
            assert_eq!((verdict.under_limit, failed.len()), (1, 1), "{failed:?}");
            assert!(verdict.min_m.is_some_and(|m| (m - 95.0).abs() < 1e-6));
            assert!(failed[0].contains("non-finite"), "{failed:?}");
        }
        let all_nan: Vec<Sighting> = (0..min_seen).map(|_| Sighting { tick: 1, distance_m: f32::NAN }).collect();
        let (verdict, failed) = judge(&all_nan, EDGE_CLEAN, 0);
        assert_eq!((verdict.under_limit, verdict.min_m, failed.len()), (min_seen, None, 1));
        assert!(failed[0].contains("non-finite"), "{failed:?}");

        let (verdict, failed) = judge(&flight(&[(1, -1.0)]), EDGE_CLEAN, 0);
        assert_eq!((verdict.under_limit, failed.len()), (1, 1), "{failed:?}");
        assert!(verdict.min_m.is_some_and(|m| (m + 1.0).abs() < 1e-6));
    }

    #[test]
    fn sight_tracker_counts_reappearances() {
        use world::hordes::SightTracker;
        let mut tracker = SightTracker::default();
        tracker.observe(1, &[((7, 1), 95.0)]);
        tracker.observe(2, &[((7, 1), 85.0)]);
        tracker.observe(3, &[]);
        tracker.observe(4, &[((7, 1), 80.0)]);
        let sighted = |tick, distance_m| world::hordes::Sighting { tick, distance_m };
        assert_eq!(tracker.sightings(), &[sighted(1, 95.0), sighted(4, 80.0)][..]);
        let mut checks = Checks::of_measured_run();
        let bound = world::hordes::EDGE_CLEAN;
        world::hordes::judge_edge_distances("reappear", tracker.sightings(), bound, 1, 0, &mut checks);
        assert_eq!(checks.failed().len(), 1, "{:?}", checks.failed());
    }

    #[test]
    fn chunk_log_judge_checks_tick_numbers_bounds_and_skipped_periods() {
        use mork_server::stages::{HerdCounts, TickStages};
        use world::hordes::{ChunkWindow, judge_chunk_log};
        fn win(chunk: usize, after_start: u64, before_end: u64, skipped: u64) -> ChunkWindow {
            ChunkWindow { chunk, after_start, before_end, skipped, capacity: 600 }
        }
        fn tick(t: u64) -> TickStages {
            make_herd_tick(t, Duration::ZERO, Duration::ZERO, HerdCounts::default())
        }
        fn ticks(range: RangeInclusive<u64>) -> Vec<TickStages> {
            range.map(tick).collect()
        }

        let gapped: Vec<_> = (1..=303).filter(|t| !(151..=153).contains(t)).map(tick).collect();
        assert_eq!(gapped.len(), 300);
        let mut gap_fail = Checks::of_measured_run();
        assert!(!judge_chunk_log("chunk.gap", &gapped, win(1, 0, 303, 0), &mut gap_fail));
        assert_eq!(gap_fail.failed().len(), 1, "{:?}", gap_fail.failed());
        let gap_msg = &gap_fail.failed()[0];
        assert!(gap_msg.contains("chunk 1") && gap_msg.contains("omitted 3"), "{gap_msg:?}");
        let mut gap_ok = Checks::of_measured_run();
        assert!(judge_chunk_log("chunk.gap_ok", &gapped, win(1, 0, 303, 3), &mut gap_ok));
        assert!(gap_ok.failed().is_empty(), "{:?}", gap_ok.failed());

        let mut empty_checks = Checks::of_measured_run();
        assert!(!judge_chunk_log("chunk.empty", &[], win(2, 0, 300, 0), &mut empty_checks));
        assert_eq!(empty_checks.failed().len(), 1, "{:?}", empty_checks.failed());
        assert!(empty_checks.failed()[0].contains("chunk 2"), "{:?}", empty_checks.failed());

        let full = ticks(1..=600);
        let mut full_checks = Checks::of_measured_run();
        assert!(!judge_chunk_log("chunk.full", &full, win(3, 0, 600, 0), &mut full_checks));
        assert_eq!(full_checks.failed().len(), 1, "{:?}", full_checks.failed());
        assert!(full_checks.failed()[0].contains("chunk 3"), "{:?}", full_checks.failed());

        let dup: Vec<_> = [100, 100, 101].into_iter().map(tick).collect();
        let mut dup_checks = Checks::of_measured_run();
        assert!(!judge_chunk_log("chunk.dup", &dup, win(4, 99, 101, 0), &mut dup_checks));
        assert_eq!(dup_checks.failed().len(), 1, "{:?}", dup_checks.failed());
        assert!(dup_checks.failed()[0].contains("chunk 4"), "{:?}", dup_checks.failed());

        let late = ticks(103..=402);
        let mut late_checks = Checks::of_measured_run();
        assert!(!judge_chunk_log("chunk.late", &late, win(5, 100, 402, 0), &mut late_checks));
        assert_eq!(late_checks.failed().len(), 1, "{:?}", late_checks.failed());
        assert!(late_checks.failed()[0].contains("started late"), "{:?}", late_checks.failed());

        let on_time = ticks(102..=402);
        let mut on_time_checks = Checks::of_measured_run();
        assert!(judge_chunk_log("chunk.on_time", &on_time, win(5, 100, 402, 0), &mut on_time_checks));
        assert!(on_time_checks.failed().is_empty(), "{:?}", on_time_checks.failed());

        let early = ticks(101..=399);
        let mut early_fail = Checks::of_measured_run();
        assert!(!judge_chunk_log("chunk.early", &early, win(6, 100, 400, 0), &mut early_fail));
        assert_eq!(early_fail.failed().len(), 1, "{:?}", early_fail.failed());
        assert!(early_fail.failed()[0].contains("ended early"), "{:?}", early_fail.failed());

        let mut early_ok = Checks::of_measured_run();
        assert!(judge_chunk_log("chunk.early_ok", &early, win(6, 100, 400, 1), &mut early_ok));
        assert!(early_ok.failed().is_empty(), "{:?}", early_ok.failed());

        for (label, range, after_start, before_end) in [
            ("chunk.pause_start", 101..=400, 110, 400),
            ("chunk.pause_end", 101..=410, 100, 400),
            ("chunk.pause_both", 101..=410, 110, 400),
        ] {
            let log = ticks(range);
            let mut checks = Checks::of_measured_run();
            assert!(judge_chunk_log(label, &log, win(7, after_start, before_end, 0), &mut checks));
            assert!(checks.failed().is_empty(), "{label}: {:?}", checks.failed());
        }
    }

    /// The lowest of seven runs of the new ground on the reference machine is within the floor of one run, and the share
    /// of the trial's ground is not.
    #[test]
    fn one_run_of_l512_passes_on_a_good_ground_and_fails_on_the_trials() {
        for (share, holds) in [(Some(0.1552), true), (Some(world::TRIAL_SITES_SHARE), false), (None, false)] {
            let mut checks = Checks::of_measured_run();
            world::check_full_share("l512", share, world::SITES_SHARE_LEAST, &mut checks);
            assert_eq!(checks.failed().is_empty(), holds, "{share:?}: {:?}", checks.failed());
        }
    }

    #[test]
    fn the_dearest_hundredth_of_ticks_is_told_beside_as_many_about_the_middle() {
        use mork_server::stages::HerdCounts;
        // Dear ticks lie scattered, so their order in the log tells nothing.
        let log: Vec<_> = (0..301_u64)
            .map(|tick| {
                let herds_cpu = Duration::from_micros(tick * 8 % 301);
                make_herd_tick(tick, Duration::ZERO, herds_cpu, HerdCounts::default())
            })
            .collect();
        let costs: [Vec<u128>; 2] = world::hordes::dearest_and_middle(&log).map(|ticks| {
            ticks.iter().map(|tick| tick.cpu[mork_server::stages::Stage::Herds as usize].as_micros()).collect()
        });
        let wanted = [vec![297, 298, 299, 300], vec![148, 149, 150, 151]];
        assert_eq!(costs, wanted);
    }

    #[test]
    fn no_ground_judge_requires_read_budget_and_ground_only_refusals() {
        use mork_server::herd_bench::{MAX_READS_PER_SPOT, MAX_READS_PER_TICK, MAX_TRIES_PER_TICK};
        use mork_server::stages::HerdCounts;
        use mork_server::stats::HerdRefusals;
        assert_eq!(world::hordes::NO_GROUND_MIN_READS, MAX_READS_PER_TICK - MAX_READS_PER_SPOT);

        let tick_limit = Duration::from_micros(10_000);
        let need = world::hordes::REQUIRED_KIND_TICKS;
        let refused_tick = |tick, tries, reads, refused| {
            let herds = HerdCounts { tries, reads, placed: 0, folded: 0, refused };
            make_herd_tick(tick, Duration::from_micros(1_000), Duration::from_micros(50), herds)
        };
        let ground_only = HerdRefusals { no_ground: 5, in_block: 3, ..HerdRefusals::default() };
        let valid_window =
            |reads| -> Vec<_> { (0..need as u64).map(|i| refused_tick(i + 1, 8, reads, ground_only)).collect() };

        for reads in [MAX_READS_PER_TICK, world::hordes::NO_GROUND_MIN_READS + 1] {
            let mut checks = Checks::of_measured_run();
            world::hordes::judge_no_ground_ticks(&valid_window(reads), tick_limit, &mut checks);
            assert!(checks.failed().is_empty(), "reads={reads}: {:?}", checks.failed());
        }

        let one_spot = HerdRefusals { no_ground: 1, ..HerdRefusals::default() };
        let mut early = valid_window(MAX_READS_PER_TICK);
        early.push(refused_tick(need as u64 + 1, 1, 40, one_spot));
        let mut early_checks = Checks::of_measured_run();
        world::hordes::judge_no_ground_ticks(&early, tick_limit, &mut early_checks);
        assert_eq!(early_checks.failed().len(), 1);
        assert!(early_checks.failed()[0].contains("stopped early"), "{:?}", early_checks.failed());

        let mut at_floor = valid_window(MAX_READS_PER_TICK);
        at_floor[need - 1] = refused_tick(need as u64, 1, world::hordes::NO_GROUND_MIN_READS, one_spot);
        let mut floor_checks = Checks::of_measured_run();
        world::hordes::judge_no_ground_ticks(&at_floor, tick_limit, &mut floor_checks);
        assert_eq!(floor_checks.failed().len(), 2, "{:?}", floor_checks.failed());
        assert!(floor_checks.failed().iter().any(|m| m.contains("stopped early")), "{:?}", floor_checks.failed());
        assert!(floor_checks.failed().iter().any(|m| m.contains("fewer than")), "{:?}", floor_checks.failed());

        let try_cap_refused = HerdRefusals { no_ground: u64::from(MAX_TRIES_PER_TICK), ..HerdRefusals::default() };
        let mut try_capped = valid_window(MAX_READS_PER_TICK);
        try_capped[need - 1] = refused_tick(need as u64, MAX_TRIES_PER_TICK, 64, try_cap_refused);
        let mut cap_checks = Checks::of_measured_run();
        world::hordes::judge_no_ground_ticks(&try_capped, tick_limit, &mut cap_checks);
        assert_eq!(cap_checks.failed().len(), 1, "{:?}", cap_checks.failed());
        assert!(cap_checks.failed()[0].contains("fewer than"), "{:?}", cap_checks.failed());

        for non_ground in [
            HerdRefusals { reads: 1, no_ground: 4, in_block: 3, ..HerdRefusals::default() },
            HerdRefusals { player: 1, no_ground: 4, in_block: 3, ..HerdRefusals::default() },
            HerdRefusals { body: 1, no_ground: 4, in_block: 3, ..HerdRefusals::default() },
            HerdRefusals { changed_ground: 1, no_ground: 4, in_block: 3, ..HerdRefusals::default() },
            HerdRefusals { no_slot: 1, no_ground: 4, in_block: 3, ..HerdRefusals::default() },
        ] {
            let mut tainted = valid_window(MAX_READS_PER_TICK);
            tainted[0] = refused_tick(1, 8, MAX_READS_PER_TICK, non_ground);
            let mut checks = Checks::of_measured_run();
            world::hordes::judge_no_ground_ticks(&tainted, tick_limit, &mut checks);
            assert_eq!(checks.failed().len(), 2, "{non_ground:?}: {:?}", checks.failed());
            assert!(checks.failed().iter().any(|m| m.contains("non-ground")), "{:?}", checks.failed());
            assert!(checks.failed().iter().any(|m| m.contains("ground refusals")), "{:?}", checks.failed());
        }

        let short_refused = HerdRefusals { no_ground: 4, in_block: 3, ..HerdRefusals::default() };
        let mut mismatch = valid_window(MAX_READS_PER_TICK);
        mismatch[0] = refused_tick(1, 8, MAX_READS_PER_TICK, short_refused);
        let mut mismatch_checks = Checks::of_measured_run();
        world::hordes::judge_no_ground_ticks(&mismatch, tick_limit, &mut mismatch_checks);
        assert_eq!(mismatch_checks.failed().len(), 2, "{:?}", mismatch_checks.failed());
        assert!(
            mismatch_checks.failed().iter().any(|m| m.contains("do not match total tries")),
            "{:?}",
            mismatch_checks.failed()
        );
    }

    #[test]
    fn table_full_unfold_judge_enforces_exact_actor_table_hold() {
        use mork_core::actors::position::MorkPosition;
        use mork_server::ActorHandle;
        use mork_server::stages::HerdPlacement;
        use mork_server::stats::HerdStats;
        use world::hordes::{
            TABLE_FULL_HERD_SIZE, TABLE_FULL_UNFOLD_SLACK_TICKS, TableFullObservation, first_reusable_tick,
            judge_table_full_unfold,
        };
        fn obs_for(freed_on: Option<u64>, placements: &[HerdPlacement]) -> TableFullObservation<'_> {
            let final_stats =
                HerdStats { unfolded: 1, live: 1, folded: TABLE_FULL_HERD_SIZE - 1, ..HerdStats::default() };
            TableFullObservation {
                freed_on,
                expiry_ticks: 48,
                kept_ticks: 123,
                stage_capacity: 300,
                placements,
                placements_dropped: 0,
                final_stats,
            }
        }
        assert_eq!(first_reusable_tick(102, 48), 151);

        let place = |tick| HerdPlacement { tick, mob: ActorHandle::NONE, position: MorkPosition::default() };
        let upper = 151 + TABLE_FULL_UNFOLD_SLACK_TICKS;
        for (tick, ok) in [(149, false), (150, false), (151, true), (upper, true), (upper + 1, false)] {
            let one = [place(tick)];
            let mut checks = Checks::of_measured_run();
            judge_table_full_unfold(&obs_for(Some(102), &one), &mut checks);
            assert_eq!(checks.failed().is_empty(), ok, "tick={tick}: {:?}", checks.failed());
            if !ok {
                assert_eq!(checks.failed().len(), 1, "tick={tick}: {:?}", checks.failed());
            }
        }

        let one = [place(151)];
        let mut no_drop = Checks::of_measured_run();
        judge_table_full_unfold(&obs_for(None, &one), &mut no_drop);
        assert_eq!(no_drop.failed().len(), 1, "{:?}", no_drop.failed());
        assert!(no_drop.failed()[0].contains("live-mob drop"), "{:?}", no_drop.failed());

        let two = [place(151), place(152)];
        for placements in [&[][..], &two[..]] {
            let mut checks = Checks::of_measured_run();
            judge_table_full_unfold(&obs_for(Some(102), placements), &mut checks);
            assert_eq!(checks.failed().len(), 1, "len={}: {:?}", placements.len(), checks.failed());
        }

        let mut saturated = Checks::of_measured_run();
        judge_table_full_unfold(&TableFullObservation { kept_ticks: 300, ..obs_for(Some(102), &one) }, &mut saturated);
        assert_eq!(saturated.failed().len(), 1, "{:?}", saturated.failed());

        let mut dropped = Checks::of_measured_run();
        judge_table_full_unfold(
            &TableFullObservation { placements_dropped: 1, ..obs_for(Some(102), &one) },
            &mut dropped,
        );
        assert_eq!(dropped.failed().len(), 1, "{:?}", dropped.failed());
    }

    #[test]
    fn join_placement_judge_excludes_96m_box_from_admit_tick_onward() {
        use mork_core::actors::position::MorkPosition;
        use mork_server::ActorHandle;
        use mork_server::stages::HerdPlacement;
        let joiner = MorkPosition::at_metres([100.0, 10.0, 200.0]).expect("joiner in world");
        let admit_tick = 500;
        let place = |tick, x, z| HerdPlacement {
            tick,
            mob: ActorHandle::NONE,
            position: MorkPosition::at_metres([x, 10.0, z]).expect("spot in world"),
        };

        // Pre-admit placement right on the joiner is ignored; post-admit placements past 96 m pass.
        let valid = [place(499, 100.0, 200.0), place(500, 196.1, 200.0), place(505, 100.0, 297.0)];
        let mut ok_checks = Checks::of_measured_run();
        let (checked, min_m) =
            world::hordes::judge_join_placements("join.ok", &valid, admit_tick, &joiner, &mut ok_checks);
        assert_eq!(checked, 2);
        assert!(min_m.is_some_and(|m| (m - 96.1).abs() < 1e-2));
        assert!(ok_checks.failed().is_empty(), "{:?}", ok_checks.failed());

        // Exact 96.0 m boundary at `admit_tick` is still inside the closed exclusion box and must fail.
        let on_edge = [place(500, 196.0, 200.0)];
        let mut edge_checks = Checks::of_measured_run();
        world::hordes::judge_join_placements("join.edge", &on_edge, admit_tick, &joiner, &mut edge_checks);
        assert_eq!(edge_checks.failed().len(), 1);

        // Placement strictly inside 96 m after `admit_tick` must fail.
        let inside = [place(501, 150.0, 210.0)];
        let mut inside_checks = Checks::of_measured_run();
        world::hordes::judge_join_placements("join.inside", &inside, admit_tick, &joiner, &mut inside_checks);
        assert_eq!(inside_checks.failed().len(), 1);
    }

    /// The figures of the run's server that only its whole life gives: what its cuts cost, and the longest a
    /// standing mob waited for a due turn's reads in the reduced round, a maximum that no phase has a share of.
    fn lifetime(stats: &ServerStats) {
        cuts("run.checkpoint", stats);
        report("run.mobs.check_wait_longest", stats.mob_check_wait_longest_ticks, "ticks");
    }

    /// What the server's running and final cuts cost, as `name`'s figures: how many were published,
    /// the most chunk slots one copied, the bytes they wrote and failures, and the dearest cut's
    /// capture on the sim, writer duration and the age of the confirmed cut it replaced. Spans are in
    /// seconds, as a span the run times once is, which the comparison shows and never flags.
    fn cuts(name: &str, stats: &ServerStats) {
        report(&format!("{name}.cuts"), stats.checkpoint_writer_wall.count(), "cuts");
        report(&format!("{name}.chunks"), stats.checkpoint_refreshed_max, "chunks");
        report(&format!("{name}.bytes"), stats.checkpoint_bytes, "bytes");
        report(&format!("{name}.failures"), stats.checkpoint_failures, "cuts");
        report(&format!("{name}.capture.cpu"), stats.checkpoint_capture_cpu.max().as_secs_f64(), "s");
        report(&format!("{name}.writer.wall"), stats.checkpoint_writer_wall.max().as_secs_f64(), "s");
        report(&format!("{name}.age"), stats.checkpoint_age.max().as_secs_f64(), "s");
    }

    /// Runs the phase `name`, and reports the server's figures over it; the ticks it counted.
    fn measured(server: &Server, name: &str, run: impl FnOnce()) -> u64 {
        measured_over(server, name, run).0
    }

    /// `measured`, with the numbers of the ticks the figures are of, from the same two readings.
    fn measured_over(server: &Server, name: &str, run: impl FnOnce()) -> (u64, RangeInclusive<u64>) {
        let before = server.stats();
        phase(name, Measuring, run);
        let after = server.stats();
        (ticks(name, &before, &after), before.last_tick() + 1..=after.last_tick())
    }

    /// The server's tick figures between two readings of its stats, as the phase `name`'s; the ticks
    /// counted between them.
    fn ticks(name: &str, before: &ServerStats, after: &ServerStats) -> u64 {
        let cpu = after.busy_cpu.since(&before.busy_cpu);
        let counted = cpu.count();
        let (share, at) = if counted >= TICKS_FOR_A_P99 { (0.99, "p99") } else { (0.95, "p95") };
        let micros = |distribution: Distribution| distribution.percentile(share).as_micros();
        report(&format!("{name}.ticks"), counted, "ticks");
        // A phase long enough for a p99 gives its p95 beside it: the figure of a shorter one.
        if at == "p99" {
            report(&format!("{name}.tick.cpu.p95"), cpu.percentile(0.95).as_micros(), "us");
        }
        report(&format!("{name}.tick.cpu.{at}"), micros(cpu), "us");
        // wall: measure
        report(&format!("{name}.tick.wall.{at}"), micros(after.busy_wall.since(&before.busy_wall)), "us");
        // wall: measure
        report(&format!("{name}.tick.lateness.{at}"), micros(after.lateness.since(&before.lateness)), "us");
        // wall: measure
        report(&format!("{name}.load_overruns"), after.load_overruns - before.load_overruns, "loads");
        // wall: measure
        report(&format!("{name}.missed_ticks"), after.missed_ticks - before.missed_ticks, "ticks");
        let work = after.generation_work.since(&before.generation_work);
        report(&format!("{name}.generation.work.p99"), work.percentile(0.99).as_micros(), "us");
        counted
    }

    /// Column of the search fixture for the desk's spawn stress shapes, in the spawn's square: the interior of a chunk
    /// column far from the crowd and from `in_a_fresh_chunk`, so all 27 columns of the window fit in one chunk column
    /// (~65 chunks, well within `max_edited_chunks`).
    fn fixture() -> [i32; 2] {
        in_the_spawn_square(28 * 16 + 8, 60 * 16 + 8)
    }

    /// The columns either side of its own that a mob's place is looked for in on facets.
    const FACETED_MOB_SEARCH: i32 = 5;

    /// What a failing spawn at the fixture is to have tried.
    #[derive(Clone, Copy)]
    struct FailedSearch {
        hunter: u8,
        places: u32,
        /// The columns read down to the seed's top, which the search on facets does not count.
        columns: Option<u32>,
    }

    impl FailedSearch {
        fn check(self, tally: mork_server::SearchTally) {
            assert_eq!(tally.places_tried, self.places, "every place of the window is tried");
            if let Some(columns) = self.columns {
                assert_eq!(tally.columns_to_seed_top, columns);
                assert!(tally.steps >= columns * 100);
            }
        }
    }

    /// Lays the search fixture (DESIGN, The fixture) through the desk before the measured rounds so
    /// setup is not counted in `desk`'s figures.
    fn lay_spawn_fixture(server: &Server) -> FailedSearch {
        let shared = support::shared();
        let hunter = support::straight_kind();
        let habitus = shared.actors().habitus_table();
        let habitus = habitus.of(hunter).expect("hunter habitus");
        let reach = mork_core::movement::reach_columns(habitus);
        let ground = support::ground::here(support::server_content().world.terrain_seed);
        let search = if ground.faceted() { FACETED_MOB_SEARCH } else { 2 * reach + 1 };
        #[allow(clippy::cast_possible_truncation)]
        let tall = (habitus.height / mork_core::world::coords::VOXEL_METRES).ceil().max(1.0) as i32;
        let [x, z] = fixture();
        let mut voxels = Vec::new();
        for cz in (z - reach)..=(z + reach) {
            for cx in (x - search - reach)..=(x + search + reach) {
                let seed_top = ground.top(cx, cz);
                let mut y = mork_core::world::coords::MAX_Y - 1;
                while y > seed_top {
                    voxels.push(VoxelPos::new(cx, y, cz));
                    y -= tall;
                }
            }
        }
        support::fill(server, &voxels, support::rock());
        let expected_places = u32::try_from(2 * search + 1).expect("positive");
        let columns = u32::try_from((2 * (search + reach) + 1) * (2 * reach + 1)).expect("positive");
        FailedSearch { hunter, places: expected_places, columns: (!ground.faceted()).then_some(columns) }
    }

    /// A measured stress shape of the desk (not a proof that no tick can overrun): a tick's worth of
    /// fresh-chunk edits, made together so that they share a tick, `EDIT_ROUNDS` times
    /// (D-6SOY4R5SXJMLFWWL).
    fn desk_edits(server: &Server, checks: &mut Checks) {
        // What a player places, in the air over the land (`FRESH_HEIGHT`), where the generator has put nothing: an
        // edit to what is there already costs nothing.
        let (placed, unasked) = (support::placed_block(), server.stats());
        let at_once = support::desk_requests_per_tick();
        let at_once_i32 = i32::try_from(at_once).expect("a small cap");
        for round in 0..EDIT_ROUNDS {
            let voxels: Vec<_> = (0..at_once_i32).map(|n| in_a_fresh_chunk(round * at_once_i32 + n)).collect();
            support::fill(server, &voxels, placed);
        }
        let after = server.stats();
        let changed = world::edits_between(&unasked, &after, EditCause::Desk);
        report("desk.edits.desk_voxels", changed, "voxels");
        let asked = u64::from(EDIT_ROUNDS.unsigned_abs() * at_once);
        checks.check("desk.edits", changed == asked, || {
            format!("the desk asked for {asked} edits and {changed} voxels changed")
        });
        let cpu = after.busy_cpu.since(&unasked.busy_cpu).total();
        let per_edit = cpu / (EDIT_ROUNDS.unsigned_abs() * at_once);
        report("desk.cpu_per_edit", per_edit.as_micros(), "us");
        report("desk.full_tick.cpu", (per_edit * at_once).as_micros(), "us");
    }

    /// Two more, `DESK_ROUNDS` times each: failing spawns at the search fixture, as many as a tick's
    /// budget holds at the spawn's weight, and those spawns with the edits the budget has left
    /// (D-6SOY4R5SXJMLFWWL; slice/zombie DESIGN, What is measured).
    fn desk_spawns(server: &Server, fixture_search: FailedSearch, returner: WalledIn, checks: &mut Checks) {
        let unspawned = server.stats();
        let (hunter, [x, z]) = (fixture_search.hunter, fixture());
        let (placed, at_once) = (support::placed_block(), support::desk_requests_per_tick());
        let rounds = DESK_ROUNDS.unsigned_abs();
        // The failing spawns a tick's budget holds, at the fixture.
        let spawns = at_once / support::desk_spawn_weight();
        let before_spawns = server.stats().busy_cpu;
        let batch: Vec<usize> = (0..spawns as usize).collect();
        for _ in 0..DESK_ROUNDS {
            let replies = support::read_together(&batch, |_| server.spawn_mob(hunter, x, z, 0.0));
            for (i, reply) in replies.into_iter().enumerate() {
                match reply {
                    Err(mork_server::SpawnMobError::NoPlace(tally)) => {
                        if i == 0 {
                            fixture_search.check(tally);
                        }
                    }
                    other => panic!("expected fixture spawn to fail with NoPlace, got {other:?}"),
                }
            }
        }
        let cpu_spawns = server.stats().busy_cpu.since(&before_spawns).total();
        let per_spawn = cpu_spawns / (rounds * spawns);
        report("desk.cpu_per_failed_spawn", per_spawn.as_micros(), "us");
        report("desk.spawn_fail.full_tick.cpu", (per_spawn * spawns).as_micros(), "us");

        // Those spawns together with the fresh-chunk edits the budget has left.
        let edits = at_once - spawns * support::desk_spawn_weight();
        let edits_i32 = i32::try_from(edits).expect("a small cap");
        // Past the chunks the edits' own phase took.
        let base_chunk = EDIT_ROUNDS * i32::try_from(at_once).expect("a small cap");
        let before_mix = server.stats();
        for round in 0..DESK_ROUNDS {
            let ops: Vec<Option<VoxelPos>> = (0..spawns + edits)
                .map(|n| {
                    if n < spawns {
                        None
                    } else {
                        let k = i32::try_from(n - spawns).expect("small");
                        Some(in_a_fresh_chunk(base_chunk + round * edits_i32 + k))
                    }
                })
                .collect();
            let results = support::read_together(&ops, |op| match op {
                None => match server.spawn_mob(hunter, x, z, 0.0) {
                    Err(mork_server::SpawnMobError::NoPlace(tally)) => Some(tally),
                    other => panic!("expected mix spawn to fail with NoPlace, got {other:?}"),
                },
                Some(at) => {
                    server.edit(*at, placed).expect("mix edit allowed");
                    None
                }
            });
            let tally = results[0].expect("first mix item was a spawn");
            fixture_search.check(tally);
        }
        let after_mix = server.stats();
        let changed = world::edits_between(&before_mix, &after_mix, EditCause::Desk);
        report("desk.spawns.desk_voxels", changed, "voxels");
        let asked = u64::from(DESK_ROUNDS.unsigned_abs() * edits);
        checks.check("desk.spawns", changed == asked, || {
            format!("the desk asked for {asked} edits and {changed} voxels changed")
        });
        let cpu_mix = after_mix.busy_cpu.since(&before_mix.busy_cpu).total();
        report("desk.spawn_edit_mix.full_tick.cpu", (cpu_mix / rounds).as_micros(), "us");
        come_back_beside_failing_spawns(server, hunter, returner, checks);
        let after = server.stats();
        check_whole_ticks("desk.spawns", &unspawned, &after, checks);
    }

    /// The most one tick of the desk's spawns may take, and none is to be missed.
    fn check_whole_ticks(phase: &str, before: &ServerStats, after: &ServerStats, checks: &mut Checks) {
        let (longest, limit) = (after.busy_cpu.since(&before.busy_cpu).max(), support::tick_budget());
        // wall: measure
        let missed = after.missed_ticks - before.missed_ticks;
        report(&format!("{phase}.tick.cpu.longest"), longest.as_micros(), "us");
        checks.check_measured(phase, missed == 0 && longest <= limit, || {
            format!("{missed} ticks missed, and the longest took {longest:?} of {limit:?}")
        });
    }

    /// The columns either side of a returning player's own that the walls about it stand in, and their height.
    const WALL_AROUND: i32 = 1;
    const WALL_HIGH: i32 = 5;

    /// The callers that keep a failing spawn queued at the desk while a player comes back: more than the ticks a
    /// caller can be late by, at one spawn a tick.
    const SPAWN_CALLERS: u32 = 4;

    /// The fewest ticks the spawns a tick are counted over.
    const FED_TICKS: u64 = 10;

    /// A player that left and whose place the desk has since built over.
    struct WalledIn {
        client: ScriptedClient,
        walls: Vec<VoxelPos>,
        /// The layer over the walls.
        over: i32,
    }

    fn stand_in(client: &mut ScriptedClient, server: &Server) -> [i32; 3] {
        client.enter(server.local_addr());
        client.begin_world(&SPEC);
        client.pump_until("the player to stand", |view| view.player.tick > 0 && view.player.grounded != 0);
        client.player().told_position.voxel()
    }

    /// Joins a player, has it leave, and walls in where it stood.
    fn wall_a_player_in(server: &Server) -> WalledIn {
        let seated = server.stats().seats_taken;
        let mut client = ScriptedClient::start(None);
        let [x, y, z] = stand_in(&mut client, server);
        leave(&mut client, server, seated);
        let around = -WALL_AROUND..=WALL_AROUND;
        let walls: Vec<VoxelPos> = around
            .clone()
            .flat_map(|dx| around.clone().map(move |dz| (x + dx, z + dz)))
            .flat_map(|(x, z)| (y..y + WALL_HIGH).map(move |y| VoxelPos::new(x, y, z)))
            .collect();
        support::fill(server, &walls, support::rock());
        WalledIn { client, walls, over: y + WALL_HIGH }
    }

    fn leave(client: &mut ScriptedClient, server: &Server, seated: u64) {
        client.disconnect();
        client.pump_until("the session to close", |view| view.state == MorkConnState::Closed);
        client.end_world();
        wait_for("the seat to be free", || server.stats().seats_taken, |&taken| taken == seated);
    }

    /// One tick holds a failing spawn of the desk and a player that comes back into walls: the desk always has such a
    /// spawn waiting while the player returns, so whichever tick places the player serves one too.
    fn come_back_beside_failing_spawns(server: &Server, hunter: u8, returner: WalledIn, checks: &mut Checks) {
        let WalledIn { mut client, walls, over } = returner;
        let ([x, z], seated) = (fixture(), server.stats().seats_taken);
        let (stop, failed) = (AtomicBool::new(false), AtomicU64::new(0));
        let (ticks, spawned, [_, y, _]) = std::thread::scope(|scope| {
            let _stop = StopOnDrop(&stop);
            for _ in 0..SPAWN_CALLERS {
                scope.spawn(|| {
                    while !stop.load(Ordering::Relaxed) {
                        match server.spawn_mob(hunter, x, z, 0.0) {
                            Err(mork_server::SpawnMobError::NoPlace(_)) => failed.fetch_add(1, Ordering::Relaxed),
                            other => panic!("expected the spawn to fail with NoPlace, got {other:?}"),
                        };
                    }
                });
            }
            // The window opens on a desk at work.
            wait_for("the desk to spawn", || failed.load(Ordering::Relaxed), |&n| n > 0);
            let (before, answered) = (server.stats(), failed.load(Ordering::Relaxed));
            let stood = stand_in(&mut client, server);
            // Long enough to show that the desk was given a spawn a tick, whichever of them placed the player.
            let fed = |stats: &ServerStats| stats.ticks >= before.ticks + FED_TICKS;
            wait_for("the desk to go on spawning", || server.stats(), fed);
            let after = server.stats();
            (after.ticks - before.ticks, failed.load(Ordering::Relaxed) - answered, stood)
        });
        report("desk.spawns.rejoin_ticks", ticks, "ticks");
        report("desk.spawns.rejoin_failed", spawned, "spawns");
        // The window's two ends each read the ticks and the replies an instant apart.
        checks.check("desk.spawns", spawned + 2 >= ticks, || {
            format!("{spawned} spawns failed over the {ticks} ticks a player came back in: not one a tick")
        });
        checks.check("desk.spawns", y >= over, || format!("the returning player stands at {y}, inside its walls"));
        leave(&mut client, server, seated);
        support::fill(server, &walls, AIR);
    }

    /// The server's block, sized from its capacities, and what a seat, a character kept and an edited
    /// chunk the store has room for add to it.
    fn report_block() {
        let block = block_with(|_| {});
        report("server.block", block, "bytes");
        report(
            "server.block.per_seat",
            block_with(|content| {
                content.capacity.players += 1;
                content.capacity.actors += 1;
            }) - block,
            "bytes",
        );
        // A slot the told wire's hold keeps back is a slot all the same, and some tables grow
        // faster than the slots (the verdicts by their square), so the headroom
        // (`world::HORDE_HEADROOM`) is priced as a whole, over the slots the largest horde and the
        // players need, which is the table the world scenario raises it on.
        let horde = world::HORDES.into_iter().max().expect("a horde");
        let needed = support::server_content().capacity.players + u32::try_from(horde).expect("a few mobs");
        let headroom = u32::try_from(world::HORDE_HEADROOM).expect("a few slots");
        report(
            &format!("server.block.horde_headroom_over_{needed}_actor_slots"),
            block_with(|content| content.capacity.actors = needed + headroom)
                - block_with(|content| content.capacity.actors = needed),
            "bytes",
        );
        report("server.block.per_character", block_with(|content| content.capacity.characters += 1) - block, "bytes");
        // The tables round their slots up to a power of two, so a chunk's cost is the mean over a
        // span that keeps the ratio: the store's chunks against half as many.
        let edited = support::server_content().world.max_edited_chunks;
        let halved = block_with(|content| content.world.max_edited_chunks = edited / 2);
        let spare = usize::try_from(edited - edited / 2).expect("a few chunks");
        report("server.block.per_edited_chunk", (block - halved) / spare, "bytes");
    }

    /// The block's bytes for the content as `change` makes it.
    fn block_with(change: impl FnOnce(&mut ServerContent)) -> usize {
        let mut content = support::server_content();
        change(&mut content);
        mork_server::block_bytes(
            &content.config(),
            &support::shared().actors().habitus_table(),
            &support::shared().actors().hunt_table(),
            &support::shared().actors().herd_table(),
            &support::shared().items().spawn_kit(),
            support::shared().payload().len(),
            // A released server's, which keeps no stages.
            0,
            support::shared().map().filter(|_| support::shared().worldgen().is_faceted()).as_ref(),
        )
    }
}

/// The predicted walk's acceptance route, clean and impaired, in a file of its own.
#[path = "world/predicted_walk.rs"]
mod predicted_walk;

#[path = "world/far_turns.rs"]
mod far_turns;
#[path = "world/map_squares.rs"]
mod map_squares;

#[path = "world/square_table.rs"]
mod square_table;

#[path = "world/driver_halts.rs"]
mod driver_halts;

#[path = "world/map_chunk.rs"]
mod map_chunk;

#[path = "world/siege_ground.rs"]
mod siege_ground;

#[path = "world/floors.rs"]
mod floors;

/// The players trial's rung (slice/limits): `MORK_TRIAL_PLAYERS` players seated, all but the last
/// walking one shared circle, jumping, so that each sees all the others, which is the worst case
/// for replication and what grows with the count. The terrain stops some walkers short of their
/// places, where they go on jumping; the window fails the test unless every player stays within
/// the others' interest all the same. The last joins among the others as a player opening the
/// client's view distance (`join_and_open`), then stands at the circle's centre, its view held
/// still, so that its stream adds nothing the count does not. The window opens once that view is
/// drawn again and the ground around every player held, and is read as the difference of the
/// server's counters around it and judged by the budgets the measured run judges (trials.json):
/// the sim thread's CPU on a tick, the steady send rate to the busiest player, and the busiest
/// uplink raised to one input a tick. The wall-time
/// counters, ticks missed and loads waited for, are what a loaded host breaks (D-XZPKTZAKR3B25SHE),
/// so a rung that breaks on them alone is host-bound. The verdict is the run's to print, not the
/// test's to fail: a rung that breaks is a figure, and the test fails only on what makes the
/// figures wrong. One rung a process, run by name through `scripts/world.sh`.
#[test]
#[ignore = "a trial's rung, run by name with MORK_TRIAL_PLAYERS (scripts/world.sh)"]
fn players_limit() {
    /// The longest the players are given to walk to the circle from where they were seated.
    const GATHER_LIMIT: Duration = Duration::from_secs(30);
    /// The window, as long as a drawn trial's (content/sets/trial.ts).
    const WINDOW: Duration = Duration::from_secs(20);
    let players: u32 = std::env::var("MORK_TRIAL_PLAYERS")
        .expect("MORK_TRIAL_PLAYERS names the rung's players")
        .parse()
        .expect("MORK_TRIAL_PLAYERS is a count");
    let (server, mut seated, mut viewer, opened) = players_trial::seat(players);
    let (joined, tail) = (opened.join.wall(), opened.meshing_tail.wall());
    let circle = players_trial::Circle::around(&mut viewer, &mut seated);
    let all = seated.len() + 1;
    let mut gathered = 0;
    // wall: measure
    while gathered < all && circle.started.elapsed() < GATHER_LIMIT {
        (gathered, _) = circle.step(&mut seated, &mut viewer);
    }
    // The viewer's view distance, moved to the centre, drawn again, and the ground around every
    // player held, before the window opens, so that no load the walk set off lands in it.
    let mut drawing = HangGuard::start();
    loop {
        let world = viewer.view().world;
        if world::is_drawn(&world) && server.stats().residency_settled {
            break;
        }
        drawing.saw(world::drawn(&world));
        drawing.check("the viewer's view distance to be drawn again at the centre, and the ground held");
        circle.step(&mut seated, &mut viewer);
    }

    // Each sees all the others only while every one stands within the others' interest, which is
    // checked on every step of the window.
    let interest_m = support::server_content().world.interest.horizontal_m;
    let (gathered, farthest_opened) = circle.step(&mut seated, &mut viewer);
    let inputs_sent = |seated: &[ScriptedClient], viewer: &ScriptedClient| -> Vec<_> {
        seated.iter().chain([viewer]).map(|player| (player.identity(), player.inputs_sent())).collect()
    };
    let sent_before = inputs_sent(&seated, &viewer);
    let (before, cpu_before) = (server.stats(), players_trial::process_cpu());
    let window = Instant::now(); // wall: measure
    let (mut fewest, mut farthest) = (gathered, farthest_opened);
    // wall: measure
    while window.elapsed() < WINDOW {
        let (there, apart) = circle.step(&mut seated, &mut viewer);
        (fewest, farthest) = (fewest.min(there), farthest.max(apart));
    }
    let (after, cpu_after) = (server.stats(), players_trial::process_cpu());
    server.stop();
    assert!(
        2.0 * f64::from(farthest) <= f64::from(interest_m),
        "a player stood {farthest} m from the circle's centre, so some did not see one another within {interest_m} m"
    );

    let ticks = after.ticks - before.ticks;
    let sent: Vec<_> =
        inputs_sent(&seated, &viewer).iter().zip(sent_before).map(|(&(of, now), (_, then))| (of, now - then)).collect();
    // wall: measure
    let (busy_cpu, busy_wall) = (after.busy_cpu.since(&before.busy_cpu), after.busy_wall.since(&before.busy_wall));
    // A snapshot reads the tick count and then the histograms, so a tick between the two reads, at
    // either end of the window, puts them one apart.
    assert!(
        busy_cpu.count().abs_diff(ticks) <= 1,
        "the sim thread's CPU went unread on some of the window's {ticks} ticks: {busy_cpu}"
    );
    assert_eq!(after.connections.len(), all, "a player left during the window");
    let steady = players_trial::steady_kbit(&before.connections, &after.connections);
    let received = support::received_by_player(&before, &after, &sent);
    let uplink = players_trial::uplink(&received, &after.players, viewer.identity(), ticks);
    // wall: measure
    let (missed, overruns) = (after.missed_ticks - before.missed_ticks, after.load_overruns - before.load_overruns);
    let cpu = match (cpu_before, cpu_after) {
        (Some(before), Some(after)) => format!("{} ms", after.saturating_sub(before).as_millis()),
        _ => "unknown".to_owned(),
    };
    println!(
        "players: {players} seated, {gathered} of {all} at their places when the window opened and {fewest} at \
         the fewest in it, the farthest {farthest:.0} m from the centre; the last joiner's view distance held \
         {joined} after its join began (meshing tail {tail}); window {WINDOW:?} of {ticks} ticks: tick busy [{}] {busy_cpu}, [{}] {busy_wall}; lateness {}; steady {steady} kbit/s to the \
         busiest; uplink {} kbit/s from the busiest at an input a tick, {} ({} read, {} inputs); {missed} ticks missed, {overruns} loads waited for; inputs late {}, refused {}; the process's CPU \
         {cpu}, of which the sim thread's ticks {} ms and the rest the scripted clients' and the server's other \
         threads",
        mork_core::thread_cpu::CLOCK,
        mork_core::clock::WALL,
        // wall: measure
        after.lateness.since(&before.lateness),
        uplink.kbit,
        uplink.who,
        uplink.read,
        uplink.inputs,
        after.inputs_late - before.inputs_late,
        after.inputs_refused - before.inputs_refused,
        busy_cpu.total().as_millis(),
    );
    // The trial is a measured run, so it fails on a player under the cadence the suite only reports.
    let inputs: Vec<u64> = received.iter().map(|player| player.inputs).collect();
    let under = support::under_cadence(&inputs, ticks);
    assert!(under.is_none(), "{under:?}");
    println!("trial: {}", players_trial::verdict(busy_cpu.percentile(0.99), steady, uplink.kbit, missed, overruns));
}

/// What the players trial's rung is made of besides its steps.
mod players_trial {
    use super::*;
    use mork_core::actors::position::MorkPosition;
    use mork_core::content::{Content, MAX_PLAYERS, ServerContent};
    use mork_core::net::server::Traffic;
    use mork_core::net::trust::Fingerprint;
    use mork_server::stats::ServerStats;
    use support::Received;

    /// The circle's radius, well inside the server's interest, so every walker sees every other.
    const RADIUS_M: f32 = 24.0;
    /// How fast each walker's place goes round the circle, below the walk's speed so it keeps up.
    const ROUND_M_PER_S: f32 = 3.0;
    /// Near enough to its place on the circle, or to the centre, to count as there.
    const THERE_M: f32 = 6.0;
    /// Seated a metre apart, so that even the most a server seats stand within one another's
    /// interest from the start, and the walk to the circle is short.
    const SPAWN_SPACING_VOXELS: i32 = 2;

    /// `content` with seats for `players`, and what more they make a tick send: an outbox takes each
    /// player's edit beside the desk's.
    fn seats(mut content: ServerContent, players: u32) -> ServerContent {
        let more = players.saturating_sub(content.capacity.players);
        content.capacity.players += more;
        content.capacity.pending_joins = content.capacity.pending_joins.max(players);
        content.capacity.actors += more;
        content.capacity.characters = content.capacity.characters.max(players);
        content.capacity.outbox = content.capacity.outbox.max(content.config().min_outbox());
        content.players.spawn_spacing_voxels = SPAWN_SPACING_VOXELS;
        content
    }

    /// Every rung the trial can climb to starts a server: its content passes the rules.
    #[test]
    fn the_content_of_every_rung_loads() {
        for players in 1..=MAX_PLAYERS {
            let content = seats(support::server_content(), players);
            assert_eq!(content.validate(), Ok(()), "{players} players");
        }
    }

    /// A server with seats for `players`, all but the last seated and standing, and the last joined
    /// among them with the client's view distance open: the server, the seated, the last, and what
    /// its opening timed (its join to every chunk held, and its meshing tail).
    pub fn seat(players: u32) -> (Server, Vec<ScriptedClient>, ScriptedClient, world::Opened) {
        assert!(
            (1..=MAX_PLAYERS).contains(&players),
            "MORK_TRIAL_PLAYERS is {players}, outside the seats a server holds, 1..={MAX_PLAYERS}"
        );
        let server = start_server_with(TICK_HZ, None, |content| seats(content, players));
        let mut seated: Vec<ScriptedClient> = (1..players).map(|_| ScriptedClient::start(None)).collect();
        for player in &mut seated {
            player.enter(server.local_addr());
        }
        for player in &mut seated {
            player.stepping();
        }
        let mut viewer = ScriptedClient::start(None);
        let opened =
            world::join_and_open(server.local_addr(), &mut viewer, &mut seated, support::client_view_distance());
        wait_for("the ground around every player to be held", || server.stats().residency_settled, |settled| *settled);
        (server, seated, viewer, opened)
    }

    /// The circle the seated walk, about the middle of where they were seated, which is reckoned
    /// with every place from where the viewer stood when it was drawn.
    pub struct Circle {
        origin: MorkPosition,
        centre: [f32; 2],
        walkers: usize,
        pub started: Instant,
    }

    impl Circle {
        pub fn around(viewer: &mut ScriptedClient, seated: &mut [ScriptedClient]) -> Self {
            let origin = viewer.player().position;
            #[allow(clippy::cast_precision_loss)] // a few players
            let all = (seated.len() + 1) as f32;
            // wall: measure
            let mut circle = Self { origin, centre: [0.0; 2], walkers: seated.len(), started: Instant::now() };
            // The viewer's own place is the origin, which adds nothing to the sum.
            for player in seated {
                let [x, z] = circle.offset(player);
                circle.centre = [circle.centre[0] + x / all, circle.centre[1] + z / all];
            }
            circle
        }

        fn offset(&self, player: &mut ScriptedClient) -> [f32; 2] {
            let [x, _, z] = self.origin.to(&player.player().position);
            [x, z]
        }

        /// Where the `n`th walker's place on the circle is now: the walkers evenly round it, going
        /// round it together.
        fn place(&self, n: usize) -> [f32; 2] {
            #[allow(clippy::cast_precision_loss)] // a few players
            let turn = std::f32::consts::TAU * n as f32 / self.walkers.max(1) as f32
                // wall: measure
                + ROUND_M_PER_S / RADIUS_M * self.started.elapsed().as_secs_f32();
            [self.centre[0] + RADIUS_M * turn.sin(), self.centre[1] + RADIUS_M * turn.cos()]
        }

        /// One round of inputs: the walkers after their places, jumping so that the terrain's hills
        /// stop fewer of them, the viewer to the centre and standing there. How many are at their
        /// places, and how far from the centre the farthest player is, in metres.
        pub fn step(&self, seated: &mut [ScriptedClient], viewer: &mut ScriptedClient) -> (usize, f32) {
            let (mut there, mut farthest) = (0, 0.0_f32);
            for (n, player) in seated.iter_mut().enumerate() {
                let (at, to) = (self.offset(player), self.place(n));
                there += usize::from(distance(at, to) <= THERE_M);
                farthest = farthest.max(distance(at, self.centre));
                player.walk_once_a_tick(toward(at, to, true));
            }
            let at = self.offset(viewer);
            let standing = distance(at, self.centre) <= THERE_M / 2.0;
            viewer.walk_once_a_tick(if standing { MoveInput::default() } else { toward(at, self.centre, false) });
            std::thread::sleep(Duration::from_millis(2)); // wall: pace
            (there + usize::from(standing), farthest.max(distance(at, self.centre)))
        }
    }

    fn distance(from: [f32; 2], to: [f32; 2]) -> f32 {
        (to[0] - from[0]).hypot(to[1] - from[1])
    }

    /// The input that walks from `from` toward `to`, at full speed until near it: forward along a
    /// yaw goes (sin, cos) on (x, z).
    fn toward(from: [f32; 2], to: [f32; 2], jump: bool) -> MoveInput {
        let (dx, dz) = (to[0] - from[0], to[1] - from[1]);
        let heading = dx.atan2(dz).rem_euclid(std::f32::consts::TAU);
        // A turn's fraction of 65536 steps, a whole turn wrapping to none.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let yaw = (heading / std::f32::consts::TAU * 65536.0) as u32 as u16;
        #[allow(clippy::cast_possible_truncation)] // within 0..=127
        let forward = (distance(from, to) * 64.0).min(127.0) as i8;
        MoveInput { forward, strafe: 0, yaw, pitch: 0, jump, descend: false, ..MoveInput::neutral() }
    }

    /// Bytes over a span, in kilobits a second.
    fn kbit(bytes: u64, over: Duration) -> u64 {
        // wall: measure
        let millis = u64::try_from(over.as_millis()).unwrap_or(u64::MAX);
        // Bits per millisecond are kilobits per second.
        (bytes * 8).checked_div(millis).unwrap_or(0)
    }

    /// The rate the busiest player was sent at between two readings of the connections, in kilobits a
    /// second, over the time between them by each connection's own age: the figure the verdict
    /// compares, as the trial measures a rate and the suite does not.
    pub fn steady_kbit(before: &[Traffic], after: &[Traffic]) -> u64 {
        let rate = |(before, after): (&Traffic, &Traffic)| {
            // wall: measure
            kbit(after.sent_bytes.saturating_sub(before.sent_bytes), after.age.saturating_sub(before.age))
        };
        before.iter().zip(after).map(rate).max().unwrap_or(0)
    }

    /// The uplink the verdict compares, and whose it is.
    #[derive(Debug, PartialEq, Eq)]
    pub struct Uplink {
        /// In kilobits a second, raised to one input a tick.
        pub kbit: u64,
        pub who: &'static str,
        /// As read, in kilobits a second.
        pub read: u64,
        /// The inputs it sent over the window.
        pub inputs: u64,
    }

    /// The busiest player's uplink by the rule the measured run has (`busiest_uplink`), over the
    /// window's `ticks`. `received` and `players` are the server's connections in one order.
    pub fn uplink(received: &[Received], players: &[Fingerprint], viewer: Fingerprint, ticks: u64) -> Uplink {
        let (place, kbit) = support::busiest_uplink(received, ticks);
        let busiest = received[place];
        let who = if players[place] == viewer { "the viewer" } else { "a walker" };
        let read = support::kbit_rounded_up(busiest.bytes, busiest.over);
        Uplink { kbit, who, read, inputs: busiest.inputs }
    }

    /// The rung's verdict on the window's tick p99, its steady rates to and from the busiest player,
    /// and its wall-time counters: what broke and by how much, else host-bound, else holds.
    pub fn verdict(
        tick_p99: Duration,
        steady_kbit: u64,
        uplink_kbit: u64,
        missed_ticks: u64,
        load_overruns: u64,
    ) -> String {
        let (limit, steady_limit) = (support::tick_budget(), support::steady_budget());
        let uplink_limit = support::uplink_budget();
        let mut broke = Vec::new();
        if tick_p99 > limit {
            broke.push(format!("tick.p99 {tick_p99:?} over {limit:?}"));
        }
        if steady_kbit > steady_limit {
            broke.push(format!("steady {steady_kbit} kbit/s over {steady_limit}"));
        }
        if uplink_kbit > uplink_limit {
            broke.push(format!("uplink {uplink_kbit} kbit/s over {uplink_limit}"));
        }
        if !broke.is_empty() {
            format!("breaks {}", broke.join(", "))
        } else if missed_ticks > 0 || load_overruns > 0 {
            format!("host-bound missed_ticks {missed_ticks}, load_overruns {load_overruns}")
        } else {
            "holds".to_owned()
        }
    }

    /// The CPU time this process has used, on Linux, where `/proc` tells it in the kernel's clock
    /// ticks of a hundredth of a second; `None` elsewhere, or when it will not say.
    pub fn process_cpu() -> Option<Duration> {
        /// The kernel's `USER_HZ`, which Linux fixes at a hundred on every architecture.
        const TICKS_PER_S: u64 = 100;
        let stat = std::fs::read_to_string("/proc/self/stat").ok()?;
        // The fields after the command, which is in parentheses and may hold spaces: utime and stime
        // are the 14th and 15th of the line, the 12th and 13th after it.
        let mut fields = stat.rsplit_once(')')?.1.split_whitespace().skip(11);
        let (user, system): (u64, u64) = (fields.next()?.parse().ok()?, fields.next()?.parse().ok()?);
        Some(Duration::from_millis((user + system) * 1000 / TICKS_PER_S))
    }

    #[test]
    fn a_rung_breaks_on_its_budgets_and_is_host_bound_on_wall_time_alone() {
        let over = support::tick_budget() + Duration::from_millis(1);
        assert_eq!(verdict(Duration::ZERO, 0, 0, 0, 0), "holds");
        assert!(verdict(over, 0, 0, 3, 0).starts_with("breaks tick.p99"));
        assert!(verdict(Duration::ZERO, support::steady_budget() + 1, 0, 0, 0).starts_with("breaks steady"));
        assert!(verdict(Duration::ZERO, 0, support::uplink_budget() + 1, 0, 0).starts_with("breaks uplink"));
        assert_eq!(verdict(Duration::ZERO, 0, 0, 2, 1), "host-bound missed_ticks 2, load_overruns 1");
    }

    /// `bytes` and `inputs` over `seconds`, as one connection's.
    fn player(bytes: u64, inputs: u64, seconds: u64) -> Received {
        Received { bytes, inputs, over: Duration::from_secs(seconds) }
    }

    #[test]
    fn a_rate_over_its_budget_never_passes_for_the_fraction_it_lost() {
        // 64.5 kbit/s over 20 s, from a player at a whole cadence over 600 ticks.
        let (_, over) = support::busiest_uplink(&[player(161_250, 600, 20)], 600);
        assert_eq!(over, 65);
        assert!(verdict(Duration::ZERO, 0, over, 0, 0).starts_with("breaks uplink"));
        let (_, at) = support::busiest_uplink(&[player(160_000, 600, 20)], 600);
        assert_eq!((at, verdict(Duration::ZERO, 0, at, 0, 0).as_str()), (64, "holds"));
        let (_, past) = support::busiest_uplink(&[player(40_000, 200, 1)], 100);
        assert_eq!(past, 320, "a player past the cadence is not lowered");
    }

    #[test]
    fn a_rate_is_rounded_once_and_only_for_its_figure() {
        // Raised, 63.99995 kbit/s: whole bytes on the way would make it 65.
        let over = Duration::from_micros(20_000_100);
        let under = Received { bytes: 159_734, inputs: 599, over };
        assert_eq!(support::busiest_uplink(&[under], 600), (0, 64));
        // 27.9 and 27.1 kbit/s are both 28 as figures, and the first is the busiest, in either order.
        let (more, less) = (player(69_750, 600, 20), player(67_750, 600, 20));
        assert_eq!(support::busiest_uplink(&[more, less], 600), (0, 28));
        assert_eq!(support::busiest_uplink(&[less, more], 600), (1, 28));
    }

    #[test]
    fn each_players_uplink_is_raised_by_its_own_inputs_over_its_own_span() {
        // Twice the bytes at twice the cadence come to the same.
        let (_, raised) = support::busiest_uplink(&[player(40_000, 100, 1), player(20_000, 50, 1)], 100);
        assert_eq!(raised, 320);
        // The one read highest is not the one raised highest.
        let two = [player(40_000, 100, 1), player(30_000, 50, 1)];
        assert_eq!(support::busiest_uplink(&two, 100), (1, 480));
        // The one with the most bytes, over the longer span, is not the one with the highest rate.
        let spans = [player(170_000, 600, 20), player(180_000, 600, 40)];
        assert_eq!(support::busiest_uplink(&spans, 600), (0, 68));
        // A player that sent no input is raised as one that sent one.
        assert_eq!(support::busiest_uplink(&[player(100, 0, 1)], 600), (0, 480));
    }

    #[test]
    fn the_busiest_uplink_is_named_as_the_viewers_or_a_walkers() {
        let of = |seed| Fingerprint([seed; 32]);
        let players = [of(1), of(2)];
        let received = [player(160_000, 600, 20), player(70_000, 300, 20)];
        let walker = uplink(&received, &players, of(2), 600);
        assert_eq!(walker, Uplink { kbit: 64, who: "a walker", read: 64, inputs: 600 });
        let received = [player(100_000, 600, 20), player(80_000, 300, 20)];
        let viewer = uplink(&received, &players, of(2), 600);
        assert_eq!(viewer, Uplink { kbit: 64, who: "the viewer", read: 32, inputs: 300 });
    }

    #[test]
    fn only_a_measured_runs_checks_hold_a_player_to_the_cadence() {
        let of = Fingerprint([1; 32]);
        let before = ServerStats { connections: vec![Traffic::default()], players: vec![of], ..Default::default() };
        let after = ServerStats { ticks: 600, ..before.clone() };
        let failed = |mut checks: Checks, inputs| {
            support::report_uplink("cadence", &before, &after, &[(of, inputs)], &mut checks);
            checks.failed().len()
        };
        assert_eq!(failed(Checks::default(), 0), 0);
        assert_eq!(failed(Checks::of_measured_run(), 299), 1);
        assert_eq!(failed(Checks::of_measured_run(), 300), 0);
    }

    #[test]
    fn a_connections_bytes_are_paired_with_its_own_players_inputs() {
        let (first, second) = (Fingerprint([1; 32]), Fingerprint([2; 32]));
        let stats = |seats: [(Fingerprint, u64); 2]| ServerStats {
            players: seats.iter().map(|&(player, _)| player).collect(),
            connections: seats
                .iter()
                .map(|&(_, received_bytes)| Traffic { received_bytes, ..Traffic::default() })
                .collect(),
            ..ServerStats::default()
        };
        // The second player joined first and has the first seat.
        let received = support::received_by_player(
            &stats([(second, 100), (first, 1000)]),
            &stats([(second, 400), (first, 1900)]),
            &[(first, 90), (second, 30)],
        );
        let got: Vec<(u64, u64)> = received.iter().map(|player| (player.bytes, player.inputs)).collect();
        assert_eq!(got, [(300, 30), (900, 90)]);
    }
}

/// Digging and building: players break and place blocks through the inputs the server simulates,
/// and every client must end up holding the server's chunks, drawn, and the column heights their
/// light comes from, clean link or lossy.
mod dig {
    use std::collections::BTreeSet;

    use mork_capi::state::MorkWalkOutcome;
    use mork_core::actors::position::MorkPosition;
    use mork_core::build::{Build, Denied};
    use mork_core::movement::MoveInput;
    use mork_core::predict::MorkBuildCounts;
    use mork_core::world::VoxelPos;
    use mork_core::world::sky::UNTOUCHED;

    use super::*;

    /// The chunks a client follows around where it stands: past the reach of any build.
    const VIEW: MorkViewDistance = MorkViewDistance::cube(1);
    const SPEC: MorkSessionSpec = MorkSessionSpec {
        squares: 0,
        square_buildings: 0,
        square_doors: 0,
        resident_chunks: 27,
        spare_slots: 8,
        actors: 0,
        remote_actors: 0,
        columns: 25,
        mesh_pages: 1024,
        predicted_builds: 32,
        predicted_slots: 16,
    };

    /// An entered client stands and follows the chunks around `centre`, or around itself: the
    /// centre it follows.
    /// On a clean link it also waits for a complete told set so the initial window is whole before
    /// digging begins; on a lossy one parts go missing, the wait runs long, and no judgement is
    /// asked of the link.
    fn stand_and_follow(client: &mut ScriptedClient, centre: Option<ChunkPos>, clean: bool) -> ChunkPos {
        client.stepping();
        let [x, y, z] = client.player().position.chunk;
        let centre = centre.unwrap_or(ChunkPos::new(x, y, z));
        client.begin_world(&SPEC);
        client.look_from(centre, VIEW);
        client.pump_until("the chunks around it", |view| {
            view.world.view_distance_chunks > 0 && world::is_drawn(&view.world)
        });
        // Wait for one Actors frame with the world held so the predictor seeds a replay cursor.
        let tick = client.view().player.tick;
        client.pump_until("a word after world start", |view| view.player.tick > tick);
        // A build before the session's first window of ticks is heard is judged conservatively.
        if clean {
            client.pump_until_told_complete();
        }
        centre
    }

    /// Checks the drawn-terrain invariants on `client`: no mesh job took a chunk's resident slot
    /// while its entries wrote the view, and no chunk drew its resident slot below V after drawing
    /// from a shown slot until that shown slot was released.
    fn check_drawn(client: &mut ScriptedClient, phase: &str) {
        if let Some(checks) = client.drawn_checks() {
            assert_eq!(
                checks.resident_source_while_writing, 0,
                "{phase}: mesh job took resident slot while entries wrote the view: {checks:?}"
            );
            assert_eq!(
                checks.resident_drawn_below_landed, 0,
                "{phase}: chunk drew resident slot below V before shown slot release: {checks:?}"
            );
        }
    }

    /// Pumps `client` until `play_build` claims a schedule tick and sends `build`.
    /// On a clean link, checks the build's judgement right at the send (no pump between reading
    /// `told_complete()` and calling `play_build`). Returns the walk outcome and whether this was a
    /// `Build::Place` sent while the told set was incomplete.
    fn play_build_once(client: &mut ScriptedClient, build: Build, clean: bool) -> (mork_capi::state::MorkWalked, bool) {
        let mut guard = HangGuard::start();
        loop {
            let complete = client.told_complete();
            let before = client.core().view().prediction.builds;
            let walked = client.play_build(MoveInput::default(), build);
            check_drawn(client, "play_build");
            if walked.outcome == MorkWalkOutcome::Sent {
                if clean {
                    let moved = client.core().view().prediction.builds.since(&before);
                    verify_clean_send(build, complete, &moved);
                }
                return (walked, matches!(build, Build::Place { .. }) && !complete);
            }
            let view = client.view();
            let seen = (view.clock_tick, view.pumps);
            check_drawn(client, "play_build_wait");
            guard.saw(seen);
            guard.check("the client to claim a schedule tick for a predicted build");
            std::thread::sleep(Duration::from_millis(2)); // wall: pace
        }
    }

    /// Checks one clean-link build's judgement right at its send (no pump between reading `complete`
    /// and `play_build`). `core/src/predict/view.rs#crowded` only inspects the told set and bystanders
    /// for `Build::Place`, checking `FullFrame` before `Crowded`; checking `FullFrame` iff `!complete`
    /// on non-crowded places stays right under either order of `Crowded` and `FullFrame`.
    fn verify_clean_send(build: Build, complete: bool, moved: &MorkBuildCounts) {
        assert_eq!(moved.sent, 1, "clean link send must record one build: {moved:?}");
        assert_eq!(
            (moved.unjudged_fallback, moved.unjudged_unready, moved.unjudged_no_slot, moved.unjudged_table_full),
            (0, 0, 0, 0),
            "clean link build went unjudged for an unexpected cause: {moved:?}"
        );
        let judged = moved.judged_landed + moved.judged_denied_total();
        assert_eq!(
            judged + moved.unjudged_crowded + moved.unjudged_full_frame,
            1,
            "every clean-link build is either judged, crowded or sent on an incomplete told set: {moved:?}"
        );
        match build {
            Build::Break { .. } | Build::StrikePlant { .. } => {
                assert_eq!(
                    (moved.unjudged_full_frame, moved.unjudged_crowded),
                    (0, 0),
                    "a break does not inspect the told set or bystanders (complete: {complete}): {moved:?}"
                );
            }
            Build::Place { .. } => {
                if moved.unjudged_crowded == 0 {
                    assert_eq!(
                        moved.unjudged_full_frame,
                        u64::from(!complete),
                        "a non-crowded place must go unjudged as full-frame iff the told set is incomplete \
                         (complete: {complete}): {moved:?}"
                    );
                }
            }
        }
    }

    /// Pumps every client until all tracked predicted builds have settled (heard + version reached,
    /// or missed) and no shown slot remains in use.
    fn settle_builds(clients: &mut [ScriptedClient], what: &str) {
        let mut guard = HangGuard::start();
        loop {
            let mut remaining = 0u32;
            let mut shown_in_use = 0u32;
            for client in clients.iter_mut() {
                remaining += client.view().prediction.pending_builds;
                check_drawn(client, what);
                if let Some(checks) = client.drawn_checks() {
                    shown_in_use += checks.shown_slots_in_use;
                }
            }
            if remaining == 0 && shown_in_use == 0 {
                return;
            }
            guard.saw((u64::from(remaining), u64::from(shown_in_use)));
            guard.check(format_args!("predicted build entries and shown slots to clear after {what}"));
            std::thread::sleep(Duration::from_millis(2)); // wall: pace
        }
    }

    /// Pumps until every client holds, drawn, each of the `touched` chunks as the server has it,
    /// and the heights of their columns. When `require_settled` is set, also requires `view.settled == 1`.
    /// The server changes nothing meanwhile.
    fn settle(
        clients: &mut [ScriptedClient],
        server: &Server,
        touched: &BTreeSet<[i32; 3]>,
        require_settled: bool,
        what: &str,
    ) {
        let chunks: Vec<_> = touched.iter().map(|&[x, y, z]| ChunkPos::new(x, y, z)).collect();
        // Read once, together: each read waits for the sim's next tick.
        let truth =
            support::read_together(&chunks, |&pos| (pos, server.chunk_state(pos), server.column_state(pos.column())));
        let mut guard = HangGuard::start();
        loop {
            let agreed = clients
                .iter_mut()
                .map(|client| {
                    let settled = client.view().settled == 1;
                    check_drawn(client, what);
                    (!require_settled || settled)
                        && truth.iter().all(|&(pos, chunk, column)| {
                            client.held(pos) == Some((chunk, chunk.hash))
                                && client.mesh_version(pos) == Some(chunk.version)
                                && client.column_state(pos.column()) == Some(column)
                        })
                })
                .filter(|&agrees| agrees)
                .count();
            if agreed == clients.len() {
                return;
            }
            guard.saw((agreed as u64, clients.len() as u64));
            guard.check(format_args!("the clients to agree with the server after {what}"));
            std::thread::sleep(Duration::from_millis(2)); // wall: pace
        }
    }

    fn all_held_around(centre: ChunkPos) -> BTreeSet<[i32; 3]> {
        (-1..=1)
            .flat_map(|dx| {
                (-1..=1).flat_map(move |dy| (-1..=1).map(move |dz| [centre.x + dx, centre.y + dy, centre.z + dz]))
            })
            .collect()
    }

    /// Runs the players' dig-and-build phase on an already-started server and its joined clients, returning
    /// the clients' world counters over this phase alone, each seat's latest walked stamp tick, and the
    /// held-view centre chunk.
    pub(super) fn run_on(
        server: &Server,
        clients: &mut [ScriptedClient],
        clean: bool,
    ) -> (MorkWorldStats, Vec<u64>, ChunkPos) {
        const ROUNDS: usize = 8;
        let placed = support::placed_block();
        for client in &mut *clients {
            client.end_world();
        }
        let centre = stand_and_follow(&mut clients[0], None, clean);
        for client in &mut clients[1..] {
            stand_and_follow(client, Some(centre), clean);
        }
        let pre_columns: Vec<HashMap<_, _>> = clients
            .iter_mut()
            .map(|client| {
                (-2..=2)
                    .flat_map(|dx| {
                        (-2..=2).map(move |dz| ChunkPos::new(centre.x + dx, centre.y, centre.z + dz).column())
                    })
                    .map(|column| (column, client.column_state(column).unwrap_or(UNTOUCHED)))
                    .collect()
            })
            .collect();

        let start_stats = server.stats();
        let before_builds: Vec<MorkBuildCounts> = clients.iter_mut().map(|c| c.view().prediction.builds).collect();
        let before_edits = start_stats.edits_applied + start_stats.builds_ignored();
        let (mut sent, mut touched) = (0, BTreeSet::new());
        let mut last_walked_tick = vec![0u64; clients.len()];
        let mut incomplete_places = vec![0u64; clients.len()];
        for round in 0..ROUNDS {
            let before = server.stats().edits_applied;
            for (seat, client) in clients.iter_mut().enumerate() {
                if let Some(build) = world::build_of(client, round + 2 * seat, placed) {
                    let (walked, incomplete_place) = play_build_once(client, build, clean);
                    incomplete_places[seat] += u64::from(incomplete_place);
                    last_walked_tick[seat] = last_walked_tick[seat].max(walked.tick);
                    sent += 1;
                    let chunk = build.at().chunk();
                    touched.insert([chunk.x, chunk.y, chunk.z]);
                }
            }
            let taken = wait_for(
                "the server to take the builds",
                || server.stats(),
                |stats| stats.edits_applied + stats.builds_ignored() - before_edits == sent,
            );
            assert!(taken.edits_applied > before, "round {round} changed nothing");
            settle(clients, server, &touched, false, "a round of builds");
        }
        settle_builds(clients, "the dig rounds");
        let all_held = all_held_around(centre);
        settle(clients, server, &all_held, true, "every chunk drawn at server version after dig");

        let end_stats = server.stats();
        let server_applied = end_stats.edits_applied - start_stats.edits_applied;
        let incomplete = clean.then_some(incomplete_places.as_slice());
        let (total_heard, total_missed, total_rollbacks) =
            verify_build_outcomes(clients, &before_builds, &start_stats, &end_stats, incomplete, sent);

        let mut seen = MorkWorldStats::default();
        let mut shown_meshes = 0u64;
        let mut shown_waits = 0u64;
        let mut max_shown_high_water = 0u32;
        for (client, before) in clients.iter_mut().zip(&pre_columns) {
            let relit = touched
                .iter()
                .map(|&[x, y, z]| ChunkPos::new(x, y, z).column())
                .filter(|&column| {
                    let prev = before.get(&column).copied().unwrap_or(UNTOUCHED);
                    client.column_state(column).is_some_and(|state| state.version > prev.version)
                })
                .count();
            assert!(relit > 0, "no client holds a height that a dig build advanced");
            let view = client.view();
            assert_eq!((view.workers.mismatched, view.workers.failed), (0, 0), "{:?}", view.workers);
            seen.edits_applied += view.world.edits_applied;
            seen.refetches += view.world.refetches + view.world.column_refetches;
            seen.digests_differing += view.world.digests_differing;
            check_drawn(client, "dig end");
            if let Some(checks) = client.drawn_checks() {
                assert_eq!(checks.shown_slots_in_use, 0, "no shown slot left at end of dig: {checks:?}");
                shown_meshes += checks.shown_meshes_drawn;
                shown_waits += checks.shown_slot_waits;
                max_shown_high_water = max_shown_high_water.max(checks.shown_slots_high_water);
            }
        }
        assert!(max_shown_high_water >= 1, "at least one shown slot was asked for at send across dig");
        println!(
            "dig: {} players sent {sent} builds over {ROUNDS} rounds, {} applied and {} ignored, in {} chunks; \
             outcomes heard {total_heard} (missed {total_missed}, rollbacks {total_rollbacks}); \
             shown high-water {max_shown_high_water} (shown meshes {shown_meshes}, waits {shown_waits}); \
             the clients applied {} edits, fetched {} chunks and columns again, {} digests differing; {}",
            clients.len(),
            server_applied,
            end_stats.builds_ignored() - start_stats.builds_ignored(),
            touched.len(),
            seen.edits_applied,
            seen.refetches,
            seen.digests_differing,
            tick_busy(&end_stats)
        );
        (seen, last_walked_tick, centre)
    }

    /// Checks one clean-link client's aggregate build counts across a dig phase against the
    /// number of `Build::Place` sends made while the told set was incomplete.
    fn verify_clean_delta(delta: &MorkBuildCounts, incomplete: u64) {
        assert_eq!(
            (delta.unjudged_fallback, delta.unjudged_unready, delta.unjudged_no_slot, delta.unjudged_table_full),
            (0, 0, 0, 0),
            "clean link build went unjudged for an unexpected cause: {delta:?}"
        );
        let judged = delta.judged_landed + delta.judged_denied_total();
        assert_eq!(
            judged + delta.unjudged_crowded + delta.unjudged_full_frame,
            delta.sent,
            "every clean-link build is either judged, crowded or sent on an incomplete told set: {delta:?}"
        );
        assert!(
            delta.unjudged_full_frame <= incomplete && delta.unjudged_full_frame + delta.unjudged_crowded >= incomplete,
            "clean-link full-frame count ({}) must match incomplete places ({incomplete}) up to crowded \
             builds ({}): {delta:?}",
            delta.unjudged_full_frame,
            delta.unjudged_crowded,
        );
        assert!(judged > 0, "clean link must predict at least one build: {delta:?}");
    }

    /// Checks that every client's sent builds were heard or counted missed, no entry remains, and no
    /// heard outcome or rollback contradicts the server's stats; returns `(total_heard, total_missed, total_rollbacks)`.
    fn verify_build_outcomes(
        clients: &mut [ScriptedClient],
        before_builds: &[MorkBuildCounts],
        start_stats: &mork_server::stats::ServerStats,
        end_stats: &mork_server::stats::ServerStats,
        incomplete_places: Option<&[u64]>,
        sent: u64,
    ) -> (u64, u64, u64) {
        let clean = incomplete_places.is_some();
        let mut total_judged_landed = 0u64;
        let mut total_landed_heard = 0u64;
        let mut total_denied_heard = [0u64; mork_core::predict::DENIED_REASONS];
        let mut total_unstored_heard = 0u64;
        let mut total_dropped_heard = 0u64;
        let mut total_refused_heard = 0u64;
        let mut total_missed = 0u64;
        let mut total_heard = 0u64;
        let mut total_rollbacks = 0u64;
        for (seat, (client, before_build)) in clients.iter_mut().zip(before_builds).enumerate() {
            let view = client.view();
            assert_eq!(view.prediction.pending_builds, 0, "no predicted build entry left after settle");
            let delta = view.prediction.builds.since(before_build);
            assert_eq!(
                delta.outcomes_heard() + delta.missed,
                delta.sent,
                "every sent build is heard or counted missed: {delta:?}"
            );
            let mispredicted_denied: u64 = delta.mispredicted_denied.iter().sum();
            assert!(
                delta.rollbacks >= mispredicted_denied,
                "rollbacks ({}) must be at least mispredicted_denied ({mispredicted_denied}): {delta:?}",
                delta.rollbacks
            );
            let non_landed_outcomes = delta.outcomes_denied.iter().sum::<u64>()
                + delta.outcomes_unstored
                + delta.outcomes_dropped
                + delta.outcomes_refused;
            assert!(
                delta.rollbacks <= delta.judged_landed && delta.rollbacks <= non_landed_outcomes,
                "rollbacks ({}) cannot exceed judged_landed ({}) or non-landed outcomes ({non_landed_outcomes}): {delta:?}",
                delta.rollbacks,
                delta.judged_landed
            );
            total_judged_landed += delta.judged_landed;
            if let Some(incomplete_places) = incomplete_places {
                verify_clean_delta(&delta, incomplete_places[seat]);
            }
            total_heard += delta.outcomes_heard();
            total_missed += delta.missed;
            total_rollbacks += delta.rollbacks;
            total_landed_heard += delta.outcomes_landed;
            for (slot, count) in total_denied_heard.iter_mut().zip(delta.outcomes_denied) {
                *slot += count;
            }
            total_unstored_heard += delta.outcomes_unstored;
            total_dropped_heard += delta.outcomes_dropped;
            total_refused_heard += delta.outcomes_refused;
        }
        assert!(total_judged_landed > 0, "dig must predict at least one landed build (clean={clean}, sent={sent})");
        let server_applied = end_stats.edits_applied - start_stats.edits_applied;
        let server_ignored = end_stats.builds_ignored() - start_stats.builds_ignored();
        assert!(
            total_landed_heard <= server_applied,
            "heard landed ({total_landed_heard}) cannot exceed server applied ({server_applied})"
        );
        assert!(
            total_rollbacks <= server_ignored,
            "total rollbacks ({total_rollbacks}) cannot exceed server ignored builds ({server_ignored})"
        );
        for reason in Denied::all() {
            let server_reason = end_stats.builds_denied[reason.index()] - start_stats.builds_denied[reason.index()];
            let heard_reason = total_denied_heard[reason.index()];
            assert!(
                heard_reason <= server_reason,
                "heard denied {reason:?} ({heard_reason}) cannot exceed server ({server_reason})"
            );
        }
        assert!(total_unstored_heard <= end_stats.builds_unstored - start_stats.builds_unstored);
        assert!(total_dropped_heard <= end_stats.builds_stalled - start_stats.builds_stalled);
        assert!(total_refused_heard <= end_stats.builds_refused - start_stats.builds_refused);
        if !clean {
            // At 20 % loss with BUILD_OUTCOME_REPEATS = 4 (p = 0.2^4 = 1.6e-3 per build), n ≈ 10..24 builds
            // has P(missed > 2) < 1e-5, so max(2, sent / 10) never flakes while still catching an absent or
            // broken Builds outcome delivery path (missed == sent). The BUILD_OUTCOME_REPEATS-tick repeat
            // window is tested directly in server/src/pilot.rs and server/src/sim.rs rather than by
            // inflating dig rounds here.
            let max_missed = (sent / 10).max(2);
            assert!(
                total_missed <= max_missed,
                "lossy dig missed {total_missed} of {sent} builds (bound <= {max_missed}; p = 0.2^4 = 1.6e-3)"
            );
        }
        (total_heard, total_missed, total_rollbacks)
    }

    /// Finds an air voxel resting on a solid face that both `clients[0]` and `clients[1]` can aim at
    /// for placement, outside every player's grown box (`build::stands_within`) at clean-link staleness.
    fn find_contested_voxel(clients: &mut [ScriptedClient], placed: MorkBlockId) -> (VoxelPos, Build, Build) {
        const CONTESTED_STALE_TICKS: f32 = 6.0;
        let player_habitus = *support::shared().actors().habitus_table().player();
        let tick_hz = clients[0].view().server_tick_hz;
        let margin =
            player_habitus.highest_speed() * CONTESTED_STALE_TICKS * mork_core::movement::step_seconds(tick_hz);
        let positions: Vec<MorkPosition> = clients.iter_mut().map(|c| c.player().told_position).collect();
        let eye_of = |feet: &MorkPosition| feet.moved([0.0, player_habitus.eye_height, 0.0]).expect("eye in world");
        let (eye0, eye1) = (eye_of(&positions[0]), eye_of(&positions[1]));
        let [bx, by, bz] = positions[0].voxel();
        for dz in -8..=8_i32 {
            for dx in -8..=8_i32 {
                for dy in -2..=3_i32 {
                    let at = VoxelPos::new(bx + dx, by + dy, bz + dz);
                    if positions.iter().any(|p| mork_core::build::stands_within(&player_habitus, p, at, margin)) {
                        continue;
                    }
                    let against = MorkPosition::of_voxel_centre([at.x, at.y - 1, at.z]);
                    let face_point = against.moved([0.0, 0.24, 0.0]).expect("near");
                    let (dir0, dir1) = (eye0.to(&face_point), eye1.to(&face_point));
                    let (Some(aim0), Some(aim1)) = (clients[0].aim(dir0), clients[1].aim(dir1)) else {
                        continue;
                    };
                    if aim0.before == Some(at) && aim1.before == Some(at) {
                        let b0 = Build::Place { at, block: placed, look: aim0.look };
                        let b1 = Build::Place { at, block: placed, look: aim1.look };
                        return (at, b0, b1);
                    }
                }
            }
        }
        panic!("found no shared placeable voxel within reach and outside every player's grown box");
    }

    /// Contested phase on a clean link: two players stand within reach of a shared voxel that is
    /// outside both their grown boxes, pump until each can claim a clock at or past its last walked
    /// stamp with a complete told set, and both `walk` a place into that voxel before either pumps
    /// again. Both predict Landed; the server applies one and denies the other `Taken`; no heard
    /// outcome contradicts the server and both settle to the server's chunk.
    pub(super) fn contested(
        server: &Server,
        clients: &mut [ScriptedClient],
        last_walked_tick: &[u64],
        centre: ChunkPos,
    ) {
        assert!(clients.len() >= 2, "contested phase needs two players");
        let (_target, build0, build1) = find_contested_voxel(clients, support::placed_block());

        // Pump both clients until each can claim a clock (`clock >= last_walked_tick` ensures both
        // `clock > last_clock` and `clock + lead > last_horizon` in `Schedule::claim`) and both
        // hold a complete told set, as the last pump left them.
        let mut guard = HangGuard::start();
        loop {
            let c0 = clients[0].view().clock_tick;
            check_drawn(&mut clients[0], "contested_clock_wait");
            let c1 = clients[1].view().clock_tick;
            check_drawn(&mut clients[1], "contested_clock_wait");
            if c0 >= last_walked_tick[0]
                && c1 >= last_walked_tick[1]
                && clients[0].told_complete()
                && clients[1].told_complete()
            {
                break;
            }
            guard.saw((c0, c1));
            guard.check("both clients to reach a clock tick past their last walked stamp with a complete told set");
            std::thread::sleep(Duration::from_millis(2)); // wall: pace
        }

        // Nothing pumps from here to the sends: the counters are read from the core as the sends leave them.
        let before_stats = server.stats();
        let before_total = before_stats.edits_applied + before_stats.builds_ignored();
        let before0 = clients[0].core().view().prediction.builds;
        let before1 = clients[1].core().view().prediction.builds;

        // Both clients walk their place into the same voxel before either pumps again.
        let w0 = clients[0].play_build(MoveInput::default(), build0);
        check_drawn(&mut clients[0], "contested_send");
        let w1 = clients[1].play_build(MoveInput::default(), build1);
        check_drawn(&mut clients[1], "contested_send");
        assert_eq!((w0.outcome, w1.outcome), (MorkWalkOutcome::Sent, MorkWalkOutcome::Sent));
        let sent0 = clients[0].core().view().prediction.builds.since(&before0);
        let sent1 = clients[1].core().view().prediction.builds.since(&before1);
        assert_eq!(sent0.judged_landed, 1, "client 0 predicted Landed at send: {sent0:?}");
        assert_eq!(sent1.judged_landed, 1, "client 1 predicted Landed at send: {sent1:?}");

        let after_stats = wait_for(
            "the server to judge both contested places",
            || server.stats(),
            |stats| stats.edits_applied + stats.builds_ignored() - before_total == 2,
        );
        assert_eq!(after_stats.edits_applied - before_stats.edits_applied, 1, "exactly one contested place lands");
        assert_eq!(
            after_stats.builds_denied[Denied::Taken.index()] - before_stats.builds_denied[Denied::Taken.index()],
            1,
            "the other contested place is denied Taken"
        );

        settle_builds(&mut clients[..2], "contested place");
        let all_held = all_held_around(centre);
        settle(clients, server, &all_held, true, "every chunk drawn at server version after contested place");

        let d0 = clients[0].view().prediction.builds.since(&before0);
        let d1 = clients[1].view().prediction.builds.since(&before1);
        assert_eq!(d0.judged_landed, 1, "client 0 predicted Landed: {d0:?}");
        assert_eq!(d1.judged_landed, 1, "client 1 predicted Landed: {d1:?}");
        assert_eq!(d0.outcomes_heard() + d0.missed, 1, "client 0 heard or missed its contested build: {d0:?}");
        assert_eq!(d1.outcomes_heard() + d1.missed, 1, "client 1 heard or missed its contested build: {d1:?}");
        assert!(d0.outcomes_landed + d1.outcomes_landed <= 1, "at most one client heard Landed");
        assert!(
            d0.outcomes_denied[Denied::Taken.index()] + d1.outcomes_denied[Denied::Taken.index()] <= 1,
            "at most one client heard Taken"
        );
        assert_eq!(
            (clients[0].view().prediction.pending_builds, clients[1].view().prediction.pending_builds),
            (0, 0),
            "no entry left after contested place"
        );
        for (seat, client) in clients[..2].iter_mut().enumerate() {
            check_drawn(client, "contested end");
            let checks = client.drawn_checks().expect("session open");
            assert_eq!(checks.shown_slots_in_use, 0, "seat {seat} left a shown slot after contested: {checks:?}");
            assert!(checks.shown_slots_high_water >= 1, "seat {seat} never used a shown slot: {checks:?}");
            assert!(
                client.view().prediction.builds.shown_slots_high_water >= 1,
                "seat {seat} MorkBuildCounts recorded shown_slots_high_water"
            );
        }
    }

    #[test]
    fn clients_agree_on_every_chunk_after_players_dig_and_build_on_a_lossy_link() {
        const PLAYERS: usize = 3;
        let link = |seed| LinkConditions::new(Duration::from_millis(10), 0.2, seed);
        let server = start_server_with(TICK_HZ, link(100), |mut content| {
            content.players.spawn_spacing_voxels = 4;
            content
        });
        let mut clients: Vec<ScriptedClient> =
            (0..PLAYERS as u64).map(|seed| ScriptedClient::start(link(seed))).collect();
        for client in &mut clients {
            client.enter(server.local_addr());
        }
        let (seen, _, _) = run_on(&server, &mut clients, false);
        let stats = server.stop();
        assert_tick_budget(&stats, TICK_HZ);
        assert!(seen.refetches + seen.digests_differing > 0, "nothing was lost on a link that loses a fifth");
    }
}

/// The mesh job alone, over a fixed set of chunks: what a worker does for one chunk at the finest
/// level (`workers::mesh_chunk`: begin, lay the 27 neighbours from their slots, derive the slopes,
/// look for faces, flood, mesh), all 27 present, and without the store into the session's mesh pages,
/// which needs a session. It is timed over the same neighbourhoods on every run, every chunk generated and stored
/// before the clock runs, and on the thread's CPU, as a worker's job is (`thread_cpu`). A frame
/// run's mesh-job timing is over the jobs its streaming set off, whose number and order load moves; this job set is the build's and the content's alone, so it is
/// what an A/B of the mesh job's code compares. One run a process, by name through
/// `scripts/world.sh`: `--ignored --exact mesh_job::bench`.
mod mesh_job {
    use mork_core::content::{Local as _, ServerContent, SharedContent};
    use mork_core::movement::facets::{CELL_VOXELS, ChunkGround, NODES as FACET_NODES, NODES_A_SIDE};
    use mork_core::session::MAX_TRIM;
    use mork_core::thread_cpu;
    use mork_core::world::block::{AIR, MorkBlockTable, MorkFinish};
    use mork_core::world::buildings::trim::{Bared, TrimLibrary};
    use mork_core::world::chunk::{self, SLOT_BYTES, air};
    use mork_core::world::coords::{AREA, SHIFT, column_index, local_xyz};
    use mork_core::world::finish::{FinishGround, Finisher};
    use mork_core::world::ground::{
        BuiltBuilding, SquareView, TestSquares, chunk_ground_from, generate_map_chunk, generated_sliver_block,
    };
    use mork_core::world::light::{
        ColumnTops, LightVolume, NEIGHBOUR_COLUMNS, NEIGHBOURS, NO_TOP, neighbour_column_offset, neighbour_offset,
    };
    use mork_core::world::map::square_of;
    use mork_core::world::mesh::{JobGround, MAX_QUADS, Mesher, Quad, Slopes};
    use mork_core::world::worldgen::{Generator, MorkWorldgen, surface_height};
    use mork_test_support::wall::percentile;

    use super::*;

    const SEED: u64 = 5;
    /// The square of chunk columns meshed: this many each way from the origin's.
    const REACH: i32 = 6;
    /// The chunks of each column meshed, around its surface's: the ground below, the surface, and
    /// the air above, as a view distance holds them.
    const BELOW: i32 = 3;
    const ABOVE: i32 = 2;
    /// Each neighbourhood is meshed this many times, the first pass faulting the scratch in, untimed.
    const PASSES: usize = 5;
    /// Interleaved A/B passes for wall-heavy and skip measurements (pass 0 untimed, 8 timed passes).
    const AB_PASSES: usize = 9;
    const ADJ: [[i32; 3]; 6] = [[-1, 0, 0], [1, 0, 0], [0, -1, 0], [0, 1, 0], [0, 0, -1], [0, 0, 1]];

    #[test]
    #[ignore = "a measurement, run by name through scripts/world.sh"]
    fn bench() {
        let world = support::shared();
        let (table, worldgen) = (world.table(), world.worldgen());
        // Chunks are laid from slots, as a session holds them.
        let mut generator = Generator::new();
        let mut blocks = air();
        let mut tops: HashMap<(i32, i32), ColumnTops> = HashMap::new();
        for x in -REACH - 1..=REACH + 1 {
            for z in -REACH - 1..=REACH + 1 {
                tops.insert((x, z), generator.column_tops(&worldgen, SEED, x, z, &table, &mut blocks));
            }
        }
        let middle = 1 << (SHIFT - 1);
        let centres: Vec<ChunkPos> = (-REACH..=REACH)
            .flat_map(|x| (-REACH..=REACH).map(move |z| (x, z)))
            .flat_map(|(x, z)| {
                let surface = surface_height(&worldgen, SEED, (x << SHIFT) + middle, (z << SHIFT) + middle) >> SHIFT;
                (surface - BELOW..=surface + ABOVE).map(move |y| ChunkPos::new(x, y, z))
            })
            .collect();
        let mut slots: HashMap<ChunkPos, Vec<u8>> = HashMap::new();
        for centre in &centres {
            for n in 0..NEIGHBOURS {
                let pos = offset(*centre, neighbour_offset(n));
                slots.entry(pos).or_insert_with(|| {
                    generator.generate_chunk(&worldgen, SEED, pos, &mut blocks);
                    let mut slot = vec![0; SLOT_BYTES];
                    chunk::store(&blocks, &mut slot);
                    slot
                });
            }
        }

        // As play meshes it while ramps are closed, and with marked ramps at a cap of 5.
        time("", &table, &tops, &centres, &slots, 0, true);
        for slot in slots.values_mut() {
            chunk::load(slot, &mut blocks);
            for voxel in &mut *blocks {
                if table.solid(voxel.block()) {
                    *voxel = Voxel::new(voxel.block(), RampMode::On(MARKED_RUN)).expect("a mode");
                }
            }
            chunk::store(&blocks, slot);
        }
        time(", marked at a cap of 5", &table, &tops, &centres, &slots, MARKED_RUN, true);

        // Interleaved A/B on wall-heavy chunks (both slope and faceted paths) plus unfinished-chunk
        // skip check. The disabled control skips `Finisher::finish` completely (including the
        // eligibility scan), while the enabled side times both passes of `Finisher::finish`.
        let wall_block = worldgen.walls[0];
        let mut finished_table = table;
        if !finished_table.finish(wall_block).is_stated() {
            finished_table.finish[usize::from(wall_block)] = MorkFinish {
                panel: [1, 2],
                rows: [1, 1],
                upright: 0,
                tone_percent: 17,
                dirt_colour: [84, 64, 58],
                dirt_percent: 25,
                slide_mm: 30,
                seed: 1,
            };
        }
        let mut plain_table = finished_table;
        plain_table.finish = [MorkFinish::default(); mork_core::world::block::MORK_BLOCK_KINDS];

        let wall_scene = build_wall_scene(&finished_table, worldgen.surface, wall_block);
        bench_wall_ab("wall-heavy slope", &finished_table, &wall_scene, false, true);
        bench_wall_ab("wall-heavy faceted", &finished_table, &wall_scene, true, true);
        bench_wall_ab("unfinished skip slope", &plain_table, &wall_scene, false, false);
        bench_wall_ab("unfinished skip faceted", &plain_table, &wall_scene, true, false);
    }

    /// The run of the marked ground's ramps, and its jobs' cap.
    const MARKED_RUN: u8 = 5;

    struct WallScene {
        surface: MorkBlockId,
        centres: Vec<ChunkPos>,
        tops: HashMap<(i32, i32), ColumnTops>,
        slots: HashMap<ChunkPos, Vec<u8>>,
        grounds: HashMap<ChunkPos, ChunkGround>,
    }

    fn build_wall_scene(table: &MorkBlockTable, surface: MorkBlockId, wall: MorkBlockId) -> WallScene {
        let depth_at = |wx: i32, wy: i32, wz: i32| -> i16 {
            let rx = (wx.rem_euclid(32) - 16).abs();
            let rz = (wz.rem_euclid(32) - 16).abs();
            i16::try_from((6 - wy) * 256 + rx * 24 + rz * 16 - 192).expect("depth fits i16")
        };
        let mut centres = Vec::new();
        for cy in 0..2 {
            for cz in 0..4 {
                for cx in 0..4 {
                    centres.push(ChunkPos::new(cx, cy, cz));
                }
            }
        }
        let mut slots: HashMap<ChunkPos, Vec<u8>> = HashMap::new();
        let mut grounds: HashMap<ChunkPos, ChunkGround> = HashMap::new();
        let mut tops: HashMap<(i32, i32), ColumnTops> = HashMap::new();
        let mut blocks = air();
        for &centre in &centres {
            for n in 0..NEIGHBOURS {
                let pos = offset(centre, neighbour_offset(n));
                if slots.contains_key(&pos) {
                    continue;
                }
                let base = pos.voxel(0);
                let mut nodes = [0i16; FACET_NODES];
                for y in 0..NODES_A_SIDE {
                    for z in 0..NODES_A_SIDE {
                        for x in 0..NODES_A_SIDE {
                            let wx = base.x + i32::try_from(x * CELL_VOXELS).expect("fits");
                            let wy = base.y + i32::try_from(y * CELL_VOXELS).expect("fits");
                            let wz = base.z + i32::try_from(z * CELL_VOXELS).expect("fits");
                            nodes[x + NODES_A_SIDE * (z + NODES_A_SIDE * y)] = depth_at(wx, wy, wz);
                        }
                    }
                }
                let raw = ChunkGround::new(nodes);
                for i in 0..VOLUME {
                    let (lx, ly, lz) = local_xyz(i);
                    let wy = base.y + i32::try_from(ly).expect("fits");
                    let in_building = (0..=1).contains(&pos.y) && (4..28).contains(&wy);
                    let is_wall = in_building && (lx % 5 == 1 || lz % 5 == 1);
                    let is_opening = ly % 4 == 2 && (lx % 5 == 3 || lz % 5 == 3);
                    let is_floor = in_building && ly.is_multiple_of(4) && !(lx + lz).is_multiple_of(3);
                    blocks[i] = if (is_wall && !is_opening) || is_floor {
                        Voxel::new(wall, RampMode::Off).expect("fits")
                    } else if in_building && (2..14).contains(&lx) && (2..14).contains(&lz) && wy >= 6 {
                        Voxel::new(AIR, RampMode::Off).expect("fits")
                    } else if raw.filled([lx, ly, lz]) {
                        Voxel::new(surface, RampMode::Default).expect("fits")
                    } else {
                        Voxel::default()
                    };
                }
                let cg = chunk_ground_from(nodes, &blocks, table);
                let entry = tops.entry((pos.x, pos.z)).or_insert([NO_TOP; AREA]);
                for i in 0..VOLUME {
                    let (lx, ly, lz) = local_xyz(i);
                    if table.opaque(blocks[i].block()) {
                        let wy = base.y + i32::try_from(ly).expect("fits");
                        let ci = column_index(lx, lz);
                        entry[ci] = entry[ci].max(wy);
                    }
                }
                let mut slot = vec![0; SLOT_BYTES];
                chunk::store(&blocks, &mut slot);
                slots.insert(pos, slot);
                grounds.insert(pos, cg);
            }
        }
        WallScene { surface, centres, tops, slots, grounds }
    }

    #[derive(Default)]
    struct BenchSample {
        timings: Vec<Duration>,
        quads: usize,
        finished: usize,
        slid: usize,
        cut_finished: usize,
    }

    #[allow(clippy::cast_precision_loss)]
    fn delta_pct(base: u128, after: u128) -> f64 {
        if base == 0 { 0.0 } else { (after as f64 - base as f64) * 100.0 / base as f64 }
    }

    fn summarise_sample(sample: &mut BenchSample) -> (u128, u128, u128) {
        let count = u32::try_from(sample.timings.len()).expect("count");
        let mean = (sample.timings.iter().sum::<Duration>() / count).as_micros();
        sample.timings.sort_unstable();
        (percentile(&sample.timings, 0.5).as_micros(), percentile(&sample.timings, 0.99).as_micros(), mean)
    }

    fn bench_wall_ab(label: &str, table: &MorkBlockTable, scene: &WallScene, faceted: bool, expect_finished: bool) {
        let mut volume = LightVolume::new();
        let mut slopes = Slopes::default();
        let mut mesher = Mesher::new();
        let mut finisher = Finisher::new();
        let mut quads = Vec::with_capacity(MAX_QUADS);
        let mut off = BenchSample::default();
        let mut on = BenchSample::default();

        for pass in 0..AB_PASSES {
            // Interleave off/on order across passes so frequency/thermal drift affects both alike.
            let order = if pass.is_multiple_of(2) { [false, true] } else { [true, false] };
            for enabled in order {
                let sample = if enabled { &mut on } else { &mut off };
                for &centre in &scene.centres {
                    let columns: [&ColumnTops; NEIGHBOUR_COLUMNS] = std::array::from_fn(|c| {
                        let [dx, dz] = neighbour_column_offset(c);
                        &scene.tops[&(centre.x + dx, centre.z + dz)]
                    });
                    let sources: [&[u8]; NEIGHBOURS] =
                        std::array::from_fn(|n| scene.slots[&offset(centre, neighbour_offset(n))].as_slice());
                    let cg = &scene.grounds[&centre];
                    let adj: [Option<&ChunkGround>; 6] = ADJ.map(|dir| scene.grounds.get(&offset(centre, dir)));
                    let started = thread_cpu::used();
                    volume.begin(centre, columns);
                    for (n, source) in sources.into_iter().enumerate() {
                        volume.lay_slot(n, source, table);
                    }
                    quads.clear();
                    if faceted {
                        if Mesher::has_faces_faceted(&volume, cg) {
                            volume.flood(table);
                            mesher.mesh_faceted(&volume, cg, adj, |_, _| scene.surface, 0, &mut quads);
                            if enabled {
                                finisher.finish(&volume, FinishGround::Faceted(cg), table, 0, &mut quads);
                            }
                        }
                    } else {
                        slopes.derive(&volume, &JobGround::new(centre, sources.map(Some)), table, 0);
                        if Mesher::has_faces(&volume, &slopes) {
                            volume.flood(table);
                            mesher.mesh(&volume, &slopes, &mut quads);
                            if enabled {
                                finisher.finish(&volume, FinishGround::Slopes(&slopes), table, 0, &mut quads);
                            }
                        }
                    }
                    let took = thread_cpu::since(started).expect("the system tells the thread's CPU");
                    std::hint::black_box(&quads);
                    if pass == 0 {
                        sample.quads += quads.len();
                        sample.finished += quads.iter().filter(|q| q.tone() != 0).count();
                        sample.slid += quads.iter().filter(|q| q.is_slid()).count();
                        sample.cut_finished +=
                            quads.iter().filter(|q| q.is_facet() && q.facet_cut() && q.tone() != 0).count();
                    } else {
                        sample.timings.push(took);
                    }
                }
            }
        }

        assert_eq!((off.finished, off.slid, off.cut_finished), (0, 0, 0), "{label}: control must have zero finish");
        if expect_finished {
            assert!(on.finished > 0 && on.slid > 0, "{label}: expected finished and slid quads");
            if faceted {
                assert!(on.cut_finished > 0, "{label}: expected finished cut facets on hillside");
            }
        } else {
            assert_eq!((on.finished, on.slid, on.cut_finished), (0, 0, 0), "{label}: skip must paint nothing");
        }

        let (off_p50, off_p99, off_mean) = summarise_sample(&mut off);
        let (on_p50, on_p99, on_mean) = summarise_sample(&mut on);
        println!(
            "mesh-job A/B [{}, {label}]: {} chunks x {} passes, {} quads ({} finished, {} slid, {} cut-finished); \
             off p50 {off_p50} p99 {off_p99} mean {off_mean} us | on p50 {on_p50} p99 {on_p99} mean {on_mean} us \
             (delta p50 {:+.1}% mean {:+.1}%)",
            thread_cpu::CLOCK,
            scene.centres.len(),
            AB_PASSES - 1,
            on.quads,
            on.finished,
            on.slid,
            on.cut_finished,
            delta_pct(off_p50, on_p50),
            delta_pct(off_mean, on_mean),
        );
    }

    /// The chunks of a set's map, as a client holds them, and what a worker meshes them with.
    struct MapJobs {
        table: MorkBlockTable,
        worldgen: MorkWorldgen,
        squares: TestSquares,
        slots: HashMap<ChunkPos, Vec<u8>>,
        grounds: HashMap<ChunkPos, ChunkGround>,
        tops: HashMap<(i32, i32), ColumnTops>,
        volume: LightVolume,
        mesher: Mesher,
        finisher: Finisher,
        quads: Vec<Quad>,
        /// What the map's buildings wear, if they are to be drawn with it.
        trim: Option<TrimLibrary>,
        trim_quads: Vec<Quad>,
    }

    impl MapJobs {
        fn new(content: &SharedContent, seed: u64) -> Self {
            let map = std::sync::Arc::new(content.map().expect("the set has a map"));
            Self {
                table: content.table(),
                worldgen: content.worldgen(),
                trim: Some(content.trim(&map.buildings)).filter(|trim| !trim.is_empty()),
                trim_quads: Vec::with_capacity(MAX_TRIM),
                squares: TestSquares::new(map, seed),
                slots: HashMap::new(),
                grounds: HashMap::new(),
                tops: HashMap::new(),
                volume: LightVolume::new(),
                mesher: Mesher::new(),
                finisher: Finisher::new(),
                quads: Vec::with_capacity(MAX_QUADS),
            }
        }

        /// Generates the chunks from `low` to `high` and those beside them. A column's top is the highest of what is
        /// held of it.
        fn hold(&mut self, low: ChunkPos, high: ChunkPos) {
            let mut blocks = air();
            for (x, z) in (low.x - 1..=high.x + 1).flat_map(|x| (low.z - 1..=high.z + 1).map(move |z| (x, z))) {
                for y in low.y - 1..=high.y + 1 {
                    let pos = ChunkPos::new(x, y, z);
                    if self.slots.contains_key(&pos) {
                        continue;
                    }
                    let square = square_of(pos);
                    self.squares.make(square);
                    let (worldgen, table, squares) = (&self.worldgen, &self.table, &self.squares);
                    let ground = squares.read(square, |built| {
                        generate_map_chunk(worldgen, table, squares.map(), built, squares.seed(), pos, &mut blocks)
                    });
                    self.grounds.insert(pos, ground);
                    let tops = self.tops.entry((x, z)).or_insert([NO_TOP; AREA]);
                    for (index, voxel) in blocks.iter().enumerate().filter(|(_, voxel)| table.opaque(voxel.block())) {
                        let (lx, _, lz) = local_xyz(index);
                        let top = &mut tops[column_index(lx, lz)];
                        *top = (*top).max(pos.voxel(index).y);
                        assert!(voxel.block() != AIR);
                    }
                    let mut slot = vec![0; SLOT_BYTES];
                    chunk::store(&blocks, &mut slot);
                    self.slots.insert(pos, slot);
                }
            }
        }

        /// The near job of the chunk at `centre`, as a client's worker does it (`workers::mesh_chunk`) but for storing
        /// the mesh: how long it took, and its quads and trim.
        fn time(&mut self, centre: ChunkPos) -> (Duration, [usize; 2]) {
            let Self {
                table,
                worldgen,
                squares,
                slots,
                grounds,
                tops,
                volume,
                mesher,
                finisher,
                quads,
                trim,
                trim_quads,
            } = self;
            let columns: [&ColumnTops; NEIGHBOUR_COLUMNS] = std::array::from_fn(|c| {
                let [dx, dz] = neighbour_column_offset(c);
                &tops[&(centre.x + dx, centre.z + dz)]
            });
            let sources: [&[u8]; NEIGHBOURS] =
                std::array::from_fn(|n| slots[&offset(centre, neighbour_offset(n))].as_slice());
            let ground = &grounds[&centre];
            let beside = ADJ.map(|way| grounds.get(&offset(centre, way)));
            let started = thread_cpu::used();
            volume.begin(centre, columns);
            for (n, source) in sources.into_iter().enumerate() {
                volume.lay_slot(n, source, table);
            }
            quads.clear();
            trim_quads.clear();
            let has_faces = Mesher::has_faces_faceted(volume, ground);
            if has_faces {
                volume.flood(table);
                let surface = |built: SquareView<'_>| {
                    let (map, seed) = (squares.map(), squares.seed());
                    mesher.mesh_faceted(
                        volume,
                        ground,
                        beside,
                        |v, held| generated_sliver_block(worldgen, map, built, seed, v, held),
                        0,
                        quads,
                    );
                };
                squares.read(square_of(centre), surface);
                finisher.finish(volume, FinishGround::Faceted(ground), table, 0, quads);
            }
            if let Some(trim) = trim {
                let mut is_flooded = has_faces;
                let lay = |built: SquareView<'_>| {
                    let mut bared = Bared::default();
                    for near in built.buildings.iter().filter_map(|building| trim.near(&building.placed, centre)) {
                        if !std::mem::replace(&mut is_flooded, true) {
                            volume.flood(table);
                        }
                        near.draw(&squares.map().buildings, volume, table, &mut bared, |triangle| {
                            trim_quads.push(triangle);
                        });
                    }
                    if bared.any() {
                        quads.retain(|&quad| !bared.hides(quad));
                    }
                };
                squares.read(square_of(centre), lay);
            }
            let took = thread_cpu::since(started).expect("the system tells the thread's CPU");
            (took, [std::hint::black_box(quads).len(), std::hint::black_box(trim_quads).len()])
        }
    }

    /// The near jobs of the chunks round the town's street, where `harness run town-street-walk` walks: ground of a
    /// map, as every chunk of the world is, whose job is mostly the laying of its volume. What makes that dearer shows
    /// here in full, and in `bench`'s sloped ground, whose slopes are derived too, by half.
    #[test]
    #[ignore = "a measurement, run by name through scripts/world.sh"]
    fn street() {
        let path = mork_test_support::content::compiled("trial-town-street-walk");
        let content = SharedContent::load(&path).expect("the set");
        let server = ServerContent::load(&path).expect("the set");
        let spawn = VoxelPos::new(server.players.spawn_x, 0, server.players.spawn_z).chunk();
        let (low, high) = (offset(spawn, [-REACH, -BELOW, -REACH]), offset(spawn, [REACH, ABOVE, REACH]));
        let mut jobs = MapJobs::new(&content, server.world.terrain_seed);
        jobs.hold(low, high);
        let mut held: Vec<ChunkPos> = jobs.slots.keys().copied().collect();
        held.retain(|at| (low.x..=high.x).contains(&at.x) && (low.y..=high.y).contains(&at.y));
        held.retain(|at| (low.z..=high.z).contains(&at.z));
        held.sort_unstable_by_key(|at| (at.x, at.z, at.y));
        // The first pass faults the scratch in, untimed.
        let quads: usize = held.iter().map(|&at| jobs.time(at).1[0]).sum();
        let mut took: Vec<Duration> = (1..PASSES).flat_map(|_| held.clone()).map(|at| jobs.time(at).0).collect();
        let mean = took.iter().sum::<Duration>() / u32::try_from(took.len()).expect("a count of jobs");
        took.sort_unstable();
        println!(
            "mesh-job street [{}]: {} jobs a pass, {quads} quads, {} passes timed; p50 {} p99 {} mean {} us",
            thread_cpu::CLOCK,
            held.len(),
            PASSES - 1,
            percentile(&took, 0.5).as_micros(),
            percentile(&took, 0.99).as_micros(),
            mean.as_micros()
        );
    }

    /// The near job of each chunk that holds slants of the loft house, as the set `trial-slate-house` generates the
    /// house, without its trim and with it: `--ignored --exact mesh_job::loft_house`.
    #[test]
    #[ignore = "a measurement, run by name through scripts/world.sh"]
    fn loft_house() {
        const WORLD_SEED: u64 = 7;
        const JOBS: usize = 1_000;
        let content = SharedContent::load(&mork_test_support::content::compiled("trial-slate-house")).expect("the set");
        let slant = content.blocks().id("mork.building-blocks:slate_slant").expect("the set's slant");
        let squares = TestSquares::new(std::sync::Arc::new(content.map().expect("the set has a map")), WORLD_SEED);
        // The first house near the origin whose roof is of slants.
        let slates = |built: SquareView<'_>, building: &BuiltBuilding| {
            let ([x0, y0, z0], [x1, y1, z1]) = (building.bounds_min, building.bounds_max);
            let mut places = (y0..y1).flat_map(|y| (z0..z1).flat_map(move |z| (x0..x1).map(move |x| [x, y, z])));
            places.any(|[x, y, z]| {
                let word = building.sample_voxel(&squares.map().buildings, built.doors, x, y, z, y0);
                word.is_some_and(|word| word.block() == slant)
            })
        };
        let near = (-3..=3).flat_map(|z| (-3..=3).map(move |x| [x, z]));
        let (low, high) = near
            .into_iter()
            .find_map(|square| {
                squares.make(square);
                let house = |built: SquareView<'_>| {
                    let house = built.buildings.iter().find(|building| slates(built, building));
                    house.map(|house| (house.bounds_min, house.bounds_max))
                };
                squares.read(square, house)
            })
            .expect("a slate house near the origin");

        let [low, high] = [low, high.map(|c| c - 1)].map(|at| VoxelPos::new(at[0], at[1], at[2]).chunk());
        let mut jobs = MapJobs::new(&content, WORLD_SEED);
        jobs.hold(low, high);
        let house = (low.x..=high.x)
            .flat_map(|x| (low.z..=high.z).flat_map(move |z| (low.y..=high.y).map(move |y| ChunkPos::new(x, y, z))));
        // Each of them, and not the fullest, which is another chunk when shapes are drawn another way.
        for pos in
            house.filter(|pos| chunk::voxels(&jobs.slots[pos]).any(|voxel| voxel.block() == slant)).collect::<Vec<_>>()
        {
            for trim in [None, content.map().map(|map| content.trim(&map.buildings))] {
                jobs.trim = trim;
                // Counted by a first job, which also faults the scratch in.
                let [quads, trim_quads] = jobs.time(pos).1;
                let mut took: Vec<Duration> = (0..JOBS).map(|_| jobs.time(pos).0).collect();
                took.sort_unstable();
                println!(
                    "mesh-job loft house [{}]: {pos:?}, {quads} quads, {trim_quads} of trim, {JOBS} jobs; p50 {} p99 {} \
                     us",
                    thread_cpu::CLOCK,
                    percentile(&took, 0.5).as_micros(),
                    percentile(&took, 0.99).as_micros()
                );
            }
        }
    }

    fn time(
        label: &str,
        table: &MorkBlockTable,
        tops: &HashMap<(i32, i32), ColumnTops>,
        centres: &[ChunkPos],
        slots: &HashMap<ChunkPos, Vec<u8>>,
        cap: u8,
        finish: bool,
    ) {
        let mut volume = LightVolume::new();
        let mut slopes = Slopes::default();
        let mut mesher = Mesher::new();
        let mut finisher = Finisher::new();
        let mut quads = Vec::with_capacity(MAX_QUADS);
        let (mut all, mut with_faces, mut empty) = (Vec::new(), Vec::new(), Vec::new());
        let (mut faced, mut quad_count, mut sloped_count) = (0, 0, 0);
        for pass in 0..PASSES {
            for &centre in centres {
                let columns: [&ColumnTops; NEIGHBOUR_COLUMNS] = std::array::from_fn(|c| {
                    let [dx, dz] = neighbour_column_offset(c);
                    &tops[&(centre.x + dx, centre.z + dz)]
                });
                let sources: [&[u8]; NEIGHBOURS] =
                    std::array::from_fn(|n| slots[&offset(centre, neighbour_offset(n))].as_slice());
                let started = thread_cpu::used();
                volume.begin(centre, columns);
                for (n, source) in sources.into_iter().enumerate() {
                    volume.lay_slot(n, source, table);
                }
                quads.clear();
                slopes.derive(&volume, &JobGround::new(centre, sources.map(Some)), table, cap);
                let has_faces = Mesher::has_faces(&volume, &slopes);
                if has_faces {
                    volume.flood(table);
                    mesher.mesh(&volume, &slopes, &mut quads);
                    if finish {
                        finisher.finish(&volume, FinishGround::Slopes(&slopes), table, 0, &mut quads);
                    }
                }
                let took = thread_cpu::since(started).expect("the system tells the thread's CPU");
                std::hint::black_box(&quads);
                if pass == 0 {
                    faced += usize::from(has_faces);
                    quad_count += quads.len();
                    sloped_count += quads.iter().filter(|quad| quad.is_sloped()).count();
                    continue;
                }
                all.push(took);
                if has_faces { with_faces.push(took) } else { empty.push(took) }
            }
        }
        let mean = all.iter().sum::<Duration>() / u32::try_from(all.len()).expect("a count of jobs");
        for timings in [&mut all, &mut with_faces, &mut empty] {
            timings.sort_unstable();
        }
        let p50 = |sorted: &[Duration]| percentile(sorted, 0.5).as_micros();
        println!(
            "mesh-job bench [{}{label}]: {} jobs a pass, {faced} with faces, {quad_count} quads, {sloped_count} of \
             them sloped, {} passes timed; all p50 {} p99 {} mean {} us; with faces p50 {} us; empty p50 {} us",
            thread_cpu::CLOCK,
            centres.len(),
            PASSES - 1,
            p50(&all),
            percentile(&all, 0.99).as_micros(),
            mean.as_micros(),
            p50(&with_faces),
            p50(&empty)
        );
    }

    fn offset(pos: ChunkPos, [dx, dy, dz]: [i32; 3]) -> ChunkPos {
        ChunkPos::new(pos.x + dx, pos.y + dy, pos.z + dz)
    }
}

/// The cone's sim query alone (`Beam::light_at`, and the same through the beam's box,
/// `OpacityBox::light_at`, as the check and the cone jobs ask it), with one flashlight, over the
/// base set's generated terrain, the eye just above its surface: a fixed set of points filling
/// the volume ahead of the eye through the cone's reach (not samples of the terrain's surface),
/// every chunk of the beam's box generated and stored before the clock
/// runs. Timed in batches of points on the thread's CPU, so that the clock's reading is a small
/// part of a batch; the box's own build is timed beside it, as a cone job pays it a beam's pose
/// change. One run a process, by name through `scripts/world.sh`: `--ignored --exact
/// cone_query::bench`.
mod cone_query {
    use mork_core::actors::position::MorkPosition;
    use mork_core::content::ConeContent;
    use mork_core::thread_cpu;
    use mork_core::world::chunk::{Blocks, air};
    use mork_core::world::cone::{
        BEAM_BOX_CHUNKS, BEAM_BOX_CHUNKS_A_SIDE, BEAM_BOX_COLUMNS, BEAM_BOX_WORDS, Beam, OpacityBox, OpacityBoxWriter,
        beam_box_chunk_offset, beam_box_origin,
    };
    use mork_core::world::coords::{SHIFT, VOXELS_PER_METRE};
    use mork_core::world::light::ColumnTops;
    use mork_core::world::worldgen::{Generator, surface_height};
    use mork_test_support::wall::percentile;

    use super::*;

    const SEED: u64 = 5;
    /// The flashlight's cone, as the base content gives it (skelly's: 30 degrees to a side, 20 m).
    const FLASHLIGHT: ConeContent = ConeContent { half_angle_degrees: 30, range_m: 20 };
    const LEVEL: u8 = 15;
    /// Points a batch, batches timed and boxes built, each after one untimed pass.
    const BATCH: usize = 1000;
    const BATCHES: usize = 200;
    const BUILDS: usize = 50;

    #[test]
    #[ignore = "a measurement, run by name through scripts/world.sh"]
    #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, clippy::cast_precision_loss)] // small counts
    fn bench() {
        let world = support::shared();
        let (table, worldgen) = (world.table(), world.worldgen());
        let mut generator = Generator::new();
        let mut scratch = air();
        // The eye stands in the air a voxel and a half above the surface at the origin.
        let eye_voxel = VoxelPos::new(0, surface_height(&worldgen, SEED, 0, 0) + 2, 0);
        let first = beam_box_origin(eye_voxel).chunk();
        let mut tops: Vec<ColumnTops> = Vec::with_capacity(BEAM_BOX_COLUMNS);
        for dz in 0..BEAM_BOX_CHUNKS_A_SIDE as i32 {
            for dx in 0..BEAM_BOX_CHUNKS_A_SIDE as i32 {
                tops.push(generator.column_tops(&worldgen, SEED, first.x + dx, first.z + dz, &table, &mut scratch));
            }
        }
        let chunks: Vec<(ChunkPos, Box<Blocks>)> = (0..BEAM_BOX_CHUNKS)
            .map(|n| {
                let [dx, dy, dz] = beam_box_chunk_offset(n).map(|d| i32::try_from(d).expect("a few chunks"));
                let pos = ChunkPos::new(first.x + dx, first.y + dy, first.z + dz);
                let mut blocks = air();
                generator.generate_chunk(&worldgen, SEED, pos, &mut blocks);
                (pos, blocks)
            })
            .collect();
        let in_world = |v: VoxelPos| {
            let at = v.chunk();
            let (_, blocks) = &chunks[beam_chunk_number(first, at)];
            table.opaque(blocks[v.index()].block())
        };
        let build = |words: &mut [u32]| {
            let columns: [&ColumnTops; BEAM_BOX_COLUMNS] = std::array::from_fn(|c| &tops[c]);
            let mut writer = OpacityBoxWriter::begin(words, eye_voxel, columns);
            for (n, (_, blocks)) in chunks.iter().enumerate() {
                writer.lay(n, |index| blocks[index].bits(), &table);
            }
            assert_eq!(writer.finish(), 0, "a slant without its shape");
        };

        let eye = MorkPosition {
            chunk: [eye_voxel.chunk().x, eye_voxel.chunk().y, eye_voxel.chunk().z],
            offset: [eye_voxel.x, eye_voxel.y, eye_voxel.z]
                .map(|at| (at.rem_euclid(1 << SHIFT) as f32 + 0.5) / VOXELS_PER_METRE as f32),
        };
        // Looking level along +z.
        let beam = Beam::new(FLASHLIGHT, LEVEL, &eye, 0, 0);
        // A fixed set of points filling the volume ahead of the eye, through the cone's reach and a
        // little beyond its sides.
        let reach = beam.range;
        let mut state = 0x9e37_79b9_7f4a_7c15_u64;
        let mut unit = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 40) as f32 / (1u64 << 24) as f32
        };
        let points: Vec<[f32; 3]> = (0..BATCH * BATCHES)
            .map(|_| {
                let ahead = unit() * reach;
                let across = (unit() - 0.5) * 2.0 * ahead * 0.6;
                let up = (unit() - 0.5) * 2.0 * ahead * 0.6;
                [beam.eye[0] + across, beam.eye[1] + up, beam.eye[2] + ahead]
            })
            .collect();

        let mut words = vec![0u32; BEAM_BOX_WORDS];
        build(&mut words);
        let held = OpacityBox { words: &words, centre: eye_voxel };
        let lit_world = points.iter().filter(|&&p| beam.light_at(p, in_world) > 0).count();
        let lit_box = points.iter().filter(|&&p| held.light_at(&beam, p) > 0).count();
        assert_eq!(lit_world, lit_box, "the box answers as the world does");

        timed(&points, |p| held.light_at(&beam, *p));
        let through_box = timed(&points, |p| held.light_at(&beam, *p));
        let through_world = timed(&points, |p| beam.light_at(*p, in_world));
        let mut builds: Vec<Duration> = (0..BUILDS)
            .map(|_| {
                let started = thread_cpu::used();
                build(&mut words);
                std::hint::black_box(&words);
                thread_cpu::since(started).expect("the system tells the thread's CPU")
            })
            .collect();
        builds.sort_unstable();
        println!(
            "cone-query bench [{}]: {} points in {BATCHES} batches of {BATCH}, {lit_box} lit; a point through the box \
             p50 {} p99 {} ns, through the world's voxels p50 {} p99 {} ns; the box ({} bytes) built p50 {} p99 {} us",
            thread_cpu::CLOCK,
            points.len(),
            percentile(&through_box, 0.5).as_nanos(),
            percentile(&through_box, 0.99).as_nanos(),
            percentile(&through_world, 0.5).as_nanos(),
            percentile(&through_world, 0.99).as_nanos(),
            BEAM_BOX_WORDS * size_of::<u32>(),
            percentile(&builds, 0.5).as_micros(),
            percentile(&builds, 0.99).as_micros(),
        );
    }

    /// What `query` costs a point, in each batch of `points`, sorted, on the thread's CPU.
    fn timed(points: &[[f32; 3]], mut query: impl FnMut(&[f32; 3]) -> u8) -> Vec<Duration> {
        let mut each: Vec<Duration> = points
            .chunks(BATCH)
            .map(|batch| {
                let started = thread_cpu::used();
                let lit: u32 = batch.iter().map(|p| u32::from(query(p))).sum();
                std::hint::black_box(lit);
                thread_cpu::since(started).expect("the system tells the thread's CPU")
                    / u32::try_from(BATCH).expect("a batch")
            })
            .collect();
        each.sort_unstable();
        each
    }

    /// The number among the beam's box's chunks, from `first`, of the chunk `at`.
    fn beam_chunk_number(first: ChunkPos, at: ChunkPos) -> usize {
        let d = |a: i32, f: i32| usize::try_from(a - f).expect("a chunk of the box");
        mork_core::world::cone::beam_box_chunk(d(at.x, first.x), d(at.y, first.y), d(at.z, first.z))
    }
}

/// The shipped client's counting allocator against the system's alone: an allocation and its free,
/// of a size the net runtime's churn has, through each, so the difference is the count's cost. Timed
/// in batches on the thread's CPU, the two interleaved batch by batch so that a host's drift falls on
/// both. One run a process, by name through `scripts/world.sh`: `--ignored --exact heap::bench`.
// An allocator is called through its unsafe trait, as the global allocator's caller does.
#[allow(unsafe_code)]
mod heap {
    use std::alloc::{GlobalAlloc, Layout, System};

    use mork_core::thread_cpu;
    use mork_heap::CountingAllocator;
    use mork_test_support::wall::percentile;

    use super::*;

    /// Allocations and frees a timed batch.
    const BATCH: u32 = 10_000;
    const BATCHES: usize = 200;
    /// Bytes an allocation asks for: a small buffer, as most of the runtime's are.
    const SIZE: usize = 64;

    /// The thread's CPU on one allocation and its free through `allocator`, over a batch.
    fn batch(allocator: &impl GlobalAlloc, layout: Layout) -> Duration {
        let started = thread_cpu::used();
        for _ in 0..BATCH {
            // SAFETY: the layout has a non-zero size, and what is allocated is freed with it.
            unsafe {
                let at = allocator.alloc(layout);
                assert!(!at.is_null(), "the system allocates");
                allocator.dealloc(std::hint::black_box(at), layout);
            }
        }
        thread_cpu::since(started).expect("the system tells the thread's CPU") / BATCH
    }

    #[test]
    #[ignore = "a measurement, run by name through scripts/world.sh"]
    fn bench() {
        let layout = Layout::from_size_align(SIZE, 8).expect("a valid layout");
        let (mut counting, mut system) = (Vec::with_capacity(BATCHES), Vec::with_capacity(BATCHES));
        for _ in 0..BATCHES {
            counting.push(batch(&CountingAllocator, layout));
            system.push(batch(&System, layout));
        }
        counting.sort_unstable();
        system.sort_unstable();
        let p50 = |sorted: &[Duration]| percentile(sorted, 0.5).as_nanos();
        println!(
            "heap bench [{}]: {BATCHES} batches of {BATCH} allocations of {SIZE} bytes and their frees; an allocation \
             and its free p50 {} ns counted, {} ns the system's alone",
            thread_cpu::CLOCK,
            p50(&counting),
            p50(&system)
        );
    }
}

/// The frame's boundary alone, as the client calls it once a frame (`mork_core_frame_begin`): the
/// workers' running totals read and differenced into the row that ends, and the next row begun over
/// the oldest. Too small for a frame run to see beside a frame's work, so it is timed here, in
/// batches on the thread's CPU, of a core holding its content, its ring full. One run a process, by
/// name through `scripts/world.sh`: `--ignored --exact frame_boundary::bench`.
mod frame_boundary {
    use mork_capi::state::MorkResult;
    use mork_core::thread_cpu;
    use mork_test_support::wall::percentile;

    use super::*;

    /// Boundaries a timed batch, so the clock's own reading is a small part of a batch.
    const BATCH: u32 = 1000;
    /// Batches timed, after untimed ones that fill the base content's ring.
    const BATCHES: usize = 200;
    const UNTIMED: u32 = 4;
    /// The frame interval the boundaries are stamped at.
    const INTERVAL_NS: u64 = 16_666_667;

    #[test]
    #[ignore = "a measurement, run by name through scripts/world.sh"]
    fn bench() {
        let mut client = ScriptedClient::start(None);
        let core = client.core();
        let mut start_ns = 0;
        let mut boundaries = |count: u32| {
            for _ in 0..count {
                start_ns += INTERVAL_NS;
                assert_eq!(core.begin_frame(start_ns), MorkResult::Ok);
            }
        };
        boundaries(BATCH * UNTIMED);
        let mut each: Vec<Duration> = (0..BATCHES)
            .map(|_| {
                let started = thread_cpu::used();
                boundaries(BATCH);
                thread_cpu::since(started).expect("the system tells the thread's CPU") / BATCH
            })
            .collect();
        each.sort_unstable();
        println!(
            "frame-boundary bench [{}]: {BATCHES} batches of {BATCH} boundaries; a boundary p50 {} p99 {} ns",
            thread_cpu::CLOCK,
            percentile(&each, 0.5).as_nanos(),
            percentile(&each, 0.99).as_nanos()
        );
    }
}

/// What a sweep of a body's box on faceted ground costs (`mork_core::movement::facets`): a pass is a turn of each of as
/// many bodies as a horde has hunters, and a turn gathers the body's cells and makes the sweeps of a walk that asks for
/// a jump and then a step. On both patches of ground, untouched and with marks strewn on them, pass by pass in turn so
/// that a host's drift falls on all, and then the same bodies with one walk a turn. Each pass is timed on the thread's
/// CPU. One run a process, by name through `scripts/world.sh`: `--ignored --exact facet_sweep::bench`.
mod facet_sweep {
    use mork_core::movement::facets::patches::{CALM, Patch, ROUGH, Store};
    use mork_core::movement::facets::{Aabb, Axis, BodyBox, CELL, Cells, Face, Gathered, Limit, METRE, Sweep, VOXEL};
    use mork_core::thread_cpu;
    use mork_test_support::wall::percentile;

    use super::*;

    const BODIES: usize = 256;
    /// Places of each body, a tenth of a metre apart along its heading: a pass takes the next.
    const PLACES: usize = 60;
    const PASSES: usize = 10_000;
    const SEED: u64 = 0x5eed_0fba_11ad;
    /// The squared tangent of 50 degrees in 65536ths.
    const LIMIT: Limit = Limit::new(93_080).expect("50 degrees");
    const CHUNK: i32 = 16 * VOXEL;

    const TENTH: i32 = METRE / 10;
    const SIXTEENTH: i32 = METRE / 16;

    /// The sweeps of one walk, in order: the axis, the way, and whether the box then stays where it got to. A level way
    /// takes the sign of the body's heading. A turn walks twice from its place: for the jump and for the step. The list
    /// is read from the code of a trial's walk, not counted in a run.
    const WALK: [(Axis, i32, bool); 13] = [
        (Axis::X, TENTH, true),
        (Axis::Y, -SIXTEENTH, true),
        (Axis::X, TENTH, true),
        (Axis::Y, SIXTEENTH, true),
        (Axis::X, TENTH, true),
        (Axis::Y, -SIXTEENTH, true),
        (Axis::X, TENTH, true),
        (Axis::Y, -SIXTEENTH, true),
        (Axis::Z, TENTH, true),
        (Axis::Y, -SIXTEENTH, true),
        (Axis::Z, TENTH, true),
        (Axis::Y, -SIXTEENTH, true),
        (Axis::Y, -1, false),
    ];
    #[allow(clippy::cast_possible_truncation)] // a handful
    const SWEEPS: u32 = 2 * WALK.len() as u32;

    /// A body at one of its places, ready to take its turn.
    #[derive(Clone, Copy)]
    struct Turn {
        chunk: ChunkPos,
        /// From the chunk's low corner, as are the cells gathered.
        body: Aabb,
        bounds: Aabb,
        /// The signs of a level sweep along x and along z.
        heading: [i32; 2],
    }

    impl Turn {
        /// The turn of a box whose feet are at `feet`, in units from the world's origin.
        fn at(size: BodyBox, feet: [i32; 3], heading: [i32; 2]) -> Self {
            let [x, y, z] = feet.map(|c| c.div_euclid(CHUNK));
            let within = feet.map(|c| c.rem_euclid(CHUNK));
            // The reach of a walking body: 3 cells by 5 by 3 about its feet's.
            let cell = within.map(|c| c.div_euclid(CELL));
            let bounds = Aabb {
                low: [cell[0] - 1, cell[1] - 2, cell[2] - 1].map(|c| c * CELL),
                high: [cell[0] + 2, cell[1] + 3, cell[2] + 2].map(|c| c * CELL),
            };
            Self { chunk: ChunkPos::new(x, y, z), body: size.at(within), bounds, heading }
        }

        fn gather(&self, ground: &Store, cells: &mut Cells) -> Gathered {
            cells.gather(ground, self.chunk, &self.bounds).expect("45 cells")
        }

        /// The turn's sweeps over the gathered cells, each told to `each`.
        fn sweeps(&self, cells: &Cells, mut each: impl FnMut(Sweep)) {
            for _ in 0..2 {
                self.walk(cells, &mut each);
            }
        }

        /// One walk from the turn's place.
        fn walk(&self, cells: &Cells, each: &mut impl FnMut(Sweep)) {
            let mut body = self.body;
            for (axis, by, stays) in WALK {
                let by = match axis {
                    Axis::X => by * self.heading[0],
                    Axis::Y => by,
                    Axis::Z => by * self.heading[1],
                };
                let sweep = cells.sweep(&body, axis, by);
                if stays {
                    body = body.moved(axis, sweep.moved);
                }
                each(sweep);
            }
        }
    }

    /// Where the ground is under `from`: the box let down from there until a sweep meets something.
    fn let_down(ground: &Store, size: BodyBox, from: [i32; 3], cells: &mut Cells) -> [i32; 3] {
        let mut feet = from;
        loop {
            let chunk = feet.map(|c| c.div_euclid(CHUNK));
            let body = size.at(feet.map(|c| c.rem_euclid(CHUNK)));
            let mut bounds = body;
            bounds.low[1] -= 4 * METRE;
            let at = ChunkPos::new(chunk[0], chunk[1], chunk[2]);
            assert_eq!(cells.gather(ground, at, &bounds), Ok(Gathered::Whole), "the patch is held");
            assert!(!cells.overlaps(&body), "clear at {feet:?}");
            let sweep = cells.sweep(&body, Axis::Y, -4 * METRE);
            feet[1] += sweep.moved;
            if sweep.met.is_some() {
                assert_ne!(sweep.met, Some(Face::Unread), "the patch has a floor");
                return feet;
            }
        }
    }

    /// One patch, and every body's turns on it, by body and then by place.
    struct Ground {
        name: String,
        store: Store,
        turns: Vec<Turn>,
    }

    impl Ground {
        #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, clippy::cast_precision_loss)] // small counts
        fn new(patch: &Patch, strewn: bool, size: BodyBox) -> Self {
            let store = patch.store(strewn);
            let mut cells = Cells::new(LIMIT);
            let mut state = SEED;
            let mut unit = || {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                (state >> 40) as f32 / (1u64 << 24) as f32
            };
            let top = (patch.origin[1] + patch.height + 4) * VOXEL;
            let mut turns = Vec::with_capacity(BODIES * PLACES);
            for _ in 0..BODIES {
                // Far enough in that the 6 m of places and the cells about them lie on the patch.
                let [x, z] = [patch.origin[0], patch.origin[2]]
                    .map(|c| (c + 20) * VOXEL + (unit() * 24.0 * VOXEL as f32) as i32);
                let angle = unit() * std::f32::consts::TAU;
                let step = [angle.cos(), angle.sin()].map(|c| (c * TENTH as f32).round() as i32);
                let heading = step.map(|c| if c < 0 { -1 } else { 1 });
                for place in 0..PLACES as i32 {
                    let from = [x + place * step[0], top, z + place * step[1]];
                    turns.push(Turn::at(size, let_down(&store, size, from, &mut cells), heading));
                }
            }
            let name = format!("{}{}", patch.name, if strewn { " strewn" } else { "" });
            Self { name, store, turns }
        }

        /// The turns of pass `n`.
        fn pass(&self, n: usize) -> impl Iterator<Item = &Turn> {
            self.turns.iter().skip(n % PLACES).step_by(PLACES)
        }

        /// How many of the sweeps of every place met something.
        fn met(&self) -> u32 {
            let mut cells = Cells::new(LIMIT);
            let mut met = 0;
            for turn in &self.turns {
                assert_eq!(turn.gather(&self.store, &mut cells), Gathered::Whole, "the patch is held");
                turn.sweeps(&cells, |sweep| {
                    assert_ne!(sweep.met, Some(Face::Unread), "a walk stays in its reach");
                    met += u32::from(sweep.met.is_some());
                });
            }
            met
        }
    }

    fn timed(work: impl FnOnce()) -> Duration {
        let started = thread_cpu::used();
        work();
        thread_cpu::since(started).expect("the system tells the thread's CPU")
    }

    #[test]
    #[ignore = "a measurement, run by name through scripts/world.sh"]
    #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, clippy::cast_precision_loss)] // small counts
    fn bench() {
        let kind = &support::shared().actors().kinds["mork.bestiary:zombie_1"];
        let size = BodyBox::new(kind.habitus.radius, kind.habitus.height);
        let grounds: Vec<Ground> = [ROUGH, CALM]
            .iter()
            .flat_map(|patch| [false, true].map(|strewn| Ground::new(patch, strewn, size)))
            .collect();
        let met: Vec<u32> = grounds.iter().map(Ground::met).collect();

        let mut cells = Cells::new(LIMIT);
        let mut passes = vec![Vec::with_capacity(PASSES); grounds.len()];
        let mut gathers = vec![Vec::with_capacity(PASSES); grounds.len()];
        for n in 0..PASSES {
            for (g, ground) in grounds.iter().enumerate() {
                passes[g].push(timed(|| {
                    for turn in ground.pass(n) {
                        std::hint::black_box(turn.gather(&ground.store, &mut cells));
                        turn.sweeps(&cells, |sweep| {
                            std::hint::black_box(sweep);
                        });
                    }
                }));
            }
        }
        // Apart, so that no pass of the gathering finds what its sweeps' pass just read.
        for n in 0..PASSES {
            for (g, ground) in grounds.iter().enumerate() {
                gathers[g].push(timed(|| {
                    for turn in ground.pass(n) {
                        std::hint::black_box(turn.gather(&ground.store, &mut cells));
                        std::hint::black_box(&cells);
                    }
                }));
            }
        }

        // The same bodies with one walk a gathering, as a turn that answered its jump out of the step's walk would be.
        let mut walks = vec![Vec::with_capacity(PASSES); grounds.len()];
        for n in 0..PASSES {
            for (g, ground) in grounds.iter().enumerate() {
                walks[g].push(timed(|| {
                    for turn in ground.pass(n) {
                        std::hint::black_box(turn.gather(&ground.store, &mut cells));
                        turn.walk(&cells, &mut |sweep| {
                            std::hint::black_box(sweep);
                        });
                    }
                }));
            }
        }

        let sweeps = (BODIES * PLACES) as u32 * SWEEPS;
        for (g, ground) in grounds.iter().enumerate() {
            passes[g].sort_unstable();
            gathers[g].sort_unstable();
            walks[g].sort_unstable();
            let a_turn = |sorted: &[Duration]| percentile(sorted, 0.99).as_nanos() as f64 / BODIES as f64;
            println!(
                "facet-sweep bench [{}]: {}: {PASSES} passes of {BODIES} turns of {SWEEPS} sweeps; a sweep p99 {:.3} \
                 us, the gathering in it; the gathering alone p99 {:.3} us a turn; {} of {sweeps} sweeps met something",
                thread_cpu::CLOCK,
                ground.name,
                a_turn(&passes[g]) / f64::from(SWEEPS) / 1000.0,
                a_turn(&gathers[g]) / 1000.0,
                met[g],
            );
            println!(
                "facet-sweep bench [{}]: {}: {PASSES} passes of {BODIES} turns of one walk of {} sweeps; a pass p99 \
                 {:.3} ms, the gathering in it",
                thread_cpu::CLOCK,
                ground.name,
                WALK.len(),
                percentile(&walks[g], 0.99).as_nanos() as f64 / 1e6,
            );
        }
    }
}

/// What a step on faceted ground costs beside today's step on cubes (`mork_core::movement::facets`), over the same
/// bodies from the same starts, the two in turns: passes of a horde's hunters, each with the jump it asks for, replays
/// of a player's prediction (bounded at `REPLAY_SWEEPS`), single steps of a player, and long replays run until those
/// sweeps are made. The cubes are the same ground, a voxel filled where the faceted ground has its middle, under the
/// same marks. Both patches, untouched and strewn, and two places that cost a body the most: a narrow gully under a
/// roof and hunters pressed against a wall. `MORK_FACET_PASSES` shortens a run by hand. One run a process, by name
/// through `scripts/world.sh`: `--ignored --exact facet_step::bench`. `facet_step::loft::bench` is the same over a
/// house whose roof is of slants.
mod facet_step {
    use mork_core::actors::position::MorkPosition;
    use mork_core::content::MorkHabitus;
    use mork_core::movement::facets::patches::{CALM, Patch, ROUGH, Store, chunk_of};
    use mork_core::movement::facets::{
        Aabb, Axis, BodyBox, CELL_VOXELS, Cells, Ground, Limit, METRE, Mark, Purpose, REPLAY_SWEEPS, Reach, Sweep,
        VOXEL, Watch, overlaps, replay, step, step_jumping, walks_on_facets,
    };
    use mork_core::movement::{ActorState, Ladders, Solids, jump_clears_step, step_seconds};
    use mork_core::predict::REPLAY_RING;
    use mork_core::thread_cpu;
    use mork_core::world::block::Facing;
    use mork_core::world::table::PosTable;
    use mork_test_support::wall::percentile;

    use super::*;

    const BODIES: usize = 256;
    /// Ticks of each body that are kept: a pass takes the next.
    const STATES: usize = 60;
    /// Ticks before them, in which a body comes down and gets to what stops it.
    const BEFORE: usize = 45;
    const PASSES: usize = 10_000;
    /// The gully takes one pass in this many, as one of its passes takes as long as a hundred others. It shares no
    /// divisor with the counts of bodies and ticks, so that every sample still has its turn.
    const NARROW_EVERY: usize = 19;
    /// The first places that get long replays: the four patches and the gully.
    const LONG_PLACES: usize = 5;
    /// How many bodies per place are timed as long replays, and how many times each is run (fastest counts).
    const LONG_REPLAYS: usize = 64;
    const LONG_RUNS: usize = 5;
    /// Enough steps for any body to spend all `REPLAY_SWEEPS` sweeps.
    const LONG_STEPS: usize = 4_000;
    /// Any-frame budget for a bounded long replay, in ns (3 ms).
    const LONG_LIMIT: i128 = 3_000_000;
    const REPLAY: usize = 12;
    const HZ: u32 = 30;
    const SEED: u64 = 0x5eed_0fba_11ad;
    /// The squared tangent of 50 degrees in 65536ths.
    const LIMIT: Limit = Limit::new(93_080).expect("50 degrees");
    const CHUNK: i32 = 16 * VOXEL;
    /// What the sweeps of a turn are counted by, in `Purpose`'s order.
    const FOR: [&str; 7] = ["walking", "following", "climbing", "borne", "falling", "jump", "step up"];

    /// The cubes of today's ground, a bit a voxel, found as a server finds its chunks.
    struct Cubes {
        index: PosTable<u32>,
        chunks: Vec<[u64; 64]>,
    }

    impl Solids for Cubes {
        fn solid(&self, voxel: [i32; 3]) -> bool {
            let [x, y, z] = voxel.map(|c| c.div_euclid(16));
            let Some(at) = self.index.get(ChunkPos::new(x, y, z)) else { return true };
            let [x, y, z] = voxel.map(|c| c.rem_euclid(16));
            let n = x + 16 * (z + 16 * y);
            #[allow(clippy::cast_sign_loss)] // within the chunk
            let n = n as usize;
            self.chunks[at as usize][n / 64] >> (n % 64) & 1 != 0
        }
    }

    impl Ladders for Cubes {
        fn ladder(&self, _: [i32; 3]) -> Option<Facing> {
            None
        }
    }

    /// The cubes of the ground `store` holds in the chunks from `from` to under `to`.
    fn cubes(store: &Store, from: [i32; 3], to: [i32; 3]) -> Cubes {
        let span: [i32; 3] = std::array::from_fn(|i| to[i] - from[i]);
        let count = usize::try_from(span.iter().product::<i32>()).expect("a few chunks");
        let mut out = Cubes { index: PosTable::new(count), chunks: Vec::with_capacity(count) };
        for cy in from[1]..to[1] {
            for cz in from[2]..to[2] {
                for cx in from[0]..to[0] {
                    let at = ChunkPos::new(cx, cy, cz);
                    let chunk = store.chunk(at).unwrap_or_else(|| panic!("{at:?} is held"));
                    let mut bits = [0_u64; 64];
                    for n in 0..4096_usize {
                        let voxel = [n % 16, n / 256, n / 16 % 16];
                        let solid = match chunk.mark(voxel) {
                            Some(mark) => mark == Mark::Whole,
                            None => chunk.filled(voxel),
                        };
                        bits[n / 64] |= u64::from(solid) << (n % 64);
                    }
                    out.index.insert(at, u32::try_from(out.chunks.len()).expect("a few")).expect("made for them");
                    out.chunks.push(bits);
                }
            }
        }
        out
    }

    /// A ground of hand-made chunks from `from` to under `to`, its depth in voxels at a place in voxels.
    fn made(from: [i32; 3], to: [i32; 3], depth: impl Fn([i32; 3]) -> i32) -> Store {
        let span: [i32; 3] = std::array::from_fn(|i| to[i] - from[i]);
        let mut store = Store::new(usize::try_from(span.iter().product::<i32>()).expect("a few chunks"));
        #[allow(clippy::cast_possible_wrap, clippy::cast_possible_truncation)] // 4
        let cell = CELL_VOXELS as i32;
        for y in from[1]..to[1] {
            for z in from[2]..to[2] {
                for x in from[0]..to[0] {
                    let at = ChunkPos::new(x, y, z);
                    let chunk = chunk_of(at, |node| {
                        let deep = depth(node.map(|c| c * cell)).saturating_mul(256);
                        i16::try_from(deep.clamp(i32::from(i16::MIN), i32::from(i16::MAX))).expect("clamped")
                    });
                    store.insert(at, chunk);
                }
            }
        }
        store
    }

    /// Where a body is put down, in metres, and which way it goes.
    #[derive(Clone, Copy)]
    struct Start {
        from: [f32; 3],
        yaw: u16,
        /// It starts on the ground and holds its heading; else it is let fall, and turns now and then.
        standing: bool,
    }

    /// One ground, both ways, and where its bodies start.
    struct Place {
        name: String,
        store: Store,
        cubes: Cubes,
        starts: Vec<Start>,
        /// The box of the gully's bodies, which is its own.
        narrow: bool,
    }

    fn unit(state: &mut u64) -> f32 {
        *state ^= *state << 13;
        *state ^= *state >> 7;
        *state ^= *state << 17;
        #[allow(clippy::cast_precision_loss)] // 24 bits
        let drawn = (*state >> 40) as f32 / (1u64 << 24) as f32;
        drawn
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // under a turn
    fn yaw(turns: f32) -> u16 {
        (turns.rem_euclid(1.0) * 65536.0) as u16
    }

    #[allow(clippy::cast_precision_loss)] // small counts
    fn patch_place(patch: &Patch, strewn: bool) -> Place {
        let store = patch.store(strewn);
        let low = patch.origin.map(|c| c.div_euclid(16));
        let high = [low[0] + 4, low[1] + patch.height / 16 + 1, low[2] + 4];
        let cubes = cubes(&store, [low[0], low[1] - 1, low[2]], high);
        let mut drawn = SEED;
        let [x, y, z] = patch.origin.map(|c| c as f32 * 0.5);
        let starts = (0..BODIES)
            .map(|_| Start {
                from: [
                    x + 10.0 + unit(&mut drawn) * 12.0,
                    y + patch.height as f32 * 0.5,
                    z + 10.0 + unit(&mut drawn) * 12.0,
                ],
                yaw: yaw(unit(&mut drawn)),
                standing: false,
            })
            .collect();
        let name = format!("{}{}", patch.name, if strewn { " strewn" } else { "" });
        Place { name, store, cubes, starts, narrow: false }
    }

    /// `h = x + |z − 2|` m under a roof at `y = x + 4` m, walked up and down along `z = 2`.
    fn gully() -> Place {
        let (from, to) = ([-2, -3, -1], [4, 4, 2]);
        let store = made(from, to, |[x, y, z]| (x + (z - 4).abs() - y).max(y - (x + 8)));
        let cubes = cubes(&store, from, to);
        let mut drawn = SEED;
        let starts = (0..BODIES)
            .map(|n| {
                // In the first half of a voxel the box is clear of both grounds. Between the faceted floor, under
                // its higher side, and the roof, over its lower one, it has a millimetre and a half to spare, and
                // starts on the floor: let fall, it comes to rest against the roof and can climb no further.
                #[allow(clippy::cast_precision_loss)] // under 16
                let x = -2.0 + (n / 2 % 16) as f32 * 0.5 + unit(&mut drawn) * 0.25;
                Start { from: [x, x + 0.50001, 2.0], yaw: if n % 2 == 0 { 16_384 } else { 49_152 }, standing: true }
            })
            .collect();
        Place { name: "gully under a roof".into(), store, cubes, starts, narrow: true }
    }

    /// Level ground and a wall of cubes across z = 10 m, which the bodies walk into at up to 45 degrees.
    fn pressed() -> Place {
        let (from, to) = ([-1, -2, -1], [5, 2, 3]);
        let mut store = made(from, to, |[_, y, _]| -y);
        for x in from[0] * 16..to[0] * 16 {
            for y in 0..8 {
                store.set_mark([x, y, 20], Some(Mark::Whole));
            }
        }
        let cubes = cubes(&store, from, to);
        let mut drawn = SEED;
        let starts = (0..BODIES)
            .map(|_| Start {
                from: [6.0 + unit(&mut drawn) * 20.0, 0.5, 7.5 + unit(&mut drawn) * 1.5],
                yaw: yaw((unit(&mut drawn) - 0.5) / 4.0),
                standing: false,
            })
            .collect();
        Place { name: "pressed against a wall".into(), store, cubes, starts, narrow: false }
    }

    /// A tick of a body: where it was, and what it was asked.
    #[derive(Clone, Copy)]
    struct Sample {
        state: ActorState,
        input: MoveInput,
    }

    fn input_of(start: Start, tick: usize) -> MoveInput {
        // Turns a little now and then, so that a body does not stay at what stops it for good.
        let turned = if start.standing { 0 } else { u16::try_from(tick / 30 * 3000).expect("a few turns") };
        MoveInput { forward: 127, yaw: start.yaw.wrapping_add(turned), ..MoveInput::neutral() }
    }

    /// What `next` makes of each start: by body, then by tick.
    fn walked(starts: &[Start], mut next: impl FnMut(&ActorState, MoveInput) -> ActorState) -> Vec<Sample> {
        let mut out = Vec::with_capacity(BODIES * STATES);
        for &start in starts {
            let position = MorkPosition::default().moved(start.from).expect("a place");
            let mut state = ActorState { position, grounded: start.standing, ..ActorState::default() };
            for tick in 0..BEFORE + STATES {
                let input = input_of(start, tick);
                if tick >= BEFORE {
                    out.push(Sample { state, input });
                }
                state = next(&state, input);
            }
        }
        out
    }

    fn assert_starts_clear(place: &Place, habitus: &MorkHabitus, cells: &mut Cells) {
        let size = BodyBox::new(habitus.radius, habitus.height);
        for start in &place.starts {
            let position = MorkPosition::default().moved(start.from).expect("a place");
            assert!(
                !overlaps(cells, habitus, &position, &place.store),
                "{}: {:?} in the ground",
                place.name,
                start.from
            );
            let body = size.at(from_chunk(&position, [0; 3]));
            let [first, last] = [body.low, body.high.map(|c| c - 1)].map(|corner| corner.map(|c| c.div_euclid(VOXEL)));
            for x in first[0]..=last[0] {
                for y in first[1]..=last[1] {
                    for z in first[2]..=last[2] {
                        assert!(!place.cubes.solid([x, y, z]), "{}: {:?} in the cubes", place.name, start.from);
                    }
                }
            }
        }
    }

    /// Today's turn of a hunter: the jump it asks for, then the step.
    fn old_turn(habitus: &MorkHabitus, cubes: &Cubes, sample: &Sample) -> ActorState {
        let dt = step_seconds(HZ);
        let mut input = sample.input;
        input.jump |= jump_clears_step(habitus, dt, &sample.state, input, cubes);
        mork_core::movement::step(habitus, dt, &sample.state, input, cubes)
    }

    fn old_step(habitus: &MorkHabitus, cubes: &Cubes, state: &ActorState, input: MoveInput) -> ActorState {
        mork_core::movement::step(habitus, step_seconds(HZ), state, input, cubes)
    }

    /// The sweeps of a turn by what they were for, the level lookups, and the raised moves.
    #[derive(Clone, Copy, Default)]
    struct Count {
        /// The step's own counter, summed over the turn or replay.
        counted: u32,
        sweeps: [u32; FOR.len()],
        /// Among `sweeps`, the looks of whether a body is borne.
        looks: u32,
        /// Voxels looked up while asking floor levels.
        asks: u32,
        raised: u32,
        met: u32,
    }

    impl Watch for Count {
        fn swept(&mut self, why: Purpose, _: &Aabb, _: Axis, _: i32, _: Sweep) {
            self.sweeps[why as usize] += 1;
        }

        fn looked(&mut self) {
            self.looks += 1;
        }

        fn asked(&mut self) {
            self.asks += 1;
        }

        fn raised(&mut self, met: bool) {
            self.raised += 1;
            self.met += u32::from(met);
        }
    }

    /// A position in units from the low corner of `chunk`.
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)] // near the chunk
    fn from_chunk(position: &MorkPosition, chunk: [i32; 3]) -> [i32; 3] {
        std::array::from_fn(|i| (position.chunk[i] - chunk[i]) * CHUNK + (position.offset[i] * METRE as f32) as i32)
    }

    /// The bodies of one place: what a kind's step on each ground makes of them.
    struct Cast {
        habitus: MorkHabitus,
        reach: Reach,
        old: Vec<Sample>,
        new: Vec<Sample>,
    }

    impl Cast {
        fn new(place: &Place, mut habitus: MorkHabitus, hunts: bool) -> Self {
            if place.narrow {
                habitus.radius = 0.25;
                habitus.height = 3.25 - 1573.0 / 1_048_576.0;
                // As tall as this, a faster fall would not fit the cells. Its bodies never fall so fast.
                habitus.terminal_speed = 30.0;
            }
            let reach = walks_on_facets("the bench's kind", &habitus, HZ, LIMIT).expect("its cells are gathered");
            let mut cells = Cells::new(LIMIT);
            assert_starts_clear(place, &habitus, &mut cells);
            let old = walked(&place.starts, |state, input| {
                if hunts {
                    old_turn(&habitus, &place.cubes, &Sample { state: *state, input })
                } else {
                    old_step(&habitus, &place.cubes, state, input)
                }
            });
            let new = walked(&place.starts, |state, input| {
                if hunts {
                    step_jumping(&mut cells, &reach, state, input, &place.store, &mut ())
                } else {
                    step(&mut cells, &reach, state, input, &place.store, &mut ())
                }
            });
            Self { habitus, reach, old, new }
        }

        /// A new hunter's turn, or a player's step.
        fn turn(
            &self,
            cells: &mut Cells,
            ground: &Store,
            state: &ActorState,
            input: MoveInput,
            hunts: bool,
        ) -> ActorState {
            if hunts {
                step_jumping(cells, &self.reach, state, input, ground, &mut ())
            } else {
                step(cells, &self.reach, state, input, ground, &mut ())
            }
        }

        /// `turn`, counted, and held to the reach and clear of the ground.
        fn counted(
            &self,
            place: &Place,
            state: &ActorState,
            input: MoveInput,
            hunts: bool,
            count: &mut Count,
        ) -> ActorState {
            let mut cells = Cells::new(LIMIT);
            let before: u32 = count.sweeps.iter().sum();
            let next = if hunts {
                step_jumping(&mut cells, &self.reach, state, input, &place.store, count)
            } else {
                step(&mut cells, &self.reach, state, input, &place.store, count)
            };
            let swept = cells.sweeps();
            let watched = count.sweeps.iter().sum::<u32>() - before;
            assert_eq!(swept, watched, "{}: counter ({swept}) and watch ({watched}) differ from {state:?}", place.name);
            count.counted += swept;
            assert!(swept > 0, "{}: no tick was made of {state:?}", place.name);
            assert_eq!(cells.outside(), 0, "{}: read past the reach from {state:?}", place.name);
            assert!(
                !overlaps(&mut cells, &self.habitus, &next.position, &place.store),
                "{}: in the ground after {state:?}",
                place.name
            );
            next
        }

        /// A bounded replay, counted, held to `REPLAY_SWEEPS`, the reach, and clear of the ground when kept.
        fn counted_replay(
            &self,
            place: &Place,
            state: &ActorState,
            seq: impl IntoIterator<Item = MoveInput>,
            count: &mut Count,
        ) -> Option<ActorState> {
            let mut cells = Cells::new(LIMIT);
            let before: u32 = count.sweeps.iter().sum();
            let end = replay(&mut cells, &self.reach, state, seq, &place.store, count);
            let swept = cells.sweeps();
            let watched = count.sweeps.iter().sum::<u32>() - before;
            assert_eq!(swept, watched, "{}: replay counter ({swept}) and watch ({watched}) differ", place.name);
            assert!(swept <= REPLAY_SWEEPS, "{}: replay swept {swept} (> {REPLAY_SWEEPS})", place.name);
            if end.is_none() {
                assert_eq!(swept, REPLAY_SWEEPS, "{}: thrown-away replay swept {swept}", place.name);
            }
            count.counted += swept;
            assert_eq!(cells.outside(), 0, "{}: replay read past the reach from {state:?}", place.name);
            if let Some(ref landed) = end {
                assert!(
                    !overlaps(&mut cells, &self.habitus, &landed.position, &place.store),
                    "{}: in the ground after replay from {state:?}",
                    place.name
                );
            }
            end
        }
    }

    /// The three things that are timed, each with its limit in ns.
    #[derive(Clone, Copy)]
    enum What {
        Pass,
        Replay,
        Single,
    }

    impl What {
        const ALL: [Self; 3] = [Self::Pass, Self::Replay, Self::Single];

        fn said(self) -> (&'static str, i128) {
            match self {
                Self::Pass => ("a pass of 256 hunters", 1_300_000),
                Self::Replay => ("a replay of 12", 500_000),
                Self::Single => ("a player's step", 50_000),
            }
        }
    }

    /// Which of a player's samples the `n`th replay or single step takes: another for each of the first 15,360.
    fn nth(n: usize) -> (usize, usize) {
        (n % BODIES, n / BODIES % STATES)
    }

    /// The inputs a replay steps through, from a sample on.
    fn inputs(samples: &[Sample], body: usize, tick: usize, steps: usize) -> impl Iterator<Item = MoveInput> {
        (0..steps).map(move |k| samples[body * STATES + (tick + k) % STATES].input)
    }

    /// Inputs for a long replay: turns roughly 50 degrees every half-second on the patches so the body stays inside
    /// the ground, and holds its heading in the gully.
    fn long_inputs(start: Start) -> impl Iterator<Item = MoveInput> {
        (0..LONG_STEPS).map(move |tick| {
            let turned = if start.standing { 0 } else { u16::try_from(tick / 15 * 9_000 % 65_536).expect("a turn") };
            MoveInput { forward: 127, yaw: start.yaw.wrapping_add(turned), ..MoveInput::neutral() }
        })
    }

    /// Inputs for a client-length long replay, bounded by `REPLAY_RING`.
    fn ring_long_inputs(start: Start) -> impl Iterator<Item = MoveInput> {
        long_inputs(start).take(REPLAY_RING)
    }

    fn old_timed(what: What, n: usize, place: &Place, hunters: &Cast, player: &Cast) {
        match what {
            What::Pass => {
                for sample in hunters.old.iter().skip(n % STATES).step_by(STATES) {
                    std::hint::black_box(old_turn(&hunters.habitus, &place.cubes, sample));
                }
            }
            What::Replay | What::Single => {
                let (body, tick) = nth(n);
                let steps = if matches!(what, What::Replay) { REPLAY } else { 1 };
                let mut state = player.old[body * STATES + tick].state;
                for input in inputs(&player.old, body, tick, steps) {
                    state = old_step(&player.habitus, &place.cubes, &state, input);
                }
                std::hint::black_box(state);
            }
        }
    }

    fn new_timed(what: What, n: usize, place: &Place, hunters: &Cast, player: &Cast, cells: &mut Cells) {
        match what {
            What::Pass => {
                for sample in hunters.new.iter().skip(n % STATES).step_by(STATES) {
                    let next = hunters.turn(cells, &place.store, &sample.state, sample.input, true);
                    std::hint::black_box(next);
                }
            }
            What::Replay => {
                let (body, tick) = nth(n);
                let state = player.new[body * STATES + tick].state;
                let end = replay(
                    cells,
                    &player.reach,
                    &state,
                    inputs(&player.new, body, tick, REPLAY),
                    &place.store,
                    &mut (),
                );
                std::hint::black_box(end);
            }
            What::Single => {
                let (body, tick) = nth(n);
                let sample = &player.new[body * STATES + tick];
                let next = player.turn(cells, &place.store, &sample.state, sample.input, false);
                std::hint::black_box(next);
            }
        }
    }

    fn timed(work: impl FnOnce()) -> i128 {
        let started = thread_cpu::used();
        work();
        let used = thread_cpu::since(started).expect("the system tells the thread's CPU");
        i128::try_from(used.as_nanos()).expect("a short while")
    }

    /// Each count's mean, p99 and most, over `counts`.
    fn spread(mut counts: Vec<u32>) -> String {
        counts.sort_unstable();
        #[allow(clippy::cast_precision_loss)] // small counts
        let mean = counts.iter().map(|&c| u64::from(c)).sum::<u64>() as f64 / counts.len() as f64;
        format!("{mean:.1}/{}/{}", percentile(&counts, 0.99), counts.last().expect("counts"))
    }

    /// A player's single steps in one place, `times` in the order they were taken and `sweeps` by sample: the costliest
    /// with what it swept, and what a sweep of the longer ones costs.
    fn steps_by_sweeps(name: &str, times: &[i128], sweeps: &[u32]) {
        let steps: Vec<(i128, u32)> = times.iter().copied().zip(sweeps.iter().copied().cycle()).collect();
        let &(most, swept) = steps.iter().max().expect("steps");
        // In thousandths of a nanosecond, so that the division loses nothing that is printed.
        let mut each: Vec<i128> =
            steps.iter().filter(|(_, n)| *n >= 100).map(|&(ns, n)| ns * 1000 / i128::from(n)).collect();
        each.sort_unstable();
        #[allow(clippy::cast_precision_loss)] // under a second
        let thousandth = |of: i128| of as f64 / 1000.0;
        let longer = if each.is_empty() {
            "no steps of 100 sweeps or more".to_owned()
        } else {
            format!(
                "p99 of a step's time over its sweeps {:.1} ns, over the {} steps of 100 sweeps or more",
                thousandth(percentile(&each, 0.99)),
                each.len()
            )
        };
        println!(
            "facet-step bench [{}]: {name}: a player's step, the costliest of {}: {:.1} us with {swept} sweeps; {longer}",
            thread_cpu::CLOCK,
            steps.len(),
            thousandth(most),
        );
    }

    /// Counts the sweeps of every sample, apart from the timing. Says how many each took in all.
    fn count(what: What, place: &Place, hunters: &Cast, player: &Cast) -> Vec<u32> {
        let cases = BODIES * STATES;
        let mut counts = Vec::with_capacity(cases);
        for n in 0..cases {
            let mut count = Count::default();
            match what {
                What::Pass => {
                    let sample = &hunters.new[n];
                    hunters.counted(place, &sample.state, sample.input, true, &mut count);
                }
                What::Replay => {
                    let (body, tick) = nth(n);
                    let state = player.new[body * STATES + tick].state;
                    let _ = player.counted_replay(place, &state, inputs(&player.new, body, tick, REPLAY), &mut count);
                }
                What::Single => {
                    let (body, tick) = nth(n);
                    let sample = &player.new[body * STATES + tick];
                    player.counted(place, &sample.state, sample.input, false, &mut count);
                }
            }
            counts.push(count);
        }
        let by: Vec<String> = FOR
            .iter()
            .enumerate()
            .map(|(i, name)| format!("{name} {}", spread(counts.iter().map(|c| c.sweeps[i]).collect())))
            .collect();
        let totals: Vec<u32> = counts.iter().map(|c| c.counted).collect();
        let total = spread(totals.clone());
        let looks = spread(counts.iter().map(|c| c.looks).collect());
        let asks = spread(counts.iter().map(|c| c.asks).collect());
        let raised: u64 = counts.iter().map(|c| u64::from(c.raised)).sum();
        let met: u64 = counts.iter().map(|c| u64::from(c.met)).sum();
        let one = match what {
            What::Pass => "a hunter's turn",
            _ => what.said().0,
        };
        println!(
            "facet-step bench: {}: sweeps of {one}, mean/p99/most over {cases}: {total} in all; {}; of them looks \
             {looks}, level asks {asks}; {met} of {raised} raised moves met something",
            place.name,
            by.join(", ")
        );
        totals
    }

    /// A step's sweeps on the rough patch, each cap about halfway to what it comes to with one saving out. At p99 it
    /// is 75, and 104 where every question of bearing is turned as a fall is. On average it is 15.1, and 18.8 where
    /// the raised feet serve one part each, which p99 does not show.
    #[test]
    fn a_step_sweeps_no_more_than_counted() {
        const P99_CAP: u32 = 88;
        const MEAN_CAP: u32 = 17;
        let place = patch_place(&ROUGH, false);
        let player = support::shared().actors().player_habitus();
        let reach = walks_on_facets("the bench's kind", &player, HZ, LIMIT).expect("its cells are gathered");
        let mut cells = Cells::new(LIMIT);
        let samples =
            walked(&place.starts, |state, input| step(&mut cells, &reach, state, input, &place.store, &mut ()));
        let mut counts: Vec<u32> = samples
            .iter()
            .map(|sample| {
                let _ = step(&mut cells, &reach, &sample.state, sample.input, &place.store, &mut ());
                cells.sweeps()
            })
            .collect();
        counts.sort_unstable();
        let p99 = percentile(&counts, 0.99);
        assert!(p99 <= P99_CAP, "a step's p99 is {p99} sweeps");
        let (all, steps) = (counts.iter().sum::<u32>(), u32::try_from(counts.len()).expect("the bench's cases"));
        assert!(all <= MEAN_CAP * steps, "{steps} steps took {all} sweeps");
    }

    /// The bench's ring-bounded long replay stops at `REPLAY_RING` (512) inputs on a wall-pressed body (where
    /// unbounded inputs spend > 1,000 steps to reach 5,200 sweeps) while still hitting 5,200 sweeps in 12–13 capped
    /// steps in the gully, and `step_overhead` fits a linear slope and intercept through equal-sweep samples.
    #[test]
    fn ring_bounded_long_replays_cap_steps_at_replay_ring_and_measure_step_overhead() {
        let (slope, base) = step_overhead(&[(10, 1_520_000), (210, 1_920_000), (1_010, 3_520_000)]);
        assert!((slope - 2_000.0).abs() < 1e-6, "per-step slope {slope} != 2000 ns");
        assert!((base - 1_500_000.0).abs() < 1e-6, "sweeps base {base} != 1500000 ns");
        let (flat_slope, flat_base) = step_overhead(&[(8, 1_400_000), (8, 1_600_000)]);
        assert_eq!(flat_slope, 0.0);
        assert!((flat_base - 1_500_000.0).abs() < 1e-6);

        let one = |place: &Place, mut habitus: MorkHabitus| {
            if place.narrow {
                habitus.radius = 0.25;
                habitus.height = 3.25 - 1573.0 / 1_048_576.0;
                habitus.terminal_speed = 30.0;
            }
            let reach = walks_on_facets("the bench's kind", &habitus, HZ, LIMIT).expect("its cells are gathered");
            let mut cells = Cells::new(LIMIT);
            let samples = walked(&place.starts[..1], |state, input| {
                step(&mut cells, &reach, state, input, &place.store, &mut ())
            });
            (reach, samples[0].state, place.starts[0])
        };

        let player = support::shared().actors().player_habitus();
        let wall = pressed();
        let (wall_reach, wall_state, wall_start) = one(&wall, player);
        let mut cells = Cells::new(LIMIT);

        let mut steps = 0_u32;
        let unbounded = replay(
            &mut cells,
            &wall_reach,
            &wall_state,
            long_inputs(wall_start).inspect(|_| steps += 1),
            &wall.store,
            &mut (),
        );
        assert!(unbounded.is_none());
        assert_eq!(cells.sweeps(), 5_200);
        assert!(steps > 1_000, "wall replay took only {steps} steps to spend 5,200 sweeps");

        let mut steps = 0_u32;
        let bounded = replay(
            &mut cells,
            &wall_reach,
            &wall_state,
            ring_long_inputs(wall_start).inspect(|_| steps += 1),
            &wall.store,
            &mut (),
        );
        assert!(bounded.is_some(), "ring-bounded wall replay should finish at REPLAY_RING inside 5,200 sweeps");
        assert_eq!(steps as usize, REPLAY_RING);
        assert!(cells.sweeps() < 5_200);

        let gully_place = gully();
        let (gully_reach, gully_state, gully_start) = one(&gully_place, player);
        let mut steps = 0_u32;
        let gully_end = replay(
            &mut cells,
            &gully_reach,
            &gully_state,
            ring_long_inputs(gully_start).inspect(|_| steps += 1),
            &gully_place.store,
            &mut (),
        );
        assert!(gully_end.is_none());
        assert_eq!(cells.sweeps(), 5_200);
        let whole = steps.saturating_sub(1);
        assert!((12..=13).contains(&whole), "gully ring-bounded replay took {whole} whole steps");
    }

    #[test]
    #[ignore = "a measurement, run by name through scripts/world.sh"]
    fn bench() {
        #[allow(clippy::disallowed_methods, reason = "a short run by hand")]
        let passes = std::env::var("MORK_FACET_PASSES").map_or(PASSES, |v| v.parse().expect("a number"));
        let kinds = &support::shared().actors().kinds;
        let zombie = kinds["mork.bestiary:zombie_1"].habitus;
        let player = support::shared().actors().player_habitus();
        let places = [
            patch_place(&ROUGH, false),
            patch_place(&ROUGH, true),
            patch_place(&CALM, false),
            patch_place(&CALM, true),
            gully(),
            pressed(),
        ];
        let casts: Vec<[Cast; 2]> =
            places.iter().map(|place| [Cast::new(place, zombie, true), Cast::new(place, player, false)]).collect();
        // Of each place, the sweeps of each single step.
        let singles: Vec<Vec<u32>> = places
            .iter()
            .zip(&casts)
            .map(|(place, [hunters, player])| {
                let [_, _, single] = What::ALL.map(|what| count(what, place, hunters, player));
                single
            })
            .collect();

        let mut cells = Cells::new(LIMIT);
        for what in What::ALL {
            let mut times = vec![[const { Vec::new() }; 3]; places.len()];
            for [old, new, apart] in &mut times {
                for of in [old, new, apart] {
                    of.reserve_exact(passes);
                }
            }
            for n in 0..passes {
                for (g, (place, [hunters, player])) in places.iter().zip(&casts).enumerate() {
                    if place.narrow && matches!(what, What::Pass) && n % NARROW_EVERY != 0 {
                        continue;
                    }
                    let old = timed(|| old_timed(what, n, place, hunters, player));
                    let new = timed(|| new_timed(what, n, place, hunters, player, &mut cells));
                    times[g][0].push(old);
                    times[g][1].push(new);
                    times[g][2].push(new - old);
                }
            }
            for ((place, of), sweeps) in places.iter().zip(times).zip(&singles) {
                against_limit(what, place, of, sweeps);
            }
        }
        long_replays(&places[..LONG_PLACES], &casts[..LONG_PLACES], passes.clamp(16, LONG_REPLAYS), &mut cells);
    }

    /// Ordinary least squares of equal-sweep replay time (ns) against whole steps: returns `(slope_ns, base_ns)`
    /// where `time_ns ≈ base_ns + slope_ns * whole_steps`. Because the sweep mix changes along each walk, this is a
    /// linear fit across the replays rather than an isolated per-step measurement.
    fn step_overhead(samples: &[(u32, i128)]) -> (f64, f64) {
        #[allow(clippy::cast_precision_loss)] // counts <= 320, times under a second
        let (n, mean_x, mean_y) = {
            let n = samples.len() as f64;
            let mean_x = samples.iter().map(|&(s, _)| f64::from(s)).sum::<f64>() / n;
            let mean_y = samples.iter().map(|&(_, t)| t as f64).sum::<f64>() / n;
            (n, mean_x, mean_y)
        };
        let (mut cov, mut var) = (0.0_f64, 0.0_f64);
        for &(s, t) in samples {
            let dx = f64::from(s) - mean_x;
            #[allow(clippy::cast_precision_loss)] // times under a second
            let dy = t as f64 - mean_y;
            cov += dx * dy;
            var += dx * dx;
        }
        let slope = if n > 1.0 && var > 0.0 { cov / var } else { 0.0 };
        (slope, mean_y - slope * mean_x)
    }

    /// Converts nanoseconds (under a second) to microseconds for bench printing.
    fn ns_to_us(ns: i128) -> f64 {
        #[allow(clippy::cast_precision_loss)] // under a second
        let us = ns as f64 / 1000.0;
        us
    }

    /// Long replays on the patches and in the gully, timed `LONG_RUNS` times each (fastest counts):
    /// 1) Unbounded in input count, run until all `REPLAY_SWEEPS` sweeps are spent: told with each replay's whole
    ///    steps and a linear time-vs-steps fit across the replays, held to no limit.
    /// 2) Bounded by `REPLAY_RING` inputs and `REPLAY_SWEEPS` sweeps (whichever comes first), the longest a client can
    ///    ask for: its greatest fastest-of-5 is held to `LONG_LIMIT` (3 ms).
    fn long_replays(places: &[Place], casts: &[[Cast; 2]], count: usize, cells: &mut Cells) {
        unbounded_long_replays(places, casts, count, cells);
        ring_bounded_long_replays(places, casts, count, cells);
    }

    /// Unbounded-input long replays ended by `REPLAY_SWEEPS`, told with whole steps and a linear time-vs-steps fit,
    /// held to no limit.
    fn unbounded_long_replays(places: &[Place], casts: &[[Cast; 2]], count: usize, cells: &mut Cells) {
        let mut greatest: (i128, &str, usize, u32) = (0, "", 0, 0);
        let mut all_samples: Vec<(u32, i128)> = Vec::with_capacity(places.len() * count);
        for (place, [_, player]) in places.iter().zip(casts) {
            let mut fastest = Vec::with_capacity(count);
            let mut steps_taken = Vec::with_capacity(count);
            let mut place_samples = Vec::with_capacity(count);
            let mut pairs = Vec::with_capacity(count);
            for body in 0..count {
                let state = player.new[body * STATES].state;
                let start = place.starts[body];
                let mut watch = Count::default();
                let steps = std::cell::Cell::new(0_u32);
                let end = player.counted_replay(
                    place,
                    &state,
                    long_inputs(start).inspect(|_| steps.set(steps.get() + 1)),
                    &mut watch,
                );
                assert!(end.is_none(), "{}: long replay body {body} did not reach {REPLAY_SWEEPS} sweeps", place.name);
                let whole = steps.get().saturating_sub(1);
                steps_taken.push(whole);

                let mut best = i128::MAX;
                for _ in 0..LONG_RUNS {
                    let took = timed(|| {
                        std::hint::black_box(replay(
                            cells,
                            &player.reach,
                            &state,
                            long_inputs(start),
                            &place.store,
                            &mut (),
                        ));
                    });
                    best = best.min(took);
                }
                if best > greatest.0 {
                    greatest = (best, &place.name, body, whole);
                }
                fastest.push(best);
                place_samples.push((whole, best));
                all_samples.push((whole, best));
                pairs.push(format!("{:.1} ({whole})", ns_to_us(best)));
            }
            let overhead = if place.narrow {
                String::new()
            } else {
                let (per_step_ns, base_ns) = step_overhead(&place_samples);
                format!("; linear fit {:.2} us/step (intercept {:.1} us)", per_step_ns / 1000.0, base_ns / 1000.0)
            };
            fastest.sort_unstable();
            steps_taken.sort_unstable();
            println!(
                "facet-step bench [{}]: {}: long replays ({REPLAY_SWEEPS} sweeps, unbounded inputs), \
                 {count} x {LONG_RUNS} runs: fastest min/p50/p99/max {:.1}/{:.1}/{:.1}/{:.1} us; \
                 whole steps min/p50/max {}/{}/{}{overhead}",
                thread_cpu::CLOCK,
                place.name,
                ns_to_us(fastest[0]),
                ns_to_us(percentile(&fastest, 0.50)),
                ns_to_us(percentile(&fastest, 0.99)),
                ns_to_us(*fastest.last().expect("long replays")),
                steps_taken[0],
                percentile(&steps_taken, 0.50),
                steps_taken.last().expect("steps"),
            );
            println!(
                "facet-step bench [{}]: {}: long replay fastest times (us, whole steps): {}",
                thread_cpu::CLOCK,
                place.name,
                pairs.join(", "),
            );
        }
        let (all_per_step_ns, all_base_ns) = step_overhead(&all_samples);
        println!(
            "facet-step bench [{}]: long replays ({REPLAY_SWEEPS} sweeps, unbounded inputs): \
             greatest fastest-of-{LONG_RUNS} {:.1} us ({}, body {}, {} steps), held to no limit; \
             linear fit over {} replays: {:.2} us/step (intercept {:.1} us, {:.1} ns/sweep)",
            thread_cpu::CLOCK,
            ns_to_us(greatest.0),
            greatest.1,
            greatest.2,
            greatest.3,
            all_samples.len(),
            all_per_step_ns / 1000.0,
            all_base_ns / 1000.0,
            all_base_ns / f64::from(REPLAY_SWEEPS),
        );
    }

    /// Client-length long replays bounded by `REPLAY_RING` inputs and `REPLAY_SWEEPS` sweeps (whichever comes first),
    /// held to `LONG_LIMIT` (3 ms).
    fn ring_bounded_long_replays(places: &[Place], casts: &[[Cast; 2]], count: usize, cells: &mut Cells) {
        let mut greatest: (i128, &str, usize, u32, u32) = (0, "", 0, 0, 0);
        for (place, [_, player]) in places.iter().zip(casts) {
            let mut fastest = Vec::with_capacity(count);
            let mut steps_taken = Vec::with_capacity(count);
            let mut pairs = Vec::with_capacity(count);
            let (mut by_ring, mut by_sweeps) = (0_u32, 0_u32);
            for body in 0..count {
                let state = player.new[body * STATES].state;
                let start = place.starts[body];
                let mut watch = Count::default();
                let steps = std::cell::Cell::new(0_u32);
                let end = player.counted_replay(
                    place,
                    &state,
                    ring_long_inputs(start).inspect(|_| steps.set(steps.get() + 1)),
                    &mut watch,
                );
                let whole = if end.is_some() {
                    by_ring += 1;
                    assert_eq!(steps.get() as usize, REPLAY_RING, "{}: short ring count", place.name);
                    steps.get()
                } else {
                    by_sweeps += 1;
                    steps.get().saturating_sub(1)
                };
                let sweeps = watch.counted;
                steps_taken.push(whole);

                let mut best = i128::MAX;
                for _ in 0..LONG_RUNS {
                    let took = timed(|| {
                        std::hint::black_box(replay(
                            cells,
                            &player.reach,
                            &state,
                            ring_long_inputs(start),
                            &place.store,
                            &mut (),
                        ));
                    });
                    best = best.min(took);
                }
                if best > greatest.0 {
                    greatest = (best, &place.name, body, whole, sweeps);
                }
                fastest.push(best);
                pairs.push(format!("{:.1} ({whole})", ns_to_us(best)));
            }
            fastest.sort_unstable();
            steps_taken.sort_unstable();
            println!(
                "facet-step bench [{}]: {}: long replays (<= {REPLAY_RING} steps, {REPLAY_SWEEPS} sweeps), \
                 {count} x {LONG_RUNS} runs: fastest min/p50/p99/max {:.1}/{:.1}/{:.1}/{:.1} us; \
                 whole steps min/p50/max {}/{}/{}; ended by ring {by_ring}, by sweeps {by_sweeps}",
                thread_cpu::CLOCK,
                place.name,
                ns_to_us(fastest[0]),
                ns_to_us(percentile(&fastest, 0.50)),
                ns_to_us(percentile(&fastest, 0.99)),
                ns_to_us(*fastest.last().expect("ring long replays")),
                steps_taken[0],
                percentile(&steps_taken, 0.50),
                steps_taken.last().expect("steps"),
            );
            println!(
                "facet-step bench [{}]: {}: ring-bounded long replay fastest times (us, whole steps): {}",
                thread_cpu::CLOCK,
                place.name,
                pairs.join(", "),
            );
        }
        let verdict = if greatest.0 <= LONG_LIMIT { "within" } else { "over" };
        println!(
            "facet-step bench [{}]: long replays (<= {REPLAY_RING} steps, {REPLAY_SWEEPS} sweeps): \
             greatest fastest-of-{LONG_RUNS} {:.1} us ({}, body {}, {} steps, {} sweeps), limit {} us: {verdict}",
            thread_cpu::CLOCK,
            ns_to_us(greatest.0),
            greatest.1,
            greatest.2,
            greatest.3,
            greatest.4,
            LONG_LIMIT / 1000,
        );
    }

    /// What one place's times of `what` come to: today's, those on facets and their differences.
    fn against_limit(what: What, place: &Place, mut of: [Vec<i128>; 3], sweeps: &[u32]) {
        let (name, limit) = what.said();
        if matches!(what, What::Single) {
            steps_by_sweeps(&place.name, &of[1], sweeps);
        }
        for times in &mut of {
            times.sort_unstable();
        }
        let taken = of[0].len();
        let [old, new, apart] = of.map(|times| percentile(&times, 0.99));
        let us = |ns: i128| {
            #[allow(clippy::cast_precision_loss)] // under a second
            let us = ns as f64 / 1000.0;
            us
        };
        // A horde's pass is held to what it costs beyond today's, the others to what they cost.
        let (held, of_what) = if matches!(what, What::Pass) {
            ((new - old).max(apart), "the larger difference")
        } else {
            (new, "the p99 on facets")
        };
        // In words and by the nanosecond, as a tenth of a microsecond can round across a limit.
        let against = if place.narrow {
            "a stress case, held to no limit".to_owned()
        } else if matches!(what, What::Pass) {
            let verdict = if held <= limit {
                "within"
            } else if held < 2 * limit {
                "over"
            } else {
                "at twice or more"
            };
            format!(
                "held {:.1} us ({of_what}), limit {} us, twice {} us: {verdict}",
                us(held),
                limit / 1000,
                2 * limit / 1000
            )
        } else {
            let verdict = if held <= limit { "within" } else { "over" };
            format!("held {:.1} us ({of_what}), limit {} us: {verdict}", us(held), limit / 1000)
        };
        println!(
            "facet-step bench [{}]: {}: {name}, {taken} of each: p99 today {:.1} us, on facets {:.1} us; the \
             difference of the two {:.1} us, p99 of the paired differences {:.1} us; {against}",
            thread_cpu::CLOCK,
            place.name,
            us(old),
            us(new),
            us(new - old),
            us(apart),
        );
    }

    /// What the rays cost on ground without shapes: a player's aim, a blow's line, and the look with which a player takes
    /// hold of a ladder where none is, which is a step's cost with that look less the same step's without. A pass is one
    /// of each body's, all the way to the player's reach. One run a process, by name through `scripts/world.sh`:
    /// `--ignored --exact facet_step::rays::bench`.
    mod rays {
        use mork_core::build::{Look, aim_faceted, eyes};
        use mork_core::movement::facets::{self, Ground, ray, step_actor};
        use mork_core::movement::{Action, Ladders};
        use mork_core::world::block::AIR;
        use mork_core::world::coords::local_xyz;
        use mork_core::world::voxel::{PLAYER_WORK, RampMode, Voxel};

        use super::*;

        /// The steepest look down and up, in turns.
        const PITCH: [f32; 2] = [-0.2, 0.05];

        /// The ground, which has no ladder to take hold of.
        struct Bare<'a>(&'a Store);

        impl Ground for Bare<'_> {
            fn chunk(&self, at: ChunkPos) -> Option<&facets::ChunkGround> {
                self.0.chunk(at)
            }
        }

        impl Ladders for Bare<'_> {
            fn ladder(&self, _: [i32; 3]) -> Option<Facing> {
                None
            }
        }

        /// A body, and where it looks.
        struct Looks {
            sample: Sample,
            eyes: MorkPosition,
            look: Look,
        }

        fn looks(player: &Cast) -> Vec<Looks> {
            let mut drawn = SEED;
            let mut looks = Vec::with_capacity(player.new.len());
            for &sample in &player.new {
                let turns = [unit(&mut drawn), PITCH[0] + (PITCH[1] - PITCH[0]) * unit(&mut drawn)];
                let [heading, pitch] = turns.map(|turns| turns * std::f32::consts::TAU);
                let level = pitch.cos();
                let look = Look::along([heading.sin() * level, pitch.sin(), heading.cos() * level]).expect("a look");
                let eyes = eyes(&sample.state.position, player.habitus.eye_height).expect("in the world");
                let input =
                    MoveInput { yaw: yaw(turns[0]), pitch: yaw(turns[1]).cast_signed(), forward: 0, ..sample.input };
                looks.push(Looks { sample: Sample { input, ..sample }, eyes, look });
            }
            looks
        }

        #[test]
        #[ignore = "a measurement, run by name through scripts/world.sh"]
        fn bench() {
            let shared = support::shared();
            let table = shared.table();
            let stone = shared.blocks().id("mork.natural-world:stone").expect("stone");
            let player = shared.actors().player_habitus();
            let places = [patch_place(&ROUGH, false), patch_place(&ROUGH, true), patch_place(&CALM, true), pressed()];
            let mut cells = Cells::new(LIMIT);
            for place in &places {
                let cast = Cast::new(place, player, false);
                let looks = looks(&cast);
                // Every block of the ground is stone, whole where a cube stands.
                let voxel = |at: VoxelPos| {
                    let chunk = place.store.chunk(at.chunk())?;
                    let (x, y, z) = local_xyz(at.index());
                    let (block, mode) = match chunk.mark([x, y, z]) {
                        Some(Mark::Nothing) => (AIR, PLAYER_WORK),
                        Some(_) => (stone, PLAYER_WORK),
                        None if chunk.filled([x, y, z]) => (stone, RampMode::Default),
                        None => (AIR, RampMode::Default),
                    };
                    Voxel::new(block, mode)
                };
                let mut times = [const { Vec::new() }; 4];
                let ground = Bare(&place.store);
                let mut met = 0_usize;
                for n in 0..PASSES {
                    let pass = || (0..BODIES).map(|body| &looks[body * STATES + n % STATES]);
                    let mut stepping = |action: Action| {
                        timed(|| {
                            for Looks { sample: Sample { state, input }, .. } in pass() {
                                let input = MoveInput { action, ..*input };
                                std::hint::black_box(step_actor(&mut cells, &cast.reach, state, input, &ground));
                            }
                        })
                    };
                    let (plain, grabs) = (stepping(Action::None), stepping(Action::Grab));
                    let aims = timed(|| {
                        for Looks { sample, look, .. } in pass() {
                            let feet = &sample.state.position;
                            let aim = aim_faceted(
                                &cast.habitus,
                                &table,
                                feet,
                                cast.habitus.eye_height,
                                *look,
                                &place.store,
                                voxel,
                            );
                            met += usize::from(std::hint::black_box(aim).is_some());
                        }
                    });
                    let blows = timed(|| {
                        for Looks { eyes, look, .. } in pass() {
                            let reach = cast.habitus.reach;
                            std::hint::black_box(ray::cast(eyes, look.parts(), reach, &place.store));
                        }
                    });
                    for (of, time) in times.iter_mut().zip([aims, blows, grabs, grabs - plain]) {
                        of.push(time);
                    }
                }
                #[allow(clippy::cast_precision_loss, reason = "a small share")]
                let share = met as f64 / (PASSES * BODIES) as f64;
                assert!(share > 0.2, "{}: {share} of the looks meet something", place.name);
                for (what, mut of) in ["aim", "blow", "step that grabs", "ladder's look"].into_iter().zip(times) {
                    of.sort_unstable();
                    #[allow(clippy::cast_precision_loss, reason = "under a second")]
                    let each = |share: f64| percentile(&of, share) as f64 / BODIES as f64;
                    println!(
                        "facet-step rays [{}]: {}: {what}, {PASSES} passes of {BODIES}: p50 {:.1} ns, p99 {:.1} ns each",
                        thread_cpu::CLOCK,
                        place.name,
                        each(0.50),
                        each(0.99),
                    );
                }
            }
        }
    }

    /// What a step costs on a house whose roof is of slants (`mork_core::world::shape`): the loft house as the set
    /// `trial-slate-house` generates it, half the zombies on its roof and half in its loft, and a player who walks from the
    /// eave to the ridge. Beside each its step on cubes, a cube for each slant. One run a process, by name through
    /// `scripts/world.sh`: `--ignored --exact facet_step::loft::bench`.
    mod loft {
        use mork_core::world::map::square_of;
        use std::sync::Arc;

        use mork_core::content::SharedContent;
        use mork_core::world::block::MORK_SHAPE_SLANT;
        use mork_core::world::chunk::air;
        use mork_core::world::coords::VOXEL_METRES;
        use mork_core::world::ground::{BuiltBuilding, OutsideDoor, TestSquares, generate_map_chunk};
        use mork_core::world::shape::SolidShape;
        use mork_core::world::voxel::RampMode;

        use super::*;

        const WORLD_SEED: u64 = 7;
        /// How many squares each way of the origin the house is looked for in.
        const NEAR: i64 = 3;
        /// A pass each tick, and so many runs of them.
        const TICKS: usize = 1_000;
        const RUNS: usize = 3;
        /// Ticks in which a body comes down before its ticks are kept.
        const COMES_DOWN: usize = 8;

        /// The house, its roof's slants with the way each rises, and the ground about it.
        struct Loft {
            store: Store,
            cubes: Cubes,
            slants: Vec<([i32; 3], Facing)>,
            /// The layers the roof's lowest and highest slants lie in.
            eaves: i32,
            ridge: i32,
        }

        /// The words of `building` that are slants, and the way uphill of each.
        fn slants_of(
            building: &BuiltBuilding,
            doors: &[OutsideDoor],
            squares: &TestSquares,
            slant: u16,
        ) -> Vec<([i32; 3], Facing)> {
            let (low, high) = (building.bounds_min, building.bounds_max);
            let mut found = Vec::new();
            for y in low[1]..high[1] {
                for z in low[2]..high[2] {
                    for x in low[0]..high[0] {
                        let word = building.sample_voxel(&squares.map().buildings, doors, x, y, z, low[1]);
                        if let Some(word) = word.filter(|word| word.block() == slant)
                            && let RampMode::Faced(uphill) = word.mode()
                        {
                            found.push(([x, y, z], uphill));
                        }
                    }
                }
            }
            found
        }

        impl Loft {
            fn generated() -> Self {
                let content =
                    SharedContent::load(&mork_test_support::content::compiled("trial-slate-house")).expect("the set");
                let (table, worldgen) = (content.table(), content.worldgen());
                let slant = (0..table.kinds).map(|id| u16::try_from(id).expect("a palette"));
                let slant = slant.into_iter().find(|&id| table.shape(id) == MORK_SHAPE_SLANT).expect("the set's slant");
                let squares = TestSquares::new(Arc::new(content.map().expect("the set has a map")), WORLD_SEED);
                let near = (-NEAR..=NEAR).flat_map(|z| (-NEAR..=NEAR).map(move |x| [x, z]));
                let (mut slants, low, high) = near
                    .into_iter()
                    .find_map(|square| {
                        squares.make(square);
                        let house = |built: mork_core::world::ground::SquareView<'_>| {
                            built.buildings.iter().find_map(|building| {
                                let slants = slants_of(building, built.doors, &squares, slant);
                                (!slants.is_empty()).then_some((slants, building.bounds_min, building.bounds_max))
                            })
                        };
                        squares.read(square, house)
                    })
                    .expect("a slate house near the origin");

                // The chunks about it, two more each way for what walks off, and one over and under.
                let (from, to) = ([2, 1, 2], [3, 2, 3]);
                let from: [i32; 3] = std::array::from_fn(|i| low[i].div_euclid(16) - from[i]);
                let to: [i32; 3] = std::array::from_fn(|i| high[i].div_euclid(16) + to[i]);
                let count: i32 = (0..3).map(|i| to[i] - from[i]).product();
                let mut store = Store::new(usize::try_from(count).expect("a few chunks"));
                let mut blocks = air();
                for y in from[1]..to[1] {
                    for z in from[2]..to[2] {
                        for x in from[0]..to[0] {
                            let at = ChunkPos::new(x, y, z);
                            let square = square_of(at);
                            squares.make(square);
                            let ground = squares.read(square, |built| {
                                generate_map_chunk(&worldgen, &table, squares.map(), built, WORLD_SEED, at, &mut blocks)
                            });
                            let [x, y, z] = [x - from[0], y - from[1], z - from[2]];
                            store.insert(ChunkPos::new(x, y, z), ground);
                        }
                    }
                }
                // The house stands by the origin, where a place is so many metres from it.
                for (at, _) in &mut slants {
                    *at = std::array::from_fn(|i| at[i] - from[i] * 16);
                }
                let layers = || slants.iter().map(|(at, _)| at[1]);
                let (eaves, ridge) = (layers().min().expect("a roof"), layers().max().expect("a roof"));
                let cubes = cubes(&store, [0; 3], std::array::from_fn(|i| to[i] - from[i]));
                Self { store, cubes, slants, eaves, ridge }
            }

            /// The middle of a slant's voxel, `up` metres over its bottom.
            #[allow(clippy::cast_precision_loss)] // some hundred metres from the origin
            fn over(at: [i32; 3], up: f32) -> [f32; 3] {
                let [x, y, z] = at.map(|c| c as f32 * VOXEL_METRES);
                [x + 0.25, y + up, z + 0.25]
            }

            /// Whether a body of `habitus` is clear at `from`.
            fn clear(&self, habitus: &MorkHabitus, from: [f32; 3], cells: &mut Cells) -> bool {
                let position = MorkPosition::default().moved(from).expect("a place");
                !overlaps(cells, habitus, &position, &self.store)
            }

            /// Starts of bodies let fall on the roof, each of which goes the way its slant rises, or a little across it.
            fn on_roof(&self, habitus: &MorkHabitus, slants: &[([i32; 3], Facing)], count: usize) -> Vec<Start> {
                let mut cells = Cells::new(LIMIT);
                let mut drawn = SEED;
                let starts: Vec<Start> = slants
                    .iter()
                    // Over the cube that stands for the slant, and the next row's.
                    .map(|&(at, uphill)| (Self::over(at, 1.6), uphill))
                    .filter(|(from, _)| self.clear(habitus, *from, &mut cells))
                    .map(|(from, uphill)| Start {
                        from,
                        yaw: uphill.yaw().wrapping_add(yaw((unit(&mut drawn) - 0.5) / 8.0)),
                        standing: false,
                    })
                    .collect();
                assert!(starts.len() >= 16, "a roof to stand on");
                starts.iter().copied().cycle().take(count).collect()
            }

            /// Starts of bodies in the loft: under a slant of the upper rows, clear of the row under it.
            fn in_loft(&self, habitus: &MorkHabitus, count: usize) -> Vec<Start> {
                let mut cells = Cells::new(LIMIT);
                let mut drawn = SEED;
                let starts: Vec<Start> = self
                    .slants
                    .iter()
                    .filter(|(at, _)| at[1] > self.eaves + 2)
                    .map(|&(at, _)| Self::over(at, -habitus.height - 0.55))
                    .filter(|from| self.clear(habitus, *from, &mut cells))
                    .map(|from| Start { from, yaw: yaw(unit(&mut drawn)), standing: false })
                    .collect();
                assert!(starts.len() >= 16, "a loft to stand in");
                starts.iter().copied().cycle().take(count).collect()
            }
        }

        /// What `next` makes of each start, by body and then by tick, as `walked` has it. A body that `leaves` begins again, so
        /// that every tick kept is one of the house.
        fn kept(
            starts: &[Start],
            mut next: impl FnMut(&ActorState, MoveInput) -> ActorState,
            leaves: impl Fn(Start, &ActorState) -> bool,
        ) -> Vec<Sample> {
            let mut out = Vec::with_capacity(BODIES * STATES);
            for &start in starts {
                let begun = |next: &mut dyn FnMut(&ActorState, MoveInput) -> ActorState| {
                    let position = MorkPosition::default().moved(start.from).expect("a place");
                    let still = MoveInput { yaw: start.yaw, ..MoveInput::neutral() };
                    let state = ActorState { position, ..ActorState::default() };
                    (0..COMES_DOWN).fold(state, |state, _| next(&state, still))
                };
                let mut state = begun(&mut next);
                assert!(!leaves(start, &state), "{:?}: let down off the house", start.from);
                for tick in 0..STATES {
                    let input = input_of(start, tick);
                    out.push(Sample { state, input });
                    state = next(&state, input);
                    if leaves(start, &state) {
                        state = begun(&mut next);
                    }
                }
            }
            out
        }

        /// The height of the feet over the world's origin, in metres.
        #[allow(clippy::cast_precision_loss)] // near the ground
        fn feet(state: &ActorState) -> f32 {
            state.position.chunk[1] as f32 * 16.0 * VOXEL_METRES + state.position.offset[1]
        }

        fn cast(place: &Place, habitus: MorkHabitus, hunts: bool, leaves: impl Fn(Start, &ActorState) -> bool) -> Cast {
            let reach = walks_on_facets("the bench's kind", &habitus, HZ, LIMIT).expect("its cells are gathered");
            let mut cells = Cells::new(LIMIT);
            let old = |state: &ActorState, input: MoveInput| {
                if hunts {
                    old_turn(&habitus, &place.cubes, &Sample { state: *state, input })
                } else {
                    old_step(&habitus, &place.cubes, state, input)
                }
            };
            let new = |state: &ActorState, input: MoveInput| {
                if hunts {
                    step_jumping(&mut cells, &reach, state, input, &place.store, &mut ())
                } else {
                    step(&mut cells, &reach, state, input, &place.store, &mut ())
                }
            };
            let (old, new) = (kept(&place.starts, old, &leaves), kept(&place.starts, new, &leaves));
            Cast { habitus, reach, old, new }
        }

        /// How many of the samples stand on a slant: a voxel of the roof lies right under some part of the feet.
        fn on_slants(samples: &[Sample], ground: &Store, radius: f32) -> usize {
            let stands = |state: &ActorState| {
                [[-1.0, -1.0], [-1.0, 1.0], [1.0, -1.0], [1.0, 1.0]].iter().any(|[x, z]| {
                    let corner = state.position.moved([x * radius, -0.01, z * radius]).expect("a place").voxel();
                    let chunk = corner.map(|c| c.div_euclid(16));
                    let within = corner.map(|c| usize::try_from(c.rem_euclid(16)).expect("within"));
                    let chunk = ground.chunk(ChunkPos::new(chunk[0], chunk[1], chunk[2])).expect("held");
                    matches!(chunk.mark(within), Some(Mark::Shaped(SolidShape::Slant(_))))
                })
            };
            samples.iter().filter(|sample| sample.state.grounded && stands(&sample.state)).count()
        }

        /// The house as the bench's places for zombies and for a player, with what a step makes of each.
        fn places() -> [(Place, Cast); 2] {
            let actors = support::shared().actors();
            let (zombie, player) = (actors.kinds["mork.bestiary:zombie_1"].habitus, actors.player_habitus());
            [true, false].map(|hunts| {
                let loft = Loft::generated();
                #[allow(clippy::cast_precision_loss)] // near the ground
                let [eaves, ridge] = [loft.eaves, loft.ridge].map(|layer| layer as f32 * VOXEL_METRES);
                let (name, habitus, starts) = if hunts {
                    let mut starts = loft.on_roof(&zombie, &loft.slants, BODIES / 2);
                    starts.extend(loft.in_loft(&zombie, BODIES / 2));
                    ("the slate house, half on its roof and half in its loft", zombie, starts)
                } else {
                    // The two lowest rows, from which it goes up to the ridge.
                    let low: Vec<_> = loft.slants.iter().copied().filter(|(at, _)| at[1] <= loft.eaves + 1).collect();
                    ("the slate house, from the eave to the ridge", player, loft.on_roof(&player, &low, BODIES))
                };
                let Loft { store, cubes, .. } = loft;
                let place = Place { name: name.into(), store, cubes, starts, narrow: false };
                let cast = cast(&place, habitus, hunts, |start, state| {
                    // Under the eave a body is off the roof, and in the loft it has gone down the stairs.
                    let on_roof = start.from[1] >= eaves + 1.0;
                    let down = feet(state) < eaves - 1.5;
                    down || (!hunts && on_roof && feet(state) > ridge + 0.45)
                });
                let radius = habitus.radius;
                let on = on_slants(&cast.new, &place.store, radius);
                let cases = BODIES * STATES;
                println!("facet-step bench: {}: {on} of {cases} ticks begin on a slant", place.name);
                assert!(on * 3 >= cases, "{}: {on} of {cases} ticks on slants", place.name);
                (place, cast)
            })
        }

        #[test]
        #[ignore = "a measurement, run by name through scripts/world.sh"]
        fn bench() {
            #[allow(clippy::disallowed_methods, reason = "a short run by hand")]
            let passes = std::env::var("MORK_FACET_PASSES").map_or(PASSES, |v| v.parse().expect("a number"));
            let [(roofs, zombies), (climb, player)] = places();
            let mut cells = Cells::new(LIMIT);
            let mut run = |what: What, place: &Place, cast: &Cast, times: usize| {
                let sweeps = count(what, place, cast, cast);
                let mut taken = [const { Vec::new() }; 3];
                for n in 0..times {
                    let old = timed(|| old_timed(what, n, place, cast, cast));
                    let new = timed(|| new_timed(what, n, place, cast, cast, &mut cells));
                    for (of, time) in taken.iter_mut().zip([old, new, new - old]) {
                        of.push(time);
                    }
                }
                against_limit(what, place, taken, &sweeps);
            };
            for _ in 0..RUNS {
                run(What::Pass, &roofs, &zombies, passes.min(TICKS));
            }
            run(What::Replay, &climb, &player, passes);
            run(What::Single, &climb, &player, passes);
        }
    }
}

/// The actors' pump alone, `Table::pump`, over the actors trial's crowd: its kind from the trial's set
/// (`trial-actors`), with the release's rigs, at the counts around the reference machine's limit, its
/// actors in the crowd run's shares of standing, walking, attacking and flinching (capi/src/crowd.rs),
/// simplified to a motion set once, headings unwrapped, no jitter, and flinchers never among the
/// standers. It stands the crowd two ways (`STANDS`): within the eye's reach, every actor posed whole every
/// pump, and past the far distance with the client's levels and far pose, as the crowd run stands it. Only `Table::pump` is timed; the client's actors-pump scope also holds `actors.light` and
/// the remotes' advance, small beside it. Each pump is timed on the thread's CPU, as the client's
/// actors-pump is, at two paces: back to back with nothing else on the thread, what an A/B of the
/// composer's code compares; and each frame's work after the thread idles, as the client's main thread
/// does for half its frame and more while the GPU works, the figure a frame run's actors-pump is set
/// beside: a core left idle is clocked down, and the pump costs the same cycles at a lower clock (the
/// L-G7PS3MIVRPPJ5CTQ). One run a process, by name through `scripts/world.sh`: `--ignored
/// --exact actors_pump::bench`; `--exact actors_pump::counted` runs it with the thread's cycles and
/// retired instructions counted over each pump.
mod actors_pump {
    use mork_core::actors::arena::OwnedBlock;
    use mork_core::actors::manifest::Manifest;
    use mork_core::actors::motion::Motion;
    use mork_core::actors::position::MorkPosition;
    use mork_core::actors::rigs::Rigs;
    use mork_core::actors::stamp::STAMP_FILE;
    use mork_core::actors::table::{MorkActorHandle, Table};
    use mork_core::content::{ClientContent, Local as _, SharedContent};
    use mork_core::thread_cpu;
    use mork_test_support::perf::{Counters, Counts, Reading};
    use mork_test_support::wall::percentile;

    use super::*;

    /// The actors trial's rungs around the reference machine's limit (tools/harness/trials.json).
    const COUNTS: [u32; 3] = [128, 192, 256];
    /// Pumps untimed first, so that every attack and flinch has started once, then timed.
    const UNTIMED: u32 = 600;
    /// Enough pumps for a spike that comes once in some thousand to show.
    const TIMED: u32 = 20_000;
    /// A fixed diagnostic threshold for counting slow pumps, not the budget's verdict: the budget is
    /// trials.json's `system.max`, judged by the client's whole-microsecond timings.
    const SLOW: Duration = Duration::from_millis(3);
    /// The pump's step: a frame at the rate the crowd runs at near the limit.
    const DT: f32 = 1.0 / 120.0;
    /// The crowd's grid, metres between neighbours, and where its corner stands, as the crowd run has them.
    const SPACING: f32 = 2.6;
    const CAMERA: MorkPosition = MorkPosition { chunk: [0, 0, 0], offset: [0.0, 0.0, 0.0] };

    /// How the crowd stands to the eye, and so what the pump does with it.
    struct Stand {
        name: &'static str,
        /// The client's own levels and far pose (`world.actor_lod`, `world.actor_pose`), as the client loads
        /// its rigs, or none: every actor drawn whole and posed every pump.
        shipped: bool,
        /// Where the eye stands from the crowd's corner, metres.
        eye: [f32; 3],
        counts: &'static [u32],
    }

    /// The crowd within the eye's reach, the worst a pump has (the first three rungs unchanged since the bench
    /// began), and the crowd run's, every actor kept past the far pose's and the coarsest level's 35 m across
    /// both paces while walking freely (drawn-displacement gait runs unmodified).
    const STANDS: [Stand; 2] = [
        Stand { name: "near", shipped: false, eye: [0.0; 3], counts: &COUNTS },
        Stand { name: "far, as shipped", shipped: true, eye: [-700.0, 0.0, 0.0], counts: &[256] },
    ];

    /// Pumps between an attacker's attacks and a flincher's flinches: about 3 s and 3.75 s at `DT`, the
    /// middles of the crowd run's ranges.
    const ATTACK_EVERY: u32 = 360;
    const FLINCH_EVERY: u32 = 450;
    /// The paces, by the thread's idle before each frame's script and pump: none, and the client's at the crowd's limit (its
    /// main thread busy about 3.3 ms of a 7.7 ms frame at 192 actors on the reference machine).
    const PACES: [(&str, Duration); 2] =
        [("back to back", Duration::ZERO), ("after 5 ms idle", Duration::from_millis(5))];

    /// One of the crowd, by its number: a fifth stand, the rest walk; a quarter attack, a fifth flinch,
    /// each on a phase of its own, as the crowd run draws them.
    struct Member {
        handle: MorkActorHandle,
        attacks: bool,
        flinches: bool,
        phase: u32,
    }

    #[allow(clippy::cast_precision_loss)] // small counts
    fn spawn(table: &mut Table<'_>, rigs: &Rigs<'_>, kind: u32, count: u32) -> Vec<Member> {
        let columns = count.isqrt() + u32::from(count.isqrt().pow(2) < count);
        (0..count)
            .map(|n| {
                let at = [(n % columns) as f32 + 0.5, 0.0, (n / columns) as f32 + 0.5].map(|metres| metres * SPACING);
                let heading = n as f32 * 2.4;
                let stands = CAMERA.moved(at).expect("a short move");
                let handle = table.spawn(rigs, kind, n, stands, heading).expect("room");
                let speed = if n % 5 == 0 { 0.0 } else { 0.2 + 1.4 * (n % 7) as f32 / 6.0 };
                let attacks = n % 4 == 0;
                let motion = Motion::walking(speed, heading, attacks).expect("a valid motion");
                table.set_motion(handle, motion).expect("a live actor");
                table.set_head_yaw(handle, (n % 9) as f32 * 0.2 - 0.8).expect("a live actor");
                Member { handle, attacks, flinches: n % 5 == 1, phase: n * 37 }
            })
            .collect()
    }

    /// Starts the attacks and flinches due at pump `pump`, as the crowd's script does before a pump.
    fn script(table: &mut Table<'_>, crowd: &[Member], pump: u32) {
        for member in crowd {
            if member.attacks && (pump + member.phase).is_multiple_of(ATTACK_EVERY) {
                table.start_attack(member.handle, 0.4).expect("a live actor");
            }
            if member.flinches && (pump + member.phase).is_multiple_of(FLINCH_EVERY) {
                table.start_flinch(member.handle).expect("a live actor");
            }
        }
    }

    #[test]
    #[ignore = "a measurement, run by name through scripts/world.sh"]
    fn bench() {
        run(None);
    }

    /// The bench with the thread's cycles and retired instructions counted over each pump, beside its
    /// CPU time (B-Y2USTBOURUFGQ3NX): what a slow pump did more of, cycles at the clock it ran at or
    /// instructions, against a normal one. It fails where the host does not let a thread count its own
    /// user-space events (`perf_event_paranoid` above 2).
    #[test]
    #[ignore = "a diagnostic, run by name through scripts/world.sh, which needs the host's perf counters open"]
    fn counted() {
        let counters = Counters::open().unwrap_or_else(|error| panic!("{error}"));
        run(Some(&counters));
    }

    fn run(counters: Option<&Counters>) {
        let set = mork_test_support::content::compiled("trial-actors");
        let shared = SharedContent::load(&set).expect("the set's shared content loads");
        let client = ClientContent::load(&set).expect("the set's client content loads");
        let kind = client.actor_kind(shared.actors()).expect("a kind of the set").expect("the crowd is of one kind");
        let assets = mork_test_support::assets::unpacked(STAMP_FILE);
        let files = Manifest::load(&assets)
            .and_then(|manifest| manifest.kind_files(&assets, &shared).map_err(|error| error.to_string()))
            .expect("every kind is in the release");
        for stand in &STANDS {
            let (lods, far_pose) = if stand.shipped {
                (client.world.actor_lod.as_slice(), Some(client.world.actor_pose))
            } else {
                (&[][..], None)
            };
            let mut rigs_block = OwnedBlock::new(Rigs::footprint(&files, lods).expect("the kinds load"));
            let rigs_arena = rigs_block.arena();
            let rigs = Rigs::load(&rigs_arena, &files, lods).expect("the kinds fit what was measured");
            let rigs = far_pose.map_or(rigs, |rate| rigs.with_far_pose(rate));
            let eye = CAMERA.moved(stand.eye).expect("a short move");
            for &count in stand.counts {
                let mut table_block = OwnedBlock::new(Table::footprint(count, &rigs).expect("measured"));
                let table_arena = table_block.arena();
                let mut table = Table::new(&table_arena, count, &rigs, 1).expect("the table fits what was measured");
                let crowd = spawn(&mut table, &rigs, u32::from(kind), count);
                let mut pump = 0;
                for (pace, idle) in PACES {
                    let pace = format!("{pace}, {}", stand.name);
                    let mut each: Vec<Pump> = Vec::with_capacity(TIMED as usize);
                    for timed in (0..UNTIMED + TIMED).map(|n| n >= UNTIMED) {
                        if !idle.is_zero() {
                            std::thread::sleep(idle); // wall: measure
                        }
                        script(&mut table, &crowd, pump);
                        pump += 1;
                        // The counters are read outside the CPU clock's reads, so that their calls are not in its span.
                        let before = counters.map(read);
                        let started = thread_cpu::used();
                        table.pump(&rigs, DT, eye, None).expect("pumped");
                        let took = thread_cpu::since(started).expect("the system tells the thread's CPU");
                        let after = counters.map(read);
                        if timed {
                            if stand.shipped {
                                // Every actor stays far and its phase balanced, so each pump poses its share exactly.
                                let share = count as usize / client.world.actor_pose.every as usize;
                                assert_eq!(
                                    table.posed(),
                                    share,
                                    "a warmed far crowd as shipped poses its share each pump"
                                );
                            }
                            let counts = after.zip(before).and_then(|(after, before)| after.since(&before));
                            each.push(Pump { cpu: took, counts, posed: table.posed() });
                        }
                    }
                    print_pace(count, &pace, &each);
                    if counters.is_some() {
                        print_counted(count, &pace, &each);
                    }
                }
            }
        }
    }

    fn read(counters: &Counters) -> Reading {
        counters.read().unwrap_or_else(|error| panic!("{error}"))
    }

    /// One timed pump: the thread's CPU time over it, and what the counters counted over it, when
    /// they were read and held the pump whole, and how many of its rows it posed afresh.
    struct Pump {
        cpu: Duration,
        counts: Option<Counts>,
        posed: usize,
    }

    fn first_over(sorted: &[Duration], bound: Duration) -> usize {
        sorted.partition_point(|cpu| *cpu <= bound)
    }

    fn print_pace(count: u32, pace: &str, pumps: &[Pump]) {
        let mut each: Vec<Duration> = pumps.iter().map(|pump| pump.cpu).collect();
        let mean = each.iter().sum::<Duration>() / u32::try_from(each.len()).expect("a few thousand pumps");
        each.sort_unstable();
        let us = |at: f64| percentile(&each, at).as_micros();
        let over = each.len() - first_over(&each, SLOW);
        let posed = (pumps.iter().map(|pump| pump.posed).min(), pumps.iter().map(|pump| pump.posed).max());
        println!(
            "actors-pump bench [{}]: {count} actors, {TIMED} pumps {pace}; a pump p50 {} p99 {} max {} mean {} us; {over} over {} us; \
             posed {} to {} of the rows a pump",
            thread_cpu::CLOCK,
            us(0.5),
            us(0.99),
            each.last().expect("timed pumps").as_micros(),
            mean.as_micros(),
            SLOW.as_micros(),
            posed.0.expect("timed pumps"),
            posed.1.expect("timed pumps")
        );
    }

    /// The counted pumps in three sets: all of them, the normal ones (CPU time at or under the pace's
    /// p99) and the slowest thousandth, and each pump over `SLOW`.
    fn print_counted(count: u32, pace: &str, pumps: &[Pump]) {
        let mut counted: Vec<(Duration, Counts)> =
            pumps.iter().filter_map(|pump| pump.counts.map(|counts| (pump.cpu, counts))).collect();
        counted.sort_unstable_by_key(|(cpu, _)| *cpu);
        let uncounted = pumps.len() - counted.len();
        let cpus: Vec<Duration> = counted.iter().map(|(cpu, _)| *cpu).collect();
        let first_of = |share: f64| first_over(&cpus, percentile(&cpus, share));
        let (p99, p999) = (first_of(0.99), first_of(0.999));
        println!(
            "actors-pump counters: {count} actors, {pace}; {uncounted} pumps uncounted, the counters off the processor for part of them"
        );
        print_set(count, pace, "all", &counted);
        print_set(count, pace, "normal, up to p99", &counted[..p99]);
        print_set(count, pace, "slowest 0.1 %", &counted[p999..]);
        let over = first_over(&cpus, SLOW);
        print_set(count, pace, "over 3 ms", &counted[over..]);
        for (cpu, counts) in &counted[over..] {
            println!(
                "actors-pump slow pump: {count} actors, {pace}; cpu {} us, {} cycles, {} instructions, {:.3} GHz",
                cpu.as_micros(),
                counts.cycles,
                counts.instructions,
                ghz(counts.cycles, *cpu)
            );
        }
    }

    /// The effective clock: the cycles the thread's user space counted over the CPU time it was charged.
    #[allow(clippy::cast_precision_loss)] // counts far below 2^52
    fn ghz(cycles: u64, cpu: Duration) -> f64 {
        cycles as f64 / cpu.as_nanos() as f64
    }

    /// The p50 and the largest of `values`, zero for none.
    fn p50_and_max(mut values: Vec<u64>) -> (u64, u64) {
        values.sort_unstable();
        (percentile(&values, 0.5), values.last().copied().unwrap_or_default())
    }

    #[allow(clippy::cast_precision_loss)] // counts far below 2^52
    fn print_set(count: u32, pace: &str, set: &str, pumps: &[(Duration, Counts)]) {
        if pumps.is_empty() {
            println!("actors-pump counters: {count} actors, {pace}, {set}: no pumps");
            return;
        }
        let (cpu_p50, cpu_max) =
            p50_and_max(pumps.iter().map(|(cpu, _)| u64::try_from(cpu.as_micros()).unwrap_or(u64::MAX)).collect());
        let (cycles_p50, cycles_max) = p50_and_max(pumps.iter().map(|(_, counts)| counts.cycles).collect());
        let (instructions_p50, instructions_max) =
            p50_and_max(pumps.iter().map(|(_, counts)| counts.instructions).collect());
        let total = pumps.iter().fold((Duration::ZERO, 0_u64, 0_u64), |(cpu, cycles, instructions), (took, counts)| {
            (cpu + *took, cycles + counts.cycles, instructions + counts.instructions)
        });
        println!(
            "actors-pump counters: {count} actors, {pace}, {set}: {} pumps; cpu us p50 {cpu_p50} max {cpu_max}; cycles p50 {cycles_p50} max {cycles_max}; \
             instructions p50 {instructions_p50} max {instructions_max}; {:.3} GHz effective; {:.0} instructions a pump; {:.2} instructions a cycle",
            pumps.len(),
            ghz(total.1, total.0),
            total.2 as f64 / pumps.len() as f64,
            total.2 as f64 / total.1 as f64
        );
    }
}

/// The herd pass alone (`Sim::step_herds`) on the base content's unmodified worldgen, over seven
/// cases: quiet (64 herds, 8 players, nobody near any), looks with 64 travelling herds, 504 live
/// mobs and nobody folding, max folds in one tick (18 of 504 mobs folding with a full 64-line scan
/// each), fold replacing emptied lines, cold ground with spots far apart, blocked ground spending
/// all voxel reads every tick, and every try refused before its first read with 1,024 edited
/// chunks and 504 bodies in the world. Prints each case's thread-CPU p50, p99 and worst beside its
/// ticks, looks, folds, tries, reads and placements, asserting each case did the work it is for
/// and made zero allocations; times are judged on the reference machine, not here. Run alone
/// through `scripts/world.sh`: `--ignored --exact herd_unfold::bench`.
mod herd_unfold {
    use mork_core::world::map::{square_of, square_of_voxel};
    use std::collections::BTreeSet;

    use mork_core::content::{
        HerdSeed, HerdSeedPlace, HerdSeedPlacement, ServerConfig, ServerHerdsContent, SharedContent,
    };
    use mork_core::thread_cpu;
    use mork_core::world::ground::TestSquares;
    use mork_core::world::map::SQUARE;
    use mork_core::world::{ChunkPos, ColumnPos};
    use mork_server::herd_bench::{
        ActorHandle, BlockedHerds, FACET_HOUSE_CHUNK, FACET_READY_TRY, FACET_TICK_CAP, HerdBench, MAX_READS_PER_TICK,
        MAX_TRIES_PER_TICK, find_blocked_herds,
    };
    use mork_server::stats::HerdRefusals;
    use mork_test_support::thread_allocations;
    use mork_test_support::wall::percentile;

    use super::*;

    const WARMUP_TICKS: u32 = 64;
    const TIMED_TICKS: u32 = 2_000;
    const PLAYERS: usize = 8;
    const HERDS_PER_PLAYER: usize = 8;
    const HERDS: usize = PLAYERS * HERDS_PER_PLAYER;
    const FOLD_MOBS: usize = 504;
    const PRE_READ_BODIES: usize = 504;
    const PRE_READ_EDITED_CHUNKS: usize = 1_024;
    const QUIET_BUDGET_MS: f64 = 0.1;
    const FOLD_BUDGET_MS: f64 = 0.2;
    const ACTIVE_BUDGET_MS: f64 = 0.5;

    /// Eight chunk-centred offsets at Chebyshev distance 140 m from a chunk-aligned player: inside
    /// `interest (96) + unfold_margin (64) = 160 m` while staying past 96 m even at `wide_radius_m`
    /// (32 m), and spaced >= 136 m apart so their wide disks and edited-chunk rings stay disjoint.
    const RING_OFFSETS: [(i32, i32); HERDS_PER_PLAYER] =
        [(-140, -140), (4, -140), (140, -140), (-140, 4), (140, 4), (-140, 140), (4, 140), (140, 140)];

    /// Eight mob parking offsets 36 m from a herd's centre: strictly outside `wide_radius_m` (32 m)
    /// so no mob overlaps any spiral spot while still sitting in adjacent chunks for outer spots.
    const PARK_OFFSETS: [(i32, i32); 8] =
        [(36, 0), (-36, 0), (0, 36), (0, -36), (36, 36), (-36, 36), (36, -36), (-36, -36)];

    pub(super) fn configure_base(content: &mut ServerConfig) {
        content.tick_hz = 30;
        content.capacity.players = u32::try_from(PLAYERS).expect("players fit");
        content.capacity.actors = 512;
        content.world.interest.horizontal_m = 96;
        content.world.max_edited_chunks = u32::try_from(PRE_READ_EDITED_CHUNKS).expect("edited chunks fit");
        content.world.herds = Some(ServerHerdsContent {
            max_herds: u32::try_from(HERDS).expect("herds fit"),
            max_members: 2048,
            max_per_herd: 128,
            unfold_margin_m: 64,
            fold_margin_m: 128,
            join_radius_m: 64,
            near_radius_m: 8,
            wide_radius_m: 32,
            widen_after_s: 10,
            fold_after_s: 60,
            body_area_m2: 4.0,
            edited_margin_m: 16,
        });
    }

    fn fixed_seeds(kind: u8, folded: u32, places: &[(i32, i32)]) -> Vec<HerdSeed> {
        places
            .iter()
            .map(|&(x_m, z_m)| HerdSeed {
                kind,
                min_count: folded,
                max_count: folded,
                placement: HerdSeedPlacement::Place(HerdSeedPlace { x_m, z_m }),
            })
            .collect()
    }

    fn refusals_since(after: HerdRefusals, before: HerdRefusals) -> HerdRefusals {
        HerdRefusals {
            player: after.player - before.player,
            body: after.body - before.body,
            changed_ground: after.changed_ground - before.changed_ground,
            no_ground: after.no_ground - before.no_ground,
            in_block: after.in_block - before.in_block,
            reads: after.reads - before.reads,
            no_slot: after.no_slot - before.no_slot,
            held: after.held - before.held,
        }
    }

    #[allow(clippy::cast_precision_loss)] // small durations in nanoseconds
    fn ms(duration: Duration) -> f64 {
        duration.as_nanos() as f64 / 1_000_000.0
    }

    #[allow(clippy::too_many_arguments)]
    fn report_case(
        name: &str,
        budget_ms: f64,
        ticks: u32,
        looked: u64,
        folded: u64,
        tries: u64,
        reads: u64,
        placed: u64,
        refused: HerdRefusals,
        each: &mut [Duration],
    ) {
        each.sort_unstable();
        let p50 = percentile(each, 0.5);
        let p99 = percentile(each, 0.99);
        let worst = *each.last().expect("timed ticks");
        println!(
            "herd-unfold bench [{}] {name} (budget p99 <= {budget_ms:.1} ms): \
             ticks {ticks}, looked {looked}, folded {folded}, tries {tries}, reads {reads}, placed {placed}; \
             p50 {:.3} ms ({} us), p99 {:.3} ms ({} us), worst {:.3} ms ({} us); \
             refused player={} body={} changed={} no_ground={} in_block={} reads={} no_slot={}",
            thread_cpu::CLOCK,
            ms(p50),
            p50.as_micros(),
            ms(p99),
            p99.as_micros(),
            ms(worst),
            worst.as_micros(),
            refused.player,
            refused.body,
            refused.changed_ground,
            refused.no_ground,
            refused.in_block,
            refused.reads,
            refused.no_slot,
        );
    }

    fn run_quiet(base: &std::path::Path, kind: u8) {
        let coords: Vec<(i32, i32)> = (0..HERDS).map(|i| (i32::try_from(i).expect("fits") * 200, 2_000)).collect();
        let seeds = fixed_seeds(kind, 32, &coords);
        let mut bench = HerdBench::new(base, configure_base, &seeds, 11);
        for p in 0..PLAYERS {
            bench.spawn_player(i32::try_from(p).expect("fits") * 200, 0);
        }
        assert_eq!(bench.herd_count(), HERDS);
        assert_eq!(bench.live_actors(), PLAYERS);

        for _ in 0..WARMUP_TICKS {
            let _ = bench.step_herds();
        }
        let before = bench.stats().refused;
        let mut each = Vec::with_capacity(TIMED_TICKS as usize);
        let (mut looked, mut folded, mut tries, mut reads, mut placed, mut allocs) = (0, 0, 0, 0, 0, 0_u64);
        for _ in 0..TIMED_TICKS {
            let alloc_before = thread_allocations();
            let started = thread_cpu::used();
            let out = bench.step_herds();
            let took = thread_cpu::since(started).expect("the system tells the thread's CPU");
            allocs += thread_allocations() - alloc_before;
            each.push(took);
            looked += u64::from(out.looked);
            folded += u64::from(out.folded);
            tries += u64::from(out.tries);
            reads += u64::from(out.reads);
            placed += u64::from(out.placed);
        }
        let after = bench.stats();
        let refused = refusals_since(after.refused, before);
        report_case("quiet", QUIET_BUDGET_MS, TIMED_TICKS, looked, folded, tries, reads, placed, refused, &mut each);

        assert_eq!(allocs, 0, "quiet pass must allocate nothing");
        assert_eq!(looked, 0, "quiet pass has no live mobs to look at");
        assert_eq!(folded, 0, "quiet pass must fold nothing");
        assert_eq!(tries, 0, "quiet pass must try no spots");
        assert_eq!(reads, 0, "quiet pass must read no voxels");
        assert_eq!(placed, 0, "quiet pass must place no mobs");
        assert_eq!(after.waiting, 0, "quiet pass must have no waiting members");
        assert_eq!(after.unfolded, 0, "quiet pass must unfold nothing");
    }

    fn run_looks_no_fold(base: &std::path::Path, kind: u8) {
        let coords: Vec<(i32, i32)> = (0..HERDS).map(|i| (i32::try_from(i).expect("fits") * 400, 2_000)).collect();
        let seeds = fixed_seeds(kind, 8, &coords);
        let mut bench = HerdBench::new(base, configure_base, &seeds, 55);
        for p in 0..PLAYERS {
            bench.spawn_player(i32::try_from(p).expect("fits") * 400, 0);
        }
        // Park all 504 live herded mobs beside the last player so every look scans all 8 players
        // before finding one near and none ever folds.
        let last_player_x = i32::try_from(PLAYERS - 1).expect("fits") * 400;
        for m in 0..FOLD_MOBS {
            let offset_x = i32::try_from(m % 10).expect("fits");
            bench.spawn_herded_mob(kind, m % HERDS, last_player_x + offset_x, 20);
        }
        // Start all 64 herds on drawn trips >= 100 m long (6,000+ ticks at 0.5 m/s) so every herd
        // takes a straight-line travel step on every warmup and timed tick while staying far past
        // unfold reach from all 8 players.
        bench.start_all_travelling(100);
        assert_eq!(bench.herd_count(), HERDS);
        assert_eq!(bench.live_actors(), PLAYERS + FOLD_MOBS);

        for _ in 0..WARMUP_TICKS {
            let _ = bench.step_herds();
        }
        let places_before: Vec<(i64, i64)> = (0..HERDS).map(|i| bench.herd_place(i)).collect();
        let before = bench.stats().refused;
        let mut each = Vec::with_capacity(TIMED_TICKS as usize);
        let (mut looked, mut folded, mut tries, mut reads, mut placed, mut allocs) = (0, 0, 0, 0, 0, 0_u64);
        for _ in 0..TIMED_TICKS {
            let alloc_before = thread_allocations();
            let started = thread_cpu::used();
            let out = bench.step_herds();
            let took = thread_cpu::since(started).expect("the system tells the thread's CPU");
            allocs += thread_allocations() - alloc_before;
            each.push(took);
            looked += u64::from(out.looked);
            folded += u64::from(out.folded);
            tries += u64::from(out.tries);
            reads += u64::from(out.reads);
            placed += u64::from(out.placed);
        }
        let after = bench.stats();
        let refused = refusals_since(after.refused, before);
        report_case(
            "looks_no_fold",
            QUIET_BUDGET_MS,
            TIMED_TICKS,
            looked,
            folded,
            tries,
            reads,
            placed,
            refused,
            &mut each,
        );

        assert_eq!(allocs, 0, "looks_no_fold pass must allocate nothing");
        assert!(
            looked >= u64::from(TIMED_TICKS / 30) * u64::try_from(FOLD_MOBS).expect("fits"),
            "looks_no_fold must look at every live mob once a second: {looked}"
        );
        assert_eq!(folded, 0, "looks_no_fold must fold nothing");
        assert_eq!(tries, 0, "looks_no_fold must try no unfolding spots");
        assert_eq!(reads, 0, "looks_no_fold must read no voxels");
        assert_eq!(placed, 0, "looks_no_fold must place no mobs");
        assert_eq!(after.folds.total(), 0);
        assert_eq!(after.travelling, u32::try_from(HERDS).expect("fits"), "all 64 herds must travel throughout");
        for (idx, &(x0, z0)) in places_before.iter().enumerate() {
            let (x1, z1) = bench.herd_place(idx);
            let dx = i128::from(x1 - x0);
            let dz = i128::from(z1 - z0);
            assert!(
                dx * dx + dz * dz >= 30_000_000_i128 * 30_000_000_i128,
                "herd {idx} did not advance across timed window"
            );
        }
        assert_eq!(after.live, u32::try_from(FOLD_MOBS).expect("fits"));
        assert_eq!(after.far_from_herd, u32::try_from(FOLD_MOBS).expect("fits"));
    }

    fn run_fold_max(base: &std::path::Path, kind: u8) {
        const MAX_PER_TICK: usize = 512_usize.div_ceil(30);
        const PREP_LOOKS: u32 = 59; // fold_after_s (60) - 1

        // Put herds 0..63 far from (0, 3000) and the last line (index 63) at (0, 3000) so every
        // folding mob misses rule 1 (own herd in 0..63) and checks every line through index 63.
        let mut coords: Vec<(i32, i32)> =
            (0..(HERDS - 1)).map(|i| (i32::try_from(i).expect("fits") * 200, 2_000)).collect();
        coords.push((0, 3_000));
        let seeds = fixed_seeds(kind, 8, &coords);
        let mut bench = HerdBench::new(base, configure_base, &seeds, 66);

        // Place players in slots 2..10 so phase 0 (slots 0, 30, 60, ..., 510) holds the full
        // maximum of 512.div_ceil(30) = 18 live mobs.
        let mut phase0_owners = Vec::with_capacity(MAX_PER_TICK);
        for m in 0..2_usize {
            let owner = m % (HERDS - 1);
            let h = bench.spawn_herded_mob(kind, owner, 0, 3_000);
            if h.id.is_multiple_of(30) {
                phase0_owners.push(owner);
                bench.set_away_looks(h, PREP_LOOKS);
            }
        }
        for p in 0..PLAYERS {
            bench.spawn_player(i32::try_from(p).expect("fits") * 200, 0);
        }
        for m in 2..FOLD_MOBS {
            let owner = m % (HERDS - 1);
            let h = bench.spawn_herded_mob(kind, owner, 0, 3_000);
            if h.id.is_multiple_of(30) {
                phase0_owners.push(owner);
                bench.set_away_looks(h, PREP_LOOKS);
            }
        }
        assert_eq!(bench.herd_count(), HERDS);
        assert_eq!(bench.live_actors(), PLAYERS + FOLD_MOBS);
        assert_eq!(phase0_owners.len(), MAX_PER_TICK, "phase 0 must hold all {MAX_PER_TICK} max slots");

        let reset_phase0 = |bench: &mut HerdBench| {
            bench.advance_past_holds();
            bench.set_herd_folded(HERDS - 1, 8);
            bench.reset_look_phase();
            for &owner in &phase0_owners {
                let h = bench.spawn_herded_mob(kind, owner, 0, 3_000);
                assert!(h.id.is_multiple_of(30), "respawned mob must reclaim a phase-0 slot");
                bench.set_away_looks(h, PREP_LOOKS);
            }
        };

        for _ in 0..WARMUP_TICKS {
            let out = bench.step_herds();
            assert_eq!(out.folded, u32::try_from(MAX_PER_TICK).expect("fits"));
            reset_phase0(&mut bench);
        }
        let stats_before = bench.stats();
        let mut each = Vec::with_capacity(TIMED_TICKS as usize);
        let (mut looked, mut folded, mut tries, mut reads, mut placed, mut allocs) = (0, 0, 0, 0, 0, 0_u64);
        for _ in 0..TIMED_TICKS {
            let alloc_before = thread_allocations();
            let started = thread_cpu::used();
            let out = bench.step_herds();
            let took = thread_cpu::since(started).expect("the system tells the thread's CPU");
            allocs += thread_allocations() - alloc_before;
            each.push(took);
            looked += u64::from(out.looked);
            folded += u64::from(out.folded);
            tries += u64::from(out.tries);
            reads += u64::from(out.reads);
            placed += u64::from(out.placed);
            reset_phase0(&mut bench);
        }
        let stats_after = bench.stats();
        let refused = refusals_since(stats_after.refused, stats_before.refused);
        report_case("fold_max", FOLD_BUDGET_MS, TIMED_TICKS, looked, folded, tries, reads, placed, refused, &mut each);

        let expected = u64::from(TIMED_TICKS) * u64::try_from(MAX_PER_TICK).expect("fits");
        assert_eq!(allocs, 0, "fold_max pass must allocate nothing");
        assert_eq!(looked, expected, "fold_max must look at all {MAX_PER_TICK} slots every tick");
        assert_eq!(folded, expected, "fold_max must fold all {MAX_PER_TICK} mobs every tick");
        assert_eq!(
            stats_after.folds.near - stats_before.folds.near,
            expected,
            "every fold must scan all {HERDS} lines via rule 2"
        );
        assert_eq!(stats_after.folds.own - stats_before.folds.own, 0);
        assert_eq!(stats_after.folds.new_line - stats_before.folds.new_line, 0);
        assert_eq!(tries, 0, "fold_max must try no unfolding spots");
        assert_eq!(reads, 0, "fold_max must read no voxels");
        assert_eq!(placed, 0, "fold_max must place no mobs");
    }

    fn setup_fold_replace(base: &std::path::Path, kind: u8, max_per_tick: usize, prep_looks: u32) -> HerdBench {
        let fixed_herds = HERDS - max_per_tick;
        let mut coords = Vec::with_capacity(HERDS);
        for i in 0..fixed_herds {
            coords.push((i32::try_from(i).expect("fits") * 200, 2_000));
        }
        for k in 0..max_per_tick {
            coords.push((i32::try_from(k).expect("fits") * 200, 2_000));
        }
        let seeds = fixed_seeds(kind, 8, &coords);
        let mut bench = HerdBench::new(base, configure_base, &seeds, 77);
        for k in 0..max_per_tick {
            bench.reset_herd_empty(fixed_herds + k, i32::try_from(k).expect("fits") * 200, 2_000);
        }
        // Fill slots 0..512 with players in slots 2..10 so phase 0 (0, 30, ..., 510) holds all 18
        // sole-member mobs at `(k * 200, 3_000)` and the other 486 mobs sit on herds 0..46.
        let (mut phase0_idx, mut filler_idx) = (0_usize, 0_usize);
        let mut spawn_for_slot = |bench: &mut HerdBench, expected_slot: usize| {
            let h = if expected_slot.is_multiple_of(30) {
                let x_m = i32::try_from(phase0_idx).expect("fits") * 200;
                let h = bench.spawn_herded_mob(kind, fixed_herds + phase0_idx, x_m, 3_000);
                bench.set_away_looks(h, prep_looks);
                phase0_idx += 1;
                h
            } else {
                let owner = filler_idx % fixed_herds;
                filler_idx += 1;
                bench.spawn_herded_mob(kind, owner, 0, 3_000)
            };
            assert_eq!(usize::from(h.id), expected_slot, "mob must land in expected slot");
        };
        for slot in 0..2_usize {
            spawn_for_slot(&mut bench, slot);
        }
        for p in 0..PLAYERS {
            bench.spawn_player(i32::try_from(p).expect("fits") * 200, 0);
        }
        for slot in (2 + PLAYERS)..(PLAYERS + FOLD_MOBS) {
            spawn_for_slot(&mut bench, slot);
        }
        assert_eq!(bench.herd_count(), HERDS);
        assert_eq!(bench.live_actors(), PLAYERS + FOLD_MOBS);
        assert_eq!(phase0_idx, max_per_tick);
        bench
    }

    fn run_fold_replace(base: &std::path::Path, kind: u8) {
        // Dearest folding path on a full 64-line table: each of the tick's 18 phase-0 mobs is the
        // sole member of its own line and lies farther than `join_radius_m` from every line (and
        // from every new line opened earlier on the tick), so each scans all 64 lines, removes its
        // emptied line, and inserts a new line.
        const MAX_PER_TICK: usize = 512_usize.div_ceil(30);
        const FIXED_HERDS: usize = HERDS - MAX_PER_TICK;
        const PREP_LOOKS: u32 = 59; // fold_after_s (60) - 1

        let mut bench = setup_fold_replace(base, kind, MAX_PER_TICK, PREP_LOOKS);
        let reset_replace = |bench: &mut HerdBench| {
            bench.advance_past_holds();
            bench.reset_look_phase();
            for k in 0..MAX_PER_TICK {
                let x_m = i32::try_from(k).expect("fits") * 200;
                bench.reset_herd_empty(FIXED_HERDS + k, x_m, 2_000);
                let h = bench.spawn_herded_mob(kind, FIXED_HERDS + k, x_m, 3_000);
                assert!(h.id.is_multiple_of(30), "respawned mob must reclaim a phase-0 slot");
                bench.set_away_looks(h, PREP_LOOKS);
            }
        };

        for _ in 0..WARMUP_TICKS {
            let out = bench.step_herds();
            assert_eq!(out.folded, u32::try_from(MAX_PER_TICK).expect("fits"));
            reset_replace(&mut bench);
        }
        let stats_before = bench.stats();
        let mut each = Vec::with_capacity(TIMED_TICKS as usize);
        let (mut looked, mut folded, mut tries, mut reads, mut placed, mut allocs) = (0, 0, 0, 0, 0, 0_u64);
        for _ in 0..TIMED_TICKS {
            let alloc_before = thread_allocations();
            let started = thread_cpu::used();
            let out = bench.step_herds();
            let took = thread_cpu::since(started).expect("the system tells the thread's CPU");
            allocs += thread_allocations() - alloc_before;
            each.push(took);
            looked += u64::from(out.looked);
            folded += u64::from(out.folded);
            tries += u64::from(out.tries);
            reads += u64::from(out.reads);
            placed += u64::from(out.placed);
            reset_replace(&mut bench);
        }
        let stats_after = bench.stats();
        let refused = refusals_since(stats_after.refused, stats_before.refused);
        report_case(
            "fold_replace",
            FOLD_BUDGET_MS,
            TIMED_TICKS,
            looked,
            folded,
            tries,
            reads,
            placed,
            refused,
            &mut each,
        );

        let expected = u64::from(TIMED_TICKS) * u64::try_from(MAX_PER_TICK).expect("fits");
        assert_eq!(allocs, 0, "fold_replace pass must allocate nothing");
        assert_eq!(looked, expected, "fold_replace must look at all {MAX_PER_TICK} slots every tick");
        assert_eq!(folded, expected, "fold_replace must fold all {MAX_PER_TICK} mobs every tick");
        assert_eq!(
            stats_after.folds.new_line - stats_before.folds.new_line,
            expected,
            "every fold must replace its emptied line with a new line"
        );
        assert_eq!(stats_after.folds.own - stats_before.folds.own, 0);
        assert_eq!(stats_after.folds.near - stats_before.folds.near, 0);
        assert_eq!(bench.herd_count(), HERDS);
        assert_eq!(tries, 0, "fold_replace must try no unfolding spots");
        assert_eq!(reads, 0, "fold_replace must read no voxels");
        assert_eq!(placed, 0, "fold_replace must place no mobs");
    }

    fn run_cold_ground(base: &std::path::Path, kind: u8) {
        let mut coords = Vec::with_capacity(HERDS);
        // Interleave by player (10 km apart) so consecutive round-robin tries cross every noise cell.
        for &(dx, dz) in &RING_OFFSETS {
            for p in 0..PLAYERS {
                let px = i32::try_from(p).expect("fits") * 10_000;
                coords.push((px + dx, dz));
            }
        }
        let seeds = fixed_seeds(kind, 32, &coords);
        let mut bench = HerdBench::new(base, configure_base, &seeds, 22);
        for p in 0..PLAYERS {
            bench.spawn_player(i32::try_from(p).expect("fits") * 10_000, 0);
        }
        assert_eq!(bench.herd_count(), HERDS);
        assert_eq!(bench.live_actors(), PLAYERS);

        for _ in 0..WARMUP_TICKS {
            let _ = bench.step_herds();
            bench.clear_mobs_and_holds();
            bench.shift_z_and_refill(512, 32);
        }
        let before = bench.stats().refused;
        let mut each = Vec::with_capacity(TIMED_TICKS as usize);
        let (mut looked, mut folded, mut tries, mut reads, mut placed, mut allocs) = (0, 0, 0, 0, 0, 0_u64);
        for _ in 0..TIMED_TICKS {
            let alloc_before = thread_allocations();
            let started = thread_cpu::used();
            let out = bench.step_herds();
            let took = thread_cpu::since(started).expect("the system tells the thread's CPU");
            allocs += thread_allocations() - alloc_before;
            each.push(took);
            looked += u64::from(out.looked);
            folded += u64::from(out.folded);
            tries += u64::from(out.tries);
            reads += u64::from(out.reads);
            placed += u64::from(out.placed);
            // Reset outside the timed span so slots stay free and every tick enters fresh 512 m cells.
            bench.clear_mobs_and_holds();
            bench.shift_z_and_refill(512, 32);
        }
        let refused = refusals_since(bench.stats().refused, before);
        report_case(
            "cold_ground",
            ACTIVE_BUDGET_MS,
            TIMED_TICKS,
            looked,
            folded,
            tries,
            reads,
            placed,
            refused,
            &mut each,
        );

        assert_eq!(allocs, 0, "cold_ground pass must allocate nothing");
        assert!(tries >= u64::from(TIMED_TICKS) * 10, "cold_ground must try many spots per tick: {tries}");
        assert!(
            tries < u64::from(TIMED_TICKS) * u64::from(MAX_TRIES_PER_TICK),
            "cold_ground must be bounded by reads rather than trivial 0-read refusals: {tries}"
        );
        assert!(
            reads >= u64::from(TIMED_TICKS) * 480,
            "cold_ground must spend nearly all voxel reads each tick: {reads}"
        );
        assert!(placed >= tries / 2, "cold_ground must unfold mobs onto real open ground: {placed}/{tries}");
        assert_eq!(refused.player, 0, "cold_ground spots stay past interest reach");
        assert_eq!(refused.body, 0, "cold_ground spots stay clear of other bodies");
        assert_eq!(refused.changed_ground, 0, "cold_ground has no edited chunks");
        assert_eq!(refused.no_slot, 0, "cold_ground keeps free mob slots");
    }

    fn run_blocked_reads(base: &std::path::Path, kind: u8) {
        // Every herd sits on a verified natural open-land cave-mouth patch of unmodified base
        // worldgen so every spot runs full body + footing 3D noise reads and returns NoGround.
        const BLOCKED_NEAR_RADIUS_M: u32 = 1;
        let BlockedHerds { players, herds } =
            find_blocked_herds(base, kind, PLAYERS, HERDS_PER_PLAYER, BLOCKED_NEAR_RADIUS_M, 110, 150);
        let seeds = fixed_seeds(kind, 32, &herds);
        let mut bench = HerdBench::new(
            base,
            |content| {
                configure_base(content);
                let cfg = content.world.herds.as_mut().expect("herds");
                cfg.near_radius_m = BLOCKED_NEAR_RADIUS_M;
                // Keep all timed ticks inside the verified blocked patch without widening out of it.
                cfg.widen_after_s = 3_600;
            },
            &seeds,
            33,
        );
        for &(px, pz) in &players {
            bench.spawn_player(px, pz);
        }
        assert_eq!(bench.herd_count(), HERDS);
        assert_eq!(bench.live_actors(), PLAYERS);

        for _ in 0..WARMUP_TICKS {
            let _ = bench.step_herds();
        }
        let before = bench.stats().refused;
        let mut each = Vec::with_capacity(TIMED_TICKS as usize);
        let (mut looked, mut folded, mut tries, mut reads, mut placed, mut allocs) = (0, 0, 0, 0, 0, 0_u64);
        for _ in 0..TIMED_TICKS {
            let alloc_before = thread_allocations();
            let started = thread_cpu::used();
            let out = bench.step_herds();
            let took = thread_cpu::since(started).expect("the system tells the thread's CPU");
            allocs += thread_allocations() - alloc_before;
            each.push(took);
            looked += u64::from(out.looked);
            folded += u64::from(out.folded);
            tries += u64::from(out.tries);
            reads += u64::from(out.reads);
            placed += u64::from(out.placed);
        }
        let refused = refusals_since(bench.stats().refused, before);
        report_case(
            "blocked_reads",
            ACTIVE_BUDGET_MS,
            TIMED_TICKS,
            looked,
            folded,
            tries,
            reads,
            placed,
            refused,
            &mut each,
        );

        assert_eq!(allocs, 0, "blocked_reads pass must allocate nothing");
        assert_eq!(placed, 0, "every spot in blocked_reads must be blocked");
        assert_eq!(
            reads,
            u64::from(TIMED_TICKS) * u64::from(MAX_READS_PER_TICK),
            "blocked_reads must spend every tick's full read budget"
        );
        assert!(
            tries > 0 && tries < u64::from(TIMED_TICKS) * u64::from(MAX_TRIES_PER_TICK),
            "blocked_reads must stop on the read cap before the try cap: {tries}"
        );
        assert_eq!(refused.player, 0, "blocked_reads spots stay past interest reach");
        assert_eq!(refused.body, 0, "blocked_reads has no blocking bodies");
        assert_eq!(refused.changed_ground, 0, "blocked_reads has no edited chunks");
        assert_eq!(refused.no_slot, 0, "blocked_reads keeps free mob slots");
        assert!(refused.no_ground + refused.in_block > 0, "blocked_reads must refuse on real ground");
    }

    fn run_pre_read_refused(base: &std::path::Path, kind: u8) {
        let mut coords = Vec::with_capacity(HERDS);
        for &(dx, dz) in &RING_OFFSETS {
            for p in 0..PLAYERS {
                let px = i32::try_from(p).expect("fits") * 2_000;
                coords.push((px + dx, dz));
            }
        }
        let seeds = fixed_seeds(kind, 32, &coords);
        let mut bench = HerdBench::new(base, configure_base, &seeds, 44);
        for p in 0..PLAYERS {
            bench.spawn_player(i32::try_from(p).expect("fits") * 2_000, 0);
        }
        // Populate 504 total live bodies (8 players + 496 mobs) while keeping 8 mob slots free.
        let mut mobs_spawned = 0usize;
        'park: for &(hx, hz) in &coords {
            for &(ox, oz) in &PARK_OFFSETS {
                if PLAYERS + mobs_spawned == PRE_READ_BODIES {
                    break 'park;
                }
                bench.spawn_mob(kind, hx + ox, hz + oz);
                mobs_spawned += 1;
            }
        }
        // Four edited chunks around each chunk-centred herd cover its full 32 m wide disk under
        // edited_margin_m = 16; pad with distinct distant columns to reach 1,024 edited chunks.
        for &(hx, hz) in &coords {
            let cx = hx.div_euclid(8);
            let cz = hz.div_euclid(8);
            for (step_east, step_south) in [(-2, -2), (2, -2), (-2, 2), (2, 2)] {
                assert!(bench.ensure_edited_chunk(ChunkPos::new(cx + step_east, 0, cz + step_south)));
            }
        }
        let extra = PRE_READ_EDITED_CHUNKS - bench.edited_chunks();
        for i in 0..extra {
            let cx = 100_000 + i32::try_from(i).expect("fits");
            assert!(bench.ensure_edited_chunk(ChunkPos::new(cx, 0, 100_000)));
        }
        assert_eq!(bench.herd_count(), HERDS);
        assert_eq!(bench.live_actors(), PRE_READ_BODIES);
        assert_eq!(bench.edited_chunks(), PRE_READ_EDITED_CHUNKS);

        for _ in 0..WARMUP_TICKS {
            let _ = bench.step_herds();
        }
        let before = bench.stats().refused;
        let mut each = Vec::with_capacity(TIMED_TICKS as usize);
        let (mut looked, mut folded, mut tries, mut reads, mut placed, mut allocs) = (0, 0, 0, 0, 0, 0_u64);
        for _ in 0..TIMED_TICKS {
            let alloc_before = thread_allocations();
            let started = thread_cpu::used();
            let out = bench.step_herds();
            let took = thread_cpu::since(started).expect("the system tells the thread's CPU");
            allocs += thread_allocations() - alloc_before;
            each.push(took);
            looked += u64::from(out.looked);
            folded += u64::from(out.folded);
            tries += u64::from(out.tries);
            reads += u64::from(out.reads);
            placed += u64::from(out.placed);
        }
        let refused = refusals_since(bench.stats().refused, before);
        report_case(
            "pre_read_refused",
            ACTIVE_BUDGET_MS,
            TIMED_TICKS,
            looked,
            folded,
            tries,
            reads,
            placed,
            refused,
            &mut each,
        );

        let expected_tries = u64::from(TIMED_TICKS) * u64::from(MAX_TRIES_PER_TICK);
        assert_eq!(allocs, 0, "pre_read_refused pass must allocate nothing");
        assert_eq!(tries, expected_tries, "pre_read_refused must run all 64 tries every tick");
        assert_eq!(reads, 0, "pre_read_refused must end every try before its first voxel read");
        assert_eq!(placed, 0, "pre_read_refused must place no mobs");
        assert_eq!(
            refused.changed_ground, expected_tries,
            "every try must pass player and 504-body checks and refuse on the 1,024 edited chunks"
        );
        assert_eq!(refused.player, 0);
        assert_eq!(refused.body, 0);
        assert_eq!(refused.no_slot, 0);
    }

    /// Where the faceted cases stand their herds: the village of `new-ground`, 150 m north of spawn.
    pub(super) const VILLAGE_M: (i32, i32) = (-346, 8);
    /// Far enough from a patch that its players have no interest in it and near enough to call its
    /// herds out.
    const CALL_M: i32 = 136;

    /// Holds in the table every map square within `reach_m` of these whole metres.
    pub(super) fn hold(bench: &mut HerdBench, at: (i32, i32), reach_m: i32) {
        for square in squares_within(at, reach_m) {
            bench.hold_square(square);
        }
    }

    /// The map squares within `reach_m` of these whole metres.
    fn squares_within((x_m, z_m): (i32, i32), reach_m: i32) -> impl Iterator<Item = [i64; 2]> {
        let side_m = i32::try_from(SQUARE / 2).expect("a square is a kilometre");
        let span = move |at: i32| (at - reach_m).div_euclid(side_m)..=(at + reach_m).div_euclid(side_m);
        span(z_m).flat_map(move |z| span(x_m).map(move |x| [i64::from(x), i64::from(z)]))
    }

    /// Warms every map square within `reach_m` of these whole metres.
    pub(super) fn warm(squares: &TestSquares, at: (i32, i32), reach_m: i32) {
        squares_within(at, reach_m).for_each(|square| squares.make(square));
    }

    /// A bench on `new-ground` with `HERDS` lines of one member, plants standing, and eight players.
    fn facet_bench(
        content: &std::path::Path,
        kind: u8,
        near_radius_m: u32,
        secret: u64,
    ) -> (HerdBench, Vec<ActorHandle>) {
        let coords: Vec<(i32, i32)> = (0..HERDS).map(|i| (i32::try_from(i).expect("fits") * 4, 0)).collect();
        let mut bench = HerdBench::new(
            content,
            |content| {
                configure_base(content);
                let herds = content.world.herds.as_mut().expect("herds");
                herds.near_radius_m = near_radius_m;
                herds.widen_after_s = 3_600;
            },
            &fixed_seeds(kind, 1, &coords),
            secret,
        );
        let players = (0..PLAYERS).map(|p| bench.spawn_player(i32::try_from(p).expect("fits"), 0)).collect();
        (bench, players)
    }

    /// Holds the land round `at` and calls the players to the east of it.
    fn call_to(bench: &mut HerdBench, players: &[ActorHandle], at: (i32, i32)) {
        hold(bench, at, 64);
        for (p, &player) in players.iter().enumerate() {
            bench.move_player(player, at.0 + CALL_M, at.1 + 2 * i32::try_from(p).expect("fits") - 8);
        }
    }

    /// Refills every line at its place, one member each, and takes away the mobs not in `keep`.
    fn reset_herds(bench: &mut HerdBench, places: &[(i32, i32)], keep: &[ActorHandle]) {
        // The members first: a line with neither members nor mobs is dropped.
        for (index, &(x_m, z_m)) in places.iter().enumerate() {
            bench.set_herd(index, x_m, z_m, 1);
        }
        bench.restart_round();
        bench.clear_mobs_but(keep);
    }

    /// Readies the lines for the next tick, as the game would go over the two: with no try held, all
    /// of them anew and the round from the first; with one held, every other line is filled again, and
    /// the held one, the round and what was built for the try are left as they are.
    fn refill(bench: &mut HerdBench, places: &[(i32, i32)], keep: &[ActorHandle]) {
        let Some(held) = bench.held_line() else {
            reset_herds(bench, places, keep);
            return;
        };
        for (line, &(x_m, z_m)) in places.iter().enumerate().filter(|&(line, _)| line != held) {
            bench.set_herd(line, x_m, z_m, 1);
        }
        bench.clear_mobs_but(keep);
    }

    /// The grid of `wide` by `deep` places a metre apart from `at`.
    pub(super) fn grid(at: (i32, i32), wide: i32, deep: i32) -> impl Iterator<Item = (i32, i32)> {
        (0..deep).flat_map(move |z| (0..wide).map(move |x| (at.0 + x, at.1 + z)))
    }

    /// What one timed tick of a faceted case did.
    #[derive(Clone, Copy)]
    struct FacetTick {
        tries: u32,
        reads: u32,
        built: u64,
        /// Whether it began with a try held from the tick before.
        resumed: bool,
    }

    /// What the timed ticks of a faceted case did.
    struct Facets {
        tries: u64,
        placed: u64,
        refused: HerdRefusals,
        built: u64,
        built_in_houses: u64,
        /// Ticks that started with both caches full.
        full: usize,
        ticks: Vec<FacetTick>,
    }

    /// Times the pass after a warm-up, `between` resetting the ground for the next tick outside the
    /// timed span, and prints the case.
    fn time_facets(name: &str, bench: &mut HerdBench, mut between: impl FnMut(&mut HerdBench, u32)) -> Facets {
        for tick in 0..WARMUP_TICKS {
            between(bench, tick);
            let _ = bench.step_herds();
        }
        let before = bench.stats().refused;
        let mut each = Vec::with_capacity(TIMED_TICKS as usize);
        let mut ticks = Vec::with_capacity(TIMED_TICKS as usize);
        let (mut looked, mut folded, mut tries, mut reads, mut placed, mut allocs) = (0, 0, 0, 0, 0, 0_u64);
        let (mut built, mut built_in_houses, mut full) = (0, 0, 0);
        for tick in WARMUP_TICKS..WARMUP_TICKS + TIMED_TICKS {
            between(bench, tick);
            let held = bench.facet_builds();
            full += usize::from(bench.facet_caches_full());
            let resumed = bench.held_line().is_some();
            let alloc_before = thread_allocations();
            let started = thread_cpu::used();
            let out = bench.step_herds();
            let took = thread_cpu::since(started).expect("the system tells the thread's CPU");
            allocs += thread_allocations() - alloc_before;
            let now = bench.facet_builds();
            built += now.0 - held.0;
            built_in_houses += now.1 - held.1;
            each.push(took);
            ticks.push(FacetTick { tries: out.tries, reads: out.reads, built: now.0 - held.0, resumed });
            looked += u64::from(out.looked);
            folded += u64::from(out.folded);
            tries += u64::from(out.tries);
            reads += u64::from(out.reads);
            placed += u64::from(out.placed);
        }
        let refused = refusals_since(bench.stats().refused, before);
        report_case(name, ACTIVE_BUDGET_MS, TIMED_TICKS, looked, folded, tries, reads, placed, refused, &mut each);
        let spread = |of: fn(&FacetTick) -> u64| {
            let mut all: Vec<u64> = ticks.iter().map(of).collect();
            all.sort_unstable();
            (all[0], all[all.len() / 2])
        };
        let (tries_of, reads_of, built_of) =
            (spread(|t| u64::from(t.tries)), spread(|t| u64::from(t.reads)), spread(|t| t.built));
        println!(
            "herd-unfold bench [facets] {name}: chunks built {built}, of them with a building \
             {built_in_houses}; least / median tick: {} / {} tries, {} / {} reads, {} / {} chunks built; \
             {} ticks went on with a held try",
            tries_of.0,
            tries_of.1,
            reads_of.0,
            reads_of.1,
            built_of.0,
            built_of.1,
            ticks.iter().filter(|t| t.resumed).count(),
        );
        assert_eq!(allocs, 0, "{name} pass must allocate nothing");
        assert_eq!(refused.player, 0, "{name} spots stay past interest reach");
        assert_eq!(refused.changed_ground, 0, "{name} spots lie far from every edited chunk");
        assert_eq!(refused.no_slot, 0, "{name} keeps free mob slots");
        Facets { tries, placed, refused, built, built_in_houses, full, ticks }
    }

    /// Whether a tick of a faceted case spent its cap: nine tenths of it, or all it could while the
    /// dearest next part, `next`, did not fit.
    fn assert_full(name: &str, run: &Facets, next: u32) {
        for (tick, t) in run.ticks.iter().enumerate() {
            assert!(
                t.reads * 10 >= FACET_TICK_CAP * 9 || t.reads + next > FACET_TICK_CAP,
                "{name} tick {tick} spent {} of {FACET_TICK_CAP}",
                t.reads
            );
        }
    }

    /// Chunks readied, and as many placings a tick as the cap allows.
    fn run_facets_most_placed(content: &std::path::Path, kind: u8) {
        let (mut bench, players) = facet_bench(content, kind, 8, 61);
        // Open land that takes all 64 bodies at once.
        let places = (0..400)
            .map(|i| (VILLAGE_M.0 - 240 + 24 * (i % 20), VILLAGE_M.1 + 96 + 24 * (i / 20)))
            .find_map(|at| {
                let places: Vec<(i32, i32)> = grid(at, 8, 8).collect();
                call_to(&mut bench, &players, at);
                reset_herds(&mut bench, &places, &[]);
                // Over ticks, as the cold ground is built; then the tick the case times.
                let mut tries = 0;
                for _ in 0..32 {
                    tries += bench.step_herds().tries;
                    if tries >= MAX_TRIES_PER_TICK {
                        break;
                    }
                }
                reset_herds(&mut bench, &places, &[]);
                let out = bench.step_herds();
                (out.tries >= FACET_TICK_CAP / FACET_READY_TRY && out.placed == out.tries).then_some(places)
            })
            .expect("new-ground has open land for 64 bodies");
        let run = time_facets("facets_most_placed", &mut bench, |bench, _| refill(bench, &places, &[]));
        assert_eq!(run.placed, run.tries, "facets_most_placed places at every try");
        assert_eq!(run.built, 0, "facets_most_placed reads chunks that are ready");
        assert_full("facets_most_placed", &run, FACET_READY_TRY);
    }

    /// Places whose first spot lies on land too steep to stand on, with the squares they read warm.
    fn steep_places(content: &std::path::Path, bench: &mut HerdBench, players: &[ActorHandle]) -> Vec<(i32, i32)> {
        let shared = SharedContent::load(content).expect("new-ground shared content loads");
        let map = shared.map().expect("new-ground keeps the map");
        let squares = bench.squares();
        let seed = squares.seed();
        // The height of the land at a node, in 256ths of a voxel.
        let foot = |x: i32, z: i32| {
            let sq = square_of_voxel(x, z);
            squares.make(sq);
            squares.read(sq, |built| built.list.foot(&map, seed, i64::from(x), i64::from(z)).ground)
        };
        // Whether both halves of the 2 m cell of the node (`x`, `z`) are steeper than the walk limit:
        // the squared tangent of the slope, in 65536ths, over 93 080 (50°), the run a cell of 4 voxels.
        let steep_cell = |x: i32, z: i32| {
            let (x, z) = (x.div_euclid(4) * 4, z.div_euclid(4) * 4);
            let [g00, g10, g01, g11] = [(x, z), (x + 4, z), (x, z + 4), (x + 4, z + 4)].map(|(x, z)| foot(x, z));
            let steep = |across: i64, along: i64| (across.pow(2) + along.pow(2)) * 65_536 > 93_080 * 1_024 * 1_024;
            steep(g10 - g00, g11 - g10) && steep(g11 - g01, g01 - g00)
        };
        // Whether all the ground within half a metre of these metres, more than a zombie's radius, is.
        let steep_under = |[x_m, z_m]: [f64; 2]| {
            let nodes = |at: f64| {
                #[allow(clippy::cast_possible_truncation, reason = "a column of the world")]
                let node = |side: f64| ((at + side) * 2.0).floor() as i32;
                [node(-0.5), node(0.0), node(0.5)]
            };
            nodes(x_m).iter().all(|&x| nodes(z_m).iter().all(|&z| steep_cell(x, z)))
        };
        // Places whose spot lies on such ground and is refused for want of ground, near enough to one
        // another to share their chunks.
        let places = (0..250_000)
            .map(|i| (VILLAGE_M.0 - 2_000 + 8 * (i % 500), VILLAGE_M.1 - 2_000 + 8 * (i / 500)))
            .filter(|&(x, z)| steep_under([f64::from(x), f64::from(z)]))
            .find_map(|at| {
                call_to(bench, players, at);
                let steep: Vec<(i32, i32)> =
                    grid((at.0 - 2, at.1 - 2), 5, 5).filter(|&(x, z)| steep_under(bench.first_spot(x, z))).collect();
                let refusing: Vec<(i32, i32)> = steep
                    .into_iter()
                    .filter(|&place| {
                        reset_herds(bench, &[place; HERDS], &[]);
                        let before = bench.stats().refused;
                        // The first tick on cold ground may only hold its try.
                        let out = std::iter::repeat_with(|| bench.step_herds())
                            .take(16)
                            .find(|out| out.tries > 0)
                            .expect("a try ends within the ticks it may be held");
                        out.placed == 0
                            && refusals_since(bench.stats().refused, before).no_ground == u64::from(out.tries)
                    })
                    .take(8)
                    .collect();
                (!refusing.is_empty()).then(|| refusing.iter().copied().cycle().take(HERDS).collect::<Vec<_>>())
            })
            .expect("new-ground has land too steep to stand on");
        for &(x, z) in &places {
            assert!(steep_under(bench.first_spot(x, z)), "a walkable spot at {x}, {z}");
        }
        places
    }

    /// Every try refused on land too steep to stand on.
    fn run_facets_steep(content: &std::path::Path, kind: u8) {
        let (mut bench, players) = facet_bench(content, kind, 1, 62);
        let places = steep_places(content, &mut bench, &players);
        call_to(&mut bench, &players, places[0]);
        reset_herds(&mut bench, &places, &[]);
        // A search starts anew each tick, so each herd's one try is at the spot shown to be steep.
        let run = time_facets("facets_steep", &mut bench, |bench, _| refill(bench, &places, &[]));
        assert_full("facets_steep", &run, FACET_READY_TRY);
        let every = run.tries;
        assert_eq!(run.placed, 0, "facets_steep places nothing");
        assert_eq!(run.refused.no_ground, every, "facets_steep refuses every try for want of ground");
        // A square that is not there refuses as no ground too.
        for &(x_m, z_m) in &places {
            let [x, z] = bench.first_spot(x_m, z_m);
            #[allow(clippy::cast_possible_truncation, reason = "a column of the world")]
            let square = square_of_voxel((x * 2.0).floor() as i32, (z * 2.0).floor() as i32);
            assert!(bench.square_there(square), "facets_steep reads squares that are there only");
        }
        assert_eq!(run.built, 0, "facets_steep reads chunks that are ready");
    }

    /// Over a town, with the herds moved and the chunks round them made cold after every tick that
    /// holds no try: as many chunks built a tick as the cap allows.
    fn run_facets_cold_chunks(content: &std::path::Path, kind: u8) {
        let (mut bench, players) = facet_bench(content, kind, 8, 63);
        let squares = bench.squares();
        warm(&squares, VILLAGE_M, 3_072);
        let village = square_of_voxel(VILLAGE_M.0 * 2, VILLAGE_M.1 * 2);
        let mut houses = Vec::new();
        for dz in -3..=3 {
            for dx in -3..=3 {
                squares.read([village[0] + dx, village[1] + dz], |built| {
                    houses.extend(built.buildings.iter().map(|b| {
                        // The middle of its bounds, from voxels to metres.
                        ((b.bounds_min[0] + b.bounds_max[0]) / 4, (b.bounds_min[2] + b.bounds_max[2]) / 4)
                    }));
                });
            }
        }
        // Streets far enough apart to share no chunk: a house with its neighbours, nearest first, all
        // within the call of one tick's players. A street's spots lie in at least 16 chunk columns,
        // two chunks high: more chunks than a tick's cap pays for.
        let apart = |(ax, az): (i32, i32), (bx, bz): (i32, i32)| (ax - bx).pow(2) + (az - bz).pow(2);
        // The chunk columns a body's box at these metres lies in, 3 m each way.
        let columns_at = |(x, z): (i32, i32)| {
            [-3, 3].into_iter().flat_map(move |dx| [-3, 3].map(|dz| ((x + dx).div_euclid(8), (z + dz).div_euclid(8))))
        };
        let mut streets: Vec<Vec<(i32, i32)>> = Vec::new();
        for &at in &houses {
            let mut near: Vec<(i32, i32)> = houses.iter().copied().filter(|&h| apart(at, h) <= 30 * 30).collect();
            let columns: BTreeSet<(i32, i32)> = near.iter().flat_map(|&house| columns_at(house)).collect();
            if columns.len() >= 16 && streets.iter().all(|street| apart(at, street[0]) > 70 * 70) {
                near.sort_by_key(|&house| apart(at, house));
                streets.push(near);
            }
        }
        // Two streets a tick, so far apart that each one's players, 128 m east of it, have no interest
        // in the other: then the cap runs out before the streets' chunks do.
        let mut pairs = Vec::new();
        while let Some(first) = streets.pop() {
            if let Some(other) = streets.iter().position(|street| apart(street[0], first[0]) > 260 * 260) {
                pairs.push([first, streets.swap_remove(other)]);
            }
        }
        // More pairs than the cache holds the chunks of.
        assert!(pairs.len() >= 4, "a town to build chunks over: {} pairs of streets", pairs.len());
        // Every square a spot near a house reads is there before the timed ticks.
        for &house in &houses {
            hold(&mut bench, house, 64);
        }
        // The chunks and plant columns round each pair's houses.
        let under: Vec<(Vec<ChunkPos>, Vec<ColumnPos>)> = pairs
            .iter()
            .map(|pair| {
                let mut chunks = BTreeSet::new();
                for &(x_m, z_m) in pair.iter().flatten() {
                    let (low, high) = bench.spot_chunks(kind, x_m, z_m);
                    for y in low.y - 1..=high.y + 1 {
                        for z in low.z - 2..=high.z + 2 {
                            chunks.extend((low.x - 2..=high.x + 2).map(|x| (x, y, z)));
                        }
                    }
                }
                let columns: BTreeSet<(i32, i32)> = chunks.iter().map(|&(x, _, z)| (x, z)).collect();
                (
                    chunks.into_iter().map(|(x, y, z)| ChunkPos::new(x, y, z)).collect(),
                    columns.into_iter().map(|(x, z)| ColumnPos::new(x, z)).collect(),
                )
            })
            .collect();
        // As full as a server's that has run a while.
        let away = (VILLAGE_M.0 + 8_192, VILLAGE_M.1);
        hold(&mut bench, away, 256);
        bench.fill_facet_caches(ChunkPos::new(away.0.div_euclid(8), 12, away.1.div_euclid(8)));
        let mut places = vec![(0, 0); HERDS];
        let (mut moves, mut resumed) = (0, 0_u32);
        let run = time_facets("facets_cold_chunks", &mut bench, |bench, _| {
            // The herds of a held try stay, with their players, until it ends.
            if bench.held_line().is_some() {
                resumed += 1;
                refill(bench, &places, &[]);
                return;
            }
            let pair = &pairs[moves % pairs.len()];
            // The two streets' houses in turn.
            for (i, place) in places.iter_mut().enumerate() {
                let street = &pair[i % 2];
                *place = street[i / 2 % street.len()];
            }
            for (p, &player) in players.iter().enumerate() {
                let (x, z) = pair[p % 2][0];
                bench.move_player(player, x + 128, z + i32::try_from(p).expect("fits") - 4);
            }
            reset_herds(bench, &places, &[]);
            let (chunks, columns) = &under[moves % under.len()];
            bench.make_facets_cold(chunks, columns);
            moves += 1;
        });
        assert!(resumed > 0, "facets_cold_chunks goes on with a held try");
        assert_full("facets_cold_chunks", &run, FACET_HOUSE_CHUNK);
        // Once a pair's chunks are all built, a tick goes to tries on readied ground, and it is full of them.
        let built_none = run.ticks.iter().filter(|t| t.built == 0).count();
        assert!(built_none * 20 <= run.ticks.len(), "facets_cold_chunks built no chunk in {built_none} ticks");
        assert_eq!(run.built_in_houses, run.built, "facets_cold_chunks builds chunks with houses");
        assert_eq!(run.full, run.ticks.len(), "facets_cold_chunks runs with full caches");
    }

    /// The bodies and edited chunks of `pre_read_refused` standing, and in one tick both tries on
    /// readied chunks and tries that build two chunks and a plant column each, turn about.
    fn run_facets_mixed(content: &std::path::Path, kind: u8) {
        /// Places that build, which the odd lines take in turn: more than one tick reaches.
        const BUILDERS: usize = 12;
        let (mut bench, players) = facet_bench(content, kind, 8, 64);
        let patch = (VILLAGE_M.0 - 96, VILLAGE_M.1 + 192);
        call_to(&mut bench, &players, patch);

        let mobs = PRE_READ_EDITED_CHUNKS;
        // Edited chunks 8 km east, where no spot comes near them.
        let far = (patch.0 + 8_192, patch.1);
        hold(&mut bench, far, 256);
        for i in 0..mobs {
            let [dx, dz] = [i % 32, i / 32].map(|n| i32::try_from(n).expect("fits"));
            let chunk = ChunkPos::new(far.0.div_euclid(8) + dx, 12, far.1.div_euclid(8) + dz);
            assert!(bench.ensure_edited_chunk(chunk));
        }
        // The bodies, south of every spot, with slots left for a mob of every line.
        let parked: Vec<ActorHandle> = grid((0, 0), 22, 20)
            .take(512 - PLAYERS - HERDS)
            .map(|(x, z)| bench.spawn_mob(kind, patch.0 + 2 * x - 22, patch.1 + 48 + 2 * z))
            .collect();

        let ready: Vec<(i32, i32)> = grid(patch, 8, 4).collect();
        // A builder stands at the middle of a chunk, three chunks or more east of the ready patch,
        // where its box lies in two chunks of one column: told by trying.
        let centre = (patch.0.div_euclid(8), patch.1.div_euclid(8));
        let column_chunks = |(cx, cz): (i32, i32)| (-4..40).map(move |cy| ChunkPos::new(cx, cy, cz));
        let (mut builders, mut building) = (Vec::new(), Vec::new());
        for (dx, dz) in (3..6).flat_map(|dx| (-3..4).map(move |dz| (dx, dz))) {
            if builders.len() == BUILDERS {
                break;
            }
            let chunk = (centre.0 + dx, centre.1 + dz);
            let place = (chunk.0 * 8 + 4, chunk.1 * 8 + 4);
            reset_herds(&mut bench, &[place], &parked);
            for index in 1..HERDS {
                bench.set_herd(index, place.0, place.1, 0);
            }
            bench.make_facets_cold(&column_chunks(chunk).collect::<Vec<_>>(), &[]);
            let before = bench.facet_builds().0;
            let _ = bench.step_herds();
            if bench.facet_builds().0 - before == 2 {
                builders.push(chunk);
                building.push(place);
            }
        }
        assert_eq!(building.len(), BUILDERS, "places that build two chunks each");
        // Ready and cold turn about.
        let places: Vec<(i32, i32)> = (0..HERDS)
            .map(|line| if line % 2 == 0 { ready[line / 2] } else { building[line / 2 % BUILDERS] })
            .collect();
        // As full as a server's that has run a while: with chunks and columns that no spot asks for.
        let away = (far.0, far.1 + 1_024);
        hold(&mut bench, away, 256);
        bench.fill_facet_caches(ChunkPos::new(away.0.div_euclid(8), 12, away.1.div_euclid(8)));
        assert_eq!(bench.herd_count(), HERDS);
        assert_eq!(bench.edited_chunks(), PRE_READ_EDITED_CHUNKS);
        reset_herds(&mut bench, &places, &parked);
        let run = time_facets("facets_mixed", &mut bench, |bench, _| {
            refill(bench, &places, &parked);
            // Every builder is made cold but for what the held try, if any, has built or is to build:
            // the builders stand side by side, and their plant columns reach into each other's.
            let spared = bench.held_box();
            let (mut chunks, mut columns) = (Vec::new(), Vec::new());
            for &(cx, cz) in &builders {
                chunks.extend(column_chunks((cx, cz)));
                columns.push(ColumnPos::new(cx, cz));
            }
            if let Some(((low, high), (first, last))) = spared {
                chunks.retain(|c| {
                    !((low.x..=high.x).contains(&c.x)
                        && (low.y..=high.y).contains(&c.y)
                        && (low.z..=high.z).contains(&c.z))
                });
                columns.retain(|c| !((first.x..=last.x).contains(&c.x) && (first.z..=last.z).contains(&c.z)));
            }
            bench.make_facets_cold(&chunks, &columns);
        });
        let survey = Surveyor { squares: bench.squares() };
        let kinds: Vec<Ground> = building
            .iter()
            .flat_map(|&(x_m, z_m)| {
                let (low, high) = bench.spot_chunks(kind, x_m, z_m);
                (low.y..=high.y).map(move |y| ChunkPos::new(low.x, y, low.z))
            })
            .map(|chunk| survey.ground(chunk))
            .collect();
        println!(
            "herd-unfold bench [facets_costs] facets_mixed builders' chunks: {} of them, {} with a house, {} over a \
             road, {} over a bore, {} with none",
            kinds.len(),
            kinds.iter().filter(|&&g| g == Ground::House).count(),
            kinds.iter().filter(|&&g| g == Ground::Road).count(),
            kinds.iter().filter(|&&g| g == Ground::Bore).count(),
            kinds.iter().filter(|&&g| g == Ground::Plain).count(),
        );
        // A try that builds from its start builds two chunks, so half the chunks, and one more for a try
        // that goes on from the tick before, bounds the tries that are not on ready ground.
        for (tick, t) in run.ticks.iter().enumerate() {
            let cold = t.built.div_ceil(2) + u64::from(t.resumed);
            assert!(cold >= 2 && u64::from(t.tries) >= cold + 2, "tick {tick}: {} tries, {} built", t.tries, t.built);
        }
        assert_full("facets_mixed", &run, FACET_READY_TRY);
        assert_eq!(run.full, run.ticks.len(), "facets_mixed runs with full caches");
    }

    /// Takes into a list the chunks a spot asks for that lie on a kind of ground.
    type Ask<'a> = dyn FnMut((i32, i32), Ground, &mut Vec<ChunkPos>) + 'a;

    /// What the map lays in a chunk's columns, told in this order: a building, a road's tread, a
    /// tunnel's bore, or none of them.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    enum Ground {
        House,
        Road,
        Bore,
        Plain,
    }

    /// Reads the map under chunks, warming the squares it needs.
    struct Surveyor {
        squares: TestSquares,
    }

    impl Surveyor {
        /// Whether a column of the chunk has a road's tread, and whether one has a bore under it, by
        /// every other column.
        fn roads_and_bores(&self, chunk: ChunkPos) -> (bool, bool) {
            let (mut road, mut bore) = (false, false);
            let sq = square_of(chunk);
            self.squares.make(sq);
            let (map, seed) = (self.squares.map(), self.squares.seed());
            self.squares.read(sq, |built| {
                for z in (0..16).step_by(2) {
                    for x in (0..16).step_by(2) {
                        let (x, z) = (i64::from(chunk.x) * 16 + x, i64::from(chunk.z) * 16 + z);
                        road |= built.list.tread(map, x, z).is_some();
                        bore |= built.list.foot(map, seed, x, z).has_bores();
                    }
                }
            });
            (road, bore)
        }

        fn ground(&self, chunk: ChunkPos) -> Ground {
            let sq = square_of(chunk);
            self.squares.make(sq);
            if self.squares.read(sq, |built| built.has_building_in_chunk(chunk)) {
                return Ground::House;
            }
            match self.roads_and_bores(chunk) {
                (true, _) => Ground::Road,
                (false, true) => Ground::Bore,
                (false, false) => Ground::Plain,
            }
        }
    }

    /// Microseconds at p50, p99 and worst, of samples each the time of `of` pieces.
    fn print_cost(kind: &str, pieces: &str, of: u32, samples: &mut [Duration]) {
        samples.sort_unstable();
        let us = |sample: Duration| sample.as_secs_f64() * 1e6 / f64::from(of);
        println!(
            "herd-unfold bench [facets_costs] {kind}: p50 {:.2} us, p99 {:.2} us, worst {:.2} us; {pieces}",
            us(percentile(samples, 0.5)),
            us(percentile(samples, 0.99)),
            us(samples[samples.len() - 1]),
        );
    }

    /// One piece's time.
    fn timed<T>(piece: impl FnOnce() -> T) -> (T, Duration) {
        let started = thread_cpu::used();
        let out = piece();
        (out, thread_cpu::since(started).expect("the system tells the thread's CPU"))
    }

    /// The time of `of` pieces together, `batches` times over.
    pub(super) fn batch_times(batches: u32, of: u32, mut piece: impl FnMut(u32)) -> Vec<Duration> {
        (0..batches).map(|batch| timed(|| (batch * of..(batch + 1) * of).for_each(&mut piece)).1).collect()
    }

    /// Times `of` pieces together, `batches` times over, and prints a piece's time.
    fn time_batches(kind: &str, pieces: &str, batches: u32, of: u32, piece: impl FnMut(u32)) {
        print_cost(kind, pieces, of, &mut batch_times(batches, of, piece));
    }

    /// A place of a list, moved by part of a metre for each time round the list.
    fn nth_place(places: &[[f64; 2]], n: usize) -> [f64; 2] {
        let round = u32::try_from(n / places.len()).expect("few rounds");
        let step = |by: u32| f64::from(by * round % 100) / 100.0;
        let [x, z] = places[n % places.len()];
        [x + step(37), z + step(61)]
    }

    /// The first checks of a try, with 500 bodies and the edited chunks of `pre_read_refused`
    /// standing, at places that pass them all, so that each is made.
    fn time_first_checks(content: &std::path::Path, kind: u8) {
        const BATCH: u32 = 64;
        let (mut bench, players) = facet_bench(content, kind, 8, 65);
        let patch = (VILLAGE_M.0 - 96, VILLAGE_M.1 + 192);
        call_to(&mut bench, &players, patch);
        let far = (patch.0 + 8_192, patch.1);
        hold(&mut bench, far, 256);
        for i in 0..PRE_READ_EDITED_CHUNKS {
            let [dx, dz] = [i % 32, i / 32].map(|n| i32::try_from(n).expect("fits"));
            assert!(bench.ensure_edited_chunk(ChunkPos::new(far.0.div_euclid(8) + dx, 12, far.1.div_euclid(8) + dz)));
        }
        for (x, z) in grid((0, 0), 25, 20).take(PRE_READ_BODIES - PLAYERS) {
            bench.spawn_mob(kind, patch.0 + 2 * x - 22, patch.1 + 48 + 2 * z);
        }
        assert_eq!((bench.live_actors(), bench.edited_chunks()), (PRE_READ_BODIES, PRE_READ_EDITED_CHUNKS));
        let mut samples: Vec<Duration> = (0..TIMED_TICKS).map(|_| timed(|| bench.gather()).1).collect();
        print_cost("players and bodies gathered, once a tick", "504 actors, each timed by itself", 1, &mut samples);
        let at = [f64::from(patch.0), f64::from(patch.1)];
        time_batches(
            "a try's first checks",
            "batches of 64 places that pass them all, 500 bodies and 1,024 edited chunks standing",
            600,
            BATCH,
            |i| {
                let spot = [at[0] + f64::from(i % 97) / 7.0, at[1] + f64::from(i % 89) / 7.0];
                assert_eq!(bench.first_checks(kind, spot), [false; 3], "a place that passes");
            },
        );
        // As in a tick, where the last spot's ground was asked just before.
        let natural = natural_places();
        let mut samples: Vec<Duration> = (0..natural.len())
            .map(|n| {
                hold_about(&mut bench, natural[n]);
                assert!(bench.ground_y(kind, natural[n]).is_some(), "warm ground");
                #[allow(clippy::cast_precision_loss, reason = "a few hundred")]
                let spot = [at[0] + (n % 97) as f64 / 7.0, at[1] + (n % 89) as f64 / 7.0];
                let (found, took) = timed(|| bench.first_checks(kind, spot));
                assert_eq!(found, [false; 3], "a place that passes");
                took
            })
            .collect();
        let pieces = format!("{} tries, each timed by itself after the ground of another place", samples.len());
        print_cost("a try's first checks, one at a time", &pieces, 1, &mut samples);
    }

    /// Places 16 m apart on the natural land by the village.
    fn natural_places() -> Vec<[f64; 2]> {
        grid((0, 0), 40, 15)
            .map(|(x, z)| [f64::from(VILLAGE_M.0 - 320 + 16 * x), f64::from(VILLAGE_M.1 + 200 + 16 * z)])
            .collect()
    }

    /// Holds the squares about these metres.
    fn hold_about(bench: &mut HerdBench, at: [f64; 2]) {
        #[allow(clippy::cast_possible_truncation, reason = "a place in the world")]
        hold(bench, (at[0] as i32, at[1] as i32), 16);
    }

    /// The middles of the buildings of the squares round the village, `most` at most.
    pub(super) fn house_places(squares: &TestSquares, most: usize) -> Vec<(i32, i32)> {
        let village = square_of_voxel(VILLAGE_M.0 * 2, VILLAGE_M.1 * 2);
        let mut houses = Vec::new();
        for (dz, dx) in (-3..=3).flat_map(|dz| (-3..=3).map(move |dx| (dz, dx))) {
            if houses.len() >= most {
                break;
            }
            let sq = [village[0] + dx, village[1] + dz];
            squares.make(sq);
            squares.read(sq, |built| {
                houses.extend(
                    built
                        .buildings
                        .iter()
                        .map(|b| ((b.bounds_min[0] + b.bounds_max[0]) / 4, (b.bounds_min[2] + b.bounds_max[2]) / 4)),
                );
            });
        }
        houses
    }

    /// The places of the tunnel's square, 2 m apart, whose column has a bore under it.
    fn hill_places(squares: &TestSquares) -> Vec<[f64; 2]> {
        let sq = square_of_voxel(-477, 4204);
        squares.make(sq);
        let side = SQUARE;
        let (map, seed) = (squares.map(), squares.seed());
        let mut places = Vec::new();
        squares.read(sq, |built| {
            for z in (sq[1] * side..(sq[1] + 1) * side).step_by(4) {
                for x in (sq[0] * side..(sq[0] + 1) * side).step_by(4) {
                    if built.list.foot(map, seed, x, z).has_bores() {
                        #[allow(clippy::cast_precision_loss, reason = "a voxel in the world")]
                        places.push([x as f64 / 2.0, z as f64 / 2.0]);
                    }
                }
            }
        });
        places
    }

    /// The ground asked for its height, on natural land, over houses and over a tunnel's hill, and a
    /// body let down on the readied ground: standing and registered, or refused.
    fn time_ground_and_let_down(content: &std::path::Path, kind: u8) {
        const PLACES: usize = 600;
        let (mut bench, players) = facet_bench(content, kind, 8, 68);
        let squares = bench.squares();
        let metres = |&(x, z): &(i32, i32)| [f64::from(x), f64::from(z)];
        let natural = natural_places();
        let houses: Vec<[f64; 2]> = house_places(&squares, PLACES).iter().map(metres).collect();
        let hill = hill_places(&squares);
        for (name, places) in
            [("on natural land", &natural), ("over a house", &houses), ("over a tunnel's hill", &hill)]
        {
            let mut samples: Vec<Duration> = (0..PLACES)
                .map(|n| {
                    let at = nth_place(places, n);
                    hold_about(&mut bench, at);
                    let (y, took) = timed(|| bench.ground_y(kind, at));
                    assert!(y.is_some(), "warm ground");
                    took
                })
                .collect();
            let pieces = format!("{PLACES} asks, each timed by itself, over {} places", places.len().min(PLACES));
            print_cost(&format!("the ground asked {name}"), &pieces, 1, &mut samples);
        }

        // Natural land, then the places the search takes round herds on land too steep to stand on.
        let steep = steep_places(content, &mut bench, &players);
        let steep: Vec<[f64; 2]> = steep.iter().map(|&(x, z)| bench.first_spot(x, z)).collect();
        let (mut stood, mut refused) = (Vec::new(), Vec::new());
        for (places, tries) in [(&natural, PLACES + 200), (&steep, 4 * PLACES)] {
            for n in 0..tries {
                let at = nth_place(places, n);
                hold_about(&mut bench, at);
                let state = bench.ready_body(kind, at);
                let (stands, took) = timed(|| bench.let_down(kind, state));
                if stands {
                    bench.clear_mobs_and_holds();
                    stood.push(took);
                } else {
                    refused.push(took);
                }
            }
        }
        for (name, samples) in
            [("a body let down and registered", &mut stood), ("a body let down and refused", &mut refused)]
        {
            let pieces = format!("{} bodies, each timed by itself, the ground readied before", samples.len());
            print_cost(name, &pieces, 1, samples);
        }
        time_parts_by_cells(&mut bench, kind, &natural, &steep);
    }

    /// The parts of a try on ready ground by how many ground cells its spot lies on, each part timed by itself: the
    /// ground asked, the readying with nothing to build, and the body let down. The places, by turns natural land and
    /// too steep to stand on, are readied `BLOCK` at a time before any of them is timed, so that what a part reads
    /// was last read some tries ago, as in a tick.
    fn time_parts_by_cells(bench: &mut HerdBench, kind: u8, natural: &[[f64; 2]], steep: &[[f64; 2]]) {
        const BLOCK: usize = 16;
        /// The place nearest under `at` whose body, under half a cell wide, lies on `cells` cells of 2 m.
        fn on_cells(at: [f64; 2], cells: u32) -> [f64; 2] {
            let into = match cells {
                1 => [1.0, 1.0],
                2 => [0.0, 1.0],
                _ => [0.0, 0.0],
            };
            std::array::from_fn(|axis| (at[axis] / 2.0).floor() * 2.0 + into[axis])
        }
        for cells in [1, 2, 4] {
            let spots: Vec<[f64; 2]> = (0..natural.len())
                .flat_map(|n| [nth_place(natural, n), nth_place(steep, n)])
                .map(|at| on_cells(at, cells))
                .collect();
            let (mut asked, mut readied, mut stood, mut refused) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
            for block in spots.chunks(BLOCK) {
                for &at in block {
                    hold_about(bench, at);
                    bench.ready_body(kind, at);
                }
                for &at in block {
                    let (state, took) = timed(|| bench.body_over(kind, at));
                    asked.push(took);
                    let built = bench.facet_builds();
                    let ((), took) = timed(|| bench.ready(kind, &state));
                    // A place of the block may have put a chunk of one before it out of its cache.
                    if bench.facet_builds() == built {
                        readied.push(took);
                    }
                    let (stands, took) = timed(|| bench.let_down(kind, state));
                    if stands {
                        bench.clear_mobs_and_holds();
                    }
                    if stands { &mut stood } else { &mut refused }.push(took);
                }
            }
            assert!(readied.len() * 50 >= spots.len() * 49, "all but a few of the places are still ready");
            for (part, samples) in [
                ("the ground asked", &mut asked),
                ("a body readied with nothing to build", &mut readied),
                ("a body let down and registered", &mut stood),
                ("a body let down and refused", &mut refused),
            ] {
                let pieces = format!("{} spots, each timed by itself", samples.len());
                print_cost(&format!("{part}, on {cells} cells"), &pieces, 1, samples);
            }
        }
    }

    /// Times building each chunk by itself, its plant column cached and neither cache with room.
    fn time_chunks(bench: &mut HerdBench, kind: &str, chunks: &[ChunkPos]) {
        let mut samples: Vec<Duration> = chunks
            .iter()
            .map(|&chunk| {
                let column = ColumnPos::new(chunk.x, chunk.z);
                bench.prepare_facets(ChunkPos::new(chunk.x, 1, chunk.z), ChunkPos::new(chunk.x, 0, chunk.z), column);
                let started = thread_cpu::used();
                let built = bench.prepare_facets(chunk, chunk, column);
                let took = thread_cpu::since(started).expect("the system tells the thread's CPU");
                assert_eq!(built, (1, 0), "facets_costs builds {chunk:?} and no column");
                took
            })
            .collect();
        if samples.is_empty() {
            println!("herd-unfold bench [facets_costs] {kind}: none found");
            return;
        }
        let pieces = format!("{} different chunks, each timed by itself", samples.len());
        print_cost(kind, &pieces, 1, &mut samples);
    }

    /// Chunks of each kind as the pass asks for them, and columns of plants, each built by itself.
    #[allow(clippy::too_many_lines, reason = "one survey of the map for all kinds, told in order")]
    fn time_builds(content: &std::path::Path, kind: u8) {
        /// Chunks and columns timed of each kind, where the map has them.
        const EACH: usize = 600;
        let (mut bench, _) = facet_bench(content, kind, 8, 67);
        let survey = Surveyor { squares: bench.squares() };
        let squares = bench.squares();
        let away = (VILLAGE_M.0 + 8_192, VILLAGE_M.1 + 1_024);
        hold(&mut bench, away, 256);
        bench.fill_facet_caches(ChunkPos::new(away.0.div_euclid(8), 12, away.1.div_euclid(8)));

        // The chunks the pass asks for at spots 8 m apart, by what the map lays in them.
        let mut seen = BTreeSet::new();
        let mut asked = |bench: &mut HerdBench, (x_m, z_m): (i32, i32), of: Ground, into: &mut Vec<ChunkPos>| {
            hold(bench, (x_m, z_m), 16);
            let (low, high) = bench.spot_chunks(kind, x_m, z_m);
            for y in low.y..=high.y {
                for z in low.z..=high.z {
                    for x in low.x..=high.x {
                        let chunk = ChunkPos::new(x, y, z);
                        if into.len() < EACH && survey.ground(chunk) == of && seen.insert((x, y, z)) {
                            into.push(chunk);
                        }
                    }
                }
            }
        };

        // Houses: the middles of the buildings of the squares round the village.
        let village = square_of_voxel(VILLAGE_M.0 * 2, VILLAGE_M.1 * 2);
        let houses = house_places(&squares, EACH / 2);
        let mut in_houses = Vec::new();
        for &house in &houses {
            asked(&mut bench, house, Ground::House, &mut in_houses);
        }

        // Plain land round the village, and its roads; then the tunnel's square.
        let (mut plain, mut edited, mut roads, mut bores) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for i in 0..40_000 {
            if plain.len() >= EACH && edited.len() >= EACH {
                break;
            }
            let at = (VILLAGE_M.0 - 800 + 8 * (i % 200), VILLAGE_M.1 + 200 + 8 * (i / 200));
            // Every other row is left to the chunks that are edited before they are timed.
            let into = if (i / 200) % 2 == 0 { &mut plain } else { &mut edited };
            asked(&mut bench, at, Ground::Plain, into);
        }
        let over = |sq: [i64; 2], of: Ground, into: &mut Vec<ChunkPos>, asked: &mut Ask<'_>| {
            let side = i32::try_from(SQUARE / 2).expect("a square is a kilometre");
            let low = sq.map(|n| i32::try_from(n).expect("in the world") * side);
            squares.make(sq);
            for z in (low[1] + 4..low[1] + side).step_by(8) {
                for x in (low[0] + 4..low[0] + side).step_by(8) {
                    if into.len() >= EACH {
                        return;
                    }
                    let chunk = ChunkPos::new(x.div_euclid(8), 0, z.div_euclid(8));
                    let (road, bore) = survey.roads_and_bores(chunk);
                    if (of == Ground::Road && road) || (of == Ground::Bore && bore) {
                        asked((x, z), of, into);
                    }
                }
            }
        };
        let tunnel = square_of_voxel(-477, 4204);
        {
            let mut ask = |at, of, into: &mut Vec<ChunkPos>| asked(&mut bench, at, of, into);
            for (dz, dx) in (-1..=1).flat_map(|dz| (-1..=1).map(move |dx| (dz, dx))) {
                over([village[0] + dx, village[1] + dz], Ground::Road, &mut roads, &mut ask);
            }
            over(tunnel, Ground::Bore, &mut bores, &mut ask);
        }
        // The tunnel is short: where the spots over it ask for too few chunks, the ones further down
        // its bored columns make up the number.
        let asked_over_bores = bores.len();
        let columns_over_bores: BTreeSet<(i32, i32)> = bores.iter().map(|c| (c.x, c.z)).collect();
        let top = bores.iter().map(|c| c.y).max().unwrap_or(0);
        for down in 1..64 {
            for &(x, z) in &columns_over_bores {
                let chunk = ChunkPos::new(x, top - down, z);
                if bores.len() < EACH && chunk.in_world() && seen.insert((x, chunk.y, z)) {
                    bores.push(chunk);
                }
            }
        }

        // The columns first, while none of them is cached.
        let mut plant_columns: Vec<(i32, i32)> =
            plain.iter().chain(&in_houses).map(|c| (c.x, c.z)).collect::<BTreeSet<_>>().into_iter().collect();
        plant_columns.truncate(EACH);
        let mut samples: Vec<Duration> = plant_columns
            .iter()
            .map(|&(x, z)| {
                let column = ColumnPos::new(x, z);
                let started = thread_cpu::used();
                let built = bench.prepare_facets(ChunkPos::new(x, 1, z), ChunkPos::new(x, 0, z), column);
                let took = thread_cpu::since(started).expect("the system tells the thread's CPU");
                assert_eq!(built, (0, 1), "facets_costs builds the column {x}, {z}");
                took
            })
            .collect();
        let pieces = format!("{} different columns, each timed by itself", samples.len());
        print_cost("a column of plants", &pieces, 1, &mut samples);

        time_chunks(&mut bench, "a chunk with a house", &in_houses);
        time_chunks(&mut bench, "a chunk without a house, road or bore", &plain);
        time_chunks(&mut bench, "a chunk over a road", &roads);
        println!(
            "herd-unfold bench [facets_costs] over a bore: {asked_over_bores} chunks of {} columns as the spots over \
             it ask them, {} further down",
            columns_over_bores.len(),
            bores.len() - asked_over_bores,
        );
        time_chunks(&mut bench, "a chunk over a tunnel's bore", &bores);
        edited.retain(|&chunk| bench.ensure_edited_chunk(chunk));
        time_chunks(&mut bench, "an edited chunk", &edited);
    }

    /// What each piece of the pass's work on faceted ground costs by itself. It judges nothing.
    fn run_facets_costs(content: &std::path::Path, kind: u8) {
        let mut empty: Vec<Duration> = (0..TIMED_TICKS).map(|_| timed(|| ()).1).collect();
        print_cost("the clock read twice", "nothing between", 1, &mut empty);
        let ((), took) = timed(|| {
            time_first_checks(content, kind);
            time_ground_and_let_down(content, kind);
            time_builds(content, kind);
        });
        println!("herd-unfold bench [facets_costs] the case itself took {:.1} s of thread CPU", took.as_secs_f64());
    }

    /// The faceted cases of the coming-out pass, on `new-ground`.
    fn run_facets() {
        let content = mork_test_support::content::compiled("new-ground");
        let shared = SharedContent::load(&content).expect("new-ground shared content loads");
        let herd_table = shared.actors().herd_table();
        let kind = (0..=u8::MAX).find(|&k| herd_table.of(k).is_some()).expect("new-ground has a herding kind");
        run_facets_most_placed(&content, kind);
        run_facets_steep(&content, kind);
        run_facets_cold_chunks(&content, kind);
        run_facets_mixed(&content, kind);
        run_facets_costs(&content, kind);
    }

    #[test]
    #[ignore = "a measurement, run by name through scripts/world.sh"]
    fn bench() {
        let base = mork_test_support::content::compiled("base");
        let shared = SharedContent::load(&base).expect("base shared content loads");
        let herd_table = shared.actors().herd_table();
        let kind = (0..=u8::MAX).find(|&k| herd_table.of(k).is_some()).expect("base content has a herding kind");
        run_quiet(&base, kind);
        run_looks_no_fold(&base, kind);
        run_fold_max(&base, kind);
        run_fold_replace(&base, kind);
        run_cold_ground(&base, kind);
        run_blocked_reads(&base, kind);
        run_pre_read_refused(&base, kind);
        run_facets();
    }
}

/// A view of 10 chunks whose near part is 4 of them, with `resident` of the view held, `meshed` of
/// it meshed and `near` of the near part meshed.
fn opening_view(resident: u32, meshed: u32, near: u32) -> MorkWorldStats {
    MorkWorldStats {
        view_distance_chunks: 10,
        view_distance_resident: resident,
        view_distance_meshed: meshed,
        near_chunks: 4,
        near_meshed: near,
        ..MorkWorldStats::default()
    }
}

#[test]
fn the_join_ends_at_held_though_the_near_part_is_not_meshed() {
    let (mut opening, mut join) = (Opening::new(), Laps::start());
    assert!(opening.step(&opening_view(1, 0, 0), &mut join).is_none());
    assert_eq!(join.step_names(), ["first_held"]);
    assert!(opening.step(&opening_view(10, 2, 2), &mut join).is_none());
    assert_eq!(join.step_names(), ["first_held", "held"], "held ends the join with the near part unmeshed");
    assert!(opening.step(&opening_view(10, 6, 4), &mut join).is_none());
    let tail = opening.step(&opening_view(10, 10, 4), &mut join).expect("every chunk is meshed");
    assert_eq!(join.step_names(), ["first_held", "held"], "the join takes no step after it ends");
    assert_eq!(tail.step_names(), ["near_meshed", "meshed"], "a near part meshed after held is the tail's");
    assert!(tail.continues(&join), "the tail starts where the join's last step ended");
}

#[test]
fn the_join_reports_the_near_part_meshed_before_held_as_its_step() {
    let (mut opening, mut join) = (Opening::new(), Laps::start());
    assert!(opening.step(&opening_view(1, 0, 0), &mut join).is_none());
    assert!(opening.step(&opening_view(5, 4, 4), &mut join).is_none());
    assert_eq!(join.step_names(), ["first_held", "near_meshed"]);
    assert!(opening.step(&opening_view(10, 6, 4), &mut join).is_none());
    assert_eq!(join.step_names(), ["first_held", "near_meshed", "held"]);
    let tail = opening.step(&opening_view(10, 10, 4), &mut join).expect("every chunk is meshed");
    assert_eq!(tail.step_names(), ["meshed"], "the near part is not reported twice");
    assert!(tail.continues(&join), "the tail starts where the join's last step ended");
}

#[test]
fn walk_floor_tracks_bookend_windows_past_build_tail_and_spikes() {
    let start = 1_000;
    let ticks = world::SUITE.walk;
    let drain = world::WALK_FLOOR_DRAIN_TICKS;
    let window = world::WALK_FLOOR_TICKS;

    // (a) Opening build-tail ticks before `start + drain` are excluded: sampling only during the
    // drain plus the closing window leaves the opening window unsampled (never a fabricated 0),
    // and a lower or higher value during the drain does not affect the opening floor.
    let mut drain_only = WalkFloor::new(start, ticks);
    for tick in start..start + drain {
        drain_only.sample(tick, 12_394);
    }
    for tick in start + ticks - window..start + ticks {
        drain_only.sample(tick, 10_000);
    }
    assert_eq!(drain_only.growth(), None, "samples only in the build-tail drain must not satisfy the opening window");

    // (a)+(b)+(c) Build-tail spike at the opening, single-tick spikes in both bookend windows, and
    // steady growth that happens in the second half (`tick > ticks / 2`).
    let mut floor = WalkFloor::new(start, ticks);
    for offset in 0..ticks {
        let tick = start + offset;
        let live = if offset < drain {
            // Build-tail spike (2394 bytes above baseline).
            12_394
        } else if offset == drain + 5 {
            // Single-tick spike inside the opening window.
            14_096
        } else if offset <= ticks / 2 + 10 {
            // Flat baseline past the midpoint so a half-split latches 10_000 for closing_floor.
            10_000
        } else if offset == ticks - 5 {
            // Single-tick spike inside the closing window.
            22_000
        } else {
            // Second-half growth of +4_000 bytes retained through the closing window.
            14_000
        };
        floor.sample(tick, live);
    }
    assert_eq!(
        floor.growth(),
        Some(4_000),
        "bookend floors must ignore the build-tail and single-tick spikes and report second-half growth"
    );

    // Unsampled closing window returns None.
    let mut opening_only = WalkFloor::new(start, ticks);
    opening_only.sample(start + drain, 10_000);
    assert_eq!(opening_only.growth(), None, "an unsampled closing window must return None");
}
