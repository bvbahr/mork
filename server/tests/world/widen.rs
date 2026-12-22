//! The measurement slice/widen decides by, which goes when the slice's verdict has been acted on: two players on
//! the owner's rtt-100 link among 48 zombies, how far from where the server had it each client showed a zombie a
//! player can act on, what each of nine ways of showing it would have made of the same words, and how long a switch
//! of the held item took. The run prints its own verdict (`rule`).
//!
//! Run through `scripts/world.sh`: `--ignored --exact widen::windows`. `MORK_WIDEN` gives the owner's answers where
//! they differ from the recommended, and `windows=1` to try the run out, as in
//! `bound=20,first=telling,item=yes,close=yes,windows=3`: `bound` is question 1's one in so many, `first` is
//! question 2's `telling` or `predicting`, `item` and `close` are questions 3 and 4.

use std::collections::BTreeMap;
use std::time::Instant;

use mork_capi::state::{MorkPlayer, MorkResult, MorkWalkOutcome};
use mork_core::actors::position::MorkPosition;
use mork_core::actors::table::MorkActorHandle;
use mork_core::content::{ClientContent, Local};
use mork_core::movement::ActorState;
use mork_core::protocol::{ActorWire, told_position};
use mork_core::replica::MorkViewDistance;
use mork_core::world::ChunkPos;
use mork_server::{Tap, TappedActor};

use super::*;

#[path = "widen/rule.rs"]
mod rule;
#[path = "widen/tests.rs"]
mod tests;

use rule::{Answers, Figures, Frame, Heard, LINES, Recording, Replayed, Switch, TOLD, Truth};

const PLAYERS: usize = 2;
const ZOMBIES: usize = 48;
/// The owner's rtt-100 link, each way.
const LATENCY: Duration = Duration::from_millis(50);
const LOSS: f64 = 0.02;
const FRAME: Duration = Duration::from_micros(16_667);
const WINDOWS: u64 = 3;
const WARMUP: Duration = Duration::from_secs(5);
const MEASURED: Duration = Duration::from_secs(60);
/// Recorded past the window, so that the server has run the judged tick of the window's last frames.
const TAIL: Duration = Duration::from_secs(1);
/// Room for the ticks of a window and its tail, with some to spare for a slow host.
const TAP_TICKS: usize = 30 * 90;
/// The fight's floor, in voxels: rock in the air over the spawn, above the ground there and what is built on it. The
/// world itself is nowhere level for the length of a leg, so a player walking by the clock left the zombies above a
/// ledge they would not walk off, and they gave up.
const FLOOR_Y: i32 = 96;
/// How far the floor reaches from the first seat's column, along x and z: past where the route, the pace before it
/// and the zombies about them come.
const FLOOR_REACH_VOXELS: [i32; 2] = [32, 60];
const FLOOR_HEADROOM_VOXELS: i32 = 8;
const LEG_SECONDS: [u64; 3] = [1, 2, 3];
const STAND: Duration = Duration::from_millis(1500);
/// A switch comes this long after the one before it, and none this close to the window's end.
const SWITCH_EVERY_MS: (u64, u64) = (1200, 1800);
const NO_SWITCH_BEFORE_END: Duration = Duration::from_secs(1);
const SWITCH_ANSWERED_WITHIN: Duration = Duration::from_secs(1);

fn link(seed: u64) -> LinkConditions {
    LinkConditions::new(LATENCY, LOSS, seed).expect("rtt-100 link is valid")
}

/// What the run was asked for: the owner's answers and how many windows of each setting.
fn options(given: &str) -> (Answers, u64) {
    let (mut answers, mut windows) = (Answers::default(), WINDOWS);
    for option in given.split(',').filter(|option| !option.is_empty()) {
        match option.split_once('=') {
            Some(("bound", one_in)) => answers.one_in = one_in.parse().expect("bound is a number"),
            Some(("first", "telling")) => answers.telling_first = true,
            Some(("first", "predicting")) => answers.telling_first = false,
            Some(("item", answer @ ("yes" | "no"))) => answers.item_from_key = answer == "yes",
            Some(("close", answer @ ("yes" | "no"))) => answers.close_alone = answer == "yes",
            Some(("windows", count)) => windows = count.parse().expect("windows is a number"),
            _ => panic!("MORK_WIDEN does not take `{option}`"),
        }
    }
    (answers, windows)
}

