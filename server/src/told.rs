//! What one client is told of the actors around it (D-PLHL4VJV6T22U665): its told set and the schedule that keeps
//! it. Every tick the client hears its own actor and the K best-ranked others (`Kind::Every`); every other told
//! actor (`Kind::Floor`) is heard once in each floor interval, in the tick of its class; and an actor that leaves
//! the set is a departure (`Kind::Departing`), repeated with the tick it left until the actor is told again or the
//! client's expiry horizon has passed. A tick's records are laid out in at most the budget's parts, none past the
//! bytes the content gives a tick.
//!
//! A class is a turn of the floor interval, and the sender serves the next in its rotation each tick it issues. What
//! a class carries, 36 bytes for each floor member and 3 for each departure, is its charge, and no class's charge
//! passes the class budget Q (B less what the every-tick records and the parts' headers reserve). So a tick's
//! mandatory sends always fit B. What a tick sends beyond them is optional and sent only when the packed tick has
//! room: the first telling of an actor admitted that tick, and the early repeat of a departure that arose in it.
//! What is left after those repeats the word of the actors `Interest::soon` names, and never in a part the tick
//! would not have had: first those whose last deed began since their last word, so that a swing is shown before it
//! lands, then those whose word is `close_turn_ticks` old, each longest unheard first. A floor actor it does not
//! name, a hunter farther than close or another player's among them, waits for its turn, and its swing may be shown
//! from partway in, or only as it hits: the price of a budget that does not grow with the crowd.
//!
//! A tick's changes are one plan, built against the tick's starting state and applied whole after its last
//! candidate. The plan seats the K highest priorities of what stays told and of the candidates accepted so far;
//! the floor members that enter the K are promotions, and they pair, best with best, with the members that leave
//! it, which take the class their partner frees. A candidate is tried by laying the plan again with it added, the
//! classes' charges recomputed from the starting ones, and is accepted only if every change finds room (the
//! classes' charges at most Q) and the packed tick takes it. If the classes have no room, the floor members below
//! the candidate are shed, lowest first and each a counted departure, as few as give room; if all of them shed still
//! leave none, the candidate is exhausted and stays untold. If only the packed tick has no room, the candidate is
//! deferred, and nothing changes for it, not the departure repeats of an actor it would tell again.
//!
//! All of it is allocated with the sender, and the same inputs give the same sends.

use std::cmp::Reverse;

use mork_core::actors::position::MorkPosition;
use mork_core::movement::{ActorState, MorkMovementMode};
use mork_core::protocol::{ACTOR_BYTES, ActorWire, DEPARTURE_BYTES, Deed, Departure, MAX_ACTORS, MAX_PART_ACTORS};
use mork_core::told::budget::{Budget, Layout};

use crate::actors::{ActorHandle, ActorTable, Interest};
use crate::stages::Left;

#[cfg(test)]
mod tests;

/// What a record not yet written holds.
const NOBODY: ActorWire = ActorWire {
    id: 0,
    incarnation: 0,
    kind: 0,
    state: ActorState {
        changing: 0,
        position: MorkPosition { chunk: [0; 3], offset: [0.0; 3] },
        velocity: [0.0; 3],
        grounded: false,
        yaw: 0,
        pitch: 0,
        mode: MorkMovementMode::Walk,
        grab_pending: false,
        ladder: None,
    },
    last_deed: None,
    chasing: false,
    wielded: 0,
};

/// A departure takes this much of a class in place of the floor record it was.
const SHED_SAVES: usize = ACTOR_BYTES - DEPARTURE_BYTES;
/// A class a record is not in.
const UNPLACED: u8 = u8::MAX;
/// A part's departure count is a byte.
const DEPARTURES_PER_PART: usize = u8::MAX as usize;

/// What a slot is to one client.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    /// Not in the told set, and no departure pending.
    Untold,
    /// Told every tick: one of the K best.
    Every,
    /// Told in its class's turn.
    Floor,
    /// Gone from the told set, and told so in its class's turn until `since` + `E_t`.
    Departing,
}

