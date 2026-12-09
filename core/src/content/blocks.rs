use std::collections::BTreeMap;

use serde::Deserialize;

use crate::content::{Identified, Structural};
use crate::identity::IdentityHasher;
use crate::world::block::MorkBlockId;

mod table;
mod validate;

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
}

impl Structural for BlocksContent {
    fn feed_structural(&self, into: &mut IdentityHasher) {
        // The names, which number the blocks, and whether each stops light, which is where sky
        // light starts and so what a column's heights mean, as a save is to keep them.
        for (name, block) in self.in_id_order() {
            let BlockContent { opaque, emission: _, solid: _, colour: _ } = block;
            into.text(name);
            into.u32(u32::from(*opaque));
        }
    }
}

impl Identified for BlocksContent {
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
mod tests;
