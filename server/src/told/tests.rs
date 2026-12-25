#![allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)] // small counts, and a random pick of a few

use mork_core::protocol::Deed;
use mork_core::told::expiry_ticks;

use super::*;
use crate::actors::{Actor, Done, Reach, Stance};

const TICK_HZ: u32 = 30;
const HORIZON_M: f32 = 1000.0;
/// The shorter turn and the distance that makes a hunter close, as the content has them.
const TURN: u32 = 3;
const CLOSE_M: f32 = 6.0;
/// The class bytes the tests' budgets are chosen to leave: what a tick holds of floor records and departures beside
/// the reserved ones.
const CLASS_BYTES: usize = 770;

/// The bytes of a tick that leave `class` of class bytes beside the reservation of `parts` parts and `others`.
fn bytes_for_class(parts: usize, others: usize, class: usize) -> u32 {
    u32::try_from(Budget::reservation_of(parts, others) + class).expect("a few bytes")
}

/// The defaults' two parts and sixteen others, with the class the tests were written for.
fn defaults_bytes() -> u32 {
    bytes_for_class(2, 16, CLASS_BYTES)
}

/// A table, the interest and the sender of one client, and what a client that heard every datagram knows.
struct Rig {
    table: ActorTable,
    interest: Interest,
    sender: Sender,
    out: Outbox,
    budget: Budget,
    own: ActorHandle,
    horizon_m: f32,
    /// The tick the next plan is for, and how many plans there have been.
    tick: u64,
    issued: usize,
    /// The issued plan each slot was last heard at, until a departure removes it.
    heard: Vec<Option<usize>>,
    /// What each tick sent of departures, as the tick, slot and the departure's own tick.
    sent_departures: Vec<(u64, u16, u64)>,
    /// The bytes of every tick, and the actors the plans shed and the candidates they exhausted.
    bytes: Vec<usize>,
    shed: usize,
    exhausted: usize,
    /// The class each plan served.
    served: Vec<u8>,
    /// Every record of every tick, to tell two runs apart.
    trace: Vec<(u64, u16, u64)>,
    /// Whether the actor in each slot hunts the client's player, and how near a hunter is close: nobody is, and no
    /// distance, unless a test says so.
    hunting: Vec<bool>,
    close_hunter_m: f32,
    /// Whether the actor in each slot is another player, and how near a player is near: none is, and no distance,
    /// unless a test says so.
    players: Vec<bool>,
    near_player_m: f32,
    /// The tick each slot's word was last sent, whatever sent it, and whether that was a repeat between turns.
    last_word: Vec<Option<(u64, bool)>>,
    /// The repeats of all ticks, and the turn's words that followed a repeat sooner than a turn.
    repeats: usize,
    soon_after_a_repeat: usize,
    /// How many of a wandering crowd begin a swing each tick, none unless a test says so; and the ticks that left a
    /// soon actor's swing for a later one.
    swinging: usize,
    waited: usize,
    /// What the schedule made of each tick: the kinds, the classes, the departures and the parts, the untold and the
    /// shed.
    schedule: Vec<Scheduled>,
}

/// What the schedule made of one tick, which a repeat between turns must leave as it is.
#[derive(PartialEq, Eq, Debug)]
struct Scheduled {
    kind: Vec<Kind>,
    class: Vec<u8>,
    departures: Vec<(u16, u64)>,
    parts: usize,
    untold: usize,
    shed: usize,
}

fn actor_at(x: f32) -> Actor {
    let position = MorkPosition { chunk: [0; 3], offset: [x, 0.0, 0.0] };
    Actor::new(0, ActorState { position, ..ActorState::default() })
}

impl Rig {
    fn new(capacity: usize, others: u32, bytes: u32) -> Self {
        Self::at_rate(TICK_HZ, capacity, others, bytes)
    }

    fn at_rate(tick_hz: u32, capacity: usize, others: u32, bytes: u32) -> Self {
        let budget = Budget::derive(tick_hz, u32::try_from(capacity).expect("fits"), others, bytes).expect("budget");
        let expiry = expiry_ticks(tick_hz, 2, 100).expect("expiry");
        let mut table = ActorTable::new(capacity, expiry);
        let own = table.spawn(actor_at(0.0)).expect("room");
        Self {
            interest: Interest::new(capacity),
            sender: Sender::new(budget, expiry, TURN, capacity),
            out: Outbox::new(&budget),
            table,
            budget,
            own,
            horizon_m: HORIZON_M,
            tick: 0,
            issued: 0,
            heard: vec![None; capacity],
            sent_departures: Vec::new(),
            bytes: Vec::new(),
            shed: 0,
            exhausted: 0,
            served: Vec::new(),
            trace: Vec::new(),
            hunting: vec![false; capacity],
            close_hunter_m: 0.0,
            players: vec![false; capacity],
            near_player_m: 0.0,
            last_word: vec![None; capacity],
            repeats: 0,
            soon_after_a_repeat: 0,
            swinging: 0,
            waited: 0,
            schedule: Vec::new(),
        }
    }

    /// Makes the actors of `handles` hunt the client's player, close within `CLOSE_M`.
    fn hunt(&mut self, handles: &[ActorHandle]) {
        self.close_hunter_m = CLOSE_M;
        for handle in handles {
            self.hunting[usize::from(handle.id)] = true;
        }
    }

    /// `count` others, the nearest 0.1 m from the own actor and each next 2 cm farther; the first spawned is
    /// the nearest.
    fn crowd(&mut self, count: usize) -> Vec<ActorHandle> {
        (0..count).map(|index| self.spawn(0.1 + index as f32 * 0.02)).collect()
    }

    /// The actor of `handle` begins a swing in the tick the next plan is for.
    fn swing(&mut self, handle: ActorHandle) {
        let tick = self.tick;
        self.table.get_mut(handle).expect("an actor").last_deed = Some(Done { deed: Deed::Bash, tick });
    }

