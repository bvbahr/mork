//! The measurement's plain functions on tracks made by hand, the figures of each worked out beside it: one zombie
//! walks east (+x) at 3 m/s, which is 0.1 m a tick at 30 Hz.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use mork_capi::state::MorkPlayer;
use mork_core::actors::position::MorkPosition;
use mork_core::movement::{ActorState, MorkMovementMode};
use mork_core::protocol::ActorWire;
use mork_server::{Held, TappedActor};

use super::rule::*;
use super::{Asked, Hand};

const PLAYER: u16 = 0;
const ZOMBIE: u16 = 5;
const EASING: Easing = Easing { carry_seconds: 0.25, tick_hz: 30 };
const DT: f32 = 1.0 / 30.0;

fn at(x: f32, y: f32, z: f32) -> MorkPosition {
    MorkPosition { chunk: [0; 3], offset: [0.0; 3] }.moved([4.0 + x, 2.0 + y, 4.0 + z]).expect("a place in the world")
}

fn state(position: MorkPosition, vx: f32) -> ActorState {
    ActorState {
        position,
        velocity: [vx, 0.0, 0.0],
        grounded: true,
        yaw: 0,
        pitch: 0,
        mode: MorkMovementMode::Walk,
        grab_pending: false,
        ladder: None,
    }
}

fn wire(x: f32, vx: f32) -> ActorWire {
    ActorWire {
        id: ZOMBIE,
        incarnation: 1,
        kind: 1,
        state: state(at(x, 0.0, 0.0), vx),
        last_build: None,
        chasing: false,
        wielded: 0,
    }
}

fn gait(_: u8) -> Gait {
    Gait { top_speed_m_s: 4.0, step_height_m: 0.6 }
}

fn actor(id: u16, mob: bool, x: f32, vx: f32) -> TappedActor {
    let hunts = mob.then_some(PLAYER);
    TappedActor { id, incarnation: 1, mob, state: state(at(x, 0.0, 0.0), vx), hunts }
}

/// A player standing at `x = 0` and the zombie where `track` puts it, at each tick from 0.
fn truth(ticks: u64, track: impl Fn(u64) -> (f32, f32)) -> Truth {
    (0..ticks)
        .map(|tick| {
            let (x, vx) = track(tick);
            let mut moment = Moment::default();
            moment.actors.insert(PLAYER, actor(PLAYER, false, 0.0, 0.0));
            moment.actors.insert(ZOMBIE, actor(ZOMBIE, true, x, vx));
            moment.holds.insert((PLAYER, ZOMBIE), Held::Every);
            (tick, moment)
        })
        .collect()
}

#[allow(clippy::cast_precision_loss)]
fn east(tick: u64) -> (f32, f32) {
    (0.1 * tick as f32, 3.0)
}

fn close_to(position: MorkPosition, x: f32) {
    let [off, y, z] = at(x, 0.0, 0.0).to(&position);
    assert!(off.abs() < 1e-3 && y.abs() < 1e-3 && z.abs() < 1e-3, "{off} m from {x}");
}

/// A frame that takes a word of the zombie at `x` moving at `vx` for `tick`.
fn frame(tick: u64, x: f32, vx: f32) -> Frame {
    Frame {
        measured: true,
        dt: DT,
        stamp: Some(tick + 3),
        newest: tick,
        words: vec![(tick, wire(x, vx))],
        ..Frame::default()
    }
}

