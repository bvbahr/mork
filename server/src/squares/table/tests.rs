//! The table beside a plain second one, written from the rule's words (task/square-table, DESIGN.md
//! points 1 and 2) and sharing nothing with it: sets and maps where the table has slots, counts and
//! rectangles. No square is made.

use std::collections::{BTreeMap, BTreeSet};

use mork_core::content::{ServerLocal, SharedContent};
use mork_core::world::coords::EDGE;

use super::*;
use crate::block::test_options;

const BODIES: usize = 8;
const TICKS: u64 = 20_000;
/// A square's side in voxels.
const SIDE: i64 = 2048;
/// 368 m and 32 m farther, and 48 m and 16 m farther, in voxels.
const PLAYER: [i64; 2] = [736, 800];
const MOB: [i64; 2] = [96, 128];

type At = (i64, i64);

#[derive(Clone, Copy)]
struct Who {
    player: bool,
    at: [i64; 2],
}

struct PlainSquare {
    /// The tick it is due, while it is being built.
    due: Option<u64>,
    there: bool,
    /// The bodies that ask it, and whether each is a player.
    askers: BTreeSet<(usize, bool)>,
    since: u64,
    player_since: Option<u64>,
    /// Whether a player asked it when it was first asked for.
    began_as_players: bool,
}

impl PlainSquare {
    fn player(&self) -> bool {
        self.askers.iter().any(|&(_, player)| player)
    }

    fn turn(&self, at: At) -> (bool, u64, At) {
        (!self.player(), self.player_since.unwrap_or(self.since), at)
    }
}

/// How often each case came up.
#[derive(Debug, Default)]
struct Cases {
    kept_past_asking: u32,
    left_as_another_came: u32,
    class_changed_by_the_hand_out: u32,
    equal_ages_at_a_hand_out: u32,
    full_table_changed_with_three_abandoned: u32,
    abandoned_asked_again: u32,
    abandoned_dropped: u32,
    two_due_at_once: u32,
    player_went_ahead_of_an_older_mob_s: u32,
}

#[derive(Default)]
struct Plain {
    /// By body: whether it is a player, and the rows of squares it asks along x and along z.
    rows: BTreeMap<usize, (bool, [BTreeSet<i64>; 2])>,
    squares: BTreeMap<At, PlainSquare>,
    handed: Option<u64>,
    cases: Cases,
}

impl Plain {
    fn abandoned(&self) -> usize {
        self.squares.values().filter(|square| square.due.is_some() && square.askers.is_empty()).count()
    }

    fn building(&self) -> usize {
        self.squares.values().filter(|square| square.due.is_some()).count()
    }

    fn arrivals(&mut self, tick: u64) -> Vec<(At, bool)> {
        let mut due: Vec<(u64, At)> = self
            .squares
            .iter()
            .filter_map(|(&at, square)| square.due.filter(|&due| due <= tick).map(|due| (due, at)))
            .collect();
        due.sort_unstable();
        self.cases.two_due_at_once += u32::from(due.len() > 1);
        due.into_iter()
            .map(|(_, at)| {
                let square = self.squares.get_mut(&at).expect("just listed");
                let wanted = !square.askers.is_empty();
                (square.due, square.there) = (None, true);
                if !wanted {
                    self.squares.remove(&at);
                    self.cases.abandoned_dropped += 1;
                }
                (at, wanted)
            })
            .collect()
    }

