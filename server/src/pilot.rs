//! What a player's inputs come to at a tick boundary (D-NQZOY45L24TQMRQ7). An input is stamped
//! with the tick it was made for; the sim applies it when that tick begins, or at the next tick it
//! begins if the stamp has passed, and refuses one stamped further ahead than the content lets
//! it. Inputs apply in the order they were made, so the ones after a late one wait for it, and
//! the latest applied stays the player's intent until another replaces it. An input may carry a
//! build, which happens once, when the input applies, and choices the player keeps until another
//! input chooses again, a hand and a movement mode: inputs that fold together keep the last of each
//! that any of them chose. A refused input's build and choices are dropped with it: the client
//! hears the refusal (`Acknowledgement::refused_seq`), and choosing again is the player's, as
//! building again is.

use mork_core::build::Build;
use mork_core::movement::{MorkMovementMode, MoveInput};
use mork_core::net::server::Input;

/// How the sim applies one player's inputs, and what it tells the player of them.
pub(crate) struct Pilot {
    /// Inputs taken and not yet applied, in the order they were made; the first `len`.
    waiting: Box<[Input]>,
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
    /// Waiting, and stamped for a tick that had begun when it came.
    Late,
    Refused,
    /// Not newer than one already seen.
    Repeat,
}

/// What a player does at one tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Due {
    pub(crate) intent: MoveInput,
    /// The kit slot the player takes into the hand, if it chose one.
    pub(crate) hand: Option<u8>,
    pub(crate) build: Option<Build>,
    /// The movement mode the player asks to move in, if it chose one; the sim grants it or not.
    pub(crate) mode: Option<MorkMovementMode>,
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
            waiting: vec![Input::default(); room].into_boxed_slice(),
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
        room * size_of::<Input>()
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
    pub(crate) fn receive(&mut self, input: Input, now: u64, lead_ticks: u32) -> Received {
        if input.seq <= self.newest_seq {
            return Received::Repeat;
        }
        self.newest_seq = input.seq;
        // Judged as it comes, not as it applies: a stall makes an input wait that was in time.
        let waiting = if input.tick < now { Received::Late } else { Received::Waiting };
        let too_far = input.tick > now.saturating_add(u64::from(lead_ticks));
        // Overdue inputs all apply at the next boundary and the newest wins, so a burst of them, from
        // a client that stalled or an actor that waits for its chunks, takes one place.
        // A build is not an intent that a newer one replaces: an input that carries one keeps its place.
        if input.tick <= now
            && let Some(last) = self.waiting[..self.len].last_mut()
            && last.tick <= now
            && last.build.is_none()
        {
            *last = folded(&[*last, input]);
            return waiting;
        }
        match self.waiting.get_mut(self.len) {
            Some(place) if !too_far => {
                *place = input;
                self.len += 1;
                waiting
            }
            // Its build and its choices go with it (the module's doc).
            _ => {
                self.refused_seq = input.seq;
                Received::Refused
            }
        }
    }

    /// How many of the waiting inputs are stamped for `tick` or before it.
    fn due(&self, tick: u64) -> usize {
        self.waiting[..self.len].iter().take_while(|input| input.tick <= tick).count()
    }

    /// Applies the inputs whose tick has come, in order, and returns what the player does this
    /// tick. An intent that goes `stale_after` ticks without a new input stops moving the player,
    /// so that a client that fell silent does not walk on forever; it keeps its facing and its
    /// pitch. A player builds once a tick, so that a tick's work is bounded whatever a client
    /// sends: the inputs behind one that builds wait for the next.
    pub(crate) fn apply_due(&mut self, tick: u64, stale_after: u32) -> Due {
        let due = self.due(tick);
        let taken = self.waiting[..due].iter().position(|input| input.build.is_some()).map_or(due, |at| at + 1);
        let (mut hand, mut build, mut mode) = (None, None, None);
        if taken > 0 {
            let last = folded(&self.waiting[..taken]);
            (self.intent, hand, build, mode) = (last.input, last.hand, last.build, last.mode);
            (self.applied_seq, self.applied_tick) = (last.seq, tick);
            self.quiet_ticks = 0;
            self.waiting.copy_within(taken..self.len, 0);
            self.len -= taken;
        } else {
            self.quiet_ticks = self.quiet_ticks.saturating_add(1);
            if self.quiet_ticks > stale_after {
                self.intent = MoveInput { yaw: self.intent.yaw, pitch: self.intent.pitch, ..MoveInput::default() };
            }
        }
        Due { intent: self.intent, hand, build, mode }
    }

    /// Waits out a tick without applying: the inputs whose tick has come fold into the newest of
    /// them, which is all that applying them together would leave, so that a player stalled for as
    /// long as its chunks take never fills its queue with inputs that were in time. A player that
    /// is stalled builds nothing, as the sim cannot see what it would build on; returns how many
    /// builds that drops. The choices it made wait with the newest input.
    pub(crate) fn stall(&mut self, tick: u64) -> usize {
        let due = self.due(tick);
        let mut dropped = 0;
        for input in &mut self.waiting[..due] {
            dropped += usize::from(input.build.take().is_some());
        }
        if due > 1 {
            self.waiting[due - 1] = folded(&self.waiting[..due]);
            self.waiting.copy_within(due - 1..self.len, 0);
            self.len -= due - 1;
        }
        dropped
    }

    pub(crate) fn acknowledgement(&self) -> Acknowledgement {
        Acknowledgement {
            applied_seq: self.applied_seq,
            applied_tick: self.applied_tick,
            refused_seq: self.refused_seq,
        }
    }
}