/// The records of a tick, laid in order for its parts: the own actor and the others told every tick first, then
/// the rest, and the departures. It is the sim's one, as every client's tick is made in turn.
pub(crate) struct Outbox {
    actors: Box<[ActorWire]>,
    actors_len: usize,
    departures: Box<[Departure]>,
    departures_len: usize,
}

impl Outbox {
    pub(crate) fn new(budget: &Budget) -> Self {
        let actors = MAX_ACTORS + (budget.parts() - 1) * MAX_PART_ACTORS;
        Self {
            actors: vec![NOBODY; actors].into_boxed_slice(),
            actors_len: 0,
            departures: vec![Departure { slot: 0, tick: 0 }; budget.parts() * DEPARTURES_PER_PART].into_boxed_slice(),
            departures_len: 0,
        }
    }

    pub(crate) const fn bytes(budget: &Budget) -> usize {
        (MAX_ACTORS + (budget.parts() - 1) * MAX_PART_ACTORS) * size_of::<ActorWire>()
            + budget.parts() * DEPARTURES_PER_PART * size_of::<Departure>()
    }

    fn push_actor(&mut self, actor: ActorWire) {
        if let Some(room) = self.actors.get_mut(self.actors_len) {
            *room = actor;
            self.actors_len += 1;
        } else {
            debug_assert!(false, "a tick's actors lie in the budget's parts");
        }
    }

    fn push_departure(&mut self, departure: Departure) {
        if let Some(room) = self.departures.get_mut(self.departures_len) {
            *room = departure;
            self.departures_len += 1;
        } else {
            debug_assert!(false, "a tick's departures lie in the budget's parts");
        }
    }

    /// The part `index` of `layout`: its actors and its departures.
    pub(crate) fn part(&self, layout: &Layout, index: usize) -> (&[ActorWire], &[Departure]) {
        let before = &layout.parts[..index];
        let actors_at: usize = before.iter().map(|part| part.actors).sum();
        let departures_at: usize = before.iter().map(|part| part.departures).sum();
        let part = layout.parts[index];
        (
            &self.actors[actors_at..actors_at + part.actors],
            &self.departures[departures_at..departures_at + part.departures],
        )
    }
}

/// What a tick's plan came to, besides the records in the outbox.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Plan {
    /// How the records lie in the tick's parts.
    pub layout: Layout,
    /// The actors within the interest, the own actor's included.
    pub in_interest: usize,
    /// The actors in the told set, the own actor's included.
    pub told: usize,
    /// Others within the interest that are not in the told set.
    pub untold: usize,
    /// Of those, the candidates that no shedding could make room for: they stay untold until the classes change.
    /// The rest wait for a tick with room, or for their turn to be admitted.
    pub exhausted: usize,
    /// Whether overload keeps any of them out.
    pub overloaded: bool,
    /// The actors shed by overload this tick, each a counted departure.
    pub shed: usize,
    /// The records sent on top of the schedule's: soon actors whose word was due.
    pub repeated: usize,
}

/// What a plan makes of one slot.
#[derive(Clone, Copy)]
struct Change {
    slot: u16,
    kind: Kind,
    class: u8,
    since: u64,
    shed: bool,
}

/// The plan as laid for one try: what each slot it touches becomes, what each class then carries, and what the
/// tick then sends of the served class.
struct Draft {
    changes: Vec<Change>,
    charge: Box<[usize]>,
    /// The others told every tick, the own actor's besides.
    every: usize,
    /// The floor records the tick sends beyond the every-tick ones: the served class's, and the first tellings.
    actors: usize,
    /// The departures the tick sends: the served class's.
    departures: usize,
}

impl Draft {
    fn new(capacity: usize, interval: usize) -> Self {
        Self {
            changes: Vec::with_capacity(capacity),
            charge: vec![0; interval].into_boxed_slice(),
            every: 0,
            actors: 0,
            departures: 0,
        }
    }

    const fn bytes(capacity: usize, interval: usize) -> usize {
        capacity * size_of::<Change>() + interval * size_of::<usize>()
    }

    fn change(&mut self, change: Change) {
        debug_assert!(self.changes.len() < self.changes.capacity(), "a plan changes each slot at most once");
        self.changes.push(change);
    }
}

