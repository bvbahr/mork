use serde_json::{Value, json};

use super::*;
use crate::content::Content;
use crate::content::tests_support::base_shared;
use crate::world::worldgen::{MORK_MAX_WALLS, MorkWorldgen};

#[test]
fn every_role_names_a_block_and_every_shape_is_bounded() {
    let shared = base_shared();
    let (blocks, base) = (&shared.blocks, &shared.worldgen);
    let resolved = base.resolve(blocks).expect("the base roles name blocks");
    assert_eq!(resolved.validate_against_blocks(&blocks.table()), Ok(()));
    let mut unknown = base.clone();
    unknown.roles.window = "mork.test:nothing".to_owned();
    assert!(unknown.validate().is_ok() && unknown.resolve(blocks).is_err(), "a well-formed name of no block");
    let mut cube = base.clone();
    cube.roles.ladder = base.roles.slab.clone();
    assert!(cube.validate().is_ok() && cube.resolve(blocks).is_err(), "a role of a ladder that names a cube");
    let mut unqualified = base.clone();
    unqualified.roles.rock = "stone".to_owned();
    assert!(unqualified.validate().is_err());
    for walls in [vec![], vec![base.roles.slab.clone(); MORK_MAX_WALLS + 1]] {
        let count = walls.len();
        let roles = RolesContent { walls, ..base.roles.clone() };
        let outside = format!("roles.walls {count} is outside 1..={MORK_MAX_WALLS}");
        assert_eq!(WorldgenContent { roles, ..base.clone() }.validate(), Err(outside));
    }
    let low = WorldgenContent { shape: MorkShape { storey: 6, ..base.shape }, ..base.clone() };
    assert_eq!(low.validate(), Err("shape.storey 6 is outside 7..=32".to_owned()), "too low for its windows and lamp");
    let storey = base.shape.storey;
    let through = WorldgenContent { shape: MorkShape { door_height: storey, ..base.shape }, ..base.clone() };
    let ceiling = format!("shape.door_height {storey} is outside 1..={}", storey - 1);
    assert_eq!(through.validate(), Err(ceiling), "a door through the ground floor's ceiling");
    let step = WorldgenContent { shape: MorkShape { roof_wall_rise: 1, ..base.shape }, ..base.clone() };
    assert_eq!(
        step.validate(),
        Err("shape.roof_wall_rise 1 is outside 2..=16".to_owned()),
        "a wall of one voxel is a step the climber walks off"
    );
    let open = WorldgenContent { shape: MorkShape { cave_skin: -1, ..base.shape }, ..base.clone() };
    assert!(open.validate().is_err_and(|why| why.starts_with("shape.cave_skin -1 ")));
    let bad_soil = WorldgenContent { shape: MorkShape { soil_angle: -1, ..base.shape }, ..base.clone() };
    assert_eq!(bad_soil.validate(), Err("shape.soil_angle -1 is outside 0..=89".to_owned()));
    let inverted =
        WorldgenContent { shape: MorkShape { soil_angle: 55, rock_angle: 50, ..base.shape }, ..base.clone() };
    assert_eq!(inverted.validate(), Err("shape.rock_angle 50 is outside 55..=89".to_owned()));
    let too_steep = WorldgenContent { shape: MorkShape { rock_angle: 90, ..base.shape }, ..base.clone() };
    assert_eq!(too_steep.validate(), Err("shape.rock_angle 90 is outside 50..=89".to_owned()));
    // A shape JSON omitting soil_angle/rock_angle gets the defaults.
    let legacy_shape: MorkShape = serde_json::from_value(json!({
        "overhang": 32,
        "cave_skin": 8,
        "subsoil_depth": 3,
        "plot_margin": 8,
        "storey": 8,
        "foundation": 6,
        "door_height": 4,
        "roof_wall_rise": 2
    }))
    .expect("legacy shape without slope angles deserializes with defaults");
    assert_eq!(legacy_shape.soil_angle, crate::world::worldgen::DEFAULT_SOIL_ANGLE);
    assert_eq!(legacy_shape.rock_angle, crate::world::worldgen::DEFAULT_ROCK_ANGLE);
    let not_a_ladder = MorkWorldgen { ladder: resolved.slab, ..resolved };
    assert_eq!(
        not_a_ladder.validate_against_blocks(&blocks.table()),
        Err(format!("block {} is not a ladder facing +z", resolved.slab))
    );
    let walled = |wall_kinds| MorkWorldgen { wall_kinds, ..resolved }.validate_against_blocks(&blocks.table());
    assert_eq!(walled(0), Err(format!("wall_kinds 0 is outside 1..={MORK_MAX_WALLS}")));
    assert!(!resolved.is_faceted());
    let faceted_no_map = WorldgenContent { faceted: true, map: None, ..base.clone() };
    assert_eq!(faceted_no_map.validate(), Err("faceted is set without map".to_owned()));
    let faceted_with_map = WorldgenContent { faceted: true, ..base.clone() };
    assert_eq!(faceted_with_map.validate(), Ok(()));
    assert!(faceted_with_map.resolve(blocks).expect("resolves").is_faceted());
    assert_eq!(
        MorkWorldgen { faceted: 2, ..resolved }.validate_against_blocks(&blocks.table()),
        Err("faceted 2 is outside 0..=1".to_owned())
    );
}

