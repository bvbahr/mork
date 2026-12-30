use super::*;
use crate::actors::table::MORK_MAX_WINDUP_SECONDS;
use crate::content::AssetsContent;
use crate::content::shared::parse_alone;
use crate::content::tests_support::{base_shared, test_shared};
use crate::content::{Local, MAX_TOUGHNESS, ServerContent, SharedContent};
use crate::world::light::MAX_LIGHT;

/// A habitus that fits every bound, `walk_speed` aside.
fn habitus(walk_speed: f32) -> serde_json::Value {
    serde_json::json!({
        "walk_speed": walk_speed, "ground_acceleration": 40.0, "air_acceleration": 8.0, "gravity": 24.0,
        "jump_speed": 8.0, "terminal_speed": 50.0, "step_height": 0.6, "radius": 0.3, "height": 1.8,
        "eye_height": 1.6, "reach": 5.0,
    })
}

#[test]
fn a_kind_flies_only_by_a_flight_part_its_habitus_states() {
    let with = |flight| {
        let mut habitus = habitus(1.0);
        habitus["flight"] = flight;
        serde_json::from_value::<MorkHabitus>(habitus)
    };
    let walker = with(serde_json::Value::Null).expect("a kind that may not fly");
    assert_eq!(walker.flight(), None);
    let flier = with(serde_json::json!({"speed": 8.0, "climb_speed": 4.0, "acceleration": 20.0})).expect("a flier");
    assert_eq!(flier.flight().map(|flight| (flight.able, flight.speed)), Some((1, 8.0)));
    assert!(with(serde_json::json!({"speed": 8.0, "climb_speed": 4.0})).is_err(), "every value of a flight is stated");
    assert!(with(serde_json::json!({"speed": 8.0, "climb_speed": 4.0, "acceleration": 20.0, "able": 1})).is_err());
    let mut silent = habitus(1.0);
    silent.as_object_mut().expect("an object").remove("flight");
    let silent = serde_json::from_value::<MorkHabitus>(silent).expect("a kind with no flight part");
    assert_eq!(silent.flight(), None, "a kind flies only by content's saying so");
}

#[test]
fn a_kind_flies_through_blocks_only_by_a_fly_through_part_apart_from_its_flight() {
    let part = serde_json::json!({"speed": 8.0, "climb_speed": 4.0, "acceleration": 20.0});
    let mut flier = habitus(1.0);
    flier["flight"] = part.clone();
    let flier = serde_json::from_value::<MorkHabitus>(flier).expect("a flier");
    assert_eq!((flier.flight().is_some(), flier.fly_through()), (true, None), "a bird that flies does not phase");
    let mut phaser = habitus(1.0);
    phaser["fly_through"] = part;
    let phaser = serde_json::from_value::<MorkHabitus>(phaser).expect("a kind that flies through blocks");
    assert_eq!(phaser.flight(), None, "a ghost that phases need not fly");
    assert_eq!(phaser.fly_through().map(|part| (part.able, part.speed)), Some((1, 8.0)));
}

/// Actors whose player is `t:player`, of the kinds `(key, model)`, each walking as fast as its
/// place in the list, plus one.
fn actors(kinds: &[(&str, &str)]) -> Result<ActorsContent, String> {
    let mut speed = 0.0;
    let kinds: serde_json::Map<_, _> = kinds
        .iter()
        .map(|(key, model)| {
            speed += 1.0;
            ((*key).to_owned(), serde_json::json!({"model": model, "habitus": habitus(speed)}))
        })
        .collect();
    parse_alone::<ActorsContent>(
        &serde_json::json!({
            "kinds": kinds,
            "player": "t:player",
            "seen_from_level": 4,
            "seen_range_at_threshold": 0.4,
        })
        .to_string(),
    )
}

#[test]
fn actor_kinds_are_keyed_with_models_of_an_asset_pack_and_numbered_by_key() {
    let both = [("t:player", "skelly.bestiary/shambler"), ("a:gore_horn", "other.pack/gore_horn-2")];
    let parsed = actors(&both).expect("keyed kinds with plain models");
    let models: Vec<_> = parsed.models().map(|model| (model.asset_pack.as_str(), model.name.as_str())).collect();
    assert_eq!(parsed.player_kind(), 1);
    assert_eq!(models, [("other.pack", "gore_horn-2"), ("skelly.bestiary", "shambler")]);
    assert!(actors(&[("t:bogling", "p/bogling")]).is_err(), "the player is a kind");
    assert!(actors(&[]).is_err());
    for model in ["shambler", "../elsewhere/shambler", "p/a/b", "p/..", "/shambler", "p/"] {
        assert!(actors(&[("t:player", model)]).is_err(), "{model} is no <asset pack>/<name> of plain names");
    }
    let bare = [("t:player", "p/shambler"), ("bogling", "p/bogling")];
    assert!(actors(&bare).is_err(), "a key names its content pack");
    let keys: Vec<_> = (0..MORK_MAX_ACTOR_KINDS).map(|n| format!("t:k{n}")).collect();
    let many: Vec<_> = keys.iter().map(|key| (key.as_str(), "p/x")).chain([("t:player", "p/x")]).collect();
    let past = MORK_MAX_ACTOR_KINDS + 1;
    assert_eq!(actors(&many), Err(format!("kinds {past} is outside 1..={MORK_MAX_ACTOR_KINDS}")));
}

#[test]
fn each_kind_has_a_habitus_of_its_own_by_its_number() {
    let both = [("t:player", "p/shambler"), ("a:gore_horn", "p/gore_horn")];
    let parsed = actors(&both).expect("two kinds");
    let table = parsed.habitus_table();
    let speed = |kind| table.of(kind).map(|habitus| habitus.walk_speed);
    assert_eq!((speed(0), speed(1), speed(2)), (Some(2.0), Some(1.0), None), "numbered by key, not by place");
    assert_eq!((table.player_kind(), table.player().walk_speed), (1, 1.0), "the table knows the player's");
    assert_eq!(parsed.player_habitus().walk_speed, 1.0);
    let still = serde_json::json!({"model": "p/m", "habitus": habitus(0.0)});
    let still = serde_json::json!({
        "player": "t:player",
        "seen_from_level": 4,
        "seen_range_at_threshold": 0.4,
        "kinds": {"t:player": still},
    });
    let held = parse_alone::<ActorsContent>(&still.to_string());
    assert!(held.is_err_and(|why| why.starts_with("actor kind t:player: walk_speed 0 ")), "held to a habitus's bounds");
}

/// A kind that content cannot run is named by the key the author edits, not by its number.
#[test]
fn a_kind_the_tick_or_the_assets_cannot_hold_is_named_by_its_key() {
    let both = actors(&[("t:player", "p/shambler"), ("a:gore_horn", "q/gore_horn")]).expect("two kinds");
    assert_eq!(both.validate_against_tick(30), Ok(()));
    let slow = both.validate_against_tick(1);
    assert!(slow.is_err_and(|why| why.starts_with("actor kind a:gore_horn: an actor reaches ")), "keys sort a: first");
    let digest = "4b0e0940543292509597c2b83fe689977fa622d6ab4bcce78cac78af3d344d6b".to_owned();
    let assets = |asset_packs: &[&str]| AssetsContent {
        release: "v1".to_owned(),
        manifest: digest.clone(),
        asset_packs: asset_packs.iter().map(|&name| (name.to_owned(), digest.clone())).collect(),
    };
    assert_eq!(both.validate_against_assets(&assets(&["p", "q"])), Ok(()));
    assert_eq!(
        both.validate_against_assets(&assets(&["q"])),
        Err("actor kind t:player: model p/shambler is in asset pack p, which the assets do not list".to_owned())
    );
}