#[test]
fn a_steady_walk_is_shown_where_the_easing_of_each_line_puts_it() {
    let recording = Recording { viewer: PLAYER, frames: vec![frame(0, 0.0, 3.0), frame(1, 0.1, 3.0)] };
    // Today's goal is the word carried on by the frame's own thirtieth, 0.1 m ahead; easing at 12 a second closes
    // 1 - e^(-0.4) = 0.32968 of the gap a frame, and the table then steps it 0.1 m: 0.032968 + 0.1 = 0.132968, then
    // 0.132968 + 0.32968 * (0.2 - 0.132968) + 0.1 = 0.255067.
    let shown = replay(&recording, LINES[0], EASING, gait);
    close_to(shown[0][0].1, 0.132_968);
    close_to(shown[1][0].1, 0.255_067);
    // With none in effect it is one step past the goal.
    let shown = replay(&recording, LINES[2], EASING, gait);
    close_to(shown[1][0].1, 0.3);
    // Predicted: stamped 3 ticks past the word, the judged tick is 2 past it, so the goal is 0.2 m ahead of the word.
    let shown = replay(&recording, LINES[8], EASING, gait);
    close_to(shown[1][0].1, 0.4);
}

#[test]
fn a_silent_zombie_is_carried_no_further_than_the_limit_unless_predicted() {
    let mut frames = vec![frame(0, 0.0, 3.0)];
    for tick in 1..=30 {
        frames.push(Frame { words: Vec::new(), ..frame(tick, 0.0, 3.0) });
    }
    let recording = Recording { viewer: PLAYER, frames };
    // 250 ms at 3 m/s, and the table's step past it.
    close_to(replay(&recording, LINES[2], EASING, gait)[30][0].1, 0.85);
    // Stamped 33, judged 32: 32 ticks past the word of tick 0, and the step.
    close_to(replay(&recording, LINES[8], EASING, gait)[30][0].1, 3.3);
}

#[test]
fn a_word_no_walk_could_have_made_places_the_zombie_at_once() {
    let still = |tick, x| Frame { dt: DT, ..frame(tick, x, 0.0) };
    let recording = Recording { viewer: PLAYER, frames: vec![still(0, 0.0), still(1, 3.0)] };
    close_to(replay(&recording, LINES[0], EASING, gait)[1][0].1, 3.0);
}

#[test]
fn a_share_counts_the_close_pursuer_out_of_its_radius_or_step_or_not_drawn() {
    // The zombie stands 2 m east of the player: a close pursuer.
    let truth = truth(40, |_| (2.0, 0.0));
    let shown =
        [Some(at(2.3, 0.0, 0.0)), Some(at(2.4, 0.0, 0.0)), Some(at(2.0, 0.5, 0.3)), Some(at(2.0, 0.7, 0.0)), None];
    let frames: Vec<Frame> = (0..shown.len() as u64).map(|tick| frame(tick + 10, 2.0, 0.0)).collect();
    let recording = [Recording { viewer: PLAYER, frames }];
    let shown = [shown.iter().map(|at| at.iter().map(|&at| (ZOMBIE, at)).collect()).collect()];
    let figures = figures(&truth, &recording, &shown, true);
    assert_eq!(figures.close.judged, Tally { pairs: 5, misplaced: 3 });
    assert_eq!(figures.sight.judged, figures.close.judged);
    assert_eq!(figures.others.judged, Tally::default());
    assert_eq!(figures.classes.every.shares.judged, figures.close.judged, "as the sender held it");
}

