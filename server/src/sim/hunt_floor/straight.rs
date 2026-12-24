//! The hunt of the base set, whose zombie walks straight, over the worlds and places of the routing one: where its
//! hunters stand (DESIGN-straight section 5), and how often a world stops one for good.

use super::*;
use crate::stages::OBSTRUCTIONS_EVERY;
use crate::stats::MobState;

/// The ticks within which a place's hunter must see a player. A new mob stands until the reduced tier's round of
/// turns reaches it, and the places are tried hundreds at once. The hunt itself asks none of its hunters to see:
/// one that takes no target is counted so.
const SEEN_WITHIN_TICKS: u32 = 150;
/// The readings of obstructions, the last of a hunt, a hunter is blocked at to count as stopped for good.
const STILL_BLOCKED: u64 = 3;

/// What one world gave.
struct Stand {
    seed: u64,
    places: u64,
    /// The hunters in each state, on average over the hunt's ticks, in `MobState::ALL`'s order.
    states: [f64; MobState::ALL.len()],
    stopped: usize,
}

impl Stand {
    fn line(&self) -> String {
        let mut line = format!("straight seed={} places={:016x}", self.seed, self.places);
        for (state, hunters) in MobState::ALL.iter().zip(self.states) {
            let _ = write!(line, " {}={hunters:.2}", state.name());
        }
        let _ = write!(line, " stopped={}", self.stopped);
        line
    }
}

/// The hunt of the world of `seed`, or why the world is passed over.
#[allow(clippy::cast_precision_loss, reason = "a sum of at most 256 thousand ticks")]
fn hunt(seed: u64) -> Result<Stand, String> {
    let places = places_of(Zombie::Straight, seed, SEEN_WITHIN_TICKS)?;
    let (mut arena, _, hunters) = placed(Zombie::Straight, seed, &places)?;
    assert!(arena.shared.stats.record_stages(), "room for the hunt's ticks");
    let before = arena.stats().mob_states;
    for tick in 1..=HUNT_TICKS {
        pace(&mut arena, u64::from(tick - 1));
    }
    let of_states = arena.stats().mob_states.since(&before);
    let states = MobState::ALL.map(|state| of_states.of(state) as f64 / f64::from(HUNT_TICKS));
    let log = arena.shared.stats.take_stages().expect("recording");
    let last = arena.tick / OBSTRUCTIONS_EVERY * OBSTRUCTIONS_EVERY;
    let stopped = hunters
        .iter()
        .filter(|&&hunter| {
            (0..STILL_BLOCKED).all(|back| {
                let tick = last - back * OBSTRUCTIONS_EVERY;
                log.obstructions().iter().any(|seen| seen.tick == tick && seen.mob == hunter)
            })
        })
        .count();
    Ok(Stand { seed, places: name_of(&places), states, stopped })
}

/// The mean, least and most of `of` over the worlds.
#[allow(clippy::cast_precision_loss, reason = "a few worlds")]
fn print_total(name: &str, stands: &[Stand], of: impl Fn(&Stand) -> f64) {
    let figures: Vec<f64> = stands.iter().map(of).collect();
    let (mean, _) = mean_and_error(&figures);
    let least = figures.iter().copied().fold(f64::INFINITY, f64::min);
    let most = figures.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    println!("total straight {name} worlds={} mean={mean:.2} least={least:.2} most={most:.2}", figures.len());
}

#[test]
#[ignore = "a measurement, run by hand: cargo test --release -p mork-server --lib \
            sim::hunt_floor::straight::where_straight_hunters_stand -- --ignored --nocapture, with MORK_HUNT_MORE=1 for \
            the added worlds too, and MORK_HUNT_THREADS"]
fn where_straight_hunters_stand() {
    let clock = Stopwatch::start();
    let parallel = thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let threads = number("MORK_HUNT_THREADS", parallel.min(8)).max(1);
    let mut seeds = FIXTURES.to_vec();
    if number("MORK_HUNT_MORE", 0) > 0 {
        seeds.extend(MORE);
    }
    let stands: Vec<Stand> = seeds
        .iter()
        .zip(each_of(&seeds, threads, hunt))
        .filter_map(|(seed, stand)| stand.map_err(|why| println!("left out seed={seed} {why}")).ok())
        .collect();
    for stand in &stands {
        println!("{}", stand.line());
    }
    for (at, state) in MobState::ALL.iter().enumerate() {
        print_total(state.name(), &stands, |stand| stand.states[at]);
    }
    #[allow(clippy::cast_precision_loss, reason = "a few hundred hunters")]
    print_total("stopped", &stands, |stand| stand.stopped as f64);
    let stopping = stands.iter().filter(|stand| stand.stopped > 0).count();
    println!("worlds that stop a hunter for good: {stopping} of {}", stands.len());
    println!("took {} on {threads} threads", clock.wall());
}
