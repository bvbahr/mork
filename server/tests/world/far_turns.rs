//! What a tick of the far zombies costs on faceted ground (the pass over edits, the round of turns
//! and the walk along the ways, all of which are `Stage::Reduced`): the lawful dearest ticks, the
//! tick as a server has it, and the price of each piece by itself. It judges no time: it prints what
//! each case took, against the tier's share of 1 ms at the 99th percentile on the reference machine,
//! and asserts what the work was made of. With `MORK_FAR_ROWS` naming a file, it writes there a line
//! for each tick of each case that counts rounds: what the round took and what it did.

use std::io::Write as _;
use std::path::PathBuf;
use std::time::Duration;

use mork_core::actors::position::MorkPosition;
use mork_core::content::{MorkHabitus, SharedContent};
use mork_core::movement::facets::patches::{Store, chunk_of};
use mork_core::movement::facets::{self, Limit, Reach};
use mork_core::movement::{ActorState, FULL_INPUT, MoveInput};
use mork_core::thread_cpu;
use mork_core::world::ChunkPos;
use mork_core::world::coords::VOXEL_METRES;
use mork_core::world::ground::TestSquares;
use mork_core::world::map::square_of_voxel;
use mork_server::far_bench::{FAR_DEAREST_PART, FAR_TICK_CAP, FarWork};
use mork_server::herd_bench::{ActorHandle, HerdBench};
use mork_test_support::thread_allocations;
use mork_test_support::wall::percentile;

use super::herd_unfold::{VILLAGE_M, batch_times, configure_base, grid, hold, house_places};

const WARMUP_TICKS: u32 = 64;
const TIMED_TICKS: u32 = 2_000;
/// Every slot of the table but the players'.
const ZOMBIES: usize = 504;
const BUDGET_MS: f64 = 1.0;
/// Metres ahead of a hunter where it last saw its quarry.
const AHEAD_M: f32 = 40.0;
/// Metres a way of fifteen places covers, and some to spare.
const WAY_M: f32 = 2.0;
/// Metres over its ground a falling body starts.
const DROP_M: f32 = 1.5;
/// Metres about a town's middle that count as it.
const TOWN_M: i32 = 160;
const WAYS: [[f32; 2]; 4] = [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]];
/// The wooded hill of the set `trial-new-ground-wood`.
const WOOD_M: (i32, i32) = (-624, 1578);
/// Ticks the marching cases are given to get under way, and those of them that are timed: a minute.
const MARCH_SETTLE: u32 = 300;
const MARCH_TICKS: u32 = 1_800;
/// The ticks between a hunter's sights of its quarry, which keeps [`AHEAD_M`] before it.
const SIGHT_TICKS: u32 = 15;
/// Steps a body has behind it when the step under way is priced.
const RUN_UP: u32 = 5;
const HORDE: usize = 16;

/// A zombie of a case: where each of its turns finds it, and what it walks to.
#[derive(Clone, Copy)]
struct Start {
    state: ActorState,
    hunted: MorkPosition,
}

impl Start {
    fn walking(state: ActorState, [dx, dz]: [f32; 2]) -> Self {
        let hunted = state.position.moved([dx * AHEAD_M, 0.0, dz * AHEAD_M]).expect("in the world");
        Self { state, hunted }
    }

    /// Where a turn finds the zombie and where its way ends: between them lies no other box.
    fn boxes(&self) -> [ActorState; 2] {
        let ahead = self.state.position.to(&self.hunted).map(|d| d * WAY_M / AHEAD_M);
        let end = self.state.position.moved(ahead).expect("in the world");
        [self.state, ActorState { position: end, ..self.state }]
    }

    fn falling(self) -> Self {
        let position = self.state.position.moved([0.0, DROP_M, 0.0]).expect("in the world");
        Self { state: ActorState { position, grounded: false, ..self.state }, ..self }
    }
}

struct Bench {
    sim: HerdBench,
    kind: u8,
    quarry: ActorHandle,
}

impl Bench {
    fn new(content: &std::path::Path, kind: u8, secret: u64) -> Self {
        let mut sim = HerdBench::new(content, configure_base, &[], secret);
        let quarry = sim.spawn_player(8_000, 8_000);
        Self { sim, kind, quarry }
    }

    /// Fills both caches with chunks and columns that no case asks for, as a server that has run a
    /// while holds them.
    fn fill_caches(&mut self) {
        let away = (VILLAGE_M.0 + 8_192, VILLAGE_M.1 + 1_024);
        self.sim.fill_facet_caches(ChunkPos::new(away.0.div_euclid(8), 12, away.1.div_euclid(8)));
    }

    fn standing(&mut self, at: [f64; 2]) -> Option<ActorState> {
        #[allow(clippy::cast_possible_truncation, reason = "a place in the world")]
        hold(&mut self.sim, (at[0] as i32, at[1] as i32), 16);
        self.sim.standing_at(self.kind, at)
    }
}

/// A place where one turn, with nothing cached, builds much.
#[derive(Clone, Copy)]
struct Cold {
    start: Start,
    at: [f64; 2],
    house_chunks: u64,
    chunks: u64,
    columns: u64,
    steps: usize,
}

/// One turn of a zombie at `start` with nothing cached: the chunks with a house, all chunks and the
/// columns it built, and the steps of its way.
fn probe(b: &mut Bench, zombie: ActorHandle, start: Start) -> (u64, u64, u64, usize) {
    b.sim.reset_far(zombie, start.state, b.quarry, start.hunted);
    b.sim.cool_facets(b.kind, &[]);
    b.sim.advance_far_tick();
    b.sim.restart_far_round();
    let before = b.sim.facet_builds();
    b.sim.serve_far();
    let after = b.sim.facet_builds();
    (after.1 - before.1, after.0 - before.0, after.2 - before.2, b.sim.way_len(zombie))
}

/// The places within 6 m of each of `middles` where a walking zombie's turn builds the most chunks
/// with a house, then the most chunks, then walks the farthest: `most` of them at most, 32 m apart.
fn dear_places(b: &mut Bench, zombie: ActorHandle, middles: &[(i32, i32)], most: usize) -> Vec<Cold> {
    let mut found = Vec::new();
    for &(x, z) in middles {
        let mut best: Option<Cold> = None;
        for (dx, dz) in (-2..=2).flat_map(|dz| (-2..=2).map(move |dx| (3 * dx, 3 * dz))) {
            let at = [f64::from(x + dx), f64::from(z + dz)];
            let Some(state) = b.standing(at) else { continue };
            for way in WAYS {
                let start = Start::walking(state, way);
                let (house_chunks, chunks, columns, steps) = probe(b, zombie, start);
                let dear = Cold { start, at, house_chunks, chunks, columns, steps };
                if best.is_none_or(|was| (house_chunks, chunks, steps) > (was.house_chunks, was.chunks, was.steps)) {
                    best = Some(dear);
                }
            }
        }
        found.extend(best);
    }
    found.sort_by_key(|cold| std::cmp::Reverse((cold.house_chunks, cold.chunks, cold.steps)));
    let mut apart: Vec<Cold> = Vec::new();
    for cold in found {
        if apart.len() < most && apart.iter().all(|c| (c.at[0] - cold.at[0]).hypot(c.at[1] - cold.at[1]) >= 32.0) {
            apart.push(cold);
        }
    }
    apart
}

