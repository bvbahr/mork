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
//!
//! An input is made for one placement of the player's actor, a count the pilot advances whenever the
//! server puts the actor somewhere or faces it (`Pilot::relocate`). The placement drops what was
//! waiting and what was held, faces the pilot as the actor now does and forgets what it told of
//! inputs applied, and from then on an input made for an earlier placement is dropped whole, still
//! counted in the session's sequence, as it was made before its player could see the move.
//!
//! Each seat also holds a fixed ring of its recent build outcomes — judged builds, due builds
//! dropped by a stall, and builds refused on receipt — repeated on `Builds` datagrams over a fixed
//! window of ticks. The ring survives `Pilot::relocate` (and `Pilot::restart`) and is cleared on
//! `Pilot::reset`.

use mork_core::build::Build;
use mork_core::held::{Held, applied_at};
use mork_core::movement::{Action, MorkMovementMode, MoveInput};
use mork_core::net::server::Input;
use mork_core::protocol::{BUILD_OUTCOME_REPEATS, BUILD_OUTCOME_RING, BuildOutcome, HeldIntent};

/// One entry in a seat's outcome ring, stamped with the server tick it was made on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RecordedOutcome {
    tick: u64,
    outcome: BuildOutcome,
}

const EMPTY_OUTCOME: RecordedOutcome = RecordedOutcome { tick: 0, outcome: BuildOutcome::Unstored { seq: 1 } };

/// Fixed-capacity per-seat ring of recent build outcomes (`2 * BUILD_OUTCOME_REPEATS`). Entries
/// ride their tick's `Builds` datagram and the next `R - 1` ticks'; overflow evicts the oldest.
struct OutcomeRing {
    entries: [RecordedOutcome; BUILD_OUTCOME_RING],
    head: usize,
    len: usize,
}

impl OutcomeRing {
    const fn new() -> Self {
        Self { entries: [EMPTY_OUTCOME; BUILD_OUTCOME_RING], head: 0, len: 0 }
    }

    fn clear(&mut self) {
        self.head = 0;
        self.len = 0;
    }

    fn prune(&mut self, tick: u64) {
        while self.len > 0 && tick.saturating_sub(self.entries[self.head].tick) >= u64::from(BUILD_OUTCOME_REPEATS) {
            self.head = (self.head + 1) % BUILD_OUTCOME_RING;
            self.len -= 1;
        }
    }

    fn push(&mut self, tick: u64, outcome: BuildOutcome) {
        self.prune(tick);
        if self.len < BUILD_OUTCOME_RING {
            let at = (self.head + self.len) % BUILD_OUTCOME_RING;
            self.entries[at] = RecordedOutcome { tick, outcome };
            self.len += 1;
        } else {
            self.entries[self.head] = RecordedOutcome { tick, outcome };
            self.head = (self.head + 1) % BUILD_OUTCOME_RING;
        }
    }

    fn last_mut(&mut self) -> Option<&mut RecordedOutcome> {
        if self.len == 0 {
            None
        } else {
            let at = (self.head + self.len - 1) % BUILD_OUTCOME_RING;
            Some(&mut self.entries[at])
        }
    }

    fn active(&mut self, tick: u64, out: &mut [BuildOutcome; BUILD_OUTCOME_RING]) -> usize {
        self.prune(tick);
        for (at, slot) in out.iter_mut().take(self.len).enumerate() {
            *slot = self.entries[(self.head + at) % BUILD_OUTCOME_RING].outcome;
        }
        self.len
    }
}

/// How the sim applies one player's inputs, and what it tells the player of them.
pub(crate) struct Pilot {
    /// Inputs taken and not yet applied, in the order they were made; the first `len`.
    waiting: Box<[Input]>,
    len: usize,
    /// What the player does while no input applies, and for how long.
    held: Held,
    /// The movement mode the player last asked for and the server admitted: a wish, which the actor
    /// may not yet be moving in (a mode left inside blocks waits for a clear box,
    /// `movement::stepping_mode`), and so not something the snapshot tells.
    asked: MorkMovementMode,
    /// Which placement of the player's actor inputs are made for.
    placement: u32,
    /// The highest sequence number seen, applied, waiting or refused.
    newest_seq: u32,
    applied_seq: u32,
    applied_tick: u64,
    refused_seq: u32,
    /// The newest input of any stall's due prefix in this placement: every input at or below it that is not applied
    /// lost its build and its action to the stall.
    stalled_seq: u32,
    /// Whether what bears the player's actor may have gone without the actor being judged: its step waited, or a
    /// removal left it for its next step. Unlike `stalled_seq`, it is raised where no input is due too.
    unjudged: bool,
    /// The seat's recent build outcomes; survives `restart`, cleared by `reset`.
    outcomes: OutcomeRing,
    /// Whether a refused build this tick may extend the newest `Refused` span in `outcomes`.
    refusal_open: bool,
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
    /// Made for an earlier placement of the player's actor, or for one it has not had.
    Superseded,
}

/// The session's placements are used up: the next would reuse a number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Exhausted;

