//! The intent a player's actor goes on with while no input applies: the last input applied, which a
//! client that fell silent does not keep walking on forever, so it turns neutral, keeping its facing,
//! after the content's `stale_after_ticks` steps with no input. The server's pilot and a client's
//! replay of the step share this one rule, so that a client that continues from a snapshot goes on
//! as the server will (D-276Z5EFVMZJ73CIW).

use crate::movement::{Action, MoveInput};
use crate::protocol::HeldIntent;

/// A held intent and how many steps it has gone with no input.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    intent: MoveInput,
    quiet_ticks: u32,
}

impl Held {
    /// Neutral keys, facing as given: what a player starts from, so that the first step before any input
    /// leaves its restored facing as it was.
    pub const fn facing(yaw: u16, pitch: i16) -> Self {
        Self { intent: MoveInput { yaw, pitch, ..MoveInput::neutral() }, quiet_ticks: 0 }
    }

    /// The intent the next step takes when no input applies.
    pub const fn intent(&self) -> MoveInput {
        self.intent
    }

    /// An input applies: its levels are the intent from now on, and it is returned as the step takes it, with its
    /// action, which acts on this tick alone and is no part of the intent.
    pub fn apply(&mut self, input: MoveInput) -> MoveInput {
        self.intent = MoveInput { action: Action::None, ..input };
        self.quiet_ticks = 0;
        input
    }

    /// A step with no input to apply: one more quiet step, and past `stale_after` of them the keys turn
    /// neutral, the facing and pitch kept.
    pub fn go_quiet(&mut self, stale_after: u32) {
        self.quiet_ticks = self.quiet_ticks.saturating_add(1);
        if self.quiet_ticks > stale_after {
            self.intent = Self::facing(self.intent.yaw, self.intent.pitch).intent;
        }
    }

    /// How many more steps with no input the intent survives, 0 when the next of them turns it
    /// neutral.
    pub const fn remaining(&self, stale_after: u32) -> u32 {
        stale_after.saturating_sub(self.quiet_ticks)
    }

    /// What a client needs to continue the intent: its keys, grabbing among them, and its steps left.
    pub fn to_wire(&self, stale_after: u32) -> HeldIntent {
        HeldIntent {
            forward: self.intent.forward,
            strafe: self.intent.strafe,
            jump: self.intent.jump,
            descend: self.intent.descend,
            grabbing: self.intent.grabbing,
            remaining_ticks: u16::try_from(self.remaining(stale_after)).expect("an intent lasts a few hundred steps"),
        }
    }

    /// The intent a snapshot tells, facing as the actor in it does, with `stale_after` as its server
    /// said at the welcome.
    pub fn from_wire(held: HeldIntent, yaw: u16, pitch: i16, stale_after: u32) -> Self {
        let intent = MoveInput {
            forward: held.forward,
            strafe: held.strafe,
            yaw,
            pitch,
            jump: held.jump,
            descend: held.descend,
            grabbing: held.grabbing,
            ..MoveInput::neutral()
        };
        Self { intent, quiet_ticks: stale_after.saturating_sub(u32::from(held.remaining_ticks)) }
    }
}

/// How many of the inputs waiting a step takes at `tick`, each given as the tick it is stamped for and whether it
/// keeps its place, the oldest first: those stamped for `tick` or before it, through the first that does, the rest
/// waiting for the next step. An input that builds or acts on a ladder keeps its place, as a player builds and acts
/// once a step, and no step has to fold one into another. The server's pilot and a client's replay take their inputs
/// by this one rule. It looks at no input it does not take, nor the one after.
pub fn applied_at(waiting: impl IntoIterator<Item = (u64, bool)>, tick: u64) -> usize {
    let mut taken = 0;
    for (stamp, keeps_place) in waiting {
        if stamp > tick {
            break;
        }
        taken += 1;
        if keeps_place {
            break;
        }
    }
    taken
}

#[cfg(test)]
mod tests {
    use super::*;

    const STALE: u32 = 3;