/// Places of natural land 32 m apart where a body stands and walks a whole way, `most` of them.
fn natural_places(b: &mut Bench, zombie: ActorHandle, most: usize) -> Vec<Cold> {
    let mut found = Vec::new();
    for (x, z) in grid((0, 0), 16, 16) {
        if found.len() == most {
            break;
        }
        let at = [f64::from(VILLAGE_M.0 - 320 + 32 * x), f64::from(VILLAGE_M.1 + 232 + 32 * z)];
        let Some(state) = b.standing(at) else { continue };
        for way in WAYS {
            let start = Start::walking(state, way);
            let (house_chunks, chunks, columns, steps) = probe(b, zombie, start);
            if steps == 15 {
                found.push(Cold { start, at, house_chunks, chunks, columns, steps });
                break;
            }
        }
    }
    assert_eq!(found.len(), most, "places of natural land to walk on");
    found
}

/// `ZOMBIES` standing places in the 24 m square about `middle`, all to walk east.
fn patch(b: &mut Bench, middle: (i32, i32)) -> Option<Vec<Start>> {
    let mut starts = Vec::with_capacity(ZOMBIES);
    for (x, z) in grid((0, 0), 48, 48) {
        // Taken in order they would stand in rows: a stride spreads them over the square.
        let spread = (x * 7 + z * 17 * 48) % (48 * 48);
        let at = [
            f64::from(middle.0 - 12) + f64::from(spread % 48) / 2.0,
            f64::from(middle.1 - 12) + f64::from(spread / 48) / 2.0,
        ];
        if let Some(state) = b.standing(at) {
            starts.push(Start::walking(state, WAYS[0]));
        }
        if starts.len() == ZOMBIES {
            return Some(starts);
        }
    }
    None
}

/// What one tick's round did.
#[derive(Clone, Copy, Default)]
struct Work {
    turns: u64,
    falls: u64,
    house_chunks: u64,
    chunks: u64,
    columns: u64,
    steps: u64,
    charged: u64,
    round: FarWork,
}

const ROWS_HEADER: &str =
    "case,round_ns,turns,box_looks,cold_looks,checks,falls,steps,sweeps,house_chunks,chunks,columns,charged";

/// The file the rows go to, where the run asks for them.
fn rows_file() -> Option<PathBuf> {
    #[allow(clippy::disallowed_methods, reason = "a measurement's output, asked for by hand")]
    std::env::var_os("MORK_FAR_ROWS").map(PathBuf::from)
}

/// Appends a row a tick of the case `name`, whose rounds took `rounds` in the order of the ticks. Called once
/// the case is timed, so that no clock runs over the writing.
fn write_rows(name: &str, rounds: &[Duration], ran: &Ran) {
    let Some(path) = rows_file() else { return };
    let file = std::fs::OpenOptions::new().append(true).open(path).expect("the rows' file, begun by the run");
    let mut out = std::io::BufWriter::new(file);
    for (took, work) in rounds.iter().zip(&ran.ticks) {
        let did = work.round;
        writeln!(
            out,
            "{name},{},{},{},{},{},{},{},{},{},{},{},{}",
            took.as_nanos(),
            work.turns,
            did.box_looks,
            did.cold_looks,
            did.checks,
            work.falls,
            did.steps,
            did.sweeps,
            work.house_chunks,
            work.chunks,
            work.columns,
            work.charged,
        )
        .expect("writes a row");
    }
    out.flush().expect("writes the rows");
}

struct Ran {
    ticks: Vec<Work>,
    longest_wait: u64,
    most_sweeps: u32,
}

/// What each part of the tier's tick took, tick by tick.
struct Stages {
    touch: Vec<Duration>,
    round: Vec<Duration>,
    walk: Vec<Duration>,
}

impl Stages {
    fn of(ticks: u32) -> Self {
        let room = || Vec::with_capacity(ticks as usize);
        Self { touch: room(), round: room(), walk: room() }
    }

    fn push(&mut self, [touch, round, walk]: [Duration; 3]) {
        self.touch.push(touch);
        self.round.push(round);
        self.walk.push(walk);
    }
}

/// Runs `part`, and returns what it took of the thread and what it allocated.
fn timed(part: impl FnOnce()) -> (Duration, u64) {
    let alloc_before = thread_allocations();
    let started = thread_cpu::used();
    part();
    let took = thread_cpu::since(started).expect("the system tells the thread's CPU");
    (took, thread_allocations() - alloc_before)
}

fn print_case(name: &str, stages: &mut Stages, ran: &Ran) {
    // Before the spread below sorts them.
    write_rows(name, &stages.round, ran);
    let mut all: Vec<Duration> =
        (0..stages.round.len()).map(|tick| stages.touch[tick] + stages.round[tick] + stages.walk[tick]).collect();
    let ms = |d: Duration| d.as_secs_f64() * 1e3;
    let spread = |each: &mut Vec<Duration>| {
        each.sort_unstable();
        format!(
            "p50 {:.3} ms, p99 {:.3} ms, worst {:.3} ms",
            ms(percentile(each, 0.5)),
            ms(percentile(each, 0.99)),
            ms(each[each.len() - 1]),
        )
    };
    let ticks = all.len();
    println!(
        "far-turns bench [{}] {name} (share p99 <= {BUDGET_MS:.1} ms): ticks {ticks}; the round {}",
        thread_cpu::CLOCK,
        spread(&mut stages.round),
    );
    println!(
        "far-turns bench [stage] {name}: the pass over edits {}; the walk {}; the three together {}",
        spread(&mut stages.touch),
        spread(&mut stages.walk),
        spread(&mut all),
    );
    let of = |figure: fn(&Work) -> u64| {
        let mut all: Vec<u64> = ran.ticks.iter().map(figure).collect();
        all.sort_unstable();
        format!("{}/{}/{}", all[0], all[all.len() / 2], all[all.len() - 1])
    };
    println!(
        "far-turns bench [work] {name}, least/median/most a tick: {} turns, {} falls, {} chunks with a house, {} \
         without, {} columns, {} steps in ways, {} charged; the longest wait for a turn {} ticks; the most sweeps in \
         a step or a tick of a fall {}",
        of(|w| w.turns),
        of(|w| w.falls),
        of(|w| w.house_chunks),
        of(|w| w.chunks - w.house_chunks),
        of(|w| w.columns),
        of(|w| w.steps),
        of(|w| w.charged),
        ran.longest_wait,
        ran.most_sweeps,
    );
}

/// What is made cold before each tick.
enum Cool<'a> {
    Nothing,
    All,
    /// Everything but what the turns of these zombies ask for.
    AllBut(&'a [Start]),
}

/// The boxes of the mob the next round begins with, where the last left it due: what a cold case
/// leaves cached, so that a turn a tick is too short for keeps what it has built of them.
fn next_due(b: &Bench, zombies: &[ActorHandle], starts: &[Start]) -> Vec<ActorState> {
    let next = zombies.iter().zip(starts).find(|&(&z, _)| b.sim.far_is_next(z) && b.sim.far_waiting(z).is_some());
    next.map_or_else(Vec::new, |(_, start)| start.boxes().to_vec())
}

/// Times the tier's tick over `starts`, one zombie each in the order of their ids, after a warm-up. Before
/// each tick the zombies served on the last are put back where they started, due at once, so that
/// every one is due; with `from_first` the round starts at the first of them each tick.
fn run_case(
    name: &str,
    b: &mut Bench,
    zombies: &[ActorHandle],
    starts: &[Start],
    cool: &Cool<'_>,
    from_first: bool,
) -> Ran {
    let ran = time_case(name, b, zombies, starts, cool, from_first);
    for (tick, work) in ran.ticks.iter().enumerate() {
        assert!(
            (u64::from(FAR_TICK_CAP - FAR_DEAREST_PART)..=u64::from(FAR_TICK_CAP)).contains(&work.charged),
            "{name} tick {tick}: the round ends at its cap, having charged {}",
            work.charged
        );
    }
    ran
}