/// What a player does at one tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Due {
    pub(crate) intent: MoveInput,
    /// The kit slot the player takes into the hand, if it chose one.
    pub(crate) hand: Option<u8>,
    pub(crate) build: Option<(u32, Build)>,
    /// The movement mode the player asks to move in, if it chose one; the sim grants it or not.
    pub(crate) mode: Option<MorkMovementMode>,
}

/// What a stalled tick took from the inputs due: the builds and the ladder actions it dropped.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Stalled {
    pub(crate) builds: usize,
    pub(crate) actions: usize,
}

/// What a player is told of its inputs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Acknowledgement {
    pub(crate) applied_seq: u32,
    pub(crate) applied_tick: u64,
    pub(crate) refused_seq: u32,
    pub(crate) stalled_seq: u32,
}

impl Pilot {
    /// A pilot that holds at most `room` inputs waiting.
    pub(crate) fn new(room: usize) -> Self {
        Self {
            waiting: vec![Input::default(); room].into_boxed_slice(),
            len: 0,
            held: Held::facing(0, 0),
            asked: MorkMovementMode::default(),
            placement: 0,
            newest_seq: 0,
            applied_seq: 0,
            applied_tick: 0,
            refused_seq: 0,
            stalled_seq: 0,
            unjudged: false,
            outcomes: OutcomeRing::new(),
            refusal_open: false,
        }
    }

    pub(crate) const fn bytes(room: usize) -> usize {
        room * size_of::<Input>()
    }

    /// Forgets the player, for the next one to sit here.
    pub(crate) fn reset(&mut self) {
        self.restart(0, 0, MorkMovementMode::default());
        self.placement = 0;
        self.newest_seq = 0;
        self.outcomes.clear();
    }

    /// Seats a player whose actor enters the world facing as given and moving in `mode`, so that the
    /// first step before any input keeps the facing a character was left with.
    pub(crate) fn seat(&mut self, yaw: u16, pitch: i16, mode: MorkMovementMode) {
        self.restart(yaw, pitch, mode);
    }