#[test]
fn the_judged_tick_is_the_last_run_before_the_stamp_and_a_walk_shown_late_is_misplaced() {
    // Walking east from the player: at tick 20 it is at 2 m, one tick later at 2.1 m.
    let truth = truth(31, east);
    // Shown at 1.66 m: 0.34 m short of tick 20's place, within its radius, and 0.44 m short of tick 21's.
    let recording = [Recording { viewer: PLAYER, frames: vec![frame(18, 1.8, 3.0)] }];
    let shown = [vec![vec![(ZOMBIE, at(1.66, 0.0, 0.0))]]];
    let figures = figures(&truth, &recording, &shown, true);
    assert_eq!(judged_tick(&truth, 21), Some(20));
    assert_eq!(figures.close.judged, Tally { pairs: 1, misplaced: 0 });
    assert_eq!(figures.close.next, Tally { pairs: 1, misplaced: 1 });
    // At the newest tick heard, 18, it was at 1.8 m: within 0.35 m of 2 m, and 0.3 m short of 2.1 m.
    assert_eq!(figures.at_newest.judged, Tally { pairs: 1, misplaced: 0 });
    assert_eq!(figures.at_newest.next, Tally { pairs: 1, misplaced: 0 });
    // The class shares are of the same pairs, against both ticks.
    let every = &figures.classes.every;
    assert_eq!((every.shares.judged, every.shares.next), (figures.close.judged, figures.close.next));
    assert_eq!(every.distances_m, figures.distances_m);
    // A recording that ends before the tick before the stamp cannot say which was judged.
    assert_eq!((judged_tick(&truth, 31), judged_tick(&truth, 32), judged_tick(&truth, 0)), (Some(30), None, None));
}

#[test]
fn a_frame_after_a_tick_the_server_skipped_is_counted_and_predicted_to_the_tick_it_would_have_run() {
    let mut truth = truth(31, east);
    truth.remove(&20);
    // Stamped 21, so judged at 19; the prediction carries 2 ticks past the word of 18, to 2 m, and steps 0.1 m.
    let recording = [Recording { viewer: PLAYER, frames: vec![frame(18, 1.8, 3.0)] }];
    let fought = fight(&truth, &recording);
    assert_eq!((fought.frames, fought.left_out, fought.skipped), (1, 0, 1));
    close_to(replay(&recording[0], LINES[8], EASING, gait)[0][0].1, 2.1);
}

#[test]
fn an_actor_let_go_and_told_again_within_one_pump_is_drawn_anew() {
    let mut heard = Heard::<u32>::default();
    let mut take = |tick, x, body| {
        let mut taken = Frame { words: Vec::new(), ..frame(tick, x, 0.0) };
        heard.take(&mut taken, std::iter::once((tick, wire(x, 0.0), Some(body))));
        taken
    };
    let (first, same, anew) = (take(10, 1.0, 1), take(11, 1.0, 1), take(12, 1.2, 2));
    assert_eq!((same.gone.as_slice(), same.words.len()), ([].as_slice(), 1));
    assert_eq!((anew.gone.as_slice(), anew.words.len()), ([ZOMBIE].as_slice(), 1), "the same incarnation");
    // The new body stands where it is told, where the old one would have eased on from 1 m.
    let recording = Recording { viewer: PLAYER, frames: vec![first, same, anew] };
    close_to(replay(&recording, LINES[0], EASING, gait)[2][0].1, 1.2);
}

#[test]
fn a_switch_answered_too_late_or_refused_unheard_is_not_answered_as_asked() {
    let asked = Instant::now(); // wall: synthetic
    let hear = |after_ms, refused_seq| {
        let mut hand = Hand::new(1);
        hand.asked = Some(Asked { slot: 1, item: 7, at: asked, seq: Some(5) });
        let player = MorkPlayer { applied_seq: 8, refused_seq, wielded: 7, ..MorkPlayer::default() };
        hand.hear(asked + Duration::from_millis(after_ms), &player);
        hand.switches
    };
    assert_eq!(hear(1000, 0), [Switch::Answered { ms: 1000.0 }]);
    assert_eq!(hear(1001, 0), [Switch::Otherwise]);
    // The refusal of input 5 is heard only while no later one has overwritten it.
    assert_eq!(hear(100, 5), [Switch::Refused]);
    let mut player = MorkPlayer { applied_seq: 8, refused_seq: 7, ..MorkPlayer::default() };
    player.wielded = 3;
    let mut hand = Hand::new(1);
    hand.asked = Some(Asked { slot: 1, item: 7, at: asked, seq: Some(5) });
    hand.hear(asked, &player);
    assert_eq!(hand.switches, [Switch::Otherwise]);
}

