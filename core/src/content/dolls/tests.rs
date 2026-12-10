use super::*;
use crate::content::MORK_MAX_ACTOR_KINDS;
use crate::content::shared::parse_alone;
use serde_json::json;

fn dolls() -> serde_json::Value {
    json!({"kinds": {"test:player": {"clips": {
        "idle": "motion/idle", "gaits": ["motion/walk", "motion/run"],
        "rising": "hold", "falling": "hold", "landing": "hold",
        "breaking": "motion/strike", "placing": "motion/strike"
    },
    "airborne": {"fade_ms": 150},
    "lower_body": {"counter_bone": "spine", "yaw_limit_degrees": 60, "turn_rate_degrees_per_second": 360},
    "pitch": {
        "up": {"share_percent": {"spine": 20, "neck": 40, "head": 40}},
        "down": {"share_percent": {"spine": 30, "neck": 30, "head": 40}}
    },
    "action": {"bone": "spine", "fade_ms": 80, "aim": {"breaking": "upperArm.L", "placing": "upperArm.L", "up_limit_degrees": 30}},
    "first_person": {"hides": ["neck", "head"]}
    }}})
}

#[test]
fn every_role_is_explicit_and_unknown_fields_are_errors() {
    let value = dolls();
    assert!(parse_alone::<DollsContent>(&value.to_string()).is_ok());
    for role in ["idle", "gaits", "rising", "falling", "landing", "breaking", "placing"] {
        let mut missing = value.clone();
        missing["kinds"]["test:player"]["clips"].as_object_mut().expect("roles").remove(role);
        let error = parse_alone::<DollsContent>(&missing.to_string()).expect_err("missing role");
        assert!(error.contains(role), "{error}");
    }
    for key in ["gait", "future_role"] {
        let mut unknown = value.clone();
        unknown["kinds"]["test:player"]["clips"][key] = json!("motion/walk");
        assert!(parse_alone::<DollsContent>(&unknown.to_string()).expect_err("unknown role").contains(key));
    }
    let mut unknown = value;
    unknown["kinds"]["test:player"]["future_field"] = json!(1);
    assert!(parse_alone::<DollsContent>(&unknown.to_string()).is_err());
}

/// A role map validates as it is made, so one that does not validate does not parse: no `RoleMap` is ever
/// validated again.
#[test]
fn a_role_map_that_does_not_validate_does_not_parse() {
    let with_gaits = |gaits: serde_json::Value| {
        let mut value = dolls();
        value["kinds"]["test:player"]["clips"]["gaits"] = gaits;
        parse_alone::<DollsContent>(&value.to_string()).map(|_| ())
    };
    assert!(with_gaits(json!(["motion/walk"])).is_ok(), "one gait is enough");
    let refused = |gaits| with_gaits(gaits).expect_err("the role map does not validate");
    assert!(refused(json!([])).starts_with("gaits 0 is outside 1.."), "{}", refused(json!([])));
    let twice = refused(json!(["motion/walk", "motion/walk"]));
    assert!(twice.starts_with("gaits names motion/walk twice"), "{twice}");

    let fields = |gaits: &[&str]| RoleMapFields {
        idle: ClipName::try_from("motion/idle").expect("motions/clip"),
        gaits: gaits.iter().map(|gait| ClipName::try_from(*gait).expect("motions/clip")).collect(),
        rising: Airborne::Hold,
        falling: Airborne::Hold,
        landing: Airborne::Hold,
        breaking: ClipName::try_from("motion/strike").expect("motions/clip"),
        placing: ClipName::try_from("motion/strike").expect("motions/clip"),
    };
    assert!(RoleMap::try_from(fields(&["motion/walk", "motion/run"])).is_ok());
    assert_eq!(RoleMap::try_from(fields(&[])), Err("gaits 0 is outside 1..".to_owned()));
    assert_eq!(
        RoleMap::try_from(fields(&["motion/walk", "motion/walk"])),
        Err("gaits names motion/walk twice".to_owned())
    );
}

