use serde_json::{Value, json};

use super::*;
use crate::content::SharedContent;
use crate::content::shared::parse_alone;
use crate::content::tests_support::{base_shared, test_shared};

/// Minimal valid `buildings.json` exercising pitched roof + loft window + stretch + door, changed by `change`.
#[allow(clippy::too_many_lines)]
pub(super) fn sample_json() -> Value {
    json!({
        "capacities": {
            "plans": 4,
            "storeys": 8,
            "layouts": 4,
            "looks": 4,
            "letters_per_plan": 16,
            "max_footprint": 16,
            "max_storeys": 4,
            "max_doors": 8,
            "max_variants_per_plan": 64,
            "max_placed_buildings": 128
        },
        "plans": {
            "mork.test:cabin": {
                "width": 8,
                "depth": 8,
                "storey_height": 6,
                "allow_mirror": true,
                "front": "pz",
                "slab": { "depth": 1, "role": "slab" },
                "foundation": { "max_depth": 4, "role": "foundation" },
                "stretches": {
                    "mid": { "axis": "x", "from": 4, "width": 2, "min_repeats": 0, "max_repeats": 1 }
                },
                "letters": {
                    "#": { "column": { "bands": [{ "from": 0, "to": 6, "role": "outer" }] } },
                    ".": { "column": { "bands": [] } },
                    "D": {
                        "door": {
                            "height": 4,
                            "open_toward": "nz",
                            "hinge_toward": "px",
                            "role": "door",
                            "above": [{ "from": 4, "to": 6, "role": "outer" }]
                        }
                    },
                    "G": { "gate": { "height": 4, "above": [{ "from": 4, "to": 6, "role": "outer" }] } },
                    "1": { "stair": { "rise": 1, "ascend": "nz", "role": "stair" } },
                    "L": { "ladder": { "facing": "px", "role": "ladder" } }
                },
                "storeys": {
                    "ground": {
                        "rows": [
                            "########",
                            "#......#",
                            "#......#",
                            "#......#",
                            "#......#",
                            "#......#",
                            "#......#",
                            "##DD####"
                        ]
                    },
                    "bh": {
                        "rows": [
                            "####",
                            "#..#",
                            "#..#",
                            "####"
                        ]
                    }
                },
                "layouts": {
                    "pitched": {
                        "weight": 1,
                        "storeys": ["ground"],
                        "roof": {
                            "pitched": {
                                "ridge_along": "x",
                                "rise": 1,
                                "run": 1,
                                "overhang": 1,
                                "roof_role": "roof",
                                "gable_role": "gable",
                                "eave_role": "outer",
                                "accessible": false,
                                "loft_windows": {
                                    "east": {
                                        "end": "high",
                                        "span": [2, 6],
                                        "dy": [2, 4],
                                        "role": "window",
                                        "sill_role": null
                                    }
                                }
                            }
                        }
                    },
                    "flat": {
                        "weight": 1,
                        "storeys": ["ground"],
                        "roof": {
                            "flat": {
                                "parapet_height": 2,
                                "parapet_role": "outer",
                                "bulkhead": { "x": 2, "z": 2, "storey": "bh" }
                            }
                        }
                    }
                },
                "looks": {
                    "timber": {
                        "weight": 1,
                        "blocks": {
                            "outer": "mork.test:wood",
                            "slab": "mork.test:stone",
                            "foundation": "mork.test:stone",
                            "roof": "mork.test:wood",
                            "gable": "mork.test:wood",
                            "window": "mork.test:glass",
                            "door": "mork.test:wood",
                            "stair": "mork.test:wood",
                            "ladder": "mork.test:ladder"
                        }
                    }
                }
            }
        }
    })
}

fn parsed(change: impl FnOnce(&mut Value)) -> Result<BuildingsContent, String> {
    let mut value = sample_json();
    change(&mut value);
    parse_alone::<BuildingsContent>(&value.to_string())
}

#[test]
fn shipped_root_packs_load_and_schema_round_trips() {
    for shared in [test_shared(), &base_shared()] {
        let buildings = shared.buildings();
        assert!(!buildings.plans.is_empty());
        let serialized = serde_json::to_string(buildings).expect("buildings serialize");
        let reparsed = parse_alone::<BuildingsContent>(&serialized).expect("round-trip parses");
        assert_eq!(&reparsed, buildings);
    }
    let sample = parsed(|_| {}).expect("sample covering every schema variant loads");
    let again = parse_alone::<BuildingsContent>(&serde_json::to_string(&sample).expect("serialize")).expect("reparse");
    assert_eq!(again, sample);
}

