//! Presentation motion derived from replicated movement, independent of a figure's clip choices.
//! Facing and travel are distinct: a player can strafe or retreat without turning its whole body, and the body is
//! distinct from the look: a climber faces its wall whichever way it looks.

use crate::movement::{ActorState, MorkMovementMode, heading_radians, pitch_radians};

/// The instantaneous support state. Landing transitions belong to the figure's playback state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Support {
    #[default]
    Grounded,
    Rising,
    Falling,
}

/// What movement tells the composer, without selecting a clip or advancing a presentation clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    pub velocity: [f32; 3],
    /// Radians about +y, from +z toward +x, independent of the velocity: the way the actor looks.
    pub heading: f32,
    /// The heading the body turns to apart from the look, in the same radians: a climber's wall. `None` while the
    /// body faces the way it looks, as a climber does whose wall is not known.
    pub body_heading: Option<f32>,
    /// Whether it climbs: its travel is up and down its wall, which its legs do not turn to.
    pub climbing: bool,
    /// Radians above level the actor looks, at most a quarter turn either way; level for the crowd.
    pub pitch: f32,
    pub grounded: bool,
    /// A mob's aggravated stance; movement alone does not imply aggression.
    pub chasing: bool,
}

impl Motion {
    pub fn from_state(state: &ActorState) -> Self {
        Self {
            velocity: state.velocity,
            heading: heading_radians(state.yaw),
            body_heading: state.ladder.map(|facing| heading_radians(facing.yaw())),
            climbing: state.mode == MorkMovementMode::Climb,
            pitch: pitch_radians(state.pitch),
            grounded: state.grounded,
            chasing: false,
        }
    }

    /// The scripted crowd's forward-only motion, not the replicated-player path.
    pub fn walking(speed: f32, heading: f32, chasing: bool) -> Option<Self> {
        if !(speed.is_finite() && speed >= 0.0 && heading.is_finite()) {
            return None;
        }
        let (sin, cos) = heading.sin_cos();
        Some(Self {
            velocity: [speed * sin, 0.0, speed * cos],
            heading,
            body_heading: None,
            climbing: false,
            pitch: 0.0,
            grounded: true,
            chasing,
        })
    }

    pub fn is_valid(self) -> bool {
        self.heading.is_finite()
            && self.body_heading.is_none_or(f32::is_finite)
            && self.pitch.abs() <= std::f32::consts::FRAC_PI_2
            && self.velocity.iter().all(|value| value.is_finite())
    }

    pub fn speed(self) -> f64 {
        // Widen before hypot: finite f32 components can have a magnitude beyond f32's range.
        f64::from(self.velocity[0]).hypot(f64::from(self.velocity[2]))
    }

    pub fn support(self) -> Support {
        if self.grounded {
            Support::Grounded
        } else if self.velocity[1] > 0.0 {
            Support::Rising
        } else {
            Support::Falling
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::movement::MAX_PITCH;

    #[test]
    fn replicated_motion_keeps_travel_separate_from_facing() {
        for velocity in [[3.0, 0.0, 0.0], [0.0, 0.0, -3.0], [0.0, 4.0, 0.0]] {
            let motion = Motion::from_state(&ActorState { velocity, yaw: 0, ..ActorState::default() });
            assert_eq!(motion.velocity, velocity);
            assert_eq!(motion.heading, 0.0);
            assert!(!motion.chasing);
        }
    }

    #[test]
    fn replicated_motion_carries_the_pitch_and_the_crowd_looks_level() {
        let up = Motion::from_state(&ActorState { pitch: MAX_PITCH, ..ActorState::default() });
        assert_eq!(up.pitch, std::f32::consts::FRAC_PI_2);
        assert!(up.is_valid());
        let down = Motion::from_state(&ActorState { pitch: -MAX_PITCH / 2, ..ActorState::default() });
        assert_eq!(down.pitch, -std::f32::consts::FRAC_PI_4);
        assert_eq!(Motion::walking(1.0, 0.0, false).expect("valid crowd input").pitch, 0.0);
        assert!(!Motion { pitch: f32::NAN, ..up }.is_valid());
        assert!(!Motion { pitch: 2.0, ..up }.is_valid());
    }

    #[test]
    fn a_climber_s_body_turns_to_its_ladder_where_known_and_any_other_s_to_its_look() {
        use crate::world::block::Facing;

        for facing in Facing::all() {
            let state =
                ActorState { mode: MorkMovementMode::Climb, ladder: Some(facing), yaw: 0, ..ActorState::default() };
            let motion = Motion::from_state(&state);
            assert_eq!(motion.body_heading, Some(heading_radians(facing.yaw())));
            assert_eq!(motion.heading, 0.0, "the look is the yaw's");
            assert!(motion.climbing && motion.is_valid());
        }
        let unknown = Motion::from_state(&ActorState { mode: MorkMovementMode::Climb, ..ActorState::default() });
        assert_eq!((unknown.body_heading, unknown.climbing), (None, true), "a wall not known, faced to the look");
        let walker = Motion::from_state(&ActorState::default());
        assert_eq!((walker.body_heading, walker.climbing), (None, false));
        let crowd = Motion::walking(1.0, 0.5, false).expect("valid crowd input");
        assert_eq!((crowd.body_heading, crowd.climbing), (None, false));
        assert!(!Motion { body_heading: Some(f32::NAN), ..Motion::from_state(&ActorState::default()) }.is_valid());
    }

    #[test]
    fn support_uses_ground_contact_and_vertical_velocity_not_horizontal_speed() {
        for (grounded, vertical, expected) in [
            (true, 0.0, Support::Grounded),
            (false, 4.0, Support::Rising),
            (false, 0.0, Support::Falling),
            (false, -4.0, Support::Falling),
        ] {
            let motion =
                Motion::from_state(&ActorState { grounded, velocity: [3.0, vertical, 4.0], ..ActorState::default() });
            assert_eq!(motion.support(), expected);
            assert_eq!(motion.speed(), 5.0);
        }
    }

    #[test]
    fn crowd_input_refuses_invalid_numbers() {
        for speed in [-1.0, f32::NAN, f32::INFINITY] {
            assert!(Motion::walking(speed, 0.0, false).is_none());
        }
        assert!(Motion::walking(1.0, f32::NAN, false).is_none());
        let motion = Motion::walking(2.0, 0.0, true).expect("valid crowd input");
        assert_eq!(motion.velocity, [0.0, 0.0, 2.0]);
        assert_eq!(motion.support(), Support::Grounded);
        assert!(motion.chasing);
    }

    #[test]
    fn finite_components_have_a_finite_speed() {
        let mut motion =
            Motion::from_state(&ActorState { velocity: [f32::MAX, 0.0, f32::MAX], ..ActorState::default() });
        assert!(motion.is_valid());
        assert!(motion.speed().is_finite());
        motion.velocity[1] = f32::NAN;
        assert!(!motion.is_valid());
    }
}
