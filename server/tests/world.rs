//! The world scenarios: several scripted clients stream a held volume of the server's world, the
//! server edits it, and every client must end up holding exactly the server's chunks, clean link or
//! lossy. Agreement is judged on hashes of the voxels each client really holds, not on what it was
//! told. The bandwidth and tick figures are printed for the unit's evidence and asserted against
//! the budgets (D-CBCY4M2MH23FPM7A).

mod support;

use std::collections::HashMap;
use std::net::SocketAddr;
use std::time::{Duration, Instant};

use mork_capi::state::MorkConnState;
use mork_capi::timings::MorkTiming;
use mork_core::build::{Build, Look};
use mork_core::content::MIN_OUTBOX;
use mork_core::movement::MoveInput;
use mork_core::net::LinkConditions;
use mork_core::replica::{MorkViewDistance, MorkWorldStats, Tables};
use mork_core::session::MorkSessionSpec;
use mork_core::shared::INBOX_BUFFERS;
use mork_core::world::coords::{VOLUME, VOXEL_METRES, local_index};
use mork_core::world::store::{ChunkState, EditEvent};
use mork_core::world::{ChunkPos, VoxelPos};
use mork_server::Server;
use mork_server::stats::ServerStats;
use mork_test_support::wall::{HangGuard, Kbit, Spread, Stopwatch, Wall};
use support::{
    PeakRate, ScriptedClient, assert_tick_budget, generation_work, start_server, start_server_with, tick_busy, wait_for,
};

const CLIENTS: usize = 3;
/// The held volume: wide enough to stream a burst, small enough to keep the suite short.
const SIDE: i32 = 4;
const HEIGHT: i32 = 3;
const SPEC: MorkSessionSpec =
    MorkSessionSpec { resident_chunks: 64, spare_slots: 16, actors: 0, columns: 64, mesh_pages: 1024 };
const TICK_HZ: u32 = 30;
/// A generation thread's job, on its CPU (`generation_work`): a chunk generated and hashed for an
/// answer or loaded for the sim, or an edited chunk encoded for an answer. It runs beside the tick,
/// on a thread of its own, so the limit bounds a job's CPU apart from the tick's budget; the one
/// deadline a job has, a load's, is held by the sim (`load_overruns`, `assert_tick_budget`). The
/// release value is re-judged on the reference machine (B-34HS2RYG4D2XUCKU). The debug one is a
/// coarse empirical guard against a gross regression, not a portable guarantee, as thread CPU
/// follows the host's speed too; it stays at least three times the worst debug p99 recorded
/// (D-XZPKTZAKR3B25SHE). Judged on Linux; Windows counts this clock per scheduler tick
/// (D-NBONQOCRU2UWE2FN).
const GENERATION_WORK_P99_LIMIT: Duration =
    if cfg!(debug_assertions) { Duration::from_millis(100) } else { Duration::from_millis(8) };
/// A player's steady downstream budget.
const STEADY_KBIT_LIMIT: u64 = 256;
/// The burst budget (D-CBCY4M2MH23FPM7A), counted in the bytes the wire carries, headers included.
const BURST_KBIT_LIMIT: u64 = 8_000;
/// Edits one chunk takes within one tick, which the clients chain instead of fetching the chunk again.
const EDITS_IN_ONE_TICK: i32 = 3;
const SAMPLE_EVERY: Duration = Duration::from_millis(20);
/// Frames of 2 ms a burst's rate is read over: 20 ms at the least. A burst peak is judged in the
/// measured scenario; the suite prints it (D-XZPKTZAKR3B25SHE).
const PEAK_FRAMES: u32 = 10;
/// Frames of 5 ms a steady rate is read over: a second at the least, printed as a burst's is.
const STEADY_FRAMES: u32 = 200;

fn held_volume() -> Vec<ChunkPos> {
    (0..SIDE).flat_map(|x| (0..SIDE).flat_map(move |z| (0..HEIGHT).map(move |y| ChunkPos::new(x, y, z)))).collect()
}

