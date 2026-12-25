//! The costliest squares of the world's map (`mork_core::world::map::costliest`, task/map-squares), timed as the slice
//! will run them, and what a land costs. A thread that builds squares and nothing else is handed the 32 named ones
//! every P ticks, beside one that makes surface chunks as fast as a server sends them; a square is late if it is not
//! there 3P ticks after its hand-out, waiting counted, and each is held against its row, outside its time, so that no
//! other work is timed under its name. A wall time, as what waits for a square waits on the wall, with the thread's
//! CPU beside it. The limits are printed as verdicts and nothing is asserted on them: the run is judged on the
//! reference machine. `MORK_MAP_PASSES` shortens a run by hand. One run a process, by name through
//! `scripts/world.sh`: `--ignored --exact map_squares::bench`.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Condvar, Mutex, mpsc};
use std::time::{Duration, Instant};

use mork_core::thread_cpu;
use mork_core::world::ChunkPos;
use mork_core::world::chunk::air;
use mork_core::world::coords::SHIFT;
use mork_core::world::map::costliest::{CASES, Case, Content};
use mork_core::world::map::worst_batch::{
    Plan as WorstPlan, Prepared as WorstPrepared, RowKind, Targets, TimingSlot, WholeLaySplit,
};
use mork_core::world::map::{Builder, List, Map};
use mork_core::world::worldgen::{Generator, surface_height};
use mork_test_support::wall::percentile;

use super::support;

const HZ: u32 = 30;
/// The paces tried, in ticks between two hand-outs, and the paces a square may take to be there.
const PACES: [u32; 5] = [2, 3, 4, 5, 10];
const WAIT: u32 = 3;
const PASSES: usize = 5;
const SEED: u64 = 5;
/// The chunks of a column made, around its surface's, as `mesh_job` picks them: six, the most a tick sends.
const BELOW: i32 = 3;
const ABOVE: i32 = 2;
/// Lands a timed batch, and batches timed for each map after one that is not.
const BATCH: u32 = 1000;
const BATCHES: u32 = 200;
/// Worst-batch warmup and timed run counts, cold-flush working set (32 MiB), and disproof budgets.
const WORST_WARMUP: usize = 2;
const WORST_RUNS: usize = 160;
const COLD_FLUSH_BYTES: usize = 32 * 1024 * 1024;
const ONE_WORKER_BUDGET_TICKS: u32 = 2; // 66.67 ms
const TWO_WORKER_BUDGET_TICKS: u32 = 4; // 133.33 ms

fn ticks(n: u32) -> Duration {
    Duration::from_secs(u64::from(n)) / HZ
}

fn ms(of: Duration) -> f64 {
    of.as_secs_f64() * 1000.0
}

fn cpu_since(started: Option<Duration>) -> Duration {
    thread_cpu::since(started).expect("the system tells the thread's CPU")
}

fn name(number: usize) -> String {
    let Case { seed, square: [x, z], .. } = CASES[number];
    format!("case {} (seed {seed}, square ({x}, {z}))", number + 1)
}

/// One square of one run.
#[derive(Clone, Copy)]
struct Timed {
    pace: u32,
    case: usize,
    wall: Duration,
    cpu: Duration,
    /// From its hand-out until it was there.
    there: Duration,
    /// How long after its hand-out a free worker took it, if the worker was free then.
    taken_after: Option<Duration>,
}

impl Timed {
    fn late(&self) -> bool {
        self.there > ticks(WAIT * self.pace)
    }
}

/// Hands the named squares to the calling thread, the n-th at n × `pace` ticks from now.
fn run(builder: &mut Builder, list: &mut List, maps: &[Map], pace: u32, out: &mut Vec<Timed>) {
    let start = Instant::now(); // wall: measure
    for ((number, case), (map, n)) in CASES.iter().enumerate().zip(maps.iter().zip(1u32..)) {
        let due = start + ticks(n * pace);
        let free = Instant::now(); // wall: measure
        std::thread::sleep(due.saturating_duration_since(free)); // wall: pace
        let began = Instant::now(); // wall: measure
        let cpu = thread_cpu::used();
        let counts = builder.build(map, case.seed, case.square, list);
        let cpu = cpu_since(cpu);
        let done = Instant::now(); // wall: measure
        std::hint::black_box(&*list);
        assert_eq!(counts.rows(), case.rows, "{} took other work than its row", name(number));
        out.push(Timed {
            pace,
            case: number,
            wall: done - began,
            cpu,
            there: done - due,
            taken_after: (free < due).then(|| began - due),
        });
    }
}

/// Exact release, completion and CPU time of one chunk tick (Finding 6).
#[derive(Clone, Copy)]
struct ChunkTick {
    due: Instant,
    done: Instant,
    cpu_ns: u64,
}

/// What the chunk thread has done so far, plus per-tick records for overlap attribution.
#[derive(Default)]
struct Chunks {
    ticks: AtomicU64,
    /// Ticks whose chunks were not made by the next one.
    behind: AtomicU64,
    cpu_ns: AtomicU64,
    log: Mutex<Vec<ChunkTick>>,
    cv: Condvar,
}

