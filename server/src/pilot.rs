//! What a player's inputs come to at a tick boundary (D-NQZOY45L24TQMRQ7). An input is stamped
//! with the tick it was made for; the sim applies it when that tick begins, or at the next tick it
//! begins if the stamp has passed, and refuses one stamped further ahead than the content lets
//! it. Inputs apply in the order they were made, so a late one holds the ones after it back, and
//! the latest applied stays the player's intent until another replaces it.

use mork_core::movement::MoveInput;

use crate::lane::Move;

/// How the sim applies one player's inputs, and what it tells the player of them.
pub(crate) struct Pilot {
    /// Inputs taken and not yet applied, in the order they were made; the first `len`.
    waiting: Box<[Move]>,
    len: usize,
    intent: MoveInput,
    /// Ticks since an input was applied.
    quiet_ticks: u32,
    /// The highest sequence number seen, applied, waiting or refused.
    newest_seq: u32,
    applied_seq: u32,
    applied_tick: u64,
    refused_seq: u32,
}

/// What became of an input that reached the sim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Received {
    Waiting,
    Refused,
    /// Not newer than one already seen.
    Repeat,
}

/// What a tick's boundary made of a player's inputs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Applied {
    /// What the player holds this tick.
    pub(crate) intent: MoveInput,
    /// How many of the inputs applied now were made for an earlier tick.
    pub(crate) late: usize,
}

/// What a player is told of its inputs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Acknowledgement {
    pub(crate) applied_seq: u32,
    pub(crate) applied_tick: u64,
    pub(crate) refused_seq: u32,
}

impl Pilot {
    /// A pilot that holds at most `room` inputs waiting.
    pub(crate) fn new(room: usize) -> Self {
        Self {
            waiting: vec![Move::default(); room].into_boxed_slice(),
            len: 0,
            intent: MoveInput::default(),
            quiet_ticks: 0,
            newest_seq: 0,
            applied_seq: 0,
            applied_tick: 0,
            refused_seq: 0,
        }
    }

    pub(crate) const fn bytes(room: usize) -> usize {
        room * size_of::<Move>()
    }

    /// Forgets the player, for the next one to sit here.
    pub(crate) fn reset(&mut self) {
        self.len = 0;
        self.intent = MoveInput::default();
        self.quiet_ticks = 0;
        self.newest_seq = 0;
        self.applied_seq = 0;
        self.applied_tick = 0;
        self.refused_seq = 0;
    }

    /// Takes an input that reached the sim as tick `now` begins. One too far ahead, or that finds no
    /// room, is refused and its number told; one that is not newer than what was seen is a
    /// repeat, which the ordered stream does not make, and is dropped.
    pub(crate) fn receive(&mut self, input: Move, now: u64, lead_ticks: u32) -> Received {
        if input.seq <= self.newest_seq {
            return Received::Repeat;
        }
        self.newest_seq = input.seq;
        let too_far = input.tick > now.saturating_add(u64::from(lead_ticks));
        // Overdue inputs all apply at the next boundary and the newest wins, so a burst of them, from
        // a client that stalled or an actor that waits for its chunks, takes one place.
        if input.tick <= now && self.len > 0 && self.waiting[self.len - 1].tick <= now {
            self.waiting[self.len - 1] = input;
            return Received::Waiting;
        }
        match self.waiting.get_mut(self.len) {
            Some(place) if !too_far => {
                *place = input;
                self.len += 1;
                Received::Waiting
            }
            _ => {
                self.refused_seq = input.seq;
                Received::Refused
            }
        }
    }

    /// Applies the inputs whose tick has come, in order, and returns the intent the player
    /// holds this tick. An intent that goes `stale_after` ticks without a new input stops
    /// moving the player, so that a client that fell silent does not walk on forever.
    pub(crate) fn apply_due(&mut self, tick: u64, stale_after: u32) -> Applied {
        let due = self.waiting[..self.len].iter().take_while(|input| input.tick <= tick).count();
        let late = self.waiting[..due].iter().filter(|input| input.tick < tick).count();
        if let Some(last) = due.checked_sub(1).map(|last| self.waiting[last]) {
            self.intent = last.input;
            (self.applied_seq, self.applied_tick) = (last.seq, tick);
            self.quiet_ticks = 0;
            self.waiting.copy_within(due..self.len, 0);
            self.len -= due;
        } else {
            self.quiet_ticks = self.quiet_ticks.saturating_add(1);
            if self.quiet_ticks > stale_after {
                self.intent = MoveInput { yaw: self.intent.yaw, ..MoveInput::default() };
            }
        }
        Applied { intent: self.intent, late }
    }

    /// Waits out a tick without applying: the inputs whose tick has come fold into the newest of
    /// them, which is all that applying them together would leave, so that a player held for as
    /// long as its chunks take never fills its queue with inputs that were in time.
    pub(crate) fn hold(&mut self, tick: u64) {
        let due = self.waiting[..self.len].iter().take_while(|input| input.tick <= tick).count();
        if due > 1 {
            self.waiting.copy_within(due - 1..self.len, 0);
            self.len -= due - 1;
        }
    }