#[test]
fn sight_and_hunt_bounds_and_thresholds_are_validated() {
    let parse_with = |seen_from: u8, range_at: f32, mob: serde_json::Value| {
        parse_alone::<ActorsContent>(
            &serde_json::json!({
                "player": "t:player",
                "seen_from_level": seen_from,
                "seen_range_at_threshold": range_at,
                "kinds": {
                    "t:player": { "model": "p/m", "habitus": habitus(5.0) },
                    "t:mob": mob,
                },
            })
            .to_string(),
        )
    };
    let valid_mob = serde_json::json!({
        "model": "p/m",
        "habitus": habitus(3.0),
        "sight": { "range_m": 12.0, "field_of_view_deg": 120.0 },
        "hunt": { "give_up_s": 5.0, "arrive_m": 0.25, "stuck_m": 0.15, "stuck_s": 0.5 },
    });
    let ok = parse_with(4, 0.4, valid_mob.clone()).expect("valid sighted hunter");
    assert_eq!(ok.validate_against_tick(30), Ok(()));
    assert_eq!(ok.validate_against_sim_reach(12), Ok(()));
    assert!(ok.validate_against_sim_reach(11).is_err_and(|why| why.contains("sim_reach.horizontal_m")));

    // seen_from_level bounds: 1..=MAX_LIGHT
    assert!(parse_with(1, 0.4, valid_mob.clone()).is_ok());
    assert!(parse_with(MAX_LIGHT, 0.4, valid_mob.clone()).is_ok());
    assert!(parse_with(0, 0.4, valid_mob.clone()).is_err_and(|why| why.contains("seen_from_level")));
    assert!(parse_with(MAX_LIGHT + 1, 0.4, valid_mob.clone()).is_err_and(|why| why.contains("seen_from_level")));

    // seen_range_at_threshold bounds: (0, 1]
    assert!(parse_with(4, 1.0, valid_mob.clone()).is_ok());
    assert!(parse_with(4, 0.0, valid_mob.clone()).is_err_and(|why| why.contains("seen_range_at_threshold")));
    assert!(parse_with(4, -0.1, valid_mob.clone()).is_err_and(|why| why.contains("seen_range_at_threshold")));
    assert!(parse_with(4, 1.01, valid_mob.clone()).is_err_and(|why| why.contains("seen_range_at_threshold")));

    // sight bounds
    let mut bad = valid_mob.clone();
    bad["sight"]["range_m"] = serde_json::json!(0.0);
    assert!(parse_with(4, 0.4, bad).is_err_and(|why| why.contains("sight.range_m")));
    let mut bad = valid_mob.clone();
    bad["sight"]["range_m"] = serde_json::json!(MAX_SIGHT_METRES + 0.1);
    assert!(parse_with(4, 0.4, bad).is_err_and(|why| why.contains("sight.range_m")));
    let mut bad = valid_mob.clone();
    bad["sight"]["field_of_view_deg"] = serde_json::json!(0.0);
    assert!(parse_with(4, 0.4, bad).is_err_and(|why| why.contains("field_of_view_deg")));
    let mut bad = valid_mob.clone();
    bad["sight"]["field_of_view_deg"] = serde_json::json!(360.1);
    assert!(parse_with(4, 0.4, bad).is_err_and(|why| why.contains("field_of_view_deg")));

    // hunt requires sight, and give_up_s must be at least one tick
    let hunt_only = serde_json::json!({
        "model": "p/m",
        "habitus": habitus(3.0),
        "hunt": { "give_up_s": 5.0, "arrive_m": 0.25, "stuck_m": 0.15, "stuck_s": 0.5 },
    });
    assert!(parse_with(4, 0.4, hunt_only).is_err_and(|why| why.contains("hunt requires sight")));
    let mut bad = valid_mob.clone();
    bad["hunt"]["give_up_s"] = serde_json::json!(0.0);
    assert!(parse_with(4, 0.4, bad).is_err_and(|why| why.contains("give_up_s")));
    // Each bound of `stuck_m` and `stuck_s`, refused by name: the kind walks 3 m/s, so 1.5 m in the 0.5 s stated.
    for (name, value) in [
        ("stuck_s", 5.0),
        ("stuck_s", 6.0),
        ("stuck_s", -0.5),
        ("stuck_m", 0.0),
        ("stuck_m", -0.1),
        ("stuck_m", 1.5),
        ("stuck_m", 2.0),
    ] {
        let mut bad = valid_mob.clone();
        bad["hunt"][name] = serde_json::json!(value);
        assert!(
            parse_with(4, 0.4, bad).is_err_and(|why| why.contains("t:mob") && why.contains(&format!("hunt.{name} "))),
            "{name} {value}"
        );
    }
    for name in ["stuck_m", "stuck_s"] {
        let mut missing = valid_mob.clone();
        missing["hunt"].as_object_mut().expect("an object").remove(name);
        assert!(parse_with(4, 0.4, missing).is_err_and(|why| why.contains(name)), "{name} stated");
    }
    let mut quick = valid_mob.clone();
    (quick["hunt"]["stuck_m"], quick["hunt"]["stuck_s"]) = (serde_json::json!(0.01), serde_json::json!(0.02));
    let quick = parse_with(4, 0.4, quick).expect("positive stuck_s parses alone");
    let refused = quick.validate_against_tick(30);
    assert!(refused.is_err_and(|why| why.contains("hunt.stuck_s") && why.contains("below one tick")));
    assert_eq!(quick.validate_against_tick(50), Ok(()), "0.02 s is exactly one tick at 50 Hz");
    let mut brief = valid_mob;
    brief["hunt"] = serde_json::json!({ "give_up_s": 0.025, "arrive_m": 0.25, "stuck_m": 0.01, "stuck_s": 0.02 });
    let brief = parse_with(4, 0.4, brief).expect("positive give_up_s parses alone");
    let refused = brief.validate_against_tick(30);
    assert!(refused.is_err_and(|why| why.contains("hunt.give_up_s") && why.contains("below one tick")));
    assert_eq!(brief.validate_against_tick(50), Ok(()));

    // player kind may have neither sight nor hunt
    let sighted_player = serde_json::json!({
        "player": "t:player",
        "seen_from_level": 4,
        "seen_range_at_threshold": 0.4,
        "kinds": {
            "t:player": {
                "model": "p/m",
                "habitus": habitus(5.0),
                "sight": { "range_m": 12.0, "field_of_view_deg": 120.0 },
            },
        },
    });
    assert!(parse_alone::<ActorsContent>(&sighted_player.to_string()).is_err_and(|why| why.contains("player kind")));
}

#[test]
fn hunt_arrive_m_is_required_bounded_and_tunable() {
    let parse_mob = |mob: serde_json::Value| {
        parse_alone::<ActorsContent>(
            &serde_json::json!({
                "player": "t:player",
                "seen_from_level": 4,
                "seen_range_at_threshold": 0.4,
                "kinds": {
                    "t:player": { "model": "p/m", "habitus": habitus(5.0) },
                    "t:mob": mob,
                },
            })
            .to_string(),
        )
    };
    let valid_mob = serde_json::json!({
        "model": "p/m",
        "habitus": habitus(3.0),
        "sight": { "range_m": 12.0, "field_of_view_deg": 120.0 },
        "hunt": { "give_up_s": 5.0, "arrive_m": 0.25, "stuck_m": 0.15, "stuck_s": 0.5 },
    });
    let base = parse_mob(valid_mob.clone()).expect("valid hunter");
    for value in [0.0, -0.1, 5.01] {
        let mut bad = valid_mob.clone();
        bad["hunt"]["arrive_m"] = serde_json::json!(value);
        assert!(
            parse_mob(bad).is_err_and(|why| why.contains("t:mob") && why.contains("hunt.arrive_m ")),
            "arrive_m {value}"
        );
    }
    let mut at_reach = valid_mob.clone();
    at_reach["hunt"]["arrive_m"] = serde_json::json!(5.0);
    assert!(parse_mob(at_reach).is_ok(), "arrive_m may equal habitus.reach");
    let mut missing = valid_mob.clone();
    missing["hunt"].as_object_mut().expect("an object").remove("arrive_m");
    assert!(parse_mob(missing).is_err_and(|why| why.contains("arrive_m")), "arrive_m is required");

    // At 3 m/s and 30 Hz a tick walks 0.10 m, so 0.08 m is refused; at 50 Hz a tick walks 0.06 m, so 0.08 m loads.
    let mut tight = valid_mob.clone();
    tight["hunt"]["arrive_m"] = serde_json::json!(0.08);
    let tight = parse_mob(tight).expect("positive arrive_m within reach parses alone");
    assert!(
        tight.validate_against_tick(30).is_err_and(|why| why.contains("t:mob") && why.contains("hunt.arrive_m ")),
        "under a tick's walk at 30 Hz is refused by name"
    );
    assert_eq!(tight.validate_against_tick(50), Ok(()), "0.08 m clears a tick's walk at 50 Hz");

    // Equal to a tick's walk loads when speed and tick rate make the step exact in f32 (4 m/s at 32 Hz is 0.125 m).
    let mut exact = valid_mob.clone();
    exact["habitus"] = habitus(4.0);
    exact["hunt"]["arrive_m"] = serde_json::json!(0.125);
    let exact = parse_mob(exact).expect("exact-step arrive_m parses alone");
    assert_eq!(exact.validate_against_tick(32), Ok(()), "arrive_m equal to a tick's walk loads");

    // arrive_m is tuning and not structural.
    let digests = |actors: &ActorsContent| {
        let (mut structural, mut tunable) = (IdentityHasher::new(), IdentityHasher::new());
        actors.feed_structural(&mut structural);
        actors.feed_tunable(&mut tunable);
        (structural.finish(), tunable.finish())
    };
    let mut altered = valid_mob;
    altered["hunt"]["arrive_m"] = serde_json::json!(0.5);
    let altered = parse_mob(altered).expect("valid alternate arrive_m");
    assert_eq!(digests(&altered).0, digests(&base).0, "arrive_m is tuning, not structural");
    assert_ne!(digests(&altered).1, digests(&base).1, "arrive_m enters the tunable digest");
}