    /// Whether the last tick told the actor of `handle`.
    fn heard_last(&self, handle: ActorHandle) -> bool {
        self.heard[usize::from(handle.id)] == Some(self.issued - 1)
    }

    /// The floor members among `handles` that nothing but a swing makes due in the next tick: their word is less
    /// than a turn old and its class is another.
    fn not_due(&self, handles: &[ActorHandle]) -> Vec<ActorHandle> {
        let next = self.sender.served();
        let fresh = |of: ActorHandle| self.tick - self.sender.sent[usize::from(of.id)] < u64::from(TURN);
        handles
            .iter()
            .copied()
            .filter(|&of| self.kind(of) == Kind::Floor && self.class_of(of) != next && fresh(of))
            .collect()
    }

    fn spawn(&mut self, x: f32) -> ActorHandle {
        self.table.spawn(actor_at(x)).expect("room")
    }

    fn move_to(&mut self, handle: ActorHandle, x: f32) {
        if let Some(actor) = self.table.get_mut(handle) {
            actor.state.position.offset[0] = x;
        }
    }

    fn kind(&self, handle: ActorHandle) -> Kind {
        self.sender.kind[usize::from(handle.id)]
    }

    fn class_of(&self, handle: ActorHandle) -> u8 {
        self.sender.class[usize::from(handle.id)]
    }

    /// The class the next plan serves.
    fn next_class(&self) -> usize {
        self.sender.turn
    }

    /// Tells one tick and holds what the client hears of it, judging it by the told wire's guarantees.
    fn step(&mut self) -> Plan {
        self.step_over(0)
    }

    /// Tells the tick after `skipped` periods the clock ran over.
    fn step_over(&mut self, skipped: u64) -> Plan {
        self.tick += skipped;
        let (tick, issued) = (self.tick, self.issued);
        (self.tick, self.issued) = (tick + 1, issued + 1);
        self.table.begin_tick(tick);
        let reach = Reach {
            horizontal: self.horizon_m,
            vertical: 100.0,
            near_player: self.near_player_m,
            close_hunter: self.close_hunter_m,
        };
        let (hunting, players) = (&self.hunting, &self.players);
        self.interest.rank(&self.table, self.own, reach, |handle| {
            let slot = usize::from(handle.id);
            if players[slot] {
                Stance::Player
            } else if hunting[slot] {
                Stance::Hunter
            } else {
                Stance::Other
            }
        });
        let served = self.sender.served();
        self.served.push(served);
        let plan = self.sender.plan(tick, &self.table, &self.interest, self.own, &mut self.out);
        self.shed += plan.shed;
        self.exhausted += plan.exhausted;
        self.bytes.push(plan.layout.bytes);
        assert!(
            plan.layout.bytes <= self.budget.bytes(),
            "tick {tick}: {} bytes of {}",
            plan.layout.bytes,
            self.budget.bytes()
        );
        let mut told_now = Vec::new();
        let (mut repeats, mut gone) = (0, Vec::new());
        for index in 0..plan.layout.used {
            let (actors, departures) = self.out.part(&plan.layout, index);
            let (actors, departures) = (actors.to_vec(), departures.to_vec());
            for actor in &actors {
                let slot = usize::from(actor.id);
                if let Some(before) = self.heard[slot] {
                    let gap = issued - before;
                    assert!(gap <= self.budget.interval(), "tick {tick}: slot {slot} unheard for {gap} issued ticks");
                }
                assert!(!told_now.iter().any(|&(told, _)| told == actor.id), "tick {tick}: slot {slot} twice");
                if actor.id != self.own.id {
                    repeats += usize::from(self.word(tick, slot, served));
                }
                told_now.push((actor.id, index));
                self.trace.push((tick, actor.id, u64::from(actor.incarnation)));
                self.heard[slot] = Some(issued);
            }
            for departure in &departures {
                let slot = usize::from(departure.slot);
                assert!(tick - departure.tick <= self.sender.expiry, "tick {tick}: a departure past E_t");
                self.sent_departures.push((tick, departure.slot, departure.tick));
                gone.push((departure.slot, departure.tick));
                self.trace.push((tick, departure.slot, departure.tick + (1 << 40)));
                if self.heard[slot].is_some() {
                    self.heard[slot] = None;
                }
            }
        }
        assert_eq!(plan.repeated, repeats, "tick {tick}: the repeats are counted");
        self.repeats += repeats;
        let (kind, class) = (self.sender.kind.to_vec(), self.sender.class.to_vec());
        let (parts, untold, shed) = (plan.layout.used, plan.untold, plan.shed);
        self.schedule.push(Scheduled { kind, class, departures: gone, parts, untold, shed });
        self.judge(tick, &plan, &told_now);
        self.judge_left(tick, &plan);
        plan
    }

    /// Holds what the tick left waiting to what the client has heard, and to there being no room for it.
    fn judge_left(&mut self, tick: u64, plan: &Plan) {
        let left = self.sender.left(tick, &self.table, &self.interest, &plan.layout, &self.out);
        let waiting = self
            .interest
            .soon()
            .iter()
            .filter(|&&id| {
                let slot = usize::from(id);
                let deed = self.table.occupant(id).and_then(|(_, actor)| actor.last_deed);
                deed.is_some_and(|done| {
                    self.heard[slot].is_none() || self.last_word[slot].is_none_or(|(at, _)| at < done.tick)
                })
            })
            .count();
        assert_eq!(usize::from(left.waiting), waiting, "tick {tick}: the deeds left waiting are counted");
        assert!(!left.room || waiting == 0, "tick {tick}: {waiting} soon actors' deeds wait while the tick has room");
        self.waited += usize::from(waiting > 0);
    }

