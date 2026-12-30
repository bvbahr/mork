//! A whole square's worst case (task/square-table): its list, its `Past` and its placed buildings, timed
//! apart, for two worst batches and for the base game's 20 dearest squares on the new ground. Then what the
//! placement did, stage by stage, what each kind of its work costs, and counts times prices held against the
//! time taken. No time is asserted.
//!
//! A worst batch is three things made one after another from a cold cache, which no one square holds at once:
//! the worst list of `worst_batch`, [`PastBound`] (four side surveys started anew and 48 roads laid, more than
//! any square found asks) and the buildings of a `worst_square`: the one where buildings stand, and the one
//! where no try succeeds.
//!
//! It is run in turn: squares alone, on one thread; the chunks of [`Chunks`] alone, as a control; squares
//! beside those loads; a worst square on a squares' thread and another on a generation worker, as a
//! client's stray, with the loads coming in the middle; and two workers handed different squares at the paced
//! rate, beside the loads. One run a process:
//! `scripts/world.sh --ignored --exact map_squares::whole::whole_square`; `MORK_MAP_RUNS` shortens it, and
//! `MORK_MAP_OUTWORKS=1` puts a porch and a chimney on every plan, the worst squares' and the game's.

use std::cmp::Reverse;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use mork_core::world::buildings::CompiledLibrary;
use mork_core::world::ground::prices::{self, Kind, Price};
use mork_core::world::map::worst_square::{self, Fails, Openings, Shape};
use mork_core::world::map::{Square, worst_batch::PastBound};
use mork_core::world::square_tally::{self, Part, STAGES, Stage, Tally, WORKS, Work};

use super::*;

/// Timed runs of a worst batch, and of each of the game's squares.
const WORST: usize = 40;
const BASE: usize = 8;
/// The game's squares kept, and where they are sought: seeds 1 to this, squares this far either way.
const DEAREST: usize = 20;
const SEEDS: u64 = 4;
const REACH: i64 = 16;
/// How long the chunks run alone.
const CONTROL: Duration = Duration::from_secs(20);
const BUDGET: Duration = Duration::from_micros(66_667);
/// The worst maps, by the name they print under.
const WORSTS: [(&str, Shape, (u64, Square)); 2] = [
    ("worst standing", Shape::standing(), worst_square::STANDING_AT),
    ("worst failing", Shape::failing(), worst_square::FAILING_AT),
];
const STAGE_NAMES: [&str; STAGES] = [
    "settle",
    "lone-spot",
    "bounds",
    "ground",
    "access",
    "strips",
    "final-bounds",
    "gap",
    "road",
    "stood",
    "list-lone",
    "past-search",
    "past-start",
    "past-lay",
];
const WORK_NAMES: [&str; WORKS] = [
    "columns",
    "road-tread",
    "voxel-samples",
    "strip-ground",
    "comparisons",
    "road-clear",
    "past-links",
    "past-missing",
    "past-starts",
    "past-laid",
    "past-rejected",
    "lone-tries",
    "door-boxes",
];

#[derive(Clone, Copy)]
enum Job {
    /// An index into [`WORSTS`].
    Worst(usize),
    /// An index into the game's dearest squares.
    Base(usize),
}

impl Job {
    fn name(self) -> String {
        match self {
            Self::Worst(at) => WORSTS[at].0.to_string(),
            Self::Base(at) => format!("base {}", at + 1),
        }
    }

    /// The job's place among all of them.
    fn index(self) -> usize {
        match self {
            Self::Worst(at) => at,
            Self::Base(at) => WORSTS.len() + at,
        }
    }
}

#[derive(Clone, Copy)]
struct Made {
    /// List, `Past`, buildings and the whole.
    times: [Duration; 4],
    digest: u64,
    /// When the work itself began and ended, the flush before it aside.
    began: Instant,
    done: Instant,
}

fn clock() -> Option<Duration> {
    thread_cpu::used()
}

