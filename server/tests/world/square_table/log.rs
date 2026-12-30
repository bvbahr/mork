//! What the bench reads of a pass: the recorded ticks between the edges of its spans, the figures of each
//! span, and the six verdicts.

use std::time::{Duration, Instant};

use mork_core::protocol::Refusal;
use mork_core::replica::MORK_SQUARE_CHUNKS;
use mork_server::stages::{TakenSquare, TickStages};
use mork_server::stats::ServerStats;
use mork_test_support::wall::percentile;

use super::clients::{ASKER, Answered};
use super::{Corner, PLAYERS, PREFIX, support};

// The design's limits.
const DONE_WITHIN: Duration = Duration::from_millis(200);
const TOOK_AT_MOST: Duration = Duration::from_millis(67);
/// Ticks from a square's hand-out to the tick it is due.
pub(super) const DUE_AFTER: u64 = 6;
/// Ticks from one hand-out to the next while a square waits.
const EVERY: u64 = 2;
/// Ticks after the eight ask to join within which their squares are there, and they are let in.
pub(super) const JOINED_WITHIN: u64 = 70;

/// The kernel's `USER_HZ`, which Linux fixes at a hundred on every architecture.
const USER_HZ: f64 = 100.0;

/// The names the CPU of this process's threads is added up under, by the start of each thread's name.
const GROUPS: [(&str, &str); 8] = [
    ("sim", mork_server::threads::SIM),
    ("generation", mork_server::threads::GENERATION),
    ("squares", mork_server::threads::SQUARES),
    ("network", mork_server::threads::NETWORK),
    ("saving", mork_server::threads::WRITER),
    ("clients", "bench-clients"),
    ("asker", "bench-asker"),
    ("rest", ""),
];

/// The ticks of CPU in a `stat` line of `/proc`: what follows the name is split at blanks, of which
/// the twelfth and thirteenth are the time in user and kernel.
fn stat_ticks(stat: &str) -> Option<u64> {
    let mut fields = stat.rsplit_once(')')?.1.split_whitespace().skip(11);
    Some(fields.next()?.parse::<u64>().ok()? + fields.next()?.parse::<u64>().ok()?)
}

/// What the machine and this process's threads had used at one moment.
pub(super) struct Usage {
    at: Instant,
    groups: [u64; GROUPS.len()],
    process: u64,
    host: u64,
}

impl Usage {
    pub(super) fn now() -> Self {
        let mut groups = [0; GROUPS.len()];
        for task in std::fs::read_dir("/proc/self/task").expect("Linux lists the threads").flatten() {
            let Ok(stat) = std::fs::read_to_string(task.path().join("stat")) else { continue };
            let Some(name) = stat.split_once('(').and_then(|(_, rest)| rest.rsplit_once(')')) else { continue };
            let group = GROUPS.iter().position(|(_, start)| name.0.starts_with(start)).expect("the rest");
            groups[group] += stat_ticks(&stat).unwrap_or(0);
        }
        let process = stat_ticks(&std::fs::read_to_string("/proc/self/stat").expect("Linux")).expect("a stat line");
        let host = std::fs::read_to_string("/proc/stat").expect("Linux");
        let fields: Vec<u64> =
            host.lines().next().expect("the total").split_whitespace().skip(1).filter_map(|f| f.parse().ok()).collect();
        // user, nice, system, irq, softirq and steal: all but idle and waiting for the disk.
        let host = [0, 1, 2, 5, 6, 7].iter().filter_map(|&at| fields.get(at)).sum();
        Self { at: Instant::now(), groups, process, host } // wall: measure
    }

    /// The cores each thread group took since `then`, and those other processes took.
    pub(super) fn since(&self, then: &Self) -> ([f64; GROUPS.len()], f64) {
        let ticks = (self.at - then.at).as_secs_f64().max(0.001) * USER_HZ;
        #[allow(clippy::cast_precision_loss)] // ticks of a few minutes
        let cores = |used: u64| used as f64 / ticks;
        // A thread that ended takes what it had used with it.
        let groups = std::array::from_fn(|n| cores(self.groups[n].saturating_sub(then.groups[n])));
        let others = (self.host - then.host).saturating_sub(self.process - then.process);
        (groups, cores(others))
    }
}