/// A voxel of the chunk that no scenario edit touches twice in one burst.
fn voxel_in(pos: ChunkPos, salt: i32) -> VoxelPos {
    pos.voxel(local_index(usize::try_from(3 + salt).expect("a salt is small"), 5, 7))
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
        let server = start_server(TICK_HZ, link(100));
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

    /// Edits one voxel in each of the first `count` chunks of the held volume.
    fn edit_chunks(&mut self, count: usize, salt: i32) -> usize {
        let mut applied = 0;
        for pos in held_volume().into_iter().step_by(held_volume().len() / count).take(count) {
            let edit = self.server.edit(voxel_in(pos, salt), support::lamp()).expect("the edit is allowed");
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

    /// The downstream rate of the busiest connection over `STEADY_FRAMES` of nothing happening.
    fn steady(&mut self) -> Kbit {
        let (before, span) = (self.server.stats().connections, Stopwatch::start());
        for _ in 0..STEADY_FRAMES {
            for client in &mut self.clients {
                client.view();
            }
            std::thread::sleep(Duration::from_millis(5)); // wall: pace
        }
        support::busiest(&before, &self.server.stats().connections, span.wall())
    }

    /// Runs the whole script and returns what it measured, for the caller to judge.
    fn run(&mut self) -> Measured {
        self.join_and_want();
        let streamed_in = self.settle("streaming the held volume");
        let mut edits = self.edit_chunks(12, 0);
        self.settle("the first edits");
        // The same chunks again: each is now at version 1 on every client, so these edits chain.
        edits += self.edit_chunks(12, 1);
        self.settle("the second edits");
        edits += self.edit_chunk_in_one_tick(held_volume()[0], 2);
        self.settle("the edits made within one tick");
        let books: Vec<_> = self.truth.iter().map(|(&pos, &state)| (pos, state)).collect();
        let server = &self.server;
        for (held, booked) in support::read_together(&books, |&(pos, booked)| (server.chunk_state(pos), booked)) {
            assert_eq!(held, booked, "the scenario's own books and the server disagree");
        }
        let steady = self.steady();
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
        let (service, latency) = self.clients[0].worker_timings();
        println!(
            "workers: job [{}] {service}; request to done [{}] {latency}",
            MorkTiming::WorkerJob.clock(),
            MorkTiming::WorkerLatency.clock()
        );
        assert_eq!(service.count(), latency.count(), "a worker's CPU went unread on some jobs");
        Measured { edits, applied, refetches, differing, steady, streamed_in }
    }
}

struct Measured {
    edits: usize,
    applied: u64,
    refetches: u64,
    differing: u64,
    steady: Kbit,
    streamed_in: Wall,
}

impl Scenario {
    /// Judges the run, its rates printed as the figures `<name>.peak` and `<name>.steady`.
    fn finish(self, name: &str, measured: &Measured) {
        let stats = self.server.stop();
        let work_p99 = stats.generation_work.percentile(0.99);
        println!(
            "world: {} chunks x {CLIENTS} clients streamed in {}; peak {}, steady {}; \
             {}; {}; edits {} applied by clients {}, refetches {}, digests differing {}",
            held_volume().len(),
            measured.streamed_in,
            self.peak,
            measured.steady,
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
        measured.steady.report(&format!("{name}.steady"));
    }
}

#[test]
fn clients_agree_on_every_chunk_after_edits_on_a_clean_link() {
    let mut scenario = Scenario::start(|_| None);
    let measured = scenario.run();
    // Nothing was lost, so every edit is applied where it arrives and no chunk is fetched twice.
    assert_eq!(measured.applied, (measured.edits * CLIENTS) as u64);
    assert_eq!(measured.refetches, 0);
    scenario.finish("world.edits.clean", &measured);
}

#[test]
fn clients_agree_on_every_chunk_after_edits_on_a_lossy_link() {
    let mut scenario = Scenario::start(|seed| LinkConditions::new(Duration::from_millis(10), 0.2, seed));
    let measured = scenario.run();
    // A fifth of the datagrams are lost, so edits went missing, and digests found them out.
    assert!(measured.refetches > 0, "no edit was lost on a link that loses a fifth");
    assert!(measured.differing > 0, "no digest ever caught a client out");
    scenario.finish("world.edits.lossy", &measured);
}

/// A client that asks faster than the sim takes fills its input ring, and its control stream is
/// then not read until the sim has taken from the ring: it waits, it is counted, and it is served.
#[test]
fn a_client_that_asks_faster_than_the_sim_takes_waits_on_its_stream_and_is_still_served() {
    let server = start_server_with(TICK_HZ, None, |mut content| {
        content.capacity.input_ring = 1;
        (content.capacity.answers_in_flight, content.capacity.chunk_answers_in_flight) = (2, 2);
        content
    });
    let mut client = ScriptedClient::start(None);

    join_and_stream(&mut client, &server);

    let stats = server.stats();
    assert!(stats.want_pushbacks > 0, "a ring of one took a held volume's wants without ever being full");
    assert_eq!(client.view().world.wants_refused, 0);
}

/// Edits every chunk of the held volume, so that each is answered whole and so paced.
fn edit_window(server: &Server) {
    for pos in held_volume() {
        server.edit(voxel_in(pos, 0), support::lamp()).expect("the edit is allowed");
    }
}

/// An answer that takes longer than a tick to pace must not stop a pushed-back client's answers
/// from leaving: the sim takes more wants only as slots come back, and they come back by delivery.
#[test]
fn a_pushed_back_client_is_served_when_one_answer_takes_longer_than_a_tick_to_pace() {
    let server = start_server_with(TICK_HZ, None, |mut content| {
        content.capacity.input_ring = 2;
        (content.capacity.answers_in_flight, content.capacity.chunk_answers_in_flight) = (2, 2);
        content.world.stream_kbit_per_s = 300;
        content
    });
    edit_window(&server);
    let mut client = ScriptedClient::start(None);

    join_and_stream(&mut client, &server);

    assert!(server.stats().want_pushbacks > 0, "the ring never filled, so nothing was tested");
    assert_eq!(client.view().world.wants_refused, 0);
}

/// Answers that carry blocks wait for a chunk buffer while the others go on without one: a
/// held volume of edited chunks is still served whole through a single buffer.
#[test]
fn edited_chunks_are_served_through_fewer_buffers_than_answers() {
    let server = start_server_with(TICK_HZ, None, |mut content| {
        content.capacity.chunk_answers_in_flight = 1;
        content
    });
    edit_window(&server);
    let mut client = ScriptedClient::start(None);

    join_and_stream(&mut client, &server);

    assert_eq!(client.view().world.wants_refused, 0);
}

/// A client that leaves while its asks wait in a full ring, and its answers wait on a slow wire,
/// gives its seat up all the same.
#[test]
fn a_client_that_leaves_while_pushed_back_frees_its_seat() {
    let server = start_server_with(TICK_HZ, None, |mut content| {
        content.capacity.players = 1;
        content.capacity.input_ring = 1;
        (content.capacity.answers_in_flight, content.capacity.chunk_answers_in_flight) = (1, 1);
        content.world.stream_kbit_per_s = 50;
        content
    });
    edit_window(&server);
    let mut leaves = ScriptedClient::start(None);
    leaves.enter(server.local_addr());
    leaves.begin_world(&SPEC);
    for pos in held_volume() {
        leaves.want(pos);
    }
    leaves.pump_until("the ring to fill", |_| server.stats().want_pushbacks > 0);

    leaves.disconnect();
    leaves.pump_until("the session to close", |view| view.state == MorkConnState::Closed);
    wait_for("the seat to be free", || server.stats(), |stats| stats.seats_taken == 0);
    let mut takes_over = ScriptedClient::start(None);
    takes_over.enter(server.local_addr());
}

/// A client whose chunk asks are pushed back, its control stream unread while the sim's one answer
/// slot crawls down a slow wire, still has its inputs taken in time, and a build among them
/// applies: they come on a stream of their own.
#[test]
fn a_pushed_back_client_s_inputs_arrive_in_time_and_its_builds_apply() {
    const TICKS: u64 = 30;
    let server = start_server_with(TICK_HZ, None, |mut content| {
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
}

/// A client whose outbox is full misses the datagrams of that tick, counted; the digests then
/// show it what it missed, and it holds the server's chunk all the same.
#[test]
fn a_full_outbox_drops_datagrams_and_the_digests_make_the_client_whole() {
    const EDITS_TOGETHER: usize = 6;
    let server = start_server_with(TICK_HZ, None, |mut content| {
        // A tick sends its tick, its actors and its digests; the edits made in it are the rest of the room.
        content.capacity.outbox = MIN_OUTBOX;
        content
    });
    let mut client = ScriptedClient::start(None);
    join_and_stream(&mut client, &server);
    let pos = held_volume()[0];
    let guard = HangGuard::start();
    let mut next = 0;
    while server.stats().datagrams_dropped == 0 {
        guard.check("an edit to be dropped from the smallest outbox");
        let voxels = (next..next + EDITS_TOGETHER)
            // Each a voxel not yet a lamp: an edit that changes nothing sends nothing, and the
            // chunk has room for a chunk's volume of them.
            .map(|at| pos.voxel(at % VOLUME));
        edit_together(&server, voxels);
        next += EDITS_TOGETHER;
    }
    let truth = server.chunk_state(pos);
    let guard = HangGuard::start();
    loop {
        guard.check("the client to hold what the server holds");
        client.view();
        if client.held(pos) == Some((truth, truth.hash)) {
            break;
        }
        std::thread::sleep(Duration::from_millis(2)); // wall: pace
    }
}

/// Leaving while the reader waits for a buffer of the inbox must not lose that buffer: each visit
/// ends like that, one more than the inbox has buffers, and a last one must still stream in whole.
#[test]
fn leaving_while_answers_wait_for_inbox_buffers_leaks_none() {
    let server = start_server(TICK_HZ, None);
    let chunks: Vec<ChunkPos> = held_volume().into_iter().take(INBOX_BUFFERS + 4).collect();
    for pos in &chunks {
        server.edit(voxel_in(*pos, 0), support::lamp()).expect("the edit is allowed");
    }
    let mut client = ScriptedClient::start(None);
    let visit = |client: &mut ScriptedClient| {
        client.enter(server.local_addr());
        client.begin_world(&SPEC);
        for pos in &chunks {
            client.want(*pos);
        }
    };
    for _ in 0..=INBOX_BUFFERS {
        let waited = client.parks_waited();
        visit(&mut client);
        // Unpumped, the answers fill the inbox, and the reader waits for a buffer to be freed.
        wait_for("an answer to wait for an inbox buffer", || client.parks_waited(), |&now| now > waited);
        client.disconnect();
        // Closed comes once the reader has ended, so the next visit's count moves by its own alone.
        client.pump_until("the session to close", |view| view.state == MorkConnState::Closed);
        client.end_world();
    }
    visit(&mut client);
    client.pump_until("every chunk", |view| view.world.chunks_resident as usize == chunks.len());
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
        content.world.stream_kbit_per_s = u32::try_from(STREAM_KBIT).expect("a small rate");
        content
    });
    // Only edited chunks are answered whole: enough of them that the bound is most of a second at
    // the least, far more than an unpaced stream of them takes on loopback.
    let chunks = held_volume();
    for pos in &chunks {
        server.edit(voxel_in(*pos, 0), support::lamp()).expect("the edit is allowed");
    }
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
        assert_eq!(content.world.max_subscriptions() as usize, LIMIT);
        content
    });
    let mut greedy = ScriptedClient::start(None);
    let mut modest = ScriptedClient::start(None);
    for client in [&mut greedy, &mut modest] {
        client.enter(server.local_addr());
        client.begin_world(&SPEC);
    }
    let chunks = held_volume();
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
}

/// The voxel an edit of a pass makes: a chunk of the pass's own for each, or a row of voxels that
/// share chunks.
type PassVoxel = fn(i32) -> VoxelPos;

const EDIT_HEIGHT: i32 = 36;
/// Far from every other scenario's chunks, so that each is untouched until a pass edits it.
const FRESH_Z: i32 = 4096;

fn in_a_fresh_chunk(n: i32) -> VoxelPos {
    VoxelPos::new(n << 4, EDIT_HEIGHT, FRESH_Z)
}

fn in_a_row(n: i32) -> VoxelPos {
    VoxelPos::new(n, EDIT_HEIGHT, 0)
}

/// What one edit costs the tick, with no client following: the edits of a pass fill the ticks the
/// desk takes them in and nothing else does, so the sim thread's CPU on those ticks above an idle
/// tick's, spread over the edits, is the edit's own cost. It must fit the tick's budget shared
/// among the requests a tick takes, which is how the cap is sized: an edit of a chunk never edited
/// has the chunk generated first, and that is the worst of them.
///
/// The release build `scripts/world.sh` runs holds an edit to that share. A debug build is held to
/// a coarse empirical guard against a gross regression, not a portable guarantee, as thread CPU
/// follows the host's speed too: the share of the period, or three times the worst debug mean
/// D-RST3TMLDWCF77PJZ records (D-XZPKTZAKR3B25SHE), whichever is more.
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
    /// Three times D-RST3TMLDWCF77PJZ's worst debug mean of an edit, 0.52 ms.
    const DEBUG_EDIT_LIMIT: Duration = Duration::from_micros(1_560);
    let rock = support::rock();
    let passes: [(&str, PassVoxel, u16); 4] = [
        ("a fresh chunk each", in_a_fresh_chunk, rock),
        ("first placing in a row", in_a_row, rock),
        ("taking away", in_a_row, AIR),
        ("placing again", in_a_row, rock),
    ];
    let share = support::tick_p99_limit(TICK_HZ) / support::desk_requests_per_tick();
    let limit = if cfg!(debug_assertions) { share.max(DEBUG_EDIT_LIMIT) } else { share };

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
    server.stop();
}

/// The worst tick the desk allows: as many edits as it takes, each to a chunk never edited, made
/// together so that they share ticks.
#[test]
fn a_tick_full_of_edits_to_fresh_chunks_holds_the_budget() {
    const ROUNDS: i32 = 12;
    let rock = support::rock();
    let at_once = i32::try_from(support::desk_requests_per_tick()).expect("a small cap");
    let server = start_server(TICK_HZ, None);
    for round in 0..ROUNDS {
        support::fill(&server, &(0..at_once).map(|n| in_a_fresh_chunk(round * at_once + n)).collect::<Vec<_>>(), rock);
    }
    let stats = server.stop();
    println!("edit cost: fresh chunks {at_once} at once: {}; {} missed ticks", tick_busy(&stats), stats.missed_ticks);
    assert_tick_budget(&stats, TICK_HZ);
}

