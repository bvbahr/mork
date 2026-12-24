//! The costliest squares of the world's map (`mork_core::world::map::costliest`, task/map-squares), timed as the slice
//! will run them, and what a land costs. A thread that builds squares and nothing else is handed the 32 named ones
//! every P ticks, beside one that makes surface chunks as fast as a server sends them; a square is late if it is not
//! there 3P ticks after its hand-out, waiting counted, and each is held against its row, outside its time, so that no
//! other work is timed under its name. A wall time, as what waits for a square waits on the wall, with the thread's
//! CPU beside it. The limits are printed as verdicts and nothing is asserted on them: the run is judged on the
//! reference machine. `MORK_MAP_PASSES` shortens a run by hand. One run a process, by name through
//! `scripts/world.sh`: `--ignored --exact map_squares::bench`.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

use mork_core::thread_cpu;
use mork_core::world::ChunkPos;
use mork_core::world::chunk::air;
use mork_core::world::coords::SHIFT;
use mork_core::world::map::costliest::{CASES, Case, Content};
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
