//! U-B3DYJFH5EUPAZBQV throwaway: a model of how squares are asked for, handed out, there and let go, and of the chunks
//! a joiner stands on after that. No engine.
use crate::layout::mix;
use std::collections::{BTreeMap, HashMap, HashSet};

const SIDE: i64 = 2048;
/// Ticks from handing out to being there, and from one handing out to the next.
const K: u64 = 30;
const PACE: u64 = 10;
/// A square is asked for when it lies this near a body, and let go when it lies farther than the second, in voxels:
/// a player's, a mob's.
const ASK: [i64; 2] = [512 + 224, 32 + 64];
const KEEP: [i64; 2] = [512 + 224 + 64, 32 + 64 + 32];
/// What a mob's own reads reach: a chunk's edge past its body, in voxels.
const READS: i64 = 32;
/// Chunks: a side in voxels, how many are sent a tick, and the ticks until one is there. A joiner needs 27.
const CHUNK: i64 = 16;
const SENDS: usize = 6;
const LOAD: u64 = 2;

#[derive(Clone, Copy, PartialEq, Debug)]
enum State {
    Waiting,
    /// Handed out at this tick; the builder is done at the second, by its own clock.
    Building(u64, u64),
    There,
}
struct Slot {
    state: State,
    asked: u64,
    /// Since when a player has wanted it without a break.
    player: Option<u64>,
}
#[derive(Clone, Copy)]
struct Body {
    at: [i64; 2],
    player: bool,
    /// The tick it comes in at.
    from: u64,
    /// When all it reads was first there, and for a player when its 27 chunks were.
    ground: Option<u64>,
    placed: Option<u64>,
}

fn around(at: [i64; 2], reach: i64) -> Vec<[i64; 2]> {
    let (low, high) = (at.map(|c| (c - reach).div_euclid(SIDE)), at.map(|c| (c + reach).div_euclid(SIDE)));
    (low[1]..=high[1]).flat_map(|z| (low[0]..=high[0]).map(move |x| [x, z])).collect()
}
fn chunks_of(at: [i64; 2]) -> Vec<[i64; 3]> {
    let c = at.map(|c| c.div_euclid(CHUNK));
    let mut out: Vec<[i64; 3]> = (0..27).map(|i| [c[0] + i % 3 - 1, i / 9 - 1, c[1] + i / 3 % 3 - 1]).collect();
    out.sort_by_key(|k| (k[0] - c[0], k[1], k[2] - c[1]) != (0, 0, 0));
    out
}

#[derive(Default)]
struct Run {
    digest: u64,
    most: usize,
    twice: u32,
    sent: u64,
    for_players: u64,
    stood: [u64; 2],
    waited: u64,
    /// The longest that a square a player wanted all along took, and how many took longer than the bound.
    square: u64,
    late: u32,
    /// The same of players from coming in to standing on chunks, over every arrival.
    placed: u64,
    unplaced: u32,
    arrivals: u32,
}