/// [`run_case`] without its demand that each round ends at the cap.
fn time_case(
    name: &str,
    b: &mut Bench,
    zombies: &[ActorHandle],
    starts: &[Start],
    cool: &Cool<'_>,
    from_first: bool,
) -> Ran {
    assert_eq!(zombies.len(), starts.len());
    for (&zombie, start) in zombies.iter().zip(starts) {
        b.sim.reset_far(zombie, start.state, b.quarry, start.hunted);
    }
    b.sim.cool_facets(b.kind, &[]);
    b.sim.take_most_sweeps();
    let mut ran = Ran { ticks: Vec::with_capacity(TIMED_TICKS as usize), longest_wait: 0, most_sweeps: 0 };
    let mut stages = Stages::of(TIMED_TICKS);
    // The tick on which each zombie was last served: a fall is due again at once and keeps no count.
    let mut since = vec![0; zombies.len()];
    let mut served = vec![false; zombies.len()];
    let mut allocs = 0;
    for tick in 0..WARMUP_TICKS + TIMED_TICKS {
        let kept = next_due(b, zombies, starts);
        match cool {
            Cool::Nothing => {}
            Cool::All => b.sim.cool_facets(b.kind, &kept),
            Cool::AllBut(warm) => {
                b.sim.cool_facets(b.kind, &kept);
                for state in warm.iter().flat_map(Start::boxes) {
                    b.sim.box_cached(b.kind, &state);
                }
            }
        }
        b.sim.advance_far_tick();
        if from_first {
            b.sim.restart_far_round();
        }
        for (&zombie, start) in zombies.iter().zip(starts) {
            // The walk counts how long since it saw its quarry, which a mob that waits would give up.
            b.sim.hunt_far(zombie, b.quarry, start.hunted);
            assert!(b.sim.far_waiting(zombie).is_some(), "{name}: every zombie is due");
        }
        assert!(b.sim.facet_caches_full(), "{name} tick {tick} starts with full caches");
        let (totals, built) = (b.sim.far_totals(), b.sim.facet_builds());
        let (touch, touch_allocs) = timed(|| b.sim.touch_far());
        let before = b.sim.far_work();
        let (round, round_allocs) = timed(|| b.sim.serve_far());
        let did = b.sim.far_work().since(before);
        let (now, now_built) = (b.sim.far_totals(), b.sim.facet_builds());
        let mut work = Work {
            turns: now.turns - totals.turns,
            falls: now.falls - totals.falls,
            house_chunks: now_built.1 - built.1,
            chunks: now_built.0 - built.0,
            columns: now_built.2 - built.2,
            steps: 0,
            charged: now.charged - totals.charged,
            round: did,
        };
        for (i, &zombie) in zombies.iter().enumerate() {
            served[i] = if starts[i].state.grounded {
                b.sim.far_waiting(zombie).is_none()
            } else {
                b.sim.mob_state(zombie).position != starts[i].state.position
            };
            if served[i] {
                work.steps += b.sim.way_len(zombie) as u64;
            }
        }
        let (walk, walk_allocs) = timed(|| b.sim.walk_far());
        let mut longest = 0;
        for i in (0..zombies.len()).filter(|&i| served[i]) {
            b.sim.reset_far(zombies[i], starts[i].state, b.quarry, starts[i].hunted);
            longest = longest.max(u64::from(tick + 1 - since[i]));
            since[i] = tick + 1;
        }
        let most = b.sim.take_most_sweeps();
        if tick >= WARMUP_TICKS {
            allocs += touch_allocs + round_allocs + walk_allocs;
            stages.push([touch, round, walk]);
            ran.ticks.push(work);
            ran.longest_wait = ran.longest_wait.max(longest);
            ran.most_sweeps = ran.most_sweeps.max(most);
        }
    }
    print_case(name, &mut stages, &ran);
    assert_eq!(allocs, 0, "{name} ticks allocate nothing");
    ran
}

/// Times the tier's tick over zombies that are never put back. With `way` they hunt: each has its
/// quarry [`AHEAD_M`] before it the way `way` gives, seen anew every [`SIGHT_TICKS`]; without, they
/// wander. With `edits`, each
/// tick notes as many as it can, beside the ways and in none. They stand where the case starts.
fn run_marching(
    name: &str,
    b: &mut Bench,
    zombies: &[ActorHandle],
    way: Option<&dyn Fn(usize) -> [f32; 2]>,
    edits: bool,
) {
    let mut ran = Ran { ticks: Vec::with_capacity(MARCH_TICKS as usize), longest_wait: 0, most_sweeps: 0 };
    let mut stages = Stages::of(MARCH_TICKS);
    let mut walkers = Vec::with_capacity(MARCH_TICKS as usize);
    let mut waits = Vec::with_capacity(MARCH_TICKS as usize * ZOMBIES);
    let mut due = Vec::with_capacity(ZOMBIES);
    let (mut metres, mut allocs, mut noted) = (0.0_f64, 0, (0, 0));
    b.sim.take_most_sweeps();
    for tick in 0..MARCH_SETTLE + MARCH_TICKS {
        b.sim.advance_far_tick();
        if tick % SIGHT_TICKS == 0
            && let Some(way) = way
        {
            for (i, &zombie) in zombies.iter().enumerate() {
                let [dx, dz] = way(i);
                let at = b.sim.mob_state(zombie).position;
                let goal = at.moved([dx * AHEAD_M, 0.0, dz * AHEAD_M]).expect("in the world");
                b.sim.hunt_far(zombie, b.quarry, goal);
            }
        }
        let standing = |b: &Bench, z: ActorHandle| b.sim.mob_state(z).grounded;
        due.clear();
        due.extend(zombies.iter().filter(|&&z| standing(b, z)).filter_map(|&z| Some((z, b.sim.far_waiting(z)?))));
        let walking = |b: &mut Bench| zombies.iter().filter(|&&z| b.sim.way_len(z) > 0).count();
        if edits {
            // Beyond the last of them along z, so that each is held against every box and touches none.
            let first = b.sim.mob_state(zombies[0]).position;
            let beyond = zombies.iter().map(|&z| first.to(&b.sim.mob_state(z).position)[2]).fold(0.0, f32::max);
            noted = b.sim.note_edits(first.moved([0.0, 0.0, beyond + 3.0]).expect("in the world"));
        }
        let before = walking(b);
        let (totals, built) = (b.sim.far_totals(), b.sim.facet_builds());
        let (touch, touch_allocs) = timed(|| b.sim.touch_far());
        assert_eq!(walking(b), before, "{name} tick {tick}: no edit is on a way");
        let did_before = b.sim.far_work();
        let (round, round_allocs) = timed(|| b.sim.serve_far());
        let did = b.sim.far_work().since(did_before);
        let (now, now_built) = (b.sim.far_totals(), b.sim.facet_builds());
        let mut work = Work {
            turns: now.turns - totals.turns,
            falls: now.falls - totals.falls,
            house_chunks: now_built.1 - built.1,
            chunks: now_built.0 - built.0,
            columns: now_built.2 - built.2,
            steps: 0,
            charged: now.charged - totals.charged,
            round: did,
        };
        let timed_tick = tick >= MARCH_SETTLE;
        let mut longest = 0;
        for &(zombie, waited) in &due {
            // One that is still not served counts too.
            longest = longest.max(waited);
            if b.sim.far_waiting(zombie).is_none() {
                work.steps += b.sim.way_len(zombie) as u64;
                if timed_tick {
                    waits.push(waited);
                }
            }
        }
        let on_ways = walking(b);
        let stood: Vec<MorkPosition> = zombies.iter().map(|&z| b.sim.mob_state(z).position).collect();
        let (walk, walk_allocs) = timed(|| b.sim.walk_far());
        let most = b.sim.take_most_sweeps();
        if timed_tick {
            for (&zombie, was) in zombies.iter().zip(&stood) {
                let [dx, _, dz] = was.to(&b.sim.mob_state(zombie).position);
                metres += f64::from(dx.hypot(dz));
            }
            allocs += touch_allocs + round_allocs + walk_allocs;
            stages.push([touch, round, walk]);
            walkers.push(on_ways);
            ran.ticks.push(work);
            ran.longest_wait = ran.longest_wait.max(longest);
            ran.most_sweeps = ran.most_sweeps.max(most);
        }
    }
    print_case(name, &mut stages, &ran);
    walkers.sort_unstable();
    waits.sort_unstable();
    let late = waits.iter().filter(|&&waited| waited > 0).count();
    let built: u64 = ran.ticks.iter().map(|w| w.chunks).sum();
    let columns: u64 = ran.ticks.iter().map(|w| w.columns).sum();
    #[allow(clippy::cast_precision_loss, reason = "a few hundred thousand turns")]
    let late = 100.0 * late as f64 / waits.len() as f64;
    println!(
        "far-turns bench [work] {name}: on a way {}/{}/{} of {ZOMBIES}; {} turns, waits p50 {} p99 {} longest {} \
         ticks, {late:.1} % late; {built} chunks and {columns} columns built; {metres:.0} m walked; {} edited voxels \
         and {} removed plants noted a tick",
        walkers[0],
        walkers[walkers.len() / 2],
        walkers[walkers.len() - 1],
        waits.len(),
        waits[waits.len() / 2],
        waits[waits.len() * 99 / 100],
        ran.longest_wait,
        noted.0,
        noted.1,
    );
    assert_eq!(allocs, 0, "{name} ticks allocate nothing");
    assert!(metres > 0.0 && walkers[walkers.len() / 2] > 0, "{name} walks");
}