/// Makes `square` from nothing, as production does, under a tally.
fn build(map: &Map, seed: u64, square: Square, detail: bool) -> (Tally, Duration, u64) {
    let squares = TestSquares::new(map.clone(), seed);
    square_tally::start(clock, detail);
    let began = Instant::now(); // wall: measure
    squares.make(square);
    let wall = Instant::now().saturating_duration_since(began); // wall: measure
    let tally = square_tally::take();
    let digest = squares.read(square, |built| {
        let mut hasher = DefaultHasher::new();
        format!("{:?} {:?}", built.buildings, built.doors).hash(&mut hasher);
        built.buildings.len().hash(&mut hasher);
        hasher.finish()
    });
    (tally, wall, digest)
}

struct Maker {
    plan: Box<WorstPlan>,
    prepared: WorstPrepared,
    past: PastBound,
    worst: [Map; 2],
    game: Map,
    outworks: bool,
    dearest: Vec<(u64, Square)>,
    flush: Vec<u8>,
}

impl Maker {
    fn new(game: Map, outworks: bool, dearest: Vec<(u64, Square)>) -> Self {
        let mut plan = Box::new(WorstPlan::new());
        let prepared = plan.prepare(&Targets::PROVEN);
        assert!(prepared.report.witnesses.all_held(), "the worst list is not the one `worst_batch` names");
        let past = plan.prepare_past_bound();
        let worst = WORSTS.map(|(_, shape, _)| worst_square::map(Shape { outworks, ..shape }));
        let flush = (0..COLD_FLUSH_BYTES).map(|i| i.to_le_bytes()[0].wrapping_mul(131).wrapping_add(17)).collect();
        Self { plan, prepared, past, worst, game, outworks, dearest, flush }
    }

    fn make(&mut self, job: Job) -> Made {
        flush_cold(&mut self.flush);
        let began = Instant::now(); // wall: measure
        let (times, digest) = match job {
            Job::Worst(at) => {
                let list = self.plan.run_uncounted(&self.prepared);
                let listed = Instant::now(); // wall: measure
                let (_, laid) = self.plan.past_bound(&self.past);
                let past = Instant::now().saturating_duration_since(listed); // wall: measure
                let list_time = listed.saturating_duration_since(began); // wall: measure
                let (seed, square) = WORSTS[at].2;
                let (tally, _, built) = build(&self.worst[at], seed, square, false);
                let buildings = tally.part[Part::Buildings as usize];
                let mut hasher = DefaultHasher::new();
                (list, laid.asked, laid.roads, built).hash(&mut hasher);
                ([list_time, past, buildings, list_time + past + buildings], hasher.finish())
            }
            Job::Base(at) => {
                let (seed, square) = self.dearest[at];
                let (tally, wall, digest) = build(&self.game, seed, square, false);
                let [list, past, buildings] = tally.part;
                ([list, past, buildings, wall], digest)
            }
        };
        let done = Instant::now(); // wall: measure
        Made { times, digest, began, done }
    }
}

/// The game's dearest squares by counted work: the list's lands, and every piece of work the tally counts.
fn dearest(game: &Map) -> Vec<(u64, u64, Square)> {
    let (mut builder, mut list) = (Box::new(Builder::new()), Box::new(List::new()));
    let mut all = Vec::new();
    for seed in 1..=SEEDS {
        for x in -REACH..REACH {
            for z in -REACH..REACH {
                let lands = u64::from(builder.build(game, seed, [x, z], &mut list).lands());
                let (tally, ..) = build(game, seed, [x, z], true);
                let work: u64 = tally.work.iter().flatten().sum();
                all.push((lands + work, seed, [x, z]));
            }
        }
    }
    all.sort_unstable_by_key(|&(score, seed, square)| (Reverse(score), seed, square));
    all.truncate(DEAREST);
    all
}