#[test]
fn unknown_fields_bad_tags_listed_structs_and_omitted_nullables_are_refused() {
    let unknown_field = parsed(|v| v["capacities"]["extra"] = json!(1)).expect_err("unknown field");
    assert!(unknown_field.contains("unknown field `extra`"), "{unknown_field}");

    let bad_letter_tag = parsed(|v| {
        v["plans"]["mork.test:cabin"]["letters"]["#"] = json!({ "wall": {} });
    })
    .expect_err("bad letter tag");
    assert!(bad_letter_tag.contains("unknown variant `wall`"), "{bad_letter_tag}");

    let bad_roof_tag = parsed(|v| {
        v["plans"]["mork.test:cabin"]["layouts"]["pitched"]["roof"] = json!({ "dome": {} });
    })
    .expect_err("bad roof tag");
    assert!(bad_roof_tag.contains("unknown variant `dome`"), "{bad_roof_tag}");

    let missing_sill = parsed(|v| {
        v["plans"]["mork.test:cabin"]["layouts"]["pitched"]["roof"]["pitched"]["loft_windows"]["east"]
            .as_object_mut()
            .expect("loft window")
            .remove("sill_role");
    })
    .expect_err("omitted nullable sill_role");
    assert!(missing_sill.contains("missing field `sill_role`"), "{missing_sill}");

    let missing_bulkhead = parsed(|v| {
        v["plans"]["mork.test:cabin"]["layouts"]["flat"]["roof"]["flat"]
            .as_object_mut()
            .expect("flat roof")
            .remove("bulkhead");
    })
    .expect_err("omitted nullable bulkhead");
    assert!(missing_bulkhead.contains("missing field `bulkhead`"), "{missing_bulkhead}");

    let listed_slab = parsed(|v| {
        v["plans"]["mork.test:cabin"]["slab"] = json!([1, "slab"]);
    })
    .expect_err("listed struct");
    assert!(listed_slab.contains("expected named fields, found a list"), "{listed_slab}");

    let missing_front = parsed(|v| {
        v["plans"]["mork.test:cabin"].as_object_mut().expect("plan").remove("front");
    })
    .expect_err("missing front");
    assert!(missing_front.contains("missing field `front`"), "{missing_front}");

    let bad_front = parsed(|v| {
        v["plans"]["mork.test:cabin"]["front"] = json!("up");
    })
    .expect_err("bad front dir");
    assert!(bad_front.contains("unknown variant `up`"), "{bad_front}");

    let empty_front = parsed(|v| {
        v["plans"]["mork.test:cabin"]["front"] = json!("nz");
    })
    .expect_err("front side without entrance");
    assert!(
        empty_front.contains("mork.test:cabin") && empty_front.contains("front") && empty_front.contains("'nz'"),
        "{empty_front}"
    );
}

#[test]
fn capacity_and_stretch_band_limits_are_refused() {
    let too_many_plans = parsed(|v| v["capacities"]["plans"] = json!(0)).expect_err("plans cap");
    assert!(too_many_plans.contains("[C01]") && too_many_plans.contains("capacities.plans"), "{too_many_plans}");

    let footprint = parsed(|v| v["capacities"]["max_footprint"] = json!(8)).expect_err("stretched footprint cap");
    assert!(footprint.contains("[C01]") && footprint.contains("max_footprint"), "{footprint}");

    let third_stretch = parsed(|v| {
        v["plans"]["mork.test:cabin"]["width"] = json!(12);
        let rows: Vec<String> = vec![
            "############".into(),
            "#..........#".into(),
            "#..........#".into(),
            "#..........#".into(),
            "#..........#".into(),
            "#..........#".into(),
            "#..........#".into(),
            "##DD########".into(),
        ];
        v["plans"]["mork.test:cabin"]["storeys"]["ground"]["rows"] = json!(rows);
        v["plans"]["mork.test:cabin"]["stretches"] = json!({
            "a": { "axis": "x", "from": 4, "width": 2, "min_repeats": 0, "max_repeats": 0 },
            "b": { "axis": "x", "from": 6, "width": 2, "min_repeats": 0, "max_repeats": 0 },
            "c": { "axis": "x", "from": 8, "width": 2, "min_repeats": 0, "max_repeats": 0 }
        });
    })
    .expect_err("three stretch bands on x");
    assert!(third_stretch.contains("[C01]") && third_stretch.contains("MAX_STRETCH_BANDS_PER_AXIS"), "{third_stretch}");
}