    fn settle(&mut self, tick: u64, who: &BTreeMap<usize, Who>) {
        let mut rows = BTreeMap::new();
        let mut askers: BTreeMap<At, BTreeSet<(usize, bool)>> = BTreeMap::new();
        for (&number, body) in who {
            let [ask, keep] = if body.player { PLAYER } else { MOB };
            let before = self.rows.get(&number).filter(|(player, _)| *player == body.player);
            let asked: [BTreeSet<i64>; 2] = std::array::from_fn(|axis| {
                let reached =
                    |far: i64| (body.at[axis] - far).div_euclid(SIDE)..=(body.at[axis] + far).div_euclid(SIDE);
                let mut asked: BTreeSet<i64> = reached(ask).collect();
                for &row in before.iter().flat_map(|(_, rows)| &rows[axis]) {
                    if reached(keep).contains(&row) && asked.insert(row) {
                        self.cases.kept_past_asking += 1;
                    }
                }
                asked
            });
            for &x in &asked[0] {
                for &z in &asked[1] {
                    askers.entry((x, z)).or_default().insert((number, body.player));
                }
            }
            rows.insert(number, (body.player, asked));
        }
        self.rows = rows;
        let held: BTreeSet<At> = self.squares.keys().chain(askers.keys()).copied().collect();
        for at in held {
            let now = askers.remove(&at).unwrap_or_default();
            let player_now = now.iter().any(|&(_, player)| player);
            let square = self.squares.entry(at).or_insert_with(|| PlainSquare {
                due: None,
                there: false,
                askers: BTreeSet::new(),
                since: tick,
                player_since: None,
                began_as_players: player_now,
            });
            let waiting = square.due.is_none() && !square.there;
            if waiting && !square.askers.is_empty() && !now.is_empty() && now.is_disjoint(&square.askers) {
                self.cases.left_as_another_came += 1;
            }
            if square.due.is_some() && square.askers.is_empty() && !now.is_empty() {
                self.cases.abandoned_asked_again += 1;
            }
            square.player_since = player_now.then(|| square.player_since.unwrap_or(tick));
            square.askers = now;
            if square.askers.is_empty() && square.due.is_none() {
                self.squares.remove(&at);
            }
        }
    }

    fn hand_out(&mut self, tick: u64) -> Option<At> {
        if self.handed.is_some_and(|last| tick < last + 2) {
            return None;
        }
        let waiting = || self.squares.iter().filter(|(_, square)| square.due.is_none() && !square.there);
        let (&at, first) = waiting().min_by_key(|&(&at, square)| square.turn(at))?;
        let turn = first.turn(at);
        let equal = waiting().filter(|&(&other, square)| {
            let (class, age, _) = square.turn(other);
            (class, age) == (turn.0, turn.1)
        });
        self.cases.equal_ages_at_a_hand_out += u32::from(equal.count() > 1);
        self.cases.class_changed_by_the_hand_out += u32::from(first.player() != first.began_as_players);
        self.cases.player_went_ahead_of_an_older_mob_s +=
            u32::from(first.player() && waiting().any(|(_, square)| !square.player() && square.since < first.since));
        self.squares.get_mut(&at).expect("it waits").due = Some(tick + 6);
        self.handed = Some(tick);
        Some(at)
    }
}

/// A square as both tables can say it: the tick it is due while built, whether it is there, the players and
/// the mobs that ask it, how long it has been asked, and a player.
type Said = (Option<u64>, bool, usize, usize, u64, Option<u64>);

fn said(plain: &Plain) -> BTreeMap<At, Said> {
    plain
        .squares
        .iter()
        .map(|(&at, square)| {
            let players = square.askers.iter().filter(|&&(_, player)| player).count();
            let mobs = square.askers.len() - players;
            (at, (square.due, square.there, players, mobs, square.since, square.player_since))
        })
        .collect()
}

fn told(table: &Table) -> BTreeMap<At, Said> {
    let held: BTreeMap<At, Said> = table
        .entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| entry.state != State::Free)
        .map(|(slot, entry)| {
            let due = table.flight.iter().flatten().find(|flight| usize::from(flight.0) == slot);
            assert_eq!(due.is_some(), entry.state == State::Building, "what is being built is in flight");
            let player_since = (entry.players > 0).then_some(entry.player_since);
            let said = (
                due.map(|flight| flight.1),
                entry.state == State::There,
                usize::from(entry.players),
                usize::from(entry.mobs),
                entry.since,
                player_since,
            );
            ((i64::from(entry.square[0]), i64::from(entry.square[1])), said)
        })
        .collect();
    let states = |state| table.entries.iter().filter(|entry| entry.state == state).count();
    assert_eq!(states(State::Waiting), table.waiting() as usize);
    assert_eq!(states(State::There), table.there() as usize);
    assert_eq!(states(State::Free), table.free_len);
    held
}

/// A fixed run of numbers.
struct Draws(u64);

impl Draws {
    fn below(&mut self, bound: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 32) % bound
    }

    fn signed(&mut self, most: i64) -> i64 {
        i64::try_from(self.below(2 * most.unsigned_abs() + 1)).expect("small") - most
    }
}

