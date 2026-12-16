//! The told set of the test view: the actors the client holds from the parts it has heard, each with the ticks since
//! it was last told (D-PLHL4VJV6T22U665). Per-slot watermarks, expiry and the remote table the drawn actors come
//! from are the remote table's; this is what a test sees of the wire, so that the parts of a tick, the ticks
//! between an actor's words and a departure can be told apart from outside.
//!
//! A part's records are held back until all of them are here, as a frame's were: a pump may end between a part's
//! announcement and its last record, and the test view never shows a part split by it.

use mork_core::content::MAX_SERVER_ACTORS;
use mork_core::protocol::{ActorWire, Departure};

/// The slots the test view holds words for: every slot a server may declare.
const TOLD_SLOTS: usize = MAX_SERVER_ACTORS as usize;

/// The most actors, and the most departures, a part announces: a count is a byte.
const PART_RECORDS: usize = u8::MAX as usize;

/// An actor of the told set.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ToldActor {
    pub wire: ActorWire,
    /// Its age: the ticks the newest tick is past the one it was last told at.
    pub silent: u64,
}

/// The newest word of a slot.
#[derive(Clone, Copy)]
struct Word {
    wire: ActorWire,
    tick: u64,
}

/// A part whose records are arriving: how many it announced, and those that have.
#[derive(Default)]
struct Arriving {
    tick: u64,
    actors: usize,
    departures: usize,
    heard_actors: Vec<ActorWire>,
    heard_departures: Vec<Departure>,
}

impl Arriving {
    fn complete(&self) -> bool {
        self.heard_actors.len() == self.actors && self.heard_departures.len() == self.departures
    }
}

#[derive(Default)]
pub struct Told {
    /// How many ticks an actor goes unheard before it is let go, from the `Welcome`.
    expiry_ticks: u64,
    /// The newest tick of a part whose records have all arrived.
    newest: u64,
    /// The newest word of each slot, by slot.
    words: Vec<Option<Word>>,
    arriving: Arriving,
    /// The told set as `told` shows it, made when a part is complete.
    shown: Vec<ToldActor>,
}

impl Told {
    /// A session begins with nothing told, and `expiry_ticks` the horizon of its words. The storage is made once,
    /// here, at its bounds, so that no tick of the session allocates.
    pub fn begin_session(&mut self, expiry_ticks: u8) {
        if self.words.is_empty() {
            self.words = vec![None; TOLD_SLOTS];
            self.shown = Vec::with_capacity(TOLD_SLOTS);
            self.arriving.heard_actors = Vec::with_capacity(PART_RECORDS);
            self.arriving.heard_departures = Vec::with_capacity(PART_RECORDS);
        }
        self.clear();
        self.expiry_ticks = u64::from(expiry_ticks);
    }

    /// Gives the storage back: the process block the told set lives in is freed without running drops.
    pub fn release(&mut self) {
        *self = Self::default();
    }

    pub fn clear(&mut self) {
        self.newest = 0;
        self.words.fill(None);
        self.arriving.heard_actors.clear();
        self.arriving.heard_departures.clear();
        self.arriving.actors = 0;
        self.arriving.departures = 0;
        self.shown.clear();
    }

    /// A part of `tick` begins, of `actors` actors and `departures` departures to come.
    pub fn begin_part(&mut self, tick: u64, actors: u8, departures: u8) {
        let arriving = &mut self.arriving;
        arriving.tick = tick;
        arriving.actors = usize::from(actors);
        arriving.departures = usize::from(departures);
        arriving.heard_actors.clear();
        arriving.heard_departures.clear();
        self.commit_when_complete();
    }

    pub fn hear_actor(&mut self, wire: ActorWire) {
        if self.arriving.heard_actors.len() < self.arriving.actors {
            self.arriving.heard_actors.push(wire);
            self.commit_when_complete();
        }
    }

    pub fn hear_departure(&mut self, departure: Departure) {
        if self.arriving.heard_departures.len() < self.arriving.departures {
            self.arriving.heard_departures.push(departure);
            self.commit_when_complete();
        }
    }

    /// The newest tick of a complete part, and the actors told, by slot.
    pub fn told(&self) -> (u64, &[ToldActor]) {
        (self.newest, &self.shown)
    }