/// What the told set holds of the interest, laid for one candidate: the others told every tick, who joins them
/// from the floor and who leaves them, and the floor members the candidate could shed.
struct Shape {
    in_every: Box<[bool]>,
    /// The final K, best first.
    every: Vec<u16>,
    /// The floor members the final K takes in, best first.
    promotions: Vec<u16>,
    /// The starting K members it does not keep, best first, those gone last by slot.
    outgoing: Vec<u16>,
    /// The members below the candidate that the plan keeps on the floor or demotes there, lowest first.
    lower: Vec<u16>,
}

/// How a candidate's admission ended.
enum Admission {
    /// It is in the plan, with the floor members shed for the room.
    Told { sheds: usize },
    /// The classes have room but the packed tick has none: it waits.
    Deferred,
    /// No shedding gives it room.
    Exhausted,
}

/// One client's told set and the schedule that keeps it.
pub(crate) struct Sender {
    budget: Budget,
    /// `E_t`: how long a departure is repeated, in ticks.
    expiry: u64,
    /// What each slot is to the client.
    kind: Box<[Kind]>,
    /// The class a floor member or a departure is in.
    class: Box<[u8]>,
    /// The tick a floor member was first told, or a departure arose.
    since: Box<[u64]>,
    /// The tick an actor of the told set was last sent. `since` is when its state began.
    sent: Box<[u64]>,
    /// How many ticks old a soon actor's last word is when it is due again.
    close_turn: u64,
    /// Whether overload shed the actor and it has not been told since.
    shed: Box<[bool]>,
    /// What each class carries.
    charge: Box<[usize]>,
    /// The class the next tick serves: it moves on once for each tick issued, whatever periods the clock skipped.
    turn: usize,
    /// The actor the told set is of: a client with another actor is told afresh.
    own: Option<ActorHandle>,

    // What one tick's plan works in, kept so that planning allocates nothing.
    /// The starting K members, in slot order.
    every_members: Vec<u16>,
    /// What the served class holds at the tick's start.
    served_actors: usize,
    served_departures: usize,
    /// The candidates the plan has accepted, best first, and whether each slot is one.
    accepted: Vec<u16>,
    is_accepted: Box<[bool]>,
    /// The members the plan sheds, and whether each slot is one.
    culled: Box<[bool]>,
    culled_list: Vec<u16>,
    /// The records that need a class of 36 bytes, and the departures that need one.
    needs: Vec<u16>,
    departs: Vec<u16>,
    shape: Shape,
    /// The plan accepted so far, and the one being tried.
    draft: Draft,
    attempt: Draft,
}

impl Sender {
    pub(crate) fn new(budget: Budget, expiry: u8, close_turn: u32, capacity: usize) -> Self {
        let others = budget.others();
        let marks = || vec![false; capacity].into_boxed_slice();
        Self {
            budget,
            expiry: u64::from(expiry),
            kind: vec![Kind::Untold; capacity].into_boxed_slice(),
            class: vec![UNPLACED; capacity].into_boxed_slice(),
            since: vec![0; capacity].into_boxed_slice(),
            sent: vec![0; capacity].into_boxed_slice(),
            close_turn: u64::from(close_turn),
            shed: marks(),
            charge: vec![0; budget.interval()].into_boxed_slice(),
            turn: 0,
            own: None,
            every_members: Vec::with_capacity(others),
            served_actors: 0,
            served_departures: 0,
            accepted: Vec::with_capacity(capacity),
            is_accepted: marks(),
            culled: marks(),
            culled_list: Vec::with_capacity(capacity),
            needs: Vec::with_capacity(capacity),
            departs: Vec::with_capacity(others),
            shape: Shape {
                in_every: marks(),
                every: Vec::with_capacity(others),
                promotions: Vec::with_capacity(others),
                outgoing: Vec::with_capacity(others),
                lower: Vec::with_capacity(capacity),
            },
            draft: Draft::new(capacity, budget.interval()),
            attempt: Draft::new(capacity, budget.interval()),
        }
    }

