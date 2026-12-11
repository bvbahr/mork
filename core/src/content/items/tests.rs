use serde_json::{Value, json};

use super::*;
use crate::content::shared::parse_alone;
use crate::content::tests_support::{base_shared, test_shared};
use crate::world::cone::{MAX_CONE_HALF_ANGLE_DEGREES, MAX_CONE_RANGE_M};
use crate::world::light::MAX_LIGHT;

/// Two kinds, one with a light, in a kit of three slots whose spawn kit is the lit one; changed by `change`.
fn items(change: impl FnOnce(&mut Value)) -> Result<ItemsContent, String> {
    let mut value = json!({
        "kinds": {
            "t:lamp": { "light": { "shape": "point", "level": 8, "colour": [98, 255, 129] } },
            "t:rope": { "light": null },
        },
        "kit_slots": 3,
        "spawn_kit": ["t:lamp"],
    });
    change(&mut value);
    parse_alone::<ItemsContent>(&value.to_string())
}

fn refusal(change: impl FnOnce(&mut Value)) -> String {
    items(change).expect_err("a rule is broken")
}

#[test]
fn the_shipped_items_hold_their_rules_and_spawn_with_a_lit_item_wielded() {
    for shared in [test_shared(), &base_shared()] {
        let items = shared.items();
        let spawn = items.spawn_kit();
        assert_eq!(spawn.slots(), usize::from(items.kit_slots));
        let wielded = spawn.items()[0];
        let (key, kind) = items.kinds.iter().nth(usize::from(wielded) - 1).expect("the first slot holds an item");
        assert_eq!(items.item_number(key), Some(wielded));
        assert!(kind.light.is_some(), "{key} gives light");
    }
    assert!(items(|_| {}).is_ok());
}

/// A wielded number is read off the wire unchecked: an empty hand, an unlit item and a number past the
/// kinds held all give no light, and none is out of range.
#[test]
fn a_wielded_number_past_the_kinds_held_lights_as_an_empty_hand() {
    let content = items(|_| {}).expect("valid");
    let lamp = content.item_number("t:lamp").expect("a kind");
    let rope = content.item_number("t:rope").expect("a kind");
    assert_eq!(content.wielded_light(lamp).map(|light| light.level), Some(8));
    for wielded in [0, rope, 3, 200, u8::MAX] {
        assert_eq!(content.wielded_light(wielded), None, "item {wielded}");
    }
    let table = content.wielded_lights();
    for wielded in 0..=u8::MAX {
        assert_eq!(table.of(wielded), content.wielded_light(wielded), "item {wielded} in the frozen table");
    }
}

/// Items are numbered by their rank among the keys from 1, so 0 is an empty slot; the spawn kit fills its
/// slots in order and leaves the rest empty.
#[test]
fn items_are_numbered_from_one_by_their_keys_and_the_spawn_kit_leaves_its_slots_past_the_list_empty() {
    let content = items(|items| {
        items["kinds"]["t:anchor"] = json!({ "light": null });
        items["spawn_kit"] = json!(["t:rope", "t:anchor"]);
    })
    .expect("valid");
    assert_eq!(
        ["t:anchor", "t:lamp", "t:rope", "t:none"].map(|key| content.item_number(key)),
        [Some(1), Some(2), Some(3), None]
    );
    assert_eq!(content.spawn_kit().items(), [3, 1, 0]);
    let empty = items(|items| items["spawn_kit"] = json!([])).expect("an empty spawn kit is an empty hand");
    assert_eq!(empty.spawn_kit().items(), [0, 0, 0]);
    let none = items(|items| {
        items["kinds"] = json!({});
        items["spawn_kit"] = json!([]);
    });
    assert!(none.is_ok(), "a game may have no items");
}