    fn commit_when_complete(&mut self) {
        if !self.arriving.complete() {
            return;
        }
        let tick = self.arriving.tick;
        self.newest = self.newest.max(tick);
        for wire in self.arriving.heard_actors.drain(..) {
            let word = slot_word(&mut self.words, wire.id);
            // A word is the slot's newest if no newer one is held: parts of a tick come in any order.
            if word.is_none_or(|held| held.tick < tick) {
                *word = Some(Word { wire, tick });
            }
        }
        for departure in self.arriving.heard_departures.drain(..) {
            let word = slot_word(&mut self.words, departure.slot);
            // An actor told after the departure is back, not gone.
            if word.is_some_and(|held| held.tick < departure.tick) {
                *word = None;
            }
        }
        self.arriving.actors = 0;
        self.arriving.departures = 0;
        self.show();
    }

    /// Lets go of the words the newest tick has outlived, and shows the rest.
    fn show(&mut self) {
        let (newest, expiry) = (self.newest, self.expiry_ticks);
        for word in &mut self.words {
            if word.is_some_and(|held| newest - held.tick > expiry) {
                *word = None;
            }
        }
        self.shown.clear();
        self.shown
            .extend(self.words.iter().flatten().map(|word| ToldActor { wire: word.wire, silent: newest - word.tick }));
    }
}