fn spread(mut of: Vec<Duration>) -> String {
    of.sort_unstable();
    format!(
        "median {:>8.2} ms, p99 {:>8.2} ms, worst {:>8.2} ms",
        ms(percentile(&of, 0.5)),
        ms(percentile(&of, 0.99)),
        ms(percentile(&of, 1.0))
    )
}

fn over(of: &[Duration]) -> String {
    format!("over 66.67 ms: {} of {}", of.iter().filter(|&&d| d > BUDGET).count(), of.len())
}

fn print_times(label: &str, made: &[Made]) {
    for (part, name) in ["list", "past", "buildings", "whole"].into_iter().enumerate() {
        let of: Vec<Duration> = made.iter().map(|one| one.times[part]).collect();
        let tail = if name == "whole" { format!(", {}", over(&of)) } else { String::new() };
        println!("map-squares whole: {label}: {name:<9} {}{tail}", spread(of));
    }
}

/// Every job must make the same square on every thread and in every run.
fn same(digests: &mut [Option<u64>], job: Job, made: &Made) {
    let first = *digests[job.index()].get_or_insert(made.digest);
    assert_eq!(made.digest, first, "{}: a run made another square", job.name());
}

fn print_late(label: &str, chunks: &Chunks, intervals: &[(Instant, Instant)]) {
    chunks.drain_past(intervals.iter().map(|&(_, done)| done).max().expect("runs"));
    let [ticked, behind, cpu] = chunks.overlapping(intervals);
    #[allow(clippy::cast_precision_loss, reason = "a short run")]
    let tick_ms = cpu as f64 / ticked.max(1) as f64 / 1e6;
    println!("map-squares whole: {label}: chunks late on {behind} of {ticked} ticks ({tick_ms:.2} ms CPU/tick)");
}

/// One thread's runs, back to back; the intervals its work took.
fn one_thread(
    label: &str,
    maker: &mut Maker,
    jobs: &[(Job, usize)],
    digests: &mut [Option<u64>],
) -> Vec<(Instant, Instant)> {
    let mut intervals = Vec::new();
    let mut all_base = Vec::new();
    for &(job, runs) in jobs {
        let mut made = Vec::new();
        for run in 0..WORST_WARMUP + runs {
            let one = maker.make(job);
            same(digests, job, &one);
            if run >= WORST_WARMUP {
                intervals.push((one.began, one.done));
                made.push(one);
            }
        }
        print_times(&format!("{label}, {}", job.name()), &made);
        if matches!(job, Job::Base(_)) {
            all_base.extend(made);
        }
    }
    print_times(&format!("{label}, base, all of the dearest"), &all_base);
    intervals
}

/// A worst square on a squares' thread and another on a generation worker, as a client's stray asks of it,
/// started together: the loads' thread is left to make every chunk that comes while they run.
fn stray(makers: &mut [Maker; 2], chunks: &Chunks, runs: usize, digests: &mut [Option<u64>]) {
    let (mut squares, mut strays, mut waits) = (Vec::new(), Vec::new(), Vec::new());
    let mut intervals = Vec::new();
    for run in 0..runs {
        let jobs = [Job::Worst(run % 2), Job::Worst((run + 1) % 2)];
        let [own, other] = std::thread::scope(|scope| {
            let [first, second] = makers;
            let own = scope.spawn(move || first.make(jobs[0]));
            let other = scope.spawn(move || second.make(jobs[1]));
            [own, other].map(|one| one.join().expect("a thread"))
        });
        same(digests, jobs[0], &own);
        same(digests, jobs[1], &other);
        chunks.drain_past(other.done);
        let log = chunks.log.lock().expect("chunk log");
        let within = log.iter().filter(|tick| tick.due >= other.began && tick.due <= other.done);
        waits.extend(within.map(|tick| tick.done.saturating_duration_since(tick.due))); // wall: measure
        drop(log);
        intervals.push((other.began, other.done));
        squares.push(own.done.saturating_duration_since(own.began)); // wall: measure
        strays.push(other.done.saturating_duration_since(other.began)); // wall: measure
    }
    assert!(!waits.is_empty(), "no load came while a stray was being made");
    println!("map-squares whole: stray: squares' thread's square  {}", spread(squares));
    println!("map-squares whole: stray: generation worker's stray {}", spread(strays));
    let tail = over(&waits);
    println!(
        "map-squares whole: stray: {} ticks' loads came during a stray, hand-out to done {}, {tail}",
        waits.len(),
        spread(waits.clone())
    );
    print_late("stray", chunks, &intervals);
}

