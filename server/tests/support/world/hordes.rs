//! Pure judges, reporting helpers, hidden-herd fixtures, and gate workloads for the hordes slice.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use mork_capi::state::MorkConnState;
use mork_core::actors::position::MorkPosition;
use mork_core::content::{
    CHECKPOINT_SECONDS, ClientContent, HerdSeedContent, HerdSeedPlace, HerdSeedPlacement, Local as _, MAX_SPAWN_VOXELS,
    MobSpawnContent, ServerContent,
};
use mork_core::movement::{FULL_INPUT, MorkMovementMode, MoveInput};
use mork_core::net::LinkConditions;
use mork_core::replica::MorkViewDistance;
use mork_core::world::block::MorkBlockTable;
use mork_core::world::coords::{CHUNK_EDGE_METRES, VOXEL_METRES};
use mork_core::world::{ChunkPos, VoxelPos};
use mork_server::herd_bench::{
    BlockedHerds, MAX_READS_PER_SPOT, MAX_READS_PER_TICK, MAX_TRIES_PER_TICK, find_blocked_herds_within,
};
use mork_server::stages::{HerdPart, HerdPlacement, Stage, StageLog, TickStages};
use mork_server::stats::{HerdRefusals, HerdStats, MobState};
use mork_server::{ActorHandle, SpawnMobError};
use mork_test_support::Scratch;
use mork_test_support::wall::{HangGuard, report};

use super::{
    CROWD, Checks, Kind, SPAWN_SPACING_VOXELS, TICK_HZ, View, crowd_view, for_ticks, is_drawn, join_together, phase,
};
use crate::support::ground::Ground;
use crate::support::{ScriptedClient, Server, StagedOverrides, wait_for};

/// Ceiling on `Stage::Herds` CPU p99 when herds only look and travel without unfolding or folding.
pub const HERDS_IDLE_P99_LIMIT: Duration = Duration::from_micros(100);
/// Ceiling on `Stage::Herds` CPU p99 when herds actively unfold or refuse unfolding spots.
pub const HERDS_ACTIVE_P99_LIMIT: Duration = Duration::from_micros(500);
/// Minimum recorded ticks required to judge a classified herd-try tick subset's p99.
pub const REQUIRED_KIND_TICKS: usize = 1_000;
/// Minimum reads a blocked-ground refused tick must spend to prove it reached the per-tick read cap.
pub const NO_GROUND_MIN_READS: u32 = MAX_READS_PER_TICK - MAX_READS_PER_SPOT;
/// Minimum first-sight distance from the walking player for a zombie unfolding ahead of interest, on a clean link.
pub const EDGE_MIN_DISTANCE_M: f32 = 91.0;
/// The same on the impaired link, for the one zombie in thousands whose first word and the next are both lost. It
/// enters the 96 m interest, its class's turn comes at most 15 ticks (the floor interval at 30 Hz) later and again
/// 15 ticks after that, so it is heard at most 30 ticks late. The player is drawn 4 ticks ahead (one past the 100 ms
/// round trip), so the flight at 5.04 m/s and a zombie wandering towards it at 0.9 m/s close 34 ticks of 5.94 m/s:
/// 96 - 6.7 = 89.3 m, and 88 keeps 1.3 m for a round trip measured longer. One lost word alone leaves 92 m.
pub const EDGE_MIN_DISTANCE_IMPAIRED_M: f32 = 88.0;
/// The ticks of an impaired flight on which zombies may first be drawn under `EDGE_MIN_DISTANCE_M`; those first drawn
/// on one client tick count once. About 352 come into view, and one loses both words with 0.02 x 0.02, 0.14 a flight.
/// Were the losses independent, three or more ticks would come in about one flight in two thousand. They are not
/// quite: zombies admitted together share the datagram of their first word, and may be heard next on different ticks,
/// so the actual failure rate may differ; it hasn't been measured. The judge does not know which words were lost: a
/// fault that draws zombies between the two bounds on no more ticks than this passes, as does one that delays them and
/// leaves them past `EDGE_MIN_DISTANCE_M`.
pub const EDGE_IMPAIRED_NEAR_TICKS: usize = 2;
/// What a link holds first sightings to.
#[derive(Clone, Copy, Debug)]
pub struct EdgeBound {
    /// No zombie is first drawn nearer than this.
    pub min_m: f32,
    /// The ticks on which zombies may first be drawn nearer than `EDGE_MIN_DISTANCE_M`.
    pub near_ticks: usize,
}
pub const EDGE_CLEAN: EdgeBound = EdgeBound { min_m: EDGE_MIN_DISTANCE_M, near_ticks: 0 };
pub const EDGE_IMPAIRED: EdgeBound =
    EdgeBound { min_m: EDGE_MIN_DISTANCE_IMPAIRED_M, near_ticks: EDGE_IMPAIRED_NEAR_TICKS };
/// Minimum zombie appearances required to judge the edge-appearance check.
pub const EDGE_MIN_SEEN: usize = 300;
/// Horizontal Chebyshev exclusion radius around a newly admitted joiner within which no herd may place a mob.
pub const JOIN_EXCLUSION_M: f32 = 96.0;
/// Number of hidden travelling herds seeded around L512's sites.
pub const L512_HIDDEN_HERDS: usize = 16;
/// Members in each hidden L512 herd.
pub const L512_HERD_SIZE: u32 = 128;
/// Total folded members across L512's hidden herds (`L512_HIDDEN_HERDS * L512_HERD_SIZE`).
pub const L512_HIDDEN_TOTAL: u32 = 2_048;
/// Members seeded in `hordes.table_full`'s herd.
pub const TABLE_FULL_HERD_SIZE: u32 = 16;
/// Upper-bound slack in ticks for `hordes.table_full`'s single unfold after the despawn hold clears.
pub const TABLE_FULL_UNFOLD_SLACK_TICKS: u64 = 45;

const TABLE_MOB_SLOTS: u64 = 504;
const TABLE_GROUPS: u64 = 2;
const TABLE_HERD_SIZE: u32 = 40;
/// Minimum live zombies for a `hordes.table` placing tick to count: 504 zombie slots minus at most
/// `TABLE_GROUPS * TABLE_HERD_SIZE` (= 80) slots held in the 48-tick expiry hold at once, since each
/// group at 20 m/s passes one 40-zombie herd every >= 2.4 s (3.39 s along the 45-degree diamond) > 1.6 s hold.
pub const TABLE_MIN_LIVE: u64 = TABLE_MOB_SLOTS - TABLE_GROUPS * TABLE_HERD_SIZE as u64;

/// Sixteen fixed herd positions on the `±2,000 m` perimeter: L512 sites stay within `±180 m` and `roam_radius_m`
/// is `600 m`, keeping every herd at least `1,220 m` from every site, far past unfold/fold reach.
pub const L512_HERD_PLACES: [(i32, i32); L512_HIDDEN_HERDS] = [
    (-2_000, -1_500),
    (-2_000, -500),
    (-2_000, 500),
    (-2_000, 1_500),
    (2_000, -1_500),
    (2_000, -500),
    (2_000, 500),
    (2_000, 1_500),
    (-1_500, -2_000),
    (-500, -2_000),
    (500, -2_000),
    (1_500, -2_000),
    (-1_500, 2_000),
    (-500, 2_000),
    (500, 2_000),
    (1_500, 2_000),
];

const TABLE_DIAMOND_D: i32 = 288;
const TABLE_DIAMOND_CZ: [i32; 2] = [-450, 450];
const TABLE_LANE_Z_OFF: [f64; 4] = [-3.0, -1.0, 1.0, 3.0];
const TABLE_SEEDED_TOTAL: u32 = 48 * TABLE_HERD_SIZE;
const TABLE_STAGE_CAPACITY: u32 = 600;
const NO_GROUND_LIVE_MOBS: u64 = 500;
const NO_GROUND_SITE_MOBS: usize = 125;
const NO_GROUND_HIDDEN_TOTAL: u32 = 256;
const OPPOSITE_HALF_SPAN_M: i32 = 175;
const JOIN_STAGE_CAPACITY: u32 = 1_500;
const TABLE_FULL_MOBS: usize = 8;
const TABLE_FULL_STAGE_CAPACITY: u32 = 300;
const YAW_EAST: u16 = 16_384;
const YAW_WEST: u16 = 49_152;
const FRAME_PACE: Duration = Duration::from_millis(8);
const POLL_PACE: Duration = Duration::from_millis(2);

/// Sim tick CPU p99 budget from `trials.json` (`world.tick`).
pub fn tick_budget() -> Duration {
    crate::support::tick_budget()
}

/// Inserts fixed-count herd seeds at `places` under validated `mork.gate:<prefix>_<index>` keys.
pub fn seed_fixed_herds(content: &mut ServerContent, prefix: &str, kind_key: &str, count: u32, places: &[(i32, i32)]) {
    for (i, &(x_m, z_m)) in places.iter().enumerate() {
        let key = format!("mork.gate:{prefix}_{i:02}");
        let seed = HerdSeedContent {
            kind: kind_key.to_owned(),
            min_count: count,
            max_count: count,
            placement: HerdSeedPlacement::Place(HerdSeedPlace { x_m, z_m }),
        };
        assert!(content.world.herd_seeds.insert(key, seed).is_none(), "duplicate herd seed key for {prefix}_{i:02}");
    }
}

/// Recorded ticks where the herd pass tried at least one unfolding spot, partitioned by whether any mob was placed.
#[derive(Debug, Default)]
pub struct TryTicks<'a> {
    pub placing: Vec<&'a TickStages>,
    pub refused: Vec<&'a TickStages>,
}

/// Splits `ticks` into placing (`placed > 0`) and refused (`tries > 0 && placed == 0`), dropping ticks with no tries.
pub fn classify_try_ticks<'a>(ticks: impl IntoIterator<Item = &'a TickStages>) -> TryTicks<'a> {
    let (mut placing, mut refused) = (Vec::new(), Vec::new());
    for tick in ticks {
        if tick.herds.tries > 0 {
            if tick.herds.placed > 0 {
                placing.push(tick);
            } else {
                refused.push(tick);
            }
        }
    }
    TryTicks { placing, refused }
}

/// Splits placing ticks into those with at least `min_live` live mobs and the count below that floor.
pub fn partition_placing_by_occupancy<'a>(placing: &[&'a TickStages], min_live: u64) -> (Vec<&'a TickStages>, usize) {
    let mut qualifying = Vec::with_capacity(placing.len());
    let mut below = 0usize;
    for &tick in placing {
        if live_mobs_on_tick(tick) >= min_live {
            qualifying.push(tick);
        } else {
            below += 1;
        }
    }
    (qualifying, below)
}

/// Nearest-rank p50, p99, and max CPU durations for total tick work and `Stage::Herds` over one tick subset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KindSummary {
    pub count: usize,
    pub tick_p50: Duration,
    pub tick_p99: Duration,
    pub tick_max: Duration,
    pub herds_p50: Duration,
    pub herds_p99: Duration,
    pub herds_max: Duration,
}

fn micros_ceil(d: Duration) -> u64 {
    u64::try_from(d.as_nanos().div_ceil(1_000)).expect("us fits u64")
}

fn fmt_us(d: Duration) -> String {
    let (us, rem) = (d.as_nanos() / 1_000, d.as_nanos() % 1_000);
    if rem == 0 { format!("{us} us") } else { format!("{us}.{rem:03} us") }
}