/// `ZOMBIES` wanderers, a horde of [`HORDE`] in places 2 m apart about each of `spots` in turn.
fn spawn_hordes(b: &mut Bench, spots: impl Iterator<Item = (i32, i32)>) -> Vec<ActorHandle> {
    let mut zombies = Vec::with_capacity(ZOMBIES);
    for (x, z) in spots {
        let mut put = 0;
        for (dx, dz) in grid((-6, -6), 12, 12) {
            if put == HORDE || zombies.len() == ZOMBIES {
                break;
            }
            let at = [f64::from(x + 2 * dx), f64::from(z + 2 * dz)];
            if let Some(state) = b.standing(at) {
                zombies.push(b.sim.spawn_far(b.kind, state));
                put += 1;
            }
        }
    }
    assert_eq!(zombies.len(), ZOMBIES, "standing places for the hordes");
    zombies
}

/// The ticks whose dearest part is the walk and the pass over edits, and the hunt through the wood.
fn run_marches(content: &std::path::Path, kind: u8) {
    let mut b = Bench::new(content, kind, 93);
    b.fill_caches();
    let middle = (VILLAGE_M.0 - 96, VILLAGE_M.1 + 192);
    let starts = patch(&mut b, middle).expect("a patch of natural land");
    hold(&mut b.sim, middle, 384);
    let zombies = spawn_all(&mut b, &starts);
    run_marching("walking_edited", &mut b, &zombies, Some(&|_| WAYS[0]), true);

    b.sim.clear_mobs_and_holds();
    b.sim.drop_squares();
    hold(&mut b.sim, WOOD_M, 384);
    // The spots 20 m apart about the middle of the wood, the nearest first.
    let mut spots: Vec<(i32, i32)> = grid((-4, -4), 9, 9).collect();
    spots.sort_by_key(|&(x, z)| x * x + z * z);
    let spots = spots.into_iter().cycle().take(4 * 81).map(|(x, z)| (WOOD_M.0 + 20 * x, WOOD_M.1 + 20 * z));
    let zombies = spawn_hordes(&mut b, spots);
    run_marching("hunters_wood", &mut b, &zombies, Some(&|i| WAYS[(i / HORDE) % 4]), false);
}

/// The same minute in a town twice, walkers and then hunters: with the round's cap and without any. `ground`
/// names the town in the cases' names.
fn run_against_no_cap(content: &std::path::Path, kind: u8, ground: &str) {
    let hunting = |i: usize| WAYS[(i / HORDE) % 4];
    for (who, way) in [("walkers", None), ("hunters", Some(&hunting as &dyn Fn(usize) -> [f32; 2]))] {
        for (cap, hundredths) in [("capped", None), ("uncapped", Some(u32::MAX))] {
            let mut b = Bench::new(content, kind, 96);
            b.fill_caches();
            let (town, houses) = town(&b.sim.squares());
            hold(&mut b.sim, town, 384);
            let zombies = spawn_hordes(&mut b, houses.into_iter().cycle().take(4 * ZOMBIES));
            if let Some(hundredths) = hundredths {
                b.sim.set_far_cap(hundredths);
            }
            run_marching(&format!("{who}_{ground}_{cap}"), &mut b, &zombies, way, false);
        }
    }
}

fn spawn_all(b: &mut Bench, starts: &[Start]) -> Vec<ActorHandle> {
    starts.iter().map(|start| b.sim.spawn_far(b.kind, start.state)).collect()
}

/// `ZOMBIES` starts, taking the places of `places` in turn.
fn in_turn(places: &[Cold]) -> Vec<Start> {
    (0..ZOMBIES).map(|i| places[i % places.len()].start).collect()
}