/// Two workers, handed one square of `jobs` in turn every two ticks, `count` in all.
fn paced_two(
    label: &str,
    makers: &mut [Maker; 2],
    chunks: &Chunks,
    jobs: &[Job],
    count: usize,
    digests: &mut [Option<u64>],
) {
    let (hand, take) = mpsc::channel::<(Job, Instant)>();
    let (tell, hear) = mpsc::channel::<(Job, Instant, Duration, Made)>();
    let take = Mutex::new(take);
    let start = Instant::now(); // wall: measure
    let made: Vec<(Job, Instant, Duration, Made)> = std::thread::scope(|scope| {
        for maker in makers {
            let (take, tell) = (&take, tell.clone());
            scope.spawn(move || {
                loop {
                    let next = take.lock().expect("the queue").recv();
                    let Ok((job, due)) = next else { return };
                    let taken = Instant::now(); // wall: measure
                    let made = maker.make(job);
                    // The flush stands for the cache's coldness, not for work the square waits on.
                    let flushed = made.began.saturating_duration_since(taken); // wall: measure
                    tell.send((job, due, flushed, made)).expect("the run is heard");
                }
            });
        }
        drop(tell);
        for k in 0..count {
            let due = start + ticks(2 * u32::try_from(k).expect("a short run"));
            std::thread::sleep(due.saturating_duration_since(Instant::now())); // wall: pace
            hand.send((jobs[k % jobs.len()], due)).expect("the workers take squares");
        }
        drop(hand);
        hear.iter().collect()
    });
    for (job, _, _, one) in &made {
        same(digests, *job, one);
    }
    let there: Vec<Duration> = made
        .iter()
        .map(|(_, due, flushed, one)| one.done.saturating_duration_since(*due).saturating_sub(*flushed)) // wall: measure
        .collect();
    let own: Vec<Duration> = made.iter().map(|(.., one)| one.times[3]).collect();
    println!("map-squares whole: {label}: making   {}, {}", spread(own.clone()), over(&own));
    println!("map-squares whole: {label}: from hand-out {}, {}", spread(there.clone()), over(&there));
    let end = made.iter().map(|(.., one)| one.done).max().expect("runs");
    print_late(label, chunks, &[(start, end)]);
}

fn print_tally(label: &str, tally: &Tally) {
    let stood = tally.ended[Stage::Stood as usize];
    let tries: u64 = tally.ended.iter().sum();
    let [outside_place, outside_square, lone_spot] = tally.refused;
    let ended: Vec<String> =
        (0..STAGES).filter(|&s| tally.ended[s] > 0).map(|s| format!("{} {}", STAGE_NAMES[s], tally.ended[s])).collect();
    println!(
        "map-squares whole: {label}: tries {tries}, stood {stood}, ended [{}]; spots given up before a try: \
         outside place {outside_place}, outside square {outside_square}, no lone spot {lone_spot}",
        ended.join(", ")
    );
    for (stage, stage_name) in STAGE_NAMES.iter().enumerate() {
        let work: Vec<String> = (0..WORKS)
            .filter(|&w| tally.work[stage][w] > 0)
            .map(|w| format!("{} {}", WORK_NAMES[w], tally.work[stage][w]))
            .collect();
        if !work.is_empty() || !tally.stage[stage].is_zero() {
            println!(
                "map-squares whole: {label}:   stage {stage_name:<12} {:>8.3} ms  {}",
                ms(tally.stage[stage]),
                work.join(", ")
            );
        }
    }
    println!(
        "map-squares whole: {label}: tries refused late (strips, final bounds, gap, road): {} columns, \
         footprint {:.3} ms, entrances {:.3} ms; tries whose walls alone were in the gap: {}, {} columns, \
         footprint {:.3} ms, entrances {:.3} ms",
        tally.late_columns,
        ms(tally.late_ground),
        ms(tally.late_access),
        tally.walled,
        tally.walled_columns,
        ms(tally.walled_ground),
        ms(tally.walled_access),
    );
}

