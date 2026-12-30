//! What a case prints, and why it is void where it did not show what it names.

use std::fmt::Write as _;
use std::sync::Arc;

use mork_core::movement::facets;
use mork_core::world::coords::CHUNK_EDGE_METRES;
use mork_server::residency_record::Record;
use mork_server::stages::StageLog;

use super::halts::{Halt, Reach, halts_of, median, print_read, print_waits};
use super::places::{Way, flat};
use super::record::{Row, Told, Who, laid_out};
use super::{Case, HZ, PREFIX, Played, support};

/// The borders between chunks, along x and z, each mover must have crossed.
const BORDERS: i32 = 60;
/// Of the ticks a mover did not wait, the share in which it must have gone at nine tenths of its speed or more.
const AT_SPEED: f64 = 0.8;

/// A case as it was run and what was kept of it.
pub(super) struct Shown<'a> {
    pub(super) case: Case,
    pub(super) ways: &'a [Arc<Way>],
    pub(super) played: &'a Played,
    pub(super) record: &'a Record,
    pub(super) stages: &'a StageLog,
}

/// What a mover did over the window.
struct Went {
    ticks: usize,
    waited: usize,
    metres: f64,
    /// Borders crossed along x and z, and up or down.
    borders: i32,
    levels: i32,
    at_speed: f64,
}

fn went(rows: &[Row], speed: f32) -> Went {
    let waited = rows.iter().filter(|row| row.waited).count();
    let (mut metres, mut borders, mut levels, mut fast, mut stepped) = (0.0, 0, 0, 0, 0);
    for pair in rows.windows(2) {
        let [a, b] = [flat(&pair[0].position), flat(&pair[1].position)];
        let step = f64::from((b[0] - a[0]).hypot(b[1] - a[1]));
        metres += step;
        let [from, to] = [pair[0].position.chunk, pair[1].position.chunk];
        borders += (to[0] - from[0]).abs() + (to[2] - from[2]).abs();
        levels += (to[1] - from[1]).abs();
        if !pair[0].waited {
            stepped += 1;
            fast += i32::from(
                step >= 0.9 * f64::from(speed) / f64::from(u32::try_from(HZ).expect("30"))
                    * f64::from(u32::try_from(pair[1].tick - pair[0].tick).expect("near ticks")),
            );
        }
    }
    let at_speed = f64::from(fast) / f64::from(stepped.max(1));
    Went { ticks: rows.len(), waited, metres, borders, levels, at_speed }
}

#[allow(clippy::cast_precision_loss)] // counts of a few thousand
fn percent(part: usize, whole: usize) -> f64 {
    100.0 * part as f64 / whole.max(1) as f64
}

/// The halts' count, median and longest, in ticks.
fn lengths(halts: &[Halt]) -> String {
    let mut ticks: Vec<usize> = halts.iter().map(|halt| halt.ticks).collect();
    let mut out = format!("{} halts", halts.len());
    if let Some(median) = median(&mut ticks) {
        write!(out, ", median {median} and longest {} ticks", ticks[ticks.len() - 1]).expect("written");
    }
    out
}

/// Why a run is void in which `of` has `ran` ticks of the window's `asked`. Every one must be there: loads fall due
/// by tick number, so over a skipped tick a wait can go unseen.
fn short_of(of: &str, ran: usize, asked: u64) -> Option<String> {
    let missing = asked.abs_diff(u64::try_from(ran).expect("few"));
    (missing != 0).then(|| format!("{of} is missing {missing} of the window's {asked} ticks"))
}

