//! The told set the client holds from the parts it has heard, each actor with the ticks since it was last told, and
//! the judgement of whether the set is complete (D-PLHL4VJV6T22U665). Placement judges a build among these actors,
//! each by its own age, and a test sees the wire through them. The actors drawn (`remotes::Remotes`) follow this set
//! slot by slot, and the replica's lights follow it too, so that one ordering, the watermarks below, says what each
//! of them holds: the core client delivers every part of every recent tick, in whatever order it came.
//!
//! The set lives in the session's block (D-VJ4AJBXXRDPTBKNA), laid in an `Arena` at its bounds so that no tick
//! allocates and the session's footprint counts it: a slot for each the server's announcement says its table holds.
//!
//! A part's records are held back until all of them are here, as a frame's were: a pump may end between a part's
//! announcement and its last record, and the set never shows a part split by it.
//!
//! The set is **complete as of its newest tick `t`** only when all of these hold:
//! 1. a part was heard whole, none is under way, and every part of every tick in `(t - N, t]` was heard, ticks before
//!    the first the server could send (the tick after the welcome's) excepted;
//! 2. no part 0 among them says the set is untold or overloaded;
//! 3. `t - N` is at or above the unresolved horizon;
//! 4. every actor's kind is one the client knows, which the one who knows the kinds judges (`state::Bystanders`).

use mork_core::actors::arena::{Arena, Full};
use mork_core::protocol::{ActorWire, Departure, Part, ToldFlags};
use mork_core::told::{MAX_EXPIRY_TICKS, floor_interval};

/// The most actors, and the most departures, a part announces: a count is a byte.
const PART_RECORDS: usize = u8::MAX as usize;

/// An actor of the told set.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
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

/// What the client holds of a slot: its word, and the watermark that orders later words against it.
#[derive(Clone, Copy, Default)]
struct Slot {
    word: Option<Word>,
    /// The tick of the last update or departure applied to the slot.
    settled: Option<u64>,
    /// The tick at or below which a word is dropped: what the slot settled at, or, once its actor is expired, the
    /// horizon its last word held to, since a word at or below it cannot be told from a stale one.
    mark: Option<u64>,
}

impl Slot {
    /// Whether the word was let go for the silence past its horizon, and no departure or newer word since: the mark
    /// is then past the tick settled, which a word or a departure sets it level with. The actor's next word pops back.
    fn expired(&self) -> bool {
        matches!((self.settled, self.mark), (Some(settled), Some(mark)) if mark > settled)
    }
}

/// A part whose records are arriving: its place among its tick's, what part 0 says of the set, how many records it
/// announced, and those that have arrived.
struct Arriving<'a> {
    tick: u64,
    part: Part,
    flags: Option<ToldFlags>,
    actors: usize,
    departures: usize,
    heard_actors: &'a mut [ActorWire],
    actors_heard: usize,
    heard_departures: &'a mut [Departure],
    departures_heard: usize,
}

impl Arriving<'_> {
    fn complete(&self) -> bool {
        self.actors_heard == self.actors && self.departures_heard == self.departures
    }

    fn clear(&mut self) {
        (self.actors, self.departures, self.actors_heard, self.departures_heard) = (0, 0, 0, 0);
    }
}

/// What the window keeps of a tick: which parts of it were heard, and whether its part 0 says the set is short.
#[derive(Clone, Copy, Default)]
struct TickHeard {
    tick: u64,
    heard: bool,
    last: u8,
    /// A bit for each part heard: part `i` is bit `i`.
    parts: u16,
    short: bool,
}

impl TickHeard {
    fn whole(&self) -> bool {
        u32::from(self.parts) == (1 << (u32::from(self.last) + 1)) - 1 && !self.short
    }
}

pub struct Told<'a> {
    /// How many ticks an actor goes unheard before it is let go, from the `Welcome`.
    expiry_ticks: u64,
    /// The floor interval `N`: the ticks of the window. Zero until a session begins.
    interval: u64,
    /// The first tick the server could send: the one after the tick the welcome says.
    first_send: u64,
    /// Whether a part was heard whole since the session began.
    heard: bool,
    /// The newest tick of a part whose records have all arrived.
    newest: u64,
    /// What each of the last `N` ticks is known by: tick `t` is entry `t % N`.
    window: &'a mut [TickHeard],
    /// The conservative maximum of the watermarks an expiry raised over words that were dropped for them.
    unresolved: u64,
    /// The slots, by slot: as many as the server's table holds.
    slots: &'a mut [Slot],
    /// The slots whose held actor expired, or a departure took, or a word came for past its horizon, since the last
    /// `drain_retired`, beside the slots: whatever is drawn of the actor is not the continuation of what comes next.
    retired: &'a mut [bool],
    /// How many times an actor expired and was told again after its horizon, or a word came for it past it: the
    /// actor popped back into view.
    pops: u64,
    /// Whether any slot is retired.
    retiring: bool,
    /// One past the highest slot written in the session: the walks over the slots stop there.
    reach: usize,
    arriving: Arriving<'a>,
    /// The told set as `told` shows it, made when a part is complete: its first `shown_len`.
    shown: &'a mut [ToldActor],
    shown_len: usize,
    /// How many times the shown set was made again, which a consumer of it compares to know it changed.
    shown_times: u64,
}