/// Those who stand in the world, wandering over a few squares: they come, go, turn back and jump.
fn wander(who: &mut BTreeMap<usize, Who>, ways: &mut [[i64; 2]; BODIES], draws: &mut Draws) {
    for (number, way) in ways.iter_mut().enumerate() {
        let anywhere = |draws: &mut Draws| [draws.signed(3 * SIDE), draws.signed(2 * SIDE)];
        let Some(body) = who.get_mut(&number) else {
            if draws.below(20) == 0 {
                who.insert(number, Who { player: draws.below(2) == 0, at: anywhere(draws) });
            }
            continue;
        };
        match draws.below(400) {
            0 => {
                who.remove(&number);
                continue;
            }
            // Another takes the number on the tick the last one leaves it.
            1 => body.player = !body.player,
            2 => body.at = anywhere(draws),
            3..40 => *way = [draws.signed(48), draws.signed(48)],
            40..80 => *way = way.map(|step| -step),
            _ => {}
        }
        for (at, step) in body.at.iter_mut().zip(way) {
            *at = (*at + *step).clamp(-3 * SIDE, 3 * SIDE);
        }
    }
}

/// Everyone at a corner of four squares of their own, those of one `row` apart from those of another.
fn corners(row: i64, players: u64) -> BTreeMap<usize, Who> {
    (0..BODIES)
        .map(|number| {
            let x = (3 * i64::try_from(number).expect("small") - 12) * SIDE;
            (number, Who { player: players >> number & 1 == 1, at: [x, row * SIDE] })
        })
        .collect()
}

/// A start's squares for mobs saved at `saved` and placed at `placed`, or refused: each mob's are held, it is
/// settled, and those nobody asks for are let go.
fn started(content: &ServerConfig, mobs: &[([i64; 2], Option<[i64; 2]>)], whole: bool) -> Table {
    let mut table = Table::new(content);
    let asker = |number: usize, at| Asker { number, player: false, at };
    let mut made = Vec::new();
    for (number, &(saved, placed)) in mobs.iter().enumerate() {
        let held: Vec<_> = mob_squares(saved).filter(|&square| table.hold_at_start(square).is_some()).collect();
        made.extend_from_slice(&held);
        if !whole {
            if let Some(at) = placed {
                table.join_at_start(asker(number, at));
            }
            for square in held {
                table.let_go_at_start(square);
            }
        }
    }
    if whole {
        let placed = mobs.iter().enumerate().filter_map(|(number, &(_, at))| Some(asker(number, at?)));
        table.settle(0, placed);
        for square in made {
            table.let_go_at_start(square);
        }
    }
    table
}

#[test]
fn a_mob_joined_at_the_start_leaves_what_a_settling_of_everyone_from_empty_does() {
    let content = test_options(|content| content.capacity.actors = 16).content;
    let corner = |n: i64| [(3 + 2 * n) * SIDE, 10 * SIDE];
    // The last stands, moved aside, over a line that its saved place did not ask past; or it is refused. The
    // last, so that a settling of everyone claims the slots in the same order.
    let saved = [3 * SIDE + SIDE / 2 + SIDE, 10 * SIDE + SIDE / 2];
    let aside = [5 * SIDE, saved[1]];
    for last in [Some(aside), None] {
        let mobs = [(corner(3), Some(corner(3))), (corner(6), Some(corner(6))), (saved, last)];
        let (joined, settled) = (started(&content, &mobs, false), started(&content, &mobs, true));
        assert_eq!(joined.held(), settled.held(), "{last:?}");
        assert_eq!(
            (joined.there(), joined.waiting(), joined.wanted()),
            (settled.there(), settled.waiting(), settled.wanted()),
            "{last:?}"
        );
        assert_eq!(joined.waiting() > 0, last.is_some(), "a square the move asks for that nobody made");
    }
}

