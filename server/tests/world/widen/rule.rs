//! What a recording of a fight says, and the rule slice/widen set before any figure of it: where each zombie should
//! have been shown, what each of the nine lines would have shown in its place, the share misplaced, whether a window
//! counts, which line passes, and the answer for held items. Plain functions of what was recorded, with no server.

use std::collections::{BTreeMap, BTreeSet};

use mork_core::actors::position::MorkPosition;
use mork_core::protocol::ActorWire;
use mork_server::{Held, TappedActor};

/// A zombie shown farther than this from its place, level, is misplaced: its own radius.
const RADIUS_M: f32 = 0.35;
/// As is one shown more than this too high or low: its step.
const STEP_M: f32 = 0.6;
/// A player's reach: a zombie that hunts a player and is within it, level, is that player's close pursuer.
const REACH_M: f32 = 5.0;
/// A zombie's sight, within which the other zombies are judged.
const SIGHT_M: f32 = 12.0;
/// A word this old or older is shown apart.
const STALE_TICKS: u64 = 14;
/// A turn, stop or start compares the mean velocity over this many ticks before a tick with that over as many after.
const EVENT_SPAN_TICKS: usize = 8;
/// Half a second: no event is counted again within it, and the largest distance after one is taken over it.
const EVENT_HOLD_TICKS: u64 = 15;
const TURN_DEGREES: f32 = 45.0;
const TURN_SPEED_M_S: f32 = 1.0;
const MOVING_SPEED_M_S: f32 = 1.5;
const STANDING_SPEED_M_S: f32 = 0.3;
/// A replay of today's may give a share this far from what the client showed, as one part in this many: 0.1
/// percentage points.
const REPLAY_WITHIN_ONE_IN: u128 = 1000;
/// The least of the zombies that hunt someone, and of each player's close pursuers, on average over the frames.
const LEAST_HUNTING: u64 = 40;
const LEAST_CLOSE: u64 = 4;
const LEAST_EVENTS: u64 = 100;
/// At most one frame in this many may be left out.
const LEFT_OUT_ONE_IN: u64 = 100;
/// An item is shown from the key where the switch takes longer than this at the 95th percentile.
const ITEM_LIMIT_MS: f64 = 100.0;
const LEAST_SWITCHES: usize = 150;

/// What the server held after one tick.
#[derive(Default)]
pub struct Moment {
    pub actors: BTreeMap<u16, TappedActor>,
    /// By the viewer's actor, then the actor held.
    pub holds: BTreeMap<(u16, u16), Held>,
}

pub type Truth = BTreeMap<u64, Moment>;

/// What one frame of a client took, did and showed.
#[derive(Clone, Default)]
pub struct Frame {
    /// Whether it lies in the measured part of the recording.
    pub measured: bool,
    /// Seconds its advance of the actors was given.
    pub dt: f32,
    /// The tick stamped on the newest input sent.
    pub stamp: Option<u64>,
    /// Whether the own body is shown by the server's word instead of the prediction.
    pub by_server: bool,
    /// The newest tick heard.
    pub newest: u64,
    /// The words the client took this frame, each with its tick.
    pub words: Vec<(u64, ActorWire)>,
    /// The actors it let go of.
    pub gone: Vec<u16>,
    /// Where it showed each other actor it drew.
    pub shown: Vec<(u16, MorkPosition)>,
}

#[derive(Default)]
pub struct Recording {
    /// The id of the client's own actor.
    pub viewer: u16,
    pub frames: Vec<Frame>,
}

/// The actors a client holds, by which each frame's words and retirements are told. `B` names the body the client
/// draws an actor with.
pub struct Heard<B> {
    /// By id: the incarnation, kind and tick of the word held, and the body drawn.
    held: BTreeMap<u16, (u8, u8, u64, Option<B>)>,
}

impl<B> Default for Heard<B> {
    fn default() -> Self {
        Self { held: BTreeMap::new() }
    }
}

