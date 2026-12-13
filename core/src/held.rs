//! The intent a player's actor goes on with while no input applies: the last input applied, which a
//! client that fell silent does not keep walking on forever, so it turns neutral, keeping its facing,
//! after the content's `stale_after_ticks` steps with no input. The server's pilot and a client's
//! replay of the step share this one rule, so that a client that continues from a snapshot goes on
//! as the server will (D-276Z5EFVMZJ73CIW).

use crate::movement::MoveInput;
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
        Self { intent: MoveInput { forward: 0, strafe: 0, yaw, pitch, jump: false, descend: false }, quiet_ticks: 0 }
    }

    /// The intent the next step takes when no input applies.
    pub const fn intent(&self) -> MoveInput {
        self.intent
    }

    /// An input applies: it is the intent from now on.
    pub fn apply(&mut self, input: MoveInput) {
        self.intent = input;
        self.quiet_ticks = 0;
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

    /// What a client needs to continue the intent: its keys and its steps left.
    pub fn to_wire(&self, stale_after: u32) -> HeldIntent {
        HeldIntent {
            forward: self.intent.forward,
            strafe: self.intent.strafe,
            jump: self.intent.jump,
            descend: self.intent.descend,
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
        };
        Self { intent, quiet_ticks: stale_after.saturating_sub(u32::from(held.remaining_ticks)) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STALE: u32 = 3;

    fn forward() -> MoveInput {
        MoveInput { forward: 127, yaw: 900, pitch: -5, jump: true, ..MoveInput::default() }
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
}
