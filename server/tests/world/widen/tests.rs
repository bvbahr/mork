//! The measurement's plain functions on tracks made by hand, the figures of each worked out beside it: one zombie
//! walks east (+x) at 3 m/s, which is 0.1 m a tick at 30 Hz.

use std::time::Duration;

use mork_core::actors::position::MorkPosition;
use mork_core::movement::{ActorState, MorkMovementMode};
use mork_core::protocol::ActorWire;
use mork_server::{Held, TappedActor};

use super::rule::*;
use super::{Hand, WARMUP};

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
fn a_steady_walk_is_shown_where_today_s_easing_puts_it() {
    let recording = Recording { viewer: PLAYER, frames: vec![frame(0, 0.0, 3.0), frame(1, 0.1, 3.0)] };
    // Today's goal is the word carried on by the frame's own thirtieth, 0.1 m ahead; easing at 12 a second closes
    // 1 - e^(-0.4) = 0.32968 of the gap a frame, and the table then steps it 0.1 m: 0.032968 + 0.1 = 0.132968, then
    // 0.132968 + 0.32968 * (0.2 - 0.132968) + 0.1 = 0.255067.
    let shown = replay(&recording, EASING, gait);
    close_to(shown[0][0].1, 0.132_968);
    close_to(shown[1][0].1, 0.255_067);
}

#[test]
fn a_silent_zombie_is_carried_no_further_than_the_limit() {
    let mut frames = vec![frame(0, 0.0, 3.0)];
    for tick in 1..=300 {
        frames.push(Frame { words: Vec::new(), ..frame(tick, 0.0, 3.0) });
    }
    let recording = Recording { viewer: PLAYER, frames };
    // It comes to rest the easing's lag past the 0.75 m that 250 ms at 3 m/s carry the word: the table's 0.1 m step a
    // frame over the 0.32968 of the gap a frame closes, 0.75 + 0.30332 = 1.05332.
    close_to(replay(&recording, EASING, gait)[300][0].1, 1.053_32);
}