impl<B: Copy + PartialEq> Heard<B> {
    /// Takes into `frame` the told set as a pump left it: of each other actor, the tick of its word, the word and
    /// the body. A client may let an actor go and hear it again within one pump, which shows only in its body being
    /// another: the frame then says it went, and takes its word anew.
    pub fn take(&mut self, frame: &mut Frame, told: impl Iterator<Item = (u64, ActorWire, Option<B>)>) {
        let mut named = BTreeSet::new();
        for (tick, wire, body) in told {
            named.insert(wire.id);
            let held = self.held.get(&wire.id);
            let replaced = held.is_some_and(|&(.., held)| held != body);
            if replaced {
                frame.gone.push(wire.id);
            }
            let newer = replaced
                || held.is_none_or(|&(incarnation, kind, held, _)| {
                    (incarnation, kind) != (wire.incarnation, wire.kind) || tick > held
                });
            if newer {
                self.held.insert(wire.id, (wire.incarnation, wire.kind, tick, body));
                frame.words.push((tick, wire));
            }
        }
        let went: Vec<u16> = self.held.keys().copied().filter(|id| !named.contains(id)).collect();
        for id in went {
            self.held.remove(&id);
            frame.gone.push(id);
        }
    }

    pub fn ids(&self) -> impl Iterator<Item = u16> + '_ {
        self.held.keys().copied()
    }
}

/// How a client of one kind of actor tells a teleport from a move.
#[derive(Clone, Copy)]
pub struct Gait {
    pub top_speed_m_s: f32,
    pub step_height_m: f32,
}

/// The client's easing as its content has it, and the server's tick.
#[derive(Clone, Copy)]
pub struct Easing {
    pub carry_seconds: f32,
    pub tick_hz: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Goal {
    /// The last word carried on by its velocity for as long as has passed, up to the limit.
    Today,
    /// The last velocity carried on to the judged tick, with no limit.
    Predicted,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Line {
    pub number: usize,
    pub told_every_tick: u32,
    pub goal: Goal,
    pub blend_per_s: u32,
}

const fn line(number: usize, told_every_tick: u32, goal: Goal, blend_per_s: u32) -> Line {
    Line { number, told_every_tick, goal, blend_per_s }
}

/// Today's easing, times a second.
pub const BLEND_PER_S: u32 = 12;
/// What is told every tick today, and what the lines that tell more would tell.
pub const TOLD: [u32; 2] = [16, 20];

/// The nine lines in the design's order.
pub const LINES: [Line; 9] = [
    line(1, 16, Goal::Today, BLEND_PER_S),
    line(2, 16, Goal::Today, 24),
    line(3, 16, Goal::Today, 1000),
    line(4, 20, Goal::Today, BLEND_PER_S),
    line(5, 20, Goal::Today, 24),
    line(6, 20, Goal::Today, 1000),
    line(7, 16, Goal::Predicted, BLEND_PER_S),
    line(8, 16, Goal::Predicted, 24),
    line(9, 16, Goal::Predicted, 1000),
];

/// The owner's four answers, each as recommended unless the run is told otherwise.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Answers {
    /// Question 1: at most one close pursuer in this many may be misplaced.
    pub one_in: u64,
    /// Question 2: whether telling more comes before predicting.
    pub telling_first: bool,
    /// Question 3: whether a held item may be shown from the key.
    pub item_from_key: bool,
    /// Question 4: whether the close pursuers must meet the bound on their own.
    pub close_alone: bool,
}

impl Default for Answers {
    fn default() -> Self {
        Self { one_in: 20, telling_first: true, item_from_key: true, close_alone: true }
    }
}

/// Calls `frame` with each frame of a recording and the tick of the last word held of each actor after it.
fn follow(recording: &Recording, mut frame: impl FnMut(&Frame, &BTreeMap<u16, u64>)) {
    let mut held = BTreeMap::new();
    for taken in &recording.frames {
        for id in &taken.gone {
            held.remove(id);
        }
        for &(tick, wire) in &taken.words {
            held.insert(wire.id, tick);
        }
        frame(taken, &held);
    }
}

struct Drawn {
    incarnation: u8,
    kind: u8,
    state: ActorWire,
    tick: u64,
    age_s: f32,
    at: MorkPosition,
}

/// Where a client that eased as `line` says would have shown each actor in each frame of `recording`: its own
/// operations on the same words and the same time steps, with only the goal or the easing changed. Those include the
/// step the actor table takes after the easing, by the last velocity (`core/src/actors/table.rs`), which shows an
/// actor past its goal; without it the replay of today's is not what the client showed.
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)] // ticks of a few seconds
pub fn replay(
    recording: &Recording,
    line: Line,
    easing: Easing,
    gait: impl Fn(u8) -> Gait,
) -> Vec<Vec<(u16, MorkPosition)>> {
    let tick_s = 1.0 / f64::from(easing.tick_hz);
    let mut drawn: BTreeMap<u16, Drawn> = BTreeMap::new();
    recording
        .frames
        .iter()
        .map(|frame| {
            for id in &frame.gone {
                drawn.remove(id);
            }
            for &(tick, wire) in &frame.words {
                let age_s = ((frame.newest - tick) as f64 * tick_s) as f32;
                let same = drawn
                    .get_mut(&wire.id)
                    .filter(|held| (held.incarnation, held.kind) == (wire.incarnation, wire.kind));
                if let Some(held) = same {
                    let elapsed = tick.saturating_sub(held.tick);
                    let seconds = (elapsed as f64 * tick_s) as f32;
                    if teleported(gait(wire.kind), &held.state, &wire, seconds, elapsed.max(1)) {
                        held.at = wire.state.position;
                    }
                    (held.state, held.tick, held.age_s) = (wire, tick, age_s);
                } else {
                    let (incarnation, kind, at) = (wire.incarnation, wire.kind, wire.state.position);
                    drawn.insert(wire.id, Drawn { incarnation, kind, state: wire, tick, age_s, at });
                }
            }
            let ease = 1.0 - (-(line.blend_per_s as f32) * frame.dt).exp();
            drawn
                .iter_mut()
                .map(|(&id, held)| {
                    held.age_s = (held.age_s + frame.dt).min(easing.carry_seconds);
                    let seconds = match (line.goal, frame.stamp) {
                        (Goal::Predicted, Some(stamp)) => {
                            ((stamp.saturating_sub(1).saturating_sub(held.tick)) as f64 * tick_s) as f32
                        }
                        _ => held.age_s,
                    };
                    let state = &held.state.state;
                    if let Some(goal) = state.position.moved(state.velocity.map(|speed| speed * seconds)) {
                        let gap = held.at.to(&goal);
                        held.at = held.at.moved(gap.map(|metres| metres * ease)).unwrap_or(goal);
                    }
                    let step = state.velocity.map(|speed| (f64::from(speed) * f64::from(frame.dt)) as f32);
                    held.at = held.at.moved(step).unwrap_or(held.at);
                    (id, held.at)
                })
                .collect()
        })
        .collect()
}