/// What was read as a tick ended, at one edge of a span.
pub(super) struct Edge {
    /// The server's tick by the same stats: those it ran and those it skipped.
    pub(super) tick: u64,
    pub(super) stats: ServerStats,
    pub(super) usage: Usage,
    /// The answers each client had had.
    pub(super) answers: [u64; PLAYERS],
}

/// What a pass recorded.
pub(super) struct Pass {
    /// The recorded ticks, to the last edge.
    pub(super) ticks: Vec<TickStages>,
    /// At the start, as the eight ask to join, as they fly off and at the end.
    pub(super) edges: [Edge; 4],
    /// The tick the eight ask to join on.
    pub(super) asked: u64,
    /// The tick each was let in on.
    pub(super) welcomes: Vec<u64>,
    /// The first tick seen with no square waiting after the joins: the last hand-out that counts.
    pub(super) end: u64,
    /// Each client's answers, and where it was tick by tick.
    pub(super) answered: [Vec<Answered>; PLAYERS],
    pub(super) tracks: [Vec<(u64, [i32; 2])>; PLAYERS],
}

/// A square's life in the log: the tick it was handed out on, and the tick it was taken in on with what was
/// taken in.
pub(super) struct Life {
    pub(super) square: [i64; 2],
    pub(super) handed: u64,
    pub(super) taken: Option<(u64, TakenSquare)>,
}

pub(super) fn lives(ticks: &[TickStages]) -> Vec<Life> {
    let mut all: Vec<Life> = Vec::new();
    for tick in ticks {
        for taken in tick.squares.taken.iter().flatten() {
            if let Some(life) = all.iter_mut().rev().find(|life| life.square == taken.square && life.taken.is_none()) {
                life.taken = Some((tick.tick, *taken));
            }
        }
        if let Some(square) = tick.squares.handed {
            all.push(Life { square, handed: tick.tick, taken: None });
        }
    }
    all
}

/// What `pass` recorded of the squares wanted as of `tick`, and of those waiting.
pub(super) fn wanted(pass: &Pass, tick: u64) -> (u32, u32) {
    let at = pass.ticks.iter().rfind(|stages| stages.tick <= tick).expect("the tick ran");
    (at.squares.wanted, at.squares.waiting)
}

fn ms(of: Duration) -> f64 {
    of.as_secs_f64() * 1000.0
}

/// The most ticks that ran from one hand-out to the next while a square waited, and the tick it
/// ran to.
fn longest_gap(ticks: &[&TickStages]) -> (u64, u64) {
    let (mut run, mut longest) = (0, (0, 0));
    let mut waited = false;
    for tick in ticks {
        run += 1;
        if waited && run > longest.0 {
            longest = (run, tick.tick);
        }
        waited = tick.squares.waiting > 0;
        if tick.squares.handed.is_some() || !waited {
            run = 0;
        }
    }
    longest
}

/// What a span showed of its load.
pub(super) struct Load {
    /// How far the mobs walked, in mm.
    pub(super) walked: u64,
    /// The chunks sent to be generated, and those the server may send in the span's ticks.
    pub(super) sent: u64,
    pub(super) may_send: u64,
}