/// The cases made to be as dear as a tick can be.
fn run_judged(content: &std::path::Path, kind: u8) {
    let mut b = Bench::new(content, kind, 90);
    b.fill_caches();
    let first = b.standing([f64::from(VILLAGE_M.0), f64::from(VILLAGE_M.1 + 200)]).expect("open land");
    let zombie = b.sim.spawn_far(kind, first);
    let middles = house_places(&b.sim.squares(), 64);
    let town = dear_places(&mut b, zombie, &middles, 8);
    assert_eq!(town.len(), 8, "places among the houses");
    for (i, place) in town.iter().enumerate() {
        println!(
            "far-turns bench [places] cold town {i}: at {:.0} {:.0}, one cold turn builds {} chunks with a house, {} \
             without, {} columns, and walks {} steps",
            place.at[0],
            place.at[1],
            place.house_chunks,
            place.chunks - place.house_chunks,
            place.columns,
            place.steps,
        );
    }
    let natural = natural_places(&mut b, zombie, 64);

    // A patch of town that shares no chunk with the cold places.
    let town_patch = middles
        .iter()
        .filter(|&&(x, z)| town.iter().all(|c| (c.at[0] - f64::from(x)).hypot(c.at[1] - f64::from(z)) >= 56.0))
        .find_map(|&middle| patch(&mut b, middle))
        .expect("a patch of town");
    let natural_patch = patch(&mut b, (VILLAGE_M.0 - 96, VILLAGE_M.1 + 192)).expect("a patch of natural land");
    let wood_patch = patch(&mut b, WOOD_M).expect("a patch of wood");
    for place in town.iter().chain(&natural) {
        #[allow(clippy::cast_possible_truncation, reason = "a place in the world")]
        hold(&mut b.sim, (place.at[0] as i32, place.at[1] as i32), 16);
    }

    b.sim.clear_mobs_and_holds();
    let starts = in_turn(&town);
    let zombies = spawn_all(&mut b, &starts);
    let ran = run_case("walking_cold_town", &mut b, &zombies, &starts, &Cool::All, false);
    // A box of houses can take more than a tick, so a tick may build and end no turn.
    assert!(ran.ticks.iter().any(|w| w.house_chunks > 0) && ran.ticks.iter().any(|w| w.steps > 0), "turns that build");

    let falling: Vec<Start> = starts.iter().map(|s| s.falling()).collect();
    let ran = run_case("falling_cold_town", &mut b, &zombies, &falling, &Cool::All, false);
    assert!(ran.ticks.iter().all(|w| w.turns == 0), "falls alone");
    assert!(ran.ticks.iter().any(|w| w.falls > 0) && ran.ticks.iter().any(|w| w.house_chunks > 0), "falls that build");

    let starts = in_turn(&natural);
    let ran = run_case("walking_cold_natural", &mut b, &zombies, &starts, &Cool::All, false);
    assert!(ran.ticks.iter().all(|w| w.turns > 0 && w.chunks > 0 && w.steps > 0), "turns that build");

    for (name, starts) in [
        ("walking_warm_natural", &natural_patch),
        ("walking_warm_town", &town_patch),
        ("walking_warm_wood", &wood_patch),
    ] {
        let ran = run_case(name, &mut b, &zombies, starts, &Cool::Nothing, false);
        assert!(
            ran.ticks.iter().all(|w| w.turns > 0 && w.chunks == 0 && w.columns == 0 && w.steps > 0),
            "{name} has warm turns, and builds nothing"
        );
    }

    // The dearest: `cold` turns among the houses first, each with nothing cached, and warm turns for
    // what is left of the cap.
    for (ground, warm_starts) in [("natural", &natural_patch), ("town", &town_patch), ("wood", &wood_patch)] {
        for cold in [1_usize, 3] {
            let starts: Vec<Start> =
                (0..ZOMBIES).map(|i| if i < cold { town[i].start } else { warm_starts[i] }).collect();
            let name = format!("dearest_{ground}_{cold}_cold");
            let ran = run_case(&name, &mut b, &zombies, &starts, &Cool::AllBut(&starts[cold..]), true);
            // Cooled before each tick, a box of houses dearer than the cap never ends its turn here.
            assert!(ran.ticks.iter().any(|w| w.house_chunks > 0), "{name} builds");
        }
    }

    // Falls alone, all in the air over warm ground throughout: what their looks cost a round. Last, as
    // the cap stays off after it.
    for (cap, hundredths) in [("capped", None), ("uncapped", Some(u32::MAX))] {
        if let Some(hundredths) = hundredths {
            b.sim.set_far_cap(hundredths);
        }
        for (ground, warm_starts) in [("natural", &natural_patch), ("town", &town_patch)] {
            let falling: Vec<Start> = warm_starts.iter().map(|s| s.falling()).collect();
            let name = format!("falling_warm_{ground}_{cap}");
            let ran = match hundredths {
                None => run_case(&name, &mut b, &zombies, &falling, &Cool::Nothing, false),
                Some(_) => time_case(&name, &mut b, &zombies, &falling, &Cool::Nothing, false),
            };
            assert!(
                ran.ticks.iter().all(|w| w.turns == 0 && w.chunks == 0 && w.columns == 0 && w.falls > 0),
                "{name} has warm falls alone"
            );
            let all = ran.ticks.iter().all(|w| w.falls == ZOMBIES as u64);
            assert_eq!(all, hundredths.is_some(), "{name}: every body falls a tick without the cap, and only then");
        }
    }
}

/// How far apart two places are, squared.
fn apart(a: (i32, i32), b: (i32, i32)) -> i32 {
    (a.0 - b.0).pow(2) + (a.1 - b.1).pow(2)
}

/// The house with the most houses within [`TOWN_M`] of it, and every house, the nearest to it first:
/// a town, and where hordes stand about it.
fn town(squares: &TestSquares) -> ((i32, i32), Vec<(i32, i32)>) {
    let mut houses = house_places(squares, usize::MAX);
    let town = *houses
        .iter()
        .max_by_key(|&&at| houses.iter().filter(|&&other| apart(at, other) <= TOWN_M * TOWN_M).count())
        .expect("houses about the village");
    houses.sort_by_key(|&house| apart(town, house));
    (town, houses)
}

/// The round with the zombies due as a server has them due: hordes of wanderers over the village and
/// a player who flies across it at the base game's fastest.
fn run_as_served(content: &std::path::Path, kind: u8) {
    /// The base game's `fly_through` speed, metres a second.
    const FASTEST_M_S: f64 = 20.0;
    /// Metres the player flies before turning back.
    const LEG_M: f64 = 320.0;
    const SETTLE_TICKS: u64 = 600;
    let mut b = Bench::new(content, kind, 91);
    let squares = b.sim.squares();
    let (town, houses) = town(&squares);
    println!(
        "far-turns bench [places] as_served: the town is at {} {}, with {} houses within {TOWN_M} m",
        town.0,
        town.1,
        houses.iter().filter(|&&house| apart(town, house) <= TOWN_M * TOWN_M).count()
    );
    hold(&mut b.sim, town, 384);
    let zombies = spawn_hordes(&mut b, houses.iter().copied().cycle().take(4 * ZOMBIES));
    let player = b.sim.spawn_player(town.0, town.1);
    b.sim.seat_player(player);
    let above = b
        .standing([f64::from(town.0), f64::from(town.1)])
        .map_or_else(|| b.sim.mob_state(zombies[0]).position, |state| state.position);
    let above = above.moved([0.0, 6.0, 0.0]).expect("in the world");
    let flight = |tick: u64| {
        #[allow(clippy::cast_precision_loss, reason = "a few thousand ticks")]
        let flown = tick as f64 * FASTEST_M_S / 30.0;
        let along = flown % (2.0 * LEG_M);
        #[allow(clippy::cast_possible_truncation, reason = "within a leg")]
        let east = (if along < LEG_M { along } else { 2.0 * LEG_M - along } - LEG_M / 2.0) as f32;
        above.moved([east, 0.0, 0.0]).expect("in the world")
    };

    let mut ran = Ran { ticks: Vec::with_capacity(TIMED_TICKS as usize), longest_wait: 0, most_sweeps: 0 };
    let mut stages = Stages::of(TIMED_TICKS);
    b.sim.take_most_sweeps();
    let (mut rounds, mut promoted) = (0, 0);
    let mut due = Vec::with_capacity(ZOMBIES);
    for tick in 1..=SETTLE_TICKS + u64::from(TIMED_TICKS) {
        b.sim.place_player(player, flight(tick));
        let (touch, _) = timed(|| b.sim.touch_far());
        let any = b.sim.assign_far_tiers(tick);
        due.clear();
        due.extend(zombies.iter().filter_map(|&z| b.sim.far_waiting(z).map(|waited| (z, waited))));
        let (totals, built) = (b.sim.far_totals(), b.sim.facet_builds());
        let mut round = Duration::ZERO;
        let before = b.sim.far_work();
        if any {
            (round, _) = timed(|| b.sim.serve_far());
        }
        let did = b.sim.far_work().since(before);
        let (now, now_built) = (b.sim.far_totals(), b.sim.facet_builds());
        let mut work = Work {
            turns: now.turns - totals.turns,
            falls: now.falls - totals.falls,
            house_chunks: now_built.1 - built.1,
            chunks: now_built.0 - built.0,
            columns: now_built.2 - built.2,
            steps: 0,
            charged: now.charged - totals.charged,
            round: did,
        };
        let mut longest = 0;
        for &(zombie, waited) in &due {
            if b.sim.far_waiting(zombie).is_none() {
                work.steps += b.sim.way_len(zombie) as u64;
            }
            longest = longest.max(waited);
        }
        let (walk, _) = timed(|| b.sim.walk_far());
        b.sim.advance_far_tick();
        let most = b.sim.take_most_sweeps();
        if tick > SETTLE_TICKS {
            stages.push([touch, round, walk]);
            ran.most_sweeps = ran.most_sweeps.max(most);
            ran.ticks.push(work);
            ran.longest_wait = ran.longest_wait.max(longest);
            rounds += u64::from(any);
            promoted += now.promoted - totals.promoted;
        }
    }
    print_case("as_served", &mut stages, &ran);
    println!("far-turns bench [work] as_served: a round in {rounds} of the ticks, {promoted} zombies given back");
    assert!(ran.ticks.iter().any(|w| w.turns > 0 && w.steps > 0), "turns that walk");
    assert!(ran.ticks.iter().any(|w| w.chunks > 0), "turns that build");
    assert!(promoted > 0, "the player's ground takes zombies back");
}