    /// The heap of a sender, besides the struct itself, which lives in its client.
    pub(crate) const fn bytes(budget: &Budget, capacity: usize) -> usize {
        let (others, interval) = (budget.others(), budget.interval());
        let per_slot = size_of::<Kind>() + size_of::<u8>() + 2 * size_of::<u64>() + 4 * size_of::<bool>();
        let lists = (5 * others + 4 * capacity) * size_of::<u16>();
        capacity * per_slot + interval * size_of::<usize>() + lists + 2 * Draft::bytes(capacity, interval)
    }

    /// Forgets everything told: the client has another actor, or none.
    pub(crate) fn reset(&mut self) {
        self.kind.fill(Kind::Untold);
        self.class.fill(UNPLACED);
        self.shed.fill(false);
        self.charge.fill(0);
        self.own = None;
    }

    /// The class this tick serves.
    fn served(&self) -> u8 {
        u8::try_from(self.turn).expect("a class number is a byte")
    }

    /// Whether `actors` records, the first `first` of them part 0's, and `departures` lie in a tick's parts and
    /// within its bytes.
    fn packed(&self, first: usize, actors: usize, departures: usize) -> bool {
        self.budget.layout(first, actors, departures).is_some_and(|layout| layout.bytes <= self.budget.bytes())
    }

    /// The least charged class of `charges`, the first of equals.
    fn least(charges: &[usize]) -> u8 {
        let mut best = 0;
        for (class, charge) in charges.iter().enumerate() {
            if *charge < charges[best] {
                best = class;
            }
        }
        u8::try_from(best).expect("a class number is a byte")
    }

    /// Plans `tick`: the told set follows the interest, the records of the tick go to `out`, and what it came to is
    /// the plan. `own` is the client's actor.
    pub(crate) fn plan(
        &mut self,
        tick: u64,
        table: &ActorTable,
        interest: &Interest,
        own: ActorHandle,
        out: &mut Outbox,
    ) -> Plan {
        if self.own != Some(own) {
            self.reset();
            self.own = Some(own);
        }
        self.release(interest, tick);
        self.begin();
        // The plan before any candidate: it must place what leaves the K, and sheds only if it cannot.
        let base = self.settle(interest, tick, None).expect("a plan without candidates finds room for its changes");
        self.commit(base);
        let mut sheds = base;

        // The rest of the interest, best first, is admitted as far as there is room for it.
        let (mut untold, mut exhausted, mut overloaded, mut floor_full) = (0, 0, false, false);
        for &id in interest.order() {
            let slot = usize::from(id);
            if matches!(self.kind[slot], Kind::Every | Kind::Floor) && !self.culled[slot] {
                continue;
            }
            let admission = if self.culled[slot] {
                Admission::Deferred
            } else if floor_full && self.kind[slot] == Kind::Untold {
                // What no shedding made room for, nothing below it can: its sheds are a part of this one's.
                Admission::Exhausted
            } else {
                self.admit(interest, tick, id, &mut floor_full)
            };
            match admission {
                Admission::Told { sheds: shed_now } => sheds += shed_now,
                Admission::Deferred => {
                    untold += 1;
                    overloaded |= self.shed[slot] || self.culled[slot];
                }
                Admission::Exhausted => {
                    untold += 1;
                    exhausted += 1;
                    overloaded |= self.shed[slot];
                }
            }
        }

        self.apply();
        let repeated = self.collect(tick, table, interest, own, out);
        self.turn = (self.turn + 1) % self.budget.interval();
        let first = usize::from(interest.own_present()) + self.draft.every;
        let layout = self
            .budget
            .layout(first, out.actors_len, out.departures_len)
            .expect("the records the tick packed lie in its parts");
        let floor = self.kind.iter().filter(|&&kind| kind == Kind::Floor).count();
        Plan {
            layout,
            in_interest: interest.in_interest(),
            told: first + floor,
            untold,
            exhausted,
            overloaded,
            shed: sheds,
            repeated,
        }
    }