#[test]
fn the_doll_kinds_are_counted_to_the_actor_kinds() {
    let counted = |count: usize| {
        let doll = dolls()["kinds"]["test:player"].clone();
        let kinds: serde_json::Map<_, _> = (0..count).map(|n| (format!("test:k{n}"), doll.clone())).collect();
        parse_alone::<DollsContent>(&json!({"kinds": kinds}).to_string()).map(|_| ())
    };
    assert!(counted(0).is_ok(), "no actor kind need be drawn as a doll");
    assert!(counted(MORK_MAX_ACTOR_KINDS).is_ok(), "every actor kind may be drawn as a doll");
    let past = MORK_MAX_ACTOR_KINDS + 1;
    assert_eq!(counted(past), Err(format!("kinds {past} is outside 0..={MORK_MAX_ACTOR_KINDS}")));
}

#[test]
fn locomotion_tuning_is_held_to_what_the_layers_can_play() {
    for (field, key, bad) in [
        ("airborne", "fade_ms", 0),
        ("airborne", "fade_ms", MAX_FADE_MS + 1),
        ("lower_body", "yaw_limit_degrees", 0),
        ("lower_body", "yaw_limit_degrees", MAX_LOWER_BODY_YAW_LIMIT_DEGREES + 1),
        ("lower_body", "turn_rate_degrees_per_second", 0),
        ("lower_body", "turn_rate_degrees_per_second", MAX_LOWER_BODY_TURN_RATE_DEGREES_PER_SECOND + 1),
        ("action", "fade_ms", 0),
        ("action", "fade_ms", MAX_FADE_MS + 1),
    ] {
        let mut value = dolls();
        value["kinds"]["test:player"][field][key] = json!(bad);
        let error = parse_alone::<DollsContent>(&value.to_string()).expect_err("out of bounds");
        assert!(error.contains(key), "{error}");
    }
}

#[test]
fn each_direction_s_pitch_shares_are_each_some_and_make_the_whole() {
    for direction in ["up", "down"] {
        for (shares, key) in [
            (json!({}), "share_percent 0 is outside 1.."),
            (json!({"spine": 0, "neck": 60, "head": 40}), "share_percent.spine"),
            (json!({"spine": 101}), "share_percent.spine"),
            (json!({"spine": 30, "neck": 30, "head": 30}), "adds up to 90"),
            (json!({"spine": 30, "neck": 30, "head": 50}), "adds up to 110"),
        ] {
            let mut value = dolls();
            value["kinds"]["test:player"]["pitch"][direction]["share_percent"] = shares;
            let error = parse_alone::<DollsContent>(&value.to_string()).expect_err("not shares of the whole");
            assert!(error.contains(&format!("pitch.{direction}.")) && error.contains(key), "{error}");
        }
        let shared = |shares: serde_json::Value| {
            let mut value = dolls();
            value["kinds"]["test:player"]["pitch"][direction]["share_percent"] = shares;
            parse_alone::<DollsContent>(&value.to_string()).map(|_| ())
        };
        let refused = |why: &str| Err(format!("doll kind test:player: pitch.{direction}.{why}"));
        assert_eq!(shared(json!({})), refused("share_percent 0 is outside 1.."));
        // The total bounds the bones: each takes at least 1 of the 100, so a 101st takes more than the whole.
        let many: serde_json::Map<_, _> = (0..=PITCH_SHARES_PERCENT).map(|n| (format!("b{n}"), json!(1))).collect();
        assert_eq!(
            shared(json!(many)),
            refused(&format!("share_percent adds up to {}, not 100", PITCH_SHARES_PERCENT + 1))
        );
        let mut value = dolls();
        value["kinds"]["test:player"]["pitch"][direction]["share_percent"] = json!({"head": 100});
        assert!(parse_alone::<DollsContent>(&value.to_string()).is_ok());
        value["kinds"]["test:player"]["pitch"].as_object_mut().expect("a pitch").remove(direction);
        assert!(parse_alone::<DollsContent>(&value.to_string()).expect_err("no direction").contains(direction));
    }
    let mut value = dolls();
    value["kinds"]["test:player"]["pitch"]["share_percent"] = json!({"head": 100});
    assert!(parse_alone::<DollsContent>(&value.to_string()).expect_err("the old key").contains("share_percent"));
    value["kinds"]["test:player"].as_object_mut().expect("a doll entry").remove("pitch");
    assert!(parse_alone::<DollsContent>(&value.to_string()).expect_err("no pitch").contains("pitch"));
}

