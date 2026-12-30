use std::collections::BTreeSet;

use serde_json::{Map, Value};

use self::shapes::Shapes;
use super::read_from;
use crate::content::tests_support::base;
use crate::content::*;

/// No content type has a field of this name, so a struct that is given it names the fields it has.
const PROBE: &str = "0probe";

/// The path of every object in `value`, itself at `path`, each with its JSON pointer.
fn objects(value: &Value, path: &str, pointer: &str, into: &mut Vec<(String, String)>) {
    match value {
        Value::Object(map) => {
            into.push((path.into(), pointer.into()));
            for (key, value) in map {
                let escaped = key.replace('~', "~0").replace('/', "~1");
                objects(value, &format!("{path}.{key}"), &format!("{pointer}/{escaped}"), into);
            }
        }
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                objects(item, &format!("{path}[{index}]"), &format!("{pointer}/{index}"), into);
            }
        }
        _ => {}
    }
}

/// The fields of the struct that refused `PROBE` with `why`, in their declared order; `None` when what refused it,
/// if anything did, was no struct.
fn declared_fields(why: &str) -> Option<Vec<&str>> {
    let (_, expected) = why.split_once(&format!("unknown field `{PROBE}`, expected "))?;
    Some(expected.split('`').skip(1).step_by(2).collect())
}

/// Lists each object of `file`, one at a time, and holds `parse` to refusing it: one that is read as a struct by
/// its path, its values in the declared order, which is the list serde would take for it. Returns how many structs
/// were checked.
fn refuses_structs_listed<T>(file: &Value, root: &str, parse: impl Fn(&str) -> Result<T, String>) -> usize {
    let mut found = Vec::new();
    objects(file, root, "", &mut found);
    let mut structs = 0;
    for (path, pointer) in found {
        let replaced = |by: &dyn Fn(&Map<String, Value>) -> Value| {
            let mut changed = file.clone();
            let object = changed.pointer_mut(&pointer).expect("an object of the file");
            *object = by(object.as_object().expect("an object of the file"));
            parse(&changed.to_string()).err()
        };
        let probed = replaced(&|object| {
            let mut probed = object.clone();
            probed.insert(PROBE.into(), Value::Null);
            probed.into()
        });
        let Some(fields) = probed.as_deref().and_then(declared_fields) else {
            // A keyed map or an enum's variant, which no list stands for anyway.
            let why = replaced(&|object| object.values().cloned().collect());
            assert!(why.is_some(), "{path} listed loads");
            continue;
        };
        structs += 1;
        let why = replaced(&|object| {
            assert!(object.keys().all(|key| fields.contains(&key.as_str())), "{path} has only declared fields");
            fields.iter().map(|&field| object.get(field).cloned().unwrap_or(Value::Null)).collect()
        });
        let refusal = format!("{path}: expected named fields, found a list at line ");
        assert!(why.as_ref().is_some_and(|why| why.starts_with(&refusal)), "{path} listed: {why:?}");
    }
    structs
}

/// Lists each object of the base set's file `T`, one at a time, and holds `parse` to refusing it.
fn refuses_its_structs_listed<T: Content>(parse: impl Fn(&str) -> Result<T, String>) -> &'static str {
    let text = std::fs::read_to_string(base().join(T::FILE)).expect("the base set's file");
    let file: Value = serde_json::from_str(&text).expect("the file is JSON");
    let structs = refuses_structs_listed(&file, T::FILE.trim_end_matches(".json"), parse);
    assert!(structs > 0, "{} has no struct", T::FILE);
    T::FILE
}