#[test]
#[allow(clippy::float_arithmetic)] // testing the range formula
fn sight_range_table_scales_from_threshold_to_full_light() {
    let ranges = SightRanges::new(12.0, 4, 0.4);
    for level in 0..4 {
        assert_eq!(ranges.squared_m(level), 0.0, "below threshold level {level} is unseen");
        assert_eq!(ranges.range_m(level), 0.0);
    }
    assert!((ranges.range_m(4) - 4.8).abs() < 1e-5, "at threshold: 0.4 * 12 = 4.8, got {}", ranges.range_m(4));
    assert!((ranges.range_m(MAX_LIGHT) - 12.0).abs() < 1e-5, "at MAX_LIGHT: full range 12.0");
    assert_eq!(ranges.full_squared_m(), 144.0);
    for level in 4..MAX_LIGHT {
        assert!(
            ranges.squared_m(level) < ranges.squared_m(level + 1),
            "level {level} ({}) should be below level {} ({})",
            ranges.squared_m(level),
            level + 1,
            ranges.squared_m(level + 1)
        );
    }
    // When threshold is MAX_LIGHT, only MAX_LIGHT is seen and at full range R.
    let top = SightRanges::new(10.0, MAX_LIGHT, 0.4);
    for level in 0..MAX_LIGHT {
        assert_eq!(top.squared_m(level), 0.0);
    }
    assert_eq!(top.squared_m(MAX_LIGHT), 100.0);
    assert_eq!(top.range_m(MAX_LIGHT), 10.0);
}

#[test]
fn base_and_test_sets_load_with_zombie_and_hunter() {
    let base = base_shared();
    assert_eq!(base.actors().seen_from_level, 4);
    assert_eq!(base.actors().seen_range_at_threshold, 0.4);
    let zombie = &base.actors().kinds["mork.bestiary:zombie_1"];
    assert_eq!(zombie.model.to_string(), "mork.figures/zombie_1");
    assert_eq!((zombie.habitus.height, zombie.habitus.eye_height), (1.48, 1.34));
    assert_eq!(zombie.habitus.walk_speed, 3.0);
    assert_eq!(zombie.sight, Some(SightContent { range_m: 12.0, field_of_view_deg: 120.0 }));
    assert_eq!(zombie.hunt, Some(HuntContent { give_up_s: 60.0, arrive_m: 0.25, stuck_m: 0.15, stuck_s: 0.5 }));
    assert_eq!(zombie.navigation, None, "the horde's zombie walks straight");
    let spacing = SpacingContent {
        separation_m: 0.5,
        separation_weight: 4.0,
        separation_candidates: 24,
        door_reach_m: 1.0,
        door_again_m: 2.0,
    };
    assert_eq!(zombie.spacing, Some(spacing));
    assert_eq!(
        zombie.wander,
        Some(WanderContent { pace_m_per_s: 0.9, pause_min_s: 2.5, pause_max_s: 5.5, radius_m: 6.0 })
    );
    let zombie_id = base.actors().kind_number("mork.bestiary:zombie_1").expect("zombie_1 numbered");
    assert_eq!(base.actors().hunting_kind(), Ok(zombie_id));
    assert_eq!(base.actors().wander_table().of(zombie_id), zombie.wander);
    assert_eq!(base.actors().wander_table().of(base.actors().player_kind()), None);
    assert_eq!(
        base.actors().sight_table().of(zombie_id),
        base.actors().sight_ranges("mork.bestiary:zombie_1").as_ref()
    );
    assert_eq!(base.actors().sight_table().of(base.actors().player_kind()), None);

    let test = test_shared();
    assert_eq!(test.actors().seen_from_level, 4);
    assert_eq!(test.actors().seen_range_at_threshold, 0.4);
    let hunter = &test.actors().kinds["mork.test:hunter"];
    assert_eq!(hunter.habitus.walk_speed, 2.0);
    assert_eq!(hunter.sight, Some(SightContent { range_m: 12.0, field_of_view_deg: 360.0 }));
    assert_eq!(hunter.hunt, Some(HuntContent { give_up_s: 2.0, arrive_m: 0.25, stuck_m: 0.15, stuck_s: 0.5 }));
    assert_eq!(hunter.wander, None);
    assert_eq!(
        test.actors().hunting_kind(),
        Err(vec![
            "mork.test:deaf_navigator",
            "mork.test:hunter",
            "mork.test:navigator",
            "mork.test:spaced_steerer",
            "mork.test:steerer",
            "mork.test:unseparated_navigator"
        ]),
        "the test set's courses run on a navigator, a deaf one, an unseparated one, a steerer and a spaced one \
         beside its hunter"
    );
    assert_eq!(test.actors().navigating_kind().ok(), test.actors().kind_number("mork.test:navigator"));
    assert_eq!(test.actors().all_round_hunting_kind().ok(), test.actors().kind_number("mork.test:hunter"));
    assert_eq!(test.actors().straight_kind().ok(), test.actors().kind_number("mork.test:steerer"));
    assert_eq!(base.actors().straight_kind(), Ok(zombie_id));
    assert_eq!(base.actors().navigating_kind(), Err(vec![]));
    // A hunter that hears and sees all round is the all-round control, not the straight walker.
    let mut heard = test.actors().clone();
    let hearing = heard.kinds["mork.test:steerer"].hearing;
    heard.kinds.get_mut("mork.test:hunter").expect("a test kind").hearing = hearing;
    assert_eq!(heard.straight_kind().ok(), heard.kind_number("mork.test:steerer"));
}