#[test]
fn a_refusal_of_the_server_s_count_leaves_the_item_s_answer_open() {
    let now = Instant::now(); // wall: synthetic
    let mut hand = Hand::new(1);
    let mut switch = |seq, refused_seq| {
        hand.press(hand.next, now, [3, 7]);
        hand.asked.as_mut().expect("the key was taken").seq = Some(seq);
        // Both refused, the hand still holds item 3, and later movement has been applied.
        let player = MorkPlayer { applied_seq: 12, refused_seq, wielded: 3, ..MorkPlayer::default() };
        hand.hear(now, &player);
        hand.switches.last().copied().expect("the switch is judged")
    };
    // The first asks for item 7 and hears its refusal. The second asks for item 3, the one held, and its refusal is
    // overwritten by that of input 11 before it is heard.
    assert_eq!(switch(5, 5), Switch::Refused);
    assert_eq!(switch(9, 11), Switch::Answered { ms: 0.0 });
    let mut switches = vec![Switch::Answered { ms: 90.0 }; 200];
    switches.append(&mut hand.switches);
    assert_eq!(items(&switches, 0, Answers::default()).answer, ItemAnswer::Leave);
    assert_eq!(items(&switches, 2, Answers::default()).answer, ItemAnswer::Inconclusive);
}

#[test]
fn a_frame_shown_by_the_server_s_word_or_past_the_recording_is_left_out_and_counted() {
    let truth = truth(40, |_| (2.0, 0.0));
    let frames = vec![
        frame(10, 2.0, 0.0),
        Frame { by_server: true, ..frame(11, 2.0, 0.0) },
        Frame { stamp: Some(50), ..frame(12, 2.0, 0.0) },
        Frame { measured: false, ..frame(13, 2.0, 0.0) },
    ];
    let fought = fight(&truth, &[Recording { viewer: PLAYER, frames }]);
    assert_eq!((fought.frames, fought.left_out, fought.hunting, fought.close), (3, 2, 1, vec![(1, 1)]));
}

#[test]
fn other_zombies_are_those_in_sight_that_are_no_close_pursuers() {
    // 6 m off: past reach, within sight; 13 m off: past both.
    for (x, others, sight) in [(6.0, 1, 1), (13.0, 0, 0)] {
        let truth = truth(20, |_| (x, 0.0));
        let recording = [Recording { viewer: PLAYER, frames: vec![frame(10, x, 0.0)] }];
        let figures = figures(&truth, &recording, &[vec![Vec::new()]], true);
        assert_eq!(figures.close.judged.pairs, 0);
        assert_eq!((figures.others.judged.pairs, figures.sight.judged.pairs), (others, sight));
    }
}

#[test]
fn another_player_held_at_the_floor_with_an_old_word_is_counted_apart_from_the_zombies() {
    const OTHER: u16 = 1;
    let mut truth = truth(40, |_| (2.0, 0.0));
    for moment in truth.values_mut() {
        moment.actors.insert(OTHER, actor(OTHER, false, 3.0, 0.0));
        moment.holds.insert((PLAYER, OTHER), Held::Floor);
    }
    // The other player's one word is of tick 0, and the frame's newest is 20 ticks past it; the zombie's is new.
    let mut first = frame(0, 2.0, 0.0);
    first.words.push((0, ActorWire { id: OTHER, state: state(at(3.0, 0.0, 0.0), 0.0), ..wire(0.0, 0.0) }));
    first.measured = false;
    let recording = [Recording { viewer: PLAYER, frames: vec![first, frame(20, 2.0, 0.0)] }];
    let shown = [vec![Vec::new(), vec![(ZOMBIE, at(2.0, 0.0, 0.0)), (OTHER, at(3.5, 0.0, 0.0))]]];
    let figures = figures(&truth, &recording, &shown, true);
    // The zombie, a close pursuer, is the one pair of the zombies' groups: the other player is within sight too.
    assert_eq!((figures.others.judged.pairs, figures.sight.judged.pairs), (0, 1));
    let (player, zombies) = (&figures.player_classes, &figures.classes);
    let one_misplaced = Tally { pairs: 1, misplaced: 1 };
    assert_eq!((player.floor.shares.judged, player.stale.shares.judged), (one_misplaced, one_misplaced));
    assert_eq!(player.every.shares.judged, Tally::default());
    for sample in [&player.floor, &player.stale] {
        assert!(matches!(sample.distances_m.as_slice(), [off] if (off - 0.5).abs() < 1e-3));
    }
    assert_eq!(zombies.every.shares.judged, Tally { pairs: 1, misplaced: 0 });
    assert_eq!((zombies.floor.shares.judged, zombies.stale.shares.judged), (Tally::default(), Tally::default()));
}