    /// Holds the word of `slot` sent at `tick`, and whether it is a repeat: neither one of the every-tick ones nor
    /// of the served class nor a first telling. A repeat is never of an actor sent less than a turn before.
    fn word(&mut self, tick: u64, slot: usize, served: u8) -> bool {
        let scheduled = self.sender.kind[slot] == Kind::Every
            || self.sender.class[slot] == served
            || self.sender.since[slot] == tick;
        let repeat = !scheduled;
        if let Some((before, was_repeat)) = self.last_word[slot] {
            let age = tick - before;
            if repeat {
                assert_eq!(self.sender.kind[slot], Kind::Floor, "tick {tick}: slot {slot} repeated off the floor");
                let id = u16::try_from(slot).expect("a slot number fits");
                let deed = self.table.occupant(id).and_then(|(_, actor)| actor.last_deed);
                assert!(
                    age >= u64::from(TURN) || deed.is_some_and(|done| done.tick > before),
                    "tick {tick}: slot {slot} repeated {age} ticks after its word"
                );
                assert!(
                    self.interest.soon().iter().any(|&id| usize::from(id) == slot),
                    "tick {tick}: slot {slot} repeated, which nothing names"
                );
            } else if was_repeat && age < u64::from(TURN) {
                self.soon_after_a_repeat += 1;
            }
        }
        self.last_word[slot] = Some((tick, repeat));
        repeat
    }

    fn judge(&self, tick: u64, plan: &Plan, told_now: &[(u16, usize)]) {
        let (interval, class_bytes) = (self.budget.interval(), self.budget.class_bytes());
        for class in 0..interval {
            let members =
                self.sender.class.iter().zip(self.sender.kind.iter()).filter(|(c, _)| usize::from(**c) == class);
            let charge: usize = members
                .map(|(_, kind)| match kind {
                    Kind::Floor => ACTOR_BYTES,
                    Kind::Departing => DEPARTURE_BYTES,
                    _ => 0,
                })
                .sum();
            assert_eq!(charge, self.sender.charge[class], "tick {tick}: class {class}'s charge is what it holds");
            assert!(charge <= class_bytes, "tick {tick}: class {class} holds {charge} of {class_bytes}");
        }
        assert_eq!(told_now[0], (self.own.id, 0), "tick {tick}: the own actor leads part 0");
        let others = self.interest.order();
        for (slot, kind) in self.sender.kind.iter().enumerate() {
            let heard = self.heard[slot];
            match kind {
                Kind::Floor => {
                    let heard = heard.expect("a floor member has been heard");
                    let waited = self.issued - 1 - heard;
                    assert!(waited < interval, "tick {tick}: slot {slot} is due, unheard for {waited} issued ticks");
                }
                Kind::Every => {
                    assert_eq!(heard, Some(self.issued - 1), "tick {tick}: slot {slot} is told every tick");
                    assert!(
                        told_now.iter().any(|&(told, part)| usize::from(told) == slot && part == 0),
                        "tick {tick}: slot {slot} is among part 0's"
                    );
                }
                _ => {}
            }
        }
        let floor = self.sender.kind.iter().filter(|&&kind| kind == Kind::Floor).count();
        let every = self.sender.kind.iter().filter(|&&kind| kind == Kind::Every).count();
        assert!(every <= self.budget.others(), "tick {tick}: {every} told every tick");
        assert_eq!(plan.told, 1 + every + floor, "tick {tick}: the told set is what the plan counts");
        assert_eq!(plan.untold, others.len() - every - floor, "tick {tick}: the rest of the interest is untold");
        assert!(plan.exhausted <= plan.untold, "tick {tick}: exhausted candidates are untold");
        let best = others.len().min(self.budget.others());
        assert!(
            every == best || plan.untold > 0,
            "tick {tick}: the K best are told every tick unless the packed tick deferred them"
        );
    }

    fn run(&mut self, ticks: u64) {
        for _ in 0..ticks {
            self.step();
        }
    }

    /// The departures of `slot` sent from `from`.
    fn departures_of(&self, slot: u16, from: u64) -> Vec<(u64, u64)> {
        self.sent_departures
            .iter()
            .filter(|(tick, of, _)| *of == slot && *tick >= from)
            .map(|(tick, _, dep)| (*tick, *dep))
            .collect()
    }
}

#[test]
fn the_own_actor_and_the_best_are_told_every_tick_and_each_other_in_its_class_s_turn() {
    let mut rig = Rig::new(64, 16, defaults_bytes());
    let crowd = rig.crowd(40);
    rig.run(45);
    for handle in &crowd {
        assert!(rig.heard[usize::from(handle.id)].is_some(), "slot {} was told", handle.id);
    }
    let plan = rig.step();
    assert_eq!((plan.untold, plan.overloaded, plan.shed, plan.told), (0, false, 0, 1 + 40));
    let floor: Vec<_> = crowd.iter().filter(|handle| rig.kind(**handle) == Kind::Floor).collect();
    assert_eq!((floor.len(), crowd.len() - floor.len()), (24, 16), "the best 16 are told every tick");
    let mut turns = vec![0; rig.budget.interval()];
    for handle in floor {
        turns[usize::from(rig.class_of(*handle))] += 1;
    }
    assert!(turns.iter().all(|&members| members <= 2), "the floor is spread over the classes: {turns:?}");
}

#[test]
fn an_actor_that_is_gone_is_a_departure_repeated_with_its_own_tick_until_the_horizon_ends() {
    let mut rig = Rig::new(64, 16, defaults_bytes());
    let crowd = rig.crowd(30);
    rig.run(20);
    let leaving = crowd[29];
    assert_eq!(rig.kind(leaving), Kind::Floor);
    let class = rig.class_of(leaving);
    assert!(rig.table.despawn(leaving));
    let gone = rig.tick;
    rig.run(60);
    let sent = rig.departures_of(leaving.id, gone);
    assert!(sent.iter().all(|&(_, dep)| dep == gone), "each repeat keeps the tick the actor left at: {sent:?}");
    assert!(sent.iter().all(|&(tick, _)| tick <= gone + 48), "none after E_t: {sent:?}");
    assert!(sent.len() >= 3, "at least L + 1 = 3 sends in the horizon: {sent:?}");
    let turns = sent.iter().filter(|&&(tick, _)| tick % 15 == u64::from(class)).count();
    assert!(turns >= sent.len() - 1, "the sends are in the class's turn, bar one early at the start: {sent:?}");
    assert_eq!(rig.heard[usize::from(leaving.id)], None, "the client forgot it");
    assert_eq!(rig.kind(leaving), Kind::Untold, "and the sender has done with it");
    assert_eq!(rig.sender.charge.iter().sum::<usize>(), 13 * ACTOR_BYTES, "nothing of it is charged");
}