/// The skylight: a roof above what a client follows, which no chunk of it is ever sent for, darkens
/// the client's terrain, and taking it away lights the terrain again, by the server's summaries
/// and deltas of the column heights alone.
mod roof {
    use mork_core::world::ColumnPos;
    use mork_core::world::block::AIR;
    use mork_core::world::sky::UNTOUCHED;

    use super::*;

    /// The chunks the client follows: three columns a side at the surface, a chunk above and below.
    const RADIUS: i32 = 1;
    const SPEC: MorkSessionSpec =
        MorkSessionSpec { resident_chunks: 27, spare_slots: 8, actors: 0, columns: 25, mesh_pages: 1024 };
    /// The roof's height: in the chunk above the followed ones.
    const ROOF_Y: i32 = 36;
    /// How far the roof reaches past the followed columns, so that the light that floods in from its
    /// edge is mostly spent before it reaches them.
    const ROOF_REACH: i32 = 8;
    /// The roof's edge, in voxels.
    const ROOF_EDGE: i32 = 2 * (16 * RADIUS + ROOF_REACH) + 16;
    const FRAME: Duration = Duration::from_millis(5);

    fn followed() -> impl Iterator<Item = ChunkPos> {
        let span = -RADIUS..=RADIUS;
        span.clone().flat_map(move |x| {
            let span = span.clone();
            span.clone().flat_map(move |y| span.clone().map(move |z| ChunkPos::new(x, y, z)))
        })
    }

    /// The columns the followed chunks are lit from: theirs and the ring around them.
    fn lit_from() -> impl Iterator<Item = ColumnPos> {
        let span = -RADIUS - 1..=RADIUS + 1;
        span.clone().flat_map(move |x| span.clone().map(move |z| ColumnPos::new(x, z)))
    }