/// What inputs applied in order come to: the last of them, with the last hand and the last mode any
/// of them chose. A build is the last input's alone, as no input with a build is folded behind
/// another.
fn folded(inputs: &[Input]) -> Input {
    let last = *inputs.last().expect("inputs to fold");
    let hand = inputs.iter().rev().find_map(|input| input.hand);
    let mode = inputs.iter().rev().find_map(|input| input.mode);
    Input { hand, mode, ..last }
}

#[cfg(test)]
mod tests {
    use mork_core::build::Look;
    use mork_core::world::VoxelPos;

    use super::*;

    const LEAD: u32 = 4;

    fn forward(seq: u32, tick: u64) -> Input {
        let input = MoveInput { forward: 127, ..MoveInput::default() };
        Input { seq, tick, input, hand: None, build: None, mode: None }
    }

    fn flying(seq: u32, tick: u64, mode: MorkMovementMode) -> Input {
        Input { mode: Some(mode), ..forward(seq, tick) }
    }

    fn choosing(seq: u32, tick: u64, slot: u8) -> Input {
        Input { hand: Some(slot), ..forward(seq, tick) }
    }

    /// An input that breaks the voxel `seq` along x, so that each names its own.
    fn breaking(seq: u32, tick: u64) -> Input {
        Input { build: Some(build(seq)), ..forward(seq, tick) }
    }

    fn build(seq: u32) -> Build {
        let look = Look::new([0, -1, 0]).expect("a look");
        Build::Break { at: VoxelPos::new(i32::try_from(seq).expect("few"), 0, 0), look }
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
        assert_eq!(pilot.receive(forward(1, 7), 10, LEAD), Received::Late);
        assert_eq!(pilot.receive(forward(2, 10), 10, LEAD), Received::Waiting, "one for this tick is in time");
        assert_eq!(intent(&mut pilot, 10).forward, 127);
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
        let back = Input { input: MoveInput { forward: -127, ..MoveInput::default() }, ..forward(2, 10) };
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
        first.input.pitch = -7;
        pilot.receive(first, 1, LEAD);
        for tick in 1..=1 + u64::from(LEAD) {
            assert_eq!(intent(&mut pilot, tick).forward, 127, "stands at tick {tick}");
        }
        let stale = intent(&mut pilot, 2 + u64::from(LEAD));
        assert_eq!(
            (stale.forward, stale.yaw, stale.pitch),
            (0, 9, -7),
            "stopped, still facing and looking the way it was"
        );
    }