#[test]
fn the_test_set_s_two_course_kinds_differ_only_in_that_one_routes_and_is_spaced() {
    let test = test_shared();
    let (navigator, steerer) = (&test.actors().kinds["mork.test:navigator"], &test.actors().kinds["mork.test:steerer"]);
    let base_set = base_shared();
    let (base, zombie) = (base_set.actors(), &base_set.actors().kinds["mork.bestiary:zombie_1"]);
    assert!(navigator.navigation.is_some() && steerer.navigation.is_none());
    assert!(navigator.spacing.is_some() && steerer.spacing.is_none());
    let stuck = |kind: &KindContent| kind.hunt.map(|hunt| (hunt.arrive_m, hunt.stuck_m, hunt.stuck_s));
    for kind in [navigator, steerer] {
        assert_eq!(kind.sight, zombie.sight);
        assert_eq!(stuck(kind), stuck(zombie));
        assert_eq!(kind.habitus.walk_speed, zombie.habitus.walk_speed);
        assert_eq!(kind.habitus.radius, zombie.habitus.radius);
        assert_eq!(kind.habitus.step_height, zombie.habitus.step_height);
    }
    assert_eq!(navigator.spacing, zombie.spacing, "spaced by the same values");
    let spaced = &test.actors().kinds["mork.test:spaced_steerer"];
    assert_eq!(*spaced, KindContent { spacing: zombie.spacing, hearing: None, ..steerer.clone() });
    assert_eq!(base.kinds["mork.bestiary:zombie_1"].navigation, None);
    let routing = SharedContent::load(&mork_test_support::content::compiled("routing")).expect("the routing set loads");
    let routed = &routing.actors().kinds["mork.bestiary:zombie_1"];
    assert_eq!(routed.navigation, navigator.navigation, "both route by the same values");
    assert_eq!(routed.hunt, navigator.hunt, "both remember as long");
    assert_eq!(
        KindContent { navigation: None, hunt: zombie.hunt, ..routed.clone() },
        *zombie,
        "the routing set's zombie is the base set's with routes and a shorter memory"
    );
    assert_eq!(routing.actors().navigating_kind().ok(), routing.actors().kind_number("mork.bestiary:zombie_1"));
    // A set that adds a kind that routes and no sizes for it is refused by name.
    let server = ServerContent::load(&mork_test_support::content::compiled("base")).expect("the base server content");
    let refused = server.validate_against_actors(routing.actors(), routing.has_plants());
    assert!(refused.is_err_and(|why| why.contains("capacity.nav_fields")), "the base set sizes no navigation");
    let navigation = test.actors().hunt_table();
    assert_eq!(
        navigation.navigation(test.actors().kind_number("mork.test:navigator").expect("navigator")),
        navigator.navigation
    );
    assert_eq!(navigation.navigation(test.actors().kind_number("mork.test:steerer").expect("steerer")), None);
}

#[test]
fn the_deaf_navigator_is_the_navigator_with_no_hearing_and_the_players_make_noises() {
    let test = test_shared();
    let kinds = &test.actors().kinds;
    let (deaf, navigator) = (&kinds["mork.test:deaf_navigator"], &kinds["mork.test:navigator"]);
    assert!(deaf.hearing.is_none() && navigator.hearing.is_some());
    assert_eq!(KindContent { hearing: None, ..navigator.clone() }, *deaf, "the same kind but for its hearing");
    assert!(kinds["mork.test:steerer"].hearing.is_some(), "both the test kinds hear");
    let table = test.actors().hearing_table();
    let number = |key| test.actors().kind_number(key).expect(key);
    assert_eq!(table.of(number("mork.test:navigator")), navigator.hearing);
    assert_eq!(table.of(number("mork.test:deaf_navigator")), None);
    assert_eq!(table.of(test.actors().player_kind()), None);
    assert_eq!(table.noise(), kinds["mork.test:player"].noise);
    assert!(table.noise().is_some());

    let base_set = base_shared();
    let (zombie, player) = (&base_set.actors().kinds["mork.bestiary:zombie_1"], base_set.actors().player_kind());
    assert!(zombie.hearing.is_some(), "zombie_1 hears");
    assert!(base_set.actors().hearing_table().noise().is_some(), "and the base set's players make noises");
    assert_eq!(base_set.actors().hearing_table().of(player), None);
}

#[test]
fn hearing_and_noise_values_are_positive_hearing_requires_hunt_and_only_the_player_makes_noises() {
    let noise = serde_json::json!({
        "step_min_speed_m_per_s": 2.0, "step_radius_m": 6.0, "land_radius_m": 10.0, "build_radius_m": 14.0,
    });
    let parse = |mob: serde_json::Value, player_noise: &serde_json::Value| {
        parse_alone::<ActorsContent>(
            &serde_json::json!({
                "player": "t:player",
                "seen_from_level": 4,
                "seen_range_at_threshold": 0.4,
                "kinds": {
                    "t:player": { "model": "p/m", "habitus": habitus(5.0), "noise": player_noise },
                    "t:mob": mob,
                },
            })
            .to_string(),
        )
    };
    let hunter = |hearing: serde_json::Value| {
        serde_json::json!({
            "model": "p/m",
            "habitus": habitus(3.0),
            "sight": { "range_m": 12.0, "field_of_view_deg": 120.0 },
            "hunt": { "give_up_s": 5.0, "arrive_m": 0.25, "stuck_m": 0.15, "stuck_s": 0.5 },
            "hearing": hearing,
        })
    };
    assert!(parse(hunter(serde_json::json!({ "range_scale": 1.0 })), &noise).is_ok());
    assert!(parse(hunter(serde_json::json!({ "range_scale": 0.25 })), &noise).is_ok(), "a short ear is a scale");
    for bad in [0.0, -1.0] {
        assert!(
            parse(hunter(serde_json::json!({ "range_scale": bad })), &noise)
                .is_err_and(|why| why.contains("range_scale")),
            "range_scale {bad}"
        );
    }
    assert!(parse(hunter(serde_json::json!({})), &noise).is_err(), "a hearing states its scale");
    assert!(parse(hunter(serde_json::json!({ "range_scale": 1.0, "range": 3.0 })), &noise).is_err());

    // Hearing is a hunter's.
    let mut deaf_to_all = hunter(serde_json::json!({ "range_scale": 1.0 }));
    deaf_to_all.as_object_mut().expect("an object").remove("hunt");
    assert!(parse(deaf_to_all, &noise).is_err_and(|why| why.contains("hearing requires hunt")));

    for name in ["step_min_speed_m_per_s", "step_radius_m", "land_radius_m", "build_radius_m"] {
        for bad in [0.0, -2.0] {
            let mut changed = noise.clone();
            changed[name] = serde_json::json!(bad);
            assert!(
                parse(hunter(serde_json::json!({ "range_scale": 1.0 })), &changed).is_err_and(|why| why.contains(name)),
                "{name} {bad}"
            );
        }
        let mut missing = noise.clone();
        missing.as_object_mut().expect("an object").remove(name);
        assert!(parse(hunter(serde_json::json!({ "range_scale": 1.0 })), &missing).is_err(), "{name} stated");
    }

    // Noises are the player kind's alone: any other kind with one is refused, a hunter or not, naming its key, and a
    // player without is silent.
    let mut loud = hunter(serde_json::json!({ "range_scale": 1.0 }));
    loud["noise"] = noise.clone();
    let refused = |why: String| why.contains("t:mob") && why.contains("noise is the player kind's alone");
    assert!(parse(loud, &noise).is_err_and(refused));
    let idle = serde_json::json!({ "model": "p/m", "habitus": habitus(3.0), "noise": noise.clone() });
    assert!(parse(idle, &noise).is_err_and(refused), "a mob that hunts nothing is refused as well");
    let silent = parse(hunter(serde_json::json!({ "range_scale": 1.0 })), &serde_json::Value::Null).expect("silent");
    assert_eq!(silent.hearing_table().noise(), None);
}