/// The keys of player `player` `at` this long into the route: out along its way, north for the first and south for
/// the second, and back, in legs of each length in turn, standing after every leg.
fn route(player: usize, at: Duration) -> MoveInput {
    let cycle: Duration = LEG_SECONDS.iter().map(|&leg| 2 * (Duration::from_secs(leg) + STAND)).sum();
    let mut left = Duration::from_nanos(u64::try_from(at.as_nanos() % cycle.as_nanos()).expect("within a cycle"));
    let out: u16 = if player == 0 { 1 << 15 } else { 0 };
    for leg in LEG_SECONDS {
        for yaw in [out, out.wrapping_add(1 << 15)] {
            let leg = Duration::from_secs(leg);
            if left < leg + STAND {
                let forward = if left < leg { 127 } else { 0 };
                return MoveInput { forward, yaw, jump: forward != 0, ..MoveInput::neutral() };
            }
            left -= leg + STAND;
        }
    }
    unreachable!("the legs make up the cycle")
}

/// A switch under way: the slot and item asked for, when the key was taken, and the input that carried it.
struct Asked {
    slot: u8,
    item: u8,
    at: Instant,
    seq: Option<u32>,
}

/// One player's switches of the held item.
struct Hand {
    random: u64,
    /// When in the route the next key falls.
    next: Duration,
    slot: u8,
    asked: Option<Asked>,
    switches: Vec<Switch>,
}

impl Hand {
    fn new(seed: u64) -> Self {
        let mut hand = Self { random: seed, next: WARMUP, slot: 0, asked: None, switches: Vec::new() };
        let first = hand.interval();
        hand.next += first;
        hand
    }

    /// `SplitMix64`,so that a window's keys are the same in every run of it.
    fn interval(&mut self) -> Duration {
        self.random = self.random.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.random;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^= mixed >> 31;
        let (low, high) = SWITCH_EVERY_MS;
        Duration::from_micros(low * 1000 + mixed % ((high - low) * 1000))
    }

    /// Judges the switch under way by what the frame at `now` has heard. An answer first heard too late is not an
    /// answer as asked.
    fn hear(&mut self, now: Instant, player: &MorkPlayer) {
        let Some(asked) = &self.asked else { return };
        let waited = now.duration_since(asked.at); // wall: measure
        let answer = match asked.seq {
            Some(seq) if player.refused_seq == seq => {
                println!("widen.switch: input {seq} refused");
                Some(Switch::Refused)
            }
            _ if waited > SWITCH_ANSWERED_WITHIN => Some(Switch::Otherwise),
            Some(seq) if player.applied_seq >= seq && player.wielded == asked.item => {
                Some(Switch::Answered { ms: waited.as_secs_f64() * 1000.0 })
            }
            Some(seq) if player.applied_seq >= seq => Some(Switch::Otherwise),
            _ => None,
        };
        if let Some(answer) = answer {
            self.switches.push(answer);
            self.asked = None;
        }
    }

    /// Takes the key if it is due `at` this long into the route, in the frame at `now`.
    fn press(&mut self, at: Duration, now: Instant, items: [u8; 2]) {
        if at < self.next || at + NO_SWITCH_BEFORE_END >= WARMUP + MEASURED {
            return;
        }
        self.switches.extend(self.asked.take().map(|_| Switch::Overtaken));
        self.slot ^= 1;
        let item = items[usize::from(self.slot)];
        self.asked = Some(Asked { slot: self.slot, item, at: now, seq: None });
        let interval = self.interval();
        self.next += interval;
    }
}

/// What is kept of one client while its window runs.
struct Witness {
    recording: Recording,
    heard: Heard<MorkActorHandle>,
    stamp: Option<u64>,
    hand: Hand,
    view_distance: MorkViewDistance,
}