    /// Sets the roof's layer to `block`, as many voxels a tick as the server's laying desk takes.
    fn lay_roof(server: &Server, block: u16) {
        let (first, last) = (-16 * RADIUS - ROOF_REACH, 16 * RADIUS + 15 + ROOF_REACH);
        let voxels: Vec<VoxelPos> =
            (first..=last).flat_map(|x| (first..=last).map(move |z| VoxelPos::new(x, ROOF_Y, z))).collect();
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

    fn scenario(link: Option<LinkConditions>) {
        let server = start_server_with(TICK_HZ, link, support::laying_desk);
        let mut client = ScriptedClient::start(link);
        client.enter(server.local_addr());
        client.begin_world(&SPEC);
        for pos in followed() {
            client.want(pos);
        }
        let (open, _) = settled_light(&mut client, &server, "the open sky", &Stopwatch::start(), None);
        assert!(open > 0, "the surface is lit by the sky");

        let sent = |server: &Server| server.stats().connections[0].sent_bytes;
        let (before, started) = (sent(&server), Stopwatch::start());
        lay_roof(&server, support::rock());
        let edited = started.wall();
        let (roofed, took) = settled_light(&mut client, &server, "the roofed sky", &started, None);
        let roof_bytes = sent(&server) - before;
        assert!(roofed < open, "the roof darkens the surface");
        assert!(
            client.column_state(ColumnPos::new(0, 0)).is_some_and(|state| state != UNTOUCHED),
            "the client holds the changed heights"
        );
        assert!(client.mesh_version(ChunkPos::new(0, 2, 0)).is_none(), "no chunk of the roof is held");

        // The roof stands: its columns' digests are all the server says of it now.
        let (steady_before, span) = (server.stats().connections, Stopwatch::start());
        for _ in 0..STEADY_FRAMES {
            client.view();
            std::thread::sleep(FRAME); // wall: pace
        }
        let steady = support::busiest(&steady_before, &server.stats().connections, span.wall());

        // Taking the roof away lights the surface as it was.
        lay_roof(&server, AIR);
        settled_light(&mut client, &server, "the sky open again", &Stopwatch::start(), Some(open));

        // What one edit costs the client's workers: the column's tops found anew and the chunks
        // its light reaches meshed again.
        let jobs = |client: &mut ScriptedClient| (client.column_timing(), client.mesh_timing());
        let (columns_before, meshes_before) = jobs(&mut client);
        server.edit(VoxelPos::new(0, ROOF_Y, 0), support::rock()).expect("the edit is allowed");
        settled_light(&mut client, &server, "one voxel of roof", &Stopwatch::start(), None);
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
        let stats = server.stop();
        let roof_rate = Kbit::of(roof_bytes, took);
        println!(
            "roof: {} edits; the roof streamed at {roof_rate}; {}; {} missed ticks",
            stats.edits_applied,
            tick_busy(&stats),
            stats.missed_ticks
        );
        let name = if link.is_none() { "world.roof.clean" } else { "world.roof.lossy" };
        roof_rate.report(&format!("{name}.burst"));
        steady.report(&format!("{name}.steady"));
        assert_tick_budget(&stats, TICK_HZ);
        if link.is_none() {
            // A clean link loses nothing, so every edit reaches the client as its column's delta, and
            // no column is fetched again: the laying desk lays no faster than the deltas keep up.
            assert_eq!(world.column_refetches, 0, "a clean link's client fetched columns again");
            assert_eq!(
                world.column_edits_applied, stats.edits_applied,
                "a clean link's client applied a delta for every edit"
            );
        }
    }

    #[test]
    fn a_roof_above_the_interest_volume_darkens_the_client_below_it_and_removing_it_lights_it_again() {
        scenario(None);
    }

    #[test]
    fn the_roof_is_known_on_a_lossy_link_by_its_digests() {
        scenario(LinkConditions::new(Duration::from_millis(10), 0.2, 7));
    }
}

/// Each player walks straight on, its own way round the compass, so that they leave one another
/// behind and each walks into ground that no one has held.
fn walk_for(span: Duration, players: &mut [ScriptedClient]) {
    let until = Instant::now() + span;
    let way = u16::try_from(65536 / players.len()).expect("a turn is shared among a few");
    while Instant::now() < until {
        for (n, player) in players.iter_mut().enumerate() {
            let yaw = way * u16::try_from(n).expect("a few players");
            // Jumping, so that the hills of the terrain do not stop a walker for the run.
            player.walk_once_a_tick(MoveInput { forward: 127, strafe: 0, yaw, pitch: 0, jump: true });
        }
        std::thread::sleep(Duration::from_millis(2)); // wall: pace
    }
}

#[test]
fn eight_walking_players_hold_the_tick_budget_and_the_steady_rate() {
    const PLAYERS: usize = 8;
    const WALKING: Duration = Duration::from_secs(10);
    /// Far enough, on average, to have crossed several chunks into ground that was not held; a
    /// wall of the terrain stops some of them short.
    const LEAST_MEAN_WALKED_METRES: f32 = 12.0;
    let server = start_server(TICK_HZ, None);
    let mut players: Vec<ScriptedClient> = (0..PLAYERS).map(|_| ScriptedClient::start(None)).collect();
    for player in &mut players {
        player.enter(server.local_addr());
    }
    for player in &mut players {
        player.stepping();
    }

    // Joining stalls every player while the ground around it comes in; the walk's stalled steps are
    // judged on what it asks of the sim beyond that. The tick budget holds the joins' loads, as the
    // walk's, to none waited for.
    wait_for("the ground around every player to be held", || server.stats().residency_settled, |settled| *settled);
    let start: Vec<_> = players.iter_mut().map(|player| player.player().position).collect();
    let before = server.stats();
    walk_for(WALKING, &mut players);
    let after = server.stats();
    let steady = before
        .connections
        .iter()
        .zip(&after.connections)
        .map(|(before, after)| after.sent_kbit_per_s_since(before))
        .max()
        .unwrap_or(0);
    let stalled_walking = after.steps_stalled - before.steps_stalled;
    let overruns_walking = after.load_overruns - before.load_overruns;
    let walked: Vec<f32> = players
        .iter_mut()
        .zip(&start)
        .map(|(player, start)| {
            let [x, _, z] = start.to(&player.player().position);
            x.hypot(z)
        })
        .collect();

    #[allow(clippy::cast_precision_loss)] // a handful of players
    let mean_walked = walked.iter().sum::<f32>() / PLAYERS as f32;
    let stats = server.stop();
    println!(
        "walk: {PLAYERS} players walking for {WALKING:?}, {:.0} m on average; steady {steady} kbit/s to the busiest; \
         {}; {}; inputs late {}, refused {}; of {} player ticks walking, \
         {stalled_walking} stalled for chunks (joining stalled {}), {overruns_walking} loads waited for",
        mean_walked,
        tick_busy(&stats),
        generation_work(&stats),
        stats.inputs_late,
        stats.inputs_refused,
        PLAYERS as u64 * WALKING.as_secs() * u64::from(TICK_HZ),
        before.steps_stalled
    );
    assert!(mean_walked >= LEAST_MEAN_WALKED_METRES, "they walked {walked:?} m");
    assert_tick_budget(&stats, TICK_HZ);
    assert!(steady <= STEADY_KBIT_LIMIT, "walking costs {steady} kbit/s to a player");
    assert!(steady > 0, "nothing was sent to the players");
    assert_eq!(stats.inputs_refused, 0);
    assert_eq!(stalled_walking, 0, "the loads the content allows keep ahead of walkers who diverge");
}

/// Eight players open their view distances at once, each asking for more chunks and columns than
/// the answers it may have in flight: the ticks that dispatch the answers of all eight keep the
/// rate and the budget. The budget is judged on the sim thread's CPU, as the eight clients mesh in
/// this process on every core, which the wall clock would count against the sim (L-2F3F3OPZ7SQ2PKS6).
#[test]
fn eight_players_opening_their_view_distances_at_once_keep_the_tick_rate() {
    const PLAYERS: usize = 8;
    // The client's view distance's levels and kept ring over a view distance short enough for eight
    // clients in one process, which still asks for several times the answers each may have in
    // flight.
    let (spec, start, view_distance) = support::client_view_distance_with(|client| {
        (client.world.view_distance.horizontal_m, client.world.view_distance.vertical_m) = (40, 24);
    });
    let server = start_server(TICK_HZ, None);
    let mut players: Vec<ScriptedClient> = (0..PLAYERS).map(|_| ScriptedClient::start(None)).collect();
    for player in &mut players {
        player.enter(server.local_addr());
        player.begin_world(&spec);
    }
    let took = open_together(&mut players, start, view_distance);
    let view_distance_chunks = players[0].view().world.view_distance_chunks;
    let stats = server.stop();
    println!(
        "joins: {PLAYERS} view distances of {view_distance_chunks} chunks opened at once, all drawn {took:.2?} after; {}; \
         answers dropped {}",
        tick_busy(&stats),
        stats.answers_dropped
    );
    assert_tick_budget(&stats, TICK_HZ);
}

/// Opens the players' view distances at once, each from `start`, and pumps them all until every one
/// is drawn: says how long that took.
fn open_together(players: &mut [ScriptedClient], start: ChunkPos, view_distance: MorkViewDistance) -> Wall {
    let mut guard = HangGuard::start();
    for player in &mut *players {
        player.look_from(start, view_distance);
    }
    let mut opened = vec![false; players.len()];
    loop {
        for (player, opened) in players.iter_mut().zip(&mut opened) {
            let world = player.view().world;
            *opened |= world.view_distance_chunks > 0 && is_drawn(&world);
        }
        let count = opened.iter().filter(|&&opened| opened).count();
        if count == players.len() {
            return guard.wall();
        }
        guard.saw((count as u64, players.len() as u64));
        guard.check("the view distances to open");
        std::thread::sleep(Duration::from_millis(1)); // wall: pace
    }
}

/// Enters the server at `address` as `joining`, opens the client's view distance and pumps it, and
/// `idle`, until the view distance is drawn: says how long that took from the start of the join.
fn join_and_open(address: SocketAddr, joining: &mut ScriptedClient, idle: &mut [ScriptedClient]) -> Wall {
    let (spec, start, view_distance) = support::client_view_distance();
    let mut guard = HangGuard::start();
    joining.enter(address);
    joining.begin_world(&spec);
    joining.look_from(start, view_distance);
    loop {
        let world = joining.view().world;
        if world.view_distance_chunks > 0 && is_drawn(&world) {
            return guard.wall();
        }
        guard.saw(drawn(&world));
        guard.check("the view distance to open");
        for player in &mut *idle {
            player.view();
        }
        std::thread::sleep(Duration::from_millis(1)); // wall: pace
    }
}

/// A player who joins a server where seven players are seated, their view distances open and drawn,
/// opens the client's view distance with no tick missed, its ticks within the budget. The seven hold
/// a smaller view, 40 m by 24 m, opened together; the joiner opens the client's default. How long
/// the joiner takes is reported, for a run to compare with a lone client opening the same default,
/// which the view distance walked reports as drawn after it was asked for (the join's handshake, a
/// few ticks, aside): the answers a tick may start are shared among the clients that want them, not
/// among those that have a seat (D-GMUQHCL2EVCVVUDV), so the two should be alike. They are not held
/// to a ratio, since the seven still mesh and pump in this process, and the lone figure is not
/// measured again here, as a second view distance drawn would double the test's time. The budget is
/// judged over the whole run, the seven opening theirs included, which the eight opening at once
/// hold on their own.
#[test]
fn a_join_among_seven_idle_players_misses_no_tick() {
    let server = start_server(TICK_HZ, None);
    let (spec, start, view_distance) = support::client_view_distance_with(|client| {
        (client.world.view_distance.horizontal_m, client.world.view_distance.vertical_m) = (40, 24);
    });
    let mut idle: Vec<ScriptedClient> = (0..7).map(|_| ScriptedClient::start(None)).collect();
    for player in &mut idle {
        player.enter(server.local_addr());
        player.begin_world(&spec);
    }
    open_together(&mut idle, start, view_distance);
    let ticks_before = server.stats().ticks;
    let among = join_and_open(server.local_addr(), &mut ScriptedClient::start(None), &mut idle);
    let stats = server.stop();
    println!(
        "join among idle: the view distance drawn {among:.2?} after a join among seven idle players began, over {} \
         ticks; {}",
        stats.ticks - ticks_before,
        tick_busy(&stats)
    );
    assert_tick_budget(&stats, TICK_HZ);
}

/// The players trial's rung (slice/limits): `MORK_TRIAL_PLAYERS` players seated, all but the last
/// walking one shared circle, jumping, so that each sees all the others, which is the worst case
/// for replication and what grows with the count. The terrain stops some walkers short of their
/// places, where they go on jumping; the window fails the test unless every player stays within
/// the others' interest all the same. The last joins among the others as a player opening the
/// client's view distance (`join_and_open`), then stands at the circle's centre, its view held
/// still, so that its stream adds nothing the count does not. The window opens once that view is
/// drawn again and the ground around every player held, and is read as the difference of the
/// server's counters around it and judged on what the world scenarios judge:
/// the sim thread's CPU on a tick and the steady send rate to the busiest player. The wall-time
/// counters, ticks missed and loads waited for, are what a loaded host breaks (B-LCRKFUSRH743OFQ5),
/// so a rung that breaks on them alone is host-bound. The verdict is the run's to print, not the
/// test's to fail: a rung that breaks is a figure, and the test fails only on what makes the
/// figures wrong. One rung a process, run by name through `scripts/world.sh`.
#[test]
#[ignore = "a trial's rung, run by name with MORK_TRIAL_PLAYERS (scripts/world.sh)"]
fn players_limit() {
    /// The longest the players are given to walk to the circle from where they were seated.
    const GATHER_LIMIT: Duration = Duration::from_secs(30);
    /// The window, as long as a drawn trial's (content/sets/trial.libsonnet).
    const WINDOW: Duration = Duration::from_secs(20);
    let players: u32 = std::env::var("MORK_TRIAL_PLAYERS")
        .expect("MORK_TRIAL_PLAYERS names the rung's players")
        .parse()
        .expect("MORK_TRIAL_PLAYERS is a count");
    let (server, mut seated, mut viewer, joined) = players_trial::seat(players);
    let circle = players_trial::Circle::around(&mut viewer, &mut seated);
    let all = seated.len() + 1;
    let mut gathered = 0;
    while gathered < all && circle.started.elapsed() < GATHER_LIMIT {
        (gathered, _) = circle.step(&mut seated, &mut viewer);
    }
    // The viewer's view distance, moved to the centre, drawn again, and the ground around every
    // player held, before the window opens, so that no load the walk set off lands in it.
    let mut drawing = HangGuard::start();
    loop {
        let world = viewer.view().world;
        if is_drawn(&world) && server.stats().residency_settled {
            break;
        }
        drawing.saw(drawn(&world));
        drawing.check("the viewer's view distance to be drawn again at the centre, and the ground held");
        circle.step(&mut seated, &mut viewer);
    }

    // Each sees all the others only while every one stands within the others' interest, which is
    // checked on every step of the window.
    let interest_m = support::server_content().world.interest.horizontal_m;
    let (gathered, farthest_opened) = circle.step(&mut seated, &mut viewer);
    let (before, cpu_before) = (server.stats(), players_trial::process_cpu());
    let window = Instant::now();
    let (mut fewest, mut farthest) = (gathered, farthest_opened);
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
    let (busy_cpu, busy_wall) = (after.busy_cpu.since(&before.busy_cpu), after.busy_wall.since(&before.busy_wall));
    // A snapshot reads the tick count and then the histograms, so a tick between the two reads, at
    // either end of the window, puts them one apart.
    assert!(
        busy_cpu.count().abs_diff(ticks) <= 1,
        "the sim thread's CPU went unread on some of the window's {ticks} ticks: {busy_cpu}"
    );
    assert_eq!(after.connections.len(), all, "a player left during the window");
    let steady = before
        .connections
        .iter()
        .zip(&after.connections)
        .map(|(before, after)| after.sent_kbit_per_s_since(before))
        .max()
        .unwrap_or(0);
    let (missed, overruns) = (after.missed_ticks - before.missed_ticks, after.load_overruns - before.load_overruns);
    let cpu = match (cpu_before, cpu_after) {
        (Some(before), Some(after)) => format!("{} ms", after.saturating_sub(before).as_millis()),
        _ => "unknown".to_owned(),
    };
    println!(
        "players: {players} seated, {gathered} of {all} at their places when the window opened and {fewest} at \
         the fewest in it, the farthest {farthest:.0} m from the centre; the last joiner's view distance drawn \
         {joined:.2?} after its join began; window {WINDOW:?} of {ticks} ticks: tick busy [{}] {busy_cpu}, [{}] {busy_wall}; lateness {}; steady {steady} kbit/s to the \
         busiest; {missed} ticks missed, {overruns} loads waited for; inputs late {}, refused {}; the process's CPU \
         {cpu}, of which the sim thread's ticks {} ms and the rest the scripted clients' and the server's other \
         threads",
        mork_core::thread_cpu::CLOCK,
        mork_core::clock::WALL,
        after.lateness.since(&before.lateness),
        after.inputs_late - before.inputs_late,
        after.inputs_refused - before.inputs_refused,
        busy_cpu.total().as_millis(),
    );
    println!("trial: {}", players_trial::verdict(busy_cpu.percentile(0.99), steady, missed, overruns));
}

/// What the players trial's rung is made of besides its steps.
mod players_trial {
    use super::*;
    use mork_core::actors::position::MorkPosition;
    use mork_core::content::MAX_PLAYERS;