#[test]
fn code_hard_limits_refuse_inflated_capacities_and_huge_stretches() {
    for (field, too_high) in [
        ("plans", json!(MAX_BUILDING_PLANS + 1)),
        ("storeys", json!(MAX_BUILDING_TOTAL_STOREYS + 1)),
        ("layouts", json!(MAX_BUILDING_LAYOUTS + 1)),
        ("looks", json!(MAX_BUILDING_LOOKS + 1)),
        ("letters_per_plan", json!(MAX_BUILDING_LETTERS_PER_PLAN + 1)),
        ("max_footprint", json!(MAX_BUILDING_FOOTPRINT + 1)),
        ("max_storeys", json!(MAX_BUILDING_STOREYS + 1)),
        ("max_doors", json!(MAX_BUILDING_DOORS + 1)),
        ("max_variants_per_plan", json!(MAX_BUILDING_VARIANTS_PER_PLAN + 1)),
        ("max_placed_buildings", json!(MAX_PLACED_BUILDINGS_LIMIT + 1)),
    ] {
        let err = parsed(|v| v["capacities"][field] = too_high).expect_err(field);
        assert!(err.contains("[C00]") && err.contains(&format!("capacities.{field}")), "{field}: {err}");
    }

    // Repeats that no footprint holds are refused by the first pass.
    let endless = parsed(|v| {
        v["plans"]["mork.test:cabin"]["stretches"]["mid"] = json!({
            "axis": "x", "from": 4, "width": 2, "min_repeats": 30000, "max_repeats": 30000
        });
    })
    .expect_err("30000 repeats");
    assert!(endless.contains("[C00]") && endless.contains("stretches.mid.min_repeats"), "{endless}");

    // Repeats that are each legal and stretch the plan over the footprint are refused before any grid allocation.
    let huge_stretch = parsed(|v| {
        v["capacities"]["max_footprint"] = json!(MAX_BUILDING_FOOTPRINT);
        v["plans"]["mork.test:cabin"]["stretches"]["mid"] = json!({
            "axis": "x", "from": 4, "width": 2, "min_repeats": 64, "max_repeats": 64
        });
    })
    .expect_err("huge stretch repeats");
    assert!(huge_stretch.contains("[C01]") && huge_stretch.contains("footprint"), "{huge_stretch}");

    // Total building height over MAX_BUILDING_HEIGHT (256) is refused statically.
    let too_tall = parsed(|v| {
        v["capacities"]["max_storeys"] = json!(MAX_BUILDING_STOREYS);
        v["plans"]["mork.test:cabin"]["storey_height"] = json!(20);
        v["plans"]["mork.test:cabin"]["layouts"]["flat"]["storeys"] = json!(vec!["ground"; 14]);
    })
    .expect_err("height > 256");
    assert!(too_tall.contains("[C01]") && too_tall.contains("height"), "{too_tall}");
}

#[test]
fn thousands_of_overlapping_bands_stop_immediately() {
    let err = parsed(|v| {
        let mut bands = serde_json::Map::new();
        for i in 0..2000 {
            bands.insert(
                format!("b{i:04}"),
                json!({ "axis": "x", "from": 2, "width": 2, "min_repeats": 0, "max_repeats": 0 }),
            );
        }
        v["plans"]["mork.test:cabin"]["stretches"] = Value::Object(bands);
    })
    .expect_err("2000 overlapping bands");
    assert!(err.contains("[C00]") && err.contains("stretches: 2000 of them"), "{err}");
}

/// A house is of building materials: one laid in a block of the ground would change with it, as the houses' slabs would
/// have when natural stone turned sandy.
#[test]
fn no_plan_of_ours_lays_a_block_of_the_ground() {
    let finished = SharedContent::load(&mork_test_support::content::compiled("trial-slate-house")).expect("the set");
    for (set, plans) in [(base_shared(), 5), (finished, 6)] {
        assert_eq!(set.buildings().plans.len(), plans);
        for (name, plan) in &set.buildings().plans {
            for (look, blocks) in plan.looks.iter().map(|(look, def)| (look, &def.blocks)) {
                let ground = blocks.iter().find(|(_, block)| block.starts_with("mork.natural-world:"));
                assert_eq!(ground, None, "{name}, {look}");
            }
        }
    }
}
