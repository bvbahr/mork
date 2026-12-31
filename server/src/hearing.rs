//! What players' walking, landing and building sound like to the mobs that hear (slice/flow, step 1d): a noise is
//! made by a player at the place it stands, lives for the tick it is made in, and is read by the mobs stepped
//! after, which judge it by straight-line distance. It is server-only, in no datagram and no save.

use mork_core::actors::position::MorkPosition;
use mork_core::content::NoiseContent;
use mork_core::movement::{ActorState, MorkMovementMode};

use crate::actors::ActorHandle;

/// A noise a player made this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Noise {
    /// The player who made it.
    pub(crate) source: ActorHandle,
    /// Where the player stood as it made it, which stays the noise's place as the player moves on.
    pub(crate) place: MorkPosition,
    /// How far it is heard, in metres, before a hearer's own scale.
    pub(crate) radius_m: f32,
}

impl Noise {
    /// The squared distance in metres from `from` to the noise's place, if `from` is within the noise's radius
    /// as a hearer of `range_scale` takes it.
    pub(crate) fn heard_from(&self, from: &MorkPosition, range_scale: f32) -> Option<f32> {
        let [dx, dy, dz] = from.to(&self.place);
        let (distance_sq, reach) = (dx * dx + dy * dy + dz * dz, self.radius_m * range_scale);
        (distance_sq <= reach * reach).then_some(distance_sq)
    }
}

/// The loudest noise a player makes in a tick in which it moved from `before` to `after` and `built`, if it makes
/// one: a step on the ground at or above the content's speed, or on a ladder at it in all three axes together, a
/// landing from the air, a build whatever the speed. A step is judged by the speed alone, whether one walks or lies:
/// a crawl is silent for being slow, and who runs into lying down is heard until as slow as a walker who is not.
/// A climber stepping off a ladder is no landing: it never fell.
pub(crate) fn loudest(noise: &NoiseContent, before: &ActorState, after: &ActorState, built: bool) -> Option<f32> {
    let [x, y, z] = after.velocity;
    let climbing = after.mode == MorkMovementMode::Climb && x.hypot(y).hypot(z) >= noise.step_min_speed_m_per_s;
    let walking = after.grounded && x.hypot(z) >= noise.step_min_speed_m_per_s;
    let landing = !before.grounded && after.grounded && before.mode != MorkMovementMode::Climb;
    [(walking || climbing, noise.step_radius_m), (landing, noise.land_radius_m), (built, noise.build_radius_m)]
        .into_iter()
        .filter_map(|(makes, radius)| makes.then_some(radius))
        .max_by(f32::total_cmp)
}

/// The tick's noises, a slot for each seat, cleared before the players step.
pub(crate) struct Noises {
    slots: Box<[Option<Noise>]>,
}

impl Noises {
    pub(crate) fn new(seats: usize) -> Self {
        Self { slots: vec![None; seats].into_boxed_slice() }
    }

    pub(crate) const fn bytes(seats: usize) -> usize {
        seats * size_of::<Option<Noise>>()
    }

    /// Starts a tick with none.
    pub(crate) fn clear(&mut self) {
        self.slots.fill(None);
    }

    /// Records the noise the player in `seat` makes.
    pub(crate) fn make(&mut self, seat: usize, noise: Noise) {
        self.slots[seat] = Some(noise);
    }

    /// The noise `source` made this tick, if it did and a hearer of `range_scale` at `from` takes it: found by the
    /// source's generational handle, so that no other player who took its seat is taken for it.
    pub(crate) fn heard_of(&self, source: ActorHandle, from: &MorkPosition, range_scale: f32) -> Option<&Noise> {
        let noise = self.slots.iter().flatten().find(|noise| noise.source == source)?;
        noise.heard_from(from, range_scale).map(|_| noise)
    }