impl Witness {
    /// One frame of the client, as the C client has it: a pump, its view moved to where it stands, its walk, then
    /// the actors' advance by `dt`.
    fn frame(&mut self, player: &mut ScriptedClient, keys: MoveInput, at: Duration, now: Instant, dt: f32) {
        let heard = player.view().player;
        // Without it the client would not hold the ground it walks to, and could not predict its walk over it.
        let [x, y, z] = heard.position.chunk;
        player.look_from(ChunkPos::new(x, y, z), self.view_distance);
        let own_id = u16::try_from(player.core().view().player_actor).expect("an actor's id");
        self.recording.viewer = own_id;
        let mut frame = Frame { measured: (WARMUP..WARMUP + MEASURED).contains(&at), dt, ..Frame::default() };

        // The told set as the pump left it, which is what the pump drew the others by.
        let (newest, told) = player.core().told_actors();
        frame.newest = newest;
        let told: Vec<(u64, ActorWire)> =
            told.iter().filter(|told| told.wire.id != own_id).map(|told| (newest - told.silent, told.wire)).collect();
        let actors = player.core().actors().expect("the core runs");
        self.heard.take(&mut frame, told.into_iter().map(|(tick, wire)| (tick, wire, actors.body_of(wire.id))));

        self.hand.hear(now, &heard);
        let kit = super::support::shared().items().spawn_kit();
        self.hand.press(at, now, [kit.items()[0], kit.items()[1]]);
        let slot = self.hand.asked.as_ref().filter(|asked| asked.seq.is_none()).map(|asked| asked.slot);
        let walked = player.play_holding(keys, slot);
        if walked.outcome == MorkWalkOutcome::Sent {
            self.stamp = Some(walked.tick);
            if let Some(asked) = self.hand.asked.as_mut() {
                asked.seq.get_or_insert(walked.seq);
            }
        }
        let view = player.core().view();
        let own = view.player.position;
        frame.stamp = self.stamp;
        frame.by_server = view.prediction.live == 0;
        frame.shown = shown(player, dt, own, self.heard.ids());
        self.recording.frames.push(frame);
    }
}

/// Advances the client's actors by `dt` and reads where it shows each of `ids` it draws.
#[allow(unsafe_code)]
fn shown(
    player: &mut ScriptedClient,
    dt: f32,
    own: MorkPosition,
    ids: impl Iterator<Item = u16>,
) -> Vec<(u16, MorkPosition)> {
    assert_eq!(player.core().pump_actors(dt, own, None), MorkResult::Ok);
    let actors = player.core().actors().expect("the core runs");
    let view = actors.view().expect("a session holds actors");
    // SAFETY: the view is valid until the next actors call, and this reads it at once.
    let (placements, handles) = unsafe {
        let rows = view.rows as usize;
        (std::slice::from_raw_parts(view.placements, rows), std::slice::from_raw_parts(view.handles, rows))
    };
    ids.filter_map(|id| {
        let body = actors.body_of(id)?;
        let row = handles.iter().position(|&handle| handle == body)?;
        Some((id, own.moved(placements[row].offset)?))
    })
    .collect()
}

/// What the tap recorded, by tick.
fn truth_of(tap: &Tap) -> Truth {
    tap.ticks()
        .map(|tick| {
            let actors = tick.actors.iter().map(|actor| (actor.id, *actor)).collect();
            let holds = tick.holds.iter().map(|hold| ((hold.viewer, hold.id), hold.held)).collect();
            (tick.tick, rule::Moment { actors, holds })
        })
        .collect()
}

/// Whether `wire` says of its actor what `tapped` holds of it, to the wire's grid.
fn says(wire: &ActorWire, tapped: &TappedActor) -> bool {
    let (heard, held): (ActorState, ActorState) = (wire.state, tapped.state);
    // The wire's velocity steps are 1/256 m/s.
    let near = heard.velocity.iter().zip(held.velocity).all(|(heard, held)| (heard - held).abs() <= 1.0 / 256.0);
    wire.incarnation == tapped.incarnation
        && heard.position == told_position(&held.position)
        && near
        && (heard.yaw, heard.pitch, heard.grounded, heard.mode) == (held.yaw, held.pitch, held.grounded, held.mode)
}

/// The words the clients took, checked against the tap: how many, and how many it denies. A word of a tick the tap
/// did not record is not one of them.
fn checked(truth: &Truth, recordings: &[Recording]) -> (u64, u64) {
    let (mut words, mut wrong) = (0, 0);
    for (tick, wire) in recordings.iter().flat_map(|recording| &recording.frames).flat_map(|frame| &frame.words) {
        let Some(moment) = truth.get(tick) else { continue };
        words += 1;
        wrong += u64::from(!moment.actors.get(&wire.id).is_some_and(|tapped| says(wire, tapped)));
    }
    (words, wrong)
}

/// One run of a window: each client's recording, what the server held, and the switches.
struct Run {
    truth: Truth,
    recordings: Vec<Recording>,
    switches: Vec<Switch>,
    /// The inputs the server counted as refused while the switches were taken.
    server_refused: u64,
}