#[test]
fn an_actor_told_again_ends_its_departure_and_is_heard() {
    let mut rig = Rig::new(64, 16, defaults_bytes());
    let crowd = rig.crowd(30);
    rig.run(20);
    let wanderer = crowd[29];
    rig.move_to(wanderer, 2000.0);
    rig.step();
    assert_eq!(rig.kind(wanderer), Kind::Departing);
    rig.run(5);
    rig.move_to(wanderer, 1.0);
    let back = rig.tick;
    rig.run(20);
    assert_eq!(rig.kind(wanderer), Kind::Floor);
    assert!(rig.heard[usize::from(wanderer.id)].is_some(), "it is heard again");
    let late = rig.departures_of(wanderer.id, back + 1);
    assert!(late.is_empty(), "a departure ends when the actor is told again: {late:?}");
}

#[test]
fn a_nearer_arrival_takes_a_place_among_the_best_and_the_one_it_displaces_joins_the_floor() {
    let mut rig = Rig::new(64, 16, defaults_bytes());
    let crowd = rig.crowd(30);
    rig.run(20);
    let (displaced, arrival) = (crowd[15], crowd[29]);
    assert_eq!((rig.kind(displaced), rig.kind(arrival)), (Kind::Every, Kind::Floor));
    let class = rig.class_of(arrival);
    rig.move_to(arrival, 0.01);
    rig.step();
    assert_eq!((rig.kind(displaced), rig.kind(arrival)), (Kind::Floor, Kind::Every));
    assert_eq!(rig.class_of(displaced), class, "the displaced takes the class the promoted leaves");
    rig.run(20);
}

#[test]
fn simultaneous_swaps_pair_the_best_with_the_best() {
    let mut rig = Rig::new(64, 16, defaults_bytes());
    let crowd = rig.crowd(30);
    rig.run(40);
    let (first, second) = (crowd[16], crowd[17]);
    let (class_first, class_second) = (rig.class_of(first), rig.class_of(second));
    assert_ne!(class_first, class_second);
    rig.move_to(first, 0.005);
    rig.move_to(second, 0.006);
    rig.step();
    let (higher, lower) = (crowd[14], crowd[15]);
    assert_eq!((rig.kind(first), rig.kind(second)), (Kind::Every, Kind::Every));
    assert_eq!((rig.class_of(higher), rig.class_of(lower)), (class_first, class_second));
    rig.run(20);
}

#[test]
fn a_promotion_a_candidate_takes_the_seat_of_stays_on_the_floor_in_its_class() {
    let mut rig = Rig::new(64, 16, defaults_bytes());
    let crowd = rig.crowd(30);
    rig.run(40);
    // A K member leaves, which would promote the best of the floor; a nearer arrival takes the seat instead.
    let (leaving, promoted) = (crowd[0], crowd[16]);
    let class = rig.class_of(promoted);
    assert_eq!(rig.kind(promoted), Kind::Floor);
    assert!(rig.table.despawn(leaving));
    let arrival = rig.spawn(0.01);
    rig.step();
    assert_eq!((rig.kind(arrival), rig.kind(leaving)), (Kind::Every, Kind::Departing));
    assert_eq!((rig.kind(promoted), rig.class_of(promoted)), (Kind::Floor, class), "it keeps its class");
    rig.run(20);
}

/// A rig of `others` actors told long enough that every class holds what it can.
fn settled(capacity: usize, others: usize) -> (Rig, Vec<ActorHandle>) {
    let mut rig = Rig::new(capacity, 16, defaults_bytes());
    let crowd = rig.crowd(others);
    rig.run(120);
    (rig, crowd)
}

#[test]
fn what_the_classes_cannot_hold_stays_untold_counted_as_exhausted_and_the_worst_ranked_are_the_ones() {
    // 16 told every tick and 21 a class of 15: 331 told of 380.
    let (mut rig, crowd) = settled(400, 380);
    let plan = rig.step();
    assert_eq!((plan.told, plan.untold, plan.shed), (1 + 16 + 315, 380 - 331, 0));
    assert_eq!(plan.exhausted, plan.untold, "none of them waits for a tick with room: the classes have none");
    assert!(!plan.overloaded, "nothing was shed, only left out");
    for handle in &crowd[..331] {
        assert_ne!(rig.kind(*handle), Kind::Untold, "slot {} ranks well enough", handle.id);
    }
    for handle in &crowd[331..] {
        assert_eq!(rig.kind(*handle), Kind::Untold, "slot {} does not", handle.id);
    }
}