/// `cost` says how many ticks the builder takes for the `n`th square, which the sim must never see. `step` moves a body,
/// and is told whether its ground is there.
fn run(bodies: &mut [Body], ticks: u64, cost: fn(u64) -> u64, mut step: impl FnMut(u64, usize, bool, &mut Body)) -> Run {
    let players = bodies.iter().filter(|b| b.player).count() as u64;
    let square_bound = 4 * players * PACE + K;
    let place_bound = square_bound + (27 * players).div_ceil(SENDS as u64) + LOAD + 2;
    let mut slots: BTreeMap<[i64; 2], Slot> = BTreeMap::new();
    let mut chunks: HashMap<[i64; 3], u64> = HashMap::new();
    let mut out = Run::default();
    let (mut next, mut free_at, mut clock) = (0u64, 0u64, 0u64);
    for tick in 0..ticks {
        clock = clock.max(tick);
        // 1. What is due is there; if the builder is late the sim waits, and only the clock on the wall sees it.
        for slot in slots.values_mut() {
            if let State::Building(sent, done) = slot.state && sent + K == tick {
                out.waited += done.saturating_sub(clock);
                clock = clock.max(done);
                slot.state = State::There;
                if let Some(since) = slot.player {
                    out.square = out.square.max(tick - since);
                    out.late += u32::from(tick - since > square_bound);
                }
            }
        }
        let there = |s: &[i64; 2], slots: &BTreeMap<[i64; 2], Slot>| slots.get(s).is_some_and(|s| s.state == State::There);
        // 2. The chunks of players not placed yet, a different player first each tick.
        let waiting: Vec<usize> = (0..bodies.len()).filter(|i| bodies[*i].player && bodies[*i].from <= tick && bodies[*i].placed.is_none()).collect();
        let mut sends = 0;
        for i in 0..waiting.len() {
            for c in chunks_of(bodies[waiting[(i + tick as usize) % waiting.len()]].at) {
                if sends < SENDS && !chunks.contains_key(&c) && there(&[c[0], c[2]].map(|c| (c * CHUNK).div_euclid(SIDE)), &slots) {
                    chunks.insert(c, tick + LOAD);
                    sends += 1;
                }
            }
        }
        for i in waiting {
            let b = &mut bodies[i];
            if chunks_of(b.at).iter().all(|c| chunks.get(c).is_some_and(|t| *t <= tick)) {
                b.placed = Some(tick);
                out.arrivals += 1;
                out.placed = out.placed.max(tick - b.from);
                out.unplaced += u32::from(tick - b.from > place_bound);
            } else {
                // One that still waits past the bound must show too.
                out.unplaced += u32::from(tick - b.from == place_bound + 1);
            }
        }
        // 3. Bodies move, over ground that is there.
        for (i, b) in bodies.iter_mut().enumerate().filter(|(_, b)| b.from <= tick) {
            let stands = around(b.at, READS).iter().all(|q| there(q, &slots));
            if stands { b.ground.get_or_insert(tick); } else { out.stood[usize::from(!b.player)] += 1; }
            step(tick, i, stands, b);
        }
        let kept: HashSet<[i64; 3]> = bodies.iter().filter(|b| b.player && b.from <= tick).flat_map(|b| chunks_of(b.at)).collect();
        chunks.retain(|c, _| kept.contains(c));
        // 4. What is wanted: near ones anew, those already asked for a little farther. The class is the askers' of now.
        let here = || bodies.iter().filter(|b| b.from <= tick);
        let kept = |who: bool| -> HashSet<[i64; 2]> { here().filter(|b| b.player == who).flat_map(|b| around(b.at, KEEP[usize::from(!who)])).collect() };
        let (by_player, by_mob) = (kept(true), kept(false));
        // One being built stays until it is there: it cannot be called back.
        slots.retain(|s, slot| {
            if !by_player.contains(s) { slot.player = None; }
            matches!(slot.state, State::Building(..)) || by_player.contains(s) || by_mob.contains(s)
        });
        for b in here() {
            for square in around(b.at, ASK[usize::from(!b.player)]) {
                let slot = slots.entry(square).or_insert(Slot { state: State::Waiting, asked: tick, player: None });
                if b.player { slot.player.get_or_insert(tick); }
            }
        }
        // 5. One is handed out: what a player wants, the longest wanted first; then by age.
        if tick >= next {
            let first = slots.iter().filter(|(_, s)| s.state == State::Waiting).min_by_key(|(at, s)| (s.player.is_none(), s.player.unwrap_or(s.asked), **at)).map(|(at, _)| *at);
            if let Some(at) = first {
                let took = cost(out.sent);
                free_at = free_at.max(clock) + took;
                let slot = slots.get_mut(&at).unwrap();
                out.twice += u32::from(slot.state != State::Waiting);
                slot.state = State::Building(tick, free_at);
                out.sent += 1;
                out.for_players += u64::from(slot.player.is_some());
                next = tick + PACE;
            }
        }
        out.most = out.most.max(slots.len());
        for b in bodies.iter() {
            out.digest = out.digest.rotate_left(7) ^ mix(1, tick, b.at[0] + b.placed.unwrap_or(0) as i64, b.at[1]);
        }
        // Not the builder's own clock: that is what must not show.
        for (s, slot) in &slots {
            let state = match slot.state { State::Waiting => 1, State::Building(t, _) => 2 + t, State::There => 0 };
            out.digest = out.digest.rotate_left(5) ^ mix(2, state, s[0], s[1]);
        }
    }
    out
}

