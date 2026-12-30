use serde_json::{Value, json};

use super::*;
use crate::content::Content;
use crate::content::tests_support::base_shared;
use crate::world::map::Layers;
use crate::world::worldgen::{MORK_MAX_WALLS, MorkSteppedGround, MorkWorldgen};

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
    let floor = MorkSteppedGround { reach: 16, tile: 8, ..MorkSteppedGround::default() };
    // The same refusal of a resolved worldgen, patched into the state that the content's check keeps out.
    let patched = MorkWorldgen { stepped: floor, ..faceted_with_map.resolve(blocks).expect("resolves") };
    assert_eq!(
        patched.validate_against_blocks(&blocks.table()),
        Err("faceted is set with stepped, whose floor only the noise ground is laid over".to_owned())
    );
    assert_eq!(WorldgenContent { stepped: floor, ..base.clone() }.validate(), Ok(()));
    assert_eq!(
        WorldgenContent { stepped: floor, ..faceted_with_map.clone() }.validate(),
        Err("faceted is set with stepped, whose floor only the noise ground is laid over".to_owned())
    );
    assert_eq!(
        MorkWorldgen { faceted: 2, ..resolved }.validate_against_blocks(&blocks.table()),
        Err("faceted 2 is outside 0..=1".to_owned())
    );
}

/// Faceted ground says how steep it is walked up, no default standing in for it, and a set may only name a slope that
/// every reader has room for.
#[test]
fn a_walk_slope_faceted_ground_cannot_keep_is_refused_by_name() {
    use crate::movement::facets::Limit;

    let shared = base_shared();
    let (blocks, base) = (&shared.blocks, &shared.worldgen);
    let with = |faceted, walk_slope_sq| WorldgenContent { faceted, walk_slope_sq, ..base.clone() };
    assert_eq!(with(true, None).validate(), Err("faceted is set without walk_slope_sq".to_owned()));
    assert_eq!(with(false, None).validate(), Ok(()), "cube ground walks up no slope");
    let most = Limit::MOST_SQUARED_TANGENT;
    for squared in [0, most + 1] {
        let outside = format!("walk_slope_sq {squared} is outside 1..=275497");
        for faceted in [false, true] {
            assert_eq!(with(faceted, Some(squared)).validate(), Err(outside.clone()));
        }
        let mut resolved = with(true, Some(1)).resolve(blocks).expect("resolves");
        resolved.walk_slope_sq = squared;
        assert_eq!(resolved.validate_against_blocks(&blocks.table()), Err(outside));
    }
    for squared in [1, most] {
        assert_eq!(with(true, Some(squared)).validate(), Ok(()));
    }
}