#[test]
fn content_that_does_not_fit_is_refused_by_name_with_the_numbers() {
    let content = |view: u32, actors: u32| {
        test_options(|content| {
            content.world.view_distance.horizontal_m = view;
            content.capacity.actors = actors;
        })
        .content
    };
    // Four slots an actor, the three in flight and the spawn's four squares: 65,535 to the last actor.
    let most_actors = (1 << 14) - 2;
    assert_eq!(check(&content(296, most_actors)), Ok(()));
    let wide = check(&content(297, 16)).expect_err("a box wider than a square");
    for said in ["world.view_distance is 297 m", "world.sim_reach", "513 m", "1024 m", "296 m"] {
        assert!(wide.contains(said), "{said:?} is not in {wide:?}");
    }
    let many = check(&content(184, most_actors + 1)).expect_err("a table past its index");
    for said in ["capacity.actors = 16383", "65539 slots", "65535"] {
        assert!(many.contains(said), "{said:?} is not in {many:?}");
    }
}

#[test]
fn content_under_which_nobody_could_wait_at_the_gate_is_refused_by_name() {
    let refused = |change: &dyn Fn(&mut ServerConfig)| {
        let mut content = test_options(|_| {}).content;
        (content.tick_hz, content.join_patience_ms) = (30, 5000);
        (content.capacity.players, content.capacity.pending_joins, content.capacity.joins_in_flight) = (8, 8, 8);
        change(&mut content);
        check(&content)
    };
    assert_eq!(refused(&|_| ()), Ok(()));
    let says = |change: &dyn Fn(&mut ServerConfig), said: &str| {
        let why = refused(change).expect_err(said);
        assert!(why.contains(said), "{said:?} is not in {why:?}");
    };
    says(&|content| content.tick_hz = 31, "tick_hz = 31, and it would have to be 30 at most");
    says(
        &|content| content.capacity.pending_joins = 7,
        "capacity.pending_joins = 7, and it would have to be at least 8",
    );
    // Eight players' squares take 70 ticks, more than an actor's slot is held: 140 ticks of 30 Hz.
    assert_eq!(refused(&|content| content.join_patience_ms = 4667), Ok(()));
    says(&|content| content.join_patience_ms = 4666, "join_patience_ms = 4666, and it would have to be at least 4667");
    // One player's squares take 14, so the slot's hold is the longer wait, with the two ticks that ending a session
    // for its player's later join adds to it.
    let slot = u32::from(test_options(|_| {}).content.expiry_ticks()) + 2;
    assert!(slot > 14, "{slot}");
    let alone = |patience_ms: u32| {
        refused(&|content| {
            content.capacity.players = 1;
            content.join_patience_ms = patience_ms;
        })
    };
    let least = (2 * slot * 1000).div_ceil(30);
    assert_eq!(alone(least), Ok(()));
    assert!(alone(least - 1).expect_err("too short").contains(&format!("{slot} ticks for an actor's slot")));
}

#[test]
fn the_base_game_on_the_new_ground_passes() {
    let folder = mork_test_support::content::compiled("new-ground");
    let shared = SharedContent::load(&folder).expect("the set's shared content loads");
    let loaded = ServerLocal::load(&folder, &shared).expect("the set loads");
    assert_eq!(check(&loaded.server.config()), Ok(()));
}

/// The sim holds chunks as far as it reaches, however short the view: a player who stands still has asked for
/// every square the residency would hold a chunk of. The reach is held in whole chunks, and asked from so.
#[test]
fn a_reach_wider_than_the_view_is_asked_for_too() {
    let content = test_options(|content| {
        content.world.view_distance.horizontal_m = 8;
        // Twenty-six and a half chunks, so twenty-seven are held.
        content.world.sim_reach.horizontal_m = 212;
    })
    .content;
    let asked = |short_of_the_border: i64| -> BTreeSet<At> {
        let mut table = Table::new(&content);
        let at = [SIDE - short_of_the_border, SIDE / 2];
        table.settle(1, std::iter::once(Asker { number: 0, player: true, at }));
        table.held().iter().map(|held| (held.square[0], held.square[1])).collect()
    };
    // 200 m short of a border: past what 8 m of view and the margin ask, within what the reach holds.
    let (at, edge) = ([SIDE - 400, SIDE / 2], i64::try_from(EDGE).expect("small"));
    let held = asked(400);
    let reach = i64::from(content.world.sim_reach_chunks().0);
    // The residency holds the chunks this many from the player's, along each axis.
    let square = |chunk: i64| (chunk * edge).div_euclid(SIDE);
    for x in -reach..=reach {
        for z in -reach..=reach {
            let [x, z] = [at[0].div_euclid(edge) + x, at[1].div_euclid(edge) + z].map(square);
            assert!(held.contains(&(x, z)), "a chunk of {:?} is held and nobody asked for it", (x, z));
        }
    }
    assert!(held.contains(&(1, 0)), "the reach crosses the border");
    // The whole chunks' 216 m and the 184 m beyond, to the voxel: 800 of them.
    assert!(asked(800).contains(&(1, 0)), "the reach is not rounded up to whole chunks");
    assert!(!asked(801).contains(&(1, 0)), "asked from farther than the reach and the margin");
}

