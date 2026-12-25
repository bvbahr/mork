//! The costliest squares of the world's map (`mork_core::world::map::costliest`, task/map-squares), timed as the slice
//! will run them, and what a land costs. A thread that builds squares and nothing else is handed the 32 named ones
//! every P ticks, beside one that makes surface chunks as fast as a server sends them; a square is late if it is not
//! there 3P ticks after its hand-out, waiting counted, and each is held against its row, outside its time, so that no
//! other work is timed under its name. A wall time, as what waits for a square waits on the wall, with the thread's
//! CPU beside it. The limits are printed as verdicts and nothing is asserted on them: the run is judged on the
//! reference machine. `MORK_MAP_PASSES` shortens a run by hand. One run a process, by name through
//! `scripts/world.sh`: `--ignored --exact map_squares::bench`.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use mork_core::thread_cpu;
use mork_core::world::ChunkPos;
use mork_core::world::chunk::air;
use mork_core::world::coords::SHIFT;
use mork_core::world::map::costliest::{CASES, Case, Content};
use mork_core::world::map::worst_batch::{Plan as WorstPlan, Prepared as WorstPrepared, Targets, WorkGroup};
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
/// Worst-batch warmup and timed run counts, cold-flush working set (32 MiB), and disproof budget (2/30 s).
const WORST_WARMUP: usize = 2;
const WORST_RUNS: usize = 160;
const COLD_FLUSH_BYTES: usize = 32 * 1024 * 1024;
const WORST_BUDGET_TICKS: u32 = 2;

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

/// What the chunk thread has done so far.
#[derive(Default)]
struct Chunks {
    ticks: AtomicU64,
    /// Ticks whose chunks were not made by the next one.
    behind: AtomicU64,
    cpu_ns: AtomicU64,
}

