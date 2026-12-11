//! The client's now and its sky (DESIGN part 1 of slice/night): the newest server tick heard, and
//! the sky of that tick, which the picture draws exactly, with no extrapolation and no window.

use mork_core::world::day::{Day, Sky};

use crate::settings::srgb;

/// The newest server tick the client has heard of: the welcome's, then the highest that a `Tick`
/// datagram or an applied actors frame carried. A maximum over both datagrams, so losing either
/// alone leaves the other to carry the clock, and a late one never moves it back. Started afresh
/// by each welcome.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Clock {
    tick: u64,
}

impl Clock {
    /// The clock of a session the server welcomed at `tick`.
    pub const fn welcomed(tick: u64) -> Self {
        Self { tick }
    }

    /// A datagram carried `tick`.
    pub fn hear(&mut self, tick: u64) {
        self.tick = self.tick.max(tick);
    }

    pub const fn tick(&self) -> u64 {
        self.tick
    }
}

/// The sky the picture draws: the time of day it is at, its level and its floor in thousandths of a
/// level, unrounded, of which the sim perceives the whole levels (`Sky::sim_levels`), so that the
/// picture is never darker than the sim; and its colours, sRGB from 0 to 1.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MorkSky {
    /// Days since the world began.
    pub day: u64,
    pub ms_of_day: u32,
    pub level_thousandths: u32,
    /// The least level sky light is drawn at wherever any reaches.
    pub floor_thousandths: u32,
    /// The backdrop, and what fog fades lit places toward, by their sky light.
    pub sky_colour: [f32; 3],
    /// The hue of sky light, of full value.
    pub light_colour: [f32; 3],
}

impl MorkSky {
    /// The sky of `tick` of a sim at `tick_hz` whose tick 0 was at `at_start_ms` of game time.
    pub fn at(day: &Day, at_start_ms: u64, tick_hz: u32, tick: u64) -> Self {
        let time = day.time(at_start_ms, tick_hz, tick);
        Self::of(time.day, time.ms_of_day, day.sky(time.ms_of_day))
    }

    /// The sky a new world of `day` starts under, which a client draws before a welcome.
    pub fn at_start(day: &Day) -> Self {
        Self::of(0, day.start_ms(), day.sky(day.start_ms()))
    }

    fn of(day: u64, ms_of_day: u32, sky: Sky) -> Self {
        Self {
            day,
            ms_of_day,
            level_thousandths: sky.level_thousandths,
            floor_thousandths: sky.floor_thousandths,
            sky_colour: srgb(sky.sky_colour),
            light_colour: srgb(sky.light_colour),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A session's datagrams as they arrive: `Tick`s and actors frames, each the tick it carries.
    enum Heard {
        Tick(u64),
        Frame(u64),
    }

    fn clock_after(welcome: u64, heard: &[Heard]) -> Vec<u64> {
        let mut clock = Clock::welcomed(welcome);
        heard
            .iter()
            .map(|datagram| {
                match datagram {
                    Heard::Tick(tick) | Heard::Frame(tick) => clock.hear(*tick),
                }
                clock.tick()
            })
            .collect()
    }

    #[test]
    fn with_its_ticks_lost_the_clock_follows_the_actors_frames() {
        let heard = [Heard::Frame(11), Heard::Frame(12), Heard::Frame(13)];
        assert_eq!(clock_after(10, &heard), [11, 12, 13]);
    }

    #[test]
    fn with_its_actors_frames_lost_the_clock_follows_the_ticks() {
        let heard = [Heard::Tick(11), Heard::Tick(12), Heard::Tick(13)];
        assert_eq!(clock_after(10, &heard), [11, 12, 13]);
    }

    /// Nothing heard, the clock holds at the newest tick, as the remote actors do.
    #[test]
    fn with_both_lost_the_clock_holds_at_the_newest_tick_heard() {
        assert_eq!(clock_after(10, &[]), [] as [u64; 0]);
        assert_eq!(Clock::welcomed(10).tick(), 10);
        let heard = [Heard::Tick(11), Heard::Frame(12)];
        assert_eq!(clock_after(10, &heard), [11, 12]);
    }

    /// Datagrams travel apart: a late one, of either kind, never moves the clock back.
    #[test]
    fn out_of_order_the_clock_never_steps_back() {
        let heard = [Heard::Frame(14), Heard::Tick(12), Heard::Tick(15), Heard::Frame(13), Heard::Tick(9)];
        assert_eq!(clock_after(10, &heard), [14, 14, 15, 15, 15]);
    }
}
