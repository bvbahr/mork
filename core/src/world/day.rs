//! The time of day (DESIGN part 1 of slice/night): game time as a closed form of the server's tick
//! number, and the sky of a time of day, in integers only, so that a client and a server of any
//! build and platform compute the same level at the same tick (D-276Z5EFVMZJ73CIW's integer rule,
//! for the reason it has for worldgen: two peers compute it apart and must agree).
//!
//! The content (`time.json`) gives the game time factor (D-ACRGUUGY43XFEXGW), the time of day a world
//! starts at and the day's phases; `Day` is that, frozen and sorted, so a pump reads it without
//! allocating (D-PSG42SGCEEZ762OS).

use super::light::{MAX_LIGHT, SkyLevels};

/// Game milliseconds in a day.
pub const MS_PER_DAY: u32 = 86_400_000;

/// The most phases a day has: a bound of the mechanism, which sizes the frozen day.
pub const MAX_DAY_PHASES: usize = 16;

/// The most game seconds a wall second may be (a game day a real minute): a bound of the mechanism,
/// which keeps a day of `u64::MAX` ticks within a `u64` (`GameTime::of`).
pub const MAX_GAME_TIME_FACTOR: u32 = 1440;

/// Thousandths of a level, the fixed point a sky's level is interpolated in.
pub const LEVEL_THOUSANDTHS: u32 = 1000;

/// One phase of the day: at `at_ms` into it, the sky is exactly this; between two phases every
/// value goes linearly.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Phase {
    pub at_ms: u32,
    /// `0..=MAX_LIGHT`: the level sky light is perceived at.
    pub sky_level: u8,
    /// `0..=sky_level`: the least level sky light is perceived at wherever any reaches.
    pub sky_floor: u8,
    /// The backdrop, and what fog fades lit places toward, by their sky light.
    pub sky_colour: [u8; 3],
    /// The hue of sky light, of full value: its brightest channel is 255.
    pub light_colour: [u8; 3],
}

/// The time of day at a tick: which day since the world began, and how far into it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameTime {
    pub day: u64,
    pub ms_of_day: u32,
}

impl GameTime {
    /// `game_ms` split into days: the only narrowing of it, and exact, since `u64::MAX` ticks at
    /// `MAX_GAME_TIME_FACTOR` and one tick a second, after the most a start can be, is under
    /// `u64::MAX` days.
    pub fn of(game_ms: u128) -> Self {
        let per_day = u128::from(MS_PER_DAY);
        Self {
            day: u64::try_from(game_ms / per_day).expect("a bounded day count fits a u64"),
            ms_of_day: u32::try_from(game_ms % per_day).expect("under a day"),
        }
    }
}

/// The sky at a time of day: its level and its floor in thousandths, unrounded, which the picture
/// draws, and its colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sky {
    pub level_thousandths: u32,
    pub floor_thousandths: u32,
    pub sky_colour: [u8; 3],
    pub light_colour: [u8; 3],
}

impl Sky {
    /// The levels the sim perceives by (`light::perceived`): the thousandths rounded down, so that
    /// the picture, drawing them unrounded, is never darker than the sim.
    pub fn sim_levels(&self) -> SkyLevels {
        let whole = |thousandths: u32| u8::try_from(thousandths / LEVEL_THOUSANDTHS).expect("at most MAX_LIGHT");
        SkyLevels { level: whole(self.level_thousandths), floor: whole(self.floor_thousandths) }
    }
}

/// The day of the content: the game time factor, the time of day a new world starts at and the phases,
/// sorted by their time. Made from content that held its rules (`TimeContent::day`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Day {
    game_time_factor: u32,
    start_ms: u32,
    phases: [Phase; MAX_DAY_PHASES],
    count: usize,
}