    /// The circle's radius, well inside the server's interest, so every walker sees every other.
    const RADIUS_M: f32 = 24.0;
    /// How fast each walker's place goes round the circle, below the walk's speed so it keeps up.
    const ROUND_M_PER_S: f32 = 3.0;
    /// Near enough to its place on the circle, or to the centre, to count as there.
    const THERE_M: f32 = 6.0;
    /// Seated a metre apart, so that even the most a server seats stand within one another's
    /// interest from the start, and the walk to the circle is short.
    const SPAWN_SPACING_VOXELS: i32 = 2;

    /// A server with seats for `players`, all but the last seated and standing, and the last joined
    /// among them with the client's view distance open: the server, the seated, the last, and how
    /// long its view distance took to be drawn from the start of its join.
    pub fn seat(players: u32) -> (Server, Vec<ScriptedClient>, ScriptedClient, Wall) {
        assert!(
            (1..=MAX_PLAYERS).contains(&players),
            "MORK_TRIAL_PLAYERS is {players}, outside the seats a server holds, 1..={MAX_PLAYERS}"
        );
        let server = start_server_with(TICK_HZ, None, |mut content| {
            let more = players.saturating_sub(content.capacity.players);
            content.capacity.players += more;
            content.capacity.pending_joins = content.capacity.pending_joins.max(players);
            content.capacity.actors += more;
            content.capacity.characters = content.capacity.characters.max(players);
            content.players.spawn_spacing_voxels = SPAWN_SPACING_VOXELS;
            content
        });
        let mut seated: Vec<ScriptedClient> = (1..players).map(|_| ScriptedClient::start(None)).collect();
        for player in &mut seated {
            player.enter(server.local_addr());
        }
        for player in &mut seated {
            player.stepping();
        }
        let mut viewer = ScriptedClient::start(None);
        let joined = join_and_open(server.local_addr(), &mut viewer, &mut seated);
        wait_for("the ground around every player to be held", || server.stats().residency_settled, |settled| *settled);
        (server, seated, viewer, joined)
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
        MoveInput { forward, strafe: 0, yaw, pitch: 0, jump }
    }

    /// The rung's verdict on the window's tick p99, its steady rate to the busiest player, and its
    /// wall-time counters: what broke and by how much, else host-bound, else holds.
    pub fn verdict(tick_p99: Duration, steady_kbit: u64, missed_ticks: u64, load_overruns: u64) -> String {
        let limit = support::tick_p99_limit(TICK_HZ);
        let mut broke = Vec::new();
        if tick_p99 > limit {
            broke.push(format!("tick.p99 {tick_p99:?} over {limit:?}"));
        }
        if steady_kbit > STEADY_KBIT_LIMIT {
            broke.push(format!("steady {steady_kbit} kbit/s over {STEADY_KBIT_LIMIT}"));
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
        let over = support::tick_p99_limit(TICK_HZ) + Duration::from_millis(1);
        assert_eq!(verdict(Duration::ZERO, 0, 0, 0), "holds");
        assert!(verdict(over, 0, 3, 0).starts_with("breaks tick.p99"));
        assert!(verdict(Duration::ZERO, STEADY_KBIT_LIMIT + 1, 0, 0).starts_with("breaks steady"));
        assert_eq!(verdict(Duration::ZERO, 0, 2, 1), "host-bound missed_ticks 2, load_overruns 1");
    }
}

/// An edit reaches the drawn terrain: the server edits a chunk a client holds and draws, and the
/// client's workers light and mesh it again, counted in frames from the frame the edit arrives on,
/// so the link's latency is not in it.
mod drawn {
    use super::*;

    /// The chunk at the surface where the content's visit starts, and every chunk around it.
    const CENTRE: ChunkPos = ChunkPos::new(0, 0, 0);
    const RADIUS: i32 = 1;
    const SPEC: MorkSessionSpec =
        MorkSessionSpec { resident_chunks: 27, spare_slots: 8, actors: 0, columns: 25, mesh_pages: 1024 };
    /// The frames an edit may take to be drawn once it arrives. The pump that applies it lists the
    /// chunk and its 26 neighbours, whose light it may change, and the two workers mesh all of them
    /// over the next frames; three are taken, and the bound keeps a frame to spare. A frame is wall
    /// time, which the workers keep only on a machine they have to themselves, so the bound is held
    /// in the release build that `scripts/world.sh` runs on the reference machine, and a debug build
    /// is held only to drawing the edit.
    const REMESH_FRAMES_LIMIT: Option<u32> = if cfg!(debug_assertions) { None } else { Some(4) };
    /// Frames before the meshes are counted as stuck.
    const SETTLE_FRAMES: u32 = 600;

    fn held_volume() -> impl Iterator<Item = ChunkPos> {
        let span = -RADIUS..=RADIUS;
        span.clone().flat_map(move |dx| {
            let span = span.clone();
            span.clone().flat_map(move |dy| {
                span.clone().map(move |dz| ChunkPos::new(CENTRE.x + dx, CENTRE.y + dy, CENTRE.z + dz))
            })
        })
    }

