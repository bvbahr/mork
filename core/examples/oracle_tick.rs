//! The Rust server's pace, for the port to Blood: `calibrate` prints how many rounds of work take 5 ms here, and
//! `ROUNDS SECONDS` ticks 30 times a second for so long, sleeping as `server/src/sim.rs` does, and prints a line for each
//! tick with its number, how late it began and how long it worked, in nanoseconds, and last the periods it skipped.
//! `tools/blood/steady` runs it beside Blood's.

#![allow(clippy::disallowed_methods, clippy::disallowed_types, reason = "the pace against the clock is what it shows")]

use std::error::Error;
use std::hint::black_box;
use std::thread;
use std::time::{Duration, Instant};

/// Beside `server/src/sim.rs`'s, which no other crate sees.
const STOP_POLL: Duration = Duration::from_millis(50);
const TICK_HZ: u32 = 30;
const WORK: Duration = Duration::from_millis(5);

struct Sample {
    tick: u64,
    late: Duration,
    work: Duration,
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [what] if what == "calibrate" => println!("{}", calibrated()),
        [rounds, seconds] => tick(rounds.parse()?, seconds.parse()?),
        _ => return Err("usage: oracle_tick calibrate | ROUNDS SECONDS".into()),
    }
    Ok(())
}

/// A chain of sums that neither compiler can shorten, the same as in `blood/server/steady.blood`.
#[inline(never)]
fn labour(rounds: u64) -> u64 {
    let mut x: u64 = 0x9e37_79b9_7f4a_7c15;
    for _ in 0..rounds {
        x = (x ^ (x >> 29)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    }
    x
}

/// The rounds that take 5 ms, by the middle of many tries once the processor has come up to speed.
fn calibrated() -> u64 {
    const ROUNDS: u64 = 1_000_000;
    let mut tries: Vec<u128> = (0..600)
        .map(|_| {
            let start = Instant::now();
            black_box(labour(black_box(ROUNDS)));
            start.elapsed().as_nanos()
        })
        .skip(300)
        .collect();
    tries.sort_unstable();
    let rounds = u128::from(ROUNDS) * WORK.as_nanos() / tries[tries.len() / 2];
    u64::try_from(rounds).unwrap_or(ROUNDS)
}

/// The loop of `Sim::run`, with the arithmetic of its `Clock`, around the work alone.
fn tick(rounds: u64, seconds: u32) {
    let period = Duration::from_secs(1) / TICK_HZ;
    let ticks = u64::from(seconds) * u64::from(TICK_HZ);
    let mut samples = Vec::with_capacity(usize::try_from(ticks).unwrap_or(0));
    let (mut due, mut number, mut skipped) = (Instant::now() + period, 0_u64, 0_u64);
    while number < ticks {
        let started = Instant::now();
        if started < due {
            thread::sleep(due.saturating_duration_since(started).min(STOP_POLL));
            continue;
        }
        number += 1;
        let late = started.saturating_duration_since(due);
        black_box(labour(black_box(rounds)));
        let finished = Instant::now();
        samples.push(Sample { tick: number, late, work: finished - started });
        due += period;
        let missed = finished.saturating_duration_since(due).as_nanos() / period.as_nanos();
        let missed = u32::try_from(missed).unwrap_or(u32::MAX);
        due += period * missed;
        number += u64::from(missed);
        skipped += u64::from(missed);
    }
    for Sample { tick, late, work } in samples {
        println!("{tick} {} {}", late.as_nanos(), work.as_nanos());
    }
    println!("skipped {skipped}");
}