#[test]
fn the_table_keeps_step_with_a_plain_one_over_every_case() {
    let content = test_options(|content| {
        content.capacity.actors = u32::try_from(BODIES).expect("small");
        content.world.view_distance.horizontal_m = 184;
    })
    .content;
    let mut table = Table::new(&content);
    let mut plain = Plain::default();
    let (mut who, mut ways, mut draws) = (BTreeMap::new(), [[0; 2]; BODIES], Draws(1));
    // Every so often everyone stands at a corner, the table full, and then they all go elsewhere at once.
    let (mut scene, mut players, mut tick) = (None::<u64>, 0, 0);
    for step in 0..TICKS {
        tick += if scene.is_none() && draws.below(40) == 0 { 2 + draws.below(9) } else { 1 };
        let arrived: Vec<(At, bool)> = std::iter::from_fn(|| table.take_due(tick))
            .map(|due| ((due.square[0], due.square[1]), due.wanted))
            .collect();
        assert_eq!(arrived, plain.arrivals(tick), "arrivals at tick {tick}");
        if step % 500 == 100 {
            (scene, players) = (Some(0), draws.below(1 << BODIES));
            who = corners(0, players);
        }
        let mut full = false;
        match &mut scene {
            None => wander(&mut who, &mut ways, &mut draws),
            // Elsewhere once three are being built.
            Some(held @ 0..1000) if *held >= 10 && plain.building() == 3 => {
                who = corners(6, players);
                (*held, full) = (1000, true);
            }
            // Back again before those abandoned are due, every other time; else on until they are dropped.
            Some(held @ 1000) => {
                if step % 1000 < 500 {
                    who = corners(0, players);
                }
                *held += 1;
            }
            Some(held @ 1010) => {
                *held += 1;
                scene = None;
            }
            Some(held) => *held += 1,
        }
        let askers = who.iter().map(|(&number, body)| Asker { number, player: body.player, at: body.at });
        table.settle(tick, askers);
        plain.settle(tick, &who);
        plain.cases.full_table_changed_with_three_abandoned +=
            u32::from(full && plain.abandoned() == 3 && plain.squares.len() == slots(BODIES));
        let handed = table.hand_out(tick).map(|(_, square)| (square[0], square[1]));
        assert_eq!(handed, plain.hand_out(tick), "the hand-out at tick {tick}");
        assert_eq!(told(&table), said(&plain), "the table after tick {tick}");
    }
    let Cases {
        kept_past_asking,
        left_as_another_came,
        class_changed_by_the_hand_out,
        equal_ages_at_a_hand_out,
        full_table_changed_with_three_abandoned,
        abandoned_asked_again,
        abandoned_dropped,
        two_due_at_once,
        player_went_ahead_of_an_older_mob_s,
    } = plain.cases;
    for (case, came_up) in [
        ("a row kept past the asking distance", kept_past_asking),
        ("a square left by one as another came", left_as_another_came),
        ("a class that changed between the ask and the hand-out", class_changed_by_the_hand_out),
        ("equal ages at a hand-out", equal_ages_at_a_hand_out),
        ("a full table that changed with three abandoned builds out", full_table_changed_with_three_abandoned),
        ("an abandoned square asked for again before it was due", abandoned_asked_again),
        ("an abandoned square dropped when due", abandoned_dropped),
        ("two squares due at one tick", two_due_at_once),
        ("a player's square ahead of an older one of a mob's", player_went_ahead_of_an_older_mob_s),
    ] {
        assert!(came_up >= 10, "{case} came up {came_up} times");
    }
}
