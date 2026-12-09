use super::*;
use crate::content::Content;
use crate::content::shared::parse_alone;
use crate::content::tests_support::base;
use crate::world::block::MORK_BLOCK_KINDS;
use crate::world::light::MAX_LIGHT;

type Blocks = serde_json::Map<String, serde_json::Value>;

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
    let block = BlockContent { opaque: true, emission: 0, solid: true, colour: [0; 3] };
    let blocks = BlocksContent {
        blocks: ["b:z", "a:zz", "a.b:z", "a:z"].into_iter().map(|name| (name.to_owned(), block)).collect(),
    };
    let ids = ["a.b:z", "a:z", "a:zz", "b:z"].map(|name| blocks.id(name));
    assert_eq!(ids, [Some(1), Some(2), Some(3), Some(4)]);
    assert_eq!(blocks.id("c:none"), None);
    assert_eq!(blocks.table().kinds, 5);
}