impl Chunks {
    fn read(&self) -> [u64; 3] {
        [&self.ticks, &self.behind, &self.cpu_ns].map(|count| count.load(Relaxed))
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
            self.cpu_ns.fetch_add(cpu, Relaxed);
            self.ticks.fetch_add(1, Relaxed);
            // wall: measure
            if Instant::now() > due + ticks(1) {
                self.behind.fetch_add(1, Relaxed);
            }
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

enum WorkerCmd {
    Prepare(Box<Targets>),
    Flush,
    Run(usize),
    Profile(usize),
    OneLand,
    Stop,
}

enum WorkerReply {
    Prepared { slot: usize, prepared: Box<WorstPrepared> },
    Flushed,
    Done { digest: u64, cpu: Duration },
    Profiled(Box<[(WorkGroup, Duration); 12]>),
    Lands(Vec<Duration>),
}

struct BatchStats {
    wall: [Duration; 3],
    cpu: [Duration; 3],
    chunks: [u64; 3],
}

fn worst_worker(cmd_rx: &mpsc::Receiver<WorkerCmd>, reply_tx: &mpsc::Sender<WorkerReply>) {
    let mut plan = WorstPlan::new();
    let mut prepared_slots: Vec<WorstPrepared> = Vec::new();
    // Touch every page with a non-zero pattern at startup so the OS backs all 32 MiB with physical RAM.
    let mut flush_buf: Vec<u8> =
        (0..COLD_FLUSH_BYTES).map(|i| i.to_le_bytes()[0].wrapping_mul(131).wrapping_add(17)).collect();
    for cmd in cmd_rx {
        match cmd {
            WorkerCmd::Prepare(targets) => {
                let prep = plan.prepare(&targets);
                let slot = prepared_slots.len();
                prepared_slots.push(prep.clone());
                reply_tx.send(WorkerReply::Prepared { slot, prepared: Box::new(prep) }).expect("reply prepared");
            }
            WorkerCmd::Flush => {
                let mut sum = 0u64;
                for b in flush_buf.iter_mut().step_by(64) {
                    *b = b.wrapping_add(1);
                    sum = sum.wrapping_add(u64::from(*b));
                }
                std::hint::black_box(sum);
                reply_tx.send(WorkerReply::Flushed).expect("reply flushed");
            }
            WorkerCmd::Run(slot) => {
                let cpu = thread_cpu::used();
                let digest = plan.run_uncounted(&prepared_slots[slot]);
                let cpu = cpu_since(cpu);
                std::hint::black_box(digest);
                reply_tx.send(WorkerReply::Done { digest, cpu }).expect("reply done");
            }
            WorkerCmd::Profile(slot) => {
                let times = plan.profile_groups(&prepared_slots[slot], thread_cpu::used);
                reply_tx.send(WorkerReply::Profiled(Box::new(times))).expect("reply profiled");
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

fn run_queued_batch(
    cmd_tx: &mpsc::Sender<WorkerCmd>,
    reply_rx: &mpsc::Receiver<WorkerReply>,
    chunks: &Chunks,
    slot: usize,
    expected_digest: u64,
    runs: usize,
) -> BatchStats {
    let mut walls = Vec::with_capacity(runs);
    let mut cpus = Vec::with_capacity(runs);
    let mut chunk_before = [0u64; 3];
    for i in 0..WORST_WARMUP + runs {
        if i == WORST_WARMUP {
            chunk_before = chunks.read();
        }
        cmd_tx.send(WorkerCmd::Flush).expect("send flush");
        assert!(matches!(reply_rx.recv().expect("recv flushed"), WorkerReply::Flushed));
        let began = Instant::now(); // wall: measure
        cmd_tx.send(WorkerCmd::Run(slot)).expect("send run");
        let WorkerReply::Done { digest, cpu } = reply_rx.recv().expect("recv done") else {
            panic!("unexpected worker reply to Run");
        };
        let wall = began.elapsed(); // wall: measure
        assert_eq!(digest, expected_digest, "uncounted batch digest differed from counted calibration");
        if i >= WORST_WARMUP {
            walls.push(wall);
            cpus.push(cpu);
        }
    }
    let chunk_after = chunks.read();
    let chunk_delta = std::array::from_fn(|i| chunk_after[i] - chunk_before[i]);
    walls.sort_unstable();
    cpus.sort_unstable();
    BatchStats {
        wall: [percentile(&walls, 0.5), percentile(&walls, 0.99), percentile(&walls, 1.0)],
        cpu: [percentile(&cpus, 0.5), percentile(&cpus, 0.99), percentile(&cpus, 1.0)],
        chunks: chunk_delta,
    }
}

fn print_table_report(label: &str, prep: &WorstPrepared, stats: &BatchStats, runs: usize) {
    assert!(prep.report.branches.all_held(), "{label}: dearest branches missed: {:?}", prep.report.branches.failures());
    for row in prep.report.rows() {
        assert!(row.count >= row.target, "{label}: {} fell short ({} < {})", row.name, row.count, row.target);
        println!(
            "map-squares worst-batch: {label}: count {:<22} {:>9} / {:>9} (added {:>9})",
            row.name, row.count, row.target, row.added
        );
    }
    for missing in Targets::NOT_IN_BATCH {
        println!("map-squares worst-batch: {label}: not in this batch: {missing}");
    }
    let [made, behind, chunk_cpu] = stats.chunks;
    #[allow(clippy::cast_precision_loss)]
    let chunk_ms = chunk_cpu as f64 / made.max(1) as f64 / 1e6;
    let budget = ticks(WORST_BUDGET_TICKS);
    println!(
        "map-squares worst-batch: {label}: {runs} cold runs (+{WORST_WARMUP} warmup, {} MiB flush): \
         wall median {:.2} ms, p99 {:.2} ms, slowest {:.2} ms; \
         CPU median {:.2} ms, p99 {:.2} ms, slowest {:.2} ms; \
         chunks behind {behind} of {made} ticks ({chunk_ms:.2} ms CPU/tick)",
        COLD_FLUSH_BYTES / (1024 * 1024),
        ms(stats.wall[0]),
        ms(stats.wall[1]),
        ms(stats.wall[2]),
        ms(stats.cpu[0]),
        ms(stats.cpu[1]),
        ms(stats.cpu[2]),
    );
    let fits = stats.wall[2] <= budget && behind == 0;
    if fits {
        println!(
            "map-squares worst-batch: {label}: VERDICT: FITS (slowest wall {:.2} ms <= {:.2} ms and 0 of {made} chunks late)",
            ms(stats.wall[2]),
            ms(budget),
        );
    } else {
        let mut why = Vec::new();
        if stats.wall[2] > budget {
            why.push(format!("slowest wall {:.2} ms > {:.2} ms", ms(stats.wall[2]), ms(budget)));
        }
        if behind > 0 {
            why.push(format!("{behind} of {made} chunk ticks came late"));
        }
        println!("map-squares worst-batch: {label}: VERDICT: DISPROVED ({})", why.join("; "));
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

fn measure_halving_top_five(
    cmd_tx: &mpsc::Sender<WorkerCmd>,
    reply_rx: &mpsc::Receiver<WorkerReply>,
    chunks: &Chunks,
    step3_slot: usize,
    step3_stats: &BatchStats,
    runs: usize,
) {
    cmd_tx.send(WorkerCmd::Profile(step3_slot)).expect("send profile");
    let WorkerReply::Profiled(mut ranked) = reply_rx.recv().expect("recv profile") else {
        panic!("unexpected reply to Profile");
    };
    ranked.sort_by_key(|a| std::cmp::Reverse(a.1));
    for (rank, (group, dt)) in ranked.iter().enumerate() {
        println!("map-squares worst-batch: step 3 phase {:>2}: {:<22} {:.2} ms CPU", rank + 1, group.name(), ms(*dt));
    }
    for (rank, &(group, _)) in ranked.iter().take(5).enumerate() {
        let halved_targets = Targets::STEP_3.halve(group);
        let (slot, prep) = prepare_on_worker(cmd_tx, reply_rx, &halved_targets);
        for row in prep.report.rows() {
            assert!(
                row.count >= row.target,
                "halving {}: {} fell short ({} < {})",
                group.name(),
                row.name,
                row.count,
                row.target
            );
        }
        let stats = run_queued_batch(cmd_tx, reply_rx, chunks, slot, prep.report.digest, runs);
        let [made, behind, _] = stats.chunks;
        println!(
            "map-squares worst-batch: halve #{} ({}): \
             wall med {:.2} ms (saves {:+.2} ms), p99 {:.2} ms, slowest {:.2} ms (saves {:+.2} ms); \
             CPU med {:.2} ms (saves {:+.2} ms), slowest {:.2} ms; chunks behind {behind} of {made}",
            rank + 1,
            group.name(),
            ms(stats.wall[0]),
            ms(step3_stats.wall[0]) - ms(stats.wall[0]),
            ms(stats.wall[1]),
            ms(stats.wall[2]),
            ms(step3_stats.wall[2]) - ms(stats.wall[2]),
            ms(stats.cpu[0]),
            ms(step3_stats.cpu[0]) - ms(stats.cpu[0]),
            ms(stats.cpu[2]),
        );
    }
}

/// Runs the assembled worst-case batch over the generator's own functions for today's caps and Step 3's
/// planned caps, prints one-land cost in the adversarial map, and measures halving each of the dearest
/// five kinds of work on Step 3. Judged on the reference machine (`rob1`), never on a loaded build host.
/// Run by name through `scripts/world.sh`: `--ignored --exact map_squares::worst_batch`.
#[test]
#[ignore = "a measurement, run by name through scripts/world.sh"]
fn worst_batch() {
    #[allow(clippy::disallowed_methods, reason = "a short run by hand")]
    let runs = std::env::var("MORK_MAP_RUNS").map_or(WORST_RUNS, |v| v.parse().expect("a number"));
    assert!(runs > 0, "a run makes at least one timed batch");
    println!(
        "map-squares worst-batch [{}]: {WORST_WARMUP} warmups + {runs} cold queued runs ({} MiB flush) \
         beside 6 chunks/tick; disproved if slowest wall > {:.2} ms or any chunk tick is late",
        thread_cpu::CLOCK,
        COLD_FLUSH_BYTES / (1024 * 1024),
        ms(ticks(WORST_BUDGET_TICKS)),
    );

    let (chunks, stop) = (Chunks::default(), AtomicBool::new(false));
    let (cmd_tx, cmd_rx) = mpsc::channel::<WorkerCmd>();
    let (reply_tx, reply_rx) = mpsc::channel::<WorkerReply>();

    std::thread::scope(|scope| {
        let making = scope.spawn(|| chunks.make(&stop));
        let worker = scope.spawn(move || worst_worker(&cmd_rx, &reply_tx));

        let run_result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let (today_slot, today_prep) = prepare_on_worker(&cmd_tx, &reply_rx, &Targets::TODAY);
            let today_stats = run_queued_batch(&cmd_tx, &reply_rx, &chunks, today_slot, today_prep.report.digest, runs);
            print_table_report("today", &today_prep, &today_stats, runs);

            let (step3_slot, step3_prep) = prepare_on_worker(&cmd_tx, &reply_rx, &Targets::STEP_3);
            let step3_stats = run_queued_batch(&cmd_tx, &reply_rx, &chunks, step3_slot, step3_prep.report.digest, runs);
            print_table_report("step 3", &step3_prep, &step3_stats, runs);

            print_one_land_cost(&cmd_tx, &reply_rx);
            measure_halving_top_five(&cmd_tx, &reply_rx, &chunks, step3_slot, &step3_stats, runs);
        }));

        let _ = cmd_tx.send(WorkerCmd::Stop);
        stop.store(true, Relaxed);
        let worker_res = worker.join();
        making.join().expect("chunk worker exited cleanly");
        worker_res.expect("worst-batch worker exited cleanly");
        if let Err(panic) = run_result {
            std::panic::resume_unwind(panic);
        }
    });
}