impl Day {
    /// The day of `phases`, in any order.
    ///
    /// # Panics
    /// Unless the values are what `time.json` validates: a factor in `1..=MAX_GAME_TIME_FACTOR`, the
    /// start and every phase within the day, `2..=MAX_DAY_PHASES` phases at distinct times, every
    /// level at most `MAX_LIGHT`, every floor at most its level and every light colour of full value.
    pub fn new(game_time_factor: u32, start_ms: u32, phases: &[Phase]) -> Self {
        assert!((1..=MAX_GAME_TIME_FACTOR).contains(&game_time_factor), "factor {game_time_factor}");
        assert!(start_ms < MS_PER_DAY, "start {start_ms}");
        assert!((2..=MAX_DAY_PHASES).contains(&phases.len()), "{} phases", phases.len());
        let mut sorted = [Phase::default(); MAX_DAY_PHASES];
        sorted[..phases.len()].copy_from_slice(phases);
        sorted[..phases.len()].sort_unstable_by_key(|phase| phase.at_ms);
        for (k, phase) in sorted[..phases.len()].iter().enumerate() {
            assert!(phase.at_ms < MS_PER_DAY && phase.sky_level <= MAX_LIGHT, "{phase:?}");
            assert!(phase.sky_floor <= phase.sky_level, "{phase:?}");
            assert!(phase.light_colour.contains(&u8::MAX), "{phase:?}");
            assert!(k == 0 || sorted[k - 1].at_ms < phase.at_ms, "two phases at {}", phase.at_ms);
        }
        Self { game_time_factor, start_ms, phases: sorted, count: phases.len() }
    }

    pub fn game_time_factor(&self) -> u32 {
        self.game_time_factor
    }

    /// The time of day a new world begins at, its game time at tick 0 until a save says otherwise.
    pub fn start_ms(&self) -> u32 {
        self.start_ms
    }

    pub fn phases(&self) -> &[Phase] {
        &self.phases[..self.count]
    }

    /// The game milliseconds at `tick` of a sim at `tick_hz` whose tick 0 was at `at_start_ms`: a
    /// closed form of the tick number, nothing summed tick by tick, so no remainder is lost. A tick
    /// numbers wall-clock periods, skipped ones included, so a sim that skips a period skips its
    /// game time with it.
    pub fn game_ms(&self, at_start_ms: u64, tick_hz: u32, tick: u64) -> u128 {
        assert!(tick_hz > 0, "a sim ticks");
        u128::from(at_start_ms) + u128::from(tick) * u128::from(self.game_time_factor) * 1000 / u128::from(tick_hz)
    }

    /// `game_ms` as a time of day.
    pub fn time(&self, at_start_ms: u64, tick_hz: u32, tick: u64) -> GameTime {
        GameTime::of(self.game_ms(at_start_ms, tick_hz, tick))
    }

    /// The sky at `ms_of_day`: between the phase at or before it and the next, around the day.
    pub fn sky(&self, ms_of_day: u32) -> Sky {
        assert!(ms_of_day < MS_PER_DAY, "{ms_of_day} is within a day");
        let phases = self.phases();
        // The last phase at or before the time; before the first, the day's last, from yesterday.
        let from = phases.iter().rposition(|phase| phase.at_ms <= ms_of_day).unwrap_or(phases.len() - 1);
        let (a, b) = (phases[from], phases[(from + 1) % phases.len()]);
        let around = |later: u32, earlier: u32| (later + MS_PER_DAY - earlier) % MS_PER_DAY;
        let span = u64::from(around(b.at_ms, a.at_ms));
        let into = u64::from(around(ms_of_day, a.at_ms));
        let rest = span - into;
        let thousandths = |level: u8| u64::from(level) * u64::from(LEVEL_THOUSANDTHS);
        let mixed = |a: u8, b: u8| {
            let mixed = (thousandths(a) * rest + thousandths(b) * into) / span;
            u32::try_from(mixed).expect("at most MAX_LIGHT thousandths")
        };
        let channel = |a: u8, b: u8| {
            let mixed = (u64::from(a) * rest + u64::from(b) * into + span / 2) / span;
            u8::try_from(mixed).expect("between two channels")
        };
        let mix = |a: [u8; 3], b: [u8; 3]| [0, 1, 2].map(|k| channel(a[k], b[k]));
        Sky {
            level_thousandths: mixed(a.sky_level, b.sky_level),
            floor_thousandths: mixed(a.sky_floor, b.sky_floor),
            sky_colour: mix(a.sky_colour, b.sky_colour),
            light_colour: full_value(mix(a.light_colour, b.light_colour)),
        }
    }

    /// The sky at `tick` (`time`, then `sky`).
    pub fn sky_at(&self, at_start_ms: u64, tick_hz: u32, tick: u64) -> Sky {
        self.sky(self.time(at_start_ms, tick_hz, tick).ms_of_day)
    }
}