#[test]
fn slope_angles_affect_structural_digest_only_when_faceted() {
    let digest = |wg: &WorldgenContent| {
        let mut h = crate::identity::IdentityHasher::new();
        wg.feed_structural(&mut h);
        h.finish()
    };
    let base = base_shared().worldgen.clone();
    assert!(!base.faceted, "base worldgen is ordinary (non-faceted)");
    let other_angles =
        WorldgenContent { shape: MorkShape { soil_angle: 35, rock_angle: 60, ..base.shape }, ..base.clone() };
    assert_eq!(
        digest(&base),
        digest(&other_angles),
        "ordinary worlds must keep the same structural digest when unused slope angles change"
    );

    let faceted_base = WorldgenContent { faceted: true, ..base };
    let faceted_soil =
        WorldgenContent { shape: MorkShape { soil_angle: 35, ..faceted_base.shape }, ..faceted_base.clone() };
    let faceted_rock =
        WorldgenContent { shape: MorkShape { rock_angle: 60, ..faceted_base.shape }, ..faceted_base.clone() };
    assert_ne!(digest(&faceted_base), digest(&faceted_soil), "faceted digest changes with soil_angle");
    assert_ne!(digest(&faceted_base), digest(&faceted_rock), "faceted digest changes with rock_angle");
}

/// A map that names everything a map can, for each rule to break one thing of.
pub(in crate::content) fn map() -> Value {
    let place = |level_radius, rank, with_buildings: bool| {
        if with_buildings {
            json!({
                "level_radius": level_radius,
                "rank": rank,
                "asks": "a:path",
                "buildings": {
                    "plot_step": 32,
                    "max_buildings": 12,
                    "main_road_reach": 24,
                    "along_road": {"a:shop": 2},
                    "plans": {"a:hut": 3}
                }
            })
        } else {
            json!({"level_radius": level_radius, "rank": rank, "asks": "a:path"})
        }
    };
    let road = |surface: &str, otherwise: Option<&str>| json!({"half_width": 5, "rise": 10, "cut": 30, "tunnel": 500, "surface": surface, "else": otherwise});
    let country = |home: [i32; 2]| {
        json!({"home": home, "base": 0, "octaves": [10, 10, 2, 0], "push": 77, "settled": 200,
               "sizes": {"a:big": 100, "a:small": 156}})
    };
    json!({
        "countries": {"a:east": country([96, 104]), "a:west": country([154, 104])},
        "blend": 28,
        "start": {"country": "a:east", "calm": 1024, "fade": 6144},
        "places": {"a:big": place(112, 2, true), "a:small": place(48, 1, false)},
        "crossroads": {"level_radius": 16, "asks": "a:path"},
        "spacing": {"least": 900, "more": 1000, "stretch": 12},
        "centre": {"place": "a:big", "joined_by": "a:paved"},
        "roads": {"a:paved": road("a:tar", Some("a:path")), "a:path": road("a:earth", None)},
        "way": {"steep": 160, "across": 6, "turn": 24, "lean": 400, "wild": 1020, "climb": 8},
        "lone": {"a:shed": {"plan": "a:hut", "odds": {"a:east": 3, "a:west": 1}}},
        "lone_density": 20,
    })
}