fn event_ticks(track: impl Fn(u64) -> (f32, f32)) -> Vec<u64> {
    events(&truth(60, track))[&ZOMBIE].iter().copied().collect()
}

#[test]
fn a_steady_walk_has_no_event_and_a_reversal_and_a_stop_have_one() {
    assert_eq!(event_ticks(east), [0_u64; 0]);
    // East until tick 20, then west. At tick 16 the eight after are four each way, a mean of nothing against 3 m/s:
    // the first tick where it holds, and nothing is counted again within half a second.
    assert_eq!(event_ticks(|tick| (0.0, if tick < 20 { 3.0 } else { -3.0 })), [16]);
    // Standing from tick 20: at 20 the eight after are still, where one walking tick among them is 0.375 m/s.
    assert_eq!(event_ticks(|tick| (0.0, if tick < 20 { 3.0 } else { 0.0 })), [20]);
}

#[test]
fn a_window_counts_only_with_the_fight_and_a_replay_that_agrees() {
    let fought = |hunting, close, events, left_out| Fight {
        frames: 1000,
        left_out,
        skipped: 0,
        hunting: hunting * (1000 - left_out),
        close: vec![(4 * 500, 500), (close, 500)],
        events,
    };
    let figures = |misplaced, others| Figures {
        close: Shares { judged: Tally { pairs: 1000, misplaced }, next: Tally::default() },
        others: Shares { judged: Tally { pairs: 1000, misplaced: others }, next: Tally::default() },
        ..Figures::default()
    };
    let answers = Answers::default();
    let why = |fought: &Fight, today: &Figures| uncounted(fought, &figures(40, 100), today, answers).len();
    assert_eq!(why(&fought(40, 2000, 100, 10), &figures(41, 101)), 0);
    assert_eq!(why(&fought(39, 2000, 100, 10), &figures(40, 100)), 1);
    assert_eq!(why(&fought(40, 1999, 100, 10), &figures(40, 100)), 1);
    assert_eq!(why(&fought(40, 2000, 99, 10), &figures(40, 100)), 1);
    assert_eq!(why(&fought(40, 2000, 100, 11), &figures(40, 100)), 1);
    assert_eq!(why(&fought(40, 2000, 100, 10), &figures(42, 100)), 1, "0.2 points off");
    assert_eq!(why(&fought(40, 2000, 100, 10), &figures(40, 102)), 1, "the others 0.2 points off");
    let sides = uncounted(&fought(40, 2000, 100, 10), &figures(50, 100), &figures(51, 100), answers);
    assert_eq!(sides.len(), 1, "0.1 points off, on the other side of one in twenty");
}

fn replayed(group: u64, others: u64) -> Replayed {
    let tally = |misplaced| Tally { pairs: 100, misplaced };
    Replayed { group: tally(group), others: tally(others), today_others: tally(10) }
}