/// Lays the floor, before anyone joins: a seat is on the highest solid voxel of its column.
fn lay_floor(server: &Server) {
    let players = super::support::server_content().players;
    let [x, z] = [players.spawn_x, players.spawn_z];
    let [reach_x, reach_z] = FLOOR_REACH_VOXELS;
    super::support::level(server, x - reach_x..=x + reach_x, z - reach_z..=z + reach_z, FLOOR_Y, FLOOR_HEADROOM_VOXELS);
}

/// Runs window `window` with `others_every_tick` told: a server of its own, the players seated among the zombies on
/// its floor, and the route walked.
fn run(window: u64, others_every_tick: u32) -> Run {
    let server = world::start_world_server_over(ZOMBIES, Some(link(10 * window)), 0, |mut content| {
        content.world.told.others_every_tick = others_every_tick;
        content
    });
    lay_floor(&server);
    let links: [LinkConditions; PLAYERS] = [link(10 * window + 1), link(10 * window + 2)];
    let mut crowd = Crowd::start_linked(&server, &links);
    crowd.players.iter_mut().for_each(ScriptedClient::load_actors);
    crowd.seat();
    for player in &mut crowd.players {
        let [_, y, _] = player.player().position.voxel();
        assert_eq!(y, FLOOR_Y + 1, "a player is seated off the floor");
    }
    let _horde = crowd.raise_horde(ZOMBIES, world::Layout::Concentrated);
    server.tap(TAP_TICKS);
    // Both settings switch held items alike, though only today's answers for them: a flashlight can light the other
    // player, and light decides how far a zombie sees and whom it hunts, so switches at one setting alone would part
    // the two pursuits for a reason other than the number told.
    let mut witnesses: Vec<Witness> = (0..PLAYERS as u64)
        .map(|player| Witness {
            recording: Recording::default(),
            heard: Heard::default(),
            stamp: None,
            hand: Hand::new(10 * window + 1 + player),
            view_distance: crowd.view_distance(),
        })
        .collect();

    let refused_before = server.stats().inputs_refused;
    let start = Instant::now(); // wall: pace
    let (mut due, mut before) = (start, start);
    loop {
        let now = Instant::now(); // wall: pace
        let at = now.duration_since(start); // wall: pace
        if at >= WARMUP + MEASURED + TAIL {
            break;
        }
        let dt = now.duration_since(before).as_secs_f32(); // wall: pace
        before = now;
        for (n, (witness, player)) in witnesses.iter_mut().zip(&mut crowd.players).enumerate() {
            witness.frame(player, route(n, at), at, now, dt);
        }
        // A frame that runs long is followed at once by the next, and no more: a client drops frames.
        due = (due + FRAME).max(now);
        std::thread::sleep(due.saturating_duration_since(Instant::now())); // wall: pace
    }

    let tap = server.tapped().expect("the tap was asked for");
    assert!(!tap.full(), "the tap's room ran out");
    let mut switches = Vec::new();
    let recordings: Vec<Recording> = witnesses
        .into_iter()
        .map(|mut witness| {
            witness.hand.switches.extend(witness.hand.asked.take().map(|_| Switch::Otherwise));
            switches.append(&mut witness.hand.switches);
            witness.recording
        })
        .collect();
    let server_refused = server.stats().inputs_refused - refused_before;
    Run { truth: truth_of(&tap), recordings, switches, server_refused }
}

#[allow(clippy::cast_precision_loss)]
fn percent(tally: rule::Tally) -> String {
    if tally.pairs == 0 {
        return "no samples".to_owned();
    }
    format!("{:.2}% ({}/{})", 100.0 * tally.share(), tally.misplaced, tally.pairs)
}

/// Prints what one way of showing a window came to.
fn print(at: &str, name: &str, figures: &Figures, answers: Answers) {
    let both = |shares: rule::Shares| format!("{} next {}", percent(shares.judged), percent(shares.next));
    println!("widen.{at}.{name}: judged {}; others {}", both(figures.group(answers)), both(figures.others));
    println!(
        "widen.{at}.{name}: every {}; floor {}; stale {}; at newest {}; other player {}",
        both(figures.classes.every.shares),
        both(figures.classes.floor.shares),
        both(figures.classes.stale.shares),
        both(figures.at_newest),
        both(figures.player),
    );
    println!(
        "widen.{at}.{name}: distance {}; every {}; floor {}; stale {}; other player {}; after an event {:.3} m",
        tails(&figures.distances_m),
        tails(&figures.classes.every.distances_m),
        tails(&figures.classes.floor.distances_m),
        tails(&figures.classes.stale.distances_m),
        tails(&figures.player_m),
        figures.after_event_m,
    );
    let player = &figures.player_classes;
    println!(
        "widen.{at}.{name}: other player every {}; floor {}; stale {}",
        both(player.every.shares),
        both(player.floor.shares),
        both(player.stale.shares),
    );
    println!(
        "widen.{at}.{name}: other player distance every {}; floor {}; stale {}",
        tails(&player.every.distances_m),
        tails(&player.floor.distances_m),
        tails(&player.stale.distances_m),
    );
}