#[test]
fn every_struct_of_the_base_set_is_refused_as_a_list() {
    let held = BTreeSet::from(
        [
            refuses_its_structs_listed::<BlocksContent>(parse_alone),
            refuses_its_structs_listed::<WorldgenContent>(parse_alone),
            refuses_its_structs_listed::<ActorsContent>(parse_alone),
            refuses_its_structs_listed::<AssetsContent>(parse_alone),
            refuses_its_structs_listed::<DollsContent>(parse_alone),
            refuses_its_structs_listed::<TimeContent>(parse_alone),
            refuses_its_structs_listed::<ItemsContent>(parse_alone),
            refuses_its_structs_listed::<BuildingsContent>(parse_alone),
            refuses_its_structs_listed::<ServerContent>(ServerContent::parse),
            refuses_its_structs_listed::<ClientContent>(ClientContent::parse),
            refuses_its_structs_listed::<ViewContent>(ViewContent::parse),
            refuses_its_structs_listed::<DeclineContent>(DeclineContent::parse),
            refuses_its_structs_listed::<StartFailureContent>(StartFailureContent::parse),
            refuses_its_structs_listed::<TextContent>(TextContent::parse),
            refuses_its_structs_listed::<UiContent>(UiContent::parse),
        ]
        .map(String::from),
    );
    let files = std::fs::read_dir(base())
        .expect("the base set")
        .map(|entry| entry.expect("an entry of the base set").file_name().into_string().expect("a plain name"))
        .filter(|name| std::path::Path::new(name).extension() == Some("json".as_ref()))
        .collect();
    assert_eq!(held, files, "every content file of the base set");
}

#[test]
fn every_struct_of_the_map_is_refused_as_a_list() {
    let text = std::fs::read_to_string(base().join(WorldgenContent::FILE)).expect("the base set's worldgen");
    let mut file: Value = serde_json::from_str(&text).expect("the file is JSON");
    file["map"] = Value::Null;
    file["plants"] = Value::Null;
    let without_map = refuses_structs_listed(&file, "worldgen", parse_alone::<WorldgenContent>);
    file["map"] = crate::content::worldgen::tests::map();
    let loaded = parse_alone::<WorldgenContent>(&file.to_string()).expect("the worldgen with a full map loads");
    // Exhaustively destructure every map content struct so adding any new field or optional struct to the
    // map schema fails to compile until the fixture populates it and the list-refusal pass covers it.
    let MapContent {
        countries,
        blend: _,
        fray: _,
        start,
        places,
        crossroads,
        spacing,
        centre,
        roads,
        way,
        lone,
        lone_density,
    } = loaded.map.as_ref().expect("worldgen.map is populated");
    assert!(!countries.is_empty(), "countries populated");
    for country in countries.values() {
        let CountryContent {
            home: _,
            base: _,
            octaves: _,
            push: _,
            settled: _,
            sizes,
            surface,
            subsoil,
            place_surface,
            place_subsoil,
        } = country;
        assert!(!sizes.is_empty(), "country.sizes populated");
        assert!(surface.is_some() && subsoil.is_some(), "country.surface and country.subsoil populated");
        assert!(place_surface.is_some() && place_subsoil.is_some(), "the ground of country's places populated");
    }
    let StartContent { country: _, calm: _, fade: _ } = start.as_ref().expect("start populated");
    let places = places.as_ref().expect("places populated");
    assert!(!places.is_empty(), "places populated");
    let mut any_buildings = false;
    for PlaceContent { level_radius: _, rank: _, asks, buildings } in places.values() {
        assert!(asks.is_some(), "place.asks populated");
        if let Some(PlaceBuildingsContent { plot_step: _, max_buildings: _, main_road_reach: _, along_road, plans }) =
            buildings
        {
            assert!(!along_road.is_empty() && !plans.is_empty(), "place.buildings populated");
            any_buildings = true;
        }
    }
    assert!(any_buildings, "at least one place has buildings populated");
    let CrossroadsContent { level_radius: _, asks } = crossroads.as_ref().expect("crossroads populated");
    assert!(asks.is_some(), "crossroads.asks populated");
    let PlaceSpacingContent { least: _, more: _, stretch: _ } = spacing.as_ref().expect("spacing populated");
    let CentreContent { place: _, joined_by } = centre.as_ref().expect("centre populated");
    assert!(joined_by.is_some(), "centre.joined_by populated");
    assert!(!roads.is_empty(), "roads populated");
    assert!(
        roads
            .values()
            .any(|RoadContent { half_width: _, rise: _, cut: _, tunnel: _, surface: _, otherwise }| otherwise.is_some()),
        "road.else populated"
    );
    let WayContent { steep: _, across: _, turn: _, lean: _, wild: _, climb: _, bend_reach: _, bend_length: _, bend: _ } =
        way.as_ref().expect("way populated");
    let lone = lone.as_ref().expect("lone populated");
    assert!(!lone.is_empty(), "lone populated");
    for LoneContent { plan: _, odds } in lone.values() {
        assert!(!odds.is_empty(), "lone.odds populated");
    }
    assert!(lone_density.is_some(), "lone_density populated");
    let with_map = refuses_structs_listed(&file, "worldgen", parse_alone::<WorldgenContent>);
    assert_eq!(with_map - without_map, 14, "all eleven map content structs, fourteen instances");
}

