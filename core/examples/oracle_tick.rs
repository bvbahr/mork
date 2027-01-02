//! The Rust server's pace, for the port to Blood: `calibrate` prints how many rounds of work take 5 ms here, and
//! `ROUNDS SECONDS` ticks 30 times a second for so long, sleeping as `server/src/sim.rs` does, and prints a line for each
//! tick with its number, how late it began and how long it worked, in nanoseconds, and last the periods it skipped and
//! what the load came to. The load beside the tick is that of `blood/server/steady.blood`, thread for thread;
//! `tools/blood/steady` runs the two in turns.

#![allow(clippy::disallowed_methods, clippy::disallowed_types, reason = "the pace against the clock is what it shows")]

use std::error::Error;
use std::hint::black_box;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::thread;
use std::time::{Duration, Instant};

/// Beside `server/src/sim.rs`'s, which no other crate sees.
const STOP_POLL: Duration = Duration::from_millis(50);
const TICK_HZ: u32 = 30;
const WORK: Duration = Duration::from_millis(5);

/// The load, each as in `blood/server/steady.blood`.
const ASKS: u64 = 16;
const RING: usize = 1024;
const WORKERS: usize = 2;
const JOBS: usize = 8;
const BYTES: usize = 8192;
const NAP: Duration = Duration::from_millis(1);

type Message = [u64; 8];

/// What the pool does: a tick's work by seven tenths, and a buffer filled.
struct Errand {
    bytes: Vec<u8>,
    rounds: u64,
}

struct Sample {
    tick: u64,
    late: Duration,
    work: Duration,
}

#[derive(Default)]
struct Seen {
    samples: Vec<Sample>,
    skipped: u64,
    asked: u64,
    unheard: u64,
    jobs: usize,
}

/// What the sim's thread is given.
struct Ends {
    asks: Receiver<Message>,
    told: SyncSender<Message>,
    hand: SyncSender<Errand>,
    done: Receiver<Errand>,
    /// The jobs that are not out.
    idle: Vec<Errand>,
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [what] if what == "calibrate" => println!("{}", calibrated()),
        [rounds, seconds] => measure(rounds.parse()?, seconds.parse()?)?,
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

fn measure(rounds: u64, seconds: u32) -> Result<(), Box<dyn Error>> {
    let (ask, asks) = sync_channel(RING);
    let (tell, told) = sync_channel::<Message>(RING);
    let (hand, jobs) = sync_channel(JOBS);
    let (finish, done) = sync_channel(JOBS);
    let jobs = Mutex::new(jobs);
    let idle = (0..JOBS).map(|_| Errand { bytes: vec![0; BYTES], rounds: rounds * 7 / 10 }).collect();
    let ends = Ends { asks, told: tell, hand, done, idle };
    let (sim, refused, heard) = thread::scope(|scope| {
        for _ in 0..WORKERS {
            let (jobs, finish) = (&jobs, finish.clone());
            scope.spawn(move || work(jobs, &finish));
        }
        drop(finish);
        let feeder = scope.spawn(move || feed(&ask));
        let listener = scope.spawn(move || told.iter().count());
        let sim = scope.spawn(move || simulate(ends, rounds, seconds));
        (sim.join(), feeder.join(), listener.join())
    });
    let (Ok(seen), Ok(refused), Ok(heard)) = (sim, refused, heard) else { return Err("a thread panicked".into()) };
    for Sample { tick, late, work } in seen.samples {
        println!("{tick} {} {}", late.as_nanos(), work.as_nanos());
    }
    println!("skipped {}", seen.skipped);
    println!("asked {} refused {refused} heard {heard} unheard {} jobs {}", seen.asked, seen.unheard, seen.jobs);
    Ok(())
}

/// Asks until the sim takes no more, and returns how often its ring was full.
fn feed(asks: &SyncSender<Message>) -> u64 {
    let (mut sent, mut refused) = (0_u64, 0_u64);
    loop {
        match asks.try_send([sent; 8]) {
            Ok(()) => {
                if sent % ASKS == 0 {
                    thread::sleep(NAP);
                }
                sent += 1;
            }
            Err(TrySendError::Full(_)) => {
                thread::sleep(NAP);
                refused += 1;
            }
            Err(TrySendError::Disconnected(_)) => return refused,
        }
    }
}

/// One of the pool's threads.
fn work(jobs: &Mutex<Receiver<Errand>>, done: &SyncSender<Errand>) {
    loop {
        let job = jobs.lock().ok().and_then(|jobs| jobs.recv().ok());
        let Some(mut job) = job else { return };
        let [byte, ..] = labour(black_box(job.rounds)).to_le_bytes();
        job.bytes.fill(byte);
        // There is a slot for every job that can be out.
        assert!(done.try_send(job).is_ok(), "a job that is done finds a slot");
    }
}

/// The loop of `Sim::run`, with the arithmetic of its `Clock`, around a tick's share of the load and the work.
fn simulate(mut ends: Ends, rounds: u64, seconds: u32) -> Seen {
    let period = Duration::from_secs(1) / TICK_HZ;
    let ticks = u64::from(seconds) * u64::from(TICK_HZ);
    let mut seen = Seen { samples: Vec::with_capacity(usize::try_from(ticks).unwrap_or(0)), ..Seen::default() };
    let (mut due, mut number) = (Instant::now() + period, 0_u64);
    while number < ticks {
        let started = Instant::now();
        if started < due {
            thread::sleep(due.saturating_duration_since(started).min(STOP_POLL));
            continue;
        }
        number += 1;
        let late = started.saturating_duration_since(due);
        let began = Instant::now();
        ends.turn(&mut seen);
        black_box(labour(black_box(rounds)));
        let finished = Instant::now();
        seen.samples.push(Sample { tick: number, late, work: finished - began });
        due += period;
        let missed = finished.saturating_duration_since(due).as_nanos() / period.as_nanos();
        let missed = u32::try_from(missed).unwrap_or(u32::MAX);
        due += period * missed;
        number += u64::from(missed);
        seen.skipped += u64::from(missed);
    }
    let Ends { hand, done, .. } = ends;
    drop(hand);
    seen.jobs += done.iter().count();
    seen
}

impl Ends {
    /// A tick's share of the load: the pool is handed all it takes, and what was asked is told again, no more than a
    /// ring of it.
    fn turn(&mut self, seen: &mut Seen) {
        while let Ok(job) = self.done.try_recv() {
            self.idle.push(job);
            seen.jobs += 1;
        }
        while let Some(job) = self.idle.pop() {
            if let Err(TrySendError::Full(job) | TrySendError::Disconnected(job)) = self.hand.try_send(job) {
                self.idle.push(job);
                break;
            }
        }
        for message in self.asks.try_iter().take(RING) {
            seen.asked += 1;
            if self.told.try_send(message).is_err() {
                seen.unheard += 1;
            }
        }
    }
}