impl Chunks {
    fn read(&self) -> [u64; 3] {
        [&self.ticks, &self.behind, &self.cpu_ns].map(|count| count.load(Relaxed))
    }

    /// Waits until the chunk thread has completed past `end` so every tick due at or before `end` is recorded.
    fn drain_past(&self, end: Instant) {
        let mut log = self.log.lock().expect("chunk log");
        while log.last().is_none_or(|tick| tick.due <= end) {
            log = self.cv.wait(log).expect("chunk log wait");
        }
    }

    /// Counts `(made, behind, cpu_ns)` for ticks whose `due` fell inside any timed `(began, done)` interval.
    fn overlapping(&self, intervals: &[(Instant, Instant)]) -> [u64; 3] {
        let log = self.log.lock().expect("chunk log");
        let (mut made, mut behind, mut cpu_ns) = (0u64, 0u64, 0u64);
        for tick in log.iter() {
            if intervals.iter().any(|&(began, done)| tick.due >= began && tick.due <= done) {
                made += 1;
                cpu_ns += tick.cpu_ns;
                if tick.done > tick.due + ticks(1) {
                    behind += 1;
                }
            }
        }
        [made, behind, cpu_ns]
    }

    /// Six new chunks round the surface at every tick, until `stop`.
    fn make(&self, stop: &AtomicBool) {
        let worldgen = support::shared().worldgen();
        let mut generator = Generator::new();
        let mut blocks = air();
        let start = Instant::now(); // wall: measure
        let middle = 1 << (SHIFT - 1);
        for n in 1u32.. {
            if stop.load(Relaxed) {
                return;
            }
            let due = start + ticks(n);
            std::thread::sleep(due.saturating_duration_since(Instant::now())); // wall: pace
            let cpu = thread_cpu::used();
            let k = i32::try_from(n).expect("a run of hours at the most");
            let (x, z) = (k % 1024 - 512, k / 1024);
            let surface = surface_height(SEED, (x << SHIFT) + middle, (z << SHIFT) + middle) >> SHIFT;
            for y in surface - BELOW..=surface + ABOVE {
                generator.generate_chunk(&worldgen, SEED, ChunkPos::new(x, y, z), &mut blocks);
                std::hint::black_box(&blocks);
            }
            let cpu = u64::try_from(cpu_since(cpu).as_nanos()).expect("a short while");
            let done = Instant::now(); // wall: measure
            self.cpu_ns.fetch_add(cpu, Relaxed);
            self.ticks.fetch_add(1, Relaxed);
            if done > due + ticks(1) {
                self.behind.fetch_add(1, Relaxed);
            }
            self.log.lock().expect("chunk log").push(ChunkTick { due, done, cpu_ns: cpu });
            self.cv.notify_all();
        }
    }
}

/// Runs every pace `passes` times beside the chunk thread, and says what each took and which hold.
fn paced(passes: usize) {
    let maps: Vec<Map> = CASES.iter().map(|case| case.content.map()).collect();
    let mut all = Vec::with_capacity(passes * PACES.len() * CASES.len());
    // What the chunk thread did during each pace's runs.
    let mut chunked = [[0u64; 3]; PACES.len()];
    let (chunks, stop) = (Chunks::default(), AtomicBool::new(false));
    std::thread::scope(|scope| {
        let making = scope.spawn(|| chunks.make(&stop));
        let squares = scope.spawn(|| {
            let (mut builder, mut list) = (Box::new(Builder::new()), Box::new(List::new()));
            for _ in 0..passes {
                for (pace, during) in PACES.into_iter().zip(&mut chunked) {
                    let before = chunks.read();
                    run(&mut builder, &mut list, &maps, pace, &mut all);
                    for ((sum, before), after) in during.iter_mut().zip(before).zip(chunks.read()) {
                        *sum += after - before;
                    }
                }
            }
        });
        let squares = squares.join();
        stop.store(true, Relaxed);
        making.join().expect("the chunks are made");
        if let Err(panic) = squares {
            std::panic::resume_unwind(panic);
        }
    });
    let holds: Vec<u32> = PACES
        .into_iter()
        .zip(chunked)
        .filter(|&(pace, chunked)| {
            let of: Vec<Timed> = all.iter().copied().filter(|timed| timed.pace == pace).collect();
            judged(pace, &of, chunked)
        })
        .map(|(pace, _)| pace)
        .collect();
    match holds.first() {
        Some(pace) => println!("map-squares bench: A: the smallest P that holds: {pace}"),
        None => println!("map-squares bench: A: no P of {PACES:?} holds"),
    }
}