fn total(tally: &Tally, work: Work) -> u64 {
    tally.work.iter().map(|stage| stage[work as usize]).sum()
}

#[allow(clippy::cast_precision_loss, reason = "counts far below 2^52")]
fn each(time: Duration, pieces: u64) -> f64 {
    time.as_secs_f64() * 1e9 / pieces.max(1) as f64
}

/// How many pieces of each priced kind a square's placement did.
fn counted(tally: &Tally, kind: Kind) -> u64 {
    match kind {
        Kind::Column => total(tally, Work::Column),
        Kind::StripGround => total(tally, Work::StripGround),
        // One cell is held against its tread for every voxel asked of the roads.
        Kind::RoadTread | Kind::StripCell => total(tally, Work::RoadTread),
        Kind::VoxelSample => total(tally, Work::VoxelSample),
        Kind::Pair => tally.work[Stage::Strips as usize][Work::Comparison as usize],
        Kind::DoorBox => total(tally, Work::DoorBox),
        Kind::RoadClear => total(tally, Work::RoadClear),
        Kind::LoneTry => total(tally, Work::LoneTry),
    }
}

fn print_prices(label: &str, table: &[Price]) {
    for price in table {
        println!(
            "map-squares whole: price on {label}: {:<12} {:>9.1} ns each ({} pieces in {:.2} ms)",
            format!("{:?}", price.kind),
            each(price.time, price.ops),
            price.ops,
            ms(price.time)
        );
    }
}

/// Counts times prices, beside the buildings' time of the same square untallied.
fn formula(label: &str, on: &str, table: &[Price], tally: &Tally, measured: Duration) {
    let mut sum = 0.0;
    let mut parts = Vec::new();
    for price in table {
        let pieces = counted(tally, price.kind);
        #[allow(clippy::cast_precision_loss, reason = "counts far below 2^52")]
        let cost = pieces as f64 * each(price.time, price.ops) / 1e6;
        sum += cost;
        parts.push(format!("{:?} {pieces} = {cost:.2}", price.kind));
    }
    println!(
        "map-squares whole: formula, {label}, {on} prices: sum {sum:.2} ms, measured {:.2} ms, sum/measured \
         {:.2} [{}]",
        ms(measured),
        sum / ms(measured),
        parts.join(", ")
    );
}

/// Rounds of pricing and timing. Each round prices every kind and times every square once, so that a price
/// and the time it is held against come from the same stretch of the run.
const ROUNDS: usize = 5;

fn median(mut of: Vec<Duration>) -> Duration {
    of.sort_unstable();
    of[of.len() / 2]
}

/// The median of the rounds' prices, kind by kind.
fn median_prices(rounds: &[Vec<Price>]) -> Vec<Price> {
    (0..rounds[0].len())
        .map(|kind| {
            let time = median(rounds.iter().map(|round| round[kind].time).collect());
            Price { time, ..rounds[0][kind] }
        })
        .collect()
}