#[test]
fn a_word_no_walk_could_have_made_places_the_zombie_at_once() {
    let still = |tick, x| Frame { dt: DT, ..frame(tick, x, 0.0) };
    let recording = Recording { viewer: PLAYER, frames: vec![still(0, 0.0), still(1, 3.0)] };
    close_to(replay(&recording, EASING, gait)[1][0].1, 3.0);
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
    let figures = figures(&truth, &recording, &shown);
    assert_eq!(figures.close.judged, Tally { pairs: 5, misplaced: 3 });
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
    let figures = figures(&truth, &recording, &shown);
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
fn a_frame_after_a_tick_the_server_skipped_is_counted() {
    let mut truth = truth(31, east);
    truth.remove(&20);
    // Stamped 21, so judged at 19.
    let recording = [Recording { viewer: PLAYER, frames: vec![frame(18, 1.8, 3.0)] }];
    let fought = fight(&truth, &recording);
    assert_eq!((fought.frames, fought.left_out, fought.skipped), (1, 0, 1));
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
    close_to(replay(&recording, EASING, gait)[2][0].1, 1.2);
}

#[test]
fn a_window_s_keys_are_the_same_in_every_run_of_it() {
    let press = |seed| {
        let mut hand = Hand::new(seed);
        let mut keys = Vec::new();
        for ms in (0..20_000).step_by(16) {
            hand.press(Duration::from_millis(ms));
            keys.extend(hand.pending.take().map(|slot| (ms, slot)));
        }
        keys
    };
    let keys = press(11);
    assert_eq!(keys, press(11));
    assert_ne!(keys, press(12));
    assert!(keys.first().is_some_and(|&(ms, slot)| Duration::from_millis(ms) > WARMUP && slot == 1));
    assert!(keys.windows(2).all(|pair| pair[0].1 != pair[1].1), "each key takes the other item");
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
    for (x, others) in [(6.0, 1), (13.0, 0)] {
        let truth = truth(20, |_| (x, 0.0));
        let recording = [Recording { viewer: PLAYER, frames: vec![frame(10, x, 0.0)] }];
        let figures = figures(&truth, &recording, &[vec![Vec::new()]]);
        assert_eq!((figures.close.judged.pairs, figures.others.judged.pairs), (0, others));
    }
}

#[test]
fn a_close_pursuer_s_share_is_split_by_the_age_of_its_last_word() {
    let ages = [0, 1, 2, 3, 5, 6, 14, 15, 200];
    assert_eq!(ages.map(age_band), [0, 1, 1, 2, 2, 3, 3, 4, 4]);
    // The word is of tick 0: one frame hears nothing newer, one 7 ticks on, and only the second is misplaced.
    let truth = truth(40, |_| (2.0, 0.0));
    let silent = |newest| Frame { newest, stamp: Some(newest + 3), words: Vec::new(), ..frame(newest, 2.0, 0.0) };
    let recording = [Recording { viewer: PLAYER, frames: vec![frame(0, 2.0, 0.0), silent(7)] }];
    let shown = [vec![vec![(ZOMBIE, at(2.0, 0.0, 0.0))], Vec::new()]];
    let figures = figures(&truth, &recording, &shown);
    let (none, hit, missed) = (Tally::default(), Tally { pairs: 1, misplaced: 0 }, Tally { pairs: 1, misplaced: 1 });
    assert_eq!(figures.ages, [hit, none, none, missed, none]);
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
    let figures = figures(&truth, &recording, &shown);
    // The zombie, a close pursuer, is the one pair of the zombies' groups, though the other player is in sight too.
    assert_eq!((figures.others.judged.pairs, figures.close.judged.pairs), (0, 1));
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

/// A tally of 1000 samples with `misplaced` of them misplaced.
fn of_1000(misplaced: u64) -> Tally {
    Tally { pairs: 1000, misplaced }
}

#[test]
fn a_window_counts_only_with_the_fight_and_every_share_the_verdict_reads_as_the_client_showed_it() {
    let fought = |hunting, close, events, left_out| Fight {
        frames: 1000,
        left_out,
        skipped: 0,
        hunting: hunting * (1000 - left_out),
        close: vec![(4 * 500, 500), (close, 500)],
        events,
    };
    let figures = |[close, player, others]: [Tally; 3]| Figures {
        close: Shares { judged: close, next: Tally::default() },
        player: Shares { judged: player, next: Tally::default() },
        others: Shares { judged: others, next: Tally::default() },
        ..Figures::default()
    };
    let shown = [of_1000(40), of_1000(400), of_1000(100)];
    let why = |fought: &Fight, today: [Tally; 3]| uncounted(fought, &figures(shown), &figures(today)).len();
    let fine = fought(40, 2000, 100, 10);
    assert_eq!(why(&fought(40, 2000, 100, 10), [of_1000(41), of_1000(401), of_1000(101)]), 0);
    assert_eq!(why(&fought(39, 2000, 100, 10), shown), 1);
    assert_eq!(why(&fought(40, 1999, 100, 10), shown), 1);
    assert_eq!(why(&fought(40, 2000, 99, 10), shown), 1);
    assert_eq!(why(&fought(40, 2000, 100, 11), shown), 1);
    for share in 0..3 {
        let mut today = shown;
        today[share].misplaced += 2;
        assert_eq!(why(&fine, today), 1, "share {share}, 0.2 points off");
        let mut unsampled = shown;
        unsampled[share] = Tally::default();
        let why = uncounted(&fine, &figures(unsampled), &figures(unsampled));
        assert!(matches!(why.as_slice(), [only] if only.starts_with("no samples")), "share {share}: {why:?}");
    }
    // 0.1 points apart on either side of one in twenty: the two still agree.
    let near = |misplaced| figures([of_1000(misplaced), of_1000(400), of_1000(100)]);
    assert_eq!(uncounted(&fine, &near(50), &near(51)), [] as [String; 0]);
}

/// Three windows of the close pursuers', the other player's and the other zombies' misplaced in 1000.
fn windows_of(close: [u64; 3], player: [u64; 3], others: [u64; 3]) -> Vec<Window> {
    (0..3)
        .map(|n| Window { close: of_1000(close[n]), player: of_1000(player[n]), others: of_1000(others[n]) })
        .collect()
}

const TODAY: [u64; 3] = [120, 130, 125];
const SHORTER: [u64; 3] = [60, 65, 62];
const PLAYER_TODAY: [u64; 3] = [400, 420, 410];
const PLAYER_FIRST: [u64; 3] = [300, 310, 305];
const OTHERS: [u64; 3] = [100, 110, 105];

/// The verdict of the four settings' close pursuers and other players, the other zombies the same in all.
fn judged(close: [[u64; 3]; 4], player: [[u64; 3]; 4]) -> Verdict {
    let settings: [Vec<Window>; 4] = std::array::from_fn(|at| windows_of(close[at], player[at], OTHERS));
    verdict(std::array::from_fn(|at| Some(settings[at].as_slice())))
}

#[test]
fn each_row_of_the_table_keeps_what_it_says() {
    let both_help = [PLAYER_TODAY, PLAYER_TODAY, PLAYER_FIRST, PLAYER_FIRST];
    let turn_alone = [PLAYER_TODAY; 4];
    let turn_helps = [TODAY, SHORTER, TODAY, SHORTER];
    let kept = |verdict: Verdict| (verdict.turn_helps, verdict.players_help, verdict.kept);
    let yes = Some(true);
    let no = Some(false);
    assert_eq!(kept(judged(turn_helps, both_help)), (yes, yes, Kept::Setting(Setting::Both)));
    assert_eq!(kept(judged(turn_helps, turn_alone)), (yes, no, Kept::Setting(Setting::Turn)));
    assert_eq!(kept(judged([TODAY; 4], both_help)), (no, yes, Kept::OwnerFirst));
    assert_eq!(kept(judged([TODAY; 4], turn_alone)), (no, no, Kept::Nothing));
    // Players first helps while it costs the close pursuers: the turn still helps in both comparisons, and both
    // together do no better than today.
    let costly = [TODAY, SHORTER, [190, 200, 195], [121, 129, 126]];
    assert_eq!(kept(judged(costly, both_help)), (yes, yes, Kept::OwnerChooses));
    let worse = [TODAY, TODAY, [190, 200, 195], [190, 200, 195]];
    assert_eq!(kept(judged(worse, both_help)), (no, yes, Kept::OwnerFirst));
    // A change helps only in both its comparisons.
    assert_eq!(kept(judged([TODAY, SHORTER, TODAY, TODAY], turn_alone)), (no, no, Kept::Nothing));
    assert_eq!(kept(judged([TODAY; 4], [PLAYER_TODAY, PLAYER_TODAY, PLAYER_FIRST, PLAYER_TODAY])).1, no);
}

#[test]
fn an_overlap_or_a_gap_smaller_than_the_spread_is_no_help() {
    let close: fn(&Window) -> Tally = |window| window.close;
    let lowered = |a, b| lowers(&windows_of(a, OTHERS, OTHERS), &windows_of(b, OTHERS, OTHERS), close);
    assert!(lowered(SHORTER, TODAY));
    assert!(!lowered(TODAY, SHORTER) && !lowered(TODAY, TODAY));
    // Lower on average by more than either spread, but the worst window is no better than the other's best.
    assert!(!lowered([60, 60, 120], [120, 180, 180]));
    // Every window below every one of the other's, but 14 apart on average where one side's spread is 40.
    assert!(!lowered([119; 3], [120, 160, 120]));
    // The larger spread counts, whichever side has it.
    assert!(!lowered([60, 100, 60], [101, 103, 102]));
    assert!(lowered([60, 70, 65], [101, 103, 102]));
    // A difference equal to the larger spread is enough, which rounded averages put just below it.
    let of_32 = |shares: [u64; 3]| {
        shares.map(|misplaced| Window { close: Tally { pairs: 32, misplaced }, ..Window::default() })
    };
    assert!(lowers(&of_32([4, 8, 8]), &of_32([10, 10, 12]), close));
    // And one short of it by a part in two thousand million is not.
    let mut short = of_32([10, 10, 12]);
    short[0].close = Tally { pairs: 100_016, misplaced: 31_256 };
    short[1].close = Tally { pairs: 100_000, misplaced: 31_249 };
    assert!(!lowers(&of_32([4, 8, 8]), &short, close));
}

#[test]
fn a_setting_unknown_leaves_every_comparison_that_needs_it_undecided() {
    let help = windows_of(SHORTER, PLAYER_FIRST, OTHERS);
    let today = windows_of(TODAY, PLAYER_TODAY, OTHERS);
    let turn = windows_of(SHORTER, PLAYER_TODAY, OTHERS);
    let players = windows_of(TODAY, PLAYER_FIRST, OTHERS);
    let all = [today.as_slice(), &turn, &players, &help].map(Some);
    assert_eq!(verdict(all).kept, Kept::Setting(Setting::Both));
    for unknown in 0..4 {
        let mut settings = all;
        settings[unknown] = None;
        let verdict = verdict(settings);
        assert_eq!((verdict.turn_helps, verdict.players_help), (None, None), "setting {unknown}");
        assert_eq!((verdict.kept, verdict.harm, verdict.aim), (Kept::Undecided, false, None));
    }
    // One comparison that shows no help settles it, whatever the other would have shown.
    let verdict = verdict([Some(&today), None, Some(&players), Some(&today)]);
    assert_eq!((verdict.turn_helps, verdict.players_help, verdict.kept), (Some(false), None, Kept::Undecided));
}

#[test]
fn the_kept_setting_is_held_back_where_it_hurts_and_reaches_the_aim_only_in_every_window() {
    let today = windows_of(TODAY, PLAYER_TODAY, OTHERS);
    let players = windows_of(TODAY, PLAYER_TODAY, OTHERS);
    let of = |close, others| {
        let turn = windows_of(close, PLAYER_TODAY, others);
        verdict([Some(&today), Some(&turn), Some(&players), Some(&turn)])
    };
    let kept = of([40, 50, 45], OTHERS);
    assert_eq!((kept.kept, kept.harm, kept.aim), (Kept::Setting(Setting::Turn), false, Some(true)));
    assert_eq!(of([40, 51, 45], OTHERS).aim, Some(false), "one window past one in twenty");
    assert!(of(SHORTER, [150, 160, 155]).harm, "the other zombies are shown worse");
    assert!(!of(SHORTER, [105, 160, 155]).harm, "within the noise");
}

#[test]
fn the_windows_run_in_the_rule_s_order_and_one_that_does_not_count_runs_once_more_after_them() {
    use Setting::{Both, Neither, Players, Turn};
    let mut ran = Vec::new();
    let settings = in_order(3, |seed, setting, again| {
        ran.push((seed, setting, again));
        let counts = match (seed, setting) {
            (1, Turn) => again,
            (2, Both) => false,
            _ => true,
        };
        counts.then_some(seed)
    });
    let first = |seed, order: [Setting; 4]| order.map(|setting| (seed, setting, false));
    let expected = [
        first(1, [Neither, Turn, Both, Players]).as_slice(),
        &first(2, [Players, Both, Turn, Neither]),
        &first(3, [Turn, Neither, Players, Both]),
        &[(1, Turn, true), (2, Both, true)],
    ]
    .concat();
    assert_eq!(ran, expected);
    let mut turn = settings[1].clone().expect("the second run of its window counted");
    turn.sort_unstable();
    assert_eq!((turn, &settings[3]), (vec![1, 2, 3], &None));
    assert_eq!(settings[0], Some(vec![1, 2, 3]));
}

#[test]
fn each_setting_turns_its_changes_on_and_off() {
    let distances = Setting::ALL.map(|setting| (setting.name(), setting.distances_m()));
    assert_eq!(distances, [("none", (0, 0)), ("turn", (6, 0)), ("players", (0, 32)), ("both", (6, 32))]);
}