    /// The noise of this tick nearest `from` that a hearer of `range_scale` takes, the lower source id of two at the
    /// same distance: seat order says nothing of who is taken.
    pub(crate) fn nearest(&self, from: &MorkPosition, range_scale: f32) -> Option<&Noise> {
        self.slots
            .iter()
            .flatten()
            .filter_map(|noise| Some((noise.heard_from(from, range_scale)?, noise)))
            .min_by(|(near, a), (far, b)| near.total_cmp(far).then(a.source.id.cmp(&b.source.id)))
            .map(|(_, noise)| noise)
    }
}

#[cfg(test)]
mod tests {
    use mork_core::content::SharedContent;
    use mork_core::movement::{Action, ActorState, Ladders, MoveInput, Solids, step};
    use mork_core::world::block::Facing;

    use super::*;

    const NOISE: NoiseContent =
        NoiseContent { step_min_speed_m_per_s: 2.0, step_radius_m: 6.0, land_radius_m: 10.0, build_radius_m: 14.0 };

    /// A player on the ground (or not) going `speed` metres a second along x.
    fn moving(grounded: bool, speed: f32) -> ActorState {
        ActorState { grounded, velocity: [speed, 0.0, 0.0], ..ActorState::default() }
    }

    /// Noises are the server's own: nothing of them is told to a client or kept in a save.
    #[test]
    fn no_noise_is_in_the_protocol_the_told_part_or_the_stores() {
        for (name, source) in [
            ("protocol", include_str!("../../core/src/protocol.rs")),
            ("told", include_str!("../../core/src/told.rs")),
            ("storage", include_str!("storage.rs")),
            ("told parts", include_str!("told.rs")),
        ] {
            assert!(!source.to_lowercase().contains("noise"), "{name} mentions a noise");
        }
    }

    #[test]
    fn a_step_at_or_above_the_speed_is_heard_as_far_as_a_step_and_below_it_not_at_all() {
        let still = moving(true, 0.0);
        assert_eq!(loudest(&NOISE, &still, &moving(true, 2.0), false), Some(6.0));
        assert_eq!(loudest(&NOISE, &still, &moving(true, 5.0), false), Some(6.0));
        assert_eq!(loudest(&NOISE, &still, &moving(true, 1.99), false), None);
        // Along z as along x, and over both.
        let diagonal = ActorState { velocity: [1.5, 0.0, 1.5], ..moving(true, 0.0) };
        assert_eq!(loudest(&NOISE, &still, &diagonal, false), Some(6.0));
    }

    #[test]
    fn a_climber_is_heard_when_its_speed_over_all_three_axes_reaches_the_step_s_and_never_lands() {
        let on_ladder = |velocity| ActorState { mode: MorkMovementMode::Climb, velocity, ..ActorState::default() };
        let held = on_ladder([0.0; 3]);
        assert_eq!(loudest(&NOISE, &held, &on_ladder([0.0, 2.0, 0.0]), false), Some(6.0), "up the rungs");
        assert_eq!(loudest(&NOISE, &held, &on_ladder([1.2, 1.6, 0.0]), false), Some(6.0), "pulled in as it climbs");
        assert_eq!(loudest(&NOISE, &held, &on_ladder([0.0, 1.5, 0.0]), false), None, "slower than a step");
        // A climber stepped onto a roof is grounded at the end of the tick that began on the ladder.
        let stood = ActorState { grounded: true, ..ActorState::default() };
        assert_eq!(loudest(&NOISE, &held, &stood, false), None);
        assert_eq!(loudest(&NOISE, &moving(false, 0.0), &stood, false), Some(10.0), "a walker's landing is as before");
    }

    /// A floor whose top is at 4 m.
    struct Floor;

    impl Solids for Floor {
        fn solid(&self, [_, y, _]: [i32; 3]) -> bool {
            y < 8
        }
    }

    impl Ladders for Floor {
        fn ladder(&self, _: [i32; 3]) -> Option<Facing> {
            None
        }
    }

