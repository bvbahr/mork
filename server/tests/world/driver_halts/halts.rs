//! The halts of the movers, and of each the chunks round it that were missing: whether its step reads them, where they
//! lay, how they came into the player's reach and how long they were wanted, why they were not held, and where the
//! loads went meanwhile.

use std::collections::BTreeMap;

use mork_core::actors::position::MorkPosition;
use mork_core::movement::facets;
use mork_core::world::ChunkPos;
use mork_server::residency_record::Why;

use super::record::{Load, Row, Told, Who};

/// A run of ticks a mover's step waited: the index of the first of its rows, and how many.
pub(super) struct Halt {
    pub(super) mover: usize,
    pub(super) first: usize,
    pub(super) ticks: usize,
}

pub(super) fn halts_of(mover: usize, rows: &[Row]) -> Vec<Halt> {
    let mut halts: Vec<Halt> = Vec::new();
    for (n, _) in rows.iter().enumerate().filter(|(_, row)| row.waited) {
        match halts.last_mut() {
            Some(halt) if halt.first + halt.ticks == n => halt.ticks += 1,
            _ => halts.push(Halt { mover, first: n, ticks: 1 }),
        }
    }
    halts
}

/// Whether a step of `step`'s kind from `position` may read the chunk `pos`, as the server and a client ask.
fn reads(step: &facets::Reach, position: &MorkPosition, pos: ChunkPos) -> bool {
    let (low, high) = step.step_chunks(position).expect("a mover is in the world");
    (low.x..=high.x).contains(&pos.x) && (low.y..=high.y).contains(&pos.y) && (low.z..=high.z).contains(&pos.z)
}

/// The content's reach of the sim in chunks, along the ground and up and down, the ticks a load takes, and what a
/// mover's step reads.
#[derive(Clone, Copy)]
pub(super) struct Reach {
    pub(super) across: i32,
    pub(super) up: i32,
    pub(super) load_ticks: u64,
    pub(super) step: facets::Reach,
}

impl Reach {
    fn holds(self, centre: ChunkPos, pos: ChunkPos) -> bool {
        (pos.x - centre.x).abs() <= self.across
            && (pos.z - centre.z).abs() <= self.across
            && (pos.y - centre.y).abs() <= self.up
    }
}

/// Where a missing chunk lay, seen from the player and its heading.
fn side(centre: ChunkPos, pos: ChunkPos, along: [f32; 2]) -> &'static str {
    let [dx, dz] = [pos.x - centre.x, pos.z - centre.z];
    #[allow(clippy::cast_precision_loss)] // a chunk of the ring
    let forward = dx as f32 * along[0] + dz as f32 * along[1];
    match (pos.y - centre.y, forward) {
        (0, f) if f > 0.3 => "ahead",
        (0, f) if f < -0.3 => "behind",
        (0, _) => "beside",
        (_, f) if f > 0.3 => "ahead, above or below",
        (_, f) if f < -0.3 => "behind, above or below",
        _ => "above or below",
    }
}

/// How the chunk `pos` came into reach before row `now`, and on which row; `None` where it was in reach on every row.
fn entered(rows: &[Row], now: usize, pos: ChunkPos, reach: Reach) -> Option<(&'static str, usize)> {
    let out = (0..now).rev().find(|&n| !reach.holds(rows[n].centre(), pos))?;
    let before = rows[out].centre();
    let how = if (pos.y - before.y).abs() > reach.up { "by a step up or down" } else { "by a step along the ground" };
    Some((how, out + 1))
}

/// The loads sent on the ticks from `from` up to, not on, `to`: to `mover`, to the other movers, to returning players.
fn taken(loads: &[Load], from: u64, to: u64, mover: usize) -> [usize; 3] {
    let mut by = [0; 3];
    let first = loads.partition_point(|load| load.tick < from);
    for load in loads[first..].iter().take_while(|load| load.tick < to) {
        by[match load.who {
            Who::Mover(n) if n == mover => 0,
            Who::Mover(_) => 1,
            Who::Returner => 2,
        }] += 1;
    }
    by
}

/// One chunk of those round the player that was missing as a halt began.
struct Waited {
    what: String,
    /// The ticks it had been within reach, `None` for one that was so since the window began.
    wanted: Option<u64>,
    /// Of those, the ticks before it was sent for: none where it was sent for as soon as it was wanted.
    queued: Option<u64>,
    /// The loads sent over the queued ticks.
    meanwhile: Option<[usize; 3]>,
}