/// The figures of span `n`: of the ticks after its first edge through its last, and the differences between
/// the two edges, which were read as those ticks ended.
pub(super) fn span(pass: &Pass, n: usize, name: &str, clients: u64) -> Load {
    let [start, end] = [&pass.edges[n], &pass.edges[n + 1]];
    let (after, through) = (start.tick, end.tick);
    let ticks: Vec<&TickStages> = pass.ticks.iter().filter(|t| t.tick > after && t.tick <= through).collect();
    let handed = ticks.iter().filter(|t| t.squares.handed.is_some()).count();
    let taken: Vec<_> = ticks.iter().flat_map(|t| t.squares.taken.iter().flatten()).collect();
    let (gap, _) = longest_gap(&ticks);
    let spread = |of: Vec<Duration>| {
        let mut of = of;
        of.sort_unstable();
        if of.is_empty() {
            return "none".into();
        }
        format!("{:.1}/{:.1} ms p99/longest", ms(percentile(&of, 0.99)), ms(percentile(&of, 1.0)))
    };
    let mut cpu: Vec<Duration> = ticks.iter().map(|t| t.busy_cpu).collect();
    cpu.sort_unstable();
    let (groups, others) = end.usage.since(&start.usage);
    let groups = GROUPS.iter().zip(groups).map(|((name, _), cores)| format!("{name} {cores:.2}")).collect::<Vec<_>>();
    let (was, is) = (&start.stats, &end.stats);
    println!(
        "{PREFIX}: {name}: ticks {} to {through}, {} ran and {} skipped; tick CPU p50 {:.2} ms, p99 {:.2} ms, \
         worst {:.2} ms; loads that came late {}; the squares' thread's longest wait for a reader so far {:.3} ms",
        after + 1,
        ticks.len(),
        is.missed_ticks - was.missed_ticks, // wall: count
        ms(percentile(&cpu, 0.5)),
        ms(percentile(&cpu, 0.99)),
        ms(percentile(&cpu, 1.0)),
        is.load_overruns - was.load_overruns, // wall: count
        ms(is.square_reader_wait_longest),    // wall: measure
    );
    println!(
        "{PREFIX}: {name}: squares handed out {handed}, taken in {}, longest gap between hand-outs while any waited \
         {gap} ticks; done after {}; its worker alone {}; the sim waited for {}, its longest wait so far {:.1} ms; \
         waiting at the end {}; a player's longest wait so far {} ticks",
        taken.len(),
        spread(taken.iter().map(|t| t.done_after).collect()),
        spread(taken.iter().map(|t| t.took).collect()),
        taken.iter().filter(|t| t.waited).count(),
        ms(is.square_overrun_longest), // wall: measure
        ticks.last().map_or(0, |t| t.squares.waiting),
        is.square_player_wait_longest,
    );
    let sum = |of: fn(&TickStages) -> u32| ticks.iter().map(|t| u64::from(of(t))).sum::<u64>();
    let many = ticks.len() as u64;
    let content = support::server_content();
    let answers = |edge: &super::log::Edge| edge.answers.iter().sum::<u64>();
    let (sent, may_send) = (sum(|t| t.chunks_sent), many * u64::from(content.world.chunk_loads_per_tick));
    println!(
        "{PREFIX}: {name}: answers started {} of {} the clients could be given (at most {} out each, {} a tick); \
         answers the clients had {}; chunks sent to be generated {} of {}; far reads {} voxels in {many} ticks; \
         mobs read one tick in 15; made {} unwanted {} there {}; faults so far {}",
        sum(|t| t.answers_started),
        many * u64::from(content.world.answers_per_tick).min(clients * u64::from(content.capacity.answers_in_flight)),
        content.capacity.answers_in_flight,
        content.world.answers_per_tick,
        answers(end) - answers(start),
        sent,
        may_send,
        is.reduced_reads - was.reduced_reads,
        is.squares_made - was.squares_made,
        is.squares_unwanted - was.squares_unwanted,
        is.squares_there,
        is.square_faults,
    );
    let walked = is.reduced_walked_mm - was.reduced_walked_mm;
    println!(
        "{PREFIX}: {name}: players stood {} steps for want of the chunks round them; mobs turned {} times and \
         walked {walked} mm; CPU in cores: {}; other processes {others:.2}",
        is.steps_stalled - was.steps_stalled,
        is.reduced_turns - was.reduced_turns,
        groups.join(", ")
    );
    Load { walked, sent, may_send }
}

/// Whether the square was not taken in on `due`, the first tick at D+K or later, or the sim waited for it then.
fn came_late(life: &Life, due: Option<u64>) -> bool {
    life.taken.is_none_or(|(at, taken)| taken.waited || Some(at) != due)
}

/// Whose square it is: the client at whose corner it lies, or the one nearest to it when it was handed out, within
/// a square's side of its middle; `None` where it is no client's, as a mob's.
fn owner(pass: &Pass, corners: &[Corner], life: &Life) -> Option<usize> {
    if let Some(n) = corners[..PLAYERS].iter().position(|corner| corner.squares().contains(&life.square)) {
        return Some(n);
    }
    let side = i64::from(MORK_SQUARE_CHUNKS);
    let middle = life.square.map(|along| along * side + side / 2);
    (0..PLAYERS)
        .filter_map(|n| {
            let (_, [x, z]) = pass.tracks[n].iter().rfind(|(tick, _)| *tick <= life.handed)?;
            let away = (i64::from(*x) - middle[0]).abs().max((i64::from(*z) - middle[1]).abs());
            (away <= side).then_some((away, n))
        })
        .min()
        .map(|(_, n)| n)
}