/// The percentiles of `distances_m` and the largest.
fn tails(distances_m: &[f32]) -> String {
    let mut sorted = distances_m.to_vec();
    sorted.sort_by(f32::total_cmp);
    let rank = |share| rule::nearest_rank(&sorted, share);
    match (rank(50), rank(95), rank(99), rank(100)) {
        (Some(p50), Some(p95), Some(p99), Some(max)) => {
            format!("m p50 {p50:.3} p95 {p95:.3} p99 {p99:.3} max {max:.3}")
        }
        _ => "none shown".to_owned(),
    }
}

/// What one run of a window came to under the rule.
struct Judged {
    /// Why it does not count; empty where it does.
    why: Vec<String>,
    lines: BTreeMap<usize, Replayed>,
}

/// Judges a run of a window that told `others_every_tick`, printing every figure and count of it.
#[allow(clippy::cast_precision_loss)]
fn judge(at: &str, run: &Run, others_every_tick: u32, answers: Answers) -> Judged {
    let Run { truth, recordings, .. } = run;
    let (words, wrong) = checked(truth, recordings);
    println!("widen.{at}.words: {words} checked, {wrong} unlike the server's");
    assert!(words > 0 && wrong == 0, "{wrong} of {words} words are not the server's");
    println!("widen.{at}.hands: {} switches", run.switches.len());

    let fought = rule::fight(truth, recordings);
    let judged = (fought.frames - fought.left_out).max(1) as f64;
    let close: Vec<String> =
        fought.close.iter().map(|&(close, frames)| format!("{:.2}", close as f64 / frames.max(1) as f64)).collect();
    println!(
        "widen.{at}.fight: {} frames, {} left out; {:.2} zombies hunting; close pursuers a player {}; {} turns, \
         stops and starts",
        fought.frames,
        fought.left_out,
        fought.hunting as f64 / judged,
        close.join(" and "),
        fought.events,
    );
    let drawn_anew: usize = recordings
        .iter()
        .flat_map(|recording| &recording.frames)
        .map(|frame| frame.gone.iter().filter(|&&id| frame.words.iter().any(|(_, wire)| wire.id == id)).count())
        .sum();
    println!(
        "widen.{at}.recorded: {} frames judged at a tick before the one before the stamp; {drawn_anew} actors let go \
         and drawn anew within one pump",
        fought.skipped,
    );

    let client = ClientContent::load(&super::support::content_folder()).expect("the client content loads");
    let eased = client.world.remote_easing;
    assert_eq!(eased.blend_per_s, rule::BLEND_PER_S, "today's easing is what the first line says it is");
    let easing = rule::Easing { carry_seconds: eased.carry_ms as f32 / 1000.0, tick_hz: world::TICK_HZ };
    let habitus = super::support::shared().actors().habitus_table();
    let gait = |kind| {
        let habitus = habitus.of(kind).expect("a kind of the content");
        rule::Gait { top_speed_m_s: habitus.highest_speed(), step_height_m: habitus.step_height }
    };

    let shown: Vec<Vec<_>> =
        recordings.iter().map(|recording| recording.frames.iter().map(|frame| frame.shown.clone()).collect()).collect();
    let real = rule::figures(truth, recordings, &shown, answers.close_alone);
    print(at, "shown", &real, answers);
    let replayed: Vec<_> = LINES
        .iter()
        .filter(|line| line.told_every_tick == others_every_tick)
        .map(|&line| {
            let drawn: Vec<_> =
                recordings.iter().map(|recording| rule::replay(recording, line, easing, gait)).collect();
            let apart = furthest(recordings, &shown, &drawn);
            (line, rule::figures(truth, recordings, &drawn, answers.close_alone), apart)
        })
        .collect();
    let (_, today, apart) = replayed
        .iter()
        .find(|(line, ..)| line.goal == rule::Goal::Today && line.blend_per_s == rule::BLEND_PER_S)
        .expect("each setting has today's easing and goal");
    println!("widen.{at}.replay: today's is at most {apart:.4} m from what the client showed");
    for (line, figures, _) in &replayed {
        print(at, &format!("line{}", line.number), figures, answers);
    }
    let why = rule::uncounted(&fought, &real, today, answers);
    match why.as_slice() {
        [] => println!("widen.{at}.counts: yes"),
        why => println!("widen.{at}.counts: no: {}", why.join("; ")),
    }
    let lines = replayed
        .iter()
        .map(|(line, figures, _)| {
            let replayed = Replayed {
                group: figures.group(answers).judged,
                others: figures.others.judged,
                today_others: today.others.judged,
            };
            (line.number, replayed)
        })
        .collect();
    Judged { why, lines }
}