    #[test]
    fn an_edit_is_drawn_within_a_few_frames_of_its_arrival() {
        let server = start_server(TICK_HZ, None);
        let mut client = ScriptedClient::start(None);
        client.enter(server.local_addr());
        client.begin_world(&SPEC);
        for pos in held_volume() {
            client.want(pos);
        }
        client.frames_until(FRAME, SETTLE_FRAMES, |client| held_volume().all(|pos| client.mesh_version(pos).is_some()));
        assert!(client.live_pages() > 0, "the surface has faces to draw");

        let at = VoxelPos::new(CENTRE.x * 16 + 5, CENTRE.y * 16 + 5, CENTRE.z * 16 + 5);
        let edit = server.edit(at, support::lamp()).expect("the edit is allowed").expect("the voxel was not a lamp");
        client.frames_until(FRAME, SETTLE_FRAMES, |client| {
            client.held(CENTRE).is_some_and(|(state, _)| state.version >= edit.version)
        });
        let frames = client.frames_until(FRAME, REMESH_FRAMES_LIMIT.unwrap_or(SETTLE_FRAMES), |client| {
            client.mesh_version(CENTRE).is_some_and(|version| version >= edit.version)
        });
        println!(
            "drawn: the edit was drawn {frames} frames after it arrived, held to {REMESH_FRAMES_LIMIT:?}; mesh jobs [{}] {}",
            MorkTiming::MeshJob.clock(),
            client.mesh_timing()
        );
    }
}

/// A frame of the client at 60 Hz: one pump each.
const FRAME: Duration = Duration::from_micros(16_667);
/// How far the client's view distance is walked, in chunks, and the frames each chunk of the way
/// takes: a chunk in half a second is some three times as fast as a player walks, so that play asks
/// less of the stream and the workers than this does.
const WALKED_CHUNKS: i32 = 6;
const FRAMES_PER_CHUNK: u32 = 30;
/// No system of the main thread takes more of its CPU in a frame (D-CBCY4M2MH23FPM7A), which the
/// pump, timed on that CPU (`MorkTiming::Pump`), is held to here whole in the release build
/// `scripts/world.sh` runs. A debug build has no limit: what a pump does follows when the workers'
/// completions fall, which the host's scheduling decides (D-XZPKTZAKR3B25SHE). Judged on Linux;
/// Windows counts this clock per scheduler tick (D-NBONQOCRU2UWE2FN).
const PUMP_P99_LIMIT: Option<Duration> = if cfg!(debug_assertions) { None } else { Some(Duration::from_millis(3)) };

/// The client's view distance, walked in a straight line: the chunks of each step arrive
/// while the client draws, the pump that takes them stays within a system's share of the frame,
/// the stream within its burst and the server's tick within its budget. `scripts/world.sh` runs it
/// on the base set, where the budgets are measured.
#[test]
fn the_client_view_distance_walked_in_a_straight_line_holds_the_budgets() {
    let (spec, start, view_distance) = support::client_view_distance();
    let server = start_server(TICK_HZ, None);
    let mut client = ScriptedClient::start(None);
    client.enter(server.local_addr());
    client.stepping();
    client.begin_world(&spec);
    client.look_from(start, view_distance);
    client.take_input_latency();
    let (near, filled) = fill_view_distance(&mut client);
    let first = client.view().world;
    let fill = (client.pump_timing(), tick_busy(&server.stats()), Spread::of(client.take_input_latency()));

    let mut peak_kbit = 0;
    let mut last = (Instant::now(), server.stats().connections);
    let mut missing_at_step = Vec::new();
    let (mut most_pages, mut looks) = (first.pages_live, Vec::new());
    let mut frame = |client: &mut ScriptedClient| {
        client.walk_once_a_tick(MoveInput::default());
        let world = client.view().world;
        most_pages = most_pages.max(world.pages_live);
        if last.0.elapsed() >= SAMPLE_EVERY {
            let now = server.stats().connections;
            for (before, after) in last.1.iter().zip(&now) {
                peak_kbit = peak_kbit.max(after.sent_kbit_per_s_since(before));
            }
            last = (Instant::now(), now);
        }
        std::thread::sleep(FRAME); // wall: pace
        world
    };
    let mut walk = HangGuard::start();
    for step in 1..=WALKED_CHUNKS {
        // Saying where it looks from is a system of the client's frame too. It looks at no chunk,
        // which the replica's own tests show, so it is reported here rather than held to a p99
        // that six samples cannot show.
        let looking = Stopwatch::start();
        client.look_from(ChunkPos::new(start.x + step, start.y, start.z), view_distance);
        looks.push(looking.wall());
        let mut world = first;
        for _ in 0..FRAMES_PER_CHUNK {
            world = frame(&mut client);
        }
        missing_at_step.push(world.view_distance_chunks - world.view_distance_meshed);
    }
    let mut frames_behind = 0_u32;
    loop {
        let world = frame(&mut client);
        if is_drawn(&world) {
            break;
        }
        frames_behind += 1;
        walk.saw(drawn(&world));
        walk.check("the view distance to arrive after the walk");
    }

    let (world, workers, pumps) = {
        let view = client.view();
        (view.world, view.workers, view.pumps)
    };
    let (pump, mesh, column) = (client.pump_timing(), client.mesh_timing(), client.column_timing());
    let walking = Spread::of(client.take_input_latency());
    let looks = Spread::of(looks);
    let stats = server.stop();
    let (pump_clock, mesh_clock, column_clock) =
        (MorkTiming::Pump.clock(), MorkTiming::MeshJob.clock(), MorkTiming::ColumnJob.clock());
    println!(
        "walk: a view distance of {} chunks ({} bytes of session, {} of them the replica's tables, for {spec:?}) drawn {filled} after it was asked for, \
         its {} near chunks {near} after (pump [{pump_clock}] {}; {}; inputs applied after {}); then walked {WALKED_CHUNKS} chunks at \
         {FRAMES_PER_CHUNK} frames each: chunks of the view distance not drawn when each step ended {missing_at_step:?}, all drawn \
         {frames_behind} frames after the last; {} chunks let go, {} wanted and {} columns held at the end; {} mesh pages \
         live when the view distance was first drawn, {most_pages} at most while walking; looking from each step took \
         {looks}; pump [{pump_clock}] {pump}; mesh jobs [{mesh_clock}] {mesh}; column jobs [{column_clock}] {column}; inputs applied after {walking}; \
         peak {peak_kbit} kbit/s; {}; {}; answers dropped {}; inputs late {}, refused {}",
        first.view_distance_chunks,
        client.session_bytes(),
        Tables::bytes(&spec).expect("the spec is accepted"),
        first.near_chunks,
        fill.0,
        fill.1,
        fill.2,
        world.chunks_let_go,
        world.chunks_wanted,
        world.columns_held,
        first.pages_live,
        tick_busy(&stats),
        generation_work(&stats),
        stats.answers_dropped,
        stats.inputs_late,
        stats.inputs_refused,
    );
    assert_eq!(world.wants_refused, 0, "the server follows what the client's view distance wants");
    assert!(world.chunks_wanted <= spec.resident_chunks && world.columns_held <= spec.columns);
    assert!(world.chunks_let_go > 0, "the walk left chunks behind");
    assert_eq!(pump.count, pumps, "the API thread's CPU went unread on some pumps: {pump}");
    if let Some(limit) = PUMP_P99_LIMIT {
        let pump_p99 = Duration::from_micros(pump.p99_high_us);
        assert!(pump_p99 <= limit, "the pump's p99 is {pump_p99:?}, over {limit:?}: {pump}");
    }
    assert_eq!(workers.out_of_pages, 0, "the session's pages hold the view distance walked");
    assert_tick_budget(&stats, TICK_HZ);
    assert!(peak_kbit <= BURST_KBIT_LIMIT, "streamed at {peak_kbit} kbit/s");
}

/// Whether the client has a mesh, as it holds it, of every chunk within its view distance.
fn is_drawn(world: &MorkWorldStats) -> bool {
    world.view_distance_meshed == world.view_distance_chunks
}

/// Stands until the view distance the client looks from is drawn: how long its near part took, and
/// how long the whole of it.
fn fill_view_distance(client: &mut ScriptedClient) -> (Wall, Wall) {
    let asked = Stopwatch::start();
    let near = client.stand_until_with(
        "the near part of the view distance",
        |view| (view.world.near_meshed.into(), view.world.near_chunks.into()),
        |view| view.world.near_chunks > 0 && view.world.near_meshed == view.world.near_chunks,
    );
    client.stand_until_with(
        "the first view distance",
        |view| drawn(&view.world),
        |view| view.world.view_distance_chunks > 0 && is_drawn(&view.world),
    );
    (near, asked.wall())
}

/// How far the view distance is drawn: its chunks meshed of all of them.
fn drawn(world: &MorkWorldStats) -> (u64, u64) {
    (world.view_distance_meshed.into(), world.view_distance_chunks.into())
}

/// Join to a playable view distance on a LAN (D-CBCY4M2MH23FPM7A).
const JOIN_LIMIT: Duration = Duration::from_secs(5);

/// How long each player took from asking to join to the server's welcome, and to stepping, which
/// waits for the ground around it to be held; all join at once, and trust a server new to them as
/// soon as they are asked.
struct Joined {
    welcomed: Vec<Duration>,
    stepping: Vec<Duration>,
}

fn join_together(server: &Server, players: &mut [ScriptedClient]) -> Joined {
    let started = Instant::now();
    for player in players.iter_mut() {
        player.connect(server.local_addr());
    }
    let mut welcomed = vec![None; players.len()];
    // The input each stands still by, sent once it is told of its player: applied, it has stepped.
    let mut still = vec![None; players.len()];
    let mut stepping = vec![None; players.len()];
    let mut guard = HangGuard::start();
    while stepping.iter().any(Option::is_none) {
        guard.saw((stepping.iter().flatten().count() as u64, players.len() as u64));
        guard.check("the players to step");
        for (n, player) in players.iter_mut().enumerate() {
            let view = player.view();
            let (state, told, applied) = (view.state, view.player.tick > 0, view.player.applied_seq);
            match state {
                MorkConnState::Trusting => player.trust(true),
                MorkConnState::AwaitingContent => assert!(player.answer_content_stage().is_none(), "the content loads"),
                MorkConnState::Connected => {
                    welcomed[n] = welcomed[n].or_else(|| Some(started.elapsed()));
                    match still[n] {
                        None if told => still[n] = Some(player.walk(MoveInput::default())),
                        Some(seq) if applied >= seq => stepping[n] = stepping[n].or_else(|| Some(started.elapsed())),
                        _ => {}
                    }
                }
                MorkConnState::Connecting => {}
                other => panic!("player {n} did not join: {other:?}"),
            }
        }
        std::thread::sleep(Duration::from_millis(2)); // wall: pace
    }
    Joined { welcomed: welcomed.into_iter().flatten().collect(), stepping: stepping.into_iter().flatten().collect() }
}

/// The block's bytes for the content with `more` added to its capacities for players, the
/// actors they play and the characters kept for them.
fn block_with(more_seats: u32, more_characters: u32) -> usize {
    let mut content = support::server_content();
    content.capacity.players += more_seats;
    content.capacity.actors += more_seats;
    content.capacity.characters += more_characters;
    mork_server::block_bytes(&content, &support::shared().items().spawn_kit(), support::shared().payload().len())
}

/// What a join costs the server's players: as strangers, who are asked about its key and
/// connect again once they trust it, and as players it knows, who come back to their characters.
/// The server's memory for them is in its block, sized from its capacities, which is reported
/// beside it per seat and per character kept.
#[test]
fn eight_players_join_within_the_budget_as_strangers_and_as_known_players() {
    const PLAYERS: usize = 8;
    let server = start_server(TICK_HZ, None);
    let mut players: Vec<ScriptedClient> = (0..PLAYERS).map(|_| ScriptedClient::start(None)).collect();
    let strangers = join_together(&server, &mut players);
    for player in &mut players {
        player.disconnect();
    }
    for player in &mut players {
        player.pump_until("the session to close", |view| view.state == MorkConnState::Closed);
    }
    wait_for("every seat to be free", || server.stats(), |stats| stats.seats_taken == 0);
    let known = join_together(&server, &mut players);
    let stats = server.stop();

    let most = |took: &[Duration]| took.iter().max().copied().unwrap_or_default();
    let block = block_with(0, 0);
    println!(
        "join: {PLAYERS} players at once, as strangers welcomed within {:?} and stepping within {:?}; as known \
         players welcomed within {:?} and stepping within {:?}; server block {block} bytes, {} more a seat and {} more a \
         character kept; {}",
        most(&strangers.welcomed),
        most(&strangers.stepping),
        most(&known.welcomed),
        most(&known.stepping),
        block_with(1, 0) - block,
        block_with(0, 1) - block,
        tick_busy(&stats),
    );
    assert_eq!(stats.sessions_started, 2 * PLAYERS as u64, "a stranger's question costs the server no session");
    for joined in [&strangers, &known] {
        assert!(most(&joined.stepping) <= JOIN_LIMIT, "a join took {:?}", joined.stepping);
    }
}

/// Digging and building: players break and place blocks through the inputs the server simulates,
/// and every client must end up holding the server's chunks, drawn, and the column heights their
/// light comes from, clean link or lossy.
mod dig {
    use std::collections::BTreeSet;