fn rank_percentiles(values: &mut [Duration]) -> (Duration, Duration, Duration) {
    values.sort_unstable();
    let len = values.len();
    (values[(len * 50).div_ceil(100) - 1], values[(len * 99).div_ceil(100) - 1], values[len - 1])
}

/// Computes exact nearest-rank p50, p99, and max CPU durations for `busy_cpu` and `Stage::Herds`.
pub fn summarize_kind(ticks: &[&TickStages]) -> Option<KindSummary> {
    if ticks.is_empty() {
        return None;
    }
    let mut tick_cpu: Vec<Duration> = ticks.iter().map(|t| t.busy_cpu).collect();
    let mut herds_cpu: Vec<Duration> = ticks.iter().map(|t| t.cpu[Stage::Herds as usize]).collect();
    let (tick_p50, tick_p99, tick_max) = rank_percentiles(&mut tick_cpu);
    let (herds_p50, herds_p99, herds_max) = rank_percentiles(&mut herds_cpu);
    Some(KindSummary { count: ticks.len(), tick_p50, tick_p99, tick_max, herds_p50, herds_p99, herds_max })
}

fn check_cpu_p99s(name: &str, s: KindSummary, tick_lim: Duration, herds_lim: Duration, checks: &mut Checks) {
    checks.check(name, s.tick_p99 <= tick_lim, || {
        format!("tick CPU p99 is {}, over the {} limit", fmt_us(s.tick_p99), fmt_us(tick_lim))
    });
    checks.check(name, s.herds_p99 <= herds_lim, || {
        format!("herds stage CPU p99 is {}, over the {} limit", fmt_us(s.herds_p99), fmt_us(herds_lim))
    });
}

/// Reports and judges one classified herd-try tick subset against its sample floor and CPU p99 limits.
pub fn judge_try_kind(
    name: &str,
    ticks: &[&TickStages],
    min_ticks: usize,
    tick_p99_limit: Duration,
    herds_p99_limit: Duration,
    checks: &mut Checks,
) -> Option<KindSummary> {
    report(&format!("{name}.count"), ticks.len() as u64, "ticks");
    checks.check(name, ticks.len() >= min_ticks, || {
        format!("only {} ticks recorded, fewer than {min_ticks} required", ticks.len())
    });
    let summary = summarize_kind(ticks)?;
    report(&format!("{name}.tick_cpu.p50"), micros_ceil(summary.tick_p50), "us");
    report(&format!("{name}.tick_cpu.p99"), micros_ceil(summary.tick_p99), "us");
    report(&format!("{name}.tick_cpu.max"), micros_ceil(summary.tick_max), "us");
    report(&format!("{name}.herds_cpu.p50"), micros_ceil(summary.herds_p50), "us");
    report(&format!("{name}.herds_cpu.p99"), micros_ceil(summary.herds_p99), "us");
    report(&format!("{name}.herds_cpu.max"), micros_ceil(summary.herds_max), "us");
    super::report_tail(name, ticks);
    check_cpu_p99s(name, summary, tick_p99_limit, herds_p99_limit, checks);
    Some(summary)
}

/// Judges an idle-herds window whose tick and stage figures were already reported, emitting no duplicate figures.
pub fn judge_idle_herds(
    name: &str,
    ticks: &[&TickStages],
    tick_p99_limit: Duration,
    herds_p99_limit: Duration,
    checks: &mut Checks,
) -> Option<KindSummary> {
    checks.check(name, !ticks.is_empty(), || "no ticks recorded for idle-herds check".to_owned());
    let summary = summarize_kind(ticks)?;
    check_cpu_p99s(name, summary, tick_p99_limit, herds_p99_limit, checks);
    let active: Vec<_> = ticks
        .iter()
        .filter(|t| t.herds.tries > 0 || t.herds.placed > 0 || t.herds.folded > 0)
        .map(|t| (t.tick, t.herds.tries, t.herds.placed, t.herds.folded))
        .collect();
    checks.check(name, active.is_empty(), || {
        let (tick, tries, placed, folded) = active[0];
        format!(
            "idle herds active on {} ticks (first tick {tick}: tries {tries}, placed {placed}, folded {folded})",
            active.len()
        )
    });
    Some(summary)
}

/// Tick-number bounds observed around one recorded stage-log chunk.
#[derive(Clone, Copy, Debug)]
pub struct ChunkWindow {
    pub chunk: usize,
    pub after_start: u64,
    pub before_end: u64,
    pub skipped: u64,
    pub capacity: usize,
}

/// Judges one recorded stage-log chunk by its tick numbers, non-saturation, and skipped server periods.
pub fn judge_chunk_log(phase: &str, ticks: &[TickStages], window: ChunkWindow, checks: &mut Checks) -> bool {
    let ChunkWindow { chunk, after_start, before_end, skipped, capacity } = window;
    let unsaturated = ticks.len() < capacity;
    checks.check(phase, unsaturated, || {
        format!("chunk {chunk} saturated stage log ({} >= capacity {capacity})", ticks.len())
    });
    let (Some(first), Some(last)) = (ticks.first(), ticks.last()) else {
        checks.check(phase, false, || format!("chunk {chunk} recorded 0 ticks"));
        return false;
    };
    let (first, last) = (first.tick, last.tick);
    let rising = ticks.windows(2).all(|w| w[1].tick > w[0].tick);
    checks.check(phase, rising, || format!("chunk {chunk} tick numbers did not rise strictly"));
    let omitted_ok = if rising {
        let omitted = (last - first) - (ticks.len() as u64 - 1);
        let ok = omitted <= skipped;
        checks.check(phase, ok, || {
            format!("chunk {chunk} omitted {omitted} ticks across {first}..={last} (server skipped {skipped})")
        });
        ok
    } else {
        true
    };
    let start_limit = after_start.saturating_add(2).saturating_add(skipped);
    let starts_ok = first <= start_limit;
    checks.check(phase, starts_ok, || {
        format!("chunk {chunk} started late at tick {first} (after_start {after_start}, skipped {skipped})")
    });
    let ends_ok = last.saturating_add(skipped) >= before_end;
    checks.check(phase, ends_ok, || {
        format!("chunk {chunk} ended early at tick {last} (before_end {before_end}, skipped {skipped})")
    });
    unsaturated && rising && omitted_ok && starts_ok && ends_ok
}

/// The recorded ticks by their herds stage, the cheapest first: the dearest hundredth of them, and as many about the
/// middle.
pub fn dearest_and_middle(recorded: &[TickStages]) -> [Vec<&TickStages>; 2] {
    let mut by_cost: Vec<&TickStages> = recorded.iter().collect();
    by_cost.sort_by_key(|tick| (tick.cpu[Stage::Herds as usize], tick.tick));
    let size = by_cost.len().div_ceil(100);
    let middle = (by_cost.len() - size) / 2;
    [by_cost[by_cost.len() - size..].to_vec(), by_cost[middle..middle + size].to_vec()]
}

/// What a tick's herd pass spent, by part: microseconds by the clock, and the units each part paid.
fn herd_part_columns(tick: &TickStages) -> Vec<f64> {
    let us = |took: Duration| took.as_secs_f64() * 1e6;
    let parts = &tick.herd_parts;
    let mut row = vec![us(tick.cpu[Stage::Herds as usize]), us(tick.spin), us(parts.took.iter().sum())];
    row.extend(parts.took.map(us));
    let of_a_try = [HerdPart::Checks, HerdPart::Ground, HerdPart::LetDown];
    row.extend(of_a_try.map(|part| us(parts.longest[part as usize])));
    let paying = [HerdPart::Checks, HerdPart::Ground, HerdPart::Ready, HerdPart::LetDown];
    row.extend(paying.map(|part| f64::from(parts.paid[part as usize])));
    row.extend([parts.cells, parts.sweeps].map(f64::from));
    row
}

/// Prints what the dearest hundredth of the ticks spent on each part of the herd pass, and the ticks about the
/// middle beside them: where the two part is what a stage over its limit is over it for. Then the means of all ticks
/// in fifths, by the ground cells under their spots, which tell what a part costs more for a spot that lies on more.
fn print_herd_parts(recorded: &[TickStages]) {
    let mut names: Vec<String> = ["herds", "spin", "parts"].map(str::to_owned).to_vec();
    names.extend(HerdPart::ALL.map(|part| part.name().to_owned()));
    names.extend(["max_checks", "max_ground", "max_let_down"].map(str::to_owned));
    names.extend(["u_checks", "u_ground", "u_ready", "u_let_down", "cells", "sweeps"].map(str::to_owned));
    let print = |label: &str, cells: &[String]| {
        let cells: Vec<String> =
            cells.iter().zip(&names).map(|(cell, name)| format!("{cell:>0$}", name.len().max(6))).collect();
        println!("herd-parts {label:<14} {}", cells.join(" "));
    };
    let figures = |row: &[f64]| row.iter().map(|value| format!("{value:.1}")).collect::<Vec<_>>();
    let mean = |ticks: &[&TickStages]| {
        let rows: Vec<Vec<f64>> = ticks.iter().map(|tick| herd_part_columns(tick)).collect();
        let count = f64::from(u32::try_from(rows.len()).expect("no more than the log holds"));
        (0..names.len()).map(|at| rows.iter().map(|row| row[at]).sum::<f64>() / count).collect::<Vec<_>>()
    };
    print("tick", &names);
    let groups = dearest_and_middle(recorded);
    for (ticks, label) in groups.iter().zip(["dear", "middle"]) {
        for tick in ticks {
            print(&format!("{label}.{}", tick.tick), &figures(&herd_part_columns(tick)));
        }
    }
    let [dear, middle] = groups.map(|ticks| mean(&ticks));
    print("dear.mean", &figures(&dear));
    print("middle.mean", &figures(&middle));
    print("apart", &figures(&dear.iter().zip(&middle).map(|(dear, middle)| dear - middle).collect::<Vec<_>>()));
    let mut by_cells: Vec<&TickStages> = recorded.iter().collect();
    by_cells.sort_by_key(|tick| (tick.herd_parts.cells, tick.tick));
    for (fifth, ticks) in by_cells.chunks(by_cells.len().div_ceil(5)).enumerate() {
        print(&format!("by_cells.{}", fifth + 1), &figures(&mean(ticks)));
    }
}