    /// What the plan of `tick`, laid in `out` as `layout`, left for a later one. Apart from `plan`, so that a tick
    /// nobody records costs nothing for it.
    pub(crate) fn left(
        &self,
        tick: u64,
        table: &ActorTable,
        interest: &Interest,
        layout: &Layout,
        out: &Outbox,
    ) -> Left {
        let first = usize::from(interest.own_present()) + self.draft.every;
        let room = self
            .budget
            .layout(first, out.actors_len + 1, out.departures_len)
            .is_some_and(|more| more.bytes <= self.budget.bytes() && more.used <= layout.used);
        let mut left = Left { room, ..Left::default() };
        for &id in interest.soon() {
            let slot = usize::from(id);
            let Some(done) = table.occupant(id).and_then(|(_, actor)| actor.last_deed) else { continue };
            // What `sent` holds of an actor outside the told set is of an earlier telling.
            if !matches!(self.kind[slot], Kind::Every | Kind::Floor) || done.tick > self.sent[slot] {
                left.waiting += 1;
                let age = u32::try_from(tick - done.tick).unwrap_or(u32::MAX);
                left.oldest = left.oldest.max(age);
            }
            left.swings += u16::from(done.deed == Deed::Bash && done.tick == tick && interest.hunts(id));
        }
        left
    }

    /// The changes of the tick that need no room: the departures that have run their horizon end, and the floor
    /// members that left the interest, which depart in their class at 3 bytes in place of 36. Notes what is left of
    /// the K members and what the served class holds.
    fn release(&mut self, interest: &Interest, tick: u64) {
        let served = self.served();
        self.every_members.clear();
        (self.served_actors, self.served_departures) = (0, 0);
        for slot in 0..self.kind.len() {
            let id = u16::try_from(slot).expect("a slot number fits");
            let gone = interest.of(id) == 0;
            match self.kind[slot] {
                Kind::Every => self.every_members.push(id),
                Kind::Floor if gone => {
                    self.charge[usize::from(self.class[slot])] -= SHED_SAVES;
                    (self.kind[slot], self.since[slot]) = (Kind::Departing, tick);
                }
                Kind::Departing if tick - self.since[slot] > self.expiry => {
                    self.charge[usize::from(self.class[slot])] -= DEPARTURE_BYTES;
                    (self.kind[slot], self.class[slot]) = (Kind::Untold, UNPLACED);
                }
                _ => {}
            }
            if self.class[slot] == served {
                self.served_actors += usize::from(self.kind[slot] == Kind::Floor);
                self.served_departures += usize::from(self.kind[slot] == Kind::Departing);
            }
            self.shed[slot] &= !gone;
        }
    }

    /// Clears what the last tick's plan marked, and starts this one from the starting state.
    fn begin(&mut self) {
        for slot in self.accepted.drain(..) {
            self.is_accepted[usize::from(slot)] = false;
        }
        for slot in self.culled_list.drain(..) {
            self.culled[usize::from(slot)] = false;
        }
    }

    /// Settles the plan with the candidate `trial`, or with none: the fewest sheds, lowest first, that give every
    /// change room. That is the count, and the attempt is the plan so laid. `None` if shedding all does not.
    fn settle(&mut self, interest: &Interest, tick: u64, trial: Option<u16>) -> Option<usize> {
        self.shape_for(interest, trial);
        if self.lay(interest, tick, trial, 0) {
            return Some(0);
        }
        self.shape_below(interest, trial.map_or(u64::MAX, |id| interest.of(id)));
        let all = self.shape.lower.len();
        if !self.lay(interest, tick, trial, all) {
            return None;
        }
        let mut sheds = 1;
        while !self.lay(interest, tick, trial, sheds) {
            sheds += 1;
        }
        Some(sheds)
    }