/// The client's own rule (`capi/src/remotes.rs`).
#[allow(clippy::cast_precision_loss)]
fn teleported(gait: Gait, from: &ActorWire, to: &ActorWire, seconds: f32, steps: u64) -> bool {
    let [x, rise, z] = from.state.position.to(&to.state.position);
    let moved = x.hypot(z) <= gait.top_speed_m_s * seconds + 1e-3;
    !moved || (from.state.grounded && to.state.grounded && rise > gait.step_height_m * steps as f32)
}

fn level(from: &MorkPosition, to: &MorkPosition) -> f32 {
    let [x, _, z] = from.to(to);
    x.hypot(z)
}

/// The last tick the server ran before the one stamped: none where the recording does not reach far enough to say.
pub fn judged_tick(truth: &Truth, stamp: u64) -> Option<u64> {
    let reaches = truth.last_key_value().is_some_and(|(&last, _)| last + 1 >= stamp);
    truth.range(..stamp).next_back().filter(|_| reaches).map(|(&tick, _)| tick)
}

/// The ticks at which each mob turns, stops or starts.
pub fn events(truth: &Truth) -> BTreeMap<u16, BTreeSet<u64>> {
    let mut tracks: BTreeMap<u16, Vec<(u64, [f32; 2])>> = BTreeMap::new();
    for (&tick, moment) in truth {
        for actor in moment.actors.values().filter(|actor| actor.mob) {
            let [x, _, z] = actor.state.velocity;
            tracks.entry(actor.id).or_default().push((tick, [x, z]));
        }
    }
    tracks
        .into_iter()
        .map(|(id, track)| {
            let mut counted = BTreeSet::new();
            let mut again_at = 0;
            for window in track.windows(2 * EVENT_SPAN_TICKS) {
                let tick = window[EVENT_SPAN_TICKS].0;
                if tick >= again_at && changes(&window[..EVENT_SPAN_TICKS], &window[EVENT_SPAN_TICKS..]) {
                    counted.insert(tick);
                    again_at = tick + EVENT_HOLD_TICKS;
                }
            }
            (id, counted)
        })
        .collect()
}