#[test]
fn overload_sheds_the_lowest_ranked_as_counted_departures_and_says_so() {
    let (mut rig, crowd) = settled(400, 331);
    assert_eq!(rig.step().untold, 0);
    // Three nearer than any: each takes a place among the best, and three of the floor have to go.
    let arrivals: Vec<_> = (0..3).map(|index| rig.spawn(0.01 + index as f32 * 0.001)).collect();
    let mut sheds = 0;
    let mut flagged = false;
    for _ in 0..3 {
        let plan = rig.step();
        sheds += plan.shed;
        flagged |= plan.overloaded;
    }
    assert_eq!(sheds, 3, "each is a counted departure");
    assert!(flagged, "and the tick says that overload left actors out");
    for handle in &arrivals {
        assert_eq!(rig.kind(*handle), Kind::Every);
    }
    let last = crowd.len() - 1;
    for handle in &crowd[last - 2..] {
        assert_ne!(rig.kind(*handle), Kind::Floor, "the farthest, slot {}, went first", handle.id);
        assert_ne!(rig.kind(*handle), Kind::Every);
    }
    let held = crowd.iter().filter(|handle| rig.kind(**handle) == Kind::Floor).count();
    assert_eq!(held, 315, "and the classes are as full as they were");
    rig.run(60);
    let plan = rig.step();
    assert_eq!((plan.untold, plan.overloaded), (3, true), "the shed stay out for as long as they are in interest");
    assert!(rig.sender.shed[usize::from(crowd[last].id)]);
}

#[test]
fn an_arrival_that_outranks_a_member_of_a_full_floor_replaces_it_when_the_packed_tick_can_take_it() {
    let (mut rig, crowd) = settled(400, 331);
    let lowest = crowd[330];
    let class = rig.class_of(lowest);
    // Between two members of the floor: above the lowest, below the best.
    let arrival = rig.spawn(0.1 + 300.5 * 0.02);
    let mut deferred = 0;
    while rig.kind(arrival) == Kind::Untold {
        let served = rig.next_class();
        let plan = rig.step();
        if rig.kind(arrival) == Kind::Untold {
            assert_ne!(served, usize::from(class), "the class of the member to give way can take it");
            assert_eq!((plan.untold, plan.exhausted, plan.shed), (1, 0, 0), "it waits, nothing shed for it");
            deferred += 1;
        } else {
            assert_eq!((plan.untold, plan.shed), (1, 1), "the member below it is shed, and in interest still");
            assert_eq!(
                plan.layout.bytes,
                Budget::reservation_of(2, 16) + 21 * ACTOR_BYTES + DEPARTURE_BYTES,
                "the tick of a replacement: R + 20 records + a departure + the new"
            );
        }
        assert!(deferred < 15, "a full floor does not lock out the arrival");
    }
    assert_eq!((rig.kind(arrival), rig.class_of(arrival)), (Kind::Floor, class));
    assert_eq!(rig.kind(lowest), Kind::Departing, "the member below it gave way");
}

#[test]
fn a_first_telling_the_packed_tick_has_no_room_for_waits_for_a_tick_that_has() {
    let (mut rig, crowd) = settled(400, 331);
    let emptied: Vec<_> =
        crowd.iter().filter(|handle| rig.kind(**handle) == Kind::Floor && rig.class_of(**handle) == 7).collect();
    assert_eq!(emptied.len(), 21);
    for handle in &emptied[..10] {
        assert!(rig.table.despawn(**handle));
    }
    while rig.tick % 15 != 3 {
        rig.step();
    }
    let newcomer = rig.spawn(9.0);
    let plan = rig.step();
    assert_eq!((plan.untold, plan.exhausted, plan.shed), (1, 0, 0), "tick 3 serves a full class, which has no room");
    assert_eq!(rig.kind(newcomer), Kind::Untold);
    let mut turn = 0;
    while rig.kind(newcomer) == Kind::Untold {
        assert_eq!(rig.step().shed, 0);
        turn += 1;
        assert!(turn <= 15, "a class's turn comes within the floor interval");
    }
    assert_eq!((rig.kind(newcomer), rig.class_of(newcomer)), (Kind::Floor, 7), "it joined the class with room");
}

#[test]
fn a_re_telling_the_packed_tick_has_no_room_for_leaves_its_departure_repeats_running() {
    let (mut rig, crowd) = settled(400, 331);
    let emptied: Vec<_> =
        crowd.iter().filter(|handle| rig.kind(**handle) == Kind::Floor && rig.class_of(**handle) == 7).collect();
    for handle in &emptied[..10] {
        assert!(rig.table.despawn(**handle));
    }
    let wanderer = *emptied[10];
    while rig.tick % 15 != 2 {
        rig.step();
    }
    rig.move_to(wanderer, 9000.0);
    rig.step();
    assert_eq!(rig.kind(wanderer), Kind::Departing);
    let (since, charge) = (rig.sender.since[usize::from(wanderer.id)], rig.sender.charge.clone());
    // It comes back as a full class is served: class 7 has room, the packed tick has none.
    while rig.tick % 15 != 5 {
        rig.step();
    }
    rig.move_to(wanderer, 0.1 + 330.0 * 0.02);
    let plan = rig.step();
    assert_eq!((plan.untold, plan.exhausted), (1, 0), "it waits");
    assert_eq!(rig.kind(wanderer), Kind::Departing, "its departure goes on");
    assert_eq!(rig.sender.since[usize::from(wanderer.id)], since);
    assert_eq!(rig.sender.charge[7], charge[7], "and its bytes are held");
    let mut turn = 0;
    while rig.kind(wanderer) == Kind::Departing {
        rig.step();
        turn += 1;
        assert!(turn <= 15);
    }
    assert!(rig.heard[usize::from(wanderer.id)].is_some());
}

#[test]
fn a_departure_burst_beside_a_full_class_stays_within_the_bytes_and_is_heard_the_horizon_through() {
    let (mut rig, crowd) = settled(400, 331);
    let leaving: Vec<_> = crowd.iter().filter(|handle| rig.kind(**handle) == Kind::Floor).take(223).collect();
    assert_eq!(leaving.len(), 223);
    for handle in &leaving {
        rig.move_to(**handle, 9000.0);
    }
    let gone = rig.tick;
    rig.run(60);
    assert!(rig.bytes.iter().all(|&bytes| bytes <= usize::try_from(defaults_bytes()).expect("fits")));
    for handle in leaving {
        let sent = rig.departures_of(handle.id, gone);
        assert!(sent.len() >= 3, "slot {} is told gone at least L + 1 times: {sent:?}", handle.id);
        assert_eq!(rig.kind(*handle), Kind::Untold);
    }
}