/// The worst square's buildings under each thing that could make them dearer or cheaper, one run each.
fn variants(outworks: bool) {
    let (seed, square) = worst_square::STANDING_AT;
    let base = Shape { outworks, ..Shape::standing() };
    // A side under 128 has no room for 64 doors.
    let gates = Shape { openings: Openings::FourGates, ..base };
    let of = [
        ("as taken", base),
        ("four long gates", gates),
        ("gates, 64 a side", Shape { side: 64, ..gates }),
        ("gates, 32 a side", Shape { side: 32, ..gates }),
        ("gates, 16 a side", Shape { side: 16, ..gates }),
        ("lone tries fail", Shape { fails: Fails::Lone, ..base }),
        ("every try fails", Shape { fails: Fails::Everything, ..base }),
    ];
    for (name, shape) in of {
        let map = worst_square::map(shape);
        let (tally, ..) = build(&map, seed, square, true);
        println!(
            "map-squares whole: variant {name:<17} buildings {:>8.2} ms; tries {}, stood {}, columns {}, \
             voxel samples {}, lone tries {}",
            ms(median(
                (0..ROUNDS).map(|_| build(&map, seed, square, false).0.part[Part::Buildings as usize]).collect()
            )),
            tally.ended.iter().sum::<u64>(),
            tally.ended[Stage::Stood as usize],
            total(&tally, Work::Column),
            total(&tally, Work::VoxelSample),
            total(&tally, Work::LoneTry),
        );
    }
}

/// `Past`: the bound and the dearest real one found, its search, restarts and lays timed apart.
fn profile_past(maker: &mut Maker) {
    let report = |label: &str, tally: &Tally, starts: u64, links: u64, lays: u64| {
        let of = |stage: Stage| tally.stage[stage as usize];
        println!(
            "map-squares whole: {label}: search {:.3} ms ({links} links, {:.0} ns each), survey starts {:.3} ms \
             ({starts}, {:.0} ns each), lays {:.3} ms ({lays}, {:.0} ns each)",
            ms(of(Stage::PastSearch)),
            each(of(Stage::PastSearch), links),
            ms(of(Stage::PastStart)),
            each(of(Stage::PastStart), starts),
            ms(of(Stage::PastLay)),
            each(of(Stage::PastLay), lays),
        );
    };

    square_tally::start(clock, true);
    square_tally::part(Some(Part::Past));
    let (_, laid) = maker.plan.past_bound(&maker.past);
    let tally = square_tally::take();
    assert_eq!(laid.asked, 48, "the bound lays all a `Past` holds");
    println!(
        "map-squares whole: past bound: 4 surveys started anew, {} lays asked ({} distinct links), {} roads",
        laid.asked, laid.distinct, laid.roads
    );
    report("past bound", &tally, 4, laid.distinct as u64, laid.asked as u64);

    let (map, seed, square) = maker.plan.past_real();
    let (mut builder, mut list) = (Box::new(Builder::new()), Box::new(List::new()));
    square_tally::start(clock, true);
    let past = builder.build_with_past(&map, seed, square, &mut list);
    let tally = square_tally::take();
    std::hint::black_box(&past);
    assert_eq!(total(&tally, Work::PastMissing), 1, "the dearest real `Past` found has one link to lay");
    let lays = total(&tally, Work::PastLaid) + total(&tally, Work::PastRejected);
    let label = format!("past real (seed {seed}, square {square:?}, {lays} laid)");
    report(&label, &tally, total(&tally, Work::PastStart), total(&tally, Work::PastLink), lays);
}

