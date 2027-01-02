//! Which movement modes the server admits for a player: walking always, a developer tool's
//! mode when the server grants its tools to the player (`devtools.grant`) and the player's kind has
//! that movement, and never climbing or a stance of lying down, which the step enters by movement. A mode not
//! admitted is denied as the sim comes to it (D-WBK5FRXWG7ZVCJJW): the player moves on as it did and stays, and the
//! denial is counted. The welcome tells the player what this judges, so that a client offers only what it may ask for.

use mork_core::content::{DevtoolsGrant, MorkHabitus};
use mork_core::movement::{MOVEMENT_MODES, MorkModeAdmission, MorkMovementMode};

/// Whether the server admits `mode` for a player of `habitus` under `grant`, and why not. A tool the
/// server does not grant is said first: no kind of player takes it there.
pub(crate) fn admission(grant: DevtoolsGrant, habitus: &MorkHabitus, mode: MorkMovementMode) -> MorkModeAdmission {
    match mode {
        MorkMovementMode::Walk => MorkModeAdmission::Admitted,
        MorkMovementMode::Fly => granted(grant, habitus.flight().is_some()),
        MorkMovementMode::FlyThrough => granted(grant, habitus.fly_through().is_some()),
        MorkMovementMode::Climb
        | MorkMovementMode::LyingDown
        | MorkMovementMode::Prone
        | MorkMovementMode::GettingUp => MorkModeAdmission::ByMovement,
    }
}

/// Whether the server admits a developer tool's mode under `grant` for a kind that has it or not.
const fn granted(grant: DevtoolsGrant, kind_has: bool) -> MorkModeAdmission {
    match (grant, kind_has) {
        (DevtoolsGrant::Nobody, _) => MorkModeAdmission::NotGranted,
        (DevtoolsGrant::Everyone, false) => MorkModeAdmission::KindCannot,
        (DevtoolsGrant::Everyone, true) => MorkModeAdmission::Admitted,
    }
}

/// The admission of every mode, by the mode's value, as the welcome tells it.
pub(crate) fn admissions(grant: DevtoolsGrant, habitus: &MorkHabitus) -> [MorkModeAdmission; MOVEMENT_MODES] {
    MorkMovementMode::all().map(|mode| admission(grant, habitus, mode))
}

#[cfg(test)]
mod tests {
    use mork_core::content::MorkFlight;

    use super::*;
    use crate::block::test_options;

    #[test]
    fn walking_is_always_admitted_a_tool_s_mode_needs_the_grant_and_a_kind_with_the_part_and_climbing_is_never_asked() {
        use MorkModeAdmission::{Admitted, ByMovement, KindCannot, NotGranted};
        let part = MorkFlight { able: 1, speed: 8.0, climb_speed: 4.0, acceleration: 20.0 };
        let both = MorkHabitus { flight: part, fly_through: part, ..*test_options(|_| {}).habitus_table.player() };
        let flier = MorkHabitus { fly_through: MorkFlight::default(), ..both };
        let phaser = MorkHabitus { flight: MorkFlight::default(), ..both };
        let walker = MorkHabitus { flight: MorkFlight::default(), fly_through: MorkFlight::default(), ..both };
        assert_eq!(
            admissions(DevtoolsGrant::Everyone, &both),
            [Admitted, Admitted, Admitted, ByMovement, ByMovement, ByMovement, ByMovement]
        );
        assert_eq!(
            admissions(DevtoolsGrant::Everyone, &flier),
            [Admitted, Admitted, KindCannot, ByMovement, ByMovement, ByMovement, ByMovement]
        );
        assert_eq!(
            admissions(DevtoolsGrant::Everyone, &phaser),
            [Admitted, KindCannot, Admitted, ByMovement, ByMovement, ByMovement, ByMovement]
        );
        assert_eq!(
            admissions(DevtoolsGrant::Everyone, &walker),
            [Admitted, KindCannot, KindCannot, ByMovement, ByMovement, ByMovement, ByMovement]
        );
        assert_eq!(
            admissions(DevtoolsGrant::Nobody, &both),
            [Admitted, NotGranted, NotGranted, ByMovement, ByMovement, ByMovement, ByMovement]
        );
        assert_eq!(
            admissions(DevtoolsGrant::Nobody, &walker),
            [Admitted, NotGranted, NotGranted, ByMovement, ByMovement, ByMovement, ByMovement],
            "the grant is said first"
        );
    }
}