/// Prints what the runs of one pace took, and returns whether it holds.
fn judged(pace: u32, of: &[Timed], [made, behind, chunk_cpu]: [u64; 3]) -> bool {
    for number in 0..CASES.len() {
        let mut runs: [Vec<Duration>; 3] = Default::default();
        for timed in of.iter().filter(|timed| timed.case == number) {
            for (run, value) in runs.iter_mut().zip([timed.wall, timed.cpu, timed.there]) {
                run.push(value);
            }
        }
        let [wall, cpu, there] = runs.map(|mut run| {
            run.sort_unstable();
            [ms(percentile(&run, 0.5)), ms(percentile(&run, 1.0))]
        });
        println!(
            "map-squares bench: A: P={pace}: {}: own wall {:.2}/{:.2} ms median/most, CPU {:.2}/{:.2} ms, there \
             {:.2}/{:.2} ms after its hand-out",
            name(number),
            wall[0],
            wall[1],
            cpu[0],
            cpu[1],
            there[0],
            there[1]
        );
    }
    let slowest = of.iter().max_by_key(|timed| timed.wall).expect("squares were timed");
    let latest = of.iter().max_by_key(|timed| timed.there).expect("squares were timed");
    let late = of.iter().filter(|timed| timed.late()).count();
    let taken = of.iter().filter_map(|timed| timed.taken_after).max();
    let (alone, wait) = (ticks(pace), ticks(WAIT * pace));
    #[allow(clippy::cast_precision_loss)] // a few thousand ticks
    let chunk_ms = chunk_cpu as f64 / made.max(1) as f64 / 1e6;
    println!(
        "map-squares bench: A: P={pace}, K={}: slowest alone {} at {:.2} ms of {:.1}; latest {} at {:.2} ms of \
         {:.1}; {late} of {} late; a free worker took a square at most {} after its hand-out; the chunk thread \
         behind on {behind} of {made} ticks, {chunk_ms:.2} ms of CPU a tick",
        WAIT * pace,
        name(slowest.case),
        ms(slowest.wall),
        ms(alone),
        name(latest.case),
        ms(latest.there),
        ms(wait),
        of.len(),
        taken.map_or_else(|| "(never free)".into(), |taken| format!("{:.2} ms", ms(taken))),
    );
    let holds = late == 0 && slowest.wall <= alone;
    if holds {
        println!(
            "map-squares bench: A: P={pace} holds: every square of every pass was there within K/30 s, and the \
             slowest alone took no more than P/30 s"
        );
    } else {
        let mut why = Vec::new();
        if late > 0 {
            why.push(format!("{late} squares were not there within K/30 s"));
        }
        if slowest.wall > alone {
            why.push("the slowest alone took more than P/30 s".into());
        }
        println!("map-squares bench: A: P={pace} does not hold: {}", why.join(", and "));
    }
    holds
}

/// What a land costs under maps of eight, five and one country, the three in turns, batch by batch.
fn lands() {
    let eight = Content { countries: &[4], ..Content::PLAIN }.map();
    let mut one = eight.clone();
    one.countries.truncate(1);
    let maps = [("eight equal countries", eight), ("five countries", Content::PLAIN.map()), ("one country", one)];
    assert_eq!(maps.each_ref().map(|(_, map)| map.countries.len()), [8, 5, 1]);
    let mut times = maps.each_ref().map(|_| Vec::with_capacity(BATCHES as usize));
    for batch in 0..=BATCHES {
        for ((_, map), times) in maps.iter().zip(&mut times) {
            let cpu = thread_cpu::used();
            for n in batch * BATCH..(batch + 1) * BATCH {
                // Far from the start, and never a spot twice.
                let spot = [n % 512, n / 512].map(|i| 100_000 + 97 * i64::from(i));
                std::hint::black_box(map.land(SEED, spot[0], spot[1]));
            }
            let cpu = cpu_since(cpu);
            if batch > 0 {
                times.push(cpu / BATCH);
            }
        }
    }
    for ((what, _), mut times) in maps.iter().zip(times) {
        times.sort_unstable();
        let [least, p10, p50, p90, most] = [0.0, 0.1, 0.5, 0.9, 1.0].map(|at| percentile(&times, at).as_nanos());
        println!(
            "map-squares bench: B: {what}: a land median {p50} ns over {BATCHES} batches of {BATCH}; batches {least} \
             to {most}, p10 {p10}, p90 {p90}"
        );
    }
}

#[test]
#[ignore = "a measurement, run by name through scripts/world.sh"]
fn bench() {
    #[allow(clippy::disallowed_methods, reason = "a short run by hand")]
    let passes = std::env::var("MORK_MAP_PASSES").map_or(PASSES, |v| v.parse().expect("a number"));
    assert!(passes > 0, "a run makes at least one pass");
    println!(
        "map-squares bench [{}]: A: {} squares handed out every P ticks of 1/{HZ} s, {passes} passes of P in \
         {PACES:?}, there within K = {WAIT}P ticks",
        thread_cpu::CLOCK,
        CASES.len()
    );
    paced(passes);
    lands();
}

struct PacedDone {
    due: Instant,
    began: Instant,
    digest: u64,
    cpu: Duration,
}

enum WorkerCmd {
    Prepare(Box<Targets>),
    Flush,
    Run(usize),
    RunPaced {
        slot: usize,
        due: Instant,
        flush_after: bool,
        next_due: Option<Instant>,
        done_tx: mpsc::Sender<PacedDone>,
    },
    TakeFlushStats,
    Profile(usize),
    OneLand,
    Stop,
}

enum WorkerReply {
    Prepared { slot: usize, prepared: Box<WorstPrepared> },
    Flushed,
    Done { digest: u64, cpu: Duration },
    FlushStats { flush_delayed: usize, square_overran: usize, max_flush: Duration },
    Profiled { phases: Box<[(TimingSlot, Duration); 11]>, whole_lays: WholeLaySplit },
    Lands(Vec<Duration>),
}