/// Prints what each mover did and its halts; returns why the movers did not show what the case names.
fn movers(shown: &Shown<'_>, told: &Told, halts: &[Vec<Halt>]) -> Vec<String> {
    let case = shown.case;
    let name = case.name;
    let mut void = Vec::new();
    let (mut ticks, mut waited) = (0, 0);
    for (n, rows) in told.movers.iter().enumerate() {
        let went = went(rows, case.speed());
        ticks += went.ticks;
        waited += went.waited;
        #[allow(clippy::cast_precision_loss)] // ticks of a few minutes
        let seconds = went.ticks as f64 / f64::from(u32::try_from(HZ).expect("30"));
        let (low, high) = shown.ways[n].heights(case.speed() * f32::from(case.seconds));
        println!(
            "{PREFIX}: {name}: player {n}: waited {} of {} ticks ({:.2} %), {}; {:.0} m at {:.2} of {:.1} m/s, \
             at speed in {:.0} % of the ticks it stepped; {} borders along x and z, {} up or down; land {low:.1} to \
             {high:.1} m",
            went.waited,
            went.ticks,
            percent(went.waited, went.ticks),
            lengths(&halts[n]),
            went.metres,
            went.metres / seconds,
            case.speed(),
            100.0 * went.at_speed,
            went.borders,
            went.levels,
        );
        if went.borders < BORDERS {
            void.push(format!("player {n} crossed {} borders, under {BORDERS}", went.borders));
        }
        if went.at_speed < AT_SPEED {
            void.push(format!("player {n} was at speed in {:.0} % of its ticks", 100.0 * went.at_speed));
        }
        void.extend(short_of(&format!("player {n}"), went.ticks, case.ticks()));
    }
    let all: Vec<Halt> = halts.iter().flatten().map(|halt| Halt { ..*halt }).collect();
    println!(
        "{PREFIX}: {name}: together: waited {waited} of {ticks} player-ticks ({:.2} %), {}",
        percent(waited, ticks),
        lengths(&all)
    );
    void
}

/// Prints what the loads sent on the window's ticks came to, and returns how many of them were chunks.
fn loads(shown: &Shown<'_>, told: &Told, ticks: &[u64]) -> usize {
    let cap = support::server_content().world.chunk_loads_per_tick as usize;
    let mut sent: Vec<usize> = ticks.iter().map(|_| 0).collect();
    let (mut movers, mut returners) = ([0, 0], [0, 0]);
    for load in &told.loads {
        sent[ticks.binary_search(&load.tick).expect("sent on a tick that ran")] += 1;
        let of = match load.who {
            Who::Mover(_) => &mut movers,
            Who::Returner => &mut returners,
        };
        of[usize::from(load.column)] += 1;
    }
    let at_cap = sent.iter().filter(|&&n| n >= cap).count();
    let none = sent.iter().filter(|&&n| n == 0).count();
    let all = sent.len();
    sent.sort_unstable();
    #[allow(clippy::cast_precision_loss)] // counts of a few thousand
    let mean = told.loads.len() as f64 / all as f64;
    println!(
        "{PREFIX}: {}: loads a tick: mean {mean:.2}, median {}, p95 {}, at the cap of {cap} on {:.1} % of {all} ticks, \
         none on {:.1} %; for the movers' rings {} chunks and {} columns, for returning players' {} and {}; mobs \
         load nothing",
        shown.case.name,
        sent[(all - 1) / 2],
        sent[(all - 1) * 95 / 100],
        percent(at_cap, all),
        percent(none, all),
        movers[0],
        movers[1],
        returners[0],
        returners[1],
    );
    movers[0] + returners[0]
}

/// Writes each mover's ticks into the folder `MORK_DRIVER_DUMP` names, a line a tick: the tick, the chunk it was
/// to step from and whether it waited.
fn dump(case: Case, told: &Told) {
    #[allow(clippy::disallowed_methods, reason = "where a run by hand writes what it read")]
    let Some(folder) = std::env::var_os("MORK_DRIVER_DUMP") else { return };
    for (n, rows) in told.movers.iter().enumerate() {
        let mut out = String::new();
        for row in rows {
            let [x, y, z] = row.position.chunk;
            writeln!(out, "{} {x} {y} {z} {}", row.tick, u8::from(row.waited)).expect("written");
        }
        let path = std::path::Path::new(&folder).join(format!("{}-{n}.ticks", case.name));
        std::fs::write(path, out).expect("the dump is written");
    }
}