    #[test]
    fn a_runner_that_lies_down_is_heard_on_each_tick_as_fast_as_a_step_and_on_none_slower() {
        let folder = mork_test_support::content::compiled("test-prone");
        let shared = SharedContent::load(&folder).expect("the set with a player that lies loads");
        let habitus = *shared.actors().habitus_table().player();
        let dt = 1.0 / 30.0;
        let position = MorkPosition::of_voxel_centre([0, 8, 0]);
        let mut state = ActorState { position, grounded: true, ..ActorState::default() };
        let run = MoveInput { forward: 127, ..MoveInput::neutral() };
        for _ in 0..30 {
            state = step(&habitus, dt, &state, run, &Floor);
        }
        let mut input = MoveInput { action: Action::LieDown, ..run };
        let (mut heard, mut silent) = (0, 0);
        for tick in 0..30 {
            let next = step(&habitus, dt, &state, input, &Floor);
            assert!(next.mode.lies(), "tick {tick}");
            let fast = next.velocity[0].hypot(next.velocity[2]) >= NOISE.step_min_speed_m_per_s;
            let noise = loudest(&NOISE, &state, &next, false);
            assert_eq!(noise, fast.then_some(NOISE.step_radius_m), "tick {tick}: {next:?}");
            (heard, silent) = (heard + u32::from(fast), silent + u32::from(!fast));
            (state, input) = (next, run);
        }
        assert!(heard > 1 && silent > 1, "it ran into the crawl: {heard} ticks heard, {silent} silent");
    }

    #[test]
    fn a_crawl_is_silent_and_a_build_lying_is_not() {
        for mode in [MorkMovementMode::LyingDown, MorkMovementMode::Prone, MorkMovementMode::GettingUp] {
            let crawling = ActorState { mode, ..moving(true, 0.8) };
            assert_eq!(loudest(&NOISE, &crawling, &crawling, false), None, "{mode:?}");
            assert_eq!(loudest(&NOISE, &crawling, &crawling, true), Some(14.0), "{mode:?}: a build");
        }
    }

    #[test]
    fn a_landing_and_a_build_make_their_noises_whatever_the_speed() {
        let (still, falling) = (moving(true, 0.0), moving(false, 0.0));
        assert_eq!(loudest(&NOISE, &falling, &still, false), Some(10.0), "a landing, standing where it fell");
        assert_eq!(loudest(&NOISE, &still, &still, true), Some(14.0), "a build by a player standing still");
        assert_eq!(loudest(&NOISE, &still, &still, false), None, "standing still is silent");
        assert_eq!(loudest(&NOISE, &falling, &falling, false), None, "so is falling");
        assert_eq!(loudest(&NOISE, &falling, &moving(false, 5.0), false), None, "and moving through the air");
    }

    #[test]
    fn a_player_makes_the_loudest_of_what_it_does_in_a_tick() {
        let (running, falling) = (moving(true, 5.0), moving(false, 0.0));
        assert_eq!(loudest(&NOISE, &falling, &running, false), Some(10.0), "a landing on the run");
        assert_eq!(loudest(&NOISE, &running, &running, true), Some(14.0), "a build on the run");
    }

    #[test]
    fn a_noise_is_heard_within_its_radius_times_the_hearer_s_scale_and_not_a_centimetre_past_it() {
        let place = MorkPosition::of_voxel_centre([0, 70, 0]);
        let noise = Noise { source: ActorHandle { id: 0, generation: 1 }, place, radius_m: 6.0 };
        let at = |metres: f32| place.moved([metres, 0.0, 0.0]).expect("in world");
        assert!(noise.heard_from(&at(6.0 - 0.01), 1.0).is_some());
        assert!(noise.heard_from(&at(6.0 + 0.01), 1.0).is_none());
        assert!(noise.heard_from(&at(9.0 - 0.01), 1.5).is_some(), "a hearer with the scale hears farther");
        assert!(noise.heard_from(&at(9.0 + 0.01), 1.5).is_none());
        assert!(noise.heard_from(&at(3.0 + 0.01), 0.5).is_none(), "and one with less, not so far");
    }
}