/// Judges `hordes.no_ground` recorded ticks for full read-budget expenditure, CPU p99 limits, and ground-only refusals.
pub fn judge_no_ground_ticks(recorded: &[TickStages], tick_p99_limit: Duration, checks: &mut Checks) {
    let try_ticks = classify_try_ticks(recorded);
    let (mut budget_spent, mut early_stopped) = (Vec::new(), Vec::new());
    for &tick in &try_ticks.refused {
        if tick.herds.reads > NO_GROUND_MIN_READS {
            budget_spent.push(tick);
        } else if tick.herds.tries < MAX_TRIES_PER_TICK {
            early_stopped.push(tick);
        }
    }
    checks.check("hordes.no_ground", early_stopped.is_empty(), || {
        let first = early_stopped[0];
        format!(
            "{} refused ticks stopped early (first tick {}: tries {}, reads {})",
            early_stopped.len(),
            first.tick,
            first.herds.tries,
            first.herds.reads,
        )
    });
    judge_try_kind(
        "hordes.no_ground.refused",
        &budget_spent,
        REQUIRED_KIND_TICKS,
        tick_p99_limit,
        HERDS_ACTIVE_P99_LIMIT,
        checks,
    );
    let (mut total_tries, mut r) = (0_u64, HerdRefusals::default());
    for tick in recorded {
        total_tries += u64::from(tick.herds.tries);
        let t = tick.herds.refused;
        r.player += t.player;
        r.body += t.body;
        r.changed_ground += t.changed_ground;
        r.no_ground += t.no_ground;
        r.in_block += t.in_block;
        r.reads += t.reads;
        r.no_slot += t.no_slot;
        r.held += t.held;
    }
    checks.check("hordes.no_ground", total_tries > 0 && r.total() == total_tries, || {
        format!("refusals {} do not match total tries {total_tries}", r.total())
    });
    checks.check("hordes.no_ground", r.no_ground + r.in_block == total_tries, || {
        format!("ground refusals ({} + {}) do not account for all {total_tries} tries", r.no_ground, r.in_block)
    });
    let non_ground = r.reads + r.player + r.body + r.changed_ground + r.no_slot + r.held;
    checks.check("hordes.no_ground", non_ground == 0, || {
        format!(
            "non-ground refusals in window (reads {}, player {}, body {}, changed_ground {}, no_slot {}, held {})",
            r.reads, r.player, r.body, r.changed_ground, r.no_slot, r.held
        )
    });
    let min_reads = budget_spent.iter().map(|t| t.herds.reads).min().unwrap_or(0);
    report("hordes.no_ground.placing.count", try_ticks.placing.len() as u64, "ticks");
    report("hordes.no_ground.reads_per_refused_tick.min", u64::from(min_reads), "reads");
}

/// Tracks drawn actor appearances, including reappearances after disappearing. A sighting is the
/// horizontal Chebyshev distance, in metres, at which a drawn zombie appeared.
#[derive(Default)]
pub struct SightTracker {
    prev_rows: HashSet<(u32, u32)>,
    sightings: Vec<Sighting>,
}

/// A zombie drawn that the frame before did not draw: the client's clock tick at that frame, and how far off.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sighting {
    pub tick: u64,
    pub distance_m: f32,
}

impl SightTracker {
    /// Records the `(handle, distance_m)` rows of one frame drawn at clock tick `tick`.
    pub fn observe(&mut self, tick: u64, rows: &[((u32, u32), f32)]) {
        let mut curr_rows = HashSet::with_capacity(rows.len());
        for &(handle, distance_m) in rows {
            if curr_rows.insert(handle) && !self.prev_rows.contains(&handle) {
                self.sightings.push(Sighting { tick, distance_m });
            }
        }
        self.prev_rows = curr_rows;
    }

    pub fn sightings(&self) -> &[Sighting] {
        &self.sightings
    }

    pub fn into_sightings(self) -> Vec<Sighting> {
        self.sightings
    }
}

/// Verdict of zombie appearance distances against a link's `EdgeBound`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EdgeVerdict {
    pub seen: usize,
    pub min_m: Option<f32>,
    /// Those nearer than the bound's `min_m`, or at no finite distance.
    pub under_limit: usize,
    /// The ticks on which others were drawn nearer than `EDGE_MIN_DISTANCE_M`.
    pub near_ticks: usize,
}

/// Reports and judges drawn zombie appearance distances against the link's `bound`. A failure
/// also names `server_skipped`, the periods the server skipped during the flight, if any.
pub fn judge_edge_distances(
    name: &str,
    sightings: &[Sighting],
    bound: EdgeBound,
    min_seen: usize,
    server_skipped: u64,
    checks: &mut Checks,
) -> EdgeVerdict {
    let seen = sightings.len();
    let distances = || sightings.iter().map(|sighting| sighting.distance_m);
    let min_m = distances().filter(|d| d.is_finite()).min_by(f32::total_cmp);
    let nearer_than = |limit: f32| distances().filter(move |d| !d.is_finite() || *d < limit);
    let under: Vec<f32> = nearer_than(bound.min_m).collect();
    let near: Vec<Sighting> = sightings
        .iter()
        .copied()
        .filter(|sighting| (bound.min_m..EDGE_MIN_DISTANCE_M).contains(&sighting.distance_m))
        .collect();
    let near_ticks = near.iter().map(|sighting| sighting.tick).collect::<HashSet<_>>().len();
    report(&format!("{name}.seen"), seen as u64, "zombies");
    // The clean bound's count on either link, so that the two flights' figures compare.
    report(&format!("{name}.under_91m"), nearer_than(EDGE_MIN_DISTANCE_M).count() as u64, "zombies");
    report(&format!("{name}.allowance_ticks"), near_ticks as u64, "ticks");
    if let Some(m) = min_m
        && m >= 0.0
    {
        report(&format!("{name}.min_distance"), f64::from(m), "m");
    }
    checks.check(name, seen >= min_seen, || {
        format!("only {seen} zombies seen on appearance, fewer than {min_seen} required")
    });
    let skipped = if server_skipped > 0 {
        format!("; server skipped {server_skipped} periods during the flight")
    } else {
        String::new()
    };
    checks.check(name, under.is_empty(), || {
        let nearest = match (under.iter().filter(|d| !d.is_finite()).count(), min_m) {
            (0, Some(m)) => format!("{m:.2} m"),
            (n, Some(m)) => format!("{n} non-finite, nearest finite {m:.2} m"),
            (n, None) if n > 0 => format!("{n} non-finite"),
            _ => "none".to_owned(),
        };
        format!("{} zombies seen under {} m (nearest {nearest}){skipped}", under.len(), bound.min_m)
    });
    checks.check(name, near_ticks <= bound.near_ticks, || {
        let nearest = near.iter().map(|sighting| sighting.distance_m).fold(f32::INFINITY, f32::min);
        format!(
            "{} zombies seen under {EDGE_MIN_DISTANCE_M} m on {near_ticks} ticks, more than the {} allowed \
             (nearest of them {nearest:.2} m){skipped}",
            near.len(),
            bound.near_ticks
        )
    });
    EdgeVerdict { seen, min_m, under_limit: under.len(), near_ticks }
}

/// Checks every herd placement at or after `admit_tick` stays strictly outside `JOIN_EXCLUSION_M` (Chebyshev) of
/// `joiner`, returning `(checked_count, min_distance_m)`.
pub fn judge_join_placements(
    name: &str,
    placements: &[HerdPlacement],
    admit_tick: u64,
    joiner: &MorkPosition,
    checks: &mut Checks,
) -> (usize, Option<f32>) {
    let (mut checked, mut min_m, mut violations, mut nearest) = (0, None::<f32>, 0usize, None::<(f32, u64)>);
    for placement in placements.iter().filter(|p| p.tick >= admit_tick) {
        checked += 1;
        let [dx, _, dz] = joiner.to(&placement.position);
        let dist = dx.abs().max(dz.abs());
        min_m = Some(min_m.map_or(dist, |best| best.min(dist)));
        if !dist.is_finite() || dist <= JOIN_EXCLUSION_M {
            violations += 1;
            if nearest.is_none_or(|(best, _)| dist < best) {
                nearest = Some((dist, placement.tick));
            }
        }
    }
    checks.check(name, violations == 0, || {
        let (dist, tick) = nearest.expect("violation recorded");
        format!(
            "{violations} herd placements landed within {JOIN_EXCLUSION_M} m of the joiner \
             (nearest {dist:.2} m at tick {tick})"
        )
    });
    (checked, min_m)
}

/// First tick on which `ActorTable` permits reusing a slot freed at `despawn_tick`:
/// `ActorTable::despawn` holds through `now + hold_ticks` and `vacancy` requires `now > last_held`.
pub const fn first_reusable_tick(despawn_tick: u64, expiry_ticks: u64) -> u64 {
    despawn_tick + expiry_ticks + 1
}

/// Recorded `hordes.table_full` outcome checked against the `ActorTable` despawn hold window.
#[derive(Clone, Copy, Debug)]
pub struct TableFullObservation<'a> {
    pub freed_on: Option<u64>,
    pub expiry_ticks: u64,
    pub kept_ticks: usize,
    pub stage_capacity: usize,
    pub placements: &'a [HerdPlacement],
    pub placements_dropped: u64,
    pub final_stats: HerdStats,
}

/// Judges `hordes.table_full`'s recorded unfold against the exact `ActorTable` despawn-hold window.
pub fn judge_table_full_unfold(obs: &TableFullObservation<'_>, checks: &mut Checks) {
    checks.check("hordes.table_full", obs.kept_ticks < obs.stage_capacity, || {
        format!("stage log saturated ({} >= {})", obs.kept_ticks, obs.stage_capacity)
    });
    checks.check("hordes.table_full", obs.placements_dropped == 0, || {
        format!("dropped {} herd placements from stage log", obs.placements_dropped)
    });
    checks.check("hordes.table_full", obs.placements.len() == 1, || {
        format!("expected 1 herd placement after freeing 1 slot, got {}", obs.placements.len())
    });
    checks.check("hordes.table_full", obs.freed_on.is_some(), || {
        "stage log recorded no live-mob drop after despawn".to_owned()
    });
    if let (Some(freed_on), [placed]) = (obs.freed_on, obs.placements) {
        let earliest = first_reusable_tick(freed_on, obs.expiry_ticks);
        let latest = earliest + TABLE_FULL_UNFOLD_SLACK_TICKS;
        checks.check("hordes.table_full", (earliest..=latest).contains(&placed.tick), || {
            format!("unfold landed at tick {}, outside hold window [{earliest}, {latest}]", placed.tick)
        });
        report("hordes.table_full.unfold_tick", placed.tick, "tick");
        report("hordes.table_full.hold_earliest_tick", earliest, "tick");
        report("hordes.table_full.hold_latest_tick", latest, "tick");
    }
    checks.check(
        "hordes.table_full",
        obs.final_stats.unfolded == 1
            && obs.final_stats.live == 1
            && obs.final_stats.folded == TABLE_FULL_HERD_SIZE - 1,
        || format!("expected exactly one unfolded member after hold expired, got {:?}", obs.final_stats),
    );
}

/// Runs every workload and end-to-end check of the hordes gate (`MORK_WORLD_ALONE=hordes`).
pub fn run(checks: &mut Checks) {
    run_table_and_kill(checks);
    run_no_ground(checks);
    run_crossing_edge(checks, false);
    run_crossing_edge(checks, true);
    run_opposite_sides(checks);
    run_join_beside_live(checks);
    run_table_full_then_free(checks);
}

/// Bounds a loop in simulated server ticks while resetting a stall `HangGuard` whenever ticks advance,
/// so multi-minute flights do not trip a 60 s total wall guard yet fail promptly if the server stalls.
struct TickBudget {
    start: u64,
    limit: u64,
    last_tick: u64,
    stall: HangGuard,
}

impl TickBudget {
    fn start(server: &Server, limit: u64) -> Self {
        let now = server.stats().ticks;
        Self { start: now, limit, last_tick: now, stall: HangGuard::start() }
    }

    fn check(&mut self, server: &Server, what: &str) -> u64 {
        let now = server.stats().ticks;
        if now > self.last_tick {
            self.last_tick = now;
            self.stall = HangGuard::start();
        } else {
            self.stall.saw((now.saturating_sub(self.start), self.limit));
            self.stall.check(what);
        }
        let elapsed = now.saturating_sub(self.start);
        assert!(elapsed <= self.limit, "timed out after {elapsed} ticks (limit {}) waiting for {what}", self.limit);
        now
    }
}

struct Terrain {
    ground: Arc<Ground>,
    blocks: MorkBlockTable,
    body_vox: i32,
}