/// The shapes a content type may take, those no file has among them.
#[expect(dead_code, reason = "read for what refuses it, never for its values")]
mod shapes {
    use std::collections::BTreeMap;

    use serde::Deserialize;

    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(super) struct Shapes {
        listed: Vec<Option<Pair>>,
        keyed: BTreeMap<String, Box<Pair>>,
        tuple: (Pair, [u8; 2]),
        wrapped: Wrapped,
        choice: Vec<Choice>,
    }

    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Pair {
        first: u8,
        second: u8,
    }

    #[derive(Debug, Deserialize)]
    struct Wrapped(Pair);

    #[derive(Debug, Deserialize)]
    #[serde(rename_all = "snake_case")]
    enum Choice {
        Unit,
        Newtype(Pair),
        Tuple(Pair, u8),
        Struct { pair: Pair },
    }
}

#[test]
fn a_struct_is_refused_as_a_list_at_every_shape_and_nothing_else_changes() {
    let pair = r#"{"first": 1, "second": 2}"#;
    let text = format!(
        r#"{{"listed": [null, {pair}], "keyed": {{"a": {pair}}}, "tuple": [{pair}, [3, 4]], "wrapped": {pair},
            "choice": ["unit", {{"newtype": {pair}}}, {{"tuple": [{pair}, 5]}}, {{"struct": {{"pair": {pair}}}}}]}}"#
    );
    read_from::<Shapes>(&text, "shapes").expect("lists by design are read");
    // Each struct in turn, told by how many stand before it, then listed.
    let paths = [
        "shapes.listed[1]",
        "shapes.keyed.a",
        "shapes.tuple[0]",
        "shapes.wrapped",
        "shapes.choice[1].newtype",
        "shapes.choice[2].tuple[0]",
        "shapes.choice[3].struct.pair",
    ];
    let parts: Vec<_> = text.split(pair).collect();
    assert_eq!(parts.len(), paths.len() + 1, "a path for each pair");
    let listed_at = |at: usize, by: &str| {
        let mut changed = parts[0].to_string();
        for (index, part) in parts[1..].iter().enumerate() {
            changed += if index == at { by } else { pair };
            changed += part;
        }
        changed
    };
    for (at, path) in paths.iter().enumerate() {
        let why = read_from::<Shapes>(&listed_at(at, "[1, 2]"), "shapes").expect_err(path).to_string();
        assert!(why.starts_with(&format!("{path}: expected named fields, found a list at line ")), "{why}");
    }
    let fields = text.replace(r#"{"pair": {"first": 1, "second": 2}}"#, &format!("[{pair}]"));
    let why = read_from::<Shapes>(&fields, "shapes").expect_err("a variant's named fields listed").to_string();
    assert!(why.starts_with("shapes.choice[3].struct: expected named fields, found a list at line "), "{why}");
    // Every other refusal is serde_json's own, to the letter.
    for wrong in [listed_at(0, "3"), listed_at(1, r#"{"first": 1}"#), format!("{text} x")] {
        let plain = serde_json::from_str::<Shapes>(&wrong).expect_err("refused").to_string();
        assert_eq!(read_from::<Shapes>(&wrong, "shapes").expect_err("refused").to_string(), plain);
    }
}

#[test]
fn a_blocks_toughness_as_a_list_is_refused_by_its_path() {
    let text = std::fs::read_to_string(base().join(BlocksContent::FILE)).expect("the base set's blocks");
    let mut blocks: Value = serde_json::from_str(&text).expect("the file is JSON");
    blocks["mork.building-blocks:brick"]["toughness"] = serde_json::json!([80, 4]);
    let why = parse_alone::<BlocksContent>(&blocks.to_string()).expect_err("a list for named fields");
    let refusal = "blocks.mork.building-blocks:brick.toughness: expected named fields, found a list at line ";
    assert!(why.starts_with(refusal), "{why}");
}