#[allow(clippy::cast_precision_loss)] // a few ticks
fn changes(before: &[(u64, [f32; 2])], after: &[(u64, [f32; 2])]) -> bool {
    let mean = |ticks: &[(u64, [f32; 2])]| {
        let sum = ticks.iter().fold([0.0, 0.0], |sum: [f32; 2], (_, v)| [sum[0] + v[0], sum[1] + v[1]]);
        sum.map(|axis| axis / ticks.len() as f32)
    };
    let (before, after) = (mean(before), mean(after));
    let (was, is) = (before[0].hypot(before[1]), after[0].hypot(after[1]));
    let turn = was > TURN_SPEED_M_S
        && is > TURN_SPEED_M_S
        && (before[0] * after[0] + before[1] * after[1]) < was * is * TURN_DEGREES.to_radians().cos();
    let stop_or_start =
        (was > MOVING_SPEED_M_S && is < STANDING_SPEED_M_S) || (is > MOVING_SPEED_M_S && was < STANDING_SPEED_M_S);
    turn || stop_or_start
}

/// The misplaced among pairs of a frame and an actor.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Tally {
    pub pairs: u64,
    pub misplaced: u64,
}

impl Tally {
    fn add(&mut self, misplaced: bool) {
        self.pairs += 1;
        self.misplaced += u64::from(misplaced);
    }

    #[allow(clippy::cast_precision_loss)]
    pub fn share(self) -> f64 {
        self.misplaced as f64 / self.pairs.max(1) as f64
    }

    pub fn within(self, one_in: u64) -> bool {
        self.pairs > 0 && self.misplaced * one_in <= self.pairs
    }

    /// Whether the two shares lie within the replay's tolerance of one another, the limit included.
    fn near(self, other: Self) -> bool {
        let pairs = |tally: Self| u128::from(tally.pairs.max(1));
        let apart = (u128::from(self.misplaced) * pairs(other)).abs_diff(u128::from(other.misplaced) * pairs(self));
        apart * REPLAY_WITHIN_ONE_IN <= pairs(self) * pairs(other)
    }
}

/// A share against the judged tick and against the tick after it.
#[derive(Clone, Copy, Default, Debug)]
pub struct Shares {
    pub judged: Tally,
    pub next: Tally,
}

impl Shares {
    /// `next` is none where the recording has no later tick of the actor.
    fn add(&mut self, judged: bool, next: Option<bool>) {
        self.judged.add(judged);
        if let Some(next) = next {
            self.next.add(next);
        }
    }
}

/// Shares, and each distance from its place at the judged tick, level, for those shown.
#[derive(Default)]
pub struct Sample {
    pub shares: Shares,
    pub distances_m: Vec<f32>,
}

impl Sample {
    fn add(&mut self, judged: bool, next: Option<bool>, distance_m: Option<f32>) {
        self.shares.add(judged, next);
        self.distances_m.extend(distance_m);
    }
}

/// A group by the class its sender held it in at the newest tick heard, and those of it whose last word is old.
#[derive(Default)]
pub struct Classes {
    pub every: Sample,
    pub floor: Sample,
    pub stale: Sample,
}

impl Classes {
    fn add(&mut self, held: Option<Held>, stale: bool, judged: bool, next: Option<bool>, distance_m: Option<f32>) {
        match held {
            Some(Held::Every) => self.every.add(judged, next, distance_m),
            Some(Held::Floor) => self.floor.add(judged, next, distance_m),
            Some(Held::Departing) | None => {}
        }
        if stale {
            self.stale.add(judged, next, distance_m);
        }
    }
}