/// The squares of `lives` handed out after tick `after` through `through`, and by `end`, the last hand-out that
/// counts.
fn counted_in(lives: &[Life], after: u64, through: u64, end: u64) -> impl Iterator<Item = &Life> {
    lives.iter().filter(move |life| life.handed > after && life.handed <= through.min(end))
}

/// The share of the span between two edges that the threads of the group `name` were on a core, in percent.
fn on_a_core(then: &Usage, now: &Usage, name: &str) -> f64 {
    let (groups, _) = now.since(then);
    let at = GROUPS.iter().position(|(group, _)| *group == name).expect("a group");
    100.0 * groups[at]
}

/// Prints, of span `n`, what the asker had and what the other seven had, and how busy their threads were.
pub(super) fn by_asker(pass: &Pass, n: usize, name: &str, corners: &[Corner]) {
    let (after, through) = (pass.edges[n].tick, pass.edges[n + 1].tick);
    let in_span = |tick: u64| tick > after && tick <= through;
    let due = |handed: u64| pass.ticks.iter().find(|t| t.tick >= handed + DUE_AFTER).map(|t| t.tick);
    let lives = lives(&pass.ticks);
    let [then, now] = [n, n + 1].map(|edge| &pass.edges[edge].usage);
    println!(
        "{PREFIX}: {name}: the seven's thread was on a core {:.0} % of the span, the asker's {:.0} %",
        on_a_core(then, now, "clients"),
        on_a_core(then, now, "asker"),
    );
    for (who, asker) in [("the asker", true), ("the other seven", false)] {
        let theirs = |client: usize| (client == ASKER) == asker;
        let squares: Vec<&Life> = counted_in(&lives, after, through, pass.end)
            .filter(|life| owner(pass, corners, life).is_some_and(theirs))
            .collect();
        let late = squares.iter().filter(|life| came_late(life, due(life.handed))).count();
        let answers: Vec<&Answered> = (0..PLAYERS)
            .filter(|&client| theirs(client))
            .flat_map(|client| pass.answered[client].iter().filter(|answer| in_span(answer.tick)))
            .collect();
        let refused = |why| answers.iter().filter(|answer| answer.refused == Some(why)).count();
        let given =
            |column| answers.iter().filter(|answer| answer.refused.is_none() && answer.column == column).count();
        let mut waits: Vec<Duration> = answers.iter().filter_map(|answer| answer.waited).collect();
        waits.sort_unstable();
        let waited = if waits.is_empty() {
            "not timed".into()
        } else {
            format!("p50 {:.1} ms, p99 {:.1} ms", ms(percentile(&waits, 0.5)), ms(percentile(&waits, 0.99)))
        };
        println!(
            "{PREFIX}: {name}: {who}: squares late {late} of {}; answers {}, waited for {waited}; chunks given {}, \
             columns given {}; wants refused as too far {}, for following too many {}, as out of the world {}",
            squares.len(),
            answers.len(),
            given(false),
            given(true),
            refused(Refusal::FarFromPlayer),
            refused(Refusal::TooManyFollowed),
            refused(Refusal::OutOfWorld),
        );
    }
}