#[test]
fn navigation_requires_hunt_and_its_values_are_bounded() {
    let kind = |navigation: serde_json::Value, hunting: bool| {
        let mut mob = serde_json::json!({
            "model": "p/m",
            "habitus": habitus(3.0),
            "sight": { "range_m": 12.0, "field_of_view_deg": 120.0 },
            "navigation": navigation,
        });
        if hunting {
            mob["hunt"] = serde_json::json!({ "give_up_s": 5.0, "arrive_m": 0.25, "stuck_m": 0.15, "stuck_s": 0.5 });
        }
        parse_alone::<ActorsContent>(
            &serde_json::json!({
                "player": "t:player",
                "seen_from_level": 4,
                "seen_range_at_threshold": 0.4,
                "kinds": { "t:player": { "model": "p/m", "habitus": habitus(5.0) }, "t:mob": mob },
            })
            .to_string(),
        )
    };
    let fine = serde_json::json!({
        "drop_limit_m": 1.5, "walk_cost": 10, "diagonal_cost": 14, "rise_cost": 6, "drop_cost": 2,
        "squeeze_cells": 2,
    });
    assert!(kind(fine.clone(), true).is_ok());
    assert!(kind(fine.clone(), false).is_err_and(|why| why.contains("navigation requires hunt")));
    let bad = |name: &str, value: serde_json::Value| {
        let mut changed = fine.clone();
        changed[name] = value;
        kind(changed, true)
    };
    for (name, value) in [
        ("drop_limit_m", serde_json::json!(-0.5)),
        ("drop_limit_m", serde_json::json!(MAX_DROP_LIMIT_M + 0.5)),
        ("walk_cost", serde_json::json!(0)),
        ("diagonal_cost", serde_json::json!(0)),
        ("walk_cost", serde_json::json!(MAX_EDGE_COST + 1)),
        ("rise_cost", serde_json::json!(MAX_EDGE_COST + 1)),
        ("drop_cost", serde_json::json!(MAX_EDGE_COST + 1)),
        ("squeeze_cells", serde_json::json!(MAX_SQUEEZE_CELLS + 1)),
    ] {
        assert!(bad(name, value.clone()).is_err_and(|why| why.contains(name)), "{name} {value}");
    }
    for allowed in [0, MAX_SQUEEZE_CELLS] {
        assert!(bad("squeeze_cells", serde_json::json!(allowed)).is_ok(), "{allowed} cells of look-ahead are allowed");
    }
    assert!(
        bad("squeeze_cells", serde_json::json!(MAX_SQUEEZE_CELLS + 1)).is_err_and(|why| why.contains("t:mob")),
        "a refusal names the kind"
    );
    assert!(bad("rise_cost", serde_json::json!(0)).is_ok(), "a rise may cost nothing more");
    assert!(bad("drop_limit_m", serde_json::json!(0.0)).is_ok(), "a body may be kept from dropping at all");
    let mut unknown = fine;
    unknown["jump_cost"] = serde_json::json!(3);
    assert!(kind(unknown, true).is_err(), "an entry states only what a graph reads");
}

#[test]
fn spacing_requires_hunt_and_no_navigation_and_each_of_its_bounds_is_refused_by_name() {
    let kind = |spacing: serde_json::Value, hunting: bool| {
        let mut mob = serde_json::json!({
            "model": "p/m",
            "habitus": habitus(3.0),
            "sight": { "range_m": 12.0, "field_of_view_deg": 120.0 },
            "spacing": spacing,
        });
        if hunting {
            mob["hunt"] = serde_json::json!({ "give_up_s": 5.0, "arrive_m": 0.25, "stuck_m": 0.15, "stuck_s": 0.5 });
        }
        parse_alone::<ActorsContent>(
            &serde_json::json!({
                "player": "t:player",
                "seen_from_level": 4,
                "seen_range_at_threshold": 0.4,
                "kinds": { "t:player": { "model": "p/m", "habitus": habitus(5.0) }, "t:mob": mob },
            })
            .to_string(),
        )
    };
    let fine = serde_json::json!({
        "separation_m": 0.5,
        "separation_weight": 1.0,
        "separation_candidates": 8,
        "door_reach_m": 1.0,
        "door_again_m": 2.0,
    });
    let parsed_fine = kind(fine.clone(), true).expect("a kind without routes may be spaced");
    assert!(kind(fine.clone(), false).is_err_and(|why| why.contains("t:mob") && why.contains("spacing requires hunt")));
    let changed = |name: &str, value: serde_json::Value| {
        let mut changed = fine.clone();
        changed[name] = value;
        kind(changed, true)
    };
    for (name, value) in [
        ("separation_m", serde_json::json!(MIN_SEPARATION_M / 2.0)),
        ("separation_m", serde_json::json!(MAX_SEPARATION_M + 0.5)),
        ("separation_weight", serde_json::json!(-0.5)),
        ("separation_weight", serde_json::json!(MAX_SEPARATION_WEIGHT + 0.5)),
        ("separation_candidates", serde_json::json!(0)),
        ("separation_candidates", serde_json::json!(MAX_SEPARATION_CANDIDATES + 1)),
        ("door_reach_m", serde_json::json!(-0.01)),
        ("door_reach_m", serde_json::json!(MAX_DOOR_REACH_M + 0.01)),
        ("door_again_m", serde_json::json!(0.0)),
        ("door_again_m", serde_json::json!(MIN_DOOR_AGAIN_M / 2.0)),
        ("door_again_m", serde_json::json!(MAX_DOOR_AGAIN_M + 1.0)),
    ] {
        let named = format!("t:mob: spacing.{name} ");
        assert!(changed(name, value.clone()).is_err_and(|why| why.contains(&named)), "{name} {value}");
    }
    for (name, edge) in [
        ("separation_m", serde_json::json!(MIN_SEPARATION_M)),
        ("separation_m", serde_json::json!(MAX_SEPARATION_M)),
        ("separation_weight", serde_json::json!(0.0)),
        ("separation_weight", serde_json::json!(MAX_SEPARATION_WEIGHT)),
        ("separation_candidates", serde_json::json!(1)),
        ("separation_candidates", serde_json::json!(MAX_SEPARATION_CANDIDATES)),
        ("door_reach_m", serde_json::json!(0.0)),
        ("door_reach_m", serde_json::json!(MAX_DOOR_REACH_M)),
        ("door_again_m", serde_json::json!(MIN_DOOR_AGAIN_M)),
        ("door_again_m", serde_json::json!(MAX_DOOR_AGAIN_M)),
    ] {
        assert!(changed(name, edge.clone()).is_ok(), "{name} {edge} is on its bound");
    }
    for required in ["door_reach_m", "door_again_m"] {
        let mut missing = fine.clone();
        missing.as_object_mut().expect("an object").remove(required);
        assert!(kind(missing, true).is_err(), "{required} is required");
    }
    // Both door distances are tunable: changing either moves the tunable digest and leaves the structural one alone.
    let digests = |actors: &ActorsContent| {
        let (mut structural, mut tunable) = (IdentityHasher::new(), IdentityHasher::new());
        actors.feed_structural(&mut structural);
        actors.feed_tunable(&mut tunable);
        (structural.finish(), tunable.finish())
    };
    let (base_structural, base_tunable) = digests(&parsed_fine);
    for (name, other) in [("door_reach_m", 0.5), ("door_again_m", 3.0)] {
        let altered = changed(name, serde_json::json!(other)).expect("valid alternate");
        let (structural, tunable) = digests(&altered);
        assert_eq!(structural, base_structural, "{name} is tuning, not structural");
        assert_ne!(tunable, base_tunable, "{name} enters the tunable digest");
    }
    // The squeeze is a route's, so it is no part of a spacing.
    assert!(changed("squeeze_cells", serde_json::json!(2)).is_err_and(|why| why.contains("squeeze_cells")));
}