/// What the placement did, stage by stage, what each kind of work costs, and the formula against the time.
fn profile(maker: &mut Maker, scored: &[(u64, u64, Square)]) {
    variants(maker.outworks);
    profile_past(maker);

    let mut squares: Vec<(String, Map, u64, Square)> = WORSTS
        .iter()
        .zip(&maker.worst)
        .map(|(&(name, _, (seed, sq)), map)| (name.into(), map.clone(), seed, sq))
        .collect();
    for (&(score, seed, square), at) in scored.iter().zip(1..) {
        let name = format!("base {at} (seed {seed}, square {square:?}, work {score})");
        squares.push((name, maker.game.clone(), seed, square));
    }
    let price = |at: usize| prices::measure(&squares[at].1, squares[at].2, squares[at].3, clock);
    let (mut worst, mut base, mut times) = (Vec::new(), Vec::new(), vec![Vec::new(); squares.len()]);
    for _ in 0..ROUNDS {
        worst.push(price(0));
        base.push(price(WORSTS.len()));
        for ((_, map, seed, square), of) in squares.iter().zip(&mut times) {
            of.push(build(map, *seed, *square, false).0.part[Part::Buildings as usize]);
        }
    }
    let (worst, base) = (median_prices(&worst), median_prices(&base));
    let times: Vec<Duration> = times.into_iter().map(median).collect();
    print_prices("the worst standing square", &worst);
    print_prices("the game's dearest square", &base);

    let (mut builder, mut list) = (Box::new(Builder::new()), Box::new(List::new()));
    for (at, (name, map, seed, square)) in squares.iter().enumerate() {
        let (tally, ..) = build(map, *seed, *square, true);
        print_tally(name, &tally);
        let lands = builder.build(map, *seed, *square, &mut list).rows()[5];
        println!(
            "map-squares whole: {name}: the list's lone terrain selection {:.3} ms ({lands} lands)",
            ms(tally.stage[Stage::ListLone as usize])
        );
        // With porches, other tries fail.
        if at == 0 && !maker.outworks {
            // Composition of the worst squares: what their tries came to.
            let of = [Stage::Access, Stage::Gap, Stage::Stood].map(|stage| tally.ended[stage as usize]);
            assert_eq!(of, worst_square::STANDING_ENDS, "the standing square's tries ended otherwise");
        }
        if at == 1 && !maker.outworks {
            let of = [Stage::Access, Stage::Strips, Stage::Stood].map(|stage| tally.ended[stage as usize]);
            assert_eq!(of, worst_square::FAILING_ENDS, "the failing square's tries ended otherwise");
            assert!(total(&tally, Work::LoneTry) > 0, "no lone plot had a further try");
        }
        let measured = times[at];
        formula(name, "the worst square's", &worst, &tally, measured);
        if at >= WORSTS.len() {
            formula(name, "the game's", &base, &tally, measured);
        }
    }
}

/// The guard's prices, in tenths of a nanosecond a piece: what each kind cost in the game's dearest square
/// on the reference machine (2026-12-27). They are fixed, so that the guard counts work and reads no clock.
const GUARD_PRICES: [(Kind, u64); prices::KINDS.len()] = [
    (Kind::Column, 2898),
    (Kind::StripGround, 332),
    (Kind::RoadTread, 1977),
    (Kind::StripCell, 427),
    (Kind::VoxelSample, 52),
    (Kind::Pair, 178),
    (Kind::DoorBox, 61),
    (Kind::RoadClear, 1195),
    (Kind::LoneTry, 33_759),
];
/// The game's five dearest squares by the guard's prices among the 4096 squares of seeds 1 to 4 and -16 to 15
/// either way, on the base game's new ground alone: not over the 251 maps of `costliest::CASES`. Seed and square.
const GUARD_SQUARES: [(u64, Square); 5] = [(3, [9, 5]), (1, [15, 9]), (1, [9, 6]), (3, [-3, -15]), (1, [1, -2])];
/// What their buildings may come to, 8 ms. They came to 3.8 to 4.3 when they were named.
const GUARD: u64 = 80_000_000;

