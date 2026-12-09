use std::collections::BTreeMap;

use serde::Deserialize;

use super::{Content, PeerShared, between, validate_entry_key};
use crate::identity::{Identified, IdentityHasher};
use crate::world::block::{AIR, MORK_BLOCK_KINDS, MorkBlock, MorkBlockId, MorkBlockTable};

/// `blocks.json`: the blocks a world is made of, keyed `<content pack>:<name>`. A block's id is its rank among
/// the keys plus one (D-KXNRJ3JUHPPXMNEZ), so adding one is a content change alone. Peer-shared:
/// the server's perception and every client's picture must agree on what each id is.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(transparent)]
pub struct BlocksContent {
    /// A `BTreeMap` of `String`s is in bytewise order, which is the ids' order.
    pub blocks: BTreeMap<String, BlockContent>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct BlockContent {
    pub opaque: bool,
    pub emission: u8,
    pub solid: bool,
    /// sRGB, what a client draws the block's faces in.
    pub colour: [u8; 3],
}

impl BlocksContent {
    /// The blocks in id order, from id 1: air is not content's.
    pub fn in_id_order(&self) -> impl Iterator<Item = (&str, &BlockContent)> {
        self.blocks.iter().map(|(name, block)| (name.as_str(), block))
    }

    /// The id of the block named `name`, if there is one.
    pub fn id(&self, name: &str) -> Option<MorkBlockId> {
        let rank = self.blocks.keys().position(|known| known == name)?;
        MorkBlockId::try_from(rank + 1).ok()
    }

    /// The palette by id; validation has held it to `MORK_BLOCK_KINDS`.
    pub fn table(&self) -> MorkBlockTable {
        let mut table = MorkBlockTable {
            kinds: u32::try_from(self.blocks.len() + 1).unwrap_or(u32::MAX),
            ..MorkBlockTable::default()
        };
        for (slot, (_, block)) in table.blocks.iter_mut().skip(usize::from(AIR) + 1).zip(self.in_id_order()) {
            *slot = MorkBlock::from(block);
        }
        table
    }
}

/// The block as the world holds it: its flags and emission; its colour is the client's.
impl From<&BlockContent> for MorkBlock {
    fn from(block: &BlockContent) -> Self {
        let BlockContent { opaque, emission, solid, colour: _ } = *block;
        Self { opaque: u8::from(opaque), emission, solid: u8::from(solid) }
    }
}

impl Content for BlocksContent {
    const FILE: &'static str = "blocks.json";
    type Scope = PeerShared;

    fn validate(&self) -> Result<(), String> {
        self.blocks.keys().try_for_each(|name| validate_entry_key("block", name))?;
        // Air takes the one id left of the palette.
        between("blocks", self.blocks.len(), 0, MORK_BLOCK_KINDS - 1)?;
        // Of the table's checks, air is the mechanism's and the count is held above; what is left
        // is each block's, named by the key content was written with.
        self.in_id_order().try_for_each(|(name, block)| {
            MorkBlock::from(block).validate().map_err(|why| format!("block {name}: {why}"))
        })
    }
}

impl Identified for BlocksContent {
    fn feed_structural(&self, into: &mut IdentityHasher) {
        // The names, which number the blocks, and whether each stops light, which is where sky
        // light starts and so what a column's heights mean, as a save is to keep them.
        for (name, block) in self.in_id_order() {
            let BlockContent { opaque, emission: _, solid: _, colour: _ } = block;
            into.text(name);
            into.u32(u32::from(*opaque));
        }
    }

    fn feed_tunable(&self, into: &mut IdentityHasher) {
        for (_, block) in self.in_id_order() {
            let BlockContent { opaque: _, emission, solid, colour } = block;
            into.u32(u32::from(*emission));
            into.u32(u32::from(*solid));
            for channel in colour {
                into.u32(u32::from(*channel));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests_support::base;
    use super::*;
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
        BlocksContent::parse(&values.to_string())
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
        assert!(counted(0).is_ok(), "a world may be all air");
        assert!(counted(MORK_BLOCK_KINDS - 1).is_ok(), "air takes the one id left");
        let most = MORK_BLOCK_KINDS - 1;
        assert_eq!(
            counted(MORK_BLOCK_KINDS).map(|_| ()),
            Err(format!("blocks {MORK_BLOCK_KINDS} is outside 0..={most}"))
        );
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
}