/// Prints the tick's own time and what else the server counted over the window; returns the chunks its stages say
/// were sent.
fn server_side(shown: &Shown<'_>) -> (Vec<u64>, usize) {
    let window = &shown.played.window;
    let ticks: Vec<_> = shown.stages.ticks().iter().filter(|stages| window.contains(&stages.tick)).collect();
    let mut busy: Vec<_> = ticks.iter().map(|stages| stages.busy_cpu).collect();
    busy.sort_unstable();
    let [was, is] = &shown.played.edges;
    println!(
        "{PREFIX}: {}: the sim's tick took {:.2?} of CPU at the median and {:.2?} at the p99, on this host; {} ticks \
         were skipped, {} loads and {} squares were waited for",
        shown.case.name,
        busy[(busy.len() - 1) / 2],
        busy[(busy.len() - 1) * 99 / 100],
        is.missed_ticks - was.missed_ticks,       // wall: count
        is.load_overruns - was.load_overruns,     // wall: count
        is.square_overruns - was.square_overruns, // wall: count
    );
    let sent = ticks.iter().map(|stages| stages.chunks_sent as usize).sum();
    (ticks.iter().map(|stages| stages.tick).collect(), sent)
}

/// Prints the case and returns why it is void, if it is.
pub(super) fn print(shown: &Shown<'_>) -> Vec<String> {
    let name = shown.case.name;
    let content = support::server_content();
    let (across, up) = content.world.sim_reach_chunks();
    let hz = u32::try_from(HZ).expect("30");
    let step = facets::Reach::of(&support::player_habitus(), hz, facets::Limit::FIFTY_DEGREES);
    let reach = Reach { across, up, load_ticks: u64::from(content.world.load_ticks), step };
    println!(
        "{PREFIX}: {name}: {} movers at {:.1} m/s over {} ticks, chunks of {CHUNK_EDGE_METRES} m, held {across} out \
         and {up} up and down",
        shown.case.movers,
        shown.case.speed(),
        shown.case.ticks(),
    );
    let told = laid_out(&shown.record.events, shown.ways, &shown.played.window);
    dump(shown.case, &told);
    let halts: Vec<Vec<Halt>> = told.movers.iter().enumerate().map(|(n, rows)| halts_of(n, rows)).collect();
    let mut void = movers(shown, &told, &halts);
    let (ticks, sent_by_stages) = server_side(shown);
    let chunks = loads(shown, &told, &ticks);
    if chunks != sent_by_stages {
        void.push(format!("the record has {chunks} chunks sent and the server's stages {sent_by_stages}"));
    }
    if shown.record.dropped > 0 {
        void.push(format!("the record had no room for {} events", shown.record.dropped));
    }
    void.extend(short_of("the server", ticks.len(), shown.case.ticks()));
    let mut all: Vec<Halt> = halts.into_iter().flatten().collect();
    all.sort_by_key(|halt| told.movers[halt.mover][halt.first].tick);
    if !all.is_empty() {
        let alongs: Vec<[f32; 2]> = shown.ways.iter().map(|way| way.along).collect();
        let prefix = format!("{PREFIX}: {name}");
        print_waits(&prefix, &told, &all, &alongs, reach);
    }
    print_read(&format!("{PREFIX}: {name}"), &told, &step);
    joins(shown);
    void
}

fn joins(shown: &Shown<'_>) {
    let mut waits: Vec<u64> = shown.played.visits.iter().map(|&(asked, joined)| joined - asked).collect();
    if let Some(median) = median(&mut waits) {
        println!(
            "{PREFIX}: {}: {} players came back, let in {median} ticks after asking at the median and {} at the most",
            shown.case.name,
            waits.len(),
            waits[waits.len() - 1]
        );
    }
}