struct BatchStats {
    wall: [Duration; 3],
    cpu: [Duration; 3],
    chunks: [u64; 3],
    span: Duration,
    flush_delayed: usize,
    square_overran: usize,
    max_flush: Duration,
    max_queue_wait: Duration,
}

fn flush_cold(buf: &mut [u8]) {
    let mut sum = 0u64;
    for b in buf.iter_mut().step_by(64) {
        *b = b.wrapping_add(1);
        sum = sum.wrapping_add(u64::from(*b));
    }
    std::hint::black_box(sum);
}

fn worst_worker(cmd_rx: &mpsc::Receiver<WorkerCmd>, reply_tx: &mpsc::Sender<WorkerReply>) {
    let mut plan = WorstPlan::new();
    let mut prepared_slots: Vec<WorstPrepared> = Vec::new();
    // Touch every page with a non-zero pattern at startup so the OS backs all 32 MiB with physical RAM.
    let mut flush_buf: Vec<u8> =
        (0..COLD_FLUSH_BYTES).map(|i| i.to_le_bytes()[0].wrapping_mul(131).wrapping_add(17)).collect();
    let (mut flush_delayed, mut square_overran, mut max_flush) = (0usize, 0usize, Duration::ZERO);
    for cmd in cmd_rx {
        match cmd {
            WorkerCmd::Prepare(targets) => {
                let prep = plan.prepare(&targets);
                let slot = prepared_slots.len();
                prepared_slots.push(prep.clone());
                reply_tx.send(WorkerReply::Prepared { slot, prepared: Box::new(prep) }).expect("reply prepared");
            }
            WorkerCmd::Flush => {
                flush_cold(&mut flush_buf);
                reply_tx.send(WorkerReply::Flushed).expect("reply flushed");
            }
            WorkerCmd::Run(slot) => {
                let cpu = thread_cpu::used();
                let digest = plan.run_uncounted(&prepared_slots[slot]);
                let cpu = cpu_since(cpu);
                std::hint::black_box(digest);
                reply_tx.send(WorkerReply::Done { digest, cpu }).expect("reply done");
            }
            WorkerCmd::RunPaced { slot, due, flush_after, next_due, done_tx } => {
                let began = Instant::now(); // wall: measure
                let cpu = thread_cpu::used();
                let digest = plan.run_uncounted(&prepared_slots[slot]);
                let cpu = cpu_since(cpu);
                std::hint::black_box(digest);
                done_tx.send(PacedDone { due, began, digest, cpu }).expect("send paced done");
                let f0 = Instant::now(); // wall: measure
                if next_due.is_some_and(|nd| f0 > nd) {
                    square_overran += 1;
                }
                if flush_after {
                    flush_cold(&mut flush_buf);
                    let f1 = Instant::now(); // wall: measure
                    let dt = f1.saturating_duration_since(f0); // wall: measure
                    if dt > max_flush {
                        max_flush = dt;
                    }
                    // Count only flushes whose worker's square finished in time and whose flush crossed `next_due`.
                    if next_due.is_some_and(|nd| f0 <= nd && f1 > nd) {
                        flush_delayed += 1;
                    }
                }
            }
            WorkerCmd::TakeFlushStats => {
                reply_tx
                    .send(WorkerReply::FlushStats { flush_delayed, square_overran, max_flush })
                    .expect("reply flush stats");
                (flush_delayed, square_overran, max_flush) = (0, 0, Duration::ZERO);
            }
            WorkerCmd::Profile(slot) => {
                let phases = plan.profile_phases(&prepared_slots[slot], thread_cpu::used);
                let whole_lays = plan.profile_three_whole_lays(&prepared_slots[slot], thread_cpu::used);
                reply_tx.send(WorkerReply::Profiled { phases: Box::new(phases), whole_lays }).expect("reply profiled");
            }
            WorkerCmd::OneLand => {
                let mut times = Vec::with_capacity(BATCHES as usize);
                for batch in 0..=BATCHES {
                    let cpu = thread_cpu::used();
                    let acc = plan.one_land_batch(batch, BATCH);
                    let cpu = cpu_since(cpu);
                    std::hint::black_box(acc);
                    if batch > 0 {
                        times.push(cpu / BATCH);
                    }
                }
                reply_tx.send(WorkerReply::Lands(times)).expect("reply lands");
            }
            WorkerCmd::Stop => break,
        }
    }
}

fn prepare_on_worker(
    cmd_tx: &mpsc::Sender<WorkerCmd>,
    reply_rx: &mpsc::Receiver<WorkerReply>,
    targets: &Targets,
) -> (usize, WorstPrepared) {
    cmd_tx.send(WorkerCmd::Prepare(Box::new(*targets))).expect("send prepare");
    match reply_rx.recv().expect("recv prepared") {
        WorkerReply::Prepared { slot, prepared } => (slot, *prepared),
        _ => panic!("unexpected worker reply to Prepare"),
    }
}