/// Prints whether each of the six limits held, and returns whether all did.
pub(super) fn verdicts(number: usize, pass: &Pass, lives: &[Life], corners: &[Corner]) -> bool {
    let ticks: Vec<&TickStages> = pass.ticks.iter().collect();
    // Every square handed out by the end, the arrived and the not.
    let counted: Vec<&Life> = lives.iter().filter(|life| life.handed <= pass.end).collect();
    let taken = || counted.iter().filter_map(|&life| life.taken.map(|(_, taken)| (life, taken)));
    let mut all = true;
    let mut say = |limit: usize, what: &str, held: bool, figure: String| {
        all &= held;
        let held = if held { "held" } else { "NOT held" };
        println!("{PREFIX}: pass {number}: limit {limit}, {what}: {held}: {figure}");
    };
    for (limit, what, most, alone) in [
        (1, "done within 200 ms of its hand-out", DONE_WITHIN, false),
        (2, "no square takes its worker more than 67 ms", TOOK_AT_MOST, true),
    ] {
        let figure = |taken: TakenSquare| if alone { taken.took } else { taken.done_after };
        let Some((life, worst)) = taken().max_by_key(|&(_, taken)| figure(taken)) else {
            say(limit, what, false, "no square was taken in".into());
            continue;
        };
        let over = taken().filter(|&(_, taken)| figure(taken) > most).count();
        let [x, z] = life.square;
        say(
            limit,
            what,
            over == 0,
            format!("{over} over; the longest {:.1} ms, square ({x}, {z}) of tick {}", ms(figure(worst)), life.handed),
        );
    }
    let due = |handed: u64| ticks.iter().find(|t| t.tick >= handed + DUE_AFTER).map(|t| t.tick);
    let late: Vec<&&Life> = counted.iter().filter(|life| came_late(life, due(life.handed))).collect();
    let first = late.first().map_or_else(String::new, |life| {
        let [x, z] = life.square;
        let taken = life.taken.map_or_else(
            || "never taken in".into(),
            |(at, taken)| format!("taken on tick {at}{}", if taken.waited { " after a wait" } else { "" }),
        );
        format!("; the first: square ({x}, {z}) of tick {}, {taken}", life.handed)
    });
    say(
        3,
        "there on the first tick at D+K or later, with no wait",
        late.is_empty(),
        format!("{} of {} late{first}", late.len(), counted.len()),
    );
    let (gap, at) = longest_gap(&ticks);
    say(
        4,
        "a hand-out every second tick while squares wait",
        gap <= EVERY,
        format!("the longest gap {gap} ticks, to tick {at}"),
    );
    // A skip after the last tick recorded leaves no gap between two, and the server counts it all the same.
    let gaps: u64 = ticks.windows(2).map(|two| two[1].tick.saturating_sub(two[0].tick + 1)).sum();
    let by_count = pass.edges[3].stats.missed_ticks - pass.edges[0].stats.missed_ticks; // wall: count
    say(
        5,
        "no tick skipped",
        gaps == 0 && by_count == 0,
        format!("{gaps} skipped between recorded ticks, {by_count} by the server's count"),
    );
    let asked: Vec<[i64; 2]> = corners[..PLAYERS].iter().flat_map(|corner| corner.squares()).collect();
    // A square let go of before its hand-out, or as it was taken in, was never there; asked for again it
    // counts by its later arrival.
    let of = |square: [i64; 2]| lives.iter().filter(move |life| life.square == square).filter_map(|life| life.taken);
    let there = |square: &[i64; 2]| of(*square).find(|(_, taken)| taken.wanted).map(|(at, _)| at);
    let let_go = asked.iter().filter(|square| of(**square).any(|(_, taken)| !taken.wanted)).count();
    let late: Vec<&[i64; 2]> =
        asked.iter().filter(|square| there(square).is_none_or(|at| at > pass.asked + JOINED_WITHIN)).collect();
    let last = asked.iter().max_by_key(|square| there(square).unwrap_or(u64::MAX)).expect("the players' squares");
    let after =
        there(last).map_or_else(|| "never there".into(), |at| format!("{} ticks after they asked", at - pass.asked));
    let [x, z] = *last;
    let let_in = pass.welcomes.iter().max().expect("eight") - pass.asked;
    say(
        6,
        "the eight's squares there, and they let in, within 70 ticks of asking",
        late.is_empty() && let_in <= JOINED_WITHIN,
        format!(
            "{} of {} late, {let_go} let go of as they were made; the last {after}, square ({x}, {z}); the last let in {let_in} ticks after",
            late.len(),
            asked.len()
        ),
    );
    all
}

#[test]
fn a_square_handed_out_after_the_last_that_counts_is_no_clients_square_of_the_span() {
    let life = |handed| Life { square: [0, 0], handed, taken: None };
    let lives = [life(10), life(11), life(20), life(21)];
    let counted: Vec<u64> = counted_in(&lives, 10, 30, 20).map(|life| life.handed).collect();
    assert_eq!(counted, [11, 20]);
    assert_eq!(counted_in(&lives, 10, 20, 30).count(), 2, "and none past the span's own end");
}