impl Told<'_> {
    /// The bytes `new` lays out for a server whose table holds `slots`.
    pub fn footprint(slots: usize) -> usize {
        Arena::measure(|arena| Told::new(arena, slots).map(drop)).expect("the measuring arena has no bound")
    }
}

impl<'a> Told<'a> {
    /// The storage of a set of a server whose table holds `slots`, laid in `arena` at its bounds, holding nothing:
    /// `begin_session` starts one.
    pub fn new(arena: &Arena<'a>, slots: usize) -> Result<Self, Full> {
        let arriving = Arriving {
            tick: 0,
            part: Part::default(),
            flags: None,
            actors: 0,
            departures: 0,
            heard_actors: arena.slice(PART_RECORDS, ActorWire::default())?,
            actors_heard: 0,
            heard_departures: arena.slice(PART_RECORDS, Departure { slot: 0, tick: 0 })?,
            departures_heard: 0,
        };
        Ok(Self {
            expiry_ticks: 0,
            interval: 0,
            first_send: 0,
            heard: false,
            newest: 0,
            window: arena.slice(MAX_EXPIRY_TICKS as usize, TickHeard::default())?,
            unresolved: 0,
            slots: arena.slice(slots, Slot::default())?,
            retired: arena.slice(slots, false)?,
            retiring: false,
            pops: 0,
            reach: 0,
            arriving,
            shown: arena.slice(slots, ToldActor::default())?,
            shown_len: 0,
            shown_times: 0,
        })
    }

    /// A session welcomed at tick `welcomed` begins with nothing told, of a server at `tick_hz` whose words are held
    /// `expiry_ticks` (the `Welcome`'s, which holds 1 <= `N` < `E_t`). The server's first send is the tick after the
    /// welcome's.
    pub fn begin_session(&mut self, tick_hz: u32, welcomed: u64, expiry_ticks: u8) {
        self.clear();
        self.expiry_ticks = u64::from(expiry_ticks);
        self.interval = u64::from(floor_interval(tick_hz).max(1));
        self.first_send = welcomed.saturating_add(1);
    }

    /// Lets go of everything told, the session's timing kept.
    pub fn clear(&mut self) {
        self.heard = false;
        self.newest = 0;
        self.unresolved = 0;
        self.slots[..self.reach].fill(Slot::default());
        self.retired[..self.reach].fill(false);
        self.retiring = false;
        self.pops = 0;
        self.reach = 0;
        self.window.fill(TickHeard::default());
        self.arriving.clear();
        self.shown_len = 0;
        self.shown_times += 1;
    }

    /// Part `part` of `tick` begins, of `actors` actors and `departures` departures to come; a part 0 brings the
    /// `flags` the sender says of the set.
    pub fn begin_part(&mut self, tick: u64, part: Part, flags: Option<ToldFlags>, actors: u8, departures: u8) {
        let arriving = &mut self.arriving;
        arriving.tick = tick;
        arriving.part = part;
        arriving.flags = flags;
        arriving.actors = usize::from(actors);
        arriving.departures = usize::from(departures);
        arriving.actors_heard = 0;
        arriving.departures_heard = 0;
        self.commit_when_complete();
    }

    pub fn hear_actor(&mut self, wire: ActorWire) {
        let arriving = &mut self.arriving;
        if arriving.actors_heard < arriving.actors {
            arriving.heard_actors[arriving.actors_heard] = wire;
            arriving.actors_heard += 1;
            self.commit_when_complete();
        }
    }

    pub fn hear_departure(&mut self, departure: Departure) {
        let arriving = &mut self.arriving;
        if arriving.departures_heard < arriving.departures {
            arriving.heard_departures[arriving.departures_heard] = departure;
            arriving.departures_heard += 1;
            self.commit_when_complete();
        }
    }

    /// The newest tick of a complete part, and the actors told, by slot.
    pub fn told(&self) -> (u64, &[ToldActor]) {
        (self.newest, &self.shown[..self.shown_len])
    }

    /// How many times the set `told` shows was made again: it differs from the last time only if this does.
    pub fn shown_times(&self) -> u64 {
        self.shown_times
    }

    /// How many times an actor popped back this session: it was let go for the silence past its horizon, or a word
    /// came for it past the horizon of the one held, and then it was told. Within the scripted loss trace none does.
    pub const fn pops(&self) -> u64 {
        self.pops
    }

