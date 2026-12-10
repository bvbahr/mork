use serde_json::{Value, json};

use super::*;
use crate::content::shared::parse_alone;
use crate::content::tests_support::{base_shared, test_shared};
use crate::world::day::{MAX_GAME_TIME_FACTOR, MS_PER_DAY};

/// A day of two phases at 6 and 18, the second's values changed by `change`.
fn time(change: impl FnOnce(&mut Value)) -> Result<TimeContent, String> {
    let phase = |at_hour: f64, sky_level: u8| json!({ "at_hour": at_hour, "sky_level": sky_level, "sky_floor": 1, "sky_colour": [1, 2, 3], "light_colour": [255, 200, 100] });
    let mut value = json!({
        "game_time_factor": 8,
        "day": { "start_hour": 19, "phases": { "t:dawn": phase(6.0, 15), "t:dusk": phase(18.0, 4) } },
    });
    change(&mut value);
    parse_alone::<TimeContent>(&value.to_string())
}

fn refusal(change: impl FnOnce(&mut Value)) -> String {
    time(change).expect_err("a rule is broken")
}

#[test]
fn the_shipped_days_hold_their_rules() {
    for shared in [test_shared(), &base_shared()] {
        let day = shared.time().day();
        assert_eq!(day.phases().len(), shared.time().day.phases.len());
        assert!(day.phases().is_sorted_by_key(|phase| phase.at_ms));
    }
    assert!(time(|_| {}).is_ok());
}

/// Every refusal names the value and where it is; the load names the file (`shared::next`).
#[test]
fn a_time_out_of_its_bounds_is_refused_with_its_key_and_value() {
    let factor = |factor: u32| refusal(|time| time["game_time_factor"] = factor.into());
    assert_eq!(factor(0), format!("game_time_factor 0 is outside 1..={MAX_GAME_TIME_FACTOR}"));
    assert_eq!(factor(1441), format!("game_time_factor 1441 is outside 1..={MAX_GAME_TIME_FACTOR}"));
    let start = refusal(|time| time["day"]["start_hour"] = 24.into());
    assert_eq!(start, "day.start_hour 24 is no time of day: 0 <= hours < 24");
    let before = refusal(|time| time["day"]["phases"]["t:dusk"]["at_hour"] = (-0.5).into());
    assert_eq!(before, "day phase t:dusk: at_hour -0.5 is no time of day: 0 <= hours < 24");
    // Within a day as written, a day once rounded to the millisecond.
    let rounded = refusal(|time| time["day"]["phases"]["t:dusk"]["at_hour"] = 23.999_999_99.into());
    assert_eq!(rounded, "day phase t:dusk: at_hour 23.99999999 is no time of day: 0 <= hours < 24");
    assert_eq!(hour_ms(23.999_999), Ok(MS_PER_DAY - 4));
    // Below midnight as written, though it rounds to 0.
    let negative = refusal(|time| time["day"]["phases"]["t:dusk"]["at_hour"] = (-0.000_000_01).into());
    assert_eq!(negative, "day phase t:dusk: at_hour -0.00000001 is no time of day: 0 <= hours < 24");
    assert_eq!(hour_ms(-0.0), Ok(0));
    let level = refusal(|time| time["day"]["phases"]["t:dusk"]["sky_level"] = 16.into());
    assert_eq!(level, "day phase t:dusk: sky_level 16 is outside 0..=15");
    let floor = refusal(|time| time["day"]["phases"]["t:dusk"]["sky_floor"] = 5.into());
    assert_eq!(floor, "day phase t:dusk: sky_floor 5 is outside 0..=4");
}

#[test]
fn a_light_colour_not_of_full_value_is_refused() {
    let dim = refusal(|time| time["day"]["phases"]["t:dawn"]["light_colour"] = json!([254, 200, 100]));
    assert_eq!(dim, "day phase t:dawn: light_colour [254, 200, 100] is not of full value: none of its channels is 255");
    assert!(time(|time| time["day"]["phases"]["t:dawn"]["light_colour"] = json!([0, 0, 255])).is_ok());
}

#[test]
fn a_day_has_two_to_sixteen_phases_at_distinct_times_under_keys() {
    let alone = refusal(|time| {
        time["day"]["phases"].as_object_mut().expect("phases").remove("t:dusk");
    });
    assert_eq!(alone, "day.phases 1 is outside 2..=16");
    let crowded = refusal(|time| {
        let phases = time["day"]["phases"].as_object_mut().expect("phases");
        let phase = phases["t:dawn"].clone();
        for hour in 0..15 {
            let mut at = phase.clone();
            at["at_hour"] = (f64::from(hour) + 0.5).into();
            phases.insert(format!("t:p{hour}"), at);
        }
    });
    assert_eq!(crowded, "day.phases 17 is outside 2..=16");
    let together = refusal(|time| time["day"]["phases"]["t:dusk"]["at_hour"] = 6.000_000_01.into());
    assert_eq!(together, "day phases t:dawn and t:dusk are at one time of day");
    let unkeyed = refusal(|time| {
        let phases = time["day"]["phases"].as_object_mut().expect("phases");
        let dusk = phases.remove("t:dusk").expect("dusk");
        phases.insert("dusk".into(), dusk);
    });
    assert_eq!(unkeyed, r#"day phase "dusk" is not <content pack>:<name> of at most 64 bytes"#);
}

#[test]
fn the_day_is_sorted_by_time_whatever_its_keys() {
    let day = time(|time| {
        let phases = time["day"]["phases"].as_object_mut().expect("phases");
        let dawn = phases.remove("t:dawn").expect("dawn");
        phases.insert("t:z_dawn".into(), dawn);
    })
    .expect("valid")
    .day();
    let times: Vec<u32> = day.phases().iter().map(|phase| phase.at_ms).collect();
    assert_eq!(times, [6 * 3_600_000, 18 * 3_600_000]);
    assert_eq!(day.start_ms(), 19 * 3_600_000);
    assert_eq!(day.game_time_factor(), 8);
}