    use mork_core::world::sky::UNTOUCHED;

    use super::*;

    /// The chunks a client follows around where it stands: past the reach of any build.
    const VIEW: MorkViewDistance = MorkViewDistance::cube(1);
    const SPEC: MorkSessionSpec =
        MorkSessionSpec { resident_chunks: 27, spare_slots: 8, actors: 0, columns: 25, mesh_pages: 1024 };
    /// Where the players look from their eyes as they build: down at the ground around them.
    const AIMS: [[f32; 3]; 4] = [[0.7, -1.0, 0.0], [0.0, -1.0, 0.7], [-0.7, -1.0, 0.2], [0.3, -1.0, -0.7]];

    /// Enters every client, one after another, so that their players stand together.
    fn enter_all(server: &Server, clients: &mut [ScriptedClient]) {
        for client in clients {
            client.enter(server.local_addr());
        }
    }

    /// An entered client stands and follows the chunks around `centre`, or around itself: the
    /// centre it follows.
    fn stand_and_follow(client: &mut ScriptedClient, centre: Option<ChunkPos>) -> ChunkPos {
        client.stepping();
        let [x, y, z] = client.player().position.chunk;
        let centre = centre.unwrap_or(ChunkPos::new(x, y, z));
        client.begin_world(&SPEC);
        client.look_from(centre, VIEW);
        client.pump_until("the chunks around it", |view| view.world.view_distance_chunks > 0 && is_drawn(&view.world));
        centre
    }

    /// What a player builds on the `turn`th turn: it breaks what it looks at, then places against
    /// what it looks at, by turns, looking a different way each time.
    fn build_of(client: &mut ScriptedClient, turn: usize, placed: u16) -> Option<Build> {
        let aim = client.aim(AIMS[(turn / 2) % AIMS.len()])?;
        if turn.is_multiple_of(2) { Some(aim.breaking()) } else { aim.placing(placed) }
    }