/// Every refusal names the value and where it is; the load names the file (`shared::next`).
#[test]
fn items_out_of_their_bounds_are_refused_with_their_key_and_value() {
    let slots = |slots: u32| refusal(|items| items["kit_slots"] = slots.into());
    assert_eq!(slots(0), format!("kit_slots 0 is outside 1..={MAX_KIT_SLOTS}"));
    assert_eq!(slots(10), format!("kit_slots 10 is outside 1..={MAX_KIT_SLOTS}"));
    let long = refusal(|items| items["spawn_kit"] = json!(["t:lamp", "t:rope", "t:lamp", "t:rope"]));
    assert_eq!(long, "spawn_kit 4 is outside 0..=3, the kit's slots");
    let unknown = refusal(|items| items["spawn_kit"] = json!(["t:rope", "t:torch"]));
    assert_eq!(unknown, "spawn_kit names t:torch, which is no item kind");
    let level = |level: u8| refusal(|items| items["kinds"]["t:lamp"]["light"]["level"] = level.into());
    assert_eq!(level(0), format!("item kind t:lamp: light level 0 is outside 1..={MAX_LIGHT}"));
    assert_eq!(level(16), format!("item kind t:lamp: light level 16 is outside 1..={MAX_LIGHT}"));
    let dim = refusal(|items| items["kinds"]["t:lamp"]["light"]["colour"] = json!([98, 254, 129]));
    assert_eq!(dim, "item kind t:lamp: light colour [98, 254, 129] is not of full value: none of its channels is 255");
    let key = refusal(|items| items["kinds"]["Lamp"] = json!({ "light": null }));
    assert_eq!(key, "item kind \"Lamp\" is not <content pack>:<name> of at most 64 bytes");
    let many = refusal(|items| {
        items["kinds"] = (0..=MORK_MAX_ITEM_KINDS).map(|n| (format!("t:k{n}"), json!({ "light": null }))).collect();
        items["spawn_kit"] = json!([]);
    });
    assert_eq!(many, format!("kinds 256 is outside 0..={MORK_MAX_ITEM_KINDS}"));
    let cone = |half_angle: u8, range: u8| {
        refusal(|items| {
            items["kinds"]["t:lamp"]["light"]["shape"] =
                json!({ "cone": { "half_angle_degrees": half_angle, "range_m": range } });
        })
    };
    let half_angle =
        format!("item kind t:lamp: light cone half_angle_degrees 90 is outside 1..={MAX_CONE_HALF_ANGLE_DEGREES}");
    assert_eq!(cone(90, 20), half_angle);
    assert_eq!(cone(30, 21), format!("item kind t:lamp: light cone range_m 21 is outside 1..={MAX_CONE_RANGE_M}"));
    assert_eq!(cone(30, 0), format!("item kind t:lamp: light cone range_m 0 is outside 1..={MAX_CONE_RANGE_M}"));
}

/// A cone light is the shape with its spread and reach, every one of its values said.
#[test]
fn a_cone_light_is_read_with_its_half_angle_and_range() {
    let content = items(|items| {
        items["kinds"]["t:lamp"]["light"]["shape"] = json!({ "cone": { "half_angle_degrees": 30, "range_m": 20 } });
    })
    .expect("a cone at its bounds is content");
    let lamp = content.item_number("t:lamp").expect("a kind");
    let shape = content.wielded_light(lamp).map(|light| light.shape);
    assert_eq!(shape, Some(LightShape::Cone(ConeContent { half_angle_degrees: 30, range_m: 20 })));
    let range = refusal(|items| {
        items["kinds"]["t:lamp"]["light"]["shape"] = json!({ "cone": { "half_angle_degrees": 30 } });
    });
    assert!(range.contains("missing field `range_m`"), "{range}");
}

/// A shape the engine does not know, a field no item has, or a light left unsaid is an error, never a default.
#[test]
fn an_unknown_shape_field_or_a_missing_value_is_refused() {
    let shape = refusal(|items| items["kinds"]["t:lamp"]["light"]["shape"] = "beam".into());
    assert!(shape.contains("unknown variant `beam`, expected `point`"), "{shape}");
    let field = refusal(|items| items["kinds"]["t:lamp"]["light"]["range_m"] = 20.into());
    assert!(field.contains("unknown field `range_m`"), "{field}");
    let level = refusal(|items| {
        items["kinds"]["t:lamp"]["light"].as_object_mut().expect("a light").remove("level");
    });
    assert!(level.contains("missing field `level`"), "{level}");
    let light = refusal(|items| items["kinds"]["t:rope"] = json!({}));
    assert!(light.contains("missing field `light`"), "{light}");
    let slots = refusal(|items| {
        items.as_object_mut().expect("the file").remove("kit_slots");
    });
    assert!(slots.contains("missing field `kit_slots`"), "{slots}");
}