fn run_one_worker(
    cmd_tx: &mpsc::Sender<WorkerCmd>,
    reply_rx: &mpsc::Receiver<WorkerReply>,
    chunks: &Chunks,
    slot: usize,
    expected_digest: u64,
    runs: usize,
) -> BatchStats {
    let mut walls = Vec::with_capacity(runs);
    let mut cpus = Vec::with_capacity(runs);
    let mut intervals = Vec::with_capacity(runs);
    for i in 0..WORST_WARMUP + runs {
        cmd_tx.send(WorkerCmd::Flush).expect("send flush");
        assert!(matches!(reply_rx.recv().expect("recv flushed"), WorkerReply::Flushed));
        let began = Instant::now(); // wall: measure
        cmd_tx.send(WorkerCmd::Run(slot)).expect("send run");
        let WorkerReply::Done { digest, cpu } = reply_rx.recv().expect("recv done") else {
            panic!("unexpected worker reply to Run");
        };
        let done = Instant::now(); // wall: measure
        assert_eq!(digest, expected_digest, "uncounted batch digest differed from counted calibration");
        if i >= WORST_WARMUP {
            walls.push(done.saturating_duration_since(began)); // wall: measure
            cpus.push(cpu);
            intervals.push((began, done));
        }
    }
    let last_done = intervals.last().expect("runs > 0").1;
    chunks.drain_past(last_done);
    let span = last_done.saturating_duration_since(intervals[0].0); // wall: measure
    let chunk_stats = chunks.overlapping(&intervals);
    walls.sort_unstable();
    cpus.sort_unstable();
    BatchStats {
        wall: [percentile(&walls, 0.5), percentile(&walls, 0.99), percentile(&walls, 1.0)],
        cpu: [percentile(&cpus, 0.5), percentile(&cpus, 0.99), percentile(&cpus, 1.0)],
        chunks: chunk_stats,
        span,
        flush_delayed: 0,
        square_overran: 0,
        max_flush: Duration::ZERO,
        max_queue_wait: Duration::ZERO,
    }
}

/// Runs two square workers in turn, handed out every 66.67 ms (2/30 s), each with its own builder and 32 MiB
/// cold store, timed from hand-out to answer, beside the chunk worker (design reserve, W = 2).
/// When `flush_between` is false, flushes once at start and never between runs (warm control, no verdict).
fn run_two_workers(
    txs: [&mpsc::Sender<WorkerCmd>; 2],
    rxs: [&mpsc::Receiver<WorkerReply>; 2],
    chunks: &Chunks,
    slots: [usize; 2],
    expected_digest: u64,
    runs: usize,
    flush_between: bool,
) -> BatchStats {
    // 2 warmups (one per worker), then synchronous cold flushes on both workers before the timed schedule.
    for w in 0..2 {
        txs[w].send(WorkerCmd::Run(slots[w])).expect("send warmup");
    }
    for rx in rxs {
        let WorkerReply::Done { digest, .. } = rx.recv().expect("recv warmup") else {
            panic!("unexpected reply to warmup");
        };
        assert_eq!(digest, expected_digest, "W=2 warmup digest differed");
    }
    for tx in txs {
        tx.send(WorkerCmd::Flush).expect("send initial flush");
    }
    for rx in rxs {
        assert!(matches!(rx.recv().expect("recv initial flush"), WorkerReply::Flushed));
    }

    let (done_tx, done_rx) = mpsc::channel::<PacedDone>();
    let mut walls = Vec::with_capacity(runs);
    let mut cpus = Vec::with_capacity(runs);
    let mut intervals = Vec::with_capacity(runs);
    let mut max_queue_wait = Duration::ZERO;
    let pace = ticks(ONE_WORKER_BUDGET_TICKS);
    let worker_gap = ticks(TWO_WORKER_BUDGET_TICKS);
    let t0 = Instant::now(); // wall: measure

    std::thread::scope(|scope| {
        let dispatcher = scope.spawn(move || {
            for k in 0..runs {
                let due = t0 + pace * u32::try_from(k).expect("runs");
                let now = Instant::now(); // wall: measure
                std::thread::sleep(due.saturating_duration_since(now)); // wall: pace
                let w = k % 2;
                let has_next = k + 2 < runs;
                txs[w]
                    .send(WorkerCmd::RunPaced {
                        slot: slots[w],
                        due,
                        flush_after: flush_between && has_next,
                        next_due: has_next.then(|| due + worker_gap),
                        done_tx: done_tx.clone(),
                    })
                    .expect("send paced run");
            }
        });
        for _ in 0..runs {
            let reply = done_rx.recv().expect("recv paced done");
            let done = Instant::now(); // wall: measure
            assert_eq!(reply.digest, expected_digest, "W=2 batch digest differed from calibration");
            let qwait = reply.began.saturating_duration_since(reply.due); // wall: measure
            if qwait > max_queue_wait {
                max_queue_wait = qwait;
            }
            walls.push(done.saturating_duration_since(reply.due)); // wall: measure
            cpus.push(reply.cpu);
            intervals.push((reply.due, done));
        }
        dispatcher.join().expect("dispatcher finished");
    });

    // Wait for any trailing post-run flush and collect flush stats from both workers.
    let (mut flush_delayed, mut square_overran, mut max_flush) = (0usize, 0usize, Duration::ZERO);
    for w in 0..2 {
        txs[w].send(WorkerCmd::TakeFlushStats).expect("send take flush stats");
        let WorkerReply::FlushStats { flush_delayed: fd, square_overran: so, max_flush: mf } =
            rxs[w].recv().expect("recv flush stats")
        else {
            panic!("unexpected reply to TakeFlushStats");
        };
        flush_delayed += fd;
        square_overran += so;
        if mf > max_flush {
            max_flush = mf;
        }
    }

    let last_done = intervals.iter().map(|&(_, d)| d).max().expect("runs > 0");
    chunks.drain_past(last_done);
    let span = last_done.saturating_duration_since(t0); // wall: measure
    let chunk_stats = chunks.overlapping(&intervals);
    walls.sort_unstable();
    cpus.sort_unstable();
    BatchStats {
        wall: [percentile(&walls, 0.5), percentile(&walls, 0.99), percentile(&walls, 1.0)],
        cpu: [percentile(&cpus, 0.5), percentile(&cpus, 0.99), percentile(&cpus, 1.0)],
        chunks: chunk_stats,
        span,
        flush_delayed,
        square_overran,
        max_flush,
        max_queue_wait,
    }
}

