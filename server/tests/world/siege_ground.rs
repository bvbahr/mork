//! What the mobs' part of a tick costs with 256 hunters in full care at the faceted tests' scenes, on made ground
//! (`mork_server::siege_bench`): the CPU of the light, goals, builds, sensing, stepping and reduced stages, its p99
//! held against the tick's budget, `world.tick` of trials.json (`support::tick_budget`), which `b256.siege` is judged
//! by. The verdict is printed and not asserted: the run is judged on the reference machine. It asserts that every
//! hunter is in full care and that the paths it is there for ran. One run a process, by name through
//! `scripts/world.sh`: `--ignored --exact siege_ground::bench`. `MORK_SIEGE_SCENE` names one scene
//! (`siege_bench::SCENE_NAMES`) that every pack then stands before, in place of the mixed field, and with
//! `MORK_SIEGE_TREES` set the field stands in a wood.

use std::time::Duration;

use mork_core::thread_cpu;
use mork_server::siege_bench::{self, Siege, SiegeTick};
use mork_server::stages::Stage;
use mork_server::stats::MobState;
use mork_test_support::wall::percentile;

use super::support;

const TICK_HZ: u32 = 30;
const WARMUP_TICKS: u32 = 3 * TICK_HZ;
const TIMED_TICKS: u32 = 25 * TICK_HZ;
/// Whether a run fails where one of the paths it is there for never ran; on a base without them it only reports.
const JUDGES_PATHS: bool = true;
/// Ticks of the run that shows the packs getting through.
const THROUGH_TICKS: u32 = 100 * TICK_HZ;
/// The scenes with no door, where only a strike gets a hunter on: the wall, the bank and the sliver.
const BARRED: [usize; 3] = [0, 4, 5];
const MOBS_STAGES: [Stage; 6] =
    [Stage::Light, Stage::Goals, Stage::Builds, Stage::Sensing, Stage::Stepping, Stage::Reduced];

/// The one scene `MORK_SIEGE_SCENE` names, if it does.
fn only_scene() -> Option<usize> {
    let name = std::env::var("MORK_SIEGE_SCENE").ok()?;
    let at = siege_bench::SCENE_NAMES.iter().position(|&scene| scene == name);
    Some(at.unwrap_or_else(|| panic!("MORK_SIEGE_SCENE is one of {:?}, not {name}", siege_bench::SCENE_NAMES)))
}

/// Whether `MORK_SIEGE_TREES` has the field stand in a wood.
fn in_a_wood() -> bool {
    std::env::var_os("MORK_SIEGE_TREES").is_some()
}

fn mobs_part(tick: &SiegeTick) -> Duration {
    MOBS_STAGES.iter().map(|&stage| tick.cpu[stage as usize]).sum()
}

/// Prints what the whole tick took, and what the hunters' steps came to in it.
#[allow(clippy::cast_precision_loss)] // counts of a run
fn tell_whole(siege: &Siege) {
    let per = |count: u64| count as f64 / siege.ticks.len() as f64;
    let ms = |of: Duration| of.as_secs_f64() * 1e3;
    let mut whole: Vec<Duration> = siege.ticks.iter().map(|tick| tick.whole).collect();
    whole.sort_unstable();
    // As if the strayed hunters of each tick had cost nothing and the rest had to stand for them.
    let mut full: Vec<Duration> = siege
        .ticks
        .iter()
        .map(|tick| tick.whole.mul_f64(siege.hunters as f64 / (siege.hunters as u64 - tick.strayed) as f64))
        .collect();
    full.sort_unstable();
    let most_strayed = siege.ticks.iter().map(|tick| tick.strayed).max().unwrap_or(0);
    let mut sweeps: Vec<u64> = siege.ticks.iter().map(|tick| tick.step_sweeps).collect();
    sweeps.sort_unstable();
    let capped = siege.ticks.iter().map(|tick| tick.capped_steps).max().unwrap_or(0);
    println!(
        "siege-ground bench: the whole tick, with the one player who holds the ground: p50 {:.3} ms, p99 {:.3} ms, \
         dearest {:.3} ms; sweeps of steps a tick: p50 {}, most {}; steps at the cap: {:.2} a tick, most \
         {capped}; hunters after another or nobody {:.2} a tick, most \
         {most_strayed}; each tick scaled up for its own: p50 {:.3} ms, p99 {:.3} ms, dearest {:.3} ms",
        ms(percentile(&whole, 0.5)),
        ms(percentile(&whole, 0.99)),
        ms(percentile(&whole, 1.0)),
        sweeps[siege.ticks.len() / 2],
        sweeps[siege.ticks.len() - 1],
        per(siege.counts.capped_steps),
        per(siege.counts.strayed),
        ms(percentile(&full, 0.5)),
        ms(percentile(&full, 0.99)),
        ms(percentile(&full, 1.0)),
    );
}