#[test]
fn wander_bounds_and_player_prohibition_are_validated() {
    let parse_with = |mob: serde_json::Value| {
        parse_alone::<ActorsContent>(
            &serde_json::json!({
                "player": "t:player",
                "seen_from_level": 4,
                "seen_range_at_threshold": 0.4,
                "kinds": {
                    "t:player": { "model": "p/m", "habitus": habitus(5.0) },
                    "t:mob": mob,
                },
            })
            .to_string(),
        )
    };
    let valid_mob = serde_json::json!({
        "model": "p/m",
        "habitus": habitus(3.0),
        "sight": { "range_m": 12.0, "field_of_view_deg": 120.0 },
        "hunt": { "give_up_s": 5.0, "arrive_m": 0.25, "stuck_m": 0.15, "stuck_s": 0.5 },
        "wander": { "pace_m_per_s": 0.9, "pause_min_s": 2.5, "pause_max_s": 5.5, "radius_m": 6.0 },
    });
    let ok = parse_with(valid_mob.clone()).expect("valid wandering hunter");
    assert_eq!(ok.validate_against_tick(30), Ok(()));

    // pace_m_per_s in (0, habitus.walk_speed]
    for bad_pace in [0.0, -0.5, 3.01] {
        let mut bad = valid_mob.clone();
        bad["wander"]["pace_m_per_s"] = serde_json::json!(bad_pace);
        assert!(parse_with(bad).is_err_and(|why| why.contains("wander.pace_m_per_s")), "pace {bad_pace}");
    }
    let mut at_walk = valid_mob.clone();
    at_walk["wander"]["pace_m_per_s"] = serde_json::json!(3.0);
    assert!(parse_with(at_walk).is_ok());

    // pause_min_s in (0, MAX_WANDER_PAUSE_S] and >= 1 tick; pause_max_s in [pause_min_s, MAX_WANDER_PAUSE_S]
    let mut bad = valid_mob.clone();
    bad["wander"]["pause_min_s"] = serde_json::json!(0.0);
    assert!(parse_with(bad).is_err_and(|why| why.contains("wander.pause_min_s")));
    let mut bad = valid_mob.clone();
    bad["wander"]["pause_max_s"] = serde_json::json!(2.0);
    assert!(parse_with(bad).is_err_and(|why| why.contains("wander.pause_max_s")));
    let mut bad = valid_mob.clone();
    bad["wander"]["pause_max_s"] = serde_json::json!(MAX_WANDER_PAUSE_S + 1.0);
    assert!(parse_with(bad).is_err_and(|why| why.contains("wander.pause_max_s")));
    let mut equal_pause = valid_mob.clone();
    equal_pause["wander"]["pause_max_s"] = serde_json::json!(2.5);
    assert!(parse_with(equal_pause).is_ok());
    let mut brief = valid_mob.clone();
    brief["wander"]["pause_min_s"] = serde_json::json!(0.02);
    let brief = parse_with(brief).expect("positive pause_min_s parses alone");
    assert!(brief.validate_against_tick(30).is_err_and(|why| why.contains("below one tick")));
    assert!(
        brief.validate_against_tick(50).is_err_and(|why| why.contains("come to rest")),
        "a one-tick pause is still too short to brake in"
    );
    // A pause that is long enough to brake in is held to the braking ticks, to the tick: from a
    // walk speed of 3 at 40 m/s^2, 4 ticks at 50 Hz, so 0.06 s rounds to 3 ticks and 0.08 s to 4.
    let mut short_pause = valid_mob.clone();
    short_pause["wander"]["pause_min_s"] = serde_json::json!(0.06);
    let short_pause = parse_with(short_pause).expect("a positive pause_min_s parses alone");
    assert!(short_pause.validate_against_tick(50).is_err_and(|why| why.contains("4 ticks")));
    let mut braking_pause = valid_mob.clone();
    braking_pause["wander"]["pause_min_s"] = serde_json::json!(0.08);
    braking_pause["wander"]["pause_max_s"] = serde_json::json!(0.08);
    let braking_pause = parse_with(braking_pause).expect("a positive pause_min_s parses alone");
    assert_eq!(braking_pause.validate_against_tick(50), Ok(()));

    // radius_m in (WANDER_ARRIVAL_M, MAX_WANDER_RADIUS_M], and wide enough past stopping distance
    for bad_radius in [0.0, -1.0, WANDER_ARRIVAL_M, MAX_WANDER_RADIUS_M + 0.1] {
        let mut bad = valid_mob.clone();
        bad["wander"]["radius_m"] = serde_json::json!(bad_radius);
        assert!(parse_with(bad).is_err_and(|why| why.contains("wander.radius_m")), "radius {bad_radius}");
    }
    // radius_m that exceeds WANDER_ARRIVAL_M intrinsically but leaves no room after braking
    let mut brake_tight = valid_mob.clone();
    brake_tight["wander"]["radius_m"] = serde_json::json!(WANDER_ARRIVAL_M + 0.005);
    assert!(parse_with(brake_tight).is_err_and(|why| why.contains("wander.radius_m")));
    // radius_m that passes braking alone, fails at 30 Hz once one-tick step margin is deducted,
    // and passes at 100 Hz where the one-tick step margin is smaller.
    let mut tick_tight = valid_mob.clone();
    tick_tight["wander"]["radius_m"] = serde_json::json!(0.28);
    let tick_tight = parse_with(tick_tight).expect("clears braking alone");
    assert!(tick_tight.validate_against_tick(30).is_err_and(|why| why.contains("goal_radius_m")));
    assert_eq!(tick_tight.validate_against_tick(100), Ok(()));

    // player kind may not have wander
    let wandering_player = serde_json::json!({
        "player": "t:player",
        "seen_from_level": 4,
        "seen_range_at_threshold": 0.4,
        "kinds": {
            "t:player": {
                "model": "p/m",
                "habitus": habitus(5.0),
                "wander": { "pace_m_per_s": 1.0, "pause_min_s": 1.0, "pause_max_s": 2.0, "radius_m": 4.0 },
            },
        },
    });
    assert!(parse_alone::<ActorsContent>(&wandering_player.to_string()).is_err_and(|why| why.contains("player kind")));
}

#[test]
fn bash_requires_hunt_and_each_of_its_values_is_stated_and_bounded() {
    let kind = |bash: serde_json::Value, hunting: bool| {
        let mut mob = serde_json::json!({
            "model": "p/m",
            "habitus": habitus(3.0),
            "sight": { "range_m": 12.0, "field_of_view_deg": 120.0 },
            "bash": bash,
        });
        if hunting {
            mob["hunt"] = serde_json::json!({ "give_up_s": 5.0, "arrive_m": 0.25, "stuck_m": 0.15, "stuck_s": 0.5 });
        }
        parse_alone::<ActorsContent>(
            &serde_json::json!({
                "player": "t:player",
                "seen_from_level": 4,
                "seen_range_at_threshold": 0.4,
                "kinds": { "t:player": { "model": "p/m", "habitus": habitus(5.0) }, "t:mob": mob },
            })
            .to_string(),
        )
    };
    let fine = serde_json::json!({ "strength": 10, "interval_s": 1.0, "windup_s": 0.5 });
    assert!(kind(fine.clone(), true).is_ok_and(|actors| actors.bashes() && actors.hunt_table().bashes()));
    assert!(kind(fine.clone(), false).is_err_and(|why| why.contains("t:mob") && why.contains("bash requires hunt")));
    for name in ["strength", "interval_s", "windup_s"] {
        let mut missing = fine.clone();
        missing.as_object_mut().expect("an object").remove(name);
        assert!(kind(missing, true).is_err_and(|why| why.contains(name)), "{name} stated");
    }
    let changed = |name: &str, value: serde_json::Value| {
        let mut changed = fine.clone();
        changed[name] = value;
        kind(changed, true)
    };
    for (name, value) in [
        ("strength", serde_json::json!(0)),
        ("strength", serde_json::json!(MAX_TOUGHNESS + 1)),
        ("interval_s", serde_json::json!(0.0)),
        ("interval_s", serde_json::json!(MAX_BASH_INTERVAL_S + 1.0)),
        ("windup_s", serde_json::json!(0.0)),
        ("windup_s", serde_json::json!(1.01)),
    ] {
        assert!(changed(name, value.clone()).is_err_and(|why| why.contains(name)), "{name} {value}");
    }
    assert!(changed("strength", serde_json::json!(MAX_TOUGHNESS)).is_ok());
    assert!(changed("interval_s", serde_json::json!(MAX_BASH_INTERVAL_S)).is_ok());
    assert!(changed("windup_s", serde_json::json!(1.0)).is_ok(), "a wind-up may take the whole interval");
    let slow = |windup_s: f32| {
        let mut slow = fine.clone();
        (slow["interval_s"], slow["windup_s"]) = (serde_json::json!(MAX_BASH_INTERVAL_S), serde_json::json!(windup_s));
        kind(slow, true)
    };
    assert!(slow(MORK_MAX_WINDUP_SECONDS).is_ok(), "the longest wind-up a client shows");
    assert!(slow(MORK_MAX_WINDUP_SECONDS + 0.01).is_err_and(|why| why.contains("windup_s")));
    assert!(changed("reach", serde_json::json!(1.0)).is_err(), "an entry states only what a hit reads");
    let mut brief = fine.clone();
    (brief["interval_s"], brief["windup_s"]) = (serde_json::json!(0.01), serde_json::json!(0.01));
    let short = kind(brief, true).expect("positive");
    assert!(short.validate_against_tick(30).is_err_and(|why| why.contains("bash.interval_s")));
    assert_eq!(short.validate_against_tick(100), Ok(()));
}