/// The farthest a replay draws any actor from where the client showed it, over the measured frames.
fn furthest(
    recordings: &[Recording],
    shown: &[Vec<Vec<(u16, MorkPosition)>>],
    drawn: &[Vec<Vec<(u16, MorkPosition)>>],
) -> f32 {
    let mut apart = 0.0_f32;
    for ((recording, shown), drawn) in recordings.iter().zip(shown).zip(drawn) {
        for ((frame, shown), drawn) in recording.frames.iter().zip(shown).zip(drawn) {
            if !frame.measured {
                continue;
            }
            let drawn: BTreeMap<u16, MorkPosition> = drawn.iter().copied().collect();
            for (id, at) in shown {
                let Some(replayed) = drawn.get(id) else { continue };
                let [x, y, z] = at.to(replayed);
                apart = apart.max((x * x + y * y + z * z).sqrt());
            }
        }
    }
    apart
}

/// The measurement: every window of both settings, a window that does not count run once more, and the verdict.
#[test]
#[ignore = "a measurement, run by name through scripts/world.sh"]
fn windows() {
    let (answers, windows) = options(&std::env::var("MORK_WIDEN").unwrap_or_default());
    println!("widen.options: {answers:?}, {windows} windows a setting");
    let mut settings = [None, None];
    let mut switches = Vec::new();
    let (mut server_refused, mut refused_in) = (0, Vec::new());
    for (setting, others_every_tick) in settings.iter_mut().zip(TOLD) {
        let mut counted = Vec::new();
        for window in 1..=windows {
            let mut again = false;
            loop {
                let at = format!("told{others_every_tick}.window{window}{}", if again { ".again" } else { "" });
                let ran = run(window, others_every_tick);
                let judged = judge(&at, &ran, others_every_tick, answers);
                if judged.why.is_empty() {
                    counted.push(judged.lines);
                } else if !again {
                    again = true;
                    continue;
                }
                // Held items are answered for by what is told today, on the first of the settings.
                if others_every_tick == TOLD[0] {
                    switches.extend(ran.switches);
                    server_refused += ran.server_refused;
                    if ran.server_refused > 0 {
                        refused_in.push(format!("{at} ({})", ran.server_refused));
                    }
                }
                break;
            }
        }
        let all = u64::try_from(counted.len()) == Ok(windows);
        if !all {
            println!("widen.told{others_every_tick}: unknown, as a window of it did not count");
        }
        *setting = all.then_some(counted);
    }

    let statuses = rule::statuses([settings[0].as_deref(), settings[1].as_deref()], answers);
    for (line, status) in LINES.iter().zip(statuses) {
        println!("widen.line{}: {status:?}", line.number);
    }
    let items = rule::items(&switches, server_refused, answers);
    println!(
        "widen.items: {} switches, {} overtaken and left out, {} answered otherwise, {} heard refused; p50 {:.1} ms, \
         p95 {:.1} ms",
        items.left, items.overtaken, items.otherwise, items.refused, items.p50_ms, items.p95_ms,
    );
    println!("widen.items.refused: the server counted {server_refused} inputs refused");
    if server_refused > 0 {
        let so =
            if items.answer == rule::ItemAnswer::Inconclusive { ", so the item's answer is inconclusive" } else { "" };
        println!("widen.items.refused: they fell in {}{so}", refused_in.join(", "));
    }
    println!("widen.verdict.items: {:?}", items.answer);
    println!("widen.verdict: {:?}", rule::verdict(statuses, answers));
    if windows != WINDOWS {
        println!("widen.verdict: not the rule's run, which has {WINDOWS} windows a setting");
    }
    println!("widen.verdict: void if scripts/world.sh voids the run");
}