impl Terrain {
    #[allow(clippy::cast_possible_truncation)] // small body height in voxels
    fn for_kind(kind: u8) -> Self {
        let shared = crate::support::shared();
        let seed = crate::support::server_content().world.terrain_seed;
        let table = shared.actors().habitus_table();
        let habitus = table.of(kind).expect("herding kind has habitus");
        let body_vox = (habitus.height / VOXEL_METRES).ceil() as i32 + 1;
        Self { ground: crate::support::ground::here(seed), blocks: shared.table(), body_vox }
    }

    /// Flat solid ground (`±1` voxel across a `(2r+1)²` voxel patch) with `body_vox` clear air above; returns feet y.
    fn open_within(&mut self, x_m: i32, z_m: i32, half_vox: i32) -> Option<i32> {
        let (vx, vz) = (x_m * 2, z_m * 2);
        let h0 = self.ground.top(vx, vz);
        for dvz in -half_vox..=half_vox {
            for dvx in -half_vox..=half_vox {
                let (cx, cz) = (vx + dvx, vz + dvz);
                let h = self.ground.top(cx, cz);
                if (h - h0).abs() > 1 || !self.blocks.solid(self.ground.block(VoxelPos::new(cx, h, cz))) {
                    return None;
                }
                for y in (h + 1)..=(h + self.body_vox) {
                    if self.blocks.solid(self.ground.block(VoxelPos::new(cx, y, cz))) {
                        return None;
                    }
                }
            }
        }
        Some(h0 + 1)
    }

    /// Flat solid ground (`±1` voxel across a `5×5` patch) with `body_vox` clear air above; returns standing feet y.
    fn open_at(&mut self, x_m: i32, z_m: i32) -> Option<i32> {
        self.open_within(x_m, z_m, 2)
    }

    /// Solid ground (`±1` voxel across a `3×3` patch, wider than a zombie's body) with `body_vox` clear air above.
    fn standable_at(&mut self, x_m: i32, z_m: i32) -> Option<i32> {
        self.open_within(x_m, z_m, 1)
    }

    fn find_open_near(&mut self, x_m: i32, z_m: i32, max_offset_m: i32) -> (i32, i32, i32) {
        for radius in 0..=max_offset_m {
            for dz in -radius..=radius {
                for dx in -radius..=radius {
                    if dx.abs().max(dz.abs()) == radius
                        && let Some(y) = self.open_at(x_m + dx, z_m + dz)
                    {
                        return (x_m + dx, z_m + dz, y);
                    }
                }
            }
        }
        panic!("no open ground found within ±{max_offset_m} m of ({x_m}, {z_m})");
    }

    #[allow(clippy::cast_precision_loss)] // vertical voxel heights are well under 1024
    fn patch_stats(&mut self, cx: i32, cz: i32) -> (usize, f32, f32) {
        let (mut open, mut min_y, mut max_y) = (0usize, f32::INFINITY, f32::NEG_INFINITY);
        for dz in (-8..=8_i32).step_by(2) {
            for dx in (-8..=8_i32).step_by(2) {
                let y_m = (self.ground.top((cx + dx) * 2, (cz + dz) * 2) + 1) as f32 * VOXEL_METRES;
                min_y = min_y.min(y_m);
                max_y = max_y.max(y_m);
                if dx.abs() <= 6 && dz.abs() <= 6 && self.standable_at(cx + dx, cz + dz).is_some() {
                    open += 1;
                }
            }
        }
        (open, min_y, max_y)
    }

    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)] // voxel height and clamped forward axis
    fn steer_fly(&mut self, pos: &MorkPosition, target: (f64, f64), clear_m: f32, slow: bool) -> (MoveInput, f32) {
        let target = MorkPosition::at_metres([target.0, 0.0, target.1]).expect("target in world");
        let [dx, _, dz] = pos.to(&target);
        let dist = dx.hypot(dz);
        let [vx, _, vz] = pos.voxel();
        let ground_m = (self.ground.top(vx, vz) + 1) as f32 * VOXEL_METRES;
        let dy = (ground_m + clear_m) - pos_y_m(pos);
        let (forward, yaw) = if slow && dist < 1.5 {
            (0, 0)
        } else if slow {
            (((dist / 8.0).clamp(0.15, 1.0) * f32::from(FULL_INPUT)).round() as i8, yaw_toward(dx, dz))
        } else {
            (FULL_INPUT, yaw_toward(dx, dz))
        };
        (MoveInput { forward, yaw, jump: dy > 2.0, descend: dy < -2.0, ..MoveInput::default() }, dist)
    }
}

fn start_herd_server(stage_ticks: u32, overrides: StagedOverrides, change: impl FnOnce(&mut ServerContent)) -> Server {
    crate::support::start_server_staged_custom(TICK_HZ, stage_ticks, overrides, |mut content| {
        content.world.mobs.clear();
        content.world.herd_seeds.clear();
        content.world.herds.as_mut().expect("herds content present").edited_margin_m = 0;
        change(&mut content);
        content
    })
}

fn crowd_view_drawing() -> View {
    let (mut spec, start, view_distance) = crowd_view();
    let client = ClientContent::load(&crate::support::content_folder()).expect("client content loads");
    spec.remote_actors = client.world.remote_actors;
    (spec, start, view_distance)
}

fn walk_pace_forward() -> i8 {
    let habitus = crate::support::player_habitus();
    let ft = habitus.fly_through().expect("player habitus supports FlyThrough");
    #[allow(clippy::cast_possible_truncation)] // clamped into 0.0..=127.0
    let forward = ((habitus.walk_speed / ft.speed).clamp(0.0, 1.0) * 127.0).round() as i8;
    forward.max(1)
}

fn server_missed_ticks(server: &Server) -> u64 {
    server.stats().missed_ticks // wall: measure
}

fn live_mobs_on_tick(tick: &TickStages) -> u64 {
    MobState::ALL.into_iter().map(|state| tick.states.of(state)).sum()
}

fn count_live_mobs_now(server: &Server) -> u64 {
    server.record_stages();
    let start = server.stats().ticks;
    wait_for("server ticks to sample live mobs", || server.stats().ticks, |&ticks| ticks >= start + 3);
    let log = server.take_stages().expect("stage log kept");
    live_mobs_on_tick(log.ticks().last().expect("at least one recorded tick"))
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // heading in [0, TAU) scales into 0..65536
fn yaw_toward(dx: f32, dz: f32) -> u16 {
    (dx.atan2(dz).rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU * 65_536.0) as u32 as u16
}

#[allow(clippy::cast_precision_loss)] // vertical chunk index lies within -64..64
fn pos_y_m(pos: &MorkPosition) -> f32 {
    pos.chunk[1] as f32 * CHUNK_EDGE_METRES as f32 + pos.offset[1]
}

fn chunk_of(pos: &MorkPosition) -> ChunkPos {
    ChunkPos::new(pos.chunk[0], pos.chunk[1], pos.chunk[2])
}

fn update_look(client: &mut ScriptedClient, now: ChunkPos, last: &mut ChunkPos, vd: MorkViewDistance, min: i32) {
    let dist = (now.x - last.x).abs().max((now.y - last.y).abs()).max((now.z - last.z).abs());
    if dist >= min {
        client.look_from(now, vd);
        *last = now;
    }
}

fn wait_all_drawn(players: &mut [ScriptedClient], what: &str) {
    let mut guard = HangGuard::start();
    let mut opened = vec![false; players.len()];
    loop {
        for (player, done) in players.iter_mut().zip(&mut opened) {
            player.stand_if_placed();
            let world = player.view().world;
            *done |= world.view_distance_chunks > 0 && is_drawn(&world);
        }
        let count = opened.iter().filter(|&&done| done).count();
        if count == players.len() {
            return;
        }
        guard.saw((count as u64, players.len() as u64));
        guard.check(what);
        std::thread::sleep(Duration::from_millis(1)); // wall: pace
    }
}

fn open_fliers(players: &mut [ScriptedClient], view: &View, drawing: bool, what: &str) -> Vec<ChunkPos> {
    let mut chunks = Vec::with_capacity(players.len());
    for player in &mut *players {
        let chunk = chunk_of(&player.player().position);
        if drawing {
            player.load_actors();
        }
        player.begin_world(&view.0);
        player.look_from(chunk, view.2);
        chunks.push(chunk);
    }
    wait_all_drawn(players, what);
    for player in players {
        player.choose_mode(MorkMovementMode::FlyThrough);
    }
    chunks
}

fn seat_flying_crowd(server: &Server) -> (Vec<ScriptedClient>, Vec<ChunkPos>, MorkViewDistance) {
    let mut players: Vec<ScriptedClient> = (0..CROWD).map(|_| ScriptedClient::start(None)).collect();
    join_together(server, &mut players);
    let view = crowd_view();
    let chunks = open_fliers(&mut players, &view, false, "crowd initial views");
    (players, chunks, view.2)
}

fn close_and_stop(server: Server, mut players: impl AsMut<[ScriptedClient]>) {
    let slice = players.as_mut();
    for player in &mut *slice {
        player.disconnect();
    }
    let mut guard = HangGuard::start();
    loop {
        let closed: usize = slice.iter_mut().map(|p| usize::from(p.view().state == MorkConnState::Closed)).sum();
        if closed == slice.len() {
            break;
        }
        guard.saw((closed as u64, slice.len() as u64));
        guard.check("the clients to close");
        std::thread::sleep(Duration::from_millis(1)); // wall: pace
    }
    drop(players);
    server.stop();
}

struct FlyGoal<'a> {
    clearance_m: f32,
    tol_m: f32,
    max_ticks: u64,
    view_distance: MorkViewDistance,
    what: &'a str,
}

fn fly_to_targets(
    server: &Server,
    players: &mut [ScriptedClient],
    targets: &[(f64, f64)],
    last_chunks: &mut [ChunkPos],
    terrain: &mut Terrain,
    goal: &FlyGoal<'_>,
    mut on_poll: impl FnMut(),
) {
    let mut budget = TickBudget::start(server, goal.max_ticks);
    loop {
        let mut all_arrived = true;
        for (i, player) in players.iter_mut().enumerate() {
            let pos = player.player().position;
            update_look(player, chunk_of(&pos), &mut last_chunks[i], goal.view_distance, 2);
            let (input, dist) = terrain.steer_fly(&pos, targets[i], goal.clearance_m, true);
            all_arrived &= dist <= goal.tol_m;
            player.walk_once_a_tick(input);
        }
        on_poll();
        if all_arrived {
            return;
        }
        budget.check(server, goal.what);
        std::thread::sleep(POLL_PACE); // wall: pace
    }
}

