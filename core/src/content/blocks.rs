use std::collections::BTreeMap;

use serde::Deserialize;

use crate::content::{Identified, Structural, validate_entry_key};
use crate::identity::IdentityHasher;
use crate::world::block::{MORK_SHAPE_CUBE, MORK_SHAPE_LADDER_FIRST, MORK_SHAPE_SLANT_FIRST, MorkBlockId, MorkFinish};

mod table;
mod validate;

/// `blocks.json`: the blocks a world is made of, keyed `<content pack>:<name>`. A block's id is its rank among
/// the keys plus one (D-KXNRJ3JUHPPXMNEZ), so adding one is a content change alone. Peer-shared:
/// the server's perception and every client's picture must agree on what each id is.
///
/// The keys are those of the ids: a ladder entry is held as its four facings (`expand`), each a block of its own.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(try_from = "BTreeMap<String, BlockContent>")]
pub struct BlocksContent {
    /// A `BTreeMap` of `String`s is in bytewise order, which is the ids' order.
    pub blocks: BTreeMap<String, ExpandedBlock>,
}

/// What a block's shape is, as content writes it.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum BlockShape {
    Cube,
    /// A panel on a wall, climbed; it takes the four facings.
    Ladder,
    /// Half a cube cut along a 45-degree diagonal from lower outer edge to upper inner edge; four facings.
    Slant,
}

/// One block as content writes it, before a ladder is told into its facings.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct BlockContent {
    pub opaque: bool,
    pub emission: u8,
    pub solid: bool,
    pub shape: BlockShape,
    /// sRGB, what a client draws the block's faces in.
    pub colour: [u8; 3],
    /// How its faces differ from that colour and from a square grid.
    pub finish: Option<MorkFinish>,
}

/// A block that has an id: one of a cube's kind, or one facing of a ladder's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExpandedBlock {
    pub block: BlockContent,
    /// `MorkBlock::shape`: 0 for a cube, and 1 to 4 for a ladder facing one less.
    pub shape: u8,
}

/// The key suffix of each facing, which is its number of quarter turns of yaw from +z toward +x.
const FACING_SUFFIXES: [&str; 4] = ["_pz", "_px", "_nz", "_nx"];

impl TryFrom<BTreeMap<String, BlockContent>> for BlocksContent {
    type Error = String;

    /// Tells each ladder into its facings, before any id is ranked. Each written key is held to the key's form first,
    /// as a facing's suffix would hide a bad one, and a facing's key that is another entry's is refused.
    fn try_from(written: BTreeMap<String, BlockContent>) -> Result<Self, String> {
        written.keys().try_for_each(|name| validate_entry_key("block", name))?;
        let mut blocks = BTreeMap::new();
        for (name, block) in &written {
            let facings: Vec<(String, u8)> = match block.shape {
                BlockShape::Cube => vec![(name.clone(), MORK_SHAPE_CUBE)],
                BlockShape::Ladder => (MORK_SHAPE_LADDER_FIRST..)
                    .zip(FACING_SUFFIXES)
                    .map(|(shape, suffix)| (facing_key(name, suffix), shape))
                    .collect(),
                BlockShape::Slant => (MORK_SHAPE_SLANT_FIRST..)
                    .zip(FACING_SUFFIXES)
                    .map(|(shape, suffix)| (facing_key(name, suffix), shape))
                    .collect(),
            };
            for (key, shape) in facings {
                if block.shape != BlockShape::Cube && written.contains_key(&key) {
                    let kind = match block.shape {
                        BlockShape::Ladder => "ladder",
                        BlockShape::Slant => "slant",
                        BlockShape::Cube => unreachable!(),
                    };
                    return Err(format!("block {key} is both an entry and a facing of {kind} {name}"));
                }
                blocks.insert(key, ExpandedBlock { block: *block, shape });
            }
        }
        Ok(Self { blocks })
    }
}

fn facing_key(entry: &str, suffix: &str) -> String {
    format!("{entry}{suffix}")
}

impl BlocksContent {
    /// The blocks in id order, from id 1: air is not content's.
    pub fn in_id_order(&self) -> impl Iterator<Item = (&str, &ExpandedBlock)> {
        self.blocks.iter().map(|(name, block)| (name.as_str(), block))
    }

    /// The id of ladder `entry` facing `facing` quarter turns of yaw from +z, if there is one: how a ladder is
    /// found, as the bare entry has no id.
    pub fn facing_id(&self, entry: &str, facing: usize) -> Option<MorkBlockId> {
        let id = self.id(&facing_key(entry, FACING_SUFFIXES.get(facing)?))?;
        let shape = self.blocks.values().nth(usize::from(id) - 1)?.shape;
        (usize::from(shape) == usize::from(MORK_SHAPE_LADDER_FIRST) + facing).then_some(id)
    }

    /// The id of the block named `name`, if there is one.
    pub fn id(&self, name: &str) -> Option<MorkBlockId> {
        let rank = self.blocks.keys().position(|known| known == name)?;
        MorkBlockId::try_from(rank + 1).ok()
    }
}

impl Structural for BlocksContent {
    fn feed_structural(&self, into: &mut IdentityHasher) {
        // The names, which number the blocks, whether each stops light, which is where sky
        // light starts and so what a column's heights mean, and its shape, which the mesh, the stored
        // light and collision follow, as a save is to keep them.
        for (name, ExpandedBlock { block, shape }) in self.in_id_order() {
            let BlockContent { opaque, emission: _, solid: _, shape: _, colour: _, finish: _ } = block;
            into.text(name);
            into.u32(u32::from(*opaque));
            into.u32(u32::from(*shape));
        }
    }
}

impl Identified for BlocksContent {
    fn feed_tunable(&self, into: &mut IdentityHasher) {
        for (_, ExpandedBlock { block, shape: _ }) in self.in_id_order() {
            let BlockContent { opaque: _, emission, solid, shape: _, colour, finish } = block;
            into.u32(u32::from(*emission));
            into.u32(u32::from(*solid));
            for channel in colour {
                into.u32(u32::from(*channel));
            }
            let MorkFinish { panel, rows, upright, tone_percent, dirt_colour, dirt_percent, slide_mm } =
                finish.unwrap_or_default();
            let flat = [tone_percent, upright, dirt_percent, slide_mm];
            for value in panel.into_iter().chain(rows).chain(dirt_colour).chain(flat) {
                into.u32(u32::from(value));
            }
        }
    }
}

#[cfg(test)]
mod tests;
