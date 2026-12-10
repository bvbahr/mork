use super::{PhaseContent, TimeContent};
use crate::content::{Content, SharedFile, between, validate_entry_key, within};
use crate::world::day::{MAX_DAY_PHASES, MAX_GAME_TIME_FACTOR, MS_PER_DAY};
use crate::world::light::MAX_LIGHT;

impl Content for TimeContent {
    const FILE: &'static str = "time.json";
    type Kind = SharedFile;

    fn validate(&self) -> Result<(), String> {
        within("game_time_factor", self.game_time_factor, MAX_GAME_TIME_FACTOR)?;
        validate_hour("day.start_hour", self.day.start_hour)?;
        between("day.phases", self.day.phases.len(), 2, MAX_DAY_PHASES)?;
        let mut times: Vec<(u32, &str)> = Vec::with_capacity(self.day.phases.len());
        for (key, phase) in &self.day.phases {
            validate_entry_key("day phase", key)?;
            validate_phase(phase).map_err(|why| format!("day phase {key}: {why}"))?;
            times.push((hour_ms(phase.at_hour)?, key));
        }
        times.sort_unstable();
        match times.windows(2).find(|pair| pair[0].0 == pair[1].0) {
            Some(pair) => Err(format!("day phases {} and {} are at one time of day", pair[0].1, pair[1].1)),
            None => Ok(()),
        }
    }
}

fn validate_phase(phase: &PhaseContent) -> Result<(), String> {
    validate_hour("at_hour", phase.at_hour)?;
    between("sky_level", phase.sky_level, 0, MAX_LIGHT)?;
    if phase.light_colour.contains(&u8::MAX) {
        Ok(())
    } else {
        Err(format!("light_colour {:?} is not of full value: none of its channels is 255", phase.light_colour))
    }
}

fn validate_hour(what: &str, hour: f64) -> Result<(), String> {
    hour_ms(hour).map(drop).map_err(|why| format!("{what} {why}"))
}

/// `hour` as the whole milliseconds into the day it names, rounded, or why it names none: as written
/// and once rounded it is at least 0 and under 24 hours, so that neither an hour just before
/// midnight nor one just below 0 rounds into the day.
pub fn hour_ms(hour: f64) -> Result<u32, String> {
    let ms = (hour * 3_600_000.0).round();
    if (0.0..24.0).contains(&hour) && (0.0..f64::from(MS_PER_DAY)).contains(&ms) {
        // Whole and within a u32, so exact.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        Ok(ms as u32)
    } else {
        Err(format!("{hour} is no time of day: 0 <= hours < 24"))
    }
}