const BATCH: u32 = 64;
const BATCHES: u32 = 600;

/// A step of a way towards `goal`, or with none a tick of a fall.
#[derive(Clone, Copy)]
struct Step {
    state: ActorState,
    goal: Option<MorkPosition>,
}

impl Step {
    fn take(self, b: &mut Bench) -> ActorState {
        match self.goal {
            Some(goal) => b.sim.way_step(b.kind, &self.state, &goal),
            None => b.sim.fall_step(b.kind, &self.state),
        }
    }

    /// The state this many steps on.
    fn after(mut self, b: &mut Bench, steps: u32) -> Self {
        for _ in 0..steps {
            self.state = self.take(b);
        }
        self
    }
}

/// Prints what the steps of `steps` cost whole, what their gathering costs alone, both with their
/// boxes cached, the sweeps they make, and from the three what a sweep costs: the step less its
/// gathering, over the mean sweeps.
fn price_steps(b: &mut Bench, what: &str, on: &str, steps: &[Step]) {
    let (mut sweeps, mut most) = (0, 0);
    for &step in steps {
        let _ = step.take(b);
        sweeps += b.sim.last_sweeps();
        most = most.max(b.sim.last_sweeps());
    }
    let mean = f64::from(sweeps) / f64::from(u32::try_from(steps.len()).expect("a few steps"));
    let pieces = format!("batches of {BATCH} over {} places, each box cached, on {on}", steps.len());
    let at = |i: u32| steps[i as usize % steps.len()];
    let built = b.sim.facet_builds();
    let whole = print_price(
        what,
        &pieces,
        BATCH,
        batch_times(BATCHES, BATCH, |i| {
            let _ = std::hint::black_box(at(i).take(b));
        }),
    );
    let gathering = print_price(
        &format!("the gathering of {what}"),
        &pieces,
        BATCH,
        batch_times(BATCHES, BATCH, |i| b.sim.gather_only(b.kind, &at(i).state, at(i).goal.as_ref())),
    );
    assert_eq!(b.sim.facet_builds(), built, "{what} on {on}: every box was cached");
    println!(
        "far-turns bench [sweeps] {what}, on {on}: {mean:.2} sweeps a step, {most} at most; a sweep p50 {:.3} us, p99 \
         {:.3} us",
        (whole[0] - gathering[0]) / mean,
        (whole[1] - gathering[1]) / mean,
    );
}

/// Prints a piece's time, of samples each the time of `of` pieces, and returns its 50th and 99th
/// percentiles in microseconds.
fn print_price(what: &str, pieces: &str, of: u32, mut samples: Vec<Duration>) -> [f64; 2] {
    samples.sort_unstable();
    let us = |sample: Duration| sample.as_secs_f64() * 1e6 / f64::from(of);
    let (half, most) = (us(samples[samples.len() / 2]), us(samples[samples.len() * 99 / 100]));
    println!(
        "far-turns bench [price] {what}: p50 {half:.2} us, p99 {most:.2} us, worst {:.2} us; {pieces}",
        us(samples[samples.len() - 1]),
    );
    [half, most]
}

/// What each piece of a turn or a fall costs with its box cached. It judges nothing.
fn run_prices(content: &std::path::Path, kind: u8) {
    let mut b = Bench::new(content, kind, 92);
    b.fill_caches();
    let town = house_places(&b.sim.squares(), 64)
        .into_iter()
        .find_map(|middle| patch(&mut b, middle).map(|starts| (middle, starts)))
        .expect("a patch of town");
    let mut grounds = vec![("natural land", (VILLAGE_M.0 - 96, VILLAGE_M.1 + 192), None)];
    grounds.push(("a wooded hill", WOOD_M, None));
    grounds.push(("a town", town.0, Some(town.1)));
    for (ground, middle, starts) in grounds {
        b.sim.drop_squares();
        hold(&mut b.sim, middle, 64);
        let starts = starts.unwrap_or_else(|| patch(&mut b, middle).expect("a patch"));
        let falling: Vec<Start> = starts.iter().map(|s| s.falling()).collect();
        for start in starts.iter().chain(&falling) {
            b.sim.box_cached(kind, &start.state);
        }
        let pieces = format!("batches of {BATCH} over {ZOMBIES} places in a 24 m square, each box cached, on {ground}");
        let at = |i: u32| starts[i as usize % ZOMBIES];
        let built = b.sim.facet_builds();
        print_price(
            "a box found cached",
            &pieces,
            BATCH,
            batch_times(BATCHES, BATCH, |i| b.sim.box_cached(kind, &at(i).state)),
        );
        let checks = b.sim.standing_checks(kind, &at(0).state, |check| {
            batch_times(BATCHES, BATCH, |i| assert!(check(&at(i).state), "a standing place"))
        });
        print_price("a standing check", &pieces, BATCH, checks);
        assert_eq!(b.sim.facet_builds(), built, "{ground}: every box was cached");
        let from_rest: Vec<Step> = starts.iter().map(|s| Step { state: s.state, goal: Some(s.hunted) }).collect();
        price_steps(&mut b, "a step of a way from rest", ground, &from_rest);
        let under_way: Vec<Step> = from_rest.iter().map(|step| step.after(&mut b, RUN_UP)).collect();
        price_steps(&mut b, "a step of a way under way", ground, &under_way);
        let falls: Vec<Step> =
            falling.iter().map(|s| Step { state: s.state, goal: None }.after(&mut b, RUN_UP)).collect();
        price_steps(&mut b, "a tick of a fall", ground, &falls);
    }
    price_idle(&mut b);
    let empty: Vec<Duration> = (0..TIMED_TICKS).map(|_| timed(|| {}).0).collect();
    print_price("the clock read twice", "nothing between", 1, empty);
}

/// The price of a round that finds nobody due, and of a turn that takes no step.
fn price_idle(b: &mut Bench) {
    b.sim.clear_mobs_and_holds();
    let middle = (VILLAGE_M.0 - 96, VILLAGE_M.1 + 192);
    b.sim.drop_squares();
    hold(&mut b.sim, middle, 64);
    let starts = patch(b, middle).expect("a patch");
    let zombies = spawn_all(b, &starts);
    for &zombie in &zombies {
        b.sim.defer_far(zombie);
    }
    let totals = b.sim.far_totals();
    let rounds = batch_times(BATCHES, 16, |_| b.sim.serve_far());
    let now = b.sim.far_totals();
    assert_eq!((now.turns, now.charged), (totals.turns, totals.charged), "nobody is due");
    print_price("an empty round", "over 512 slots, 504 mobs of the tier, none due", 16, rounds);

    for (&zombie, start) in zombies.iter().zip(&starts) {
        // A quarry where it stands: its turn has nowhere to go.
        b.sim.reset_far(zombie, start.state, b.quarry, start.state.position);
        b.sim.mark_checked(zombie);
        b.sim.box_cached(b.kind, &start.state);
    }
    let built = b.sim.facet_builds();
    let turns = batch_times(BATCHES, BATCH, |i| {
        assert!(b.sim.far_turn(zombies[i as usize % ZOMBIES]), "a turn");
    });
    assert_eq!(b.sim.facet_builds(), built, "every box was cached");
    assert!(zombies.iter().all(|&z| b.sim.way_len(z) == 0), "no turn takes a step");
    print_price(
        "a turn that takes no step",
        "its box cached and its place checked before, on natural land: the box, the heading and the way's bounds",
        BATCH,
        turns,
    );
}