#[test]
fn an_unplaced_demotion_is_shed_as_a_departure_and_never_subtracts_what_it_never_had() {
    // N = 2, K = 3, Q = 48, C = 7: the load passes (3 x 3 = 9 <= 12).
    let mut rig = Rig::at_rate(4, 7, 3, bytes_for_class(1, 3, 48));
    assert_eq!((rig.budget.interval(), rig.budget.class_bytes()), (2, 48));
    let old = rig.crowd(3);
    rig.run(10);
    for handle in &old {
        assert_eq!(rig.kind(*handle), Kind::Every);
    }
    let arrivals: Vec<_> = (0..3).map(|index| rig.spawn(0.01 + index as f32 * 0.001)).collect();
    let plan = rig.step();
    assert_eq!((plan.shed, plan.untold), (1, 1), "the lowest is shed, and in interest still");
    for handle in &arrivals {
        assert_eq!(rig.kind(*handle), Kind::Every);
    }
    assert_eq!((rig.kind(old[0]), rig.kind(old[1]), rig.kind(old[2])), (Kind::Floor, Kind::Floor, Kind::Departing));
    assert_eq!(rig.sender.charge.to_vec(), vec![39, 36], "the two placed, the lowest a departure of 3");
    rig.run(20);
}

#[test]
fn a_class_cursor_serves_each_class_in_turn_across_skipped_periods() {
    let mut rig = Rig::new(64, 16, defaults_bytes());
    rig.crowd(40);
    rig.run(30);
    for round in 0..80 {
        // Every fourth tick the clock runs over two periods, some of them a due class's.
        rig.step_over(if round % 4 == 3 { 2 } else { 0 });
    }
    let interval = rig.budget.interval();
    for pair in rig.served.windows(2) {
        assert_eq!((usize::from(pair[0]) + 1) % interval, usize::from(pair[1]), "a class turn was skipped");
    }
    let plan = rig.step();
    assert_eq!(plan.untold, 0, "and every floor member was heard within its interval of issued ticks");
}

/// A deterministic run of moving, arriving and leaving actors, over tight bytes so that overload happens.
fn wandering(seed: u64, capacity: usize, crowd: usize, ticks: u64) -> Rig {
    wander(Rig::new(capacity, 16, defaults_bytes()), seed, crowd, ticks)
}

/// `wandering` over a rig already set up.
fn wander(mut rig: Rig, seed: u64, crowd: usize, ticks: u64) -> Rig {
    let mut state = seed;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let mut crowd = rig.crowd(crowd);
    for _ in 0..ticks {
        for _ in 0..4 {
            let pick = (next() % crowd.len() as u64) as usize;
            match next() % 6 {
                0 => {
                    if rig.table.despawn(crowd[pick])
                        && let Ok(arrival) = rig.table.spawn(actor_at((next() % 400) as f32 * 0.01))
                    {
                        crowd[pick] = arrival;
                    }
                }
                1 | 2 => rig.move_to(crowd[pick], (next() % 4000) as f32 * 0.01),
                _ => {
                    let at = rig.table.get(crowd[pick]).map_or(0.0, |actor| actor.state.position.offset[0]);
                    rig.move_to(crowd[pick], at + 0.05);
                }
            }
        }
        if rig.tick == 150 {
            rig.horizon_m = 6.0;
        }
        if rig.tick == 220 {
            rig.horizon_m = HORIZON_M;
        }
        for _ in 0..rig.swinging {
            let swinger = crowd[(next() % crowd.len() as u64) as usize];
            if rig.table.get(swinger).is_some() {
                rig.swing(swinger);
            }
        }
        rig.step();
    }
    rig
}

#[test]
fn the_guarantees_hold_through_arrivals_departures_and_a_shrinking_interest_and_the_same_run_gives_the_same_sends() {
    let (first, second) =
        (wandering(0x9E37_79B9_7F4A_7C15, 120, 90, 300), wandering(0x9E37_79B9_7F4A_7C15, 120, 90, 300));
    assert_eq!(first.trace, second.trace, "the sends are deterministic");
    assert!(first.bytes.iter().all(|&bytes| bytes <= usize::try_from(defaults_bytes()).expect("fits")));
    assert!(first.bytes.iter().any(|&bytes| bytes > 1400), "the run fills ticks");
    assert_ne!(first.trace, wandering(7, 120, 90, 300).trace, "and are of the run");
}

/// 400 others, more than the classes hold (331) and told long enough to fill them, then a nearer arrival each
/// tick, each displacing one of the best and so a floor member, some of them leaving again, and
/// at last many of the crowd leaving at once. All hunt the client's player, close within `close_hunter_m` of it.
fn crowded_past_the_classes(close_hunter_m: f32) -> Rig {
    let mut rig = Rig::new(560, 16, defaults_bytes());
    rig.hunting = vec![true; 560];
    rig.close_hunter_m = close_hunter_m;
    let crowd = rig.crowd(400);
    rig.run(120);
    let mut arrivals = Vec::new();
    for index in 0..120 {
        arrivals.push(rig.spawn(0.09 - index as f32 * 0.0005));
        if index % 3 == 2 {
            assert!(rig.table.despawn(arrivals.swap_remove(index / 2)));
        }
        rig.step();
    }
    // Many leave at once, just after the last was shed: there is room again, and those outside come in.
    for &gone in &crowd[20..250] {
        assert!(rig.table.despawn(gone));
    }
    rig.run(120);
    rig
}