fn prepare_edge_fliers(
    server: &Server,
    players: &mut [ScriptedClient],
    flight_y_m: f32,
    name: &str,
    checks: &mut Checks,
) -> (Vec<ChunkPos>, MorkViewDistance) {
    let view = crowd_view_drawing();
    let mut last_chunks = open_fliers(players, &view, true, &format!("{name} initial views"));
    let mut climb_budget = TickBudget::start(server, 600);
    loop {
        let mut all_there = true;
        for (player, last) in players.iter_mut().zip(&mut last_chunks) {
            let pos = player.player().position;
            update_look(player, chunk_of(&pos), last, view.2, 1);
            let dy = flight_y_m - pos_y_m(&pos);
            all_there &= dy.abs() <= 1.0;
            player.walk_once_a_tick(MoveInput { jump: dy > 1.0, descend: dy < -1.0, ..MoveInput::default() });
        }
        if all_there {
            break;
        }
        climb_budget.check(server, &format!("{name} climb to altitude"));
        std::thread::sleep(POLL_PACE); // wall: pace
    }
    wait_all_drawn(players, &format!("{name} views drawn at altitude"));
    let start_seqs: Vec<u32> = players.iter_mut().map(|p| p.view().player.applied_seq).collect();
    let mut settle_budget = TickBudget::start(server, 300);
    loop {
        let mut settled = true;
        for (player, &start_seq) in players.iter_mut().zip(&start_seqs) {
            let _ = player.play(MoveInput::default());
            let p = player.view().player;
            let vel = p.velocity;
            let speed_sq = vel[0] * vel[0] + vel[1] * vel[1] + vel[2] * vel[2];
            settled &= p.applied_seq > start_seq && speed_sq < 0.05 * 0.05;
        }
        if settled {
            for player in players {
                player.clear_prediction_counts();
            }
            break;
        }
        settle_budget.check(server, &format!("{name} settle before flight"));
        std::thread::sleep(POLL_PACE); // wall: pace
    }
    let unfolded_before = server.stats().herds.unfolded;
    checks.check(name, unfolded_before == 0, || format!("herds unfolded before flight began ({unfolded_before})"));
    (last_chunks, view.2)
}

struct ChunkSpec {
    phase: &'static str,
    chunk_ticks: u64,
    capacity: usize,
    max_elapsed: u64,
}

fn record_chunks(
    server: &Server,
    spec: &ChunkSpec,
    checks: &mut Checks,
    mut qualify: impl FnMut(&TickStages) -> bool,
    mut on_poll: impl FnMut(),
) -> Vec<TickStages> {
    let loop_start = server.stats().ticks;
    let (mut recorded, mut qualifying, mut chunk) = (Vec::new(), 0usize, 0usize);
    while qualifying < REQUIRED_KIND_TICKS && server.stats().ticks.saturating_sub(loop_start) < spec.max_elapsed {
        chunk += 1;
        let missed_before = server_missed_ticks(server);
        server.record_stages();
        let start_stats = server.stats();
        let after_start = start_stats.last_tick();
        let target = start_stats.ticks + spec.chunk_ticks;
        let mut budget = TickBudget::start(server, spec.chunk_ticks + 120);
        let what = format!("{} chunk {chunk}", spec.phase);
        while budget.check(server, &what) < target {
            on_poll();
            std::thread::sleep(POLL_PACE); // wall: pace
        }
        let before_end = server.stats().last_tick();
        let log = server.take_stages().expect("kept");
        let skipped = server_missed_ticks(server).saturating_sub(missed_before);
        let window = ChunkWindow { chunk, after_start, before_end, skipped, capacity: spec.capacity };
        judge_chunk_log(spec.phase, log.ticks(), window, checks);
        for &tick in log.ticks() {
            if qualify(&tick) {
                qualifying += 1;
            }
            recorded.push(tick);
        }
    }
    recorded
}

/// Vertex `leg % 4` of diamond `group` (`cz = ±450`, `D = 288 m`): 45-degree edges keep Chebyshev spacing equal
/// to `arc_length / sqrt(2)` around corners too, eliminating corner bursts and turnaround dead time.
fn diamond_vertex(group: usize, leg: usize) -> (i32, i32) {
    let cz = TABLE_DIAMOND_CZ[group];
    match leg % 4 {
        0 => (0, cz + TABLE_DIAMOND_D),
        1 => (TABLE_DIAMOND_D, cz),
        2 => (0, cz - TABLE_DIAMOND_D),
        _ => (-TABLE_DIAMOND_D, cz),
    }
}

fn table_herd_spots(terrain: &mut Terrain) -> Vec<(i32, i32)> {
    let mut spots = Vec::with_capacity(48);
    for group in 0..2 {
        for edge in 0..4 {
            let ((x0, z0), (x1, z1)) = (diamond_vertex(group, edge), diamond_vertex(group, edge + 1));
            let (sx, sz) = ((x1 - x0) / 6, (z1 - z0) / 6);
            for step in 0..6 {
                let (ox, oz, _) = terrain.find_open_near(x0 + sx * step, z0 + sz * step, 12);
                spots.push((ox, oz));
            }
        }
    }
    spots
}

fn configure_table_content(content: &mut ServerContent, zombie_key: &str, spots: &[(i32, i32)]) {
    content.capacity.players = u32::try_from(CROWD).expect("crowd fits u32");
    content.capacity.actors = 512;
    content.players.spawn_x = 0;
    content.players.spawn_z = 0;
    content.players.spawn_spacing_voxels = SPAWN_SPACING_VOXELS;
    content.world.checkpoint_s = *CHECKPOINT_SECONDS.start();
    content.world.herds.as_mut().expect("herds content present").fold_after_s = 2;
    seed_fixed_herds(content, "tbl", zombie_key, TABLE_HERD_SIZE, spots);
}

struct TableShuttle<'a> {
    players: &'a mut [ScriptedClient],
    last_chunks: &'a mut [ChunkPos],
    view_distance: MorkViewDistance,
    terrain: &'a mut Terrain,
    legs: [usize; 2],
}

impl TableShuttle<'_> {
    fn warm_up(&mut self, server: &Server) {
        let mut budget = TickBudget::start(server, 1_200);
        loop {
            let herds = server.stats().herds;
            if u64::from(herds.live) >= TABLE_MIN_LIVE && herds.folds.total() > 0 {
                return;
            }
            self.step();
            budget.check(server, "hordes.table churn warm-up");
            std::thread::sleep(POLL_PACE); // wall: pace
        }
    }

    fn step(&mut self) {
        let mut reached = [true; 2];
        for (i, player) in self.players.iter_mut().enumerate() {
            let group = usize::from(i >= 4);
            let (vx, vz) = diamond_vertex(group, self.legs[group]);
            let target = (f64::from(vx), f64::from(vz) + TABLE_LANE_Z_OFF[i % 4]);
            let pos = player.player().position;
            update_look(player, chunk_of(&pos), &mut self.last_chunks[i], self.view_distance, 2);
            let (input, dist) = self.terrain.steer_fly(&pos, target, 6.0, false);
            reached[group] &= dist <= 8.0;
            player.walk_once_a_tick(input);
        }
        for (leg, done) in self.legs.iter_mut().zip(reached) {
            if done {
                *leg = (*leg + 1) % 4;
            }
        }
    }
}

fn check_kill_capture(server: &Server, kill_scratch: &Scratch, churn_ms: &mut Option<u64>, captured: &mut bool) {
    if *captured {
        return;
    }
    let stats = server.stats();
    if churn_ms.is_none() && stats.herds.unfolded > 0 && stats.herds.folds.total() > 0 {
        let day = crate::support::shared().time().day();
        let ms = u64::try_from(day.game_ms(u64::from(day.start_ms()), TICK_HZ, stats.last_tick()))
            .expect("game_ms fits u64");
        *churn_ms = Some(ms);
    }
    if churn_ms.is_some_and(|at| stats.confirmed_game_ms > at) {
        std::fs::copy(server.data_dir().join("world.save"), kill_scratch.path().join("world.save"))
            .expect("copy world.save mid-churn");
        *captured = true;
    }
}

fn record_table_churn(
    server: &Server,
    shuttle: &mut TableShuttle<'_>,
    kill_scratch: &Scratch,
    checks: &mut Checks,
) -> (Vec<TickStages>, bool) {
    let (mut churn_ms, mut captured) = (None, false);
    let cap = usize::try_from(TABLE_STAGE_CAPACITY).expect("capacity fits usize");
    let spec = ChunkSpec { phase: "hordes.table", chunk_ticks: 300, capacity: cap, max_elapsed: 6_000 };
    let recorded = record_chunks(
        server,
        &spec,
        checks,
        |t| t.herds.placed > 0 && live_mobs_on_tick(t) >= TABLE_MIN_LIVE,
        || {
            shuttle.step();
            check_kill_capture(server, kill_scratch, &mut churn_ms, &mut captured);
        },
    );
    if !captured {
        let target = server.stats().ticks + 900;
        let mut budget = TickBudget::start(server, 1_020);
        while !captured && budget.check(server, "hordes.kill mid-churn checkpoint") < target {
            shuttle.step();
            check_kill_capture(server, kill_scratch, &mut churn_ms, &mut captured);
            std::thread::sleep(POLL_PACE); // wall: pace
        }
    }
    (recorded, captured)
}

fn report_and_judge_table(recorded: &[TickStages], herds_after: HerdStats, checks: &mut Checks) {
    let try_ticks = classify_try_ticks(recorded);
    let (qualifying, below) = partition_placing_by_occupancy(&try_ticks.placing, TABLE_MIN_LIVE);
    let lim = tick_budget();
    judge_try_kind("hordes.table.placing", &qualifying, REQUIRED_KIND_TICKS, lim, HERDS_ACTIVE_P99_LIMIT, checks);
    report("hordes.table.placing.under_occupancy", below as u64, "ticks");
    judge_try_kind("hordes.table.refused", &try_ticks.refused, 0, lim, HERDS_ACTIVE_P99_LIMIT, checks);
    let max_care = recorded.iter().map(|t| t.full_care_checks).max().unwrap_or(0);
    report("hordes.table.full_care_checks.max", u64::from(max_care), "mobs");
    report("hordes.table.recorded_ticks", recorded.len() as u64, "ticks");
    let (unfolded, folds) = (herds_after.unfolded, herds_after.folds.total());
    report("hordes.table.unfolded", unfolded, "members");
    report("hordes.table.folds", folds, "members");
    report("hordes.table.live.max", recorded.iter().map(live_mobs_on_tick).max().unwrap_or(0), "mobs");
    checks.check("hordes.table", unfolded > 0 && folds > 0, || {
        format!("expected unfolding and folding during churn (unfolded {unfolded}, folds {folds})")
    });
}