/// The map with each value put in at its place, a path of keys.
fn changed(changes: &[(&str, Value)]) -> Result<MapContent, serde_json::Error> {
    let mut map = map();
    for (path, value) in changes {
        let (of, key) = path.rsplit_once('/').expect("a path of keys");
        map.pointer_mut(of).expect("the map has it")[key] = value.clone();
    }
    serde_json::from_value(map)
}

#[test]
fn a_map_that_cannot_be_worked_out_is_refused_by_entry() {
    let refusal = |changes: &[(&str, Value)]| changed(changes).expect("the keys of a map").validate().err();
    assert_eq!(refusal(&[]), None);
    let country = || map()["countries"]["a:east"].clone();
    let many: serde_json::Map<String, Value> = (0..9)
        .map(|i| {
            let mut country = country();
            country["home"] = json!([i, 0]);
            (format!("a:c{i}"), country)
        })
        .collect();
    // The two that countries' sizes name stay among the nine.
    let places: serde_json::Map<String, Value> = ["a:big", "a:small", "a:c", "a:d", "a:e", "a:f", "a:g", "a:h", "a:i"]
        .map(|name| (name.to_owned(), map()["places"]["a:big"].clone()))
        .into_iter()
        .collect();
    // Likewise the two that places ask for.
    let roads: serde_json::Map<String, Value> = ["a:paved", "a:path", "a:c", "a:d"]
        .map(|name| (name.to_owned(), map()["roads"]["a:path"].clone()))
        .into_iter()
        .collect();
    let kinds: serde_json::Map<String, Value> =
        (0..17).map(|i| (format!("a:l{i}"), map()["lone"]["a:shed"].clone())).collect();
    let shed = |key: &str| format!("/lone/a:shed/{key}");
    let east = |key: &str| format!("/countries/a:east/{key}");
    let paved = |key: &str| format!("/roads/a:paved/{key}");
    let refused: Vec<(String, Value, &str)> = vec![
        ("/countries".into(), json!({}), "countries, their number, 0 is outside 1..=8"),
        ("/countries".into(), many.into(), "countries, their number, 9 is outside 1..=8"),
        ("/blend".into(), json!(0), "blend 0 is outside 1..=1024"),
        ("/countries/East".into(), country(), "country \"East\""),
        (east("home"), json!([256, 0]), "country a:east: home 256 is outside 0..=255"),
        (east("home"), json!([154, 104]), "countries a:east and a:west have the same home"),
        (east("settled"), json!(256), "country a:east: settled 256 is outside 0..=255"),
        (east("push"), json!(-1), "country a:east: push -1 is outside 0.."),
        (east("octaves"), json!([10, -1, 2, 0]), "country a:east: octaves -1 is outside 0.."),
        (east("base"), json!(1 << 20), "countries: base, octaves and push let the ground span"),
        (east("sizes"), json!({"a:none": 1}), "country a:east: sizes names a:none, which is no place"),
        (east("sizes"), json!({"a:big": 100, "a:small": 157}), "country a:east: sizes add to 257 of 256"),
        ("/start/country".into(), json!("a:north"), "start: country names a:north, which is not there"),
        ("/start/calm".into(), json!(-1), "start: calm -1 is outside 0..=1048575"),
        ("/start/fade".into(), json!(1024), "start: fade 1024 is outside 1025..=1048576"),
        ("/places".into(), places.into(), "places, their number, 9 is outside 1..=8"),
        ("/places/Big".into(), map()["places"]["a:big"].clone(), "place \"Big\""),
        ("/places/a:big/level_radius".into(), json!(321), "place a:big: level_radius 321 is outside 0..=320"),
        ("/places/a:big/asks".into(), json!("a:none"), "place a:big: asks names a:none, which is not there"),
        ("/crossroads".into(), Value::Null, "places are given without crossroads"),
        ("/crossroads/level_radius".into(), json!(-1), "crossroads: level_radius -1 is outside 0..=320"),
        ("/crossroads/asks".into(), json!("a:none"), "crossroads: asks names a:none, which is not there"),
        ("/spacing".into(), Value::Null, "places are given without spacing"),
        ("/spacing/least".into(), json!(-1), "spacing: least -1 is outside 0..=2688"),
        ("/spacing/more".into(), json!(2689), "spacing: more 2689 is outside 0..=2688"),
        ("/spacing/more".into(), json!(1789), "spacing: least and more together 2689 is outside 0..=2688"),
        ("/spacing/stretch".into(), json!(1025), "spacing: stretch 1025 is outside 0..=1024"),
        ("/centre/place".into(), json!("a:none"), "centre: place names a:none, which is not there"),
        ("/centre/joined_by".into(), json!("a:none"), "centre: joined_by names a:none, which is not there"),
        ("/roads".into(), roads.into(), "roads, their number, 4 is outside 0..=3"),
        ("/roads/Path".into(), map()["roads"]["a:path"].clone(), "road \"Path\""),
        (paved("surface"), json!("tar"), "road a:paved: surface \"tar\""),
        (paved("half_width"), json!(3), "road a:paved: half_width 3 is outside 4..=7"),
        (paved("half_width"), json!(8), "road a:paved: half_width 8 is outside 4..=7"),
        (paved("rise"), json!(0), "road a:paved: rise 0 is outside 1..=100"),
        (paved("cut"), json!(55), "road a:paved: cut 55 is outside 1..=54"),
        (paved("tunnel"), json!(35), "road a:paved: tunnel 35 is neither 0 nor inside 36..=500"),
        (paved("tunnel"), json!(501), "road a:paved: tunnel 501 is neither 0 nor inside 36..=500"),
        (paved("rise"), json!(23), "road a:paved: rise 23 is over 22, the steepest a road with a tunnel climbs"),
        (paved("else"), json!("a:none"), "road a:paved: else names a:none, which is not there"),
        (paved("else"), json!("a:paved"), "road a:paved: else leads back to itself"),
        (paved("else"), Value::Null, "roads a:path and a:paved: else does not settle which is the better"),
        ("/way".into(), Value::Null, "roads are given without way"),
        ("/way/steep".into(), json!(-1), "way: steep -1 is outside 0..=16777216"),
        ("/way/across".into(), json!((1 << 24) + 1), "way: across 16777217 is outside 0..=16777216"),
        ("/way/turn".into(), json!(-1), "way: turn -1 is outside 0.."),
        ("/way/lean".into(), json!(-1), "way: lean -1 is outside 0.."),
        ("/way/wild".into(), json!(-1), "way: wild -1 is outside 0.."),
        ("/way/climb".into(), json!(-1), "way: climb -1 is outside 0.."),
        ("/lone_density".into(), Value::Null, "lone is given without lone_density"),
        ("/lone".into(), Value::Null, "lone_density is given without lone"),
        ("/lone_density".into(), json!(-1), "lone_density -1 is outside 0..=244"),
        ("/lone_density".into(), json!(245), "lone_density 245 is outside 0..=244"),
        ("/lone".into(), json!({}), "lone, their number, 0 is outside 1..=16"),
        ("/lone".into(), kinds.into(), "lone, their number, 17 is outside 1..=16"),
        ("/lone/Shed".into(), map()["lone"]["a:shed"].clone(), "lone \"Shed\""),
        (shed("plan"), json!("hut"), "lone a:shed: plan \"hut\""),
        (shed("odds"), json!({"a:north": 1}), "lone a:shed: odds names a:north, which is not there"),
        ("/places/a:big/buildings/plot_step".into(), json!(15), "place a:big: buildings.plot_step 15 must be even"),
        ("/places/a:big/buildings/plans".into(), json!({}), "place a:big: buildings.plans must name at least one plan"),
        ("/places/a:big/buildings/plans".into(), json!({"a:hut": 0}), "place a:big: buildings.plans a:hut: weight 0"),
    ];
    for (path, value, why) in refused {
        let said = refusal(&[(&path, value)]);
        assert!(said.as_ref().is_some_and(|said| said.starts_with(why)), "{path}: {said:?}, not {why}");
    }
}