    #[test]
    fn a_step_takes_the_inputs_due_through_the_first_that_keeps_its_place_and_no_more() {
        let waiting = [(4, false), (5, false), (5, true), (5, false), (9, false)];
        assert_eq!(applied_at(waiting, 3), 0, "none is due yet");
        assert_eq!(applied_at(waiting, 4), 1);
        assert_eq!(applied_at(waiting, 5), 3, "through the build, the one behind it waiting");
        assert_eq!(applied_at(waiting[3..].iter().copied(), 5), 1, "the one behind it next, the later one waiting");
        assert_eq!(applied_at(waiting, 99), 3, "an overdue input is taken at the first step there is");
        assert_eq!(applied_at(std::iter::empty(), 5), 0);
    }

    #[test]
    fn a_step_looks_at_no_input_it_does_not_take() {
        let seen = std::cell::Cell::new(0);
        let waiting = [(1, false), (2, true), (2, false), (3, false)].into_iter().inspect(|_| seen.set(seen.get() + 1));
        assert_eq!(applied_at(waiting, 2), 2);
        assert_eq!(seen.get(), 2, "the build is the last one visited");
    }

    fn forward() -> MoveInput {
        MoveInput { forward: 127, yaw: 900, pitch: -5, jump: true, grabbing: true, ..MoveInput::default() }
    }

    fn held_after(quiet: u32) -> Held {
        let mut held = Held::facing(0, 0);
        held.apply(forward());
        (0..quiet).for_each(|_| held.go_quiet(STALE));
        held
    }

    #[test]
    fn an_intent_survives_its_steps_and_turns_neutral_on_the_next_keeping_its_facing() {
        for quiet in 0..=STALE {
            assert_eq!(held_after(quiet).intent(), forward(), "after {quiet} quiet steps");
            assert_eq!(held_after(quiet).remaining(STALE), STALE - quiet);
        }
        let neutral = MoveInput { yaw: 900, pitch: -5, ..MoveInput::default() };
        assert_eq!(held_after(STALE + 1).intent(), neutral);
        assert_eq!(held_after(STALE + 9).intent(), neutral);
        assert_eq!(held_after(STALE + 9).remaining(STALE), 0);
    }

    #[test]
    fn a_player_with_no_input_yet_faces_as_it_was_placed_and_moves_nowhere() {
        let held = Held::facing(40_000, -321);
        assert_eq!(held.intent(), MoveInput { yaw: 40_000, pitch: -321, ..MoveInput::default() });
    }

    #[test]
    fn what_the_wire_tells_continues_as_what_the_server_held() {
        for quiet in 0..=STALE + 2 {
            let server = held_after(quiet);
            let intent = server.intent();
            let mut client = Held::from_wire(server.to_wire(STALE), intent.yaw, intent.pitch, STALE);
            let mut server = server;
            for step in 0..STALE + 3 {
                assert_eq!(client.intent(), server.intent(), "{quiet} quiet, then {step} steps on");
                client.go_quiet(STALE);
                server.go_quiet(STALE);
            }
        }
    }

    #[test]
    fn an_action_acts_on_its_tick_alone_and_the_level_beside_it_is_held_on() {
        let mut held = Held::facing(0, 0);
        let grab = MoveInput { action: Action::Grab, grabbing: true, ..forward() };
        assert_eq!(held.apply(grab), grab, "the step takes the input with its action");
        assert_eq!(
            held.intent(),
            MoveInput { action: Action::None, ..grab },
            "the intent keeps the level and no action"
        );
        held.go_quiet(STALE);
        assert!(held.intent().grabbing && held.intent().action == Action::None, "the hold resumes with no new action");
    }

    #[test]
    fn a_quiet_player_s_grab_ends_with_its_keys() {
        let mut held = Held::facing(0, 0);
        held.apply(MoveInput { action: Action::Grab, grabbing: true, ..forward() });
        (0..=STALE).for_each(|_| held.go_quiet(STALE));
        assert_eq!(held.intent(), MoveInput { yaw: 900, pitch: -5, ..MoveInput::default() });
    }

    #[test]
    fn an_action_keeps_its_place_as_a_build_does() {
        assert_eq!(applied_at([(1, false), (2, true), (2, false)], 5), 2);
    }
}
