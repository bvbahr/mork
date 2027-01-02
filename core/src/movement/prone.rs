//! The stance: lying down, lying and getting up, for both grounds. It belongs to the one deterministic step, as
//! climbing does, so that a client's replay of its own player changes where the server's step did. It runs before
//! climbing is admitted, and takes the two actions that say what is wanted; what a body collides with is the standing
//! box always.

use super::{Action, ActorState, MorkMovementMode, MoveInput, duration_ticks};
use crate::content::MorkHabitus;

/// The ticks the two changes of stance take.
#[derive(Clone, Copy)]
struct Changes {
    down: u32,
    up: u32,
}

impl Changes {
    /// `None` for a kind that cannot lie down by choice.
    fn of(habitus: &MorkHabitus, tick_hz: u32) -> Option<Self> {
        let prone = habitus.prone()?;
        // Content holds both to `MAX_CHANGE_TICKS` at the server's rate (`MorkHabitus::validate_against_tick`): a
        // change may last 128 ticks, with 127 the most left after its first, which counts one off.
        let ticks = |seconds| u32::try_from(duration_ticks(seconds, tick_hz)).unwrap_or(u32::MAX);
        Some(Self { down: ticks(prone.down_s), up: ticks(prone.up_s) })
    }

    /// The ticks a change of `new` takes when it turns back one of `old` with `left` to go: as far along the new one
    /// as the old one had not come, rounded up so that the eyes never jump.
    fn turned(left: u8, old: u32, new: u32) -> u8 {
        let done = old.saturating_sub(u32::from(left));
        // Both are a few hundred at the most.
        u8::try_from((new.saturating_mul(done)).div_ceil(old.max(1))).unwrap_or(u8::MAX)
    }
}

/// The state after the tick's stance actions and its count, before anything moves, and the input the rest of the step
/// takes: without the two actions, and with no jump from one who lies or is on the way.
pub(super) fn stance(
    habitus: &MorkHabitus,
    tick_hz: u32,
    state: &ActorState,
    mut input: MoveInput,
) -> (ActorState, MoveInput) {
    let mut state = *state;
    // A kind with no body lying is never in one of the three, whatever it was told.
    if habitus.lying().is_none() && state.mode.lies() {
        state.mode = MorkMovementMode::Walk;
    }
    let changes = Changes::of(habitus, tick_hz);
    // Every action is named, so that one added is decided here.
    match input.action {
        Action::LieDown => {
            input.action = Action::None;
            state.grab_pending = false;
            if let Some(changes) = changes {
                lie_down(&mut state, changes);
            }
        }
        Action::GetUp => {
            input.action = Action::None;
            if let Some(changes) = changes {
                get_up(&mut state, changes);
            }
        }
        Action::None | Action::Grab | Action::LetGo => {}
    }
    count(&mut state);
    if state.mode.lies() {
        input.jump = false;
    }
    (state, input)
}

/// Lying down starts from the ground alone, and turns a getting up back.
fn lie_down(state: &mut ActorState, changes: Changes) {
    if !state.grounded {
        return;
    }
    match state.mode {
        MorkMovementMode::Walk => {
            state.mode = MorkMovementMode::LyingDown;
            state.changing = u8::try_from(changes.down).unwrap_or(u8::MAX);
        }
        MorkMovementMode::GettingUp => {
            state.mode = MorkMovementMode::LyingDown;
            state.changing = Changes::turned(state.changing, changes.up, changes.down);
        }
        MorkMovementMode::Fly
        | MorkMovementMode::FlyThrough
        | MorkMovementMode::Climb
        | MorkMovementMode::LyingDown
        | MorkMovementMode::Prone => {}
    }
}

/// Getting up starts from lying, and turns a lying down back.
fn get_up(state: &mut ActorState, changes: Changes) {
    match state.mode {
        MorkMovementMode::Prone => {
            state.mode = MorkMovementMode::GettingUp;
            state.changing = u8::try_from(changes.up).unwrap_or(u8::MAX);
        }
        MorkMovementMode::LyingDown => {
            state.mode = MorkMovementMode::GettingUp;
            state.changing = Changes::turned(state.changing, changes.down, changes.up);
        }
        MorkMovementMode::Walk
        | MorkMovementMode::Fly
        | MorkMovementMode::FlyThrough
        | MorkMovementMode::Climb
        | MorkMovementMode::GettingUp => {}
    }
}

/// Counts one tick off a change, and ends it at none. A mode that does not change has nothing to count.
fn count(state: &mut ActorState) {
    let end = match state.mode {
        MorkMovementMode::LyingDown => MorkMovementMode::Prone,
        MorkMovementMode::GettingUp => MorkMovementMode::Walk,
        MorkMovementMode::Walk
        | MorkMovementMode::Fly
        | MorkMovementMode::FlyThrough
        | MorkMovementMode::Climb
        | MorkMovementMode::Prone => {
            state.changing = 0;
            return;
        }
    };
    state.changing = state.changing.saturating_sub(1);
    if state.changing == 0 {
        state.mode = end;
    }
}

/// The speed asked for and the acceleration on the ground of one of `habitus` moving on foot in `mode`: the walk's, or
/// the crawl's. A kind laid down that has no crawl cannot move, and brakes as a walker does.
pub(super) fn gait(habitus: &MorkHabitus, mode: MorkMovementMode) -> (f32, f32) {
    if !mode.lies() {
        return (habitus.walk_speed, habitus.ground_acceleration);
    }
    habitus.prone().map_or((0.0, habitus.ground_acceleration), |prone| (prone.speed, prone.acceleration))
}

/// `movement::eye_height`.
pub(super) fn eye_height(habitus: &MorkHabitus, state: &ActorState, tick_hz: u32) -> f32 {
    let standing = habitus.eye_height;
    let Some(lying) = habitus.lying() else {
        return standing;
    };
    let lying = lying.eye_height;
    // The share of the change `from` one height `to` another that is behind.
    let part_way = |from: f32, to: f32, ticks: fn(Changes) -> u32| {
        let total = Changes::of(habitus, tick_hz).map_or(0, ticks);
        let left = u32::from(state.changing).min(total);
        if total == 0 {
            return to;
        }
        #[allow(clippy::cast_precision_loss)] // a few hundred ticks
        let share = left as f32 / total as f32;
        to + (from - to) * share
    };
    match state.mode {
        MorkMovementMode::LyingDown => part_way(standing, lying, |changes| changes.down),
        MorkMovementMode::Prone => lying,
        MorkMovementMode::GettingUp => part_way(lying, standing, |changes| changes.up),
        MorkMovementMode::Walk | MorkMovementMode::Fly | MorkMovementMode::FlyThrough | MorkMovementMode::Climb => {
            standing
        }
    }
}