    /// Hands `each` the slots whose actor left the set since the last call, by expiry, by a departure or by a word
    /// that came for it past its horizon: what is drawn of the actor, its body and its light, is of one that left, and
    /// is let go before the slot's next word, which may be in the same pump, is taken for its continuation.
    pub fn drain_retired(&mut self, mut each: impl FnMut(u16)) {
        if !std::mem::take(&mut self.retiring) {
            return;
        }
        for (slot, retired) in self.retired[..self.reach].iter_mut().enumerate() {
            if std::mem::take(retired) {
                each(u16::try_from(slot).expect("a slot of the wire"));
            }
        }
    }

    /// The tick the set's unresolved horizon stands at: a word dropped under a watermark an expiry raised keeps the
    /// set incomplete until the window is past it.
    pub fn unresolved(&self) -> u64 {
        self.unresolved
    }

    /// Whether the set is complete as of its newest tick, by the first three of the judgement's conditions.
    pub fn complete(&self) -> bool {
        let (newest, interval) = (self.newest, self.interval);
        // Before a session, before any part, and while a part is under way, nothing is known whole.
        if interval == 0 || !self.heard || !self.arriving.complete() {
            return false;
        }
        let first = newest.saturating_sub(interval - 1).max(self.first_send);
        let every_part_of_the_window = (first..=newest).all(|tick| {
            let entry = &self.window[self.entry_of(tick)];
            entry.heard && entry.tick == tick && entry.whole()
        });
        every_part_of_the_window && newest.saturating_sub(interval) >= self.unresolved
    }

    /// Where the window keeps what it knows of `tick`.
    fn entry_of(&self, tick: u64) -> usize {
        usize::try_from(tick % self.interval).expect("a floor interval is a byte at most")
    }

    fn commit_when_complete(&mut self) {
        if self.interval == 0 || !self.arriving.complete() {
            return;
        }
        let tick = self.arriving.tick;
        self.heard = true;
        self.newest = self.newest.max(tick);
        self.note_part_heard();
        let Self { slots, retired, retiring, pops, reach, unresolved, arriving, expiry_ticks, .. } = self;
        for wire in &arriving.heard_actors[..arriving.actors_heard] {
            let slot = slot_of(slots, wire.id);
            *reach = (*reach).max(usize::from(wire.id) + 1);
            // A word past the horizon of the one held is of an actor that has come since: what was held is retired
            // first, before the two are compared, so that an incarnation that wrapped to the same number is not
            // taken for the actor that left.
            if let Some(held) = slot.word.filter(|held| tick.saturating_sub(held.tick) > *expiry_ticks) {
                let mark = Some(held.tick.saturating_add(*expiry_ticks));
                *slot = Slot { word: None, settled: slot.settled, mark };
                retired[usize::from(wire.id)] = true;
                *retiring = true;
            }
            if let Some(mark) = slot.mark.filter(|&mark| tick <= mark) {
                // Dropped for a watermark an expiry raised, over what the slot last applied: the actor may be told,
                // and what this set holds of it is missing.
                if slot.settled.is_none_or(|settled| tick > settled) {
                    *unresolved = (*unresolved).max(mark);
                }
                continue;
            }
            *pops += u64::from(slot.expired());
            let word = Some(Word { wire: *wire, tick });
            *slot = Slot { word, settled: Some(tick), mark: Some(tick) };
        }
        for departure in &arriving.heard_departures[..arriving.departures_heard] {
            let at = usize::from(departure.slot);
            let slot = slot_of(slots, departure.slot);
            *reach = (*reach).max(at + 1);
            // An actor told after the departure is back, not gone.
            if slot.mark.is_none_or(|mark| departure.tick > mark) {
                // What is drawn of the actor is gone with it, though a word may fill the slot before the pump
                // reconciles what is drawn.
                if slot.word.is_some() {
                    retired[at] = true;
                    *retiring = true;
                }
                *slot = Slot { word: None, settled: Some(departure.tick), mark: Some(departure.tick) };
            }
        }
        arriving.clear();
        self.show();
    }

    /// The part is heard: noted in the window against its tick, when the tick is one the window still holds.
    fn note_part_heard(&mut self) {
        let (tick, part, flags) = (self.arriving.tick, self.arriving.part, self.arriving.flags);
        let at = self.entry_of(tick);
        let entry = &mut self.window[at];
        if !entry.heard || tick > entry.tick {
            *entry = TickHeard { tick, heard: true, last: part.last, parts: 0, short: false };
        } else if tick < entry.tick {
            return;
        }
        entry.parts |= 1 << part.index;
        entry.short |= flags.is_some_and(|flags| flags.untold || flags.overloaded);
    }