const COSTS: [(&str, fn(u64) -> u64); 4] = [("nothing", |_| 0), ("its pace", |_| PACE), ("three times its pace", |_| 3 * PACE), ("now this, now that", |n| mix(4, 4, n as i64, 0) % 40)];

/// Runs one scenario with every builder and prints it.
fn scene<F: FnMut(u64, usize, bool, &mut Body)>(name: &str, ticks: u64, start: &[Body], step: impl Fn() -> F) -> Vec<Body> {
    let table = 4 * start.len() + K.div_ceil(PACE) as usize;
    let players = start.iter().filter(|b| b.player).count() as u64;
    let bound = 4 * players * PACE + K;
    let mut first: Option<(Run, Vec<Body>)> = None;
    let mut differ = 0;
    let mut waited = vec![];
    for (_, cost) in COSTS {
        let mut bodies = start.to_vec();
        let r = run(&mut bodies, ticks, cost, step());
        waited.push(r.waited);
        match &first {
            None => first = Some((r, bodies)),
            Some((f, _)) => differ += u32::from(f.digest != r.digest),
        }
    }
    let (r, bodies) = first.unwrap();
    println!("{name}: {ticks} ticks");
    println!("  34b runs that differ by the builder's speed {differ}; ticks the sim waited, by builder {waited:?}");
    if players > 0 {
        println!("  35b a player's square took {} ticks at most of {bound}, {} longer; {} arrivals on their chunks after {} at most of {}, {} later",
            r.square, r.late, r.arrivals, r.placed, bound + (27 * players).div_ceil(6) + LOAD + 2, r.unplaced);
    }
    println!("  36b {} squares at most of {table}, {} sent twice at once", r.most, r.twice);
    let lands: Vec<Option<u64>> = bodies.iter().filter(|b| !b.player).map(|b| b.ground.map(|t| t - b.from)).collect();
    if !lands.is_empty() {
        println!("  37b of {} mobs {} have had ground, the last after {} ticks; {} squares sent, {} for players, {:.1} % of the pace", lands.len(),
            lands.iter().flatten().count(), lands.iter().flatten().max().unwrap_or(&0), r.sent, r.for_players, 100.0 * r.for_players as f64 * PACE as f64 / ticks as f64);
    }
    println!("  body-ticks without ground: players {}, mobs {}", r.stood[0], r.stood[1]);
    bodies
}