    pub(crate) fn acknowledgement(&self) -> Acknowledgement {
        Acknowledgement {
            applied_seq: self.applied_seq,
            applied_tick: self.applied_tick,
            refused_seq: self.refused_seq,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEAD: u32 = 4;

    fn forward(seq: u32, tick: u64) -> Move {
        Move { seq, tick, input: MoveInput { forward: 127, ..MoveInput::default() } }
    }

    fn intent(pilot: &mut Pilot, tick: u64) -> MoveInput {
        pilot.apply_due(tick, LEAD).intent
    }

    #[test]
    fn an_input_applies_when_its_tick_begins_and_not_before() {
        let mut pilot = Pilot::new(8);
        assert_eq!(pilot.receive(forward(1, 12), 10, LEAD), Received::Waiting);
        assert_eq!(intent(&mut pilot, 11), MoveInput::default());
        assert_eq!(intent(&mut pilot, 12).forward, 127);
        assert_eq!(pilot.acknowledgement(), Acknowledgement { applied_seq: 1, applied_tick: 12, refused_seq: 0 });
    }

    #[test]
    fn a_late_input_applies_at_the_next_boundary_and_says_which() {
        let mut pilot = Pilot::new(8);
        pilot.receive(forward(1, 7), 10, LEAD);
        let applied = pilot.apply_due(10, LEAD);
        assert_eq!((applied.intent.forward, applied.late), (127, 1));
        assert_eq!(pilot.acknowledgement().applied_tick, 10, "the tick it took, not the one it was made for");
    }

    #[test]
    fn an_input_past_the_lead_is_refused_and_one_at_the_edge_is_not() {
        let mut pilot = Pilot::new(8);
        assert_eq!(pilot.receive(forward(1, 14), 10, LEAD), Received::Waiting);
        assert_eq!(pilot.receive(forward(2, 15), 10, LEAD), Received::Refused);
        assert_eq!(pilot.acknowledgement().refused_seq, 2);
        assert_eq!(intent(&mut pilot, 14).forward, 127, "the first waited its turn");
        assert_eq!(pilot.acknowledgement().applied_seq, 1);
    }

    #[test]
    fn inputs_apply_in_the_order_they_were_made_whatever_their_ticks() {
        let mut pilot = Pilot::new(8);
        pilot.receive(forward(1, 12), 10, LEAD);
        let back = Move { seq: 2, tick: 10, input: MoveInput { forward: -127, ..MoveInput::default() } };
        pilot.receive(back, 10, LEAD);
        assert_eq!(intent(&mut pilot, 10), MoveInput::default(), "the second waits for the first");
        assert_eq!(intent(&mut pilot, 12).forward, -127, "and then both apply, the later one standing");
        assert_eq!(pilot.acknowledgement().applied_seq, 2);
    }

    #[test]
    fn the_intent_stands_until_replaced_and_goes_stale_when_nothing_comes() {
        let mut pilot = Pilot::new(8);
        let mut first = forward(1, 1);
        first.input.yaw = 9;
        pilot.receive(first, 1, LEAD);
        for tick in 1..=1 + u64::from(LEAD) {
            assert_eq!(intent(&mut pilot, tick).forward, 127, "held at tick {tick}");
        }
        let stale = intent(&mut pilot, 2 + u64::from(LEAD));
        assert_eq!((stale.forward, stale.yaw), (0, 9), "stopped, still facing the way it was");
    }

    #[test]
    fn a_burst_of_overdue_inputs_takes_one_place_and_the_newest_wins() {
        let mut pilot = Pilot::new(2);
        pilot.receive(forward(1, 9), 12, LEAD);
        for seq in 2..20 {
            assert_eq!(pilot.receive(forward(seq, 10), 12, LEAD), Received::Waiting);
        }
        assert_eq!(pilot.len, 1);
        assert_eq!(pilot.receive(forward(20, 13), 12, LEAD), Received::Waiting, "a later one still has room");
        intent(&mut pilot, 12);
        assert_eq!(pilot.acknowledgement().applied_seq, 19);
    }

    #[test]
    fn a_hold_never_refuses_a_client_that_stamps_within_the_lead() {
        // The client stamps the full lead, one input a tick, and its player waits far longer than the queue is deep.
        let mut pilot = Pilot::new((LEAD as usize + 1) * 2);
        for seq in 1..=200 {
            let tick = u64::from(seq);
            assert_eq!(pilot.receive(forward(seq, tick + u64::from(LEAD)), tick, LEAD), Received::Waiting);
            pilot.hold(tick);
            assert!(pilot.len <= LEAD as usize + 1, "tick {tick}: {} waiting", pilot.len);
        }
        assert_eq!(pilot.acknowledgement().refused_seq, 0);
        let applied = pilot.apply_due(201, LEAD);
        assert_eq!(applied.intent.forward, 127);
        assert_eq!(pilot.acknowledgement().applied_seq, 197, "the newest stamped for a tick that had come");
    }

    #[test]
    fn a_repeat_is_dropped_and_a_full_pilot_refuses() {
        let mut pilot = Pilot::new(2);
        pilot.receive(forward(1, 5), 5, LEAD);
        assert_eq!(pilot.receive(forward(1, 5), 5, LEAD), Received::Repeat);
        pilot.receive(forward(2, 6), 5, LEAD);
        assert_eq!(pilot.receive(forward(3, 7), 5, LEAD), Received::Refused);
        assert_eq!(pilot.acknowledgement().refused_seq, 3, "no room for the third");
        assert_eq!(pilot.len, 2, "the repeat took none");
    }
}