/// How steep the ground is decides nothing of what it is made of, so a shape has no angle to give.
#[test]
fn a_shape_that_names_a_slope_angle_is_refused() {
    let shape = json!({
        "overhang": 32, "cave_skin": 8, "subsoil_depth": 3, "plot_margin": 8, "storey": 8,
        "foundation": 6, "door_height": 4, "roof_wall_rise": 2
    });
    assert!(serde_json::from_value::<MorkShape>(shape.clone()).is_ok());
    for angle in ["soil_angle", "rock_angle"] {
        let mut with = shape.clone();
        with[angle] = json!(50);
        let refused = serde_json::from_value::<MorkShape>(with).expect_err("no such number");
        assert!(refused.to_string().starts_with(&format!("unknown field `{angle}`")), "{refused}");
    }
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
               "sizes": {"a:big": 100, "a:small": 156}, "surface": "a:moss", "subsoil": "a:peat",
               "place_surface": "a:lawn", "place_subsoil": "a:loam"})
    };
    json!({
        "countries": {"a:east": country([96, 104]), "a:west": country([154, 104])},
        "blend": 28,
        "fray": 6,
        "start": {"country": "a:east", "calm": 1024, "fade": 6144},
        "places": {"a:big": place(112, 2, true), "a:small": place(48, 1, false)},
        "crossroads": {"level_radius": 16, "asks": "a:path"},
        "spacing": {"least": 900, "more": 1000, "stretch": 12},
        "centre": {"place": "a:big", "joined_by": "a:paved"},
        "roads": {"a:paved": road("a:tar", Some("a:path")), "a:path": road("a:earth", None)},
        "way": {"steep": 160, "across": 6, "turn": 24, "lean": 400, "wild": 1020, "climb": 8,
                "bend_reach": 0, "bend_length": 1700, "bend": 12},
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
        ("/fray".into(), json!(-1), "fray -1 is outside 0..=255"),
        ("/fray".into(), json!(256), "fray 256 is outside 0..=255"),
        ("/countries/East".into(), country(), "country \"East\""),
        (east("home"), json!([256, 0]), "country a:east: home 256 is outside 0..=255"),
        (east("home"), json!([154, 104]), "countries a:east and a:west have the same home"),
        (east("settled"), json!(256), "country a:east: settled 256 is outside 0..=255"),
        (east("push"), json!(-1), "country a:east: push -1 is outside 0.."),
        (east("octaves"), json!([10, -1, 2, 0]), "country a:east: octaves -1 is outside 0.."),
        (east("base"), json!(1 << 20), "countries: base, octaves and push let the ground span"),
        (east("sizes"), json!({"a:none": 1}), "country a:east: sizes names a:none, which is no place"),
        (east("sizes"), json!({"a:big": 100, "a:small": 157}), "country a:east: sizes add to 257 of 256"),
        (east("surface"), json!("moss"), "country a:east: surface \"moss\""),
        (east("subsoil"), json!("peat"), "country a:east: subsoil \"peat\""),
        (east("place_surface"), json!("lawn"), "country a:east: place_surface \"lawn\""),
        (east("place_subsoil"), json!("loam"), "country a:east: place_subsoil \"loam\""),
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
        ("/way/bend_reach".into(), json!(193), "way: bend_reach 193 is outside 0..=192"),
        ("/way/bend_length".into(), json!(639), "way: bend_length 639 is outside 640..=3764"),
        ("/way/bend".into(), json!(-1), "way: bend -1 is outside 0.."),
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

    let (blocks, roles) = (&base_shared().blocks, base_shared().worldgen().layers());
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
        roles,
        None,
    );
    assert_eq!(resolved.err(), Some("road a:paved: surface names mork.test:nothing, which is no block".to_owned()));

    let mut missing_plan = map();
    for road in ["a:paved", "a:path"] {
        missing_plan["roads"][road]["surface"] = json!(base_shared().worldgen.roles.rock);
    }
    missing_plan["lone"]["a:shed"]["plan"] = json!("a:missing");
    let resolved = serde_json::from_value::<MapContent>(missing_plan).expect("a map").resolve(blocks, lib, roles, None);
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

/// A country's ground, and that of its places, are of blocks that a generator can lay, and what it leaves out has one
/// meaning.
#[test]
fn a_country_s_ground_is_of_the_blocks_it_names() {
    let refusal = |changes: &[(&str, Value)]| changed(changes).expect("the keys of a map").validate().err();
    // A country says what its places stand on only beside a ground of its own, of which one of the two is enough.
    let east = |fields: &[&str]| {
        let without: Vec<_> = fields.iter().map(|field| (format!("/countries/a:east/{field}"), Value::Null)).collect();
        refusal(&without.iter().map(|(path, value)| (path.as_str(), value.clone())).collect::<Vec<_>>())
    };
    let why = |field| Some(format!("country a:east: {field} is given without surface or subsoil"));
    assert_eq!(east(&["surface", "subsoil"]), why("place_surface"));
    assert_eq!(east(&["surface", "subsoil", "place_surface"]), why("place_subsoil"));
    for fields in [&["surface"][..], &["subsoil"], &["surface", "subsoil", "place_surface", "place_subsoil"]] {
        assert_eq!(east(fields), None, "without {fields:?}");
    }

    let (blocks, roles) = (&base_shared().blocks, base_shared().worldgen().layers());
    let no_plans = std::sync::Arc::new(crate::world::buildings::CompiledLibrary::from_box_plans(&[]));
    // A country's ground is of the blocks it names, and of the roles' where it names none. Its places stand on those it
    // names for them, and on its own ground where it names none.
    let rock = &base_shared().worldgen.roles.rock;
    let layered = |named: [(&str, &str); 2]| {
        let mut map = map();
        for key in ["roads", "places", "crossroads", "spacing", "centre", "way", "lone", "lone_density"] {
            map.as_object_mut().expect("a map").remove(key);
        }
        for country in ["a:east", "a:west"] {
            map["countries"][country].as_object_mut().expect("a country").remove("sizes");
            for field in ["surface", "subsoil", "place_surface", "place_subsoil"] {
                map["countries"][country][field] = Value::Null;
            }
        }
        for (field, block) in named {
            map["countries"]["a:west"][field] = json!(block);
        }
        serde_json::from_value::<MapContent>(map).expect("a map").resolve(
            blocks,
            std::sync::Arc::clone(&no_plans),
            roles,
            None,
        )
    };
    let stone = blocks.id(rock).expect("the roles' rock");
    let layers = |named| {
        let countries = layered(named).expect("a map of countries alone").countries;
        assert_eq!([countries[0].layers, countries[0].place_layers], [roles; 2]);
        [countries[1].layers, countries[1].place_layers]
    };
    let (rocky, all_rock) = (Layers { surface: stone, ..roles }, Layers { surface: stone, subsoil: stone });
    assert_eq!(layers([("surface", rock); 2]), [rocky; 2]);
    assert_eq!(layers([("surface", rock), ("place_subsoil", rock)]), [rocky, all_rock]);
    let grass = &base_shared().worldgen.roles.surface;
    assert_eq!(layers([("surface", rock), ("place_surface", grass)]), [rocky, roles]);
    let (facing, _) = blocks
        .in_id_order()
        .find(|(_, block)| block.block.shape == crate::content::blocks::BlockShape::Ladder)
        .expect("a facing of a ladder");
    for field in ["surface", "subsoil", "place_surface", "place_subsoil"] {
        for (block, why) in [("mork.test:nothing", "which is no block"), (facing, "which only a building lays")] {
            let refused = layered([(field, block); 2]).expect_err(field);
            let named = format!("country a:west: {field} names {block}, ");
            assert!(refused.starts_with(&named) && refused.ends_with(why), "{refused}");
        }
    }
}

/// Minimal valid `plants` matching `map()`'s two countries (`a:east`, `a:west`).
fn plants() -> Value {
    let kind = |shape: &str, radius_mm: i32, height_mm: i32, tree: bool| {
        json!({
            "shape": shape,
            "radius_mm": radius_mm,
            "height_mm": height_mm,
            "tree": tree,
            "toughness": {"threshold": 6, "durability": 80}
        })
    };
    let country = || {
        json!({
            "edge": 120,
            "thick": 200,
            "lone": 4,
            "rock": 10,
            "steep": 40,
            "dead": 32,
            "treeline": {"from": 170, "to": 230},
            "small_trees": [{"kind": "a:pine", "weight": 256}],
            "large_trees": [{"kind": "a:pine", "weight": 256}],
            "dead_tree": "a:dead",
            "small_rocks": [{"kind": "a:stone", "weight": 256}],
            "large_rocks": [{"kind": "a:boulder", "weight": 256}]
        })
    };
    json!({
        "kinds": {
            "a:pine": kind("pine_mid", 400, 9000, true),
            "a:dead": kind("dead", 450, 7000, true),
            "a:stone": kind("stone_low", 500, 500, false),
            "a:boulder": kind("boulder", 1500, 2000, false)
        },
        "countries": {
            "a:east": country(),
            "a:west": country()
        }
    })
}

fn plants_changed(changes: &[(&str, Value)]) -> Result<PlantsContent, serde_json::Error> {
    let mut p = plants();
    for (path, value) in changes {
        let (of, key) = path.rsplit_once('/').expect("a path of keys");
        p.pointer_mut(of).expect("plants has it")[key] = value.clone();
    }
    serde_json::from_value(p)
}

#[test]
fn plants_load_checks_enforce_bounds_radii_weights_and_country_match() {
    let m: MapContent = serde_json::from_value(map()).expect("valid map");
    let refusal = |changes: &[(&str, Value)]| plants_changed(changes).expect("parses").validate(&m).err();
    assert_eq!(refusal(&[]), None);

    let many_kinds: serde_json::Map<String, Value> =
        (0..17).map(|i| (format!("a:k{i}"), plants()["kinds"]["a:pine"].clone())).collect();
    let refused: Vec<(&str, Value, &str)> = vec![
        ("/kinds", json!({}), "kinds 0 is outside 1..=16"),
        ("/kinds", many_kinds.into(), "kinds 17 is outside 1..=16"),
        ("/kinds/a:pine/radius_mm", json!(0), "kinds.a:pine.radius_mm 0 is outside 1..=1500"),
        ("/kinds/a:pine/radius_mm", json!(1501), "kinds.a:pine.radius_mm 1501 is outside 1..=1500"),
        (
            "/kinds/a:pine/radius_mm",
            json!(501),
            "countries.a:east.small_trees[0] names a:pine whose radius_mm 501 exceeds 500",
        ),
        (
            "/kinds/a:dead/radius_mm",
            json!(501),
            "countries.a:east.dead_tree names a:dead whose radius_mm 501 exceeds 500",
        ),
        (
            "/kinds/a:stone/radius_mm",
            json!(501),
            "countries.a:east.small_rocks[0] names a:stone whose radius_mm 501 exceeds 500",
        ),
        ("/kinds/a:pine/height_mm", json!(0), "kinds.a:pine.height_mm 0 is outside 1..=32000"),
        ("/kinds/a:pine/height_mm", json!(32001), "kinds.a:pine.height_mm 32001 is outside 1..=32000"),
        ("/countries/a:east/edge", json!(257), "countries.a:east.edge 257 is outside 0..=256"),
        ("/countries/a:east/rock", json!(200), "countries.a:east.rock + steep (240) exceeds"),
        ("/countries/a:east/steep", json!(247), "countries.a:east.rock + steep (257) exceeds 256"),
        (
            "/countries/a:east/treeline",
            json!({"from": 200, "to": 200}),
            "countries.a:east.treeline.from (200) must be below to (200)",
        ),
        ("/countries/a:east/small_trees", json!([]), "countries.a:east.small_trees must not be empty"),
        (
            "/countries/a:east/large_trees",
            json!([{"kind": "a:pine", "weight": 255}]),
            "countries.a:east.large_trees weights sum to 255, expected 256",
        ),
        (
            "/countries/a:east/small_trees",
            json!([{"kind": "a:stone", "weight": 256}]),
            "countries.a:east.small_trees[0] names a:stone, which is not a tree",
        ),
        (
            "/countries/a:east/small_rocks",
            json!([{"kind": "a:pine", "weight": 256}]),
            "countries.a:east.small_rocks[0] names a:pine, which is not a rock",
        ),
        (
            "/countries/a:east/small_rocks",
            json!([{"kind": "a:none", "weight": 256}]),
            "countries.a:east.small_rocks[0] names a:none, which is no plant kind",
        ),
        ("/countries/a:east/dead_tree", Value::Null, "countries.a:east.dead_tree is required when dead chance > 0"),
        (
            "/countries/a:east/dead_tree",
            json!("a:stone"),
            "countries.a:east.dead_tree names a:stone, which is not a tree",
        ),
    ];
    for (path, value, why) in refused {
        if path == "/countries/a:east/rock" {
            // 200 + 40 = 240 is valid; test 220 + 40 = 260 instead.
            let said = refusal(&[(path, json!(220))]);
            assert!(
                said.as_deref().is_some_and(|s| s.starts_with("countries.a:east.rock + steep (260) exceeds 256")),
                "{said:?}"
            );
            continue;
        }
        let said = refusal(&[(path, value)]);
        assert!(said.as_deref().is_some_and(|s| s.starts_with(why)), "{path}: {said:?}, expected {why:?}");
    }

    // Because wood cover blends across borders, a country with thick=0, lone=0 still needs live
    // tree lists whenever another country has trees.
    let blended_empty = refusal(&[
        ("/countries/a:east/thick", json!(0)),
        ("/countries/a:east/lone", json!(0)),
        ("/countries/a:east/small_trees", json!([])),
    ]);
    assert!(
        blended_empty.as_deref().is_some_and(|s| s.starts_with("countries.a:east.small_trees must not be empty")),
        "{blended_empty:?}"
    );

    // Extra or missing country is refused.
    let mut missing = plants();
    missing["countries"].as_object_mut().expect("obj").remove("a:west");
    let err = serde_json::from_value::<PlantsContent>(missing).expect("parses").validate(&m).unwrap_err();
    assert_eq!(err, "countries misses map country a:west");

    let mut extra = plants();
    extra["countries"]["a:north"] = plants()["countries"]["a:east"].clone();
    let err = serde_json::from_value::<PlantsContent>(extra).expect("parses").validate(&m).unwrap_err();
    assert_eq!(err, "countries.a:north names no map country");

    // Plants without map are refused by WorldgenContent::validate.
    let base = base_shared().worldgen.clone();
    let p: PlantsContent = serde_json::from_value(plants()).expect("valid plants");
    let no_map = WorldgenContent { faceted: false, map: None, plants: Some(p), ..base };
    assert_eq!(no_map.validate(), Err("plants is set without map".to_owned()));
}

#[test]
fn plants_affect_structural_and_tunable_digests_only_when_faceted() {
    let structural = |wg: &WorldgenContent| {
        let mut h = crate::identity::IdentityHasher::new();
        wg.feed_structural(&mut h);
        h.finish()
    };
    let tunable = |wg: &WorldgenContent| {
        let mut h = crate::identity::IdentityHasher::new();
        wg.feed_tunable(&mut h);
        h.finish()
    };

    let base = base_shared();
    assert!(!base.worldgen.faceted);
    assert!(base.plants().is_none(), "non-faceted world exposes no PlantRules");

    // Changing plant rules on a non-faceted world changes neither structural nor tunable digest.
    let mut changed_struct = base.worldgen.clone();
    let some_kind = changed_struct
        .plants
        .as_mut()
        .expect("base carries site-generation plants")
        .kinds
        .values_mut()
        .next()
        .expect("kind");
    some_kind.radius_mm -= 10;
    some_kind.toughness.durability += 5;
    assert_eq!(structural(&base.worldgen), structural(&changed_struct));
    assert_eq!(tunable(&base.worldgen), tunable(&changed_struct));

    // On a faceted world, structural fields change structural digest while toughness changes only tunable.
    let faceted = WorldgenContent { faceted: true, ..base.worldgen.clone() };
    let mut faceted_radius = faceted.clone();
    faceted_radius.plants.as_mut().expect("plants").kinds.values_mut().next().expect("kind").radius_mm -= 10;
    assert_ne!(structural(&faceted), structural(&faceted_radius));
    assert_eq!(tunable(&faceted), tunable(&faceted_radius));

    let mut faceted_tough = faceted.clone();
    faceted_tough.plants.as_mut().expect("plants").kinds.values_mut().next().expect("kind").toughness.durability += 5;
    assert_eq!(structural(&faceted), structural(&faceted_tough));
    assert_ne!(tunable(&faceted), tunable(&faceted_tough));

    // Real new-ground pack loads cleanly and resolves PlantRules with all 16 kinds and 5 countries.
    let ng = crate::content::SharedContent::load(&mork_test_support::content::compiled("new-ground"))
        .expect("new-ground loads");
    let rules = ng.plants().expect("new-ground resolves plants");
    assert_eq!(rules.kinds.len(), 16);
    assert_eq!(rules.countries.len(), 5);
}