    /// The final K with `trial` among the candidates, who joins it from the floor, and who of the starting K
    /// leaves it.
    fn shape_for(&mut self, interest: &Interest, trial: Option<u16>) {
        let shape = &mut self.shape;
        for slot in shape.every.drain(..) {
            shape.in_every[usize::from(slot)] = false;
        }
        shape.promotions.clear();
        shape.outgoing.clear();
        for &id in interest.order() {
            if shape.every.len() == self.budget.others() {
                break;
            }
            let slot = usize::from(id);
            let stays = matches!(self.kind[slot], Kind::Every | Kind::Floor) && !self.culled[slot];
            if stays || self.is_accepted[slot] || trial == Some(id) {
                shape.every.push(id);
                shape.in_every[slot] = true;
                if self.kind[slot] == Kind::Floor {
                    shape.promotions.push(id);
                }
            }
        }
        for &id in &self.every_members {
            if !shape.in_every[usize::from(id)] {
                shape.outgoing.push(id);
            }
        }
        shape.outgoing.sort_unstable_by_key(|&id| (Reverse(interest.of(id)), id));
    }

    /// The members ranked below `bound` that the plan keeps on the floor or demotes there, lowest first, ties
    /// by descending slot: the order in which a candidate sheds.
    fn shape_below(&mut self, interest: &Interest, bound: u64) {
        let shape = &mut self.shape;
        shape.lower.clear();
        for &id in interest.order().iter().rev() {
            let slot = usize::from(id);
            if interest.of(id) >= bound {
                break;
            }
            if !shape.in_every[slot] && !self.culled[slot] && matches!(self.kind[slot], Kind::Every | Kind::Floor) {
                shape.lower.push(id);
            }
        }
    }

    /// Lays the plan with the first `sheds` of the shed order added to those the plan sheds already, and whether
    /// every change finds room.
    fn lay(&mut self, interest: &Interest, tick: u64, trial: Option<u16>, sheds: usize) -> bool {
        let before = self.culled_list.len();
        self.cull(sheds);
        let placed = self.draw(interest, tick, trial);
        for &slot in &self.culled_list[before..] {
            self.culled[usize::from(slot)] = false;
        }
        self.culled_list.truncate(before);
        placed
    }

    /// Adds the first `sheds` of the shed order to the members the plan sheds.
    fn cull(&mut self, sheds: usize) {
        for &slot in &self.shape.lower[..sheds] {
            self.culled[usize::from(slot)] = true;
        }
        self.culled_list.extend_from_slice(&self.shape.lower[..sheds]);
    }

    /// Draws the plan from the starting charges, in the attempt: the promotions and their partners, the sheds, the
    /// candidates, and then the placement of what needs a class. Whether all found room.
    fn draw(&mut self, interest: &Interest, tick: u64, trial: Option<u16>) -> bool {
        let served = self.served();
        let at = |class: u8| usize::from(class);
        let Self { attempt, shape, kind, class, since, culled, culled_list, needs, departs, accepted, .. } = self;
        attempt.changes.clear();
        attempt.charge.copy_from_slice(&self.charge);
        attempt.every = shape.every.len();
        attempt.actors = self.served_actors;
        attempt.departures = self.served_departures;
        needs.clear();
        departs.clear();

        // A promotion frees its record's 36 bytes, which its partner takes: a demotion in full, a departure at 3.
        for (index, &promoted) in shape.promotions.iter().enumerate() {
            let freed = class[usize::from(promoted)];
            attempt.charge[at(freed)] -= ACTOR_BYTES;
            attempt.actors -= usize::from(freed == served);
            let every = Change {
                slot: promoted,
                kind: Kind::Every,
                class: UNPLACED,
                since: since[usize::from(promoted)],
                shed: false,
            };
            attempt.change(every);
            if let Some(&partner) = shape.outgoing.get(index) {
                let leaving = interest.of(partner) == 0 || culled[usize::from(partner)];
                let (becomes, from, size) = if leaving {
                    (Kind::Departing, tick, DEPARTURE_BYTES)
                } else {
                    (Kind::Floor, since[usize::from(partner)], ACTOR_BYTES)
                };
                attempt.charge[at(freed)] += size;
                if freed == served {
                    attempt.actors += usize::from(!leaving);
                    attempt.departures += usize::from(leaving);
                }
                let shed = culled[usize::from(partner)];
                attempt.change(Change { slot: partner, kind: becomes, class: freed, since: from, shed });
            }
        }
        for &slot in shape.outgoing.iter().skip(shape.promotions.len()) {
            if interest.of(slot) == 0 || culled[usize::from(slot)] {
                departs.push(slot);
            } else {
                needs.push(slot);
            }
        }

        // The floor members shed keep their class, at 3 bytes in place of 36.
        for &shed in culled_list.iter() {
            if kind[usize::from(shed)] == Kind::Floor {
                let held = class[usize::from(shed)];
                attempt.charge[at(held)] -= SHED_SAVES;
                if held == served {
                    attempt.actors -= 1;
                    attempt.departures += 1;
                }
                attempt.change(Change { slot: shed, kind: Kind::Departing, class: held, since: tick, shed: true });
            }
        }

        // The candidates: telling a departing actor again frees its departure's bytes.
        for &candidate in accepted.iter().chain(trial.iter()) {
            let slot = usize::from(candidate);
            if kind[slot] == Kind::Departing {
                attempt.charge[at(class[slot])] -= DEPARTURE_BYTES;
                attempt.departures -= usize::from(class[slot] == served);
            }
            if shape.in_every[slot] {
                attempt.change(Change {
                    slot: candidate,
                    kind: Kind::Every,
                    class: UNPLACED,
                    since: tick,
                    shed: false,
                });
            } else {
                needs.push(candidate);
            }
        }

        self.place(interest, tick)
    }