/// What one way of showing a recording's actors came to, over the measured frames of both clients.
#[derive(Default)]
pub struct Figures {
    /// The close pursuers.
    pub close: Shares,
    /// Every other zombie within a zombie's sight of the player.
    pub others: Shares,
    /// Every zombie within that sight, the close pursuers among them.
    pub sight: Shares,
    /// The judged group by class.
    pub classes: Classes,
    /// Each distance of the judged group from its place at the judged tick, level, for those shown.
    pub distances_m: Vec<f32>,
    /// The judged group had it been shown where the server had it at the newest tick heard.
    pub at_newest: Shares,
    /// The largest distance of the judged group in the half second after a turn, stop or start.
    pub after_event_m: f32,
    /// The other player, each distance of it, and the same by class.
    pub player: Shares,
    pub player_m: Vec<f32>,
    pub player_classes: Classes,
}

/// What the fight itself was, whatever is shown of it.
#[derive(Default)]
pub struct Fight {
    pub frames: u64,
    pub left_out: u64,
    /// Frames judged at an earlier tick than the one before the stamp, because the server did not run that one. A
    /// prediction carries on to that one all the same, as a client cannot know.
    pub skipped: u64,
    /// Zombies that hunt someone, summed over the frames judged.
    pub hunting: u64,
    /// Each client's close pursuers and frames judged.
    pub close: Vec<(u64, u64)>,
    /// Turns, stops and starts of close pursuers.
    pub events: u64,
}

fn misplaced(shown: Option<&MorkPosition>, place: &MorkPosition) -> bool {
    shown.is_none_or(|shown| {
        let [x, y, z] = place.to(shown);
        x.hypot(z) > RADIUS_M || y.abs() > STEP_M
    })
}

fn is_close(zombie: &TappedActor, player: &TappedActor) -> bool {
    zombie.mob && zombie.hunts == Some(player.id) && level(&zombie.state.position, &player.state.position) <= REACH_M
}

/// The fight as the server had it at the frames' judged ticks.
pub fn fight(truth: &Truth, recordings: &[Recording]) -> Fight {
    let mut fight = Fight::default();
    let mut judged_ticks = BTreeSet::new();
    for recording in recordings {
        let mut close = (0, 0);
        for frame in recording.frames.iter().filter(|frame| frame.measured) {
            fight.frames += 1;
            let Some((tick, player)) = judgeable(truth, recording, frame) else {
                fight.left_out += 1;
                continue;
            };
            judged_ticks.insert(tick);
            fight.skipped += u64::from(frame.stamp.is_some_and(|stamp| tick + 1 != stamp));
            let actors = &truth[&tick].actors;
            fight.hunting += actors.values().filter(|actor| actor.mob && actor.hunts.is_some()).count() as u64;
            close.0 += actors.values().filter(|actor| is_close(actor, player)).count() as u64;
            close.1 += 1;
        }
        fight.close.push(close);
    }
    let (Some(&first), Some(&last)) = (judged_ticks.first(), judged_ticks.last()) else { return fight };
    for (id, ticks) in events(truth) {
        for tick in ticks.range(first..=last) {
            let actors = &truth[tick].actors;
            let zombie = &actors[&id];
            let pursues = zombie.hunts.and_then(|player| actors.get(&player));
            fight.events += u64::from(pursues.is_some_and(|player| is_close(zombie, player)));
        }
    }
    fight
}

/// The judged tick of `frame` and the player there, unless the frame is left out.
fn judgeable<'a>(truth: &'a Truth, recording: &Recording, frame: &Frame) -> Option<(u64, &'a TappedActor)> {
    let tick = judged_tick(truth, frame.stamp.filter(|_| !frame.by_server)?)?;
    Some((tick, truth[&tick].actors.get(&recording.viewer)?))
}

