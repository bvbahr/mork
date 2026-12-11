use super::*;
use crate::content::AssetsContent;
use crate::content::shared::parse_alone;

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
    parse_alone::<ActorsContent>(&serde_json::json!({"kinds": kinds, "player": "t:player"}).to_string())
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
    let still = serde_json::json!({"player": "t:player", "kinds": {"t:player": still}});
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