fn run_table_and_kill(checks: &mut Checks) {
    let (zombie_kind, zombie_key) = crate::support::herding_kind();
    let mut terrain = Terrain::for_kind(zombie_kind);
    let spots = phase("hordes.table.search", Kind::SetUp, || table_herd_spots(&mut terrain));
    let server = phase("hordes.table.start", Kind::SetUp, || {
        start_herd_server(TABLE_STAGE_CAPACITY, StagedOverrides::default(), |c| {
            configure_table_content(c, &zombie_key, &spots);
        })
    });
    let (mut players, mut last_chunks, view_distance) =
        phase("hordes.table.join", Kind::SetUp, || seat_flying_crowd(&server));
    let kill_scratch = Arc::new(Scratch::new("hordes-kill"));
    // Group 1 starts half a herd spacing (24 m Chebyshev) past its top vertex to interleave the two fold waves.
    let starts: Vec<(f64, f64)> = (0..CROWD)
        .map(|i| {
            let (x, z) = if i < 4 {
                (0, TABLE_DIAMOND_CZ[0] + TABLE_DIAMOND_D)
            } else {
                (24, TABLE_DIAMOND_CZ[1] + TABLE_DIAMOND_D - 24)
            };
            (f64::from(x), f64::from(z) + TABLE_LANE_Z_OFF[i % 4])
        })
        .collect();
    let goal = FlyGoal { clearance_m: 6.0, tol_m: 6.0, max_ticks: 2_400, view_distance, what: "hordes.table starts" };
    phase("hordes.table.fly", Kind::SetUp, || {
        fly_to_targets(&server, &mut players, &starts, &mut last_chunks, &mut terrain, &goal, || {});
    });
    let mut shuttle = TableShuttle {
        players: &mut players,
        last_chunks: &mut last_chunks,
        view_distance,
        terrain: &mut terrain,
        legs: [1, 1],
    };
    phase("hordes.table.warm_up", Kind::SetUp, || shuttle.warm_up(&server));
    let (recorded, captured) =
        phase("hordes.table", Kind::Measuring, || record_table_churn(&server, &mut shuttle, &kill_scratch, checks));
    let herds_after = server.stats().herds;
    phase("hordes.table.stop", Kind::SetUp, || close_and_stop(server, players));
    report_and_judge_table(&recorded, herds_after, checks);

    phase("hordes.kill", Kind::Measuring, || {
        checks.check("hordes.kill", captured, || "no periodic checkpoint committed mid-churn".to_owned());
        if !captured {
            return;
        }
        let overrides = StagedOverrides { data: Some(kill_scratch), ..StagedOverrides::default() };
        let restarted = start_herd_server(0, overrides, |c| configure_table_content(c, &zombie_key, &spots));
        wait_for("hordes.kill restarted server first tick", || restarted.stats().ticks, |&ticks| ticks >= 1);
        let rec = restarted.stats().herds;
        let total = rec.live + rec.folded;
        report("hordes.kill.live", u64::from(rec.live), "members");
        report("hordes.kill.folded", u64::from(rec.folded), "members");
        report("hordes.kill.total", u64::from(total), "members");
        report("hordes.kill.herds", u64::from(rec.herds), "herds");
        checks.check("hordes.kill", total == TABLE_SEEDED_TOTAL, || {
            format!(
                "expected {TABLE_SEEDED_TOTAL} total after kill, got {total} (live {}, folded {})",
                rec.live, rec.folded
            )
        });
        checks.check("hordes.kill", rec.live > 0 && rec.folded > 0, || {
            format!("expected live and folded after kill, got live {} and folded {}", rec.live, rec.folded)
        });
        restarted.stop();
    });
}

struct SiteColumns {
    primary: Vec<(i32, i32)>,
    backups: Vec<(i32, i32)>,
}

/// The open columns about a site, up to eight more than its mobs.
fn open_columns(terrain: &mut Terrain, (sx, sz): (i32, i32)) -> Vec<(i32, i32)> {
    let mut taken = HashSet::new();
    let mut cols = Vec::with_capacity(NO_GROUND_SITE_MOBS + 8);
    'site: for step in [3_usize, 2] {
        for dz in (-44..=44_i32).step_by(step) {
            for dx in (-44..=44_i32).step_by(step) {
                let col = (sx + dx, sz + dz);
                if !taken.contains(&col) && terrain.open_at(col.0, col.1).is_some() {
                    taken.insert(col);
                    cols.push(col);
                    if cols.len() == NO_GROUND_SITE_MOBS + 8 {
                        break 'site;
                    }
                }
            }
        }
        if cols.len() >= NO_GROUND_SITE_MOBS + 6 {
            break;
        }
    }
    cols
}

fn collect_site_open_columns(terrain: &mut Terrain, centres: [(i32, i32); 4]) -> SiteColumns {
    let (mut primary, mut backups) = (Vec::with_capacity(NO_GROUND_SITE_MOBS * 4), Vec::with_capacity(32));
    for (sx, sz) in centres {
        let cols = open_columns(terrain, (sx, sz));
        assert!(cols.len() >= NO_GROUND_SITE_MOBS, "site ({sx}, {sz}) found only {} open columns", cols.len());
        primary.extend_from_slice(&cols[..NO_GROUND_SITE_MOBS]);
        backups.extend_from_slice(&cols[NO_GROUND_SITE_MOBS..]);
    }
    assert!(backups.len() >= 24, "expected at least 24 backup columns, got {}", backups.len());
    SiteColumns { primary, backups }
}

/// The four sites about a player of `hordes.no_ground`, the first about the player itself.
const fn site_centres((px, pz): (i32, i32)) -> [(i32, i32); 4] {
    [(px, pz), (px + 260, pz), (px, pz + 260), (px + 260, pz + 260)]
}

/// How far from a herd's place all the ground is too steep to stand on: past the metre its spots lie within, by a
/// zombie's radius and more.
const STEEP_ABOUT_M: f32 = 1.5;

/// The furthest of the players looked at for `hordes.no_ground`'s on the map, in kilometres from the spawn.
const STEEP_SEARCH_KM: i32 = 8;

/// On the map, which has no cave: a player, nearest the spawn first on a grid of a kilometre, with eight herds' places
/// 112 to 144 m from it on land too steep to stand on, and its sites' open columns about it.
fn find_steep_herds(terrain: &mut Terrain) -> BlockedHerds {
    let [spawn_x, spawn_z] = crate::support::ground::spawn().map(|voxel| voxel / 2);
    let mut players: Vec<(i32, i32)> = (-STEEP_SEARCH_KM..=STEEP_SEARCH_KM)
        .flat_map(|x| (-STEEP_SEARCH_KM..=STEEP_SEARCH_KM).map(move |z| (x, z)))
        .collect();
    players.sort_by_key(|&(x, z)| (x * x + z * z, x, z));
    for (px, pz) in players.into_iter().map(|(x, z)| (spawn_x + x * 1_000, spawn_z + z * 1_000)) {
        let mut herds: Vec<(i32, i32)> = Vec::with_capacity(8);
        let ring = (-144..=144_i32)
            .step_by(2)
            .flat_map(|dz| (-144..=144_i32).step_by(2).map(move |dx| (dx, dz)))
            .filter(|&(dx, dz)| dx.abs().max(dz.abs()) >= 112);
        for (x, z) in ring.map(|(dx, dz)| (px + dx, pz + dz)) {
            let apart = herds.iter().all(|&(ox, oz)| (x - ox).abs().max((z - oz).abs()) >= 6);
            if apart && terrain.ground.steep_within([x, z], STEEP_ABOUT_M) {
                herds.push((x, z));
                if herds.len() == 8 {
                    break;
                }
            }
        }
        if herds.len() == 8
            && site_centres((px, pz)).into_iter().all(|at| open_columns(terrain, at).len() >= NO_GROUND_SITE_MOBS)
        {
            return BlockedHerds { players: vec![(px, pz)], herds };
        }
    }
    panic!(
        "no player within {STEEP_SEARCH_KM} km of the spawn has eight places 112 to 144 m from it on land too steep \
         to stand on for {STEEP_ABOUT_M} m about, and {NO_GROUND_SITE_MOBS} open columns at each of its four sites"
    );
}

fn judge_no_ground_run(recorded: &[TickStages], herds: HerdStats, live: (u64, u64), checks: &mut Checks) {
    judge_no_ground_ticks(recorded, tick_budget(), checks);
    if !recorded.is_empty() {
        print_herd_parts(recorded);
    }
    let placing_count = recorded.iter().filter(|t| t.herds.placed > 0).count();
    let (folded, hlive, folds) = (herds.folded, herds.live, herds.folds.total());
    report("hordes.no_ground.live_start", live.0, "mobs");
    report("hordes.no_ground.live_end", live.1, "mobs");
    report("hordes.no_ground.folded_end", u64::from(folded), "members");
    checks.check("hordes.no_ground", placing_count == 0 && herds.unfolded == 0, || {
        format!("blocked herds unfolded (placing ticks {placing_count}, unfolded {})", herds.unfolded)
    });
    checks.check("hordes.no_ground", folded == NO_GROUND_HIDDEN_TOTAL && hlive == 0 && folds == 0, || {
        format!("expected {NO_GROUND_HIDDEN_TOTAL} folded and 0 live/folds, got {folded}/{hlive}/{folds}")
    });
    checks.check("hordes.no_ground", live.0 == NO_GROUND_LIVE_MOBS && live.1 == NO_GROUND_LIVE_MOBS, || {
        format!("expected {NO_GROUND_LIVE_MOBS} live mobs conserved, got start {}, end {}", live.0, live.1)
    });
}

fn run_no_ground(checks: &mut Checks) {
    let (zombie_kind, zombie_key) = crate::support::herding_kind();
    let max_coord_m = MAX_SPAWN_VOXELS / 2 - 400;
    let mut terrain = Terrain::for_kind(zombie_kind);
    let blocked = phase("hordes.no_ground.search", Kind::SetUp, || {
        if terrain.ground.faceted() {
            find_steep_herds(&mut terrain)
        } else {
            find_blocked_herds_within(&crate::support::content_folder(), zombie_kind, 1, 8, 1, 112..=144, max_coord_m)
        }
    });
    let (px, pz) = blocked.players[0];
    let max_vox = i64::from(MAX_SPAWN_VOXELS);
    assert!(i64::from(px.abs() + 400) * 2 <= max_vox, "blocked player x {px} m exceeds spawn bounds");
    assert!(i64::from(pz.abs() + 400) * 2 <= max_vox, "blocked player z {pz} m exceeds spawn bounds");
    let centres = site_centres((px, pz));
    let SiteColumns { primary: mob_cols, backups } =
        phase("hordes.no_ground.columns", Kind::SetUp, || collect_site_open_columns(&mut terrain, centres));
    let start = || {
        start_herd_server(600, StagedOverrides::default(), |c| {
            c.capacity.players = u32::try_from(CROWD).expect("crowd fits u32");
            c.capacity.actors = 512;
            c.players.spawn_x = px * 2 - 14;
            c.players.spawn_z = pz * 2;
            c.players.spawn_spacing_voxels = SPAWN_SPACING_VOXELS;
            let herds = c.world.herds.as_mut().expect("herds content present");
            (herds.near_radius_m, herds.widen_after_s, herds.fold_after_s) = (1, 3_600, 3_600);
            for (i, &(mx, mz)) in mob_cols.iter().enumerate() {
                let spawn = MobSpawnContent { kind: zombie_key.clone(), x: mx * 2, z: mz * 2, heading_deg: 0.0 };
                assert!(c.world.mobs.insert(format!("mork.gate:ng_{i:03}"), spawn).is_none());
            }
            seed_fixed_herds(c, "ng", &zombie_key, 32, &blocked.herds);
        })
    };
    let server = phase("hordes.no_ground.start", Kind::SetUp, || {
        let server = start();
        wait_for("hordes.no_ground first server tick", || server.stats().ticks, |&ticks| ticks >= 1);
        server
    });
    let mut live_start = count_live_mobs_now(&server);
    if live_start < NO_GROUND_LIVE_MOBS {
        let mut needed = NO_GROUND_LIVE_MOBS - live_start;
        for &(bx, bz) in &backups {
            if needed == 0 {
                break;
            }
            if server.spawn_mob(zombie_kind, bx * 2, bz * 2, 0.0).is_ok() {
                needed -= 1;
            }
        }
        live_start = count_live_mobs_now(&server);
    }
    let (mut players, mut last_chunks, view_distance) =
        phase("hordes.no_ground.join", Kind::SetUp, || seat_flying_crowd(&server));
    let targets: Vec<(f64, f64)> = (0..CROWD)
        .map(|i| {
            let (sx, sz) = centres[i / 2];
            (f64::from(sx), f64::from(sz) + if i.is_multiple_of(2) { -2.0 } else { 2.0 })
        })
        .collect();
    let goal = FlyGoal { clearance_m: 2.0, tol_m: 4.0, max_ticks: 1_500, view_distance, what: "no_ground sites" };
    phase("hordes.no_ground.fly", Kind::SetUp, || {
        fly_to_targets(&server, &mut players, &targets, &mut last_chunks, &mut terrain, &goal, || {});
    });
    let spec = ChunkSpec { phase: "hordes.no_ground", chunk_ticks: 300, capacity: 600, max_elapsed: 1_500 };
    let recorded = phase("hordes.no_ground", Kind::Measuring, || {
        record_chunks(
            &server,
            &spec,
            checks,
            |t| t.herds.tries > 0 && t.herds.placed == 0 && t.herds.reads > NO_GROUND_MIN_READS,
            || {
                for player in &mut players {
                    player.walk_once_a_tick(MoveInput::default());
                }
            },
        )
    });
    let herds_after = server.stats().herds;
    let live_end = recorded.last().map_or(0, live_mobs_on_tick);
    phase("hordes.no_ground.stop", Kind::SetUp, || close_and_stop(server, players));
    judge_no_ground_run(&recorded, herds_after, (live_start, live_end), checks);
}