/// The figures of `shown`, one list for each recording and each of its frames; `close_alone` says which group is
/// judged.
pub fn figures(
    truth: &Truth,
    recordings: &[Recording],
    shown: &[Vec<Vec<(u16, MorkPosition)>>],
    close_alone: bool,
) -> Figures {
    let mut figures = Figures::default();
    let events = events(truth);
    for (recording, shown) in recordings.iter().zip(shown) {
        let mut shown = shown.iter();
        follow(recording, |frame, held| {
            let shown: BTreeMap<u16, MorkPosition> =
                shown.next().expect("a list for each frame").iter().copied().collect();
            if !frame.measured {
                return;
            }
            let Some((tick, player)) = judgeable(truth, recording, frame) else { return };
            let after = truth.range(tick + 1..).next().map(|(_, moment)| moment);
            let newest = truth.get(&frame.newest);
            for zombie in truth[&tick].actors.values() {
                let at = shown.get(&zombie.id);
                let off = misplaced(at, &zombie.state.position);
                let later = after.and_then(|moment| moment.actors.get(&zombie.id)).map(|later| &later.state.position);
                let off_next = later.map(|place| misplaced(at, place));
                let count = |shares: &mut Shares| shares.add(off, off_next);
                let distance = at.map(|at| level(&zombie.state.position, at));
                let class = newest.and_then(|moment| moment.holds.get(&(recording.viewer, zombie.id))).copied();
                let stale = held.get(&zombie.id).is_some_and(|&word| frame.newest - word >= STALE_TICKS);
                if !zombie.mob {
                    if zombie.id != recording.viewer {
                        count(&mut figures.player);
                        figures.player_m.extend(distance);
                        figures.player_classes.add(class, stale, off, off_next, distance);
                    }
                    continue;
                }
                let close = is_close(zombie, player);
                let sight = close || level(&zombie.state.position, &player.state.position) <= SIGHT_M;
                if close {
                    count(&mut figures.close);
                } else if sight {
                    count(&mut figures.others);
                }
                if sight {
                    count(&mut figures.sight);
                }
                if !(close || (sight && !close_alone)) {
                    continue;
                }
                figures.classes.add(class, stale, off, off_next, distance);
                let exact = newest.and_then(|moment| moment.actors.get(&zombie.id)).map(|actor| &actor.state.position);
                figures
                    .at_newest
                    .add(misplaced(exact, &zombie.state.position), later.map(|place| misplaced(exact, place)));
                if let Some(distance) = distance {
                    figures.distances_m.push(distance);
                    let since = tick.saturating_sub(EVENT_HOLD_TICKS);
                    if events.get(&zombie.id).is_some_and(|ticks| ticks.range(since..=tick).next().is_some()) {
                        figures.after_event_m = figures.after_event_m.max(distance);
                    }
                }
            }
        });
    }
    figures
}

impl Figures {
    /// The group judged: the close pursuers, or, where the owner wants no group of their own, all within sight.
    pub fn group(&self, answers: Answers) -> Shares {
        if answers.close_alone { self.close } else { self.sight }
    }
}

/// The value the nearest rank of `percent` picks among `sorted`.
pub fn nearest_rank<T: Copy>(sorted: &[T], percent: usize) -> Option<T> {
    sorted.get((sorted.len() * percent).div_ceil(100).checked_sub(1)?).copied()
}

/// Why a window does not count; empty where it does. That `scripts/world.sh` did not void the run is its own to
/// say, of the whole run.
pub fn uncounted(fight: &Fight, shown: &Figures, today: &Figures, answers: Answers) -> Vec<String> {
    let mut why = Vec::new();
    let (real, replayed) = (shown.group(answers).judged, today.group(answers).judged);
    if !real.near(replayed) || real.within(answers.one_in) != replayed.within(answers.one_in) {
        why.push(format!("the replay of today's gives {:.4}, the client showed {:.4}", replayed.share(), real.share()));
    }
    let (real, replayed) = (shown.others.judged, today.others.judged);
    if answers.close_alone && !real.near(replayed) {
        why.push(format!(
            "the replay of today's gives the others {:.4}, the client showed {:.4}",
            replayed.share(),
            real.share()
        ));
    }
    let judged = fight.frames - fight.left_out;
    if judged == 0 || fight.hunting < LEAST_HUNTING * judged {
        why.push(format!("fewer than {LEAST_HUNTING} zombies hunt someone on average"));
    }
    if fight.close.iter().any(|&(close, frames)| frames == 0 || close < LEAST_CLOSE * frames) {
        why.push(format!("a player has fewer than {LEAST_CLOSE} close pursuers on average"));
    }
    if fight.events < LEAST_EVENTS {
        why.push(format!("close pursuers turn, stop or start {} times, fewer than {LEAST_EVENTS}", fight.events));
    }
    if fight.left_out * LEFT_OUT_ONE_IN > fight.frames {
        why.push(format!("{} of {} frames are left out", fight.left_out, fight.frames));
    }
    why
}

/// One line's shares in one window, and today's on the same recording.
#[derive(Clone, Copy)]
pub struct Replayed {
    pub group: Tally,
    pub others: Tally,
    pub today_others: Tally,
}