/// Each country's own land stays in the world here, and a place of the one under the other's push would not.
#[test]
fn a_country_s_push_is_held_against_every_country_s_land() {
    for (base, span) in [(-1000, "-1122..=122"), (1000, "-122..=1122")] {
        let both = [("/countries/a:east/base", json!(base)), ("/countries/a:west/push", json!(100 * 256))];
        for alone in both.clone() {
            assert_eq!(changed(&[alone]).expect("the keys of a map").validate(), Ok(()), "{base}");
        }
        let why = changed(&both).expect("the keys of a map").validate().expect_err(span);
        let want = format!("countries: base, octaves and push let the ground span {span}, past");
        assert!(why.starts_with(&want) && why.contains("push of a:west reach 100"), "{why}");
    }
}

#[test]
fn a_map_says_no_more_and_no_less_than_it_can_be_worked_out_from() {
    let refusal = |changes: &[(&str, Value)]| changed(changes).expect("the keys of a map").validate().err();
    let none = [("/places", json!({})), ("/countries/a:east/sizes", json!({})), ("/countries/a:west/sizes", json!({}))];
    assert_eq!(refusal(&none), Some("places, their number, 0 is outside 1..=8".to_owned()));

    // Without places there is a map of countries, and nothing that speaks of places.
    let bare = [
        ("/places", Value::Null),
        ("/crossroads", Value::Null),
        ("/spacing", Value::Null),
        ("/centre", Value::Null),
        ("/roads", json!({})),
        ("/way", Value::Null),
        ("/countries/a:east/sizes", json!({})),
        ("/countries/a:west/sizes", json!({})),
        ("/lone", Value::Null),
        ("/lone_density", Value::Null),
    ];
    assert_eq!(refusal(&bare), None);
    for (at, key) in [(1, "crossroads"), (2, "spacing"), (3, "centre"), (4, "roads"), (5, "way"), (8, "lone")] {
        let mut with = bare.clone();
        with[at].1 = map()[key].clone();
        assert_eq!(refusal(&with), Some(format!("{key} is given without places")));
    }

    // The keys that are not there yet, and any other.
    for key in ["/lone/a:shed/worth", "/countries/a:east/farms", "/way/bends"] {
        let why = changed(&[(key, json!(1))]).expect_err(key).to_string();
        assert!(why.starts_with("unknown field"), "{key}: {why}");
    }

    let blocks = &base_shared().blocks;
    let lib = std::sync::Arc::new(crate::world::buildings::CompiledLibrary::from_box_plans(&[
        ("a:hut", 8, 8),
        ("a:shop", 12, 12),
    ]));
    let mut resolvable = map();
    for road in ["a:paved", "a:path"] {
        resolvable["roads"][road]["surface"] = json!("mork.test:nothing");
    }
    let resolved = serde_json::from_value::<MapContent>(resolvable).expect("a map").resolve(
        blocks,
        std::sync::Arc::clone(&lib),
        None,
    );
    assert_eq!(resolved.err(), Some("road a:paved: surface names mork.test:nothing, which is no block".to_owned()));

    let mut missing_plan = map();
    for road in ["a:paved", "a:path"] {
        missing_plan["roads"][road]["surface"] = json!(base_shared().worldgen.roles.rock);
    }
    missing_plan["lone"]["a:shed"]["plan"] = json!("a:missing");
    let resolved = serde_json::from_value::<MapContent>(missing_plan).expect("a map").resolve(blocks, lib, None);
    assert_eq!(resolved.err(), Some("lone a:shed: plan names a:missing, which is no building plan".to_owned()));

    assert_eq!(crate::world::map::place_plot_count(256, 36), 213, "shipped town plot count");
    assert_eq!(crate::world::map::place_plot_count(256, 36) * 4, 852, "shipped town max candidate spots");
    let too_many_plots =
        changed(&[("/places/a:big/level_radius", json!(256)), ("/places/a:big/buildings/plot_step", json!(16))])
            .expect("valid json")
            .validate()
            .expect_err("place exceeding MAX_PLACE_PLOTS must be refused");
    assert!(too_many_plots.contains("plots"), "unexpected plot bound refusal: {too_many_plots}");
}