/// `colour` scaled so its brightest channel is 255, its hue kept: two colours of full value mix to
/// one that need not be (red and blue meet at (127, 0, 127)), and a light colour changes hue, never
/// the level. The brightest channel of a mix of two full-value colours is never 0.
fn full_value(colour: [u8; 3]) -> [u8; 3] {
    let most = u32::from(*colour.iter().max().expect("three channels"));
    assert!(most > 0, "a mix of full-value colours is lit");
    colour.map(|c| u8::try_from((u32::from(c) * 255 + most / 2) / most).expect("at most 255"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: u32 = 3_600_000;
    const WHITE: [u8; 3] = [255, 255, 255];
    const NIGHT_SKY: [u8; 3] = [10, 13, 18];
    const MOON: [u8; 3] = [190, 213, 255];
    const DAY_SKY: [u8; 3] = [150, 185, 225];

    fn phase(hour: u32, sky_level: u8, sky_colour: [u8; 3], light_colour: [u8; 3]) -> Phase {
        Phase { at_ms: hour * HOUR, sky_level, sky_floor: 0, sky_colour, light_colour }
    }

    /// The base set's day, as `mork.day-cycle` has it.
    fn base_day(factor: u32) -> Day {
        let floored = |sky_floor: u8, phase: Phase| Phase { sky_floor, ..phase };
        Day::new(
            factor,
            19 * HOUR,
            &[
                floored(1, phase(7, 15, DAY_SKY, WHITE)),
                floored(2, phase(5, 4, NIGHT_SKY, MOON)),
                floored(2, Phase { at_ms: 20 * HOUR + HOUR / 2, ..phase(0, 4, NIGHT_SKY, MOON) }),
                floored(1, phase(18, 15, DAY_SKY, WHITE)),
            ],
        )
    }

    /// Game time as a sim that adds each tick's share in whole milliseconds, carrying the remainder,
    /// would count it.
    fn carried(day: &Day, at_start_ms: u64, tick_hz: u32, ticks: u64) -> u128 {
        let (mut ms, mut remainder) = (u128::from(at_start_ms), 0u128);
        let per_tick = u128::from(day.game_time_factor()) * 1000;
        for _ in 0..ticks {
            remainder += per_tick;
            ms += remainder / u128::from(tick_hz);
            remainder %= u128::from(tick_hz);
        }
        ms
    }

    #[test]
    fn game_time_is_a_closed_form_of_the_tick_that_loses_no_remainder() {
        for (factor, tick_hz) in [(8, 30), (7, 30), (1, 7), (1440, 1), (13, 60)] {
            let day = base_day(factor);
            let at_start = u64::from(day.start_ms());
            for ticks in [0, 1, 2, 29, 30, 31, 1000, 4321] {
                assert_eq!(day.game_ms(at_start, tick_hz, ticks), carried(&day, at_start, tick_hz, ticks), "{factor}");
            }
        }
    }

    /// A sim that skips a period numbers the next tick past it, so its game time skips with it: game
    /// time is the tick's, whichever ticks came before.
    #[test]
    fn a_skipped_period_skips_its_game_time() {
        let day = base_day(8);
        // Tick 100 never ran: 101 is two periods after 99, 16 000 game ms over 30 periods a second.
        assert_eq!(day.game_ms(0, 30, 101) - day.game_ms(0, 30, 99), 533);
        assert_eq!(day.game_ms(0, 30, 101), carried(&day, 0, 30, 101));
    }

    #[test]
    fn every_tick_a_u64_counts_fits_at_the_largest_factor_and_the_slowest_rate() {
        let day = base_day(MAX_GAME_TIME_FACTOR);
        let time = day.time(u64::MAX, 1, u64::MAX);
        let ms = u128::from(u64::MAX) + u128::from(u64::MAX) * 1_440_000;
        assert_eq!(time.day, u64::try_from(ms / u128::from(MS_PER_DAY)).expect("fits"));
        assert_eq!(u128::from(time.ms_of_day), ms % u128::from(MS_PER_DAY));
    }

    #[test]
    fn the_day_turns_at_midnight_and_wraps_between_its_last_and_first_phases() {
        let day = base_day(8);
        assert_eq!(GameTime::of(u128::from(MS_PER_DAY) - 1), GameTime { day: 0, ms_of_day: MS_PER_DAY - 1 });
        assert_eq!(GameTime::of(u128::from(MS_PER_DAY)), GameTime { day: 1, ms_of_day: 0 });
        // From night (20:30) to dawn (05:00) the level holds through midnight, either side.
        for ms in [20 * HOUR + HOUR / 2, MS_PER_DAY - 1, 0, 3 * HOUR, 5 * HOUR] {
            let night =
                Sky { level_thousandths: 4000, floor_thousandths: 2000, sky_colour: NIGHT_SKY, light_colour: MOON };
            assert_eq!(day.sky(ms), night);
        }
        // Across midnight between two phases of different levels, the mix is one line, the floor's too.
        let wrapped =
            Day::new(1, 0, &[Phase { sky_floor: 2, ..phase(22, 2, NIGHT_SKY, MOON) }, phase(2, 6, NIGHT_SKY, MOON)]);
        assert_eq!(wrapped.sky(0).level_thousandths, 4000);
        assert_eq!(wrapped.sky(23 * HOUR).level_thousandths, 3000);
        assert_eq!(wrapped.sky(HOUR).level_thousandths, 5000);
        assert_eq!(wrapped.sky(23 * HOUR + 1).level_thousandths, 3000, "a thousandth takes 14 400 ms, rounded down");
        assert_eq!([0, 23 * HOUR, HOUR].map(|ms| wrapped.sky(ms).floor_thousandths), [1000, 1500, 500]);
    }

    #[test]
    fn the_sim_levels_are_the_thousandths_rounded_down() {
        let day = base_day(8);
        // Dusk, 18:00 to 20:30, falls 11 levels in 9 000 000 ms.
        let sky = day.sky(18 * HOUR + 1);
        assert_eq!(sky.level_thousandths, 14_999);
        assert_eq!(sky.sim_levels(), SkyLevels { level: 14, floor: 1 });
        assert_eq!(day.sky(18 * HOUR).sim_levels().level, 15);
        assert_eq!(day.sky(20 * HOUR + HOUR / 2).sim_levels(), SkyLevels { level: 4, floor: 2 });
        let rising =
            Day::new(1, 0, &[phase(0, 4, NIGHT_SKY, MOON), Phase { sky_floor: 3, ..phase(2, 4, NIGHT_SKY, MOON) }]);
        assert_eq!(rising.sky(HOUR + 1).sim_levels().floor, 1, "1500 thousandths, rounded down");
    }

    /// Two full-value colours of different brightest channels meet at one of lower value, which the mix
    /// scales back to full value, keeping its hue.
    #[test]
    fn a_mixed_light_colour_is_of_full_value() {
        let red_to_blue = Day::new(1, 0, &[phase(0, 0, NIGHT_SKY, [255, 0, 0]), phase(2, 0, NIGHT_SKY, [0, 0, 255])]);
        assert_eq!(red_to_blue.sky(HOUR).light_colour, [255, 0, 255]);
        let green_to_red = Day::new(1, 0, &[phase(0, 0, NIGHT_SKY, [0, 255, 0]), phase(4, 0, NIGHT_SKY, [255, 0, 0])]);
        // A quarter of the way: (64, 191, 0) scaled by 255 / 191.
        assert_eq!(green_to_red.sky(HOUR).light_colour, [85, 255, 0]);
        // A sky colour is a backdrop, mixed as it is.
        let dimming = Day::new(1, 0, &[phase(0, 0, [200, 100, 0], WHITE), phase(2, 0, [0, 0, 0], WHITE)]);
        assert_eq!(dimming.sky(HOUR).sky_colour, [100, 50, 0]);
    }

    /// The base day at its turning points and between them, pinned: a change to the arithmetic moves
    /// every peer's sky, so it shows here.
    #[test]
    fn the_base_day_is_pinned() {
        let day = base_day(8);
        let table = [
            (0, 4000, 2000, NIGHT_SKY, MOON),
            (5 * HOUR, 4000, 2000, NIGHT_SKY, MOON),
            (6 * HOUR, 9500, 1500, [80, 99, 122], [223, 234, 255]),
            (7 * HOUR, 15000, 1000, DAY_SKY, WHITE),
            (12 * HOUR, 15000, 1000, DAY_SKY, WHITE),
            (19 * HOUR, 10600, 1400, [94, 116, 142], [229, 238, 255]),
            (20 * HOUR, 6200, 1800, [38, 47, 59], [203, 221, 255]),
            (20 * HOUR + HOUR / 2, 4000, 2000, NIGHT_SKY, MOON),
            (MS_PER_DAY - 1, 4000, 2000, NIGHT_SKY, MOON),
        ];
        for (ms, level_thousandths, floor_thousandths, sky_colour, light_colour) in table {
            let sky = Sky { level_thousandths, floor_thousandths, sky_colour, light_colour };
            assert_eq!(day.sky(ms), sky, "{ms}");
        }
        // Full night comes 11 min 15 s of wall time after a 19:00 start at 8×.
        let at_start = u64::from(day.start_ms());
        assert_eq!(day.sky_at(at_start, 30, 30 * 675).sim_levels().level, 4);
        assert!(day.sky_at(at_start, 30, 30 * 674).level_thousandths > 4000);
    }
}