/// A dearer plan, or a placement that does more, is noticed long before a square's time matters, where it
/// shows in one of the five squares: a dearer plan that stands only elsewhere isn't seen.
#[test]
fn the_base_game_s_dearest_squares_place_their_buildings_within_the_guard() {
    let game = new_ground_content().map().expect("the new ground has a map");
    for (seed, square) in GUARD_SQUARES {
        let squares = TestSquares::new(game.clone(), seed);
        square_tally::start_counting();
        squares.make(square);
        let tally = square_tally::take();
        assert!(tally.ended[Stage::Stood as usize] > 0, "seed {seed}, square {square:?}: no building stands");
        let cost: u64 = GUARD_PRICES.iter().map(|&(kind, price)| counted(&tally, kind) * price).sum();
        assert!(
            cost <= GUARD,
            "seed {seed}, square {square:?}: the buildings' work comes to {} us, over {} us",
            cost / 10_000,
            GUARD / 10_000
        );
    }
}

#[test]
#[ignore = "a measurement, run by name through scripts/world.sh"]
fn whole_square() {
    #[allow(clippy::disallowed_methods, reason = "a short run by hand")]
    let short = std::env::var("MORK_MAP_RUNS").ok().map(|v| v.parse::<usize>().expect("a number").max(1));
    let (worst, base) = (short.unwrap_or(WORST), short.unwrap_or(BASE));
    println!(
        "map-squares whole [{}]: {WORST_WARMUP} warmups + {worst} cold runs of each worst batch and {base} of \
         each of the {DEAREST} dearest squares (seeds 1..={SEEDS}, {} a side)",
        thread_cpu::CLOCK,
        2 * REACH
    );
    #[allow(clippy::disallowed_methods, reason = "a run by hand")]
    let outworks = std::env::var("MORK_MAP_OUTWORKS").is_ok_and(|v| v == "1");
    let shared = new_ground_content();
    let mut game = shared.map().expect("the new ground has a map");
    if outworks {
        println!("map-squares whole: every plan has a porch and a chimney");
        let mut buildings = shared.buildings().clone();
        worst_square::put_outworks(&mut buildings);
        game.buildings = Arc::new(CompiledLibrary::compile(&buildings, shared.blocks()));
    }
    let scored = dearest(&game);
    let squares: Vec<(u64, Square)> = scored.iter().map(|&(_, seed, square)| (seed, square)).collect();
    let mut makers = [(); 2].map(|()| Maker::new(game.clone(), outworks, squares.clone()));

    let mut jobs: Vec<(Job, usize)> = (0..WORSTS.len()).map(|at| (Job::Worst(at), worst)).collect();
    jobs.extend((0..squares.len()).map(|at| (Job::Base(at), base)));
    let mut digests = vec![None; jobs.len()];
    one_thread("alone", &mut makers[0], &jobs, &mut digests);

    let (ground, chunks, stop) = (NewGround::new(), Chunks::default(), AtomicBool::new(false));
    std::thread::scope(|scope| {
        let making = scope.spawn(|| chunks.make(&ground, &stop));
        let measured = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let began = Instant::now(); // wall: measure
            std::thread::sleep(CONTROL); // wall: pace
            let ended = Instant::now(); // wall: measure
            print_late("control, chunks alone", &chunks, &[(began, ended)]);

            let intervals = one_thread("with loads", &mut makers[0], &jobs, &mut digests);
            print_late("with loads", &chunks, &intervals);
            stray(&mut makers, &chunks, worst, &mut digests);

            let worsts: Vec<Job> = (0..WORSTS.len()).map(Job::Worst).collect();
            let bases: Vec<Job> = (0..squares.len()).map(Job::Base).collect();
            let count = worsts.len() * worst;
            paced_two("two workers, worst", &mut makers, &chunks, &worsts, count, &mut digests);
            let count = bases.len() * base;
            paced_two("two workers, base", &mut makers, &chunks, &bases, count, &mut digests);
        }));
        stop.store(true, Relaxed);
        making.join().expect("chunk worker exited cleanly");
        if let Err(panic) = measured {
            std::panic::resume_unwind(panic);
        }
    });
    profile(&mut makers[0], &scored);
}