fn waited_for(told: &Told, halt: &Halt, along: [f32; 2], reach: Reach) -> Vec<Waited> {
    let rows = &told.movers[halt.mover];
    let now = &rows[halt.first];
    now.missing
        .iter()
        .map(|&(pos, why)| {
            let entry = entered(rows, halt.first, pos, reach);
            let wanted = entry.map(|(_, on)| now.tick - rows[on].tick);
            // How long before this tick it was sent for.
            let sent = match why {
                Why::Sent { due } => Some(reach.load_ticks - (due - now.tick)),
                _ => None,
            };
            let queued = wanted.map(|wanted| wanted.saturating_sub(sent.unwrap_or(0))).filter(|&n| n > 0);
            let why_word = match (why, sent) {
                (Why::NoSquare, _) => "no square".into(),
                (_, Some(ago)) => format!("sent for {ago} ticks before, still loading"),
                _ => "not sent for yet".into(),
            };
            let came = match entry {
                Some((how, _)) if queued.is_some() => format!("came in {how}; queued behind others"),
                Some((how, _)) => format!("came in {how}; not queued"),
                None => "in reach since before the window".into(),
            };
            let read = if reads(&reach.step, &now.position, pos) { "read" } else { "not read" };
            let what = format!("{read}; {}; {came}; {why_word}", side(now.centre(), pos, along));
            let meanwhile = queued.map(|queued| {
                let from = now.tick - wanted.expect("queued is of the wanted");
                taken(&told.loads, from, from + queued, halt.mover)
            });
            Waited { what, wanted, queued, meanwhile }
        })
        .collect()
}

/// What the server's waits come to beside what the steps read: of the ticks the movers waited, those on which a chunk
/// the step reads was not held, and the ticks they stepped with a chunk of those round them missing.
pub(super) fn print_read(prefix: &str, told: &Told, step: &facets::Reach) {
    let (mut waited, mut reading, mut stepped, mut short) = (0, 0, 0, 0);
    for row in told.movers.iter().flatten() {
        if row.waited {
            waited += 1;
            reading += usize::from(row.missing.iter().any(|&(pos, _)| reads(step, &row.position, pos)));
        } else {
            stepped += 1;
            short += usize::from(!row.missing.is_empty());
        }
    }
    println!("{prefix}: of {waited} waited player-ticks, {reading} lacked a chunk the step reads where it stood");
    println!("{prefix}: of {stepped} player-ticks stepped, {short} had a chunk of those round the player missing");
}

/// The median of `of`, which is put in order; `None` of none.
pub(super) fn median<T: Ord + Copy>(of: &mut [T]) -> Option<T> {
    of.sort_unstable();
    of.get(of.len().checked_sub(1)? / 2).copied()
}

/// How many of the halts a case prints one by one.
const SHOWN: usize = 8;

/// Prints the first halts one by one, and over all of them what was waited for.
pub(super) fn print_waits(prefix: &str, told: &Told, halts: &[Halt], alongs: &[[f32; 2]], reach: Reach) {
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    let (mut wanted, mut queued, mut meanwhile, mut waiting) = (Vec::new(), Vec::new(), [0; 3], 0);
    for (n, halt) in halts.iter().enumerate() {
        let chunks = waited_for(told, halt, alongs[halt.mover], reach);
        let mut own: BTreeMap<&str, usize> = BTreeMap::new();
        for chunk in &chunks {
            *own.entry(&chunk.what).or_default() += 1;
            *kinds.entry(chunk.what.clone()).or_default() += 1;
            wanted.extend(chunk.wanted);
            queued.extend(chunk.queued);
            if let Some(by) = chunk.meanwhile {
                waiting += 1;
                meanwhile = std::array::from_fn(|at| meanwhile[at] + by[at]);
            }
        }
        if n < SHOWN {
            let row = &told.movers[halt.mover][halt.first];
            println!(
                "{prefix}:   halt on tick {}, player {}, {} ticks, {} chunks round it missing:",
                row.tick,
                halt.mover,
                halt.ticks,
                chunks.len()
            );
            for (what, count) in own {
                println!("{prefix}:     {count} x {what}");
            }
        }
    }
    println!("{prefix}: missing at the start of each halt, over all {} halts:", halts.len());
    for (what, count) in kinds {
        println!("{prefix}:   {count} x {what}");
    }
    if let Some(median) = median(&mut wanted) {
        println!(
            "{prefix}: the missing chunks had been within reach for {median} ticks at the median, {} at the least \
             and {} at the most; a load takes {} ticks",
            wanted[0],
            wanted[wanted.len() - 1],
            reach.load_ticks
        );
    }
    if let Some(median) = median(&mut queued) {
        let [own, others, returners] = meanwhile.map(|sum| sum / waiting);
        println!(
            "{prefix}: {waiting} of them were queued, {median} ticks at the median and {} at the most; meanwhile the \
             loads went, on the mean, {own} to their own player, {others} to other movers and {returners} to \
             returning players",
            queued[queued.len() - 1]
        );
    }
}