fn find_edge_corridor(terrain: &mut Terrain) -> (i32, i32, f32, Vec<(i32, i32)>) {
    for rz in 0..80_i32 {
        for rx in 0..400_i32 {
            let (base_x, base_z) = (rx * 500, rz * 500);
            if terrain.open_at(base_x, base_z).is_none() {
                continue;
            }
            let (mut min_y, mut max_y) = (f32::INFINITY, f32::NEG_INFINITY);
            let (mut places, mut valid) = (Vec::with_capacity(8), true);
            'grid: for xo in [170, 392] {
                for zo in [-42, -14, 14, 42] {
                    let mut chosen = None;
                    'jitter: for dz in [0, -4, 4] {
                        for dx in [0, -4, 4] {
                            let (hx, hz) = (base_x + xo + dx, base_z + zo + dz);
                            let (open, lo, hi) = terrain.patch_stats(hx, hz);
                            if open >= 16 {
                                chosen = Some((hx, hz, lo, hi));
                                break 'jitter;
                            }
                        }
                    }
                    let Some((hx, hz, lo, hi)) = chosen else {
                        valid = false;
                        break 'grid;
                    };
                    min_y = min_y.min(lo);
                    max_y = max_y.max(hi);
                    if max_y - min_y > 64.0 {
                        valid = false;
                        break 'grid;
                    }
                    places.push((hx, hz));
                }
            }
            if valid {
                return (base_x, base_z, f32::midpoint(min_y, max_y), places);
            }
        }
    }
    panic!("no flat open corridor found for hordes.edge");
}

struct FlightSpec<'a> {
    zombie_kind: u8,
    view_distance: MorkViewDistance,
    max_ticks: u64,
    what: &'a str,
}

/// Drives walk-pace flights while pumping each client's real actor frame and collecting drawn zombie sightings.
fn fly_and_collect_sightings(
    server: &Server,
    players: &mut [ScriptedClient],
    inputs: &[MoveInput],
    last_chunks: &mut [ChunkPos],
    spec: &FlightSpec<'_>,
    mut reached: impl FnMut(usize, &MorkPosition) -> bool,
) -> Vec<Vec<Sighting>> {
    let mut last_clocks: Vec<u64> = players.iter_mut().map(|p| p.view().clock_tick).collect();
    let mut trackers: Vec<SightTracker> = (0..players.len()).map(|_| SightTracker::default()).collect();
    let mut done = vec![false; players.len()];
    let mut rows = Vec::new();
    let mut last_frame = Instant::now(); // wall: pace
    let mut budget = TickBudget::start(server, spec.max_ticks);
    loop {
        let now = Instant::now(); // wall: pace
        let dt_s = now.duration_since(last_frame).as_secs_f32(); // wall: pace
        last_frame = now;
        for (i, player) in players.iter_mut().enumerate() {
            let frame = player.drawn_zombies_frame(dt_s, spec.zombie_kind);
            update_look(player, chunk_of(&frame.player.position), &mut last_chunks[i], spec.view_distance, 1);
            rows.clear();
            for &(handle, off) in &frame.drawn {
                rows.push((handle, off[0].abs().max(off[2].abs())));
            }
            trackers[i].observe(frame.clock_tick, &rows);
            done[i] |= reached(i, &frame.player.position);
            if frame.clock_tick > last_clocks[i] {
                last_clocks[i] = frame.clock_tick;
                let _ = player.play(if done[i] { MoveInput::default() } else { inputs[i] });
            }
        }
        if done.iter().all(|&d| d) {
            return trackers.into_iter().map(SightTracker::into_sightings).collect();
        }
        budget.check(server, spec.what);
        std::thread::sleep(FRAME_PACE); // wall: pace
    }
}

fn run_crossing_edge(checks: &mut Checks, impaired: bool) {
    let name = if impaired { "hordes.edge.rtt100" } else { "hordes.edge.clean" };
    phase(name, Kind::Measuring, || {
        let (zombie_kind, zombie_key) = crate::support::herding_kind();
        let mut terrain = Terrain::for_kind(zombie_kind);
        let (base_x, base_z, flight_y_m, places) = find_edge_corridor(&mut terrain);
        let (server_link, client_link) = if impaired {
            let link = |seed| Some(LinkConditions::new(Duration::from_millis(50), 0.02, seed).expect("valid link"));
            (link(1), link(2))
        } else {
            (None, None)
        };
        let server = start_herd_server(0, StagedOverrides { link: server_link, ..StagedOverrides::default() }, |c| {
            c.capacity.players = 1;
            c.capacity.actors = 360;
            c.players.spawn_x = base_x * 2;
            c.players.spawn_z = base_z * 2;
            c.players.spawn_spacing_voxels = 4;
            c.world.herds.as_mut().expect("herds content present").fold_after_s = 60;
            seed_fixed_herds(c, "edge", &zombie_key, 44, &places);
        });
        let mut players = [ScriptedClient::start(client_link)];
        join_together(&server, &mut players);
        let (mut last_chunks, view_distance) = prepare_edge_fliers(&server, &mut players, flight_y_m, name, checks);
        let start_ref = players[0].player().position;
        let fly_input = MoveInput { forward: walk_pace_forward(), yaw: YAW_EAST, ..MoveInput::default() };
        let what = format!("{name} player to fly 320 m at walk pace");
        let flight = FlightSpec { zombie_kind, view_distance, max_ticks: 3_600, what: &what };
        let skipped_before = server_missed_ticks(&server);
        let [sightings]: [Vec<Sighting>; 1] =
            fly_and_collect_sightings(&server, &mut players, &[fly_input], &mut last_chunks, &flight, |_, pos| {
                start_ref.to(pos)[0] >= 320.0
            })
            .try_into()
            .expect("one player");
        let server_skipped = server_missed_ticks(&server).saturating_sub(skipped_before);
        let pred = players[0].view().prediction.counts;
        close_and_stop(server, players);
        let bound = if impaired { EDGE_IMPAIRED } else { EDGE_CLEAN };
        judge_edge_distances(name, &sightings, bound, EDGE_MIN_SEEN, server_skipped, checks);
        report(&format!("{name}.prediction.comparable"), pred.comparable, "replays");
        report(&format!("{name}.prediction.stalls"), pred.stalls, "stalls");
        checks.check(name, pred.comparable > 0, || {
            "prediction recorded no comparable replays during walk-pace flight".to_owned()
        });
    });
}

fn find_opposite_corridor(terrain: &mut Terrain) -> (i32, i32, f32) {
    for rz in 0..80_i32 {
        for rx in 0..400_i32 {
            let (cx, cz) = (rx * 500, rz * 500);
            if terrain.open_at(cx - OPPOSITE_HALF_SPAN_M, cz).is_none()
                || terrain.open_at(cx + OPPOSITE_HALF_SPAN_M, cz).is_none()
            {
                continue;
            }
            let (open, min_y, max_y) = terrain.patch_stats(cx, cz);
            if open >= 16 && max_y - min_y <= 64.0 {
                return (cx, cz, f32::midpoint(min_y, max_y));
            }
        }
    }
    panic!("no flat open corridor found for hordes.opposite");
}

fn run_opposite_sides(checks: &mut Checks) {
    phase("hordes.opposite", Kind::Measuring, || {
        let (zombie_kind, zombie_key) = crate::support::herding_kind();
        let mut terrain = Terrain::for_kind(zombie_kind);
        let (cx, cz, flight_y_m) = find_opposite_corridor(&mut terrain);
        let server = start_herd_server(0, StagedOverrides::default(), |c| {
            c.capacity.players = 2;
            c.capacity.actors = 80;
            c.players.spawn_x = (cx - OPPOSITE_HALF_SPAN_M) * 2;
            c.players.spawn_z = cz * 2;
            c.players.spawn_spacing_voxels = OPPOSITE_HALF_SPAN_M * 4;
            seed_fixed_herds(c, "opp", &zombie_key, 64, &[(cx, cz)]);
        });
        let mut players = [ScriptedClient::start(None), ScriptedClient::start(None)];
        join_together(&server, &mut players);
        let herd_ref = MorkPosition::at_metres([f64::from(cx), 0.0, f64::from(cz)]).expect("herd in world");
        if herd_ref.to(&players[0].player().position)[0] > 0.0 {
            players.swap(0, 1);
        }
        let (mut last_chunks, view_distance) =
            prepare_edge_fliers(&server, &mut players, flight_y_m, "hordes.opposite", checks);
        let forward = walk_pace_forward();
        let inputs = [
            MoveInput { forward, yaw: YAW_EAST, ..MoveInput::default() },
            MoveInput { forward, yaw: YAW_WEST, ..MoveInput::default() },
        ];
        let flight = FlightSpec { zombie_kind, view_distance, max_ticks: 2_400, what: "hordes.opposite crossing" };
        let skipped_before = server_missed_ticks(&server);
        let [west, east]: [Vec<Sighting>; 2] =
            fly_and_collect_sightings(&server, &mut players, &inputs, &mut last_chunks, &flight, |i, pos| {
                let rel_x = herd_ref.to(pos)[0];
                if i == 0 { rel_x >= -40.0 } else { rel_x <= 40.0 }
            })
            .try_into()
            .expect("two players");
        let server_skipped = server_missed_ticks(&server).saturating_sub(skipped_before);
        let herds_after = server.stats().herds;
        let (west_pred, east_pred) = (players[0].view().prediction.counts, players[1].view().prediction.counts);
        close_and_stop(server, players);
        judge_edge_distances("hordes.opposite.west", &west, EDGE_CLEAN, 32, server_skipped, checks);
        judge_edge_distances("hordes.opposite.east", &east, EDGE_CLEAN, 32, server_skipped, checks);
        checks.check("hordes.opposite", herds_after.unfolded > 0, || "no herd members unfolded".to_owned());
        checks.check("hordes.opposite", west_pred.comparable > 0 && east_pred.comparable > 0, || {
            format!("expected comparable replays (west {}, east {})", west_pred.comparable, east_pred.comparable)
        });
    });
}