/// A kind that starts to bash is another mechanism, which refuses an old save; how hard it hits is tuning.
#[test]
fn whether_a_kind_bashes_is_structural_and_how_hard_is_tuning() {
    use crate::content::{Identified, Structural};
    use crate::identity::IdentityHasher;

    let identity = |actors: &ActorsContent| {
        let (mut structural, mut tuning) = (IdentityHasher::new(), IdentityHasher::new());
        actors.feed_structural(&mut structural);
        actors.feed_tunable(&mut tuning);
        (structural.finish(), tuning.finish())
    };
    let base = base_shared().actors().clone();
    let with = |bash: Option<BashContent>| {
        let mut actors = base.clone();
        actors.kinds.get_mut("mork.bestiary:zombie_1").expect("the base zombie").bash = bash;
        identity(&actors)
    };
    let base_bash = BashContent { strength: 10, interval_s: 1.0, windup_s: 0.5 };
    let hard = with(Some(base_bash));
    assert_ne!(with(None).0, hard.0);
    for retuned in [
        BashContent { strength: 11, ..base_bash },
        BashContent { interval_s: 2.0, ..base_bash },
        BashContent { windup_s: 0.25, ..base_bash },
    ] {
        let retuned = with(Some(retuned));
        assert_eq!(retuned.0, hard.0);
        assert_ne!(retuned.1, hard.1);
    }
}

#[test]
fn strike_is_players_alone_bounded_and_tunable() {
    use crate::content::{Identified, Structural};
    use crate::identity::IdentityHasher;

    let parse = |player_strike: Option<serde_json::Value>, mob_strike: Option<serde_json::Value>| {
        let mut player = serde_json::json!({ "model": "p/m", "habitus": habitus(5.0) });
        if let Some(strike) = player_strike {
            player["strike"] = strike;
        }
        let mut mob = serde_json::json!({ "model": "p/m", "habitus": habitus(3.0) });
        if let Some(strike) = mob_strike {
            mob["strike"] = strike;
        }
        parse_alone::<ActorsContent>(
            &serde_json::json!({
                "player": "t:player",
                "seen_from_level": 4,
                "seen_range_at_threshold": 0.4,
                "kinds": { "t:player": player, "t:mob": mob },
            })
            .to_string(),
        )
    };
    let fine = serde_json::json!({ "strength": 10, "interval_s": 0.5, "after_break_s": 0.5 });
    let loaded = parse(Some(fine.clone()), None).expect("player strike loads without hunt or windup");
    assert_eq!(loaded.player_strike(), Some(StrikeContent { strength: 10, interval_s: 0.5, after_break_s: 0.5 }));
    assert!(!loaded.bashes(), "player strike must not mark any kind as bashing");
    assert!(!loaded.hunt_table().bashes(), "player strike must not allocate mob bashing table");

    assert!(
        parse(None, Some(fine.clone()))
            .is_err_and(|why| why.contains("t:mob") && why.contains("strike is the player kind's alone")),
        "strike is refused on non-player kinds"
    );
    for name in ["strength", "interval_s", "after_break_s"] {
        let mut missing = fine.clone();
        missing.as_object_mut().expect("an object").remove(name);
        assert!(parse(Some(missing), None).is_err_and(|why| why.contains(name)), "{name} stated");
    }
    for (name, value) in [
        ("strength", serde_json::json!(0)),
        ("strength", serde_json::json!(MAX_TOUGHNESS + 1)),
        ("interval_s", serde_json::json!(0.0)),
        ("interval_s", serde_json::json!(MAX_BASH_INTERVAL_S + 1.0)),
        ("after_break_s", serde_json::json!(-0.1)),
        ("after_break_s", serde_json::json!(MAX_BASH_INTERVAL_S + 1.0)),
        ("windup_s", serde_json::json!(0.2)),
    ] {
        let mut changed = fine.clone();
        changed[name] = value.clone();
        assert!(parse(Some(changed), None).is_err(), "{name} {value}");
    }
    let no_pause = parse(Some(serde_json::json!({ "strength": 10, "interval_s": 0.5, "after_break_s": 0.0 })), None)
        .expect("zero after_break_s disables the pause");
    assert_eq!(no_pause.player_strike(), Some(StrikeContent { strength: 10, interval_s: 0.5, after_break_s: 0.0 }));
    let short = parse(Some(serde_json::json!({ "strength": 10, "interval_s": 0.01, "after_break_s": 0.5 })), None)
        .expect("positive");
    assert!(short.validate_against_tick(30).is_err_and(|why| why.contains("strike.interval_s")));
    assert_eq!(short.validate_against_tick(100), Ok(()));

    let identity = |actors: &ActorsContent| {
        let (mut structural, mut tuning) = (IdentityHasher::new(), IdentityHasher::new());
        actors.feed_structural(&mut structural);
        actors.feed_tunable(&mut tuning);
        (structural.finish(), tuning.finish())
    };
    let with_strike = |strike: Option<StrikeContent>| {
        let mut actors = loaded.clone();
        actors.kinds.get_mut("t:player").expect("player").strike = strike;
        identity(&actors)
    };
    let base_strike = StrikeContent { strength: 11, interval_s: 0.5, after_break_s: 0.5 };
    let on = with_strike(Some(base_strike));
    assert_ne!(with_strike(None).0, on.0, "presence of strike is structural");
    for retuned in [
        StrikeContent { strength: 12, ..base_strike },
        StrikeContent { interval_s: 0.25, ..base_strike },
        StrikeContent { after_break_s: 0.25, ..base_strike },
    ] {
        let retuned = with_strike(Some(retuned));
        assert_eq!(retuned.0, on.0, "retuning strike keeps structural identity");
        assert_ne!(retuned.1, on.1, "retuning strike changes tunable identity");
    }
    assert_eq!(
        base_shared().actors().player_strike(),
        Some(StrikeContent { strength: 11, interval_s: 0.5, after_break_s: 0.5 }),
        "base player kind declares its bare-handed strike in content"
    );
}

/// Every block of the base set is classified by name as one `zombie_1` breaks or one that holds against it; any
/// block added to the base set must be put in one list or the other.
#[test]
fn zombie_1_breaks_soft_and_wooden_blocks_and_tougher_walls_hold() {
    let set = base_shared();
    let bash = set.actors().kinds["mork.bestiary:zombie_1"].bash.expect("zombie_1 bashes");
    let breaks = [
        "mork.building-blocks:wood",
        "mork.natural-world:dirt",
        "mork.natural-world:grass",
        "mork.structures:glass",
        "mork.structures:ladder_nx",
        "mork.structures:ladder_nz",
        "mork.structures:ladder_px",
        "mork.structures:ladder_pz",
        "mork.structures:lamp",
    ];
    let holds = [
        "mork.building-blocks:brick",
        "mork.building-blocks:plaster",
        "mork.building-blocks:slab_stone",
        "mork.building-blocks:soiled_plaster",
        "mork.building-blocks:soiled_stone",
        "mork.building-blocks:wall_stone",
        "mork.manufactured-blocks:concrete",
        "mork.natural-world:gravel",
        "mork.natural-world:stone",
    ];
    let mut seen = std::collections::BTreeSet::new();
    for (name, block) in set.blocks().in_id_order() {
        let toughness = block.block.toughness.unwrap_or_else(|| panic!("{name} has no toughness"));
        assert!(seen.insert(name), "duplicate block {name}");
        match (breaks.contains(&name), holds.contains(&name)) {
            (true, false) => assert!(
                bash.strength > toughness.threshold,
                "{name} should break: strength {} <= threshold {}",
                bash.strength,
                toughness.threshold
            ),
            (false, true) => assert!(
                bash.strength <= toughness.threshold,
                "{name} should hold: strength {} > threshold {}",
                bash.strength,
                toughness.threshold
            ),
            (true, true) => panic!("{name} is in both breaks and holds"),
            (false, false) => panic!("{name} is in neither breaks nor holds"),
        }
    }
    let expected: std::collections::BTreeSet<&str> = breaks.into_iter().chain(holds).collect();
    assert_eq!(seen, expected, "every listed block is in the base set");
}