#[test]
fn a_line_passes_within_the_bound_in_every_window_without_hurting_the_others() {
    let answers = Answers::default();
    assert_eq!(status(Some(&[replayed(5, 10); 3]), answers), Status::Passes);
    assert_eq!(status(Some(&[replayed(5, 10), replayed(6, 10)]), answers), Status::Fails);
    assert_eq!(status(Some(&[replayed(5, 11)]), answers), Status::Fails);
    assert_eq!(status(Some(&[replayed(5, 11)]), Answers { close_alone: false, ..answers }), Status::Passes);
    assert_eq!(status(Some(&[replayed(6, 10)]), Answers { one_in: 10, ..answers }), Status::Passes);
    assert_eq!(status(None, answers), Status::Unknown);
}

#[test]
fn an_unknown_setting_leaves_every_line_at_it_unknown() {
    let window: BTreeMap<usize, Replayed> = (1..=9).map(|number| (number, replayed(5, 10))).collect();
    let windows = [window];
    let statuses = statuses([Some(&windows), None], Answers::default());
    let unknown: Vec<usize> = (1..=9).filter(|number| statuses[number - 1] == Status::Unknown).collect();
    assert_eq!(unknown, [4, 5, 6]);
    assert_eq!(statuses.iter().filter(|&&status| status == Status::Passes).count(), 6);
}

#[test]
fn the_first_line_that_passes_is_the_verdict_unless_one_before_it_is_unknown() {
    use Status::{Fails, Passes, Unknown};
    let answers = Answers::default();
    let predicting_first = Answers { telling_first: false, ..answers };
    let of = |set: &[(usize, Status)]| {
        let mut statuses = [Fails; 9];
        for &(number, status) in set {
            statuses[number - 1] = status;
        }
        statuses
    };
    assert_eq!(verdict(of(&[(1, Passes)]), answers), Verdict::Line(1));
    assert_eq!(verdict(of(&[(5, Passes), (8, Passes)]), answers), Verdict::Line(5));
    assert_eq!(verdict(of(&[(5, Passes), (8, Passes)]), predicting_first), Verdict::Line(8));
    assert_eq!(verdict(of(&[(4, Unknown), (7, Passes)]), answers), Verdict::Inconclusive);
    assert_eq!(verdict(of(&[(4, Unknown), (7, Passes)]), predicting_first), Verdict::Line(7));
    assert_eq!(verdict(of(&[(2, Passes), (4, Unknown)]), answers), Verdict::Line(2));
    assert_eq!(verdict(of(&[]), answers), Verdict::NoneEnough);
    assert_eq!(verdict(of(&[(9, Unknown)]), answers), Verdict::Inconclusive);
}

#[test]
fn an_item_is_shown_from_the_key_where_the_95th_percentile_passes_the_limit() {
    let answers = Answers::default();
    let switches = |slow: usize, otherwise: Switch| {
        let mut switches = vec![Switch::Answered { ms: 90.0 }; 200 - slow];
        switches.extend(vec![otherwise; slow]);
        switches
    };
    // Of 200, the nearest rank of 95 % is the 190th: ten slower ones leave it, eleven reach it.
    let ten = items(&switches(10, Switch::Otherwise), 0, answers);
    assert_eq!((ten.p95_ms, ten.answer), (90.0, ItemAnswer::Leave));
    let eleven = items(&switches(11, Switch::Refused), 0, answers);
    assert!(eleven.p95_ms.is_infinite() && eleven.answer == ItemAnswer::ShowFromKey);
    let slow = items(&switches(11, Switch::Answered { ms: 150.0 }), 0, answers);
    assert_eq!((slow.p95_ms, slow.answer), (150.0, ItemAnswer::ShowFromKey));
    let few = items(&switches(60, Switch::Overtaken), 0, answers);
    assert_eq!((few.left, few.overtaken, few.answer), (140, 60, ItemAnswer::Inconclusive));
    let no = items(&switches(11, Switch::Refused), 11, Answers { item_from_key: false, ..answers });
    assert_eq!(no.answer, ItemAnswer::Leave);
}