    /// Pumps until every client holds, drawn, each of the `touched` chunks as the server has it,
    /// and the heights of their columns. The server changes nothing meanwhile.
    fn settle(clients: &mut [ScriptedClient], server: &Server, touched: &BTreeSet<[i32; 3]>, what: &str) {
        let chunks: Vec<_> = touched.iter().map(|&[x, y, z]| ChunkPos::new(x, y, z)).collect();
        // Read once, together: each read waits for the sim's next tick.
        let truth =
            support::read_together(&chunks, |&pos| (pos, server.chunk_state(pos), server.column_state(pos.column())));
        let mut guard = HangGuard::start();
        loop {
            let agreed = clients
                .iter_mut()
                .map(|client| {
                    client.view();
                    truth.iter().all(|&(pos, chunk, column)| {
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

    fn scenario(link: impl Fn(u64) -> Option<LinkConditions>) -> MorkWorldStats {
        const PLAYERS: usize = 3;
        const ROUNDS: usize = 8;
        // Two metres apart, so that they build in one another's reach and follow the same chunks.
        let server = start_server_with(TICK_HZ, link(100), |mut content| {
            content.players.spawn_spacing_voxels = 4;
            content
        });
        let placed = support::placed_block();
        let mut clients: Vec<ScriptedClient> =
            (0..PLAYERS as u64).map(|seed| ScriptedClient::start(link(seed))).collect();
        enter_all(&server, &mut clients);
        let centre = stand_and_follow(&mut clients[0], None);
        for client in &mut clients[1..] {
            stand_and_follow(client, Some(centre));
        }

        let (mut sent, mut touched) = (0, BTreeSet::new());
        for round in 0..ROUNDS {
            let before = server.stats().edits_applied;
            for (seat, client) in clients.iter_mut().enumerate() {
                if let Some(build) = build_of(client, round + 2 * seat, placed) {
                    client.build(build);
                    sent += 1;
                    let chunk = build.at().chunk();
                    touched.insert([chunk.x, chunk.y, chunk.z]);
                }
            }
            let taken = wait_for(
                "the server to take the builds",
                || server.stats(),
                |stats| stats.edits_applied + stats.builds_ignored() == sent,
            );
            assert!(taken.edits_applied > before, "round {round} changed nothing");
            settle(&mut clients, &server, &touched, "a round of builds");
        }

        let mut seen = MorkWorldStats::default();
        for client in &mut clients {
            let relit = touched
                .iter()
                .map(|&[x, y, z]| ChunkPos::new(x, y, z).column())
                .filter(|&column| client.column_state(column).is_some_and(|state| state != UNTOUCHED))
                .count();
            assert!(relit > 0, "no client holds a height that a build changed");
            let view = client.view();
            assert_eq!((view.workers.mismatched, view.workers.failed), (0, 0), "{:?}", view.workers);
            seen.edits_applied += view.world.edits_applied;
            seen.refetches += view.world.refetches + view.world.column_refetches;
            seen.digests_differing += view.world.digests_differing;
        }
        let stats = server.stop();
        println!(
            "dig: {PLAYERS} players sent {sent} builds over {ROUNDS} rounds, {} applied and {} ignored, in {} chunks; \
             the clients applied {} edits, fetched {} chunks and columns again, {} digests differing; {}; \
             {} missed ticks",
            stats.edits_applied,
            stats.builds_ignored(),
            touched.len(),
            seen.edits_applied,
            seen.refetches,
            seen.digests_differing,
            tick_busy(&stats),
            stats.missed_ticks
        );
        assert_tick_budget(&stats, TICK_HZ);
        seen
    }

    #[test]
    fn clients_agree_on_every_chunk_after_players_dig_and_build() {
        let seen = scenario(|_| None);
        assert_eq!(seen.refetches, 0, "nothing was lost, so every edit is applied where it arrives");
    }

    #[test]
    fn clients_agree_on_every_chunk_after_players_dig_and_build_on_a_lossy_link() {
        let seen = scenario(|seed| LinkConditions::new(Duration::from_millis(10), 0.2, seed));
        assert!(seen.refetches + seen.digests_differing > 0, "nothing was lost on a link that loses a fifth");
    }

    /// Pumps every player until each has heard the server's last tick (`ServerStats::last_tick`),
    /// or the next if that was a period skipped, which no client hears. Players joined one
    /// after another, and waited, unpumped, while the ones after them joined and the ground was
    /// generated: a client that many ticks behind stamps its inputs late and aims from a world
    /// that has moved on, which is the test's staleness, not the server's. The tick is the
    /// server's, read after the wait: no player's own is current, as a client's ring of events
    /// that filled while it waited holds the ticks of when it filled, and one pump takes only part
    /// of the ring.
    fn pump_current(server: &Server, players: &mut [ScriptedClient]) {
        let last = server.stats().last_tick();
        for player in players {
            player.pump_until("the player to hear the server's tick", |view| view.last_server_tick >= last);
        }
    }

    /// The tick's cost of players who build at every tick, each in ground of its own.
    #[test]
    fn eight_players_building_at_every_tick_hold_the_tick_budget() {
        const PLAYERS: usize = 8;
        const BUILDING: Duration = Duration::from_secs(8);
        let server = start_server(TICK_HZ, None);
        let placed = support::placed_block();
        let mut players: Vec<ScriptedClient> = (0..PLAYERS).map(|_| ScriptedClient::start(None)).collect();
        enter_all(&server, &mut players);
        for player in &mut players {
            stand_and_follow(player, None);
        }
        wait_for("the ground around every player to be held", || server.stats().residency_settled, |settled| *settled);
        pump_current(&server, &mut players);

        let (before, until, mut sent) = (server.stats(), Instant::now() + BUILDING, 0u64);
        while Instant::now() < until {
            for player in &mut players {
                let built = player.build_once_a_tick(|player, tick| {
                    build_of(player, usize::try_from(tick).expect("a short run"), placed)
                });
                sent += u64::from(built);
            }
            std::thread::sleep(Duration::from_millis(2)); // wall: pace
        }
        let after = server.stats();
        let busiest = busiest_kbit(&before, &after);
        let slowest_shown = players.iter_mut().map(ScriptedClient::edit_timing).max_by_key(|shown| shown.p99_high_us);
        let applied_after = Spread::of(players.iter_mut().flat_map(ScriptedClient::take_input_latency));
        let stats = server.stop();
        let applied = stats.edits_applied - before.edits_applied;
        println!(
            "dig: {PLAYERS} players building at every tick for {BUILDING:?} sent {sent} builds, {applied} applied and \
             {} ignored ({} stalled, denied {:?}); edits shown in the slowest replica {}; {busiest} kbit/s to the \
             busiest; {}; {}; inputs applied after {applied_after}; inputs late {}, \
             refused {}; {} missed ticks",
            stats.builds_ignored(),
            stats.builds_stalled,
            stats.denials().filter(|&(_, denied)| denied > 0).collect::<Vec<_>>(),
            slowest_shown.expect("players"),
            tick_busy(&stats),
            generation_work(&stats),
            stats.inputs_late,
            stats.inputs_refused,
            stats.missed_ticks
        );
        // A build is aimed in the world as the edits heard make it, so most apply; the others found
        // a voxel another player changed first, or came late, to a player since moved.
        assert!(applied * 4 >= sent * 3, "of {sent} builds only {applied} changed the world");
        assert_tick_budget(&stats, TICK_HZ);
        assert!(busiest <= BURST_KBIT_LIMIT, "building costs {busiest} kbit/s to a player");
    }

    /// The rate to the busiest of the players between two reads of the stats.
    fn busiest_kbit(before: &ServerStats, after: &ServerStats) -> u64 {
        before
            .connections
            .iter()
            .zip(&after.connections)
            .map(|(before, after)| after.sent_kbit_per_s_since(before))
            .max()
            .unwrap_or(0)
    }

    /// Eight players two metres apart, each in the interest of all the others, stand, then break and place at the
    /// ground about them as fast as a player clicks, staggered: what a player is sent while seven others build in
    /// view, each actor's record carrying its last build (slice/avatar PLAN.md step 5). A measurement, as its rates
    /// are the reference machine's to judge: `world.sh --ignored --exact dig::eight_players_building_in_view`.
    #[test]
    #[ignore = "a measurement, run by name through scripts/world.sh"]
    fn eight_players_building_in_view() {
        const PLAYERS: usize = 8;
        const SPAN: Duration = Duration::from_secs(10);
        /// Server ticks between one player's builds: some eight a second at the test's rate, as scripts/dig.sh plays.
        const EVERY: u64 = 4;
        let server = start_server_with(TICK_HZ, None, |mut content| {
            content.players.spawn_spacing_voxels = 4;
            content
        });
        let placed = support::placed_block();
        let mut players: Vec<ScriptedClient> = (0..PLAYERS).map(|_| ScriptedClient::start(None)).collect();
        enter_all(&server, &mut players);
        for player in &mut players {
            stand_and_follow(player, None);
        }
        wait_for("the ground around every player to be held", || server.stats().residency_settled, |settled| *settled);
        pump_current(&server, &mut players);

        let before = server.stats();
        let until = Instant::now() + SPAN;
        while Instant::now() < until {
            for player in &mut players {
                player.walk_once_a_tick(MoveInput::default());
            }
            std::thread::sleep(Duration::from_millis(2)); // wall: pace
        }
        let standing = server.stats();

        let (until, mut sent, mut turns) = (Instant::now() + SPAN, 0u64, [0usize; PLAYERS]);
        while Instant::now() < until {
            for (seat, (player, turn)) in (0u64..).zip(players.iter_mut().zip(&mut turns)) {
                let built = player.build_once_a_tick(|player, tick| {
                    if tick % EVERY != seat % EVERY {
                        return None;
                    }
                    *turn += 1;
                    build_of(player, *turn, placed)
                });
                sent += u64::from(built);
            }
            std::thread::sleep(Duration::from_millis(2)); // wall: pace
        }
        let building = server.stats();
        let stats = server.stop();
        let (breaks, placings) =
            (building.breaks_applied - standing.breaks_applied, building.placings_applied - standing.placings_applied);
        let (standing_kbit, building_kbit) = (busiest_kbit(&before, &standing), busiest_kbit(&standing, &building));
        println!(
            "action: {PLAYERS} players in one another's view, standing for {SPAN:?}: {standing_kbit} kbit/s to the \
             busiest; building for {SPAN:?}, a build each every {EVERY} ticks: {sent} sent, {breaks} breaks and \
             {placings} placings applied, {building_kbit} kbit/s to the busiest; {}; inputs late {}, refused {}; \
             {} missed ticks",
            tick_busy(&stats),
            stats.inputs_late,
            stats.inputs_refused,
            stats.missed_ticks
        );
        assert!(breaks > 0 && placings > 0, "the players broke and placed: {breaks} and {placings} of {sent}");
        assert_tick_budget(&stats, TICK_HZ);
        assert!(standing_kbit <= STEADY_KBIT_LIMIT, "eight players standing in view cost {standing_kbit} kbit/s");
        assert!(building_kbit <= BURST_KBIT_LIMIT, "eight players building in view cost {building_kbit} kbit/s");
    }
}

/// The mesh job alone, over a fixed set of chunks: what a worker does for one chunk at the finest
/// level (`workers::mesh_chunk`: begin, lay the 27 neighbours from their slots, look for faces,
/// flood, mesh), all 27 present, and without the store into the session's mesh pages, which needs a
/// session. It is timed over the same neighbourhoods on every run, every chunk generated and stored
/// before the clock runs, and on the thread's CPU, as a worker's job is (`thread_cpu`). A frame
/// run's mesh-job timing is over the jobs its streaming set off, whose number and order load moves; this job set is the build's and the content's alone, so it is
/// what an A/B of the mesh job's code compares. One run a process, by name through
/// `scripts/world.sh`: `--ignored --exact mesh_job::bench`.
mod mesh_job {
    use mork_core::thread_cpu;
    use mork_core::world::VoxelWidth;
    use mork_core::world::chunk::air;
    use mork_core::world::coords::SHIFT;
    use mork_core::world::light::{
        ColumnTops, LightVolume, NEIGHBOUR_COLUMNS, NEIGHBOURS, neighbour_column_offset, neighbour_offset,
    };
    use mork_core::world::mesh::{MAX_QUADS, Mesher};
    use mork_core::world::worldgen::{Generator, surface_height};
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

    #[test]
    #[ignore = "a measurement, run by name through scripts/world.sh"]
    fn bench() {
        let world = support::shared();
        let (table, worldgen) = (world.table(), world.worldgen());
        // Chunks are laid from slots at the width the palette gives them, as a session holds them.
        let width = VoxelWidth::for_kinds(table.kinds).expect("the palette fits a width");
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
                let surface = surface_height(SEED, (x << SHIFT) + middle, (z << SHIFT) + middle) >> SHIFT;
                (surface - BELOW..=surface + ABOVE).map(move |y| ChunkPos::new(x, y, z))
            })
            .collect();
        let mut slots: HashMap<ChunkPos, Vec<u8>> = HashMap::new();
        for centre in &centres {
            for n in 0..NEIGHBOURS {
                let pos = offset(*centre, neighbour_offset(n));
                slots.entry(pos).or_insert_with(|| {
                    generator.generate_chunk(&worldgen, SEED, pos, &mut blocks);
                    let mut slot = vec![0; width.chunk_bytes()];
                    width.store(&blocks, &mut slot);
                    slot
                });
            }
        }

        let mut volume = LightVolume::new();
        let mut mesher = Mesher::new();
        let mut quads = Vec::with_capacity(MAX_QUADS);
        let (mut all, mut with_faces, mut empty) = (Vec::new(), Vec::new(), Vec::new());
        let (mut faced, mut quad_count) = (0, 0);
        for pass in 0..PASSES {
            for &centre in &centres {
                let columns: [&ColumnTops; NEIGHBOUR_COLUMNS] = std::array::from_fn(|c| {
                    let [dx, dz] = neighbour_column_offset(c);
                    &tops[&(centre.x + dx, centre.z + dz)]
                });
                let sources: [&[u8]; NEIGHBOURS] =
                    std::array::from_fn(|n| slots[&offset(centre, neighbour_offset(n))].as_slice());
                let started = thread_cpu::used();
                volume.begin(centre, columns);
                for (n, source) in sources.into_iter().enumerate() {
                    volume.lay(n, width.blocks(source), &table);
                }
                quads.clear();
                let has_faces = Mesher::has_faces(&volume);
                if has_faces {
                    volume.flood(&table);
                    mesher.mesh(&volume, &mut quads);
                }
                let took = thread_cpu::since(started).expect("the system tells the thread's CPU");
                std::hint::black_box(&quads);
                if pass == 0 {
                    faced += usize::from(has_faces);
                    quad_count += quads.len();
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
            "mesh-job bench [{}]: {} jobs a pass, {faced} with faces, {quad_count} quads, {} passes timed; all p50 {} \
             p99 {} mean {} us; with faces p50 {} us; empty p50 {} us",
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
