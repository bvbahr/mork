//! Who steps: the base set's kinds, a player that can do everything there is, and odd ones from the smallest body to the
//! largest at any rate of ticks.

use mork_core::content::{MorkClimbing, MorkFlight, MorkHabitus, MorkLying, MorkProne};
use mork_core::movement::facets::{Limit, METRE, Reach, walks_on_facets};

use crate::drawn::Rng;

/// The base set's limit, 50 degrees.
const FIFTY: u32 = 93_080;

const NO_FLIGHT: MorkFlight = MorkFlight { able: 0, speed: 0.0, climb_speed: 0.0, acceleration: 0.0 };

pub const PLAYER: MorkHabitus = MorkHabitus {
    walk_speed: 5.0,
    ground_acceleration: 40.0,
    air_acceleration: 8.0,
    gravity: 24.0,
    jump_speed: 8.0,
    terminal_speed: 50.0,
    step_height: 0.6,
    radius: 0.3,
    height: 1.8,
    eye_height: 1.708,
    reach: 5.0,
    flight: MorkFlight { able: 1, speed: 10.0, climb_speed: 6.0, acceleration: 30.0 },
    fly_through: MorkFlight { able: 1, speed: 20.0, climb_speed: 12.0, acceleration: 60.0 },
    climbing: MorkClimbing { able: 1, speed: 1.5, climb_speed: 2.0, acceleration: 20.0, reach: 0.5 },
    lying: MorkLying { able: 1, eye_height: 0.35 },
    prone: MorkProne { able: 1, speed: 1.2, acceleration: 12.0, down_s: 0.4, up_s: 0.6 },
};

const BOGLING: MorkHabitus = MorkHabitus {
    walk_speed: 2.8,
    ground_acceleration: 30.0,
    air_acceleration: 4.0,
    jump_speed: 6.0,
    radius: 0.35,
    eye_height: 1.6,
    reach: 1.5,
    flight: NO_FLIGHT,
    fly_through: NO_FLIGHT,
    climbing: MorkClimbing { able: 0, speed: 0.0, climb_speed: 0.0, acceleration: 0.0, reach: 0.0 },
    lying: MorkLying { able: 0, eye_height: 0.0 },
    prone: MorkProne { able: 0, speed: 0.0, acceleration: 0.0, down_s: 0.0, up_s: 0.0 },
    ..PLAYER
};

pub const ZOMBIE: MorkHabitus = MorkHabitus { walk_speed: 3.0, height: 1.48, eye_height: 1.34, ..BOGLING };

const GOREHORN: MorkHabitus = MorkHabitus {
    walk_speed: 1.4,
    ground_acceleration: 20.0,
    air_acceleration: 2.0,
    jump_speed: 4.0,
    radius: 0.5,
    height: 2.2,
    eye_height: 1.95,
    reach: 2.0,
    ..BOGLING
};

/// The kinds of the base set at its rate and limit.
pub fn of_the_set(r: &mut Rng) -> (MorkHabitus, u32, u32) {
    (r.one(&[PLAYER, PLAYER, ZOMBIE, ZOMBIE, GOREHORN, BOGLING]), 30, FIFTY)
}

pub fn reach(habitus: &MorkHabitus, tick_hz: u32, limit: u32) -> Option<Reach> {
    habitus.validate().ok()?;
    habitus.validate_against_tick(tick_hz).ok()?;
    walks_on_facets("a kind", habitus, tick_hz, Limit::new(limit)?).ok()
}

/// A kind that may walk on facets and has hardly anything of the base set's.
pub fn odd(r: &mut Rng) -> (MorkHabitus, u32, u32) {
    loop {
        let height = r.one(&[0.1, 0.37, 0.9, 1.0, 1.48, 1.8, 2.2, 3.25 - 1573.0 / METRE as f32, 3.9, 4.0]);
        let radius = r.one(&[0.05, 0.11, 0.25, 0.3, 5.0 / 16.0, 0.35, 0.5, 0.77, 1.0, 1.4, 2.0]);
        let speed = |r: &mut Rng, most: f32| most * (r.to(1 << 20) + 1) as f32 / (1 << 20) as f32;
        let slow = r.one(&[1.0, 1.0, 0.3, 0.1]);
        let habitus = MorkHabitus {
            walk_speed: slow * speed(r, 8.0),
            ground_acceleration: r.one(&[1000.0, 40.0, 5.0]),
            air_acceleration: r.one(&[1000.0, 8.0, 2.0, 0.0]),
            gravity: r.one(&[24.0, 24.0, 9.81, 200.0]),
            jump_speed: slow * r.one(&[0.0, 4.0, 6.0, 8.0, 12.0]),
            terminal_speed: slow * r.one(&[50.0, 30.0, 10.0, 64.0]),
            step_height: r.one(&[0.0, 0.3, 0.499_99, 0.5, 0.6, 1.1, height / 2.0]).min(height / 2.0),
            radius,
            height,
            eye_height: height * 0.9,
            reach: r.one(&[0.5, 1.5, 3.0]),
            flight: PLAYER.flight,
            fly_through: PLAYER.fly_through,
            climbing: MorkClimbing {
                able: 1,
                speed: r.one(&[1.5, 0.3, 4.0]),
                climb_speed: r.one(&[2.0, 0.5, 6.0]),
                acceleration: r.one(&[20.0, 1000.0, 3.0]),
                reach: r.one(&[0.5, 0.0, 1.0, 0.2]),
            },
            lying: MorkLying { able: 1, eye_height: height * 0.9 },
            prone: PLAYER.prone,
        };
        let habitus = MorkHabitus {
            flight: if r.to(2) == 0 {
                NO_FLIGHT
            } else {
                MorkFlight { speed: 3.0, climb_speed: 2.0, ..habitus.flight }
            },
            fly_through: if r.to(2) == 0 { NO_FLIGHT } else { habitus.fly_through },
            climbing: if r.to(3) == 0 { BOGLING.climbing } else { habitus.climbing },
            ..habitus
        };
        let parts = if habitus.lying.eye_height > 0.25 && habitus.walk_speed >= PLAYER.prone.speed {
            habitus
        } else {
            MorkHabitus { lying: BOGLING.lying, prone: BOGLING.prone, ..habitus }
        };
        let tick_hz = r.one(&[30, 30, 30, 10, 20, 60, 120, 1000]);
        let limit = r.one(&[FIFTY, FIFTY, 0, 7, 21_845, 65_536, Limit::MOST_SQUARED_TANGENT]);
        if reach(&parts, tick_hz, limit).is_some() {
            return (parts, tick_hz, limit);
        }
    }
}