    #[test]
    fn a_burst_of_overdue_inputs_takes_one_place_and_the_newest_wins() {
        let mut pilot = Pilot::new(2);
        pilot.receive(forward(1, 9), 12, LEAD);
        for seq in 2..20 {
            assert_eq!(pilot.receive(forward(seq, 10), 12, LEAD), Received::Late);
        }
        assert_eq!(pilot.len, 1);
        assert_eq!(pilot.receive(forward(20, 13), 12, LEAD), Received::Waiting, "a later one still has room");
        intent(&mut pilot, 12);
        assert_eq!(pilot.acknowledgement().applied_seq, 19);
    }

    #[test]
    fn a_stall_never_refuses_a_client_that_stamps_within_the_lead() {
        // The client stamps the full lead, one input a tick, and its player waits far longer than the queue is deep.
        let mut pilot = Pilot::new(LEAD as usize + 2);
        for seq in 1..=200 {
            let tick = u64::from(seq);
            assert_eq!(pilot.receive(forward(seq, tick + u64::from(LEAD)), tick, LEAD), Received::Waiting);
            pilot.stall(tick);
            assert!(pilot.len <= LEAD as usize + 1, "tick {tick}: {} waiting", pilot.len);
        }
        assert_eq!(pilot.acknowledgement().refused_seq, 0);
        assert_eq!(intent(&mut pilot, 201).forward, 127);
        assert_eq!(pilot.acknowledgement().applied_seq, 197, "the newest stamped for a tick that had come");
    }

    #[test]
    fn a_build_happens_once_at_the_tick_its_input_applies() {
        let mut pilot = Pilot::new(8);
        pilot.receive(breaking(1, 12), 10, LEAD);
        assert_eq!(pilot.apply_due(11, LEAD).build, None);
        assert_eq!(pilot.apply_due(12, LEAD).build, Some(build(1)));
        let after = pilot.apply_due(13, LEAD);
        assert_eq!((after.intent.forward, after.build), (127, None), "the intent stands and the build does not");
    }

    #[test]
    fn a_player_builds_once_a_tick_and_no_overdue_build_is_folded_away() {
        let mut pilot = Pilot::new(8);
        // A burst that came late: the walking inputs fold into the newest, the building ones keep their places.
        for input in [forward(1, 9), forward(2, 9), breaking(3, 9), breaking(4, 9), forward(5, 9), forward(6, 9)] {
            assert_eq!(pilot.receive(input, 12, LEAD), Received::Late);
        }
        assert_eq!(pilot.len, 3, "one walk folded into the first build, the second build, and the walks after it");
        assert_eq!(pilot.apply_due(12, LEAD).build, Some(build(3)));
        assert_eq!(pilot.acknowledgement().applied_seq, 3, "the inputs behind the build wait");
        assert_eq!(pilot.apply_due(13, LEAD).build, Some(build(4)));
        assert_eq!(pilot.apply_due(14, LEAD).build, None);
        assert_eq!(pilot.acknowledgement(), Acknowledgement { applied_seq: 6, applied_tick: 14, refused_seq: 0 });
    }

    #[test]
    fn a_hand_is_chosen_once_at_the_tick_its_input_applies() {
        let mut pilot = Pilot::new(8);
        pilot.receive(choosing(1, 12, 2), 10, LEAD);
        assert_eq!(pilot.apply_due(11, LEAD).hand, None);
        assert_eq!(pilot.apply_due(12, LEAD).hand, Some(2));
        assert_eq!(pilot.apply_due(13, LEAD).hand, None, "the hand is the sim's to keep, not chosen again");
    }

    #[test]
    fn a_refused_input_chooses_no_hand_as_it_makes_no_build() {
        let mut pilot = Pilot::new(1);
        pilot.receive(forward(1, 11), 10, LEAD);
        assert_eq!(pilot.receive(choosing(2, 11, 2), 10, LEAD), Received::Refused, "no room");
        assert_eq!(pilot.receive(choosing(3, 10 + u64::from(LEAD) + 1, 1), 10, LEAD), Received::Refused, "too far");
        assert_eq!(pilot.acknowledgement().refused_seq, 3);
        assert_eq!(pilot.apply_due(11, LEAD).hand, None);
        assert_eq!(pilot.apply_due(12, LEAD).hand, None, "the refused choices are not kept for later");
    }