/// The price of a turn whose whole box lies in a square that is not there, and of a round of them.
fn price_cold_squares(content: &std::path::Path, kind: u8) {
    let mut b = Bench::new(content, kind, 94);
    b.fill_caches();
    let ground = b.standing([f64::from(VILLAGE_M.0), f64::from(VILLAGE_M.1 + 200)]).expect("open land");
    // The middle of a square far from all that was warmed.
    let away = |metres: i32| f64::from((metres.div_euclid(1_024) + 100) * 1_024 + 512);
    let height = f64::from(ground.position.chunk[1]) * 8.0 + f64::from(ground.position.offset[1]);
    let corner = [away(VILLAGE_M.0), height, away(VILLAGE_M.1)];
    let zombies: Vec<ActorHandle> = grid((0, 0), 24, 21)
        .map(|(x, z)| {
            let at = [corner[0] + f64::from(x), corner[1], corner[2] + f64::from(z)];
            let position = MorkPosition::at_metres(at).expect("in the world");
            b.sim.spawn_far(kind, ActorState { position, ..ground })
        })
        .collect();
    assert_eq!(zombies.len(), ZOMBIES);
    let built = b.sim.facet_builds();
    // Nothing here settles the table, so the square does not come.
    for &zombie in &zombies {
        assert!(!b.sim.far_turn(zombie), "a turn over a cold square is not taken");
    }
    #[allow(clippy::cast_possible_truncation, reason = "a column of the world")]
    let square = square_of_voxel((corner[0] * 2.0) as i32, (corner[2] * 2.0) as i32);
    assert!(!b.sim.square_there(square), "the square is not there");
    let turns = batch_times(BATCHES, BATCH, |i| {
        assert!(!b.sim.far_turn(zombies[i as usize % ZOMBIES]), "a cold turn");
    });
    print_price("a turn over a cold square", "the whole box of each in a square that is not there", BATCH, turns);

    let mut rounds = Vec::with_capacity(TIMED_TICKS as usize);
    let (mut allocs, mut charged) = (0, Vec::with_capacity(TIMED_TICKS as usize));
    for _ in 0..TIMED_TICKS {
        b.sim.advance_far_tick();
        b.sim.restart_far_round();
        let totals = b.sim.far_totals();
        let (took, allocated) = timed(|| b.sim.serve_far());
        allocs += allocated;
        rounds.push(took);
        let now = b.sim.far_totals();
        assert_eq!(now.turns, totals.turns, "no turn is taken");
        charged.push(now.charged - totals.charged);
    }
    assert_eq!(b.sim.facet_builds(), built, "nothing is built");
    assert_eq!(allocs, 0, "cold rounds allocate nothing");
    let pieces = format!("{} of {ZOMBIES} due are turned to and charged {} a tick", charged[0], charged[0]);
    print_price("a round with every square cold", &pieces, 1, rounds);
}

/// The price of the steps that repeat their sweeps, on ground built for them of whole voxels, and
/// along a wall on the wooded hill.
fn price_hard_steps(content: &std::path::Path, kind: u8) {
    let mut b = Bench::new(content, kind, 95);
    b.fill_caches();
    let middle = (VILLAGE_M.0 - 96, VILLAGE_M.1 + 192);
    let ground = b.standing([f64::from(middle.0), f64::from(middle.1)]).expect("open land");
    let [x, y, z] = ground.position.voxel();
    // A floor 8 m over the ground, two walls that meet on it and a ledge of one voxel.
    let floor = y + 16;
    for dz in -12..=12 {
        for dx in -12..=12 {
            b.sim.set_rock([x + dx, floor, z + dz]);
        }
    }
    for dy in 1..=4 {
        for d in -12..=6 {
            b.sim.set_rock([x + 6, floor + dy, z + d]);
            b.sim.set_rock([x + d, floor + dy, z + 6]);
        }
    }
    for dx in -12..=-6 {
        for dz in -12..=5 {
            b.sim.set_rock([x + dx, floor + 1, z + dz]);
        }
    }
    let on_floor = |dx: i32, dz: i32| {
        let centre = MorkPosition::of_voxel_centre([x + dx, floor + 1, z + dz]);
        ActorState { position: centre.moved([0.0, -VOXEL_METRES / 2.0, 0.0]).expect("in the world"), ..ground }
    };
    let toward = |state: ActorState, [dx, dz]: [f32; 2]| Step {
        state,
        goal: Some(state.position.moved([dx, 0.0, dz]).expect("in the world")),
    };

    // Into the corner: the first step that meets it is the dearest on the way in, and the last is
    // pressed into it as every step after is.
    let way_in = walk_to(&mut b, toward(on_floor(3, 2), [10.0, 10.0]), 90);
    let against = dearest(&way_in);
    let pressed = way_in[way_in.len() - 1].0;
    let stopped = pressed.after(&mut b, 1);
    assert!(pressed.state.position.to(&stopped.state.position).iter().all(|d| d.abs() < 0.01), "pressed stays");
    price_steps(&mut b, "a step against a corner", "a built floor", &[against]);
    price_steps(&mut b, "a step pressed into a corner", "a built floor", &[pressed]);

    let way_up = walk_to(&mut b, toward(on_floor(-3, -3), [-10.0, 0.0]), 45);
    let top = way_up[way_up.len() - 1].0.state.position;
    assert!(on_floor(-3, -3).position.to(&top)[1] > VOXEL_METRES / 2.0, "climbs the ledge");
    price_steps(&mut b, "a step climbing a ledge", "a built floor", &[dearest(&way_up)]);

    // Falling beside the walls, the box in edited chunks.
    let mut above = on_floor(4, 4);
    above.position = above.position.moved([0.0, DROP_M, 0.0]).expect("in the world");
    above.grounded = false;
    let fall = Step { state: above, goal: None }.after(&mut b, RUN_UP);
    price_steps(&mut b, "a tick of a fall beside edited chunks", "a built floor", &[fall]);

    let slide = wall_on_a_slope(&mut b);
    price_steps(&mut b, "a step sliding along a wall", "a slope of the wooded hill", &[slide]);
}

/// The steps of a walk of `ticks` from `start`, each with the sweeps it made.
fn walk_to(b: &mut Bench, mut step: Step, ticks: u32) -> Vec<(Step, u32)> {
    (0..ticks)
        .map(|_| {
            let next = step.take(b);
            let taken = (step, b.sim.last_sweeps());
            step.state = next;
            taken
        })
        .collect()
}

fn dearest(steps: &[(Step, u32)]) -> Step {
    steps.iter().max_by_key(|&&(_, sweeps)| sweeps).expect("a step").0
}

