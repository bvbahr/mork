//! What a recording of a fight says, and the rule slice/told-close set before any figure of it: where each zombie and
//! the other player should have been shown, what today's easing would have shown, the shares misplaced, whether a
//! window counts, whether each of the two changes helps, and which setting is kept. Plain functions of what was
//! recorded, with no server.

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
/// The aim: at most one close pursuer's sample in this many is misplaced.
const AIM_ONE_IN: u64 = 20;
/// The ages of a word, in ticks, at which the next band of the split by age begins.
pub const AGE_BANDS: [u64; 5] = [0, 1, 3, 6, 15];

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

/// Today's easing, times a second.
pub const BLEND_PER_S: u32 = 12;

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

/// Where today's client would have shown each actor in each frame of `recording`, by its own operations on the same
/// words and the same time steps, which checks the recording against what the client showed. Those include the
/// step the actor table takes after the easing, by the last velocity (`core/src/actors/table.rs`), which shows an
/// actor past its goal; without it the replay of today's is not what the client showed.
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)] // ticks of a few seconds
pub fn replay(recording: &Recording, easing: Easing, gait: impl Fn(u8) -> Gait) -> Vec<Vec<(u16, MorkPosition)>> {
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
            let ease = 1.0 - (-(BLEND_PER_S as f32) * frame.dt).exp();
            drawn
                .iter_mut()
                .map(|(&id, held)| {
                    held.age_s = (held.age_s + frame.dt).min(easing.carry_seconds);
                    let state = &held.state.state;
                    if let Some(goal) = state.position.moved(state.velocity.map(|speed| speed * held.age_s)) {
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
    /// The close pursuers by class.
    pub classes: Classes,
    /// The close pursuers by the age of their last word, in the bands of `AGE_BANDS`; one never heard is in the last.
    pub ages: [Tally; AGE_BANDS.len()],
    /// Each distance of a close pursuer from its place at the judged tick, level, for those shown.
    pub distances_m: Vec<f32>,
    /// The close pursuers had they been shown where the server had them at the newest tick heard.
    pub at_newest: Shares,
    /// The largest distance of a close pursuer in the half second after a turn, stop or start.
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

/// The band of `AGE_BANDS` a word of `age` ticks is in.
pub fn age_band(age: u64) -> usize {
    AGE_BANDS.iter().rposition(|&from| age >= from).unwrap_or_default()
}

/// The figures of `shown`, one list for each recording and each of its frames.
pub fn figures(truth: &Truth, recordings: &[Recording], shown: &[Vec<Vec<(u16, MorkPosition)>>]) -> Figures {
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
                let age = held.get(&zombie.id).map(|&word| frame.newest - word);
                let stale = age.is_some_and(|age| age >= STALE_TICKS);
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
                if !close {
                    continue;
                }
                figures.ages[age.map_or(AGE_BANDS.len() - 1, age_band)].add(off);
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

/// The value the nearest rank of `percent` picks among `sorted`.
pub fn nearest_rank<T: Copy>(sorted: &[T], percent: usize) -> Option<T> {
    sorted.get((sorted.len() * percent).div_ceil(100).checked_sub(1)?).copied()
}

/// Why a window does not count; empty where it does. That `scripts/world.sh` did not void the run is its own to
/// say, of the whole run.
pub fn uncounted(fight: &Fight, shown: &Figures, today: &Figures) -> Vec<String> {
    let mut why = Vec::new();
    // The shares the verdict reads, each of which needs samples and a replay that agrees with the client.
    for (name, real, replayed) in [
        ("the close pursuers", shown.close.judged, today.close.judged),
        ("the other player", shown.player.judged, today.player.judged),
        ("the other zombies", shown.others.judged, today.others.judged),
    ] {
        if real.pairs == 0 {
            why.push(format!("no samples of {name}"));
        } else if !real.near(replayed) {
            why.push(format!(
                "the replay of today's gives {name} {:.4}, the client showed {:.4}",
                replayed.share(),
                real.share()
            ));
        }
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

/// Which of the two changes a server runs with.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Setting {
    Neither,
    Turn,
    Players,
    Both,
}

impl Setting {
    pub const ALL: [Self; 4] = [Self::Neither, Self::Turn, Self::Players, Self::Both];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Neither => "none",
            Self::Turn => "turn",
            Self::Players => "players",
            Self::Both => "both",
        }
    }

    /// `close_hunter_m` and `near_player_m`, each as content's `world.told` takes it: 0 turns its change off.
    pub const fn distances_m(self) -> (u32, u32) {
        match self {
            Self::Neither => (0, 0),
            Self::Turn => (6, 0),
            Self::Players => (0, 32),
            Self::Both => (6, 32),
        }
    }
}

/// The settings of each seed's windows in the order they run, the first seed's first: each pair the rule compares
/// runs in both orders, so that a slow drift of the machine favours neither side in every window.
pub const ORDER: [[Setting; 4]; 3] = [
    [Setting::Neither, Setting::Turn, Setting::Both, Setting::Players],
    [Setting::Players, Setting::Both, Setting::Turn, Setting::Neither],
    [Setting::Turn, Setting::Neither, Setting::Players, Setting::Both],
];

/// Runs `windows` seeds of the four settings in `ORDER`, then once more, on its own seed, each window `run` gave
/// nothing for. What each setting's windows came to, in `Setting::ALL`'s order: none where one gave nothing twice.
pub fn in_order<W>(windows: usize, mut run: impl FnMut(u64, Setting, bool) -> Option<W>) -> [Option<Vec<W>>; 4] {
    let mut counted: [Vec<W>; 4] = std::array::from_fn(|_| Vec::new());
    let mut again = Vec::new();
    let at = |setting| Setting::ALL.iter().position(|&each| each == setting).expect("a setting of all");
    for (seed, order) in (1..).zip(ORDER).take(windows) {
        for setting in order {
            match run(seed, setting, false) {
                Some(window) => counted[at(setting)].push(window),
                None => again.push((seed, setting)),
            }
        }
    }
    for (seed, setting) in again {
        counted[at(setting)].extend(run(seed, setting, true));
    }
    counted.map(|counted| (counted.len() == windows).then_some(counted))
}

/// The shares one window's verdict reads, each over both players.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Window {
    pub close: Tally,
    pub player: Tally,
    pub others: Tally,
}

impl From<&Figures> for Window {
    fn from(figures: &Figures) -> Self {
        Self { close: figures.close.judged, player: figures.player.judged, others: figures.others.judged }
    }
}

/// The average of some windows' shares, and their spread, the worst less the best.
#[derive(Clone, Copy, Debug)]
pub struct Spread {
    pub average: f64,
    pub best: f64,
    pub worst: f64,
}

pub fn spread(windows: &[Window], share: fn(&Window) -> Tally) -> Spread {
    let shares = windows.iter().map(|window| share(window).share());
    Spread {
        average: shares.clone().sum::<f64>() / f64::from(u32::try_from(windows.len()).unwrap_or(u32::MAX).max(1)),
        best: shares.clone().fold(f64::INFINITY, f64::min),
        worst: shares.fold(f64::NEG_INFINITY, f64::max),
    }
}

/// Whether `a` lowers a share against `b`: `a`'s worst window is below `b`'s best, and the difference of their
/// averages is at least the larger of the two spreads. Reckoned in whole numbers, each share as so many parts of the
/// product of all the windows' pairs, since rounding would decide a difference that equals the spread.
pub fn lowers(a: &[Window], b: &[Window], share: fn(&Window) -> Tally) -> bool {
    let pairs = |window: &Window| u128::from(share(window).pairs.max(1));
    let whole = a.iter().chain(b).map(pairs).try_fold(1, u128::checked_mul).expect("the windows' pairs multiply");
    let parts = |window: &Window| u128::from(share(window).misplaced) * (whole / pairs(window));
    // Of some windows' parts: how many windows, the sum, the best and the worst.
    let of = |windows: &[Window]| {
        let parts = windows.iter().map(parts);
        let count = u128::try_from(windows.len()).expect("fits");
        Some((count, parts.clone().sum::<u128>(), parts.clone().min()?, parts.max()?))
    };
    let (Some((a_count, a_sum, a_best, a_worst)), Some((b_count, b_sum, b_best, b_worst))) = (of(a), of(b)) else {
        return false;
    };
    let spread = (a_worst - a_best).max(b_worst - b_best);
    a_worst < b_best && b_sum * a_count >= a_sum * b_count + spread * a_count * b_count
}

/// What the rule keeps.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kept {
    Setting(Setting),
    /// Both changes help, and together they do not lower the close pursuers' share: the owner chooses.
    OwnerChooses,
    /// Only players first helps, which does not establish fewer close pursuers misplaced: nothing before the owner
    /// answers.
    OwnerFirst,
    Nothing,
    /// A comparison needs a setting that is unknown.
    Undecided,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Verdict {
    pub turn_helps: Option<bool>,
    pub players_help: Option<bool>,
    pub kept: Kept,
    /// The kept setting raises the close pursuers' share, or the other zombies', against none: not merged before the
    /// owner answers.
    pub harm: bool,
    /// Whether every window of the kept setting has at most one close pursuer's sample in `AIM_ONE_IN` misplaced.
    pub aim: Option<bool>,
}

/// The verdict of the windows of each setting, in `Setting::ALL`'s order: none for a setting that is unknown, one of
/// whose windows did not count twice.
pub fn verdict(settings: [Option<&[Window]>; 4]) -> Verdict {
    let of = |setting: Setting| Setting::ALL.iter().position(|&each| each == setting).and_then(|at| settings[at]);
    let compare = |a: Setting, b: Setting, share: fn(&Window) -> Tally| Some(lowers(of(a)?, of(b)?, share));
    // A change helps when it lowers its share in both comparisons; one known not to settles that it does not.
    let both_of = |first: Option<bool>, second: Option<bool>| match (first, second) {
        (Some(false), _) | (_, Some(false)) => Some(false),
        (first, second) => first.zip(second).map(|(first, second)| first && second),
    };
    let close: fn(&Window) -> Tally = |window| window.close;
    let player: fn(&Window) -> Tally = |window| window.player;
    let others: fn(&Window) -> Tally = |window| window.others;
    let turn_helps =
        both_of(compare(Setting::Turn, Setting::Neither, close), compare(Setting::Both, Setting::Players, close));
    let players_help =
        both_of(compare(Setting::Players, Setting::Neither, player), compare(Setting::Both, Setting::Turn, player));
    let kept = match (turn_helps, players_help) {
        (None, _) | (_, None) => Kept::Undecided,
        (Some(true), Some(true)) => match compare(Setting::Both, Setting::Neither, close) {
            Some(true) => Kept::Setting(Setting::Both),
            Some(false) => Kept::OwnerChooses,
            None => Kept::Undecided,
        },
        (Some(true), Some(false)) => Kept::Setting(Setting::Turn),
        (Some(false), Some(true)) => Kept::OwnerFirst,
        (Some(false), Some(false)) => Kept::Nothing,
    };
    let (mut harm, mut aim) = (false, None);
    if let Kept::Setting(setting) = kept
        && let (Some(windows), Some(neither)) = (of(setting), of(Setting::Neither))
    {
        harm = lowers(neither, windows, close) || lowers(neither, windows, others);
        aim = Some(windows.iter().all(|window| window.close.within(AIM_ONE_IN)));
    }
    Verdict { turn_helps, players_help, kept, harm, aim }
}