fn print_calibration_and_profile(
    label: &str,
    prep: &WorstPrepared,
    profile: &[(TimingSlot, Duration); 11],
    whole_lays: WholeLaySplit,
) {
    assert!(prep.report.witnesses.all_held(), "{label}: witnesses failed: {:?}", prep.report.witnesses.failures());
    for sq in &prep.report.squares {
        match (sq.natural_roads, sq.padded_roads) {
            (Some(nat), Some(pad)) => println!(
                "map-squares worst-batch: {label}: square {:<9} {:<20} seed {} ({:>3},{:>3}) links {:>2} \
                 natural_roads {:>2} padded_roads {:>2}",
                sq.phase, sq.map, sq.seed, sq.square[0], sq.square[1], sq.natural_links, nat, pad
            ),
            (Some(nat), None) => println!(
                "map-squares worst-batch: {label}: square {:<9} {:<20} seed {} ({:>3},{:>3}) links {:>2} \
                 natural_roads {:>2}",
                sq.phase, sq.map, sq.seed, sq.square[0], sq.square[1], sq.natural_links, nat
            ),
            (None, _) => println!(
                "map-squares worst-batch: {label}: square {:<9} {:<20} seed {} ({:>3},{:>3}) links {:>2}",
                sq.phase, sq.map, sq.seed, sq.square[0], sq.square[1], sq.natural_links
            ),
        }
    }
    for &(name, distinct, calls) in &prep.report.makeup_pool_sizes {
        println!(
            "map-squares worst-batch: {label}: pool {name:<14} {distinct:>5} distinct real args, {calls:>7} calls"
        );
    }
    for row in prep.report.rows() {
        match (row.kind, row.missing_note) {
            (RowKind::Witness, _) => println!(
                "map-squares worst-batch: {label}: count {:<22} {:>9} (whole {:>9}, makeup {:>9}) [witness; cap {:>9}]",
                row.name,
                row.total(),
                row.whole,
                row.makeup,
                row.target
            ),
            (RowKind::Cap, None) => println!(
                "map-squares worst-batch: {label}: count {:<22} {:>9} / {:>9} (whole {:>9}, makeup {:>9})",
                row.name,
                row.total(),
                row.target,
                row.whole,
                row.makeup
            ),
            (RowKind::Cap, Some(note)) => println!(
                "map-squares worst-batch: {label}: count {:<22} {:>9} / {:>9} (whole {:>9}, makeup {:>9}; \
                 MISSING {:>9}: {note})",
                row.name,
                row.total(),
                row.target,
                row.whole,
                row.makeup,
                row.missing()
            ),
        }
    }
    for missing in Targets::NOT_IN_BATCH {
        println!("map-squares worst-batch: {label}: not in this batch: {missing}");
    }
    let total_cpu: Duration = profile.iter().map(|&(_, d)| d).sum();
    for &(slot, dt) in profile {
        println!("map-squares worst-batch: {label}: profile {:<24} {:>6.2} ms CPU", slot.name(), ms(dt));
    }
    println!(
        "map-squares worst-batch: {label}: profile {:<24} {:>6.2} ms CPU",
        "total (whole + makeups)",
        ms(total_cpu)
    );
    println!(
        "map-squares worst-batch: {label}: 3 whole lays split (separate run): \
         ways {:.2} ms, cuts {:.2} ms, walls & bores {:.2} ms, covers {:.2} ms, places {:.2} ms (sum {:.2} ms CPU)",
        ms(whole_lays.ways),
        ms(whole_lays.cuts),
        ms(whole_lays.walls_and_bores),
        ms(whole_lays.covers),
        ms(whole_lays.places),
        ms(whole_lays.total()),
    );
}