#[test]
fn the_guarantees_hold_past_the_range_where_nothing_is_shed_and_the_same_run_gives_the_same_sends() {
    let (first, second) = (crowded_past_the_classes(0.0), crowded_past_the_classes(0.0));
    assert_eq!(first.trace, second.trace, "the sends are deterministic");
    assert!(first.shed >= 80, "each arrival past the full classes sheds one: {}", first.shed);
    assert!(first.exhausted > 0, "and the rest wait outside");
    assert!(first.bytes.iter().all(|&bytes| bytes <= usize::try_from(defaults_bytes()).expect("fits")));
}

/// Every other slot's actor hunting the client's player, close within `close_hunter_m` of it, through a run of
/// arrivals, departures, moves and overload.
fn hunted(seed: u64, close_hunter_m: f32) -> Rig {
    let mut rig = Rig::new(120, 16, defaults_bytes());
    rig.hunting = (0..120).map(|slot| slot % 2 == 0).collect();
    rig.close_hunter_m = close_hunter_m;
    wander(rig, seed, 90, 300)
}

#[test]
fn no_soon_actor_s_swing_waits_for_a_later_tick_while_this_one_has_room() {
    // Each step holds the tick to it. Few swings leave room on most ticks; many fill them.
    for (seed, swinging) in [(0x9E37_79B9_7F4A_7C15, 1), (7, 8), (1234, 40)] {
        let mut rig = Rig::new(120, 16, defaults_bytes());
        rig.hunting = (0..120).map(|slot| slot % 2 == 0).collect();
        rig.close_hunter_m = HORIZON_M;
        rig.swinging = swinging;
        let rig = wander(rig, seed, 90, 300);
        assert!(rig.repeats > 100, "seed {seed}: the run repeats words: {}", rig.repeats);
        assert!(swinging < 40 || rig.waited > 0, "seed {seed}: some swings find no room");
    }
}

#[test]
fn the_shorter_turn_leaves_the_schedule_as_it_is_and_opens_no_part() {
    for seed in [0x9E37_79B9_7F4A_7C15, 7, 1234] {
        // Each step holds the bytes to B, each told actor to its interval, and each repeat to its turn.
        let (without, with) = (hunted(seed, 0.0), hunted(seed, CLOSE_M));
        assert_eq!(without.repeats, 0, "no hunter is close within no distance");
        assert!(with.repeats > 100, "seed {seed}: the run repeats words: {}", with.repeats);
        assert!(with.soon_after_a_repeat > 0, "seed {seed}: a class's turn does not wait for the repeat's");
        assert_same_schedule(&without, &with, &format!("seed {seed}"));
    }
}

/// Holds two runs to the same schedule in every tick.
fn assert_same_schedule(without: &Rig, with: &Rig, run: &str) {
    assert_eq!(without.schedule.len(), with.schedule.len());
    for (tick, (without, with)) in without.schedule.iter().zip(&with.schedule).enumerate() {
        assert_eq!(without, with, "{run}, tick {tick}");
    }
}

#[test]
fn a_repeat_takes_no_room_from_a_schedule_that_sheds_and_is_never_of_an_actor_it_shed() {
    // Every actor is close, those shed too; each step holds a repeat to one on the floor, which they have left.
    let (without, with) = (crowded_past_the_classes(0.0), crowded_past_the_classes(HORIZON_M));
    assert!(with.shed >= 80 && with.exhausted > 0, "{} shed, {} exhausted", with.shed, with.exhausted);
    assert!(with.repeats > 100, "the run repeats words: {}", with.repeats);
    assert_same_schedule(&without, &with, "past the classes");
}

#[test]
fn an_actor_no_class_has_room_for_is_not_told_by_a_repeat_that_has_room() {
    // 12 floor members a class fill the classes with 180 of the 181 past the best 16, and a tick has room for one more.
    let mut rig = Rig::new(256, 16, 1222);
    let crowd = rig.crowd(197);
    rig.hunt(&crowd);
    rig.run(120);
    let repeats = rig.repeats;
    for _ in 0..30 {
        // Each step holds a repeat to an actor on the floor.
        assert_eq!(rig.step().untold, 1);
    }
    assert!(rig.repeats > repeats, "while words are repeated");
}

#[test]
fn a_close_floor_hunter_that_begins_a_swing_is_told_of_it_in_that_tick_and_a_far_one_in_its_turn() {
    let mut rig = Rig::new(64, 16, defaults_bytes());
    let crowd = rig.crowd(40);
    let far = rig.spawn(CLOSE_M + 4.0);
    rig.hunt(&crowd);
    rig.hunt(&[far]);
    rig.run(60);

    let close = rig.not_due(&crowd)[0];
    rig.swing(close);
    rig.step();
    assert!(rig.heard_last(close), "told less than a turn after its last word, for the swing");

    while !rig.heard_last(far) {
        rig.step();
    }
    rig.swing(far);
    for _ in 1..rig.budget.interval() {
        rig.step();
        assert!(!rig.heard_last(far), "a far hunter keeps its turn");
    }
    rig.step();
    assert!(rig.heard_last(far));
}

#[test]
fn a_swing_with_no_room_is_told_in_the_next_tick_and_none_makes_a_tick_larger() {
    let crowded = || {
        let mut rig = Rig::new(272, 16, 1536);
        let crowd = rig.crowd(255);
        rig.hunt(&crowd[..100]);
        rig.run(120);
        (rig, crowd)
    };
    let ((mut without, _), (mut with, crowd)) = (crowded(), crowded());
    let as_due = without.step();
    assert!(as_due.repeated >= 3, "the tick has room for some repeats: {}", as_due.repeated);
    // Three more than that room, none of them due but for its swing.
    let swingers = with.not_due(&crowd[..100]);
    let swingers = &swingers[..as_due.repeated + 3];
    for &hunter in swingers {
        with.swing(hunter);
    }

    let plan = with.step();
    assert_eq!((plan.repeated, plan.layout.used), (as_due.repeated, as_due.layout.used), "no more records or parts");
    assert_eq!(plan.layout.bytes, as_due.layout.bytes);
    let waiting: Vec<_> = swingers.iter().copied().filter(|&hunter| !with.heard_last(hunter)).collect();
    assert_eq!(waiting.len(), 3, "the swings come before the words that are only old");

    with.step();
    assert!(waiting.iter().all(|&hunter| with.heard_last(hunter)), "and in the next tick with room");
}