    /// Lets go of the words the newest tick has outlived, and shows the rest.
    fn show(&mut self) {
        let (newest, expiry) = (self.newest, self.expiry_ticks);
        for (at, slot) in self.slots[..self.reach].iter_mut().enumerate() {
            if let Some(word) = slot.word.filter(|word| newest - word.tick > expiry) {
                // What was heard of the slot holds until the horizon its last word reached; what is drawn of the
                // actor is let go with it, though a word may fill the slot before the pump reconciles it.
                let mark = Some(word.tick.saturating_add(expiry));
                *slot = Slot { word: None, settled: slot.settled, mark };
                self.retired[at] = true;
                self.retiring = true;
            }
        }
        let told = self.slots[..self.reach].iter().filter_map(|slot| slot.word);
        self.shown_len = 0;
        self.shown_times += 1;
        for (shown, word) in self.shown.iter_mut().zip(told) {
            *shown = ToldActor { wire: word.wire, silent: newest - word.tick };
            self.shown_len += 1;
        }
    }
}

/// The slot of `slot`. The wire refuses a slot past what a server may declare, so one past the session's slots is a
/// caller out of its contract: the set fails loudly rather than show a valid actor as absent.
fn slot_of(slots: &mut [Slot], slot: u16) -> &mut Slot {
    let held = slots.len();
    slots.get_mut(usize::from(slot)).unwrap_or_else(|| panic!("slot {slot} is past the {held} slots of the session"))
}

#[cfg(test)]
mod tests {
    use mork_core::actors::arena::OwnedBlock;
    use mork_core::content::MAX_SERVER_ACTORS;
    use mork_core::session::BLOCK_ALIGNMENT;

    use super::*;

    /// The slots of the server the tests hear: as many as a server may declare.
    const SLOTS: usize = MAX_SERVER_ACTORS as usize;

    /// The highest slot a server may declare.
    const HIGHEST: u16 = {
        assert!(MAX_SERVER_ACTORS <= 1 << 16, "a server's slots fit the wire's");
        #[allow(clippy::cast_possible_truncation, reason = "asserted just above")]
        {
            (MAX_SERVER_ACTORS - 1) as u16
        }
    };

    /// A block the set fills exactly.
    fn block() -> OwnedBlock {
        OwnedBlock::new(Told::footprint(SLOTS))
    }