fn print_run_stats(label: &str, mode: &str, stats: &BatchStats, runs: usize) {
    let [ticks_made, behind, chunk_cpu] = stats.chunks;
    #[allow(clippy::cast_precision_loss)]
    let chunk_ms = chunk_cpu as f64 / ticks_made.max(1) as f64 / 1e6;
    let flush_desc = match mode {
        "W=2 no-flush" => {
            format!("warm runs (initial {} MiB flush only, no verdict)", COLD_FLUSH_BYTES / (1024 * 1024))
        }
        _ => format!("cold runs ({} MiB flush)", COLD_FLUSH_BYTES / (1024 * 1024)),
    };
    let extra = match mode {
        "W=2" => format!(
            "; flush delayed {} hand-outs (square on time), square overran {} (max flush {:.2} ms, max queue wait {:.2} ms)",
            stats.flush_delayed,
            stats.square_overran,
            ms(stats.max_flush),
            ms(stats.max_queue_wait),
        ),
        "W=2 no-flush" => {
            format!("; square overran {} (max queue wait {:.2} ms)", stats.square_overran, ms(stats.max_queue_wait))
        }
        _ => String::new(),
    };
    println!(
        "map-squares worst-batch: {label} ({mode}): {runs} {flush_desc}: \
         wall median {:.2} ms, p99 {:.2} ms, slowest {:.2} ms; \
         CPU median {:.2} ms, p99 {:.2} ms, slowest {:.2} ms; \
         overlapping chunks behind {behind} of {ticks_made} ticks ({chunk_ms:.2} ms CPU/tick){extra}",
        ms(stats.wall[0]),
        ms(stats.wall[1]),
        ms(stats.wall[2]),
        ms(stats.cpu[0]),
        ms(stats.cpu[1]),
        ms(stats.cpu[2]),
    );
}

fn print_verdict(label: &str, mode: &str, budget: Duration, stats: &BatchStats, control: [u64; 3]) {
    let [ticks_made, behind, _] = stats.chunks;
    let [ctrl_made, ctrl_behind, _] = control;
    if ctrl_behind > 0 {
        println!(
            "map-squares worst-batch: {label} ({mode}): VERDICT: NOT KNOWN \
             (chunk-only control had {ctrl_behind} of {ctrl_made} late ticks; \
             slowest wall {:.2} ms vs {:.2} ms; overlapping chunks behind {behind}/{ticks_made})",
            ms(stats.wall[2]),
            ms(budget),
        );
        return;
    }
    let fits = stats.wall[2] <= budget && behind == 0;
    if fits {
        println!(
            "map-squares worst-batch: {label} ({mode}): VERDICT: FITS \
             (slowest wall {:.2} ms <= {:.2} ms; overlapping chunks behind 0/{ticks_made}, control 0/{ctrl_made})",
            ms(stats.wall[2]),
            ms(budget),
        );
    } else {
        let mut why = Vec::new();
        if stats.wall[2] > budget {
            why.push(format!("slowest wall {:.2} ms > {:.2} ms", ms(stats.wall[2]), ms(budget)));
        }
        if behind > 0 {
            why.push(format!(
                "{behind} of {ticks_made} overlapping chunk ticks late vs 0 of {ctrl_made} in chunk-only control"
            ));
        }
        println!("map-squares worst-batch: {label} ({mode}): VERDICT: DISPROVED ({})", why.join("; "));
    }
}

fn print_one_land_cost(cmd_tx: &mpsc::Sender<WorkerCmd>, reply_rx: &mpsc::Receiver<WorkerReply>) {
    cmd_tx.send(WorkerCmd::OneLand).expect("send one land");
    let WorkerReply::Lands(mut land_times) = reply_rx.recv().expect("recv lands") else {
        panic!("unexpected reply to OneLand");
    };
    land_times.sort_unstable();
    let [least, p10, p50, p90, most] = [0.0, 0.1, 0.5, 0.9, 1.0].map(|at| percentile(&land_times, at).as_nanos());
    println!(
        "map-squares worst-batch: one land (adversarial 8-country blend=1024 + start fade): \
         median {p50} ns over {BATCHES} batches of {BATCH} (min {least}, p10 {p10}, p90 {p90}, max {most})"
    );
}

fn run_chunk_only_control(chunks: &Chunks, results: &[(&str, BatchStats, BatchStats)], runs: usize) -> [u64; 3] {
    let min_ctrl = ticks(ONE_WORKER_BUDGET_TICKS) * u32::try_from(runs).expect("runs");
    let max_ctrl = ticks(ONE_WORKER_BUDGET_TICKS * 3) * u32::try_from(runs).expect("runs");
    let ctrl_dur =
        results.iter().flat_map(|(_, s1, s2)| [s1.span, s2.span]).max().unwrap_or(min_ctrl).clamp(min_ctrl, max_ctrl);
    let ctrl_start = Instant::now(); // wall: measure
    std::thread::sleep(ctrl_dur); // wall: pace
    let ctrl_end = Instant::now(); // wall: measure
    chunks.drain_past(ctrl_end);
    let control = chunks.overlapping(&[(ctrl_start, ctrl_end)]);
    let [ctrl_made, ctrl_behind, ctrl_cpu] = control;
    #[allow(clippy::cast_precision_loss)]
    let ctrl_ms = ctrl_cpu as f64 / ctrl_made.max(1) as f64 / 1e6;
    println!(
        "map-squares worst-batch: chunk-only control ({:.2} s): behind {ctrl_behind} of {ctrl_made} ticks \
         ({ctrl_ms:.2} ms CPU/tick)",
        ctrl_dur.as_secs_f64()
    );
    control
}