/// The longest wait between two words of the close hunters the floor holds, once a crowd of `others` with its
/// `hunters` nearest hunting has settled, under the content's bytes.
fn longest_wait(capacity: usize, others: usize, hunters: usize) -> u64 {
    let mut rig = Rig::new(capacity, 16, 1536);
    let crowd = rig.crowd(others);
    rig.hunt(&crowd[..hunters]);
    rig.run(120);
    let floor = &crowd[16..hunters];
    assert!(floor.iter().all(|&hunter| rig.kind(hunter) == Kind::Floor), "the hunters past the 16 are on the floor");
    let from = rig.tick;
    rig.run(120);
    floor
        .iter()
        .map(|hunter| {
            let mut words: Vec<u64> =
                rig.trace.iter().filter(|(_, id, _)| *id == hunter.id).map(|(tick, _, _)| *tick).collect();
            words.retain(|&tick| tick + u64::from(TURN) * 4 >= from);
            assert!(words.last().is_some_and(|&last| last + 15 >= rig.tick), "slot {} is heard", hunter.id);
            words.windows(2).filter(|pair| pair[1] > from).map(|pair| pair[1] - pair[0]).max().expect("words")
        })
        .max()
        .expect("a hunter past the 16")
}

#[test]
fn close_hunters_past_the_16_wait_a_turn_while_there_is_room_and_share_what_room_there_is() {
    assert_eq!(longest_wait(136, 49, 22), 3, "49 others with 6 past the 16");
    let crowded = longest_wait(272, 255, 38);
    assert!((4..=6).contains(&crowded), "255 others with 22 past the 16, with room for some: {crowded} ticks");
}

#[test]
fn with_every_other_player_near_a_tick_keeps_its_bytes_and_every_told_actor_its_hold() {
    // The content's told wire in its fullest interest: every seat taken, and zombies, all hunting the client's player
    // and nearer to it than any other player, in every slot that leaves.
    let content = crate::block::test_options(|_| {}).content;
    let (told, others) = (content.world.told, content.capacity.players as usize - 1);
    // The interest the data limit is set for (D-CBCY4M2MH23FPM7A).
    let actors = 256;
    let mut rig = Rig::new(actors, told.others_every_tick, told.bytes_per_tick);
    assert_eq!(rig.budget.interval(), TICK_HZ as usize / 2, "a told actor is heard each half second");
    rig.near_player_m = told.near_player_m as f32;
    let zombies = rig.crowd(actors - 1 - others);
    rig.hunt(&zombies);
    rig.close_hunter_m = told.close_hunter_m as f32;
    let near: Vec<_> = (0..others).map(|index| rig.spawn(rig.near_player_m - 0.5 - index as f32 * 0.1)).collect();
    for handle in &near {
        rig.players[usize::from(handle.id)] = true;
    }
    // Each step holds the tick to its bytes, each told actor to its interval and each every-tick one to this tick.
    rig.run(120);
    let repeats = rig.repeats;
    for _ in 0..60 {
        assert_eq!(rig.step().untold, 0, "the whole interest is told");
        for handle in &near {
            assert_eq!(rig.kind(*handle), Kind::Every, "slot {} is told at the freshest word", handle.id);
        }
    }
    assert!(rig.repeats > repeats, "and the close zombies still have words repeated");
}

#[test]
fn a_slot_given_to_another_actor_is_timed_from_the_new_one_s_first_word() {
    let mut rig = Rig::new(136, 16, 1536);
    let crowd = rig.crowd(49);
    rig.hunt(&crowd[..22]);
    rig.run(60);
    let old = crowd[21];
    assert!(rig.table.despawn(old));
    // The table holds the slot for longer than the client's horizon.
    rig.run(rig.sender.expiry + 2);
    let arrival = rig.spawn(0.1 + 21.0 * 0.02);
    assert_eq!(arrival.id, old.id, "the slot is given again");
    let born = rig.tick;
    // Each step judges every repeat by the slot's last word, which from here is the new actor's.
    rig.run(30);
    let words: Vec<u64> =
        rig.trace.iter().filter(|(tick, id, _)| *id == arrival.id && *tick >= born).map(|(tick, _, _)| *tick).collect();
    assert_eq!(words.first(), Some(&born), "told at once");
    assert!(words.windows(2).all(|pair| pair[1] - pair[0] <= u64::from(TURN)), "and in turn after: {words:?}");
}

#[test]
fn a_sender_s_bytes_are_those_of_what_it_holds() {
    let budget = Budget::derive(TICK_HZ, 136, 16, 1536).expect("budget");
    let sender = Sender::new(budget, 48, TURN, 136);
    let lists = [
        &sender.every_members,
        &sender.accepted,
        &sender.culled_list,
        &sender.needs,
        &sender.departs,
        &sender.shape.every,
        &sender.shape.promotions,
        &sender.shape.outgoing,
        &sender.shape.lower,
    ];
    let marks = [&sender.shed, &sender.is_accepted, &sender.culled, &sender.shape.in_every];
    let held = size_of_val(&*sender.kind)
        + size_of_val(&*sender.class)
        + size_of_val(&*sender.since)
        + size_of_val(&*sender.sent)
        + size_of_val(&*sender.charge)
        + marks.iter().map(|marks| size_of_val(&***marks)).sum::<usize>()
        + lists.iter().map(|list| list.capacity() * size_of::<u16>()).sum::<usize>()
        + 2 * Draft::bytes(136, budget.interval());
    assert_eq!(Sender::bytes(&budget, 136), held);
    assert_eq!(size_of_val(&*sender.sent), 136 * size_of::<u64>(), "a tick a slot");
}
