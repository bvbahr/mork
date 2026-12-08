//! Presentation motion derived from replicated movement, independent of a figure's clip choices.
//! Facing and travel are distinct: a player can strafe or retreat without turning its whole body.

use crate::movement::{ActorState, heading_radians};

/// The instantaneous support state. Landing transitions belong to the figure's playback state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Support {
    Grounded,
    Rising,
    Falling,
}

/// What movement tells the composer, without selecting a clip or advancing a presentation clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    pub velocity: [f32; 3],
    /// Radians about +y, from +z toward +x, independent of the velocity.
    pub heading: f32,
    pub grounded: bool,
    /// The mob crowd's aggravated stance; player movement does not imply aggression.
    pub chasing: bool,
}

impl Motion {
    pub fn from_state(state: &ActorState) -> Self {
        Self { velocity: state.velocity, heading: heading_radians(state.yaw), grounded: state.grounded, chasing: false }
    }

    /// The scripted crowd's forward-only motion, not the replicated-player path.
    pub fn walking(speed: f32, heading: f32, chasing: bool) -> Option<Self> {
        if !(speed.is_finite() && speed >= 0.0 && heading.is_finite()) {
            return None;
        }
        let (sin, cos) = heading.sin_cos();
        Some(Self { velocity: [speed * sin, 0.0, speed * cos], heading, grounded: true, chasing })
    }

    pub fn is_valid(self) -> bool {
        self.heading.is_finite() && self.velocity.iter().all(|value| value.is_finite())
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
    fn replicas_derive_identical_motion_from_each_decoded_snapshot() {
        use crate::protocol::{ActorWire, ActorsHeader, actors_in, encode_actors};

        let stream = [
            ([0.0, 0.0, 0.0], true, 0),
            ([0.0, 0.0, 1.5], true, 0),
            ([0.0, 0.0, 5.0], true, 0),
            ([3.0, 4.0, 0.0], false, 16384),
            ([3.0, 0.0, 0.0], false, 16384),
            ([3.0, -4.0, 0.0], false, 16384),
            ([0.0, 0.0, -2.0], true, 0),
        ];
        for (tick, (velocity, grounded, yaw)) in (0u64..).zip(stream) {
            let actor = ActorWire {
                id: 1,
                incarnation: 0,
                kind: 0,
                state: ActorState { velocity, grounded, yaw, ..ActorState::default() },
            };
            let mut datagram = Vec::new();
            encode_actors(&mut datagram, &ActorsHeader { tick, ..ActorsHeader::default() }, &[actor]);
            let derive = || {
                let (header, mut actors) = actors_in(&datagram).expect("valid snapshot");
                let motion = Motion::from_state(&actors.next().expect("one actor").state);
                (header.tick, motion, motion.support())
            };
            assert_eq!(derive(), derive(), "replicas at tick {tick}");
            assert_eq!(derive().0, tick);
            assert_eq!(derive().1.grounded, grounded);
        }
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