/// Builds a wall uphill from a standing place of the wooded hill, and returns the dearest step of a
/// walk that slides up along it.
fn wall_on_a_slope(b: &mut Bench) -> Step {
    for (ax, az) in grid((-8, -8), 17, 17) {
        for [ex, ez] in WAYS {
            let at = [f64::from(WOOD_M.0 + 5 * ax), f64::from(WOOD_M.1 + 5 * az)];
            let higher = [at[0] + 4.0 * f64::from(ex), at[1] + 4.0 * f64::from(ez)];
            let (Some(start), Some(uphill)) = (b.standing(at), b.standing(higher)) else { continue };
            if start.position.to(&uphill.position)[1] < 0.5 {
                continue;
            }
            // The wall stands 1 m to the side of the way up.
            let (side_x, side_z) = (-ez, ex);
            let [x, y, z] = start.position.voxel();
            #[allow(clippy::cast_possible_truncation, reason = "each is -1, 0 or 1")]
            let [up, side] = [[ex as i32, ez as i32], [side_x as i32, side_z as i32]];
            for along in -4..=16 {
                for dy in -4..=12 {
                    b.sim.set_rock([x + up[0] * along + side[0] * 2, y + dy, z + up[1] * along + side[1] * 2]);
                }
            }
            let goal = [10.0 * (ex + side_x), 0.0, 10.0 * (ez + side_z)];
            let goal = Some(start.position.moved(goal).expect("in the world"));
            let way = walk_to(b, Step { state: start, goal }, 120);
            // The steps that held to the wall and went on up along it.
            let sliding: Vec<(Step, u32)> = way
                .windows(2)
                .filter(|pair| {
                    let [dx, dy, dz] = pair[0].0.state.position.to(&pair[1].0.state.position);
                    let beside = (dx * side_x + dz * side_z).abs();
                    beside < 0.002 && dx * ex + dz * ez > 0.01 && dy > 0.002 && pair[0].0.state.grounded
                })
                .map(|pair| pair[0])
                .collect();
            if sliding.len() >= 20 {
                return dearest(&sliding);
            }
        }
    }
    panic!("a slope of the wooded hill to slide up along");
}

/// The dearest steps there can be: ground so steep and narrow that a tick runs to the sweeps the
/// step is held to, on the patterns of `cap_tests.rs`, which no world of the game has.
fn price_capped_steps(base: &MorkHabitus) {
    let at = |metres: [f64; 3]| MorkPosition::at_metres(metres).expect("in the world");
    let mut cells = facets::Cells::new(Limit::FIFTY_DEGREES);
    let narrow = MorkHabitus { radius: 0.25, height: 3.25 - 0.0015, terminal_speed: 30.0, ..*base };

    // The gully: floor `y = x + |z - 2|` m under a roof `y = x + 4` m.
    let mut gully = Store::new(24);
    for cx in 0..2 {
        for cy in cx - 1..=cx + 2 {
            for cz in -1..=1 {
                let chunk = ChunkPos::new(cx, cy, cz);
                gully.insert(
                    chunk,
                    chunk_of(chunk, |node| {
                        let [x, y, z] = node.map(|c| f64::from(c) * 4.0);
                        depth((x + (z - 4.0).abs() - y).max(y - (x + 8.0)))
                    }),
                );
            }
        }
    }
    let fast = MorkHabitus { walk_speed: 9.0, ground_acceleration: 1e5, ..narrow };
    let start = ActorState {
        position: at([1.0, 1.500_01, 2.0]),
        velocity: [fast.walk_speed, 0.0, 0.0],
        grounded: true,
        ..ActorState::default()
    };
    let input = MoveInput { forward: FULL_INPUT, yaw: 16_384, ..MoveInput::neutral() };
    price_capped(
        &mut cells,
        "a walk up a narrow gully at 9 m/s",
        &Reach::of(&fast, 30, Limit::FIFTY_DEGREES),
        &start,
        input,
        &gully,
    );

    // The slot: two walls of 89.96 degrees that a body falls between.
    let mut slot = Store::new(3 * 5 * 3);
    for cx in -1..2 {
        for cy in -2..3 {
            for cz in -1..2 {
                let chunk = ChunkPos::new(cx, cy, cz);
                slot.insert(
                    chunk,
                    chunk_of(chunk, |node| {
                        let [x, y, z] = node.map(|c| f64::from(c) * 4.0);
                        depth((1000.0 * ((x - z).abs() - 1.25) - (x + z) - y) / 64.0)
                    }),
                );
            }
        }
    }
    let body = MorkHabitus { radius: 5.0 / 16.0, height: 1.0, terminal_speed: 30.0, ..*base };
    let reach = Reach::of(&body, 30, Limit::FIFTY_DEGREES);
    let mut state = ActorState { position: at([-0.9375, 1.875, -0.9375]), grounded: false, ..ActorState::default() };
    let mut dearest = (state, 0);
    for _ in 0..40 {
        let next = facets::step(&mut cells, &reach, &state, MoveInput::neutral(), &slot, &mut ());
        if cells.sweeps() > dearest.1 {
            dearest = (state, cells.sweeps());
        }
        state = next;
    }
    price_capped(&mut cells, "a fall down a steep slot", &reach, &dearest.0, MoveInput::neutral(), &slot);
}

/// A depth in voxels as a chunk keeps one.
fn depth(voxels: f64) -> i16 {
    #[allow(clippy::cast_possible_truncation, reason = "clamped to an i16")]
    let kept = (voxels * 256.0).floor().clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16;
    kept
}

fn price_capped(
    cells: &mut facets::Cells,
    what: &str,
    reach: &Reach,
    state: &ActorState,
    input: MoveInput,
    ground: &Store,
) {
    let _ = facets::step(cells, reach, state, input, ground, &mut ());
    let sweeps = cells.sweeps();
    let pieces = format!("batches of {BATCH} of the one step, made ground with no sim about it");
    let whole = print_price(
        what,
        &pieces,
        BATCH,
        batch_times(BATCHES, BATCH, |_| {
            let _ = std::hint::black_box(facets::step(cells, reach, state, input, ground, &mut ()));
        }),
    );
    let gathering = print_price(
        &format!("the gathering of {what}"),
        &pieces,
        BATCH,
        batch_times(BATCHES, BATCH, |_| assert!(facets::gather_step(cells, reach, state, input, ground))),
    );
    println!(
        "far-turns bench [sweeps] {what}: {sweeps} sweeps a step; a sweep p50 {:.3} us, p99 {:.3} us",
        (whole[0] - gathering[0]) / f64::from(sweeps),
        (whole[1] - gathering[1]) / f64::from(sweeps),
    );
    assert!(sweeps >= 300, "{what} comes near the cap: {sweeps} sweeps");
}

#[test]
#[ignore = "a measurement, run by name through scripts/world.sh"]
fn bench() {
    if let Some(path) = rows_file() {
        std::fs::write(path, format!("{ROWS_HEADER}\n")).expect("begins the rows' file");
    }
    let content = mork_test_support::content::compiled("new-ground");
    let shared = SharedContent::load(&content).expect("new-ground shared content loads");
    let herd_table = shared.actors().herd_table();
    let kind = (0..=u8::MAX).find(|&k| herd_table.of(k).is_some()).expect("new-ground has a herding kind");
    run_judged(&content, kind);
    run_marches(&content, kind);
    run_as_served(&content, kind);
    run_against_no_cap(&content, kind, "town");
    // The same where most houses have the loft, whose roof is of slants. No set places a post or a panel yet.
    run_against_no_cap(&mork_test_support::content::compiled("trial-slate-house"), kind, "slate_town");
    run_prices(&content, kind);
    price_cold_squares(&content, kind);
    price_hard_steps(&content, kind);
    let habitus_table = shared.actors().habitus_table();
    price_capped_steps(habitus_table.of(kind).expect("the kind's body"));
}