pub fn checks() {
    let (players, mobs) = (8usize, 256usize);
    // Everybody far from everybody, each where four squares meet.
    let corner = |i: usize| [(i as i64 * 5 + 3) * SIDE, (i as i64 % 7) * 9 * SIDE];
    let body = |at, player, from| Body { at, player, from, ground: None, placed: None };
    let still = || |_: u64, _: usize, _: bool, _: &mut Body| {};
    let far: Vec<Body> = (0..mobs).map(|i| body(corner(i + 100), false, 0)).collect();

    scene("256 mobs far apart, no player", 11000, &far, still);

    let mut all: Vec<Body> = (0..players).map(|i| body(corner(i), true, 105)).collect();
    all.extend(&far);
    scene("eight join at tick 105, far apart, while 256 mobs far apart wait", 11500, &all, still);

    // On the squares that would come last in the mobs' order.
    let mut all = vec![body(corner(mobs - 1 + 100), true, 105)];
    all.extend(&far);
    scene("one joins at tick 105 on the squares of the last mob in the queue", 11000, &all, still);

    let mut all = vec![body(corner(0), true, 0)];
    all.extend(&far[..0]);
    scene("one joins alone", 300, &all, still);

    // Each asks, is gone after its own while, mostly before its squares are there, and is back a little later.
    let mut all: Vec<Body> = (0..players).map(|i| body(corner(i), true, 7 * i as u64)).collect();
    all.extend(&far);
    scene("eight who ask, let go and ask again, 256 mobs beside them", 20000, &all, || {
        move |tick: u64, i: usize, _: bool, b: &mut Body| {
            let (on, off) = (40 + 31 * i as u64, 5 + 3 * i as u64);
            if b.player && tick % (on + off) == on {
                *b = Body { at: b.at, player: true, from: tick + off, ground: None, placed: None };
            }
        }
    });

    // Each goes on to a new place ten ticks after it stands.
    scene("eight who come, stand and go on without end, 256 mobs beside them", 20000, &all, || {
        move |tick: u64, i: usize, _: bool, b: &mut Body| {
            if b.player && b.placed.is_some_and(|t| t + 10 == tick) {
                *b = Body { at: [b.at[0], b.at[1] + 9 * SIDE * (100 + i as i64)], player: true, from: tick + 1, ground: None, placed: None };
            }
        }
    });

    // Eight ways from one place, at 20 m/s: 40 voxels a second.
    let mut all: Vec<Body> = (0..players).map(|i| body([100 + i as i64 * 8, 900], true, 0)).collect();
    all.extend(&far);
    let ways = [[1.0, 0.0], [0.7071, 0.7071], [0.0, 1.0], [-0.7071, 0.7071], [-1.0, 0.0], [-0.7071, -0.7071], [0.0, -1.0], [0.7071, -0.7071]];
    scene("eight drive at 20 m/s in eight directions, 256 mobs beside them", 30000, &all, || {
        let mut gone = [0u64; 8];
        move |_: u64, i: usize, stands: bool, b: &mut Body| {
            if b.player && stands && b.placed.is_some() {
                gone[i] += 1;
                b.at = [0, 1].map(|c| [100 + i as i64 * 8, 900][c] + (ways[i][c] * gone[i] as f64 * 40.0 / 30.0) as i64);
            }
        }
    });

    // Bodies that turn back at a corner over and over, at every rhythm, players at 20 m/s and mobs at 5.
    let all: Vec<Body> = (0..players + mobs).map(|i| body(corner(i), i < players, 0)).collect();
    scene("264 that turn back at their corners at every rhythm", 20000, &all, || {
        move |tick: u64, i: usize, stands: bool, b: &mut Body| {
            if !stands { return; }
            let (speed, period) = if b.player { (40, 1200 + 37 * i as u64) } else { (10, 300 + 7 * i as u64) };
            let way = if tick / period % 2 == 0 { 1 } else { -1 };
            let go = |k: u64| speed >= 30 || (tick * speed + k) % 30 < speed;
            if go(0) { b.at[0] += way; }
            if go(11) { b.at[1] += way; }
        }
    });

    // Eight cars driving on at 20 m/s, a horde of 256 in one place behind them.
    let all: Vec<Body> = (0..players + mobs).map(|i| body(if i < players { [i as i64 * 40 * SIDE + 100, 900] } else { [100 + (i as i64 % 16) * 8, 900 + i as i64] }, i < players, 0)).collect();
    scene("eight drive apart, a horde of 256 in one place follows one", 30000, &all, || {
        move |tick: u64, _: usize, stands: bool, b: &mut Body| {
            if stands {
                let speed = if b.player { 40 } else { 10 };
                b.at[0] += (speed * (tick as i64 + 1)) / 30 - (speed * tick as i64) / 30;
                b.at[1] += (speed * (tick as i64 + 1)) / 60 - (speed * tick as i64) / 60;
            }
        }
    });
}
