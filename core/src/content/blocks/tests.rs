use super::table::name_seed;
use super::*;
use crate::content::Content;
use crate::content::shared::parse_alone;
use crate::content::tests_support::{base, test_shared};
use crate::world::block::{
    MAX_DIRT_PERCENT, MAX_FINISH_SPAN, MAX_SLIDE_MM, MAX_TONE_PERCENT, MORK_BLOCK_KINDS, MORK_SHAPE_CUBE,
    MORK_SHAPE_LADDER_FIRST, MorkFinish,
};
use crate::world::light::MAX_LIGHT;
use crate::world::slope::reach::RampCap;

type Blocks = serde_json::Map<String, serde_json::Value>;

const CUBE: BlockContent = BlockContent {
    opaque: true,
    emission: 0,
    solid: true,
    shape: BlockShape::Cube,
    colour: [0; 3],
    ramp_length: 0,
    slopes_from: SlopesFrom::Any,
    toughness: None,
    finish: None,
};
const LADDER: BlockContent = BlockContent { opaque: false, solid: false, shape: BlockShape::Ladder, ..CUBE };

fn expanded(entries: impl IntoIterator<Item = (&'static str, BlockContent)>) -> Result<BlocksContent, String> {
    BlocksContent::try_from(
        entries.into_iter().map(|(name, block)| (name.to_owned(), block)).collect::<BTreeMap<_, _>>(),
    )
}

fn cubes(names: impl IntoIterator<Item = &'static str>) -> BlocksContent {
    expanded(names.into_iter().map(|name| (name, CUBE))).expect("cubes collide with none")
}

/// The base blocks with one more, `t:added`, which `change` makes of a clear block.
fn with_one_more(change: impl Fn(&mut serde_json::Value)) -> Result<BlocksContent, String> {
    with(|blocks| {
        let mut block = blocks.values().find(|block| block["opaque"] == false).expect("a clear block").clone();
        change(&mut block);
        blocks.insert("t:added".to_owned(), block);
    })
}

fn with(change: impl Fn(&mut Blocks)) -> Result<BlocksContent, String> {
    let base = std::fs::read_to_string(base().join(BlocksContent::FILE)).expect("the base blocks");
    let mut values: serde_json::Value = serde_json::from_str(&base).expect("the file is JSON");
    change(values.as_object_mut().expect("an object"));
    parse_alone::<BlocksContent>(&values.to_string())
}

#[test]
fn every_block_is_keyed_and_given_light_it_can_carry() {
    assert!(with(|_| {}).is_ok());
    assert!(with_one_more(|_| {}).is_ok());
    assert!(with_one_more(|block| block["emission"] = MAX_LIGHT.into()).is_ok());
    assert!(with_one_more(|block| block["shiny"] = true.into()).is_err());
    let too_bright = with_one_more(|block| block["emission"] = (MAX_LIGHT + 1).into()).expect_err("too bright");
    let shut_in = with_one_more(|block| {
        block["opaque"] = true.into();
        block["emission"] = 1.into();
    })
    .expect_err("an opaque emitter");
    for refused in [too_bright, shut_in] {
        assert!(refused.starts_with("block t:added: "), "the block is named by its key: {refused}");
    }
    for key in ["marble", "T:marble", "t:mar ble", ":marble", "t:"] {
        let keyed = with(|blocks| {
            let block = blocks.values().next().expect("a block").clone();
            blocks.insert(key.to_owned(), block);
        });
        assert!(keyed.is_err(), "{key} is no <content pack>:<name>");
    }
}

#[test]
fn the_blocks_are_counted_to_the_palette_less_air() {
    let counted = |count: usize| {
        with(|blocks| {
            let block = blocks.values().next().expect("a block").clone();
            blocks.clear();
            for n in 0..count {
                blocks.insert(format!("t:b{n}"), block.clone());
            }
        })
    };
    let most = MORK_BLOCK_KINDS - 1;
    assert!(counted(0).is_ok(), "a world may be all air");
    assert!(counted(most).is_ok(), "air takes the one id left");
    assert_eq!(counted(MORK_BLOCK_KINDS).map(|_| ()), Err(format!("blocks {MORK_BLOCK_KINDS} is outside 0..={most}")));
}

#[test]
fn ids_follow_the_names_in_bytewise_order_after_air() {
    let blocks = cubes(["b:z", "a:zz", "a.b:z", "a:z"]);
    let ids = ["a.b:z", "a:z", "a:zz", "b:z"].map(|name| blocks.id(name));
    assert_eq!(ids, [Some(1), Some(2), Some(3), Some(4)]);
    assert_eq!(blocks.id("c:none"), None);
    assert_eq!(blocks.table().kinds, 5);
}

#[test]
fn a_ramp_is_refused_in_content_until_the_gate_opens() {
    assert!(with_one_more(|block| block["ramp_length"] = 0.into()).is_ok());
    let refused = with_one_more(|block| block["ramp_length"] = 1.into()).expect_err("a ramp before the gate opens");
    assert!(refused.starts_with("block t:added: ramp_length 1 is not open yet"), "{refused}");
}

#[test]
fn a_ramp_past_what_the_loaded_kinds_reads_leave_is_refused_naming_the_kind_that_binds() {
    let mut actors = test_shared().actors.clone();
    let ramp = |ramp_length| expanded([("t:slope", BlockContent { ramp_length, ..CUBE })]).expect("expands");
    let cap = actors.ramp_cap(30);
    assert_eq!(cap, RampCap { cells: 5, kind: "mork.test:player", consumer: "aim" });
    assert_eq!(ramp(5).validate_against_ramp_cap(&cap), Ok(()));
    assert_eq!(
        ramp(6).validate_against_ramp_cap(&cap),
        Err("block t:slope: ramp_length 6 is past the cap of 5 cells, which the aim of actor kind \
             mork.test:player binds"
            .to_owned())
    );
    // A content whose kinds reach less runs further.
    actors.kinds.get_mut("mork.test:player").expect("the player").habitus.reach = 3.0;
    assert_eq!(actors.ramp_cap(30), RampCap { cells: 9, kind: "mork.test:player", consumer: "aim" });
}

#[test]
fn a_block_states_its_ramp_and_whose_slopes_it_takes() {
    assert!(
        with_one_more(|block| {
            block.as_object_mut().expect("an object").remove("ramp_length");
        })
        .is_err()
    );
    assert!(
        with_one_more(|block| {
            block.as_object_mut().expect("an object").remove("slopes_from");
        })
        .is_err()
    );
    assert!(with_one_more(|block| block["slopes_from"] = "own".into()).is_ok());
    assert!(with_one_more(|block| block["slopes_from"] = "some".into()).is_err());
    let own = with_one_more(|block| block["slopes_from"] = "own".into()).expect("own slopes");
    assert_eq!(own.table().blocks[usize::from(own.id("t:added").expect("the block"))].own_slopes, 1);
}

#[test]
fn a_block_states_its_toughness_or_null_and_each_value_is_held_to_its_bounds() {
    let written = |toughness: serde_json::Value| with_one_more(|block| block["toughness"] = toughness.clone());
    let of = |threshold: u32, durability: u32| serde_json::json!({ "threshold": threshold, "durability": durability });
    let unsaid = with_one_more(|block| {
        block.as_object_mut().expect("an object").remove("toughness");
    })
    .expect_err("no default");
    assert!(unsaid.contains("missing field `toughness`"), "{unsaid}");
    assert!(written(serde_json::Value::Null).is_ok(), "nothing damages it");
    assert!(written(serde_json::json!({ "durability": 1 })).is_err(), "no default threshold");
    assert!(written(serde_json::json!({ "threshold": 0 })).is_err(), "no default durability");
    assert!(written(of(0, 1)).is_ok());
    let most = 1_000_000;
    assert!(written(of(most, most)).is_ok());
    for (toughness, why) in [
        (of(0, 0), format!("toughness.durability 0 is outside 1..={most}")),
        (of(0, most + 1), format!("toughness.durability {} is outside 1..={most}", most + 1)),
        (of(most + 1, 1), format!("toughness.threshold {} is outside 0..={most}", most + 1)),
    ] {
        assert_eq!(written(toughness).map(|_| ()), Err(format!("block t:added: {why}")));
    }
}

#[test]
fn a_ladder_is_four_blocks_one_for_each_facing_in_the_order_of_their_keys() {
    let blocks = expanded([("t:ladder", LADDER), ("a:stone", CUBE), ("z:brick", CUBE)]).expect("expands");
    let ranked: Vec<(&str, u8)> = blocks.in_id_order().map(|(name, block)| (name, block.shape)).collect();
    assert_eq!(
        ranked,
        [
            ("a:stone", MORK_SHAPE_CUBE),
            ("t:ladder_nx", 4),
            ("t:ladder_nz", 3),
            ("t:ladder_px", 2),
            ("t:ladder_pz", 1),
            ("z:brick", MORK_SHAPE_CUBE),
        ],
        "the facings' ids do not follow their order"
    );
    assert_eq!(blocks.id("t:ladder"), None, "the bare entry has no id");
    assert_eq!(blocks.table().kinds, 7);
}

#[test]
fn every_facing_of_a_ladder_resolves_by_name_to_the_id_and_the_shape_it_has() {
    let blocks =
        expanded([("t:ladder", LADDER), ("t:aaa", CUBE), ("t:ladder_x", CUBE), ("u:ladder", LADDER)]).expect("expands");
    let table = blocks.table();
    for entry in ["t:ladder", "u:ladder"] {
        for facing in 0..4 {
            let id = blocks.facing_id(entry, facing).expect("a facing has an id");
            assert_eq!(
                table.blocks[usize::from(id)].shape,
                MORK_SHAPE_LADDER_FIRST + u8::try_from(facing).expect("a facing")
            );
            assert!(table.blocks[usize::from(id)].is_ladder());
        }
    }
    assert_eq!(blocks.facing_id("t:ladder", 4), None, "a ladder has four facings");
    assert_eq!(blocks.facing_id("t:aaa", 0), None, "a cube has none");
    let names: Vec<_> = blocks.in_id_order().map(|(name, _)| name).collect();
    for (facing, suffix) in ["_pz", "_px", "_nz", "_nx"].into_iter().enumerate() {
        let id = blocks.facing_id("t:ladder", facing).expect("a facing has an id");
        assert_eq!(names[usize::from(id) - 1], format!("t:ladder{suffix}"));
    }
}

#[test]
fn each_facing_is_drawn_in_its_entrys_colour() {
    let ladder = BlockContent { colour: [1, 2, 3], ..LADDER };
    let blocks = expanded([("t:ladder", ladder)]).expect("expands");
    assert!(blocks.in_id_order().all(|(_, block)| block.block.colour == [1, 2, 3]));
}

#[test]
fn a_ladder_is_neither_solid_nor_opaque() {
    let ladder = |change: fn(&mut serde_json::Value)| {
        with(|blocks| {
            let mut block = blocks.values().next().expect("a block").clone();
            block["shape"] = "ladder".into();
            block["opaque"] = false.into();
            block["solid"] = false.into();
            block["finish"] = serde_json::Value::Null;
            change(&mut block);
            blocks.insert("t:ladder".to_owned(), block);
        })
    };
    assert!(ladder(|_| {}).is_ok());
    for (what, change) in [
        ("solid", (|block| block["solid"] = true.into()) as fn(&mut serde_json::Value)),
        ("opaque", |block| block["opaque"] = true.into()),
    ] {
        let refused = ladder(change).expect_err(what);
        assert!(refused.starts_with("block t:ladder_"), "the facing is named by its key: {refused}");
        assert!(refused.contains("neither opaque nor solid"), "{refused}");
    }
}

#[test]
fn a_key_that_a_ladders_facing_comes_to_have_is_refused() {
    let refused = expanded([("t:ladder", LADDER), ("t:ladder_px", CUBE)]).expect_err("a collision");
    assert_eq!(refused, "block t:ladder_px is both an entry and a facing of ladder t:ladder");
    let both = expanded([("t:a", LADDER), ("t:a_px", LADDER)]).expect_err("two ladders collide");
    assert_eq!(both, "block t:a_px is both an entry and a facing of ladder t:a");
    assert!(expanded([("t:a_px", CUBE), ("t:a", LADDER)]).is_err(), "whichever is written first");
    assert!(expanded([("t:ladder", LADDER), ("t:ladder_p", CUBE), ("t:ladder_pxx", CUBE)]).is_ok());
}

#[test]
fn the_palette_counts_a_ladders_four_ids() {
    let blocks = |ladders: usize, cubes: usize| {
        with(|blocks| {
            let block = blocks.values().next().expect("a block").clone();
            let mut ladder = block.clone();
            ladder["shape"] = "ladder".into();
            ladder["opaque"] = false.into();
            ladder["solid"] = false.into();
            ladder["finish"] = serde_json::Value::Null;
            blocks.clear();
            (0..ladders).for_each(|n| _ = blocks.insert(format!("t:l{n}"), ladder.clone()));
            (0..cubes).for_each(|n| _ = blocks.insert(format!("t:c{n}"), block.clone()));
        })
    };
    let most = MORK_BLOCK_KINDS - 1;
    assert!(blocks(15, 3).is_ok(), "{most} ids");
    assert_eq!(blocks(15, 4).map(|_| ()), Err(format!("blocks {} is outside 0..={most}", most + 1)));
    assert!(blocks(14, 7).is_ok(), "{most} ids");
    assert!(blocks(16, 0).is_err(), "sixteen ladders are 64 ids");
}

#[test]
fn a_block_must_say_its_shape_and_a_shape_is_one_of_two() {
    let written = |shape: Option<&str>| {
        with(|blocks| {
            let block = blocks.values().next().expect("a block").clone();
            blocks.insert("t:shaped".to_owned(), block);
            let block = blocks.get_mut("t:shaped").expect("inserted");
            match shape {
                Some(shape) => block["shape"] = shape.into(),
                None => _ = block.as_object_mut().expect("an object").remove("shape"),
            }
        })
    };
    assert!(written(Some("cube")).is_ok());
    assert!(written(Some("ladder")).is_err(), "the block it copies is solid");
    assert!(written(Some("stair")).is_err());
    assert!(written(None).is_err());
}

#[test]
fn a_blocks_shape_is_in_the_structural_feed_and_not_the_tuning() {
    let identity = |blocks: &BlocksContent| {
        let (mut structural, mut tuning) = (IdentityHasher::new(), IdentityHasher::new());
        blocks.feed_structural(&mut structural);
        blocks.feed_tunable(&mut tuning);
        (structural.finish(), tuning.finish())
    };
    let ladder = identity(&expanded([("t:a", LADDER)]).expect("expands"));
    let as_cubes = BlockContent { opaque: false, solid: false, ..CUBE };
    let facings = ["t:a_pz", "t:a_px", "t:a_nz", "t:a_nx"].map(|name| (name, as_cubes));
    let cubes = identity(&expanded(facings).expect("expands"));
    assert_ne!(ladder.0, cubes.0, "the same keys, flags and colours, but not the same shape");
    assert_eq!(ladder.1, cubes.1);
}

#[test]
fn a_facing_is_found_only_as_a_ladders() {
    let blocks = expanded([("t:ladder", LADDER), ("t:cube_pz", CUBE)]).expect("expands");
    assert!(blocks.id("t:cube_pz").is_some(), "the cube has an id");
    assert_eq!(blocks.facing_id("t:cube", 0), None, "a cube is no ladder's facing");
    assert!(blocks.facing_id("t:ladder", 0).is_some());
}

#[test]
fn a_ladders_key_is_held_to_the_form_before_its_facings_hide_it() {
    for key in ["t:", ":a", "T:a", "t:a b"] {
        let refused = expanded([(key, LADDER)]);
        assert!(refused.is_err(), "{key} is no <content pack>:<name>");
    }
}

fn valid_finish_json() -> serde_json::Value {
    serde_json::json!({
        "panel": [1, 2],
        "rows": [1, 1],
        "upright": false,
        "tone_percent": 17,
        "dirt_colour": [84, 64, 58],
        "dirt_percent": 25,
        "slide_mm": 30,
    })
}

fn with_opaque_cube(change: impl Fn(&mut serde_json::Value)) -> Result<BlocksContent, String> {
    with(|blocks| {
        let mut block = blocks
            .values()
            .find(|block| block["opaque"] == true && block["solid"] == true && block["shape"] == "cube")
            .expect("an opaque solid cube")
            .clone();
        change(&mut block);
        blocks.insert("t:added".to_owned(), block);
    })
}

#[test]
fn a_block_states_its_finish_or_null_and_populates_the_table() {
    let valid = valid_finish_json();
    let unsaid = with_opaque_cube(|block| {
        block.as_object_mut().expect("an object").remove("finish");
    })
    .expect_err("omitted finish is refused");
    assert!(unsaid.contains("missing field `finish`"), "{unsaid}");
    assert!(with_opaque_cube(|block| block["finish"] = serde_json::Value::Null).is_ok());

    let loaded = with_opaque_cube(|block| block["finish"] = valid.clone()).expect("valid finish loads");
    let id = loaded.id("t:added").expect("added id");
    let table = loaded.table();
    assert_eq!(
        table.finish(id),
        MorkFinish {
            panel: [1, 2],
            rows: [1, 1],
            upright: 0,
            tone_percent: 17,
            dirt_colour: [84, 64, 58],
            dirt_percent: 25,
            slide_mm: 30,
            seed: 0x90b1_36c2,
        }
    );
    assert!(table.finish(id).is_stated());
    assert_eq!(table.validate(), Ok(()));

    // Unknown field inside finish is refused.
    assert!(
        with_opaque_cube(|block| {
            let mut bad = valid.clone();
            bad["extra"] = 1.into();
            block["finish"] = bad;
        })
        .is_err()
    );

    // An all-zero finish object is refused (unlike finish: null).
    let all_zero = serde_json::json!({
        "panel": [0, 0],
        "rows": [0, 0],
        "upright": false,
        "tone_percent": 0,
        "dirt_colour": [0, 0, 0],
        "dirt_percent": 0,
        "slide_mm": 0,
    });
    assert!(
        with_opaque_cube(|block| block["finish"] = all_zero.clone())
            .expect_err("all-zero finish object")
            .contains("finish.panel[0]")
    );
}

/// The shipped names' seeds are pinned by hand, as another hash of them would redraw every wall, and names that differ
/// by little have seeds of their own.
#[test]
fn a_seed_is_its_names_own_and_stays() {
    assert_eq!(name_seed("mork.building-blocks:wood"), 0xa4a9_dbb9);
    assert_eq!(name_seed("mork.building-blocks:brick"), 0x8c77_eee9);
    let letters = || 'a'..='z';
    let names = letters().flat_map(|a| letters().flat_map(move |b| letters().map(move |c| format!("mod:{a}{b}{c}"))));
    let mut seeds: Vec<u32> = names.map(|name| name_seed(&name)).collect();
    let count = seeds.len();
    seeds.sort_unstable();
    seeds.dedup();
    assert_eq!(seeds.len(), count, "two names share a seed");
}

#[test]
fn a_finish_is_refused_on_non_cube_blocks_and_outside_its_bounds() {
    let valid = valid_finish_json();
    // Non-opaque, non-solid, and ladder blocks refuse a finish with the exact error.
    for what in ["non-opaque", "non-solid", "ladder"] {
        let refused = with_opaque_cube(|block| {
            match what {
                "non-opaque" => block["opaque"] = false.into(),
                "non-solid" => block["solid"] = false.into(),
                _ => {
                    block["opaque"] = false.into();
                    block["solid"] = false.into();
                    block["shape"] = "ladder".into();
                }
            }
            block["finish"] = valid.clone();
        })
        .expect_err(what);
        assert!(refused.ends_with(": finish requires an opaque solid cube or slant"), "{what}: {refused}");
        assert!(refused.starts_with("block t:added"), "{what}: {refused}");
    }

    // Extreme legal bounds pass.
    let extreme = serde_json::json!({
        "panel": [1, MAX_FINISH_SPAN],
        "rows": [1, MAX_FINISH_SPAN],
        "upright": true,
        "tone_percent": MAX_TONE_PERCENT,
        "dirt_colour": [255, 0, 128],
        "dirt_percent": MAX_DIRT_PERCENT,
        "slide_mm": MAX_SLIDE_MM,
    });
    assert!(with_opaque_cube(|block| block["finish"] = extreme.clone()).is_ok());

    // Every bound and lo > hi violation fails naming the block.
    for (field, value, expected) in [
        ("panel", serde_json::json!([0, 2]), "finish.panel[0]"),
        ("panel", serde_json::json!([1, MAX_FINISH_SPAN + 1]), "finish.panel[1]"),
        ("panel", serde_json::json!([3, 2]), "finish.panel low 3 exceeds high 2"),
        ("rows", serde_json::json!([0, 1]), "finish.rows[0]"),
        ("rows", serde_json::json!([1, MAX_FINISH_SPAN + 1]), "finish.rows[1]"),
        ("rows", serde_json::json!([4, 2]), "finish.rows low 4 exceeds high 2"),
        ("tone_percent", serde_json::json!(MAX_TONE_PERCENT + 1), "finish.tone_percent"),
        ("dirt_percent", serde_json::json!(MAX_DIRT_PERCENT + 1), "finish.dirt_percent"),
        ("slide_mm", serde_json::json!(MAX_SLIDE_MM + 1), "finish.slide_mm"),
    ] {
        let refused = with_opaque_cube(|block| {
            let mut bad = valid.clone();
            bad[field] = value.clone();
            block["finish"] = bad;
        })
        .expect_err(expected);
        assert!(refused.starts_with("block t:added: ") && refused.contains(expected), "{field} -> {refused}");
    }
}

#[test]
fn a_blocks_finish_is_tunable_and_every_field_enters_the_full_digest() {
    let identity = |finish: Option<BlockFinish>| {
        let blocks = expanded([("t:wall", BlockContent { finish, ..CUBE })]).expect("expands");
        let (mut structural, mut tuning) = (IdentityHasher::new(), IdentityHasher::new());
        blocks.feed_structural(&mut structural);
        blocks.feed_tunable(&mut tuning);
        (structural.finish(), tuning.finish())
    };
    let base_finish = BlockFinish {
        panel: [1, 2],
        rows: [1, 1],
        upright: false,
        tone_percent: 17,
        dirt_colour: [84, 64, 58],
        dirt_percent: 25,
        slide_mm: 30,
    };
    let none = identity(None);
    let some = identity(Some(base_finish));
    assert_eq!(some.0, none.0, "adding a finish is not structural");
    assert_ne!(some.1, none.1, "adding a finish enters the full digest");
    for tuned in [
        BlockFinish { panel: [1, 3], ..base_finish },
        BlockFinish { rows: [1, 2], ..base_finish },
        BlockFinish { upright: true, ..base_finish },
        BlockFinish { tone_percent: 18, ..base_finish },
        BlockFinish { dirt_colour: [85, 64, 58], ..base_finish },
        BlockFinish { dirt_percent: 26, ..base_finish },
        BlockFinish { slide_mm: 31, ..base_finish },
    ] {
        let id = identity(Some(tuned));
        assert_eq!(id.0, none.0, "tuning finish preserves structural digest: {tuned:?}");
        assert_ne!(id.1, some.1, "each finish field enters the full digest: {tuned:?}");
    }
}