    #[test]
    fn inputs_that_fold_or_apply_together_keep_the_last_hand_any_of_them_chose() {
        let mut pilot = Pilot::new(8);
        // Overdue inputs fold as they come: a later one that chooses nothing keeps the earlier choice.
        for input in [choosing(1, 9, 0), choosing(2, 9, 1), forward(3, 9)] {
            pilot.receive(input, 12, LEAD);
        }
        assert_eq!(pilot.len, 1);
        assert_eq!(pilot.apply_due(12, LEAD).hand, Some(1));
        // Inputs in time apply together when their tick comes.
        for input in [choosing(4, 13, 2), choosing(5, 14, 0), forward(6, 14)] {
            pilot.receive(input, 12, LEAD);
        }
        assert_eq!(pilot.apply_due(14, LEAD).hand, Some(0));
        // A stalled player's choice waits with the newest input whose tick has come.
        for input in [choosing(7, 15, 2), forward(8, 15), forward(9, 16)] {
            pilot.receive(input, 14, LEAD);
        }
        assert_eq!(pilot.len, 3);
        pilot.stall(15);
        assert_eq!(pilot.len, 2);
        assert_eq!(pilot.apply_due(15, LEAD).hand, Some(2));
    }

    #[test]
    fn a_mode_is_chosen_once_and_inputs_that_fold_keep_the_last_any_of_them_chose() {
        let (walk, fly) = (MorkMovementMode::Walk, MorkMovementMode::Fly);
        let mut pilot = Pilot::new(8);
        pilot.receive(flying(1, 12, fly), 10, LEAD);
        assert_eq!(pilot.apply_due(11, LEAD).mode, None);
        assert_eq!(pilot.apply_due(12, LEAD).mode, Some(fly));
        assert_eq!(pilot.apply_due(13, LEAD).mode, None, "the mode is the sim's to keep, not asked for again");
        for input in [flying(2, 9, walk), flying(3, 9, fly), choosing(4, 9, 1), forward(5, 9)] {
            pilot.receive(input, 14, LEAD);
        }
        let due = pilot.apply_due(14, LEAD);
        assert_eq!((due.mode, due.hand), (Some(fly), Some(1)), "each choice the last made of it");
        for input in [flying(6, 15, walk), forward(7, 15), forward(8, 16)] {
            pilot.receive(input, 14, LEAD);
        }
        pilot.stall(15);
        assert_eq!(pilot.apply_due(15, LEAD).mode, Some(walk), "a stalled player's choice waits with the newest input");
    }

    #[test]
    fn builds_past_the_room_are_refused() {
        let mut pilot = Pilot::new(2);
        assert_eq!(pilot.receive(breaking(1, 5), 5, LEAD), Received::Waiting);
        assert_eq!(pilot.receive(breaking(2, 5), 5, LEAD), Received::Waiting);
        assert_eq!(pilot.receive(breaking(3, 5), 5, LEAD), Received::Refused);
        assert_eq!(pilot.acknowledgement().refused_seq, 3);
    }

    #[test]
    fn a_stalled_player_builds_nothing() {
        let mut pilot = Pilot::new(8);
        pilot.receive(breaking(1, 5), 5, LEAD);
        pilot.receive(breaking(2, 5), 5, LEAD);
        pilot.receive(breaking(3, 7), 5, LEAD);
        assert_eq!(pilot.stall(5), 2, "the two whose tick had come");
        assert_eq!(pilot.len, 2, "folded as inputs that only walk are");
        assert_eq!(pilot.stall(6), 0);
        assert_eq!(pilot.apply_due(7, LEAD).build, Some(build(3)), "one whose tick comes after the stall is kept");
        assert_eq!(pilot.acknowledgement().applied_seq, 3);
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