    /// Places the records that need a class, the best first, and then the departures that need one, by slot, each
    /// in the least charged class with room. Whether all found room.
    fn place(&mut self, interest: &Interest, tick: u64) -> bool {
        let served = self.served();
        let at = |class: u8| usize::from(class);
        let Self { attempt, kind, since, culled, needs, departs, .. } = self;
        needs.sort_unstable_by_key(|&slot| Reverse(interest.of(slot)));
        for &slot in needs.iter() {
            let held = Self::least(&attempt.charge);
            if attempt.charge[at(held)] + ACTOR_BYTES > self.budget.class_bytes() {
                return false;
            }
            attempt.charge[at(held)] += ACTOR_BYTES;
            // A candidate is sent as it is first told; a demotion, in its class's turn.
            let told_now = kind[usize::from(slot)] != Kind::Every;
            attempt.actors += usize::from(told_now || held == served);
            let since = if told_now { tick } else { since[usize::from(slot)] };
            attempt.change(Change { slot, kind: Kind::Floor, class: held, since, shed: false });
        }
        departs.sort_unstable();
        for &slot in departs.iter() {
            let held = Self::least(&attempt.charge);
            if attempt.charge[at(held)] + DEPARTURE_BYTES > self.budget.class_bytes() {
                return false;
            }
            attempt.charge[at(held)] += DEPARTURE_BYTES;
            attempt.departures += usize::from(held == served);
            attempt.change(Change {
                slot,
                kind: Kind::Departing,
                class: held,
                since: tick,
                shed: culled[usize::from(slot)],
            });
        }
        true
    }

    /// Takes the attempt, which settled with `sheds` floor members shed, as the plan.
    fn commit(&mut self, sheds: usize) {
        self.cull(sheds);
        std::mem::swap(&mut self.draft, &mut self.attempt);
    }

    /// Tries the candidate `id`: in the plan if every change finds room, shedding the fewest below it that it
    /// takes, and the packed tick takes it. Nothing changes otherwise. `floor_full` is set when no shedding makes
    /// room for a candidate that joins the floor.
    fn admit(&mut self, interest: &Interest, tick: u64, id: u16, floor_full: &mut bool) -> Admission {
        let Some(sheds) = self.settle(interest, tick, Some(id)) else {
            *floor_full |= !self.shape.in_every[usize::from(id)];
            return Admission::Exhausted;
        };
        let first = usize::from(interest.own_present()) + self.attempt.every;
        if !self.packed(first, first + self.attempt.actors, self.attempt.departures) {
            return Admission::Deferred;
        }
        self.accepted.push(id);
        self.is_accepted[usize::from(id)] = true;
        self.commit(sheds);
        Admission::Told { sheds }
    }

    /// Applies the plan to the told set.
    fn apply(&mut self) {
        for change in &self.draft.changes {
            let slot = usize::from(change.slot);
            (self.kind[slot], self.class[slot], self.since[slot]) = (change.kind, change.class, change.since);
            self.shed[slot] = change.shed;
        }
        self.charge.copy_from_slice(&self.draft.charge);
    }