    /// Moves the player's actor to a new placement, facing as given and moving in `mode`: the one
    /// transition that a seating and every later placing or facing by the server go through. A number is
    /// never reused in a session, so that at the last the pilot is left as it was and the caller ends the
    /// session.
    // The first producer is the server's own respawn or teleport; until it exists, only a test places a player.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn relocate(&mut self, yaw: u16, pitch: i16, mode: MorkMovementMode) -> Result<(), Exhausted> {
        self.placement = self.placement.checked_add(1).ok_or(Exhausted)?;
        self.restart(yaw, pitch, mode);
        Ok(())
    }

    /// Drops what waits, holds the keys neutral at the facing given, asks for the mode the actor was
    /// placed in, so that no placement puts a player back in a mode it was taken out of, and forgets what
    /// was told of inputs, keeping the session's sequence high-water so that no input is taken twice and
    /// the seat's recent build outcomes so builds judged before the relocation still reach the client.
    fn restart(&mut self, yaw: u16, pitch: i16, mode: MorkMovementMode) {
        self.len = 0;
        self.held = Held::facing(yaw, pitch);
        self.asked = mode;
        self.applied_seq = 0;
        self.applied_tick = 0;
        self.refused_seq = 0;
        self.stalled_seq = 0;
        self.unjudged = false;
        self.refusal_open = false;
    }

    /// Takes `mode`, which the server admitted, as the one the player asks to move in.
    pub(crate) fn ask(&mut self, mode: MorkMovementMode) {
        self.asked = mode;
    }

    /// The movement mode the player asks to move in.
    pub(crate) fn asked(&self) -> MorkMovementMode {
        self.asked
    }

    /// Records a build outcome made on `tick`, closing any open refusal span from receipt.
    pub(crate) fn record_outcome(&mut self, tick: u64, outcome: BuildOutcome) {
        self.refusal_open = false;
        self.outcomes.push(tick, outcome);
    }

    /// Writes this seat's outcomes still active on `tick` (made within `BUILD_OUTCOME_REPEATS`
    /// ticks) into `out` in order, pruning older ones, and returns how many.
    pub(crate) fn outcomes_for(&mut self, tick: u64, out: &mut [BuildOutcome; BUILD_OUTCOME_RING]) -> usize {
        self.outcomes.active(tick, out)
    }

    /// Records a build refused on receipt at `tick`, extending this tick's open refused span when
    /// no input was accepted since the previous refusal.
    fn record_refused_build(&mut self, tick: u64, seq: u32) {
        if self.refusal_open
            && let Some(RecordedOutcome { tick: at, outcome: BuildOutcome::Refused { last, .. } }) =
                self.outcomes.last_mut()
            && *at == tick
        {
            *last = seq;
            return;
        }
        self.outcomes.push(tick, BuildOutcome::Refused { first: seq, last: seq });
        self.refusal_open = true;
    }

    /// Which placement of the player's actor the pilot takes inputs for.
    pub(crate) fn placement(&self) -> u32 {
        self.placement
    }

    /// Moves the placement directly for tests of placement exhaustion.
    #[cfg(test)]
    pub(crate) fn set_placement(&mut self, placement: u32) {
        self.placement = placement;
    }

    /// Takes an input that reached the sim as tick `now` begins. One too far ahead, or that finds no
    /// room, is refused and its number told; one that is not newer than what was seen is a
    /// repeat, which the ordered stream does not make, and is dropped, as is one made for another
    /// placement, whose number still counts.
    pub(crate) fn receive(&mut self, input: Input, now: u64, lead_ticks: u32) -> Received {
        if input.seq <= self.newest_seq {
            return Received::Repeat;
        }
        self.newest_seq = input.seq;
        if input.placement != self.placement {
            return Received::Superseded;
        }
        // Judged as it comes, not as it applies: a stall makes an input wait that was in time.
        let waiting = if input.tick < now { Received::Late } else { Received::Waiting };
        let too_far = input.tick > now.saturating_add(u64::from(lead_ticks));
        // Overdue inputs all apply at the next boundary and the newest wins, so a burst of them, from
        // a client that stalled or an actor that waits for its chunks, takes one place.
        // A build or a ladder action is not an intent that a newer one replaces: an input that carries one keeps
        // its place.
        if input.tick <= now
            && let Some(last) = self.waiting[..self.len].last_mut()
            && last.tick <= now
            && !last.keeps_place()
        {
            self.refusal_open = false;
            *last = folded(&[*last, input]);
            return waiting;
        }
        match self.waiting.get_mut(self.len) {
            Some(place) if !too_far => {
                self.refusal_open = false;
                *place = input;
                self.len += 1;
                waiting
            }
            // Its build and its choices go with it (the module's doc).
            _ => {
                self.refused_seq = input.seq;
                if input.build.is_some() {
                    self.record_refused_build(now, input.seq);
                }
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
        let taken = applied_at(self.waiting[..self.len].iter().map(|input| (input.tick, input.keeps_place())), tick);
        let (mut hand, mut build, mut mode) = (None, None, None);
        let intent = if taken > 0 {
            let last = folded(&self.waiting[..taken]);
            (hand, build, mode) = (last.hand, last.build.map(|build| (last.seq, build)), last.mode);
            let applied = self.held.apply(last.input);
            (self.applied_seq, self.applied_tick) = (last.seq, tick);
            self.waiting.copy_within(taken..self.len, 0);
            self.len -= taken;
            applied
        } else {
            self.held.go_quiet(stale_after);
            self.held.intent()
        };
        Due { intent, hand, build, mode }
    }

    /// Whether what `apply_due` would take at `tick` builds, asked before the tick is taken.
    pub(crate) fn build_due(&self, tick: u64) -> bool {
        let taken = applied_at(self.waiting[..self.len].iter().map(|input| (input.tick, input.keeps_place())), tick);
        self.waiting[..taken].iter().any(|input| input.build.is_some())
    }

    /// What the player does while no input applies, for a client that replays the step from here:
    /// as the last step left it.
    pub(crate) fn held(&self, stale_after: u32) -> HeldIntent {
        self.held.to_wire(stale_after)
    }

    /// Waits out a tick without applying: the inputs whose tick has come fold into the newest of
    /// them, which is all that applying them together would leave, so that a player stalled for as
    /// long as its chunks take never fills its queue with inputs that were in time. A player that
    /// is stalled builds nothing, as the sim cannot see what it would build on, and takes hold of or lets go of
    /// no ladder, as it cannot see the ladder; returns how many builds and actions that drops, and raises
    /// `stalled_seq` to the newest input it took, which a replay reads to drop the same of its own. The levels and
    /// the choices it made wait with the newest input.
    pub(crate) fn stall(&mut self, tick: u64) -> Stalled {
        self.leave_unjudged();
        let due = self.due(tick);
        if let Some(newest) = self.waiting[..due].last() {
            self.stalled_seq = self.stalled_seq.max(newest.seq);
        }
        let mut dropped = Stalled::default();
        let mut span: Option<(u32, u32)> = None;
        for input in &mut self.waiting[..due] {
            if input.input.action != Action::None {
                input.input.action = Action::None;
                dropped.actions += 1;
            }
            if input.build.take().is_some() {
                dropped.builds += 1;
                span = Some(match span {
                    None => (input.seq, input.seq),
                    Some((first, _)) => (first, input.seq),
                });
            }
        }
        if let Some((first, last)) = span {
            self.record_outcome(tick, BuildOutcome::Dropped { first, last });
        }
        if due > 1 {
            self.waiting[due - 1] = folded(&self.waiting[..due]);
            self.waiting.copy_within(due - 1..self.len, 0);
            self.len -= due - 1;
        }
        dropped
    }

    /// Has the actor's ground judged at the next step it takes.
    pub(crate) fn leave_unjudged(&mut self) {
        self.unjudged = true;
    }

    /// Whether the actor's ground is to be judged now, at a step it takes; asked once.
    pub(crate) fn take_unjudged(&mut self) -> bool {
        std::mem::take(&mut self.unjudged)
    }

    pub(crate) fn acknowledgement(&self) -> Acknowledgement {
        Acknowledgement {
            applied_seq: self.applied_seq,
            applied_tick: self.applied_tick,
            refused_seq: self.refused_seq,
            stalled_seq: self.stalled_seq,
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
    use mork_core::content::MAX_PREDICTED_BUILDS;
    use mork_core::protocol::ChunkVersions;
    use mork_core::world::VoxelPos;

    use super::*;
    use crate::sim::input_room;

    const LEAD: u32 = 4;

    fn forward(seq: u32, tick: u64) -> Input {
        let input = MoveInput { forward: 127, ..MoveInput::default() };
        Input { seq, placement: 0, tick, input, hand: None, build: None, mode: None }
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

    /// An input that presses `action` and holds the grab's key as `grabbing` says.
    fn acting(seq: u32, tick: u64, action: Action, grabbing: bool) -> Input {
        let input = MoveInput { action, grabbing, ..forward(seq, tick).input };
        Input { input, ..forward(seq, tick) }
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
        assert_eq!(
            pilot.acknowledgement(),
            Acknowledgement { applied_seq: 1, applied_tick: 12, ..Acknowledgement::default() }
        );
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
        assert_eq!(pilot.apply_due(12, LEAD).build, Some((1, build(1))));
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
        assert_eq!(pilot.apply_due(12, LEAD).build, Some((3, build(3))));
        assert_eq!(pilot.acknowledgement().applied_seq, 3, "the inputs behind the build wait");
        assert_eq!(pilot.apply_due(13, LEAD).build, Some((4, build(4))));
        assert_eq!(pilot.apply_due(14, LEAD).build, None);
        assert_eq!(
            pilot.acknowledgement(),
            Acknowledgement { applied_seq: 6, applied_tick: 14, ..Acknowledgement::default() }
        );
    }

    #[test]
    fn an_action_acts_once_at_the_tick_its_input_applies_and_the_key_it_holds_stands() {
        let mut pilot = Pilot::new(8);
        pilot.receive(acting(1, 12, Action::Grab, true), 10, LEAD);
        assert_eq!(intent(&mut pilot, 11).action, Action::None);
        let grab = intent(&mut pilot, 12);
        assert_eq!((grab.action, grab.grabbing), (Action::Grab, true));
        let after = intent(&mut pilot, 13);
        assert_eq!((after.action, after.grabbing), (Action::None, true), "the hold resumes with no new action");
        let stale = (14..=14 + u64::from(LEAD)).map(|tick| intent(&mut pilot, tick)).last().expect("ticks");
        assert!(!stale.grabbing, "and ends with the keys that went stale");
    }

    #[test]
    fn a_hold_then_a_tap_and_a_tap_then_a_hold_each_act_once_and_in_order_however_late() {
        let (grab, tap) = (Action::Grab, Action::LetGo);
        for (first, second) in [(grab, tap), (tap, grab)] {
            // Overdue together, through the receive fold: neither replaces the other.
            let mut pilot = Pilot::new(8);
            pilot.receive(acting(1, 9, first, true), 12, LEAD);
            pilot.receive(acting(2, 9, second, true), 12, LEAD);
            assert_eq!(pilot.len, 2, "{first:?} then {second:?} keep their places");
            assert_eq!(intent(&mut pilot, 12).action, first);
            assert_eq!(intent(&mut pilot, 13).action, second);
            assert_eq!(intent(&mut pilot, 14).action, Action::None);
            // Due together at one tick, through the tick's.
            let mut pilot = Pilot::new(8);
            pilot.receive(acting(1, 15, first, true), 14, LEAD);
            pilot.receive(acting(2, 15, second, true), 14, LEAD);
            assert_eq!(intent(&mut pilot, 15).action, first);
            assert_eq!(intent(&mut pilot, 16).action, second);
            assert_eq!(pilot.acknowledgement().applied_seq, 2);
        }
    }

    #[test]
    fn an_overdue_walk_folds_into_neither_side_of_an_action() {
        let mut pilot = Pilot::new(8);
        for input in [forward(1, 9), acting(2, 9, Action::Grab, true), forward(3, 9), forward(4, 9)] {
            pilot.receive(input, 12, LEAD);
        }
        assert_eq!(pilot.len, 2, "the walk before the action folded into it, and those after it into one");
        assert_eq!(intent(&mut pilot, 12).action, Action::Grab);
        assert_eq!(intent(&mut pilot, 13).action, Action::None);
        assert_eq!(pilot.acknowledgement().applied_seq, 4);
    }

    #[test]
    fn a_stalled_player_takes_hold_of_and_lets_go_of_nothing_and_the_actions_are_counted() {
        let mut pilot = Pilot::new(8);
        pilot.receive(acting(1, 5, Action::Grab, true), 5, LEAD);
        pilot.receive(forward(2, 5), 5, LEAD);
        assert_eq!(pilot.stall(5), Stalled { builds: 0, actions: 1 }, "a grab, then a neutral input");
        assert_eq!(pilot.len, 1, "folded into the newest");
        let due = pilot.apply_due(6, LEAD).intent;
        assert_eq!((due.action, due.grabbing), (Action::None, false), "the newest input's levels stand");
        // Apart from quiet ticks, which a stall does not take for inputs, a pending grab's key stays down.
        pilot.receive(acting(3, 7, Action::Grab, true), 7, LEAD);
        assert_eq!(pilot.stall(7).actions, 1);
        assert_eq!(pilot.stall(8), Stalled::default(), "nothing more to drop");
        let held = pilot.apply_due(9, LEAD).intent;
        assert_eq!((held.action, held.grabbing), (Action::None, true), "the key it held is held on");
    }

    #[test]
    fn a_stall_tells_the_newest_input_it_took_and_a_placement_forgets_it() {
        let mut pilot = Pilot::new(8);
        assert_eq!(pilot.acknowledgement().stalled_seq, 0);
        pilot.receive(acting(1, 5, Action::Grab, true), 5, LEAD);
        pilot.receive(breaking(2, 5), 5, LEAD);
        pilot.receive(forward(3, 9), 5, LEAD);
        assert_eq!(pilot.stall(5).actions, 1);
        assert_eq!(
            pilot.acknowledgement().stalled_seq,
            2,
            "the newest of the due prefix, not the one waiting for its tick"
        );
        assert_eq!(pilot.stall(6), Stalled::default());
        assert_eq!(pilot.acknowledgement().stalled_seq, 2, "a stall with nothing due takes nothing");
        pilot.receive(forward(4, 7), 7, LEAD);
        pilot.stall(9);
        assert_eq!(pilot.acknowledgement().stalled_seq, 4, "a later stall raises it");
        pilot.relocate(0, 0, MorkMovementMode::Walk).expect("a placement left");
        assert_eq!(pilot.acknowledgement().stalled_seq, 0);
    }

    #[test]
    fn an_action_that_survives_a_stall_acts_on_the_first_tick_after_it_with_the_stalled_inputs_folded_in() {
        let mut pilot = Pilot::new(8);
        pilot.receive(breaking(1, 99), 99, LEAD);
        pilot.receive(acting(2, 100, Action::Grab, true), 99, LEAD);
        pilot.receive(acting(3, 101, Action::Grab, true), 99, LEAD);
        assert_eq!(pilot.stall(100), Stalled { builds: 1, actions: 1 });
        let due = pilot.apply_due(101, LEAD);
        assert_eq!((due.intent.action, due.build), (Action::Grab, None), "the survivor's grab acts, nothing builds");
        assert_eq!(
            pilot.acknowledgement(),
            Acknowledgement { applied_seq: 3, applied_tick: 101, stalled_seq: 2, ..Acknowledgement::default() },
            "the stalled two and the survivor are one step, at the first tick after the stall"
        );
    }

    #[test]
    fn a_placement_holds_the_keys_neutral() {
        let mut pilot = Pilot::new(8);
        pilot.receive(acting(1, 5, Action::Grab, true), 5, LEAD);
        intent(&mut pilot, 5);
        pilot.relocate(1, 2, MorkMovementMode::Walk).expect("a placement left");
        assert_eq!(pilot.held.intent(), MoveInput { yaw: 1, pitch: 2, ..MoveInput::default() });
        assert_eq!(pilot.asked(), MorkMovementMode::Walk);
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
    fn every_build_a_client_can_predict_survives_a_link_that_held_them_all() {
        let builds = MAX_PREDICTED_BUILDS;
        let mut pilot = Pilot::new(input_room(LEAD));
        // The link held what the client sent, a walk before every build, and lets it all through as tick `now` begins:
        // overdue but for the last lead's worth, which the client stamped ahead.
        let now = 1_000;
        for n in 0..builds {
            let seq = 2 * n + 1;
            pilot.receive(forward(seq, 1), now, LEAD);
            pilot.receive(breaking(seq + 1, 1), now, LEAD);
        }
        for ahead in 0..=LEAD {
            pilot.receive(forward(2 * builds + 1 + ahead, now + u64::from(ahead)), now, LEAD);
        }
        assert_eq!(pilot.acknowledgement().refused_seq, 0);

        // They apply one a tick, in order, while the client goes on sending an input a tick behind them.
        let mut seq = 2 * builds + LEAD + 1;
        for n in 0..builds {
            let tick = now + u64::from(n);
            if n > 0 {
                seq += 1;
                pilot.receive(forward(seq, tick + u64::from(LEAD)), tick, LEAD);
            }
            assert_eq!(pilot.apply_due(tick, LEAD).build.map(|(at, _)| at), Some(2 * n + 2), "tick {tick}");
        }
        assert_eq!(pilot.acknowledgement().refused_seq, 0);
    }

    #[test]
    fn builds_past_the_room_are_refused() {
        let room = u32::try_from(input_room(LEAD)).expect("small");
        let mut pilot = Pilot::new(input_room(LEAD));
        for seq in 1..=room {
            assert_eq!(pilot.receive(breaking(seq, 5), 5, LEAD), Received::Waiting);
        }
        assert_eq!(pilot.receive(breaking(room + 1, 5), 5, LEAD), Received::Refused);
        assert_eq!(pilot.acknowledgement().refused_seq, room + 1);
    }

    #[test]
    fn a_stalled_player_builds_nothing() {
        let mut pilot = Pilot::new(8);
        pilot.receive(breaking(1, 5), 5, LEAD);
        pilot.receive(breaking(2, 5), 5, LEAD);
        pilot.receive(breaking(3, 7), 5, LEAD);
        assert_eq!(pilot.stall(5).builds, 2, "the two whose tick had come");
        assert_eq!(pilot.len, 2, "folded as inputs that only walk are");
        assert_eq!(pilot.stall(6).builds, 0);
        assert_eq!(pilot.apply_due(7, LEAD).build, Some((3, build(3))), "one whose tick comes after the stall is kept");
        assert_eq!(pilot.acknowledgement().applied_seq, 3);
    }

    #[test]
    fn a_player_seated_facing_a_way_keeps_it_through_the_steps_before_its_first_input() {
        let mut pilot = Pilot::new(8);
        pilot.seat(40_000, -321, MorkMovementMode::Walk);
        let facing = MoveInput { yaw: 40_000, pitch: -321, ..MoveInput::default() };
        for tick in 1..=2 * u64::from(LEAD) {
            assert_eq!(intent(&mut pilot, tick), facing, "tick {tick}, long past the intent going stale");
        }
        assert_eq!(pilot.held(LEAD).remaining_ticks, 0);
    }

    #[test]
    fn what_the_pilot_holds_is_told_as_the_last_step_left_it() {
        let mut pilot = Pilot::new(8);
        pilot.receive(forward(1, 10), 10, LEAD);
        assert_eq!(pilot.apply_due(10, LEAD).intent.forward, 127);
        let held = pilot.held(LEAD);
        assert_eq!((held.forward, held.strafe, held.jump, held.remaining_ticks), (127, 0, false, 4), "just applied");
        for tick in 11..=13 {
            pilot.apply_due(tick, LEAD);
        }
        assert_eq!(pilot.held(LEAD).remaining_ticks, 1, "three quiet steps on");
        pilot.stall(14);
        assert_eq!(pilot.held(LEAD).remaining_ticks, 1, "a stall does not age it");
        pilot.apply_due(14, LEAD);
        pilot.apply_due(15, LEAD);
        assert_eq!(pilot.held(LEAD), HeldIntent::default(), "neutral, with no steps left to count");
    }

    #[test]
    fn a_relocated_player_faces_as_placed_and_forgets_inputs_and_what_was_told_of_them() {
        let mut pilot = Pilot::new(8);
        let moving = |seq, tick| Input {
            input: MoveInput { forward: 127, yaw: 5, pitch: 6, ..MoveInput::default() },
            ..forward(seq, tick)
        };
        pilot.receive(moving(1, 10), 10, LEAD);
        pilot.receive(moving(2, 12), 10, LEAD);
        pilot.receive(Input { build: Some(build(3)), ..forward(3, 13) }, 10, LEAD);
        intent(&mut pilot, 10);
        assert_eq!(pilot.acknowledgement().applied_seq, 1);
        assert_eq!(pilot.relocate(777, -9, MorkMovementMode::Walk), Ok(()));
        assert_eq!(pilot.placement(), 1);
        assert_eq!(pilot.acknowledgement(), Acknowledgement::default(), "nothing is told as applied or refused");
        assert_eq!(pilot.len, 0, "what waited is dropped, its build with it");
        assert_eq!(pilot.apply_due(11, LEAD).intent, MoveInput { yaw: 777, pitch: -9, ..MoveInput::default() });
        assert_eq!(pilot.apply_due(12, LEAD).build, None);
        assert_eq!(pilot.apply_due(13, LEAD).build, None);
        assert_eq!(
            pilot.held(LEAD),
            HeldIntent { remaining_ticks: 1, ..HeldIntent::default() },
            "neutral keys, ageing"
        );
    }

    #[test]
    fn an_input_in_flight_through_a_relocation_is_dropped_whole_and_the_sequence_goes_on() {
        let mut pilot = Pilot::new(8);
        assert_eq!(pilot.receive(forward(1, 10), 10, LEAD), Received::Waiting);
        pilot.relocate(777, 0, MorkMovementMode::Walk).expect("a placement left");
        let old = Input { build: Some(build(2)), hand: Some(1), mode: Some(MorkMovementMode::Fly), ..forward(2, 10) };
        assert_eq!(pilot.receive(old, 10, LEAD), Received::Superseded, "made for the placement before");
        assert_eq!(pilot.receive(forward(2, 10), 10, LEAD), Received::Repeat, "its number was taken, as it was seen");
        let future = Input { placement: 2, ..forward(3, 10) };
        assert_eq!(pilot.receive(future, 10, LEAD), Received::Superseded, "nor one for a placement it has not had");
        let fresh = Input { placement: 1, ..forward(4, 10) };
        assert_eq!(pilot.receive(fresh, 10, LEAD), Received::Waiting);
        let due = pilot.apply_due(10, LEAD);
        assert_eq!((due.intent.forward, due.build, due.hand, due.mode), (127, None, None, None));
        assert_eq!(pilot.acknowledgement().applied_seq, 4);
    }

    #[test]
    fn a_session_that_has_used_every_placement_is_left_as_it_was() {
        let mut pilot = Pilot::new(8);
        pilot.placement = u32::MAX;
        pilot.receive(Input { placement: u32::MAX, ..forward(1, 10) }, 10, LEAD);
        assert_eq!(pilot.relocate(9, 9, MorkMovementMode::Walk), Err(Exhausted));
        assert_eq!((pilot.placement(), pilot.len), (u32::MAX, 1), "its inputs and its number stand");
    }

    #[test]
    fn a_player_who_leaves_takes_its_placement_and_sequence_with_it() {
        let mut pilot = Pilot::new(8);
        pilot.relocate(1, 1, MorkMovementMode::Walk).expect("a placement left");
        pilot.receive(Input { placement: 1, ..forward(5, 10) }, 10, LEAD);
        pilot.reset();
        assert_eq!(pilot.placement(), 0);
        assert_eq!(pilot.receive(forward(1, 10), 10, LEAD), Received::Waiting, "the next player counts from 1");
    }

    #[test]
    fn a_restart_sets_the_ask_to_the_placed_mode() {
        let (walk, fly_through) = (MorkMovementMode::Walk, MorkMovementMode::FlyThrough);
        let mut pilot = Pilot::new(8);
        assert_eq!(pilot.asked(), walk, "a player asks to walk until it asks otherwise");
        pilot.ask(fly_through);
        assert_eq!(pilot.asked(), fly_through);
        pilot.relocate(1, 1, walk).expect("a placement left");
        assert_eq!(pilot.asked(), walk, "a relocation never drops the player back into the mode it was taken out of");
        pilot.relocate(1, 1, fly_through).expect("a placement left");
        assert_eq!(pilot.asked(), fly_through, "and one into a mode asks for it");
        pilot.seat(0, 0, MorkMovementMode::Fly);
        assert_eq!(pilot.asked(), MorkMovementMode::Fly, "as does a seating");
        pilot.reset();
        assert_eq!(pilot.asked(), walk, "the next player to sit here asks to walk");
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

    fn active(pilot: &mut Pilot, tick: u64) -> Vec<BuildOutcome> {
        let mut out = [BuildOutcome::Unstored { seq: 1 }; BUILD_OUTCOME_RING];
        let count = pilot.outcomes_for(tick, &mut out);
        out[..count].to_vec()
    }

    #[test]
    fn outcome_ring_repeats_for_r_ticks_and_evicts_oldest_on_overflow() {
        let mut pilot = Pilot::new(8);
        let landed = BuildOutcome::Landed { seq: 1, version: 7, others: ChunkVersions::NONE };
        pilot.record_outcome(10, landed);
        for tick in 10..10 + u64::from(BUILD_OUTCOME_REPEATS) {
            assert_eq!(active(&mut pilot, tick), vec![landed], "active at tick {tick}");
        }
        assert_eq!(active(&mut pilot, 10 + u64::from(BUILD_OUTCOME_REPEATS)), Vec::new(), "expired after R ticks");

        // Overflow evicts the oldest entries in FIFO order.
        let total = u32::try_from(BUILD_OUTCOME_RING).expect("small") + 2;
        for seq in 1..=total {
            pilot.record_outcome(20, BuildOutcome::Landed { seq, version: seq, others: ChunkVersions::NONE });
        }
        let expected: Vec<_> =
            (3..=total).map(|seq| BuildOutcome::Landed { seq, version: seq, others: ChunkVersions::NONE }).collect();
        assert_eq!(active(&mut pilot, 20), expected);
    }

    #[test]
    fn stalled_builds_collapse_into_one_dropped_span() {
        let mut pilot = Pilot::new(8);
        pilot.receive(breaking(1, 5), 5, LEAD);
        pilot.receive(forward(2, 5), 5, LEAD);
        pilot.receive(breaking(3, 5), 5, LEAD);
        pilot.receive(breaking(4, 7), 5, LEAD);
        assert_eq!(pilot.stall(5).builds, 2);
        assert_eq!(active(&mut pilot, 5), vec![BuildOutcome::Dropped { first: 1, last: 3 }]);
        assert_eq!(pilot.stall(6).builds, 0);
        assert_eq!(active(&mut pilot, 6), vec![BuildOutcome::Dropped { first: 1, last: 3 }], "no empty drop added");
        assert_eq!(active(&mut pilot, 5 + u64::from(BUILD_OUTCOME_REPEATS)), Vec::new());
    }

    #[test]
    fn refused_builds_extend_one_span_per_tick_and_split_around_accepted_inputs() {
        let mut pilot = Pilot::new(8);
        // Refused walk-only input creates no build outcome.
        assert_eq!(pilot.receive(forward(1, 20), 10, LEAD), Received::Refused);
        assert_eq!(active(&mut pilot, 10), Vec::new());

        // Rising refused builds (with a refused walk between them) collapse into one span on tick 10.
        assert_eq!(pilot.receive(breaking(2, 21), 10, LEAD), Received::Refused);
        assert_eq!(pilot.receive(forward(3, 22), 10, LEAD), Received::Refused);
        assert_eq!(pilot.receive(breaking(4, 23), 10, LEAD), Received::Refused);
        assert_eq!(active(&mut pilot, 10), vec![BuildOutcome::Refused { first: 2, last: 4 }]);

        // An accepted input between refusals starts a second span so the accepted seq is never covered.
        assert_eq!(pilot.receive(breaking(5, 10), 10, LEAD), Received::Waiting);
        assert_eq!(pilot.receive(breaking(6, 24), 10, LEAD), Received::Refused);
        assert_eq!(
            active(&mut pilot, 10),
            vec![BuildOutcome::Refused { first: 2, last: 4 }, BuildOutcome::Refused { first: 6, last: 6 }]
        );

        // A refusal on the next tick starts its own span with its own expiry tick.
        assert_eq!(pilot.receive(breaking(7, 25), 11, LEAD), Received::Refused);
        assert_eq!(
            active(&mut pilot, 11),
            vec![
                BuildOutcome::Refused { first: 2, last: 4 },
                BuildOutcome::Refused { first: 6, last: 6 },
                BuildOutcome::Refused { first: 7, last: 7 },
            ]
        );
        assert_eq!(
            active(&mut pilot, 10 + u64::from(BUILD_OUTCOME_REPEATS)),
            vec![BuildOutcome::Refused { first: 7, last: 7 }],
            "tick 10 spans expired; tick 11 span still rides"
        );
    }

    #[test]
    fn outcome_ring_survives_restart_and_is_cleared_by_reset() {
        let mut pilot = Pilot::new(8);
        let outcome = BuildOutcome::Landed { seq: 4, version: 2, others: ChunkVersions::NONE };
        pilot.record_outcome(10, outcome);
        assert_eq!(pilot.receive(breaking(5, 20), 10, LEAD), Received::Refused);

        // Restart (via relocate) preserves the seat's outcome ring and closes the open refusal span.
        pilot.relocate(123, -45, MorkMovementMode::Walk).expect("a placement left");
        assert_eq!(
            active(&mut pilot, 11),
            vec![outcome, BuildOutcome::Refused { first: 5, last: 5 }],
            "ring survives Pilot::restart"
        );
        // A later refusal on the same tick does not merge across restart.
        let after_restart = Input { placement: 1, ..breaking(6, 21) };
        assert_eq!(pilot.receive(after_restart, 10, LEAD), Received::Refused);
        assert_eq!(
            active(&mut pilot, 11),
            vec![outcome, BuildOutcome::Refused { first: 5, last: 5 }, BuildOutcome::Refused { first: 6, last: 6 }]
        );

        // Reset (next player in seat) clears the ring.
        pilot.reset();
        assert_eq!(active(&mut pilot, 11), Vec::new(), "Pilot::reset clears the outcome ring");
    }

    #[test]
    fn a_stall_drops_a_whole_leads_builds_in_one_span_and_a_refusal_burst_fits_one_entry() {
        let lead: u32 = u32::try_from(BUILD_OUTCOME_RING).expect("small") + 4;
        let mut pilot = Pilot::new(lead as usize + 8);
        // Queue one build per tick across a full lead (more than BUILD_OUTCOME_RING entries).
        for i in 0..lead {
            assert_eq!(pilot.receive(breaking(i + 1, 10 + u64::from(i)), 10, lead), Received::Waiting);
        }
        // Stalling at tick 10 + lead drops every due build across the whole lead in one span.
        assert_eq!(pilot.stall(10 + u64::from(lead)).builds, lead as usize);
        assert_eq!(active(&mut pilot, 10 + u64::from(lead)), vec![BuildOutcome::Dropped { first: 1, last: lead }]);

        // A burst of > BUILD_OUTCOME_RING contiguous refused builds on one tick collapses into one entry.
        let burst_start = lead + 1;
        let burst_end = burst_start + lead - 1;
        for seq in burst_start..=burst_end {
            let too_far = 10 + u64::from(lead) + u64::from(lead) + u64::from(seq);
            assert_eq!(pilot.receive(breaking(seq, too_far), 10 + u64::from(lead), lead), Received::Refused);
        }
        assert_eq!(
            active(&mut pilot, 10 + u64::from(lead)),
            vec![
                BuildOutcome::Dropped { first: 1, last: lead },
                BuildOutcome::Refused { first: burst_start, last: burst_end },
            ]
        );
    }
}