/// Runs the real-squares worst batch for `STEP_3` and `STEP_3_SIMPLE` on one worker (`66.67 ms`) and
/// two workers at once (`133.33 ms`, design reserve), beside a 6-chunk/tick worker and a matched
/// chunk-only control. Judged on the reference machine (`rob1`), never on a loaded build host.
/// Run by name through `scripts/world.sh`: `--ignored --exact map_squares::worst_batch`.
#[test]
#[ignore = "a measurement, run by name through scripts/world.sh"]
fn worst_batch() {
    #[allow(clippy::disallowed_methods, reason = "a short run by hand")]
    let runs = std::env::var("MORK_MAP_RUNS").map_or(WORST_RUNS, |v| v.parse().expect("a number"));
    assert!(runs > 0, "a run makes at least one timed batch");
    let one_budget = ticks(ONE_WORKER_BUDGET_TICKS);
    let two_budget = ticks(TWO_WORKER_BUDGET_TICKS);
    println!(
        "map-squares worst-batch [{}]: {WORST_WARMUP} warmups + {runs} cold runs ({} MiB flush) beside \
         6 chunks/tick; W=1 disproved if slowest > {:.2} ms, W=2 (hand-out every {:.2} ms) disproved if \
         slowest > {:.2} ms, or any overlapping chunk is late (chunk-only control must have 0 late ticks, \
         else NOT KNOWN)",
        thread_cpu::CLOCK,
        COLD_FLUSH_BYTES / (1024 * 1024),
        ms(one_budget),
        ms(one_budget),
        ms(two_budget),
    );

    let (chunks, stop) = (Chunks::default(), AtomicBool::new(false));
    let (ask_a, take_a) = mpsc::channel::<WorkerCmd>();
    let (tell_a, hear_a) = mpsc::channel::<WorkerReply>();
    let (ask_b, take_b) = mpsc::channel::<WorkerCmd>();
    let (tell_b, hear_b) = mpsc::channel::<WorkerReply>();

    std::thread::scope(|scope| {
        let making = scope.spawn(|| chunks.make(&stop));
        let w0 = scope.spawn(move || worst_worker(&take_a, &tell_a));
        let w1 = scope.spawn(move || worst_worker(&take_b, &tell_b));

        let run_result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut results = Vec::with_capacity(2);
            for targets in [Targets::STEP_3, Targets::STEP_3_SIMPLE] {
                let label = targets.kind.label();
                let (slot0, prep0) = prepare_on_worker(&ask_a, &hear_a, &targets);
                let (slot1, prep1) = prepare_on_worker(&ask_b, &hear_b, &targets);
                assert_eq!(prep0.report.digest, prep1.report.digest, "{label}: workers diverged");

                ask_a.send(WorkerCmd::Profile(slot0)).expect("send profile");
                let WorkerReply::Profiled { phases, whole_lays } = hear_a.recv().expect("recv profile") else {
                    panic!("unexpected reply to Profile");
                };
                print_calibration_and_profile(label, &prep0, &phases, whole_lays);

                let stats_1w = run_one_worker(&ask_a, &hear_a, &chunks, slot0, prep0.report.digest, runs);
                print_run_stats(label, "W=1", &stats_1w, runs);

                let stats_2w = run_two_workers(
                    [&ask_a, &ask_b],
                    [&hear_a, &hear_b],
                    &chunks,
                    [slot0, slot1],
                    prep0.report.digest,
                    runs,
                    true,
                );
                print_run_stats(label, "W=2", &stats_2w, runs);

                let stats_2w_warm = run_two_workers(
                    [&ask_a, &ask_b],
                    [&hear_a, &hear_b],
                    &chunks,
                    [slot0, slot1],
                    prep0.report.digest,
                    runs,
                    false,
                );
                print_run_stats(label, "W=2 no-flush", &stats_2w_warm, runs);

                results.push((label, stats_1w, stats_2w));
            }
            print_one_land_cost(&ask_a, &hear_a);
            results
        }));

        let _ = ask_a.send(WorkerCmd::Stop);
        let _ = ask_b.send(WorkerCmd::Stop);
        let w0_res = w0.join();
        let w1_res = w1.join();

        let results = match run_result {
            Ok(res) => res,
            Err(panic) => {
                stop.store(true, Relaxed);
                making.join().expect("chunk worker exited cleanly");
                w0_res.expect("worker 0 exited cleanly");
                w1_res.expect("worker 1 exited cleanly");
                std::panic::resume_unwind(panic);
            }
        };
        w0_res.expect("worker 0 exited cleanly");
        w1_res.expect("worker 1 exited cleanly");

        // Chunk-only control of matched length with zero square workers running (Finding 6).
        let control = run_chunk_only_control(&chunks, &results, runs);
        stop.store(true, Relaxed);
        making.join().expect("chunk worker exited cleanly");
        for (label, stats_1w, stats_2w) in &results {
            print_verdict(label, "W=1", one_budget, stats_1w, control);
            print_verdict(label, "W=2", two_budget, stats_2w, control);
        }
    });
}