/// The word of `slot`. The wire refuses a slot past what a server may declare, so one past the session's slots, or a
/// word before a session's start, is a caller out of its contract: the test view fails loudly rather than show a
/// valid actor as absent.
fn slot_word(words: &mut [Option<Word>], slot: u16) -> &mut Option<Word> {
    let held = words.len();
    words.get_mut(usize::from(slot)).unwrap_or_else(|| panic!("slot {slot} is past the {held} slots of the session"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The highest slot a server may declare.
    const HIGHEST: u16 = {
        assert!(MAX_SERVER_ACTORS <= 1 << 16, "a server's slots fit the wire's");
        #[allow(clippy::cast_possible_truncation, reason = "asserted just above")]
        {
            (MAX_SERVER_ACTORS - 1) as u16
        }
    };

    fn actor(id: u16) -> ActorWire {
        ActorWire { id, ..ActorWire::default() }
    }

    /// A complete part of `tick`, as the pump delivers one.
    fn hear(told: &mut Told, tick: u64, actors: &[ActorWire], departures: &[Departure]) {
        told.begin_part(tick, actors.len().try_into().expect("few"), departures.len().try_into().expect("few"));
        for wire in actors {
            told.hear_actor(*wire);
        }
        for departure in departures {
            told.hear_departure(*departure);
        }
    }

    fn ages(told: &Told) -> Vec<(u16, u64)> {
        told.told().1.iter().map(|told| (told.wire.id, told.silent)).collect()
    }

    #[test]
    fn an_actor_ages_with_the_ticks_and_a_new_word_brings_it_to_zero() {
        let mut told = Told::default();
        told.begin_session(48);
        hear(&mut told, 10, &[actor(1), actor(2)], &[]);
        assert_eq!((told.told().0, ages(&told)), (10, vec![(1, 0), (2, 0)]));
        hear(&mut told, 13, &[actor(2)], &[]);
        assert_eq!((told.told().0, ages(&told)), (13, vec![(1, 3), (2, 0)]), "a silent tick still ages");
        hear(&mut told, 14, &[], &[]);
        assert_eq!(ages(&told), vec![(1, 4), (2, 1)], "a part of no actors is a tick heard");
    }

    #[test]
    fn the_parts_of_a_tick_add_up_in_any_order() {
        let mut told = Told::default();
        told.begin_session(48);
        hear(&mut told, 20, &[actor(3)], &[]);
        hear(&mut told, 20, &[actor(1)], &[]);
        assert_eq!(ages(&told), vec![(1, 0), (3, 0)]);
    }

    #[test]
    fn a_part_split_by_a_pump_shows_nothing_of_it_until_its_last_record() {
        let mut told = Told::default();
        told.begin_session(48);
        hear(&mut told, 1, &[actor(1)], &[]);
        told.begin_part(2, 2, 1);
        told.hear_actor(actor(2));
        told.hear_actor(actor(3));
        assert_eq!((told.told().0, ages(&told)), (1, vec![(1, 0)]), "the departure is yet to come");
        told.hear_departure(Departure { slot: 1, tick: 2 });
        assert_eq!((told.told().0, ages(&told)), (2, vec![(2, 0), (3, 0)]));
    }

    #[test]
    fn a_departure_removes_a_word_older_than_it_and_not_one_told_after() {
        let mut told = Told::default();
        told.begin_session(48);
        hear(&mut told, 5, &[actor(1), actor(2)], &[]);
        hear(&mut told, 9, &[actor(2)], &[Departure { slot: 1, tick: 7 }, Departure { slot: 2, tick: 7 }]);
        assert_eq!(ages(&told), vec![(2, 0)], "slot 1 left at 7, slot 2 was told at 9");
        hear(&mut told, 10, &[], &[Departure { slot: 9, tick: 3 }]);
        assert_eq!(ages(&told), vec![(2, 1)], "a slot never told departs from nothing");
    }

    #[test]
    fn a_late_part_does_not_bring_back_what_a_newer_word_replaced() {
        let mut told = Told::default();
        told.begin_session(48);
        let moved = ActorWire { kind: 4, ..actor(1) };
        hear(&mut told, 12, &[moved], &[]);
        hear(&mut told, 11, &[actor(1)], &[]);
        assert_eq!(told.told().1[0].wire.kind, 4);
        assert_eq!(told.told().1[0].silent, 0);
    }

    #[test]
    fn an_actor_is_let_go_once_the_newest_tick_is_past_its_horizon() {
        let mut told = Told::default();
        told.begin_session(48);
        hear(&mut told, 1, &[actor(1)], &[]);
        hear(&mut told, 49, &[], &[]);
        assert_eq!(ages(&told), vec![(1, 48)], "the horizon is inclusive");
        hear(&mut told, 50, &[], &[]);
        assert_eq!(ages(&told), vec![], "1 + 48 < 50");
    }

    #[test]
    fn the_horizon_is_inclusive_at_the_last_ticks_the_wire_holds() {
        let mut told = Told::default();
        told.begin_session(48);
        let last = u64::MAX;
        hear(&mut told, last - 48, &[actor(1)], &[]);
        hear(&mut told, last, &[], &[]);
        assert_eq!(ages(&told), vec![(1, 48)], "a word at exactly the horizon is kept, with nothing to overflow");
        let mut told = Told::default();
        told.begin_session(48);
        hear(&mut told, last - 49, &[actor(1)], &[]);
        hear(&mut told, last, &[], &[]);
        assert_eq!(ages(&told), vec![], "a tick past it is let go");
    }

    #[test]
    fn a_session_allocates_once_at_its_start_and_gives_it_all_back() {
        use mork_test_support::{thread_allocations, thread_live_bytes};

        let (allocations, live) = (thread_allocations(), thread_live_bytes());
        let mut told = Told::default();
        told.begin_session(48);
        assert!(thread_allocations() > allocations, "the storage is made at the session's start");
        // New slots, the most records a part holds, departures, the highest slot, a second session.
        let crowd: Vec<_> = (0..254).chain([HIGHEST]).map(actor).collect();
        let gone: Vec<_> = (0..254).map(|slot| Departure { slot, tick: 1 }).collect();
        let before = thread_allocations();
        hear(&mut told, 1, &crowd, &[]);
        hear(&mut told, 2, &[], &gone);
        hear(&mut told, 3, &[], &[Departure { slot: HIGHEST, tick: 2 }]);
        told.begin_session(48);
        hear(&mut told, 4, &crowd, &[]);
        assert_eq!(thread_allocations(), before, "no tick allocates, whatever it brings");
        assert_eq!(ages(&told).len(), 255);
        drop((crowd, gone));
        told.release();
        assert_eq!(thread_live_bytes(), live, "released, nothing is left of the session");
        drop(told);
    }

    #[test]
    fn the_highest_slot_a_server_may_declare_is_told() {
        let mut told = Told::default();
        told.begin_session(48);
        hear(&mut told, 1, &[actor(HIGHEST)], &[]);
        assert_eq!(ages(&told), vec![(HIGHEST, 0)]);
        hear(&mut told, 2, &[], &[Departure { slot: HIGHEST, tick: 2 }]);
        assert_eq!(ages(&told), vec![]);
    }

    #[test]
    #[should_panic(expected = "is past the")]
    fn an_actor_past_the_servers_slots_fails_loudly_instead_of_vanishing() {
        let mut told = Told::default();
        told.begin_session(48);
        hear(&mut told, 1, &[actor(HIGHEST + 1)], &[]);
    }

    #[test]
    #[should_panic(expected = "is past the")]
    fn a_departure_past_the_servers_slots_fails_loudly() {
        let mut told = Told::default();
        told.begin_session(48);
        hear(&mut told, 1, &[], &[Departure { slot: HIGHEST + 1, tick: 1 }]);
    }
}