impl Replayed {
    pub fn passes(&self, answers: Answers) -> bool {
        self.group.within(answers.one_in) && (!answers.close_alone || self.others.share() <= self.today_others.share())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    Passes,
    Fails,
    Unknown,
}

/// A line's status from its windows: unknown unless every window of its setting counts.
pub fn status(windows: Option<&[Replayed]>, answers: Answers) -> Status {
    match windows {
        None => Status::Unknown,
        Some(windows) if windows.iter().all(|window| window.passes(answers)) => Status::Passes,
        Some(_) => Status::Fails,
    }
}

/// Each line's status, in the design's order. `settings` gives, for each of `TOLD`, the windows of that setting with
/// each of its lines' shares by number, or nothing where one of them did not count, which leaves the setting unknown.
pub fn statuses(settings: [Option<&[BTreeMap<usize, Replayed>]>; 2], answers: Answers) -> [Status; 9] {
    LINES.map(|line| {
        let setting = TOLD.iter().position(|&told| told == line.told_every_tick).and_then(|at| settings[at]);
        let windows: Option<Vec<Replayed>> =
            setting.map(|windows| windows.iter().map(|window| window[&line.number]).collect());
        status(windows.as_deref(), answers)
    })
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    Line(usize),
    NoneEnough,
    Inconclusive,
}

/// The verdict of the lines' statuses, given in the design's order.
pub fn verdict(statuses: [Status; 9], answers: Answers) -> Verdict {
    let order = if answers.telling_first { [1, 2, 3, 4, 5, 6, 7, 8, 9] } else { [1, 2, 3, 7, 8, 9, 4, 5, 6] };
    let mut unknown = false;
    for number in order {
        match statuses[number - 1] {
            Status::Passes if unknown => return Verdict::Inconclusive,
            Status::Passes => return Verdict::Line(number),
            Status::Unknown => unknown = true,
            Status::Fails => {}
        }
    }
    if unknown { Verdict::Inconclusive } else { Verdict::NoneEnough }
}

/// What a switch of the held item came to.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Switch {
    /// Answered as asked, this long after the key.
    Answered { ms: f64 },
    /// The hand held another item once the input was applied, or nothing came in time.
    Otherwise,
    /// The input was refused or dropped.
    Refused,
    /// Another switch overtook it before its answer: left out.
    Overtaken,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ItemAnswer {
    ShowFromKey,
    Leave,
    Inconclusive,
}

#[derive(Clone, Copy, Debug)]
pub struct Items {
    pub left: usize,
    pub overtaken: usize,
    pub otherwise: usize,
    pub refused: usize,
    /// Infinite where the 95th percentile falls among those not answered as asked.
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub answer: ItemAnswer,
}

/// `server_refused` is how many inputs of the two players the server counted as refused while the switches were
/// taken, those that carried no switch among them. Any of them leaves the answer open: a later refusal overwrites the
/// one before it in what the client hears, and a switch refused unheard can look answered.
pub fn items(switches: &[Switch], server_refused: u64, answers: Answers) -> Items {
    let mut times: Vec<f64> = switches
        .iter()
        .filter_map(|switch| match switch {
            Switch::Answered { ms } => Some(*ms),
            Switch::Otherwise | Switch::Refused => Some(f64::INFINITY),
            Switch::Overtaken => None,
        })
        .collect();
    times.sort_by(f64::total_cmp);
    let count = |kind: Switch| switches.iter().filter(|&&switch| switch == kind).count();
    let (left, refused) = (times.len(), count(Switch::Refused));
    let (p50_ms, p95_ms) = (nearest_rank(&times, 50).unwrap_or(f64::NAN), nearest_rank(&times, 95).unwrap_or(f64::NAN));
    let answer = if !answers.item_from_key {
        ItemAnswer::Leave
    } else if server_refused > 0 || left < LEAST_SWITCHES {
        ItemAnswer::Inconclusive
    } else if p95_ms > ITEM_LIMIT_MS {
        ItemAnswer::ShowFromKey
    } else {
        ItemAnswer::Leave
    };
    Items {
        left,
        overtaken: count(Switch::Overtaken),
        otherwise: count(Switch::Otherwise),
        refused,
        p50_ms,
        p95_ms,
        answer,
    }
}