#[allow(clippy::cast_precision_loss)] // vertical voxel heights are well under 1024
fn find_join_corridor(terrain: &mut Terrain) -> (i32, i32) {
    for rz in 0..80_i32 {
        for rx in 0..400_i32 {
            let (cx, cz) = (rx * 500, rz * 500);
            let Some(p2_y) = terrain.open_at(cx + 2, cz) else {
                continue;
            };
            if terrain.open_at(cx + 120, cz).is_none() || terrain.open_at(cx + 106, cz).is_none() {
                continue;
            }
            let (live_open, min_y, max_y) = terrain.patch_stats(cx, cz);
            let p2_y_m = p2_y as f32 * VOXEL_METRES;
            if live_open >= 16
                && max_y.max(p2_y_m) - min_y.min(p2_y_m) <= 32.0
                && terrain.patch_stats(cx + 80, cz).0 >= 16
            {
                return (cx, cz);
            }
        }
    }
    panic!("no open corridor pair found for hordes.join");
}

fn connect_joiner(server: &Server, holder: &mut ScriptedClient, joiner: &mut ScriptedClient, view: &View) {
    joiner.connect(server.local_addr());
    let (mut begun, mut looked, mut still_seq) = (false, false, None);
    let mut budget = TickBudget::start(server, 600);
    loop {
        holder.stand();
        let v = joiner.view();
        let (tick, applied, chunk) = (v.player.tick, v.player.applied_seq, chunk_of(&v.player.position));
        match v.state {
            MorkConnState::Trusting => joiner.trust(true),
            MorkConnState::AwaitingContent => assert!(joiner.answer_content_stage().is_none(), "joiner content loads"),
            MorkConnState::Connected => {
                if !begun {
                    joiner.begin_world(&view.0);
                    begun = true;
                }
                if tick > 0 && !looked {
                    joiner.look_from(chunk, view.2);
                    looked = true;
                }
                match still_seq {
                    None if tick > 0 => still_seq = joiner.stand_numbered(),
                    Some(seq) if applied >= seq => return,
                    Some(_) => joiner.stand(),
                    None => {}
                }
            }
            MorkConnState::Connecting => {}
            other => panic!("hordes.join failed: {other:?} ({:?}: {})", v.decline, v.decline_detail.text()),
        }
        budget.check(server, "hordes.join second player to join and step");
        std::thread::sleep(POLL_PACE); // wall: pace
    }
}

fn judge_join_run(admit: u64, pos: &MorkPosition, drawn: usize, refused: u64, log: &StageLog, checks: &mut Checks) {
    let cap = usize::try_from(JOIN_STAGE_CAPACITY).expect("capacity fits usize");
    checks.check("hordes.join", log.ticks().len() < cap, || format!("stage log saturated at {cap} ticks"));
    checks.check("hordes.join", log.herd_placements_dropped() == 0, || {
        format!("dropped {} herd placements from stage log", log.herd_placements_dropped())
    });
    let (checked, _) = judge_join_placements("hordes.join", log.herd_placements(), admit, pos, checks);
    report("hordes.join.drawn_near", drawn as u64, "zombies");
    report("hordes.join.post_admit_placements", checked as u64, "zombies");
    report("hordes.join.refused_player_delta", refused, "tries");
    checks.check("hordes.join", drawn > 0, || "already-live zombies within 96 m were not drawn for joiner".to_owned());
    checks.check("hordes.join", checked > 0 || refused > 0, || {
        "Herd B neither placed nor refused any spot around the joiner after admission".to_owned()
    });
}

fn run_join_beside_live(checks: &mut Checks) {
    phase("hordes.join", Kind::Measuring, || {
        let (zombie_kind, zombie_key) = crate::support::herding_kind();
        let mut terrain = Terrain::for_kind(zombie_kind);
        let (cx, cz) = find_join_corridor(&mut terrain);
        // Seat 0 spawns at `cx + 120` (unfolds Herd A at `cx`, stays 40 m inside Herd B at `cx + 80` so Herd B
        // stays folded even after widening); seat 1 spawns at `cx + 2` beside Herd A's live zombies.
        let server = start_herd_server(JOIN_STAGE_CAPACITY, StagedOverrides::default(), |c| {
            c.capacity.players = 2;
            c.capacity.actors = 180;
            c.players.spawn_x = (cx + 120) * 2;
            c.players.spawn_z = cz * 2;
            c.players.spawn_spacing_voxels = -236;
            let herds = c.world.herds.as_mut().expect("herds content present");
            (herds.widen_after_s, herds.fold_after_s) = (1, 60);
            seed_fixed_herds(c, "join_a", &zombie_key, 32, &[(cx, cz)]);
            seed_fixed_herds(c, "join_b", &zombie_key, 128, &[(cx + 80, cz)]);
        });
        let mut first = ScriptedClient::start(None);
        join_together(&server, std::slice::from_mut(&mut first));
        let view = crowd_view_drawing();
        let mut first_chunks = open_fliers(std::slice::from_mut(&mut first), &view, true, "hordes.join first view");
        let mut unfold_budget = TickBudget::start(&server, 600);
        while server.stats().herds.unfolded < 24 {
            first.stand();
            unfold_budget.check(&server, "hordes.join Herd A to unfold");
            std::thread::sleep(POLL_PACE); // wall: pace
        }
        let mut joiner = ScriptedClient::start(None);
        joiner.load_actors();
        server.record_stages();
        connect_joiner(&server, &mut first, &mut joiner, &view);
        let vd = view.2;
        let goal = FlyGoal { clearance_m: 4.0, tol_m: 3.0, max_ticks: 600, view_distance: vd, what: "join east" };
        fly_to_targets(
            &server,
            std::slice::from_mut(&mut first),
            &[(f64::from(cx + 220), f64::from(cz))],
            &mut first_chunks,
            &mut terrain,
            &goal,
            || joiner.stand(),
        );
        let refused_before = server.stats().herds.refused.player;
        let mut both = [first, joiner];
        let hold_end = server.stats().ticks + 120;
        let mut hold_budget = TickBudget::start(&server, 240);
        let mut last_frame = Instant::now(); // wall: pace
        let mut drawn_near = 0usize;
        while hold_budget.check(&server, "hordes.join hold ticks") < hold_end {
            both[0].stand();
            both[1].stand();
            let now = Instant::now(); // wall: pace
            let dt_s = now.duration_since(last_frame).as_secs_f32(); // wall: pace
            last_frame = now;
            let frame = both[1].drawn_zombies_frame(dt_s, zombie_kind);
            let near = frame.drawn.iter().filter(|(_, off)| off[0].abs().max(off[2].abs()) <= JOIN_EXCLUSION_M).count();
            drawn_near = drawn_near.max(near);
            std::thread::sleep(FRAME_PACE); // wall: pace
        }
        let (admit_tick, joiner_pos) = (both[1].view().join_tick + 1, both[1].player().told_position);
        let log = server.take_stages().expect("kept");
        let refused_delta = server.stats().herds.refused.player.saturating_sub(refused_before);
        close_and_stop(server, both);
        judge_join_run(admit_tick, &joiner_pos, drawn_near, refused_delta, &log, checks);
    });
}

fn find_table_full_site(terrain: &mut Terrain) -> (i32, i32, Vec<(i32, i32)>) {
    for rz in 0..80_i32 {
        for rx in 0..400_i32 {
            let (cx, cz) = (rx * 500, rz * 500);
            if terrain.open_at(cx, cz).is_none() || terrain.patch_stats(cx + 120, cz).0 < 12 {
                continue;
            }
            let mut cols = Vec::new();
            for dz in (-12..=12_i32).step_by(2) {
                for dx in (-12..=12_i32).step_by(2) {
                    if (dx != 0 || dz != 0) && terrain.open_at(cx + dx, cz + dz).is_some() {
                        cols.push((cx + dx, cz + dz));
                        if cols.len() == 16 {
                            return (cx, cz, cols);
                        }
                    }
                }
            }
            if cols.len() >= 10 {
                return (cx, cz, cols);
            }
        }
    }
    panic!("no open site pair found for hordes.table_full");
}

fn run_table_full_then_free(checks: &mut Checks) {
    phase("hordes.table_full", Kind::Measuring, || {
        let (zombie_kind, zombie_key) = crate::support::herding_kind();
        let mut terrain = Terrain::for_kind(zombie_kind);
        let (cx, cz, spawn_cols) = find_table_full_site(&mut terrain);
        let mut expiry_ticks = 0_u64;
        let server = start_herd_server(TABLE_FULL_STAGE_CAPACITY, StagedOverrides::default(), |c| {
            c.capacity.players = 1;
            c.capacity.actors = 9;
            c.players.spawn_x = cx * 2;
            c.players.spawn_z = cz * 2;
            c.players.spawn_spacing_voxels = 4;
            c.world.herds.as_mut().expect("herds content present").fold_after_s = 3_600;
            seed_fixed_herds(c, "full", &zombie_key, TABLE_FULL_HERD_SIZE, &[(cx + 120, cz)]);
            expiry_ticks = u64::from(c.world.told.expiry_ticks(TICK_HZ).expect("valid expiry ticks"));
        });
        let mut handles: Vec<ActorHandle> = Vec::with_capacity(TABLE_FULL_MOBS);
        let mut next_col = 0usize;
        while handles.len() < TABLE_FULL_MOBS && next_col < spawn_cols.len() {
            let (mx, mz) = spawn_cols[next_col];
            next_col += 1;
            if let Ok(spawned) = server.spawn_mob(zombie_kind, mx * 2, mz * 2, 0.0) {
                handles.push(spawned.handle);
            }
        }
        assert_eq!(handles.len(), TABLE_FULL_MOBS, "expected to fill all {TABLE_FULL_MOBS} mob slots");
        let extra = spawn_cols[next_col.min(spawn_cols.len() - 1)];
        let ninth = server.spawn_mob(zombie_kind, extra.0 * 2, extra.1 * 2, 0.0);
        checks.check("hordes.table_full", ninth == Err(SpawnMobError::NoRoom), || {
            format!("expected 9th mob spawn to fail with NoRoom, got {ninth:?}")
        });
        let mut player = ScriptedClient::start(None);
        player.enter(server.local_addr());
        player.stepping();
        for_ticks(&server, 60, std::slice::from_mut(&mut player), |_, p| p.stand());
        let full = server.stats().herds;
        checks.check(
            "hordes.table_full",
            full.unfolded == 0 && full.folded == TABLE_FULL_HERD_SIZE && full.live == 0 && full.refused.no_slot > 0,
            || format!("expected full-table refusal with zero unfolded, got {full:?}"),
        );
        server.record_stages();
        // Advance past any tick already under way so the despawn tick itself is recorded.
        for_ticks(&server, 2, std::slice::from_mut(&mut player), |_, p| p.stand());
        server.despawn_mob(handles[0]).expect("live mob despawns");
        let wait_ticks = expiry_ticks + TABLE_FULL_UNFOLD_SLACK_TICKS + 30;
        for_ticks(&server, wait_ticks, std::slice::from_mut(&mut player), |_, p| p.stand());
        let log = server.take_stages().expect("kept");
        let final_stats = server.stats().herds;
        close_and_stop(server, [player]);
        let freed_on = log.ticks().iter().find(|t| live_mobs_on_tick(t) < TABLE_FULL_MOBS as u64).map(|t| t.tick);
        let obs = TableFullObservation {
            freed_on,
            expiry_ticks,
            kept_ticks: log.ticks().len(),
            stage_capacity: usize::try_from(TABLE_FULL_STAGE_CAPACITY).expect("capacity fits usize"),
            placements: log.herd_placements(),
            placements_dropped: log.herd_placements_dropped(),
            final_stats,
        };
        judge_table_full_unfold(&obs, checks);
    });
}