#[test]
fn a_content_without_one_hunting_kind_names_the_kinds_that_hunt() {
    let base_set = base_shared();
    let base = base_set.actors();
    let zombie = base.kinds["mork.bestiary:zombie_1"].clone();

    let mut none = base.clone();
    none.kinds.values_mut().for_each(|kind| kind.hunt = None);
    assert_eq!(none.hunting_kind(), Err(vec![]));

    let mut two = base.clone();
    let other = two.kinds.keys().find(|key| key.as_str() != "mork.bestiary:zombie_1").expect("another kind").clone();
    let other_kind = two.kinds.get_mut(&other).expect("the other kind");
    other_kind.sight = zombie.sight;
    other_kind.hunt = zombie.hunt;
    let mut named = vec!["mork.bestiary:zombie_1", other.as_str()];
    named.sort_unstable();
    assert_eq!(two.hunting_kind(), Err(named));
}

#[test]
fn herd_requires_wander_and_each_of_its_values_is_stated_and_bounded() {
    let kind = |herd: serde_json::Value, wandering: bool| {
        let mut mob = serde_json::json!({
            "model": "p/m",
            "habitus": habitus(3.0),
            "herd": herd,
        });
        if wandering {
            mob["wander"] =
                serde_json::json!({ "pace_m_per_s": 0.9, "pause_min_s": 2.5, "pause_max_s": 5.5, "radius_m": 6.0 });
        }
        parse_alone::<ActorsContent>(
            &serde_json::json!({
                "player": "t:player",
                "seen_from_level": 4,
                "seen_range_at_threshold": 0.4,
                "kinds": { "t:player": { "model": "p/m", "habitus": habitus(5.0) }, "t:mob": mob },
            })
            .to_string(),
        )
    };
    let fine =
        serde_json::json!({ "pace_m_per_s": 0.5, "rest_min_s": 300.0, "rest_max_s": 900.0, "roam_radius_m": 600.0 });
    assert!(kind(fine.clone(), true).is_ok_and(|actors| actors.herds() && actors.herd_table().any()));
    assert!(kind(fine.clone(), false).is_err_and(|why| why.contains("t:mob") && why.contains("herd requires wander")));

    for name in ["pace_m_per_s", "rest_min_s", "rest_max_s", "roam_radius_m"] {
        let mut missing = fine.clone();
        missing.as_object_mut().expect("an object").remove(name);
        assert!(kind(missing, true).is_err_and(|why| why.contains(name)), "{name} stated");
        let mut non_number = fine.clone();
        non_number[name] = serde_json::json!("not_a_number");
        assert!(kind(non_number, true).is_err(), "{name} must be a number");
    }
    let changed = |name: &str, value: serde_json::Value| {
        let mut changed = fine.clone();
        changed[name] = value;
        kind(changed, true)
    };
    for (name, value) in [
        ("pace_m_per_s", serde_json::json!(0.0)),
        ("pace_m_per_s", serde_json::json!(-0.5)),
        ("pace_m_per_s", serde_json::json!(MIN_HERD_PACE_M_PER_S / 2.0)),
        ("pace_m_per_s", serde_json::json!(3.01)),
        ("rest_min_s", serde_json::json!(0.0)),
        ("rest_min_s", serde_json::json!(-1.0)),
        ("rest_min_s", serde_json::json!(MAX_HERD_REST_S + 1.0)),
        ("rest_max_s", serde_json::json!(299.0)),
        ("rest_max_s", serde_json::json!(MAX_HERD_REST_S + 1.0)),
        ("roam_radius_m", serde_json::json!(0.0)),
        ("roam_radius_m", serde_json::json!(-10.0)),
        ("roam_radius_m", serde_json::json!(MAX_HERD_ROAM_RADIUS_M + 1.0)),
    ] {
        let named = format!("t:mob: herd.{name} ");
        assert!(changed(name, value.clone()).is_err_and(|why| why.contains(&named)), "{name} {value}");
    }
    // Non-finite floats are refused directly on the struct.
    let valid_herd = HerdContent { pace_m_per_s: 0.5, rest_min_s: 300.0, rest_max_s: 900.0, roam_radius_m: 600.0 };
    for bad in [
        HerdContent { pace_m_per_s: f32::NAN, ..valid_herd },
        HerdContent { pace_m_per_s: f32::INFINITY, ..valid_herd },
        HerdContent { rest_min_s: f32::NAN, ..valid_herd },
        HerdContent { rest_max_s: f32::INFINITY, ..valid_herd },
        HerdContent { roam_radius_m: f32::NAN, ..valid_herd },
    ] {
        assert!(bad.validate().is_err(), "{bad:?}");
    }
    // Exact bounds succeed.
    assert!(changed("pace_m_per_s", serde_json::json!(MIN_HERD_PACE_M_PER_S)).is_ok());
    assert!(changed("pace_m_per_s", serde_json::json!(3.0)).is_ok());
    assert!(changed("rest_max_s", serde_json::json!(300.0)).is_ok());
    assert!(changed("rest_max_s", serde_json::json!(MAX_HERD_REST_S)).is_ok());
    assert!(changed("roam_radius_m", serde_json::json!(MAX_HERD_ROAM_RADIUS_M)).is_ok());
    assert!(changed("extra", serde_json::json!(1.0)).is_err(), "unknown fields refused");

    // Rest below one server tick is refused against tick_hz.
    let mut brief = fine;
    (brief["rest_min_s"], brief["rest_max_s"]) = (serde_json::json!(0.01), serde_json::json!(1.0));
    let short = kind(brief, true).expect("positive rest_min_s parses alone");
    assert!(short.validate_against_tick(30).is_err_and(|why| why.contains("herd.rest_min_s")));
    assert_eq!(short.validate_against_tick(100), Ok(()));

    // Base zombie_1 carries the designed herd defaults.
    let base = base_shared();
    assert_eq!(base.actors().kinds["mork.bestiary:zombie_1"].herd, Some(valid_herd));
}

#[test]
fn whether_a_kind_herds_is_structural_and_its_values_are_tuning() {
    use crate::content::{Identified, Structural};
    use crate::identity::IdentityHasher;

    let identity = |actors: &ActorsContent| {
        let (mut structural, mut tuning) = (IdentityHasher::new(), IdentityHasher::new());
        actors.feed_structural(&mut structural);
        actors.feed_tunable(&mut tuning);
        (structural.finish(), tuning.finish())
    };
    let base = base_shared().actors().clone();
    let with = |herd: Option<HerdContent>| {
        let mut actors = base.clone();
        actors.kinds.get_mut("mork.bestiary:zombie_1").expect("the base zombie").herd = herd;
        identity(&actors)
    };
    let base_herd = HerdContent { pace_m_per_s: 0.5, rest_min_s: 300.0, rest_max_s: 900.0, roam_radius_m: 600.0 };
    let herded = with(Some(base_herd));
    assert_ne!(with(None).0, herded.0);
    for retuned in [
        HerdContent { pace_m_per_s: 0.6, ..base_herd },
        HerdContent { rest_min_s: 240.0, ..base_herd },
        HerdContent { rest_max_s: 1200.0, ..base_herd },
        HerdContent { roam_radius_m: 800.0, ..base_herd },
    ] {
        let retuned = with(Some(retuned));
        assert_eq!(retuned.0, herded.0);
        assert_ne!(retuned.1, herded.1);
    }
}