#[test]
fn an_action_names_its_layer_its_fade_and_each_role_s_aim() {
    let mut value = dolls();
    value["kinds"]["test:player"]["action"]["aim"].as_object_mut().expect("aims").remove("placing");
    assert!(parse_alone::<DollsContent>(&value.to_string()).expect_err("no aim").contains("placing"));
    // The strike may be held to level, or follow the look all the way up, and no further.
    let up_limit = |degrees: serde_json::Value| {
        let mut value = dolls();
        value["kinds"]["test:player"]["action"]["aim"]["up_limit_degrees"] = degrees;
        parse_alone::<DollsContent>(&value.to_string()).map(|_| ())
    };
    assert!(up_limit(json!(0)).is_ok() && up_limit(json!(MAX_AIM_UP_LIMIT_DEGREES)).is_ok());
    let past = MAX_AIM_UP_LIMIT_DEGREES + 1;
    assert!(up_limit(json!(past)).expect_err("past a quarter turn").contains("action.aim.up_limit_degrees"));
    let mut value = dolls();
    value["kinds"]["test:player"]["action"]["aim"].as_object_mut().expect("aims").remove("up_limit_degrees");
    assert!(parse_alone::<DollsContent>(&value.to_string()).expect_err("no limit").contains("up_limit_degrees"));
    for key in ["bone", "fade_ms", "aim"] {
        let mut value = dolls();
        value["kinds"]["test:player"]["action"].as_object_mut().expect("an action").remove(key);
        assert!(parse_alone::<DollsContent>(&value.to_string()).expect_err("missing").contains(key), "{key}");
    }
    let mut value = dolls();
    value["kinds"]["test:player"].as_object_mut().expect("a doll entry").remove("action");
    assert!(parse_alone::<DollsContent>(&value.to_string()).expect_err("no action").contains("action"));
}

#[test]
fn selections_are_named_nonempty_and_unique() {
    for selection in [json!([]), json!(["motion/walk", "motion/walk"]), json!(["walk"])] {
        let mut value = dolls();
        value["kinds"]["test:player"]["clips"]["gaits"] = selection;
        assert!(parse_alone::<DollsContent>(&value.to_string()).is_err());
    }
    for bad in ["", "fallback", "motion/", "/clip", "motion/clip/extra"] {
        let mut value = dolls();
        value["kinds"]["test:player"]["clips"]["rising"] = json!(bad);
        assert!(parse_alone::<DollsContent>(&value.to_string()).is_err(), "{bad}");
    }
    let mut value = dolls();
    let entry = value["kinds"]["test:player"].take();
    value["kinds"] = json!({"player": entry});
    assert!(parse_alone::<DollsContent>(&value.to_string()).is_err());
}

#[test]
fn first_person_hides_some_bones_each_once() {
    let value = dolls();
    for (hides, error) in
        [(json!([]), "first_person.hides 0"), (json!(["neck", "head", "neck"]), "hides names neck twice")]
    {
        let mut changed = value.clone();
        changed["kinds"]["test:player"]["first_person"]["hides"] = hides;
        let why = parse_alone::<DollsContent>(&changed.to_string()).expect_err("hides refused");
        assert!(why.contains(error), "{why}");
    }
    let mut missing = value;
    missing["kinds"]["test:player"].as_object_mut().expect("a doll entry").remove("first_person");
    assert!(parse_alone::<DollsContent>(&missing.to_string()).expect_err("no first person").contains("first_person"));
}
