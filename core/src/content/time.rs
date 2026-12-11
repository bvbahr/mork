use std::collections::BTreeMap;

use serde::Deserialize;

use crate::content::Identified;
use crate::identity::IdentityHasher;
use crate::world::day::{Day, MAX_DAY_PHASES, Phase};

mod validate;

pub use validate::hour_ms;

/// `time.json`: how fast game time runs and how the day looks (DESIGN part 1 of slice/night).
/// Tuning only (D-2SMYAVH65PNJUJ37): nothing a world stores or generates depends on it, as a save
/// keeps the game time itself, so the full digest covers it and the structural one does not.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct TimeContent {
    /// The game time factor (D-ACRGUUGY43XFEXGW): game seconds per wall second,
    /// `1..=MAX_GAME_TIME_FACTOR`. A value of the game, so the game's composition sets it.
    pub game_time_factor: u32,
    pub day: DayContent,
}

/// The day cycle: when a new world starts and how the sky goes round the day.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct DayContent {
    /// The time of day a new world begins at, in hours (`hour_ms`).
    pub start_hour: f64,
    /// `2..=MAX_DAY_PHASES` phases at distinct times of day, keyed (D-KXNRJ3JUHPPXMNEZ), so they
    /// read sorted by key and no order of the source reaches the identity; the day sorts them by time.
    pub phases: BTreeMap<String, PhaseContent>,
}

/// The sky at one time of day; between two phases, in their order around the day, every value goes
/// linearly (`world::day`).
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PhaseContent {
    /// In hours (`hour_ms`).
    pub at_hour: f64,
    /// `0..=MAX_LIGHT`: the level sky light is perceived at, the moon's at night.
    pub sky_level: u8,
    /// `0..=sky_level`: the least level sky light is perceived at wherever any reaches, the sky's
    /// light scattered into sheltered places, so that only a place no sky light reaches is pitch
    /// black without a light (the owner's night-tune answer).
    pub sky_floor: u8,
    /// The backdrop, and what fog fades lit places toward, by their sky light.
    pub sky_colour: [u8; 3],
    /// The hue of sky light on faces and actors, of full value: its brightest channel is 255, so it
    /// changes the hue and never the level the picture is held to.
    pub light_colour: [u8; 3],
}

impl PhaseContent {
    fn phase(&self) -> Phase {
        let at_ms = hour_ms(self.at_hour).expect("a validated hour");
        Phase {
            at_ms,
            sky_level: self.sky_level,
            sky_floor: self.sky_floor,
            sky_colour: self.sky_colour,
            light_colour: self.light_colour,
        }
    }
}

impl TimeContent {
    /// The day, frozen and sorted, which both ends compute the time and the sky from.
    pub fn day(&self) -> Day {
        let mut phases = [Phase::default(); MAX_DAY_PHASES];
        for (at, phase) in phases.iter_mut().zip(self.day.phases.values()) {
            *at = phase.phase();
        }
        let start_ms = hour_ms(self.day.start_hour).expect("a validated hour");
        Day::new(self.game_time_factor, start_ms, &phases[..self.day.phases.len()])
    }
}

impl Identified for TimeContent {
    /// Hours are fed as the whole milliseconds the day runs on, so two texts of one time are one.
    fn feed_tunable(&self, into: &mut IdentityHasher) {
        let Self { game_time_factor, day: DayContent { start_hour, phases } } = self;
        into.u32(*game_time_factor);
        into.u32(hour_ms(*start_hour).expect("a validated hour"));
        into.texts(phases.keys().map(String::as_str));
        for phase in phases.values() {
            let PhaseContent { at_hour, sky_level, sky_floor, sky_colour, light_colour } = phase;
            into.u32(hour_ms(*at_hour).expect("a validated hour"));
            into.u32(u32::from(*sky_level));
            into.u32(u32::from(*sky_floor));
            sky_colour.iter().chain(light_colour).for_each(|channel| into.u32(u32::from(*channel)));
        }
    }
}

#[cfg(test)]
mod tests;