    /// Lays the records of the tick in `out`: the own actor and the best first, then the floor members of the
    /// served class and those first told, then the departures of the served class, then those that arose this
    /// tick in another class, as far as the packed tick has room, and last the soon actors whose word is due. How
    /// many of those there were.
    fn collect(
        &mut self,
        tick: u64,
        table: &ActorTable,
        interest: &Interest,
        own: ActorHandle,
        out: &mut Outbox,
    ) -> usize {
        let served = self.served();
        (out.actors_len, out.departures_len) = (0, 0);
        if let Some(actor) = table.get(own) {
            out.push_actor(actor.wire(own, tick));
        }
        let first = usize::from(interest.own_present()) + self.draft.every;
        let every = interest.order().iter().filter(|&&id| self.kind[usize::from(id)] == Kind::Every);
        for &id in every.take(self.draft.every) {
            if let Some((handle, actor)) = table.occupant(id) {
                out.push_actor(actor.wire(handle, tick));
                self.sent[usize::from(id)] = tick;
            }
        }
        let mut departures = self.draft.departures;
        for slot in 0..self.kind.len() {
            let id = u16::try_from(slot).expect("a slot number fits");
            let in_turn = self.class[slot] == served;
            match self.kind[slot] {
                Kind::Floor if in_turn || self.since[slot] == tick => {
                    if let Some((handle, actor)) = table.occupant(id) {
                        out.push_actor(actor.wire(handle, tick));
                        self.sent[slot] = tick;
                    }
                }
                Kind::Departing if in_turn => out.push_departure(Departure { slot: id, tick: self.since[slot] }),
                Kind::Departing
                    if self.since[slot] == tick && self.packed(first, first + self.draft.actors, departures + 1) =>
                {
                    departures += 1;
                    out.push_departure(Departure { slot: id, tick });
                }
                _ => {}
            }
        }
        let repeated = self.repeat_due(tick, table, interest, first, out);
        debug_assert_eq!(
            first + self.draft.actors + repeated,
            out.actors_len,
            "the records collected are the records counted"
        );
        repeated
    }

    /// Repeats the word of the actors `Interest::soon` names that the floor holds and whose last deed began after
    /// their last word, or whose word is `close_turn` ticks old: those with a deed first, then longest unheard and
    /// then by rank, one at a time while the tick stays within its bytes and takes no part it did not take without
    /// them. How many it repeated.
    fn repeat_due(
        &mut self,
        tick: u64,
        table: &ActorTable,
        interest: &Interest,
        first: usize,
        out: &mut Outbox,
    ) -> usize {
        let Self { budget, kind, sent, close_turn, needs, .. } = self;
        // The plan is settled, so its list of what needs a class is free.
        needs.clear();
        let unheard_deed = |id: u16, heard: u64| {
            table.occupant(id).and_then(|(_, actor)| actor.last_deed).is_some_and(|done| done.tick > heard)
        };
        needs.extend(interest.soon().iter().copied().filter(|&id| {
            let slot = usize::from(id);
            kind[slot] == Kind::Floor && (tick - sent[slot] >= *close_turn || unheard_deed(id, sent[slot]))
        }));
        needs.sort_unstable_by_key(|&id| {
            let heard = sent[usize::from(id)];
            (!unheard_deed(id, heard), heard, Reverse(interest.of(id)))
        });
        let parts = budget
            .layout(first, out.actors_len, out.departures_len)
            .expect("the records the tick packed lie in its parts")
            .used;
        let mut repeated = 0;
        for &id in needs.iter() {
            let room = budget
                .layout(first, out.actors_len + 1, out.departures_len)
                .is_some_and(|layout| layout.bytes <= budget.bytes() && layout.used <= parts);
            if !room {
                break;
            }
            if let Some((handle, actor)) = table.occupant(id) {
                out.push_actor(actor.wire(handle, tick));
                sent[usize::from(id)] = tick;
                repeated += 1;
            }
        }
        repeated
    }
}