    /// 30 Hz: N = 15, welcomed at tick 0, so that the server's first send is tick 1.
    fn session<'a>(arena: &Arena<'a>) -> Told<'a> {
        session_at(arena, 0)
    }

    fn session_at<'a>(arena: &Arena<'a>, welcomed: u64) -> Told<'a> {
        let mut told = Told::new(arena, SLOTS).expect("the block is the footprint");
        told.begin_session(30, welcomed, 48);
        told
    }

    fn actor(id: u16) -> ActorWire {
        ActorWire { id, ..ActorWire::default() }
    }

    const WHOLE: Part = Part { index: 0, last: 0 };

    /// A complete part of `tick`, as the pump delivers one.
    fn hear_part(
        told: &mut Told,
        tick: u64,
        part: Part,
        flags: Option<ToldFlags>,
        actors: &[ActorWire],
        departures: &[Departure],
    ) {
        let (count, gone) = (actors.len().try_into().expect("few"), departures.len().try_into().expect("few"));
        told.begin_part(tick, part, flags, count, gone);
        for wire in actors {
            told.hear_actor(*wire);
        }
        for departure in departures {
            told.hear_departure(*departure);
        }
    }

    /// A tick of one part, nothing amiss.
    fn hear(told: &mut Told, tick: u64, actors: &[ActorWire], departures: &[Departure]) {
        hear_part(told, tick, WHOLE, Some(ToldFlags::default()), actors, departures);
    }

    fn ages(told: &Told) -> Vec<(u16, u64)> {
        told.told().1.iter().map(|told| (told.wire.id, told.silent)).collect()
    }

    /// Every tick of `from..=to` heard whole and well, of no actors.
    fn hear_ticks(told: &mut Told, from: u64, to: u64) {
        for tick in from..=to {
            hear(told, tick, &[], &[]);
        }
    }

    #[test]
    fn an_actor_ages_with_the_ticks_and_a_new_word_brings_it_to_zero() {
        let mut block = block();
        let mut told = session(&block.arena());
        hear(&mut told, 10, &[actor(1), actor(2)], &[]);
        assert_eq!((told.told().0, ages(&told)), (10, vec![(1, 0), (2, 0)]));
        hear(&mut told, 13, &[actor(2)], &[]);
        assert_eq!((told.told().0, ages(&told)), (13, vec![(1, 3), (2, 0)]), "a silent tick still ages");
        hear(&mut told, 14, &[], &[]);
        assert_eq!(ages(&told), vec![(1, 4), (2, 1)], "a part of no actors is a tick heard");
    }

    #[test]
    fn the_parts_of_a_tick_add_up_in_any_order() {
        let mut block = block();
        let mut told = session(&block.arena());
        hear(&mut told, 20, &[actor(3)], &[]);
        hear(&mut told, 20, &[actor(1)], &[]);
        assert_eq!(ages(&told), vec![(1, 0), (3, 0)]);
    }

    #[test]
    fn a_part_split_by_a_pump_shows_nothing_of_it_until_its_last_record() {
        let mut block = block();
        let mut told = session(&block.arena());
        hear(&mut told, 1, &[actor(1)], &[]);
        told.begin_part(2, WHOLE, None, 2, 1);
        told.hear_actor(actor(2));
        told.hear_actor(actor(3));
        assert_eq!((told.told().0, ages(&told)), (1, vec![(1, 0)]), "the departure is yet to come");
        told.hear_departure(Departure { slot: 1, tick: 2 });
        assert_eq!((told.told().0, ages(&told)), (2, vec![(2, 0), (3, 0)]));
    }

    #[test]
    fn a_departure_removes_a_word_older_than_it_and_not_one_told_after() {
        let mut block = block();
        let mut told = session(&block.arena());
        hear(&mut told, 5, &[actor(1), actor(2)], &[]);
        hear(&mut told, 9, &[actor(2)], &[Departure { slot: 1, tick: 7 }, Departure { slot: 2, tick: 7 }]);
        assert_eq!(ages(&told), vec![(2, 0)], "slot 1 left at 7, slot 2 was told at 9");
        hear(&mut told, 10, &[], &[Departure { slot: 9, tick: 3 }]);
        assert_eq!(ages(&told), vec![(2, 1)], "a slot never told departs from nothing");
    }

    #[test]
    fn a_late_part_does_not_bring_back_what_a_newer_word_replaced() {
        let mut block = block();
        let mut told = session(&block.arena());
        let moved = ActorWire { kind: 4, ..actor(1) };
        hear(&mut told, 12, &[moved], &[]);
        hear(&mut told, 11, &[actor(1)], &[]);
        assert_eq!(told.told().1[0].wire.kind, 4);
        assert_eq!(told.told().1[0].silent, 0);
    }

    #[test]
    fn a_departure_orders_the_words_of_its_slot_by_tick() {
        let mut block = block();
        let mut told = session(&block.arena());
        hear(&mut told, 5, &[actor(1)], &[]);
        hear(&mut told, 9, &[], &[Departure { slot: 1, tick: 8 }]);
        hear(&mut told, 9, &[actor(1)], &[]);
        assert_eq!(ages(&told), vec![(1, 0)], "told at 9, after the departure at 8, it is back");
        hear(&mut told, 10, &[], &[Departure { slot: 1, tick: 10 }]);
        hear(&mut told, 10, &[actor(1)], &[]);
        assert_eq!(ages(&told), vec![], "a word at the tick of the departure is not after it");
        hear(&mut told, 11, &[], &[Departure { slot: 3, tick: 11 }]);
        hear(&mut told, 10, &[actor(3)], &[]);
        assert_eq!(ages(&told), vec![], "a word from before a departure does not bring its actor back");
    }

    #[test]
    fn an_actor_is_let_go_once_the_newest_tick_is_past_its_horizon() {
        let mut block = block();
        let mut told = session(&block.arena());
        hear(&mut told, 1, &[actor(1)], &[]);
        hear(&mut told, 49, &[], &[]);
        assert_eq!(ages(&told), vec![(1, 48)], "the horizon is inclusive");
        hear(&mut told, 50, &[], &[]);
        assert_eq!(ages(&told), vec![], "1 + 48 < 50");
    }

    #[test]
    fn the_horizon_is_inclusive_at_the_last_ticks_the_wire_holds() {
        let mut block = block();
        let mut told = session(&block.arena());
        let last = u64::MAX;
        hear(&mut told, last - 48, &[actor(1)], &[]);
        hear(&mut told, last, &[], &[]);
        assert_eq!(ages(&told), vec![(1, 48)], "a word at exactly the horizon is kept, with nothing to overflow");
        told.begin_session(30, 0, 48);
        hear(&mut told, last - 49, &[actor(1)], &[]);
        hear(&mut told, last, &[], &[]);
        assert_eq!(ages(&told), vec![], "a tick past it is let go");
    }

    #[test]
    fn the_set_is_complete_once_every_part_of_the_window_is_heard() {
        let mut block = block();
        let mut told = session(&block.arena());
        assert!(!told.complete(), "nothing heard");
        // Heard from tick 20 on, though welcomed at 0: ticks 1 to 19 are missing until the window is past them.
        hear_ticks(&mut told, 20, 33);
        assert!(!told.complete(), "the window (33 - 15, 33] holds 19, which was not heard");
        hear(&mut told, 34, &[], &[]);
        assert!(told.complete(), "(34 - 15, 34] is 20 to 34, every part of it heard");
    }

    #[test]
    fn the_first_send_after_a_positive_welcome_is_a_whole_window_and_no_part_yet_is_not() {
        let mut block = block();
        let mut told = session_at(&block.arena(), 100);
        assert!(!told.complete(), "a positive welcome tick and no part heard: the window is empty, and is not whole");
        // Admission stamps the welcome with tick - 1, so the first actors are the tick after it.
        hear(&mut told, 101, &[actor(1)], &[]);
        assert!(told.complete(), "101 is the first send: nothing before it is missing");
        hear_ticks(&mut told, 102, 130);
        assert!(told.complete());
        told.begin_session(30, 100, 48);
        assert!(!told.complete(), "a restarted session has heard nothing");
        // A part of the welcome's own tick, which the server never sends, is not what makes a window whole.
        hear(&mut told, 100, &[], &[]);
        assert!(told.complete(), "though one heard anyway, 100 is before the first send and is not asked for");
    }

    #[test]
    fn a_lost_first_send_leaves_the_set_incomplete_until_the_window_is_past_it() {
        let mut block = block();
        let mut told = session_at(&block.arena(), 100);
        hear_ticks(&mut told, 102, 115);
        assert!(!told.complete(), "101, the first send, was lost, and the window (115 - 15, 115] holds it");
        hear(&mut told, 116, &[], &[]);
        assert!(told.complete(), "(116 - 15, 116] is 102 to 116");
    }

    #[test]
    fn a_missing_part_or_tick_leaves_the_set_incomplete_for_the_interval_after_it() {
        let mut block = block();
        let mut told = session(&block.arena());
        hear_ticks(&mut told, 1, 20);
        assert!(told.complete());
        // Tick 21's second part never comes.
        let (zero, one) = (Part { index: 0, last: 1 }, Part { index: 1, last: 1 });
        hear_part(&mut told, 21, zero, Some(ToldFlags::default()), &[actor(1)], &[]);
        assert!(!told.complete(), "a part of the tick is missing");
        hear_ticks(&mut told, 22, 35);
        assert!(!told.complete(), "still in the window at 35: 35 - 15 < 21");
        hear(&mut told, 36, &[], &[]);
        assert!(told.complete(), "past the window it is out of: (36 - 15, 36]");
        // The late part, in a tick the window still holds, completes it.
        told.begin_session(30, 0, 48);
        hear_ticks(&mut told, 1, 20);
        hear_part(&mut told, 21, one, None, &[actor(2)], &[]);
        assert!(!told.complete(), "part 0 is missing");
        hear_part(&mut told, 21, zero, Some(ToldFlags::default()), &[actor(1)], &[]);
        assert!(told.complete(), "both parts, in either order");
        // A tick no part of which was heard.
        told.begin_session(30, 0, 48);
        hear_ticks(&mut told, 1, 20);
        hear_ticks(&mut told, 22, 25);
        assert!(!told.complete(), "tick 21 was never heard");
        hear_ticks(&mut told, 26, 36);
        assert!(told.complete(), "36 - 15 = 21 is out of the window");
    }

    #[test]
    fn a_part_under_way_leaves_the_set_incomplete() {
        let mut block = block();
        let mut told = session(&block.arena());
        hear_ticks(&mut told, 1, 20);
        told.begin_part(21, WHOLE, Some(ToldFlags::default()), 1, 0);
        assert!(!told.complete(), "the tick's actors are yet to come");
        told.hear_actor(actor(1));
        assert!(told.complete());
    }

    #[test]
    fn silent_ticks_at_the_floor_keep_the_set_complete() {
        let mut block = block();
        let mut told = session(&block.arena());
        hear(&mut told, 1, &[actor(1), actor(2)], &[]);
        // Fifteen ticks and more of no word of either: parts of no actors, each heard, are not missing parts.
        hear_ticks(&mut told, 2, 41);
        assert!(told.complete());
        assert_eq!(ages(&told), vec![(1, 40), (2, 40)], "they are held, 40 ticks old, within 48");
    }

    #[test]
    fn an_untold_or_overloaded_part_zero_leaves_the_set_incomplete_for_the_interval() {
        let mut block = block();
        let mut told = session(&block.arena());
        for flags in [ToldFlags { untold: true, overloaded: false }, ToldFlags { untold: true, overloaded: true }] {
            told.begin_session(30, 0, 48);
            hear_ticks(&mut told, 1, 20);
            hear_part(&mut told, 21, WHOLE, Some(flags), &[], &[]);
            hear_ticks(&mut told, 22, 35);
            assert!(!told.complete(), "{flags:?} at 21 is in the window (35 - 15, 35]");
            hear(&mut told, 36, &[], &[]);
            assert!(told.complete(), "and out of it at 36");
        }
        told.begin_session(30, 0, 48);
        hear_ticks(&mut told, 1, 20);
        hear_part(&mut told, 21, WHOLE, Some(ToldFlags { untold: false, overloaded: true }), &[], &[]);
        assert!(!told.complete(), "overload alone, though it implies untold, is refused as itself");
    }

    // DESIGN's expiry script: an actor last heard at 1 departs at 2, and the departure's sends are all lost; it is
    // re-told, its parts delayed behind tick 50, which expires it (1 + 48 < 50) and raises its watermark to the
    // horizon, 49. The re-told words arrive after, at or below it, and are dropped.
    #[test]
    fn a_word_an_expiry_horizon_dropped_leaves_the_set_unresolved_until_the_window_is_past_it() {
        // The variant with the re-tell's turns at 48 and 63: the set reads incomplete at 63, with the actor held.
        let mut block = block();
        let mut told = session(&block.arena());
        hear(&mut told, 1, &[actor(1)], &[]);
        hear_ticks(&mut told, 2, 46);
        hear(&mut told, 50, &[], &[]);
        assert_eq!(ages(&told), vec![], "1 + 48 < 50: the ghost expired");
        hear(&mut told, 47, &[actor(1)], &[]);
        hear(&mut told, 48, &[actor(1)], &[]);
        hear(&mut told, 49, &[], &[]);
        assert_eq!(ages(&told), vec![], "words at or below the horizon cannot be told from stale ones");
        assert_eq!(told.unresolved(), 49);
        assert!(!told.complete(), "at 50 the window 36 to 50 is whole, and a told actor is missing");
        hear_ticks(&mut told, 51, 62);
        hear(&mut told, 63, &[actor(1)], &[]);
        assert_eq!(ages(&told), vec![(1, 0)], "held again at 63, above the horizon");
        assert!(!told.complete(), "yet 63 - 15 = 48 is below 49: recovery is not completeness");
        hear(&mut told, 64, &[], &[]);
        assert!(told.complete(), "64 - 15 = 49, and every part of 50 to 64 was heard");
    }

    #[test]
    fn the_variant_with_the_retell_at_49_recovers_at_64() {
        // The re-tell's turns at 49 and 64: the word at 49 is at the horizon and dropped too.
        let mut block = block();
        let mut told = session(&block.arena());
        hear(&mut told, 1, &[actor(1)], &[]);
        hear_ticks(&mut told, 2, 46);
        hear(&mut told, 50, &[], &[]);
        hear(&mut told, 47, &[actor(1)], &[]);
        hear(&mut told, 48, &[], &[]);
        hear(&mut told, 49, &[actor(1)], &[]);
        assert_eq!(ages(&told), vec![], "47 and 49 are at or below the horizon, 49");
        assert_eq!(told.unresolved(), 49);
        assert!(!told.complete(), "incomplete at 50");
        hear_ticks(&mut told, 51, 63);
        assert!(!told.complete(), "63 - 15 = 48 is below 49");
        hear(&mut told, 64, &[actor(1)], &[]);
        assert_eq!(ages(&told), vec![(1, 0)], "held again at 64");
        assert!(told.complete(), "and complete at 64: 64 - 15 = 49");
    }

    #[test]
    fn ordinary_reordering_does_not_raise_the_unresolved_horizon() {
        let mut block = block();
        let mut told = session(&block.arena());
        hear(&mut told, 12, &[actor(1)], &[]);
        hear(&mut told, 11, &[actor(1)], &[]);
        hear(&mut told, 13, &[], &[Departure { slot: 2, tick: 13 }]);
        hear(&mut told, 12, &[actor(2)], &[]);
        assert_eq!(told.unresolved(), 0, "words under a watermark an update or a departure raised");
    }

    #[test]
    fn the_footprint_is_the_whole_layout_and_a_smaller_block_is_refused() {
        let footprint = Told::footprint(SLOTS);
        let slots = SLOTS * (size_of::<Slot>() + size_of::<ToldActor>() + size_of::<bool>());
        assert!(
            footprint >= slots && footprint.is_multiple_of(BLOCK_ALIGNMENT),
            "{footprint} B hold {slots} B of slots"
        );
        let mut exact = OwnedBlock::new(footprint);
        let arena = exact.arena();
        Told::new(&arena, SLOTS).expect("the footprint is what the layout takes");
        assert_eq!(arena.used(), footprint);
        let mut short = OwnedBlock::new(footprint - BLOCK_ALIGNMENT);
        assert!(Told::new(&short.arena(), SLOTS).is_err(), "a block short of the footprint is refused");
    }

    #[test]
    fn the_set_is_sized_by_the_slots_the_server_announced_and_not_the_most_it_may_declare() {
        let (small, most) = (Told::footprint(64), Told::footprint(SLOTS));
        assert!(small * 2 < most, "a server of 64 slots takes {small} B, the most it may declare {most} B");
        let mut block = OwnedBlock::new(Told::footprint(64));
        let mut told = Told::new(&block.arena(), 64).expect("the footprint of 64 slots");
        told.begin_session(30, 0, 48);
        hear(&mut told, 1, &[actor(63)], &[]);
        assert_eq!(ages(&told), vec![(63, 0)], "the last of its slots is told");
    }

    #[test]
    #[should_panic(expected = "is past the 64 slots")]
    fn a_slot_past_the_announced_slots_fails_loudly() {
        let mut block = OwnedBlock::new(Told::footprint(64));
        let mut told = Told::new(&block.arena(), 64).expect("the footprint of 64 slots");
        told.begin_session(30, 0, 48);
        hear(&mut told, 1, &[actor(64)], &[]);
    }

    #[test]
    fn a_word_past_the_horizon_of_the_one_held_retires_the_actor_before_the_two_are_compared() {
        let mut block = block();
        let mut told = session(&block.arena());
        let retired = |told: &mut Told| {
            let mut slots = Vec::new();
            told.drain_retired(|slot| slots.push(slot));
            slots
        };
        hear(&mut told, 1, &[actor(7), actor(8)], &[]);
        hear(&mut told, 49, &[actor(7)], &[]);
        assert_eq!(retired(&mut told), Vec::<u16>::new(), "49 - 1 = 48 is within the horizon: the same actor");
        hear(&mut told, 98, &[actor(8)], &[]);
        assert_eq!(retired(&mut told), vec![7, 8], "98 - 1 > 48 for slot 8, and slot 7, silent since 49, expired");
        assert_eq!(retired(&mut told), Vec::<u16>::new(), "each is handed over once");
        assert_eq!(ages(&told), vec![(8, 0)]);
        assert_eq!(told.pops(), 1, "slot 8 was told again past its horizon; slot 7 has not come back");
    }

    #[test]
    fn an_expiry_and_a_departure_each_retire_the_actor_they_take_though_a_word_fills_the_slot_at_once() {
        let mut block = block();
        let mut told = session(&block.arena());
        let retired = |told: &mut Told| {
            let mut slots = Vec::new();
            told.drain_retired(|slot| slots.push(slot));
            slots
        };
        hear(&mut told, 1, &[actor(3), actor(4)], &[]);
        hear(&mut told, 40, &[actor(4)], &[Departure { slot: 3, tick: 39 }]);
        assert_eq!(retired(&mut told), vec![3], "the departure is of a held word");
        hear(&mut told, 41, &[actor(3)], &[]);
        assert_eq!(retired(&mut told), Vec::<u16>::new());
        hear(&mut told, 42, &[actor(4)], &[Departure { slot: 3, tick: 42 }]);
        hear(&mut told, 43, &[actor(3)], &[]);
        assert_eq!(retired(&mut told), vec![3], "a departure of the held word, then a word of the slot");
        assert_eq!(told.pops(), 0, "a departure is not a pop");
    }

    #[test]
    fn a_session_in_a_block_allocates_nothing_and_leaves_no_net_heap() {
        use mork_test_support::{thread_allocations, thread_live_bytes};

        let mut block = block();
        let (allocations, live) = (thread_allocations(), thread_live_bytes());
        {
            let arena = block.arena();
            let mut told = session(&arena);
            assert_eq!(
                (thread_allocations(), thread_live_bytes()),
                (allocations, live),
                "laying the set and beginning a session take nothing of the heap"
            );
            // The most records a part holds, departures, the highest slot, and a second session.
            let crowd: Vec<_> = (0..254).chain([HIGHEST]).map(actor).collect();
            let gone: Vec<_> = (0..254).map(|slot| Departure { slot, tick: 1 }).collect();
            let (made, kept) = (thread_allocations(), thread_live_bytes());
            hear(&mut told, 1, &crowd, &[]);
            hear(&mut told, 2, &[], &gone);
            hear(&mut told, 3, &[], &[Departure { slot: HIGHEST, tick: 2 }]);
            for tick in 4..100 {
                hear_part(&mut told, tick, Part { index: 0, last: 1 }, Some(ToldFlags::default()), &[], &[]);
                let _ = told.complete();
            }
            told.begin_session(30, 0, 48);
            hear(&mut told, 4, &crowd, &[]);
            assert_eq!(thread_allocations(), made, "no tick allocates, whatever it brings");
            assert_eq!(thread_live_bytes(), kept, "and none grows the heap");
            assert_eq!(ages(&told).len(), 255);
            drop((crowd, gone));
        }
        assert_eq!(thread_live_bytes(), live, "the set's end leaves nothing of the heap behind");
    }

    #[test]
    fn the_highest_slot_a_server_may_declare_is_told() {
        let mut block = block();
        let mut told = session(&block.arena());
        hear(&mut told, 1, &[actor(HIGHEST)], &[]);
        assert_eq!(ages(&told), vec![(HIGHEST, 0)]);
        hear(&mut told, 2, &[], &[Departure { slot: HIGHEST, tick: 2 }]);
        assert_eq!(ages(&told), vec![]);
    }

    #[test]
    #[should_panic(expected = "is past the")]
    fn an_actor_past_the_servers_slots_fails_loudly_instead_of_vanishing() {
        let mut block = block();
        let mut told = session(&block.arena());
        hear(&mut told, 1, &[actor(HIGHEST + 1)], &[]);
    }

    #[test]
    #[should_panic(expected = "is past the")]
    fn a_departure_past_the_servers_slots_fails_loudly() {
        let mut block = block();
        let mut told = session(&block.arena());
        hear(&mut told, 1, &[], &[Departure { slot: HIGHEST + 1, tick: 1 }]);
    }
}