#[test]
#[ignore = "a measurement, run by name through scripts/world.sh"]
#[allow(clippy::cast_precision_loss)] // counts of a run
fn bench() {
    let only = only_scene();
    let content = mork_test_support::content::compiled("new-ground");
    let siege = siege_bench::run(&content, only, in_a_wood(), WARMUP_TICKS, TIMED_TICKS, true);
    println!(
        "siege-ground bench: the field: {}, {} trees",
        only.map_or("mixed", |scene| siege_bench::SCENE_NAMES[scene]),
        siege.trees,
    );
    let ticks = siege.ticks.len();
    assert_eq!(ticks, TIMED_TICKS as usize);
    let per = |count: u64| count as f64 / ticks as f64;

    let mut times: Vec<Duration> = siege.ticks.iter().map(mobs_part).collect();
    let all: Duration = times.iter().sum();
    times.sort_unstable();
    let [p50, p99, dearest] = [0.5, 0.99, 1.0].map(|share| percentile(&times, share));
    let ms = |of: Duration| of.as_secs_f64() * 1e3;
    let states = |state: MobState| siege.ticks.iter().map(|tick| tick.states.of(state)).sum::<u64>();
    let turns: u64 = MobState::ALL.into_iter().filter(|&state| state != MobState::Far).map(states).sum();
    let budget = support::tick_budget();
    let verdict = if p99 <= budget { "within" } else { "OVER" };

    println!(
        "siege-ground bench [{}]: {} hunters, {ticks} ticks; the mobs' part p50 {:.3} ms, p99 {:.3} ms, dearest {:.3} \
         ms: p99 {verdict} world.tick's {:.0} ms; {:.2} us a full-care turn, {:.1} turns a tick",
        thread_cpu::CLOCK,
        siege.hunters,
        ms(p50),
        ms(p99),
        ms(dearest),
        ms(budget),
        all.as_secs_f64() * 1e6 / turns as f64,
        per(turns),
    );
    let by_state: Vec<String> = MobState::ALL
        .into_iter()
        .filter(|&state| states(state) > 0)
        .map(|state| format!("{state:?} {:.1}", per(states(state))))
        .collect();
    println!("siege-ground bench: hunters a tick by state: {}", by_state.join(", "));
    tell_whole(&siege);
    let counts = siege.counts;
    let breaks: u64 = siege.ticks.iter().map(|tick| u64::from(tick.breaks)).sum();
    println!(
        "siege-ground bench: a tick: doors picked {:.3}, held {:.2}, crossed {:.3}, let go {:.3}; strikes at walls \
         {:.3}, at ground {:.3}, at trees {:.3}; breaks {:.4}, voxels put back {:.4}, trees {:.4}",
        per(counts.doors_picked),
        per(counts.doors_held),
        per(counts.doors_crossed),
        per(counts.doors_let_go),
        per(counts.wall_strikes),
        per(counts.ground_strikes),
        per(counts.plant_strikes),
        per(breaks),
        per(counts.voxels_put_back),
        per(counts.trees_put_back),
    );
    println!(
        "siege-ground bench: a tick: ways judged {:.2}, thresholds met {:.2}, each_stopping_low {:.2}; sweeps of the \
         door search {:.1}, of steps {:.1}, of the strike search {:.1}",
        per(counts.ways_judged),
        per(counts.thresholds),
        per(counts.low_stops),
        per(counts.door_sweeps),
        per(counts.step_sweeps),
        per(counts.strike_sweeps),
    );

    println!(
        "siege-ground bench: by scene {:?}: swings {:?}, got on {:?}",
        siege_bench::SCENE_NAMES,
        counts.swings_in,
        counts.got_on_in,
    );

    assert_eq!(turns, (ticks * siege.hunters) as u64, "every hunter is in full care on every tick");
    // At a wall alone no pack has a tree in its way.
    assert!(
        only.is_some() || !in_a_wood() || counts.plant_strikes > 0,
        "no hunter struck one of {} trees",
        siege.trees
    );
    if only.is_some() {
        // A neighbouring scene's player may be the nearer one in sight; too many after it and the field shows too little.
        assert!(counts.strayed * 10 <= turns, "{} of {turns} turns went after another or nobody", counts.strayed);
        return;
    }
    let ran = [
        ("a door was picked", counts.doors_picked),
        ("a door was held", counts.doors_held),
        ("a door was crossed", counts.doors_crossed),
        ("a way was judged", counts.ways_judged),
        ("a threshold was met", counts.thresholds),
        ("a wall was struck", counts.wall_strikes),
        ("the ground was struck", counts.ground_strikes),
        ("each_stopping_low ran", counts.low_stops),
    ];
    let never: Vec<&str> = ran.iter().filter(|&&(_, count)| count == 0).map(|&(path, _)| path).collect();
    assert!(!JUDGES_PATHS || never.is_empty(), "never ran: {never:?}");
    let unstruck: Vec<usize> = BARRED.into_iter().filter(|&scene| counts.swings_in[scene] == 0).collect();
    assert!(!JUDGES_PATHS || unstruck.is_empty(), "no hunter swung at scenes {unstruck:?}");
}

/// The same siege with no laps: what breaks stays broken, so that a pack's way through what bars it shows.
#[test]
#[ignore = "a measurement, run by name through scripts/world.sh"]
fn gets_through() {
    let content = mork_test_support::content::compiled("new-ground");
    let counts = siege_bench::run(&content, None, false, 0, THROUGH_TICKS, false).counts;
    println!(
        "siege-ground bench through: {THROUGH_TICKS} ticks, by scene {:?}: swings {:?}, got on {:?}",
        siege_bench::SCENE_NAMES,
        counts.swings_in,
        counts.got_on_in,
    );
    for scene in BARRED {
        assert!(counts.got_on_in[scene] > 0, "no hunter got through scene {scene}");
    }
}
