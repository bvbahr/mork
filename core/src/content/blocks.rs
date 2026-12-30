use std::collections::BTreeMap;

use serde::Deserialize;

use crate::content::{Identified, Structural, validate_entry_key};
use crate::identity::IdentityHasher;
use crate::world::block::{
    MORK_SHAPE_CUBE, MORK_SHAPE_LADDER_FIRST, MORK_SHAPE_PANEL, MORK_SHAPE_POST, MORK_SHAPE_SLANT, MorkBlockId,
};

mod table;
mod validate;

pub use table::ToughnessTable;
pub(crate) use validate::{MAX_TOUGHNESS, RAMPS_OPEN};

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
    /// A 45° wedge, an upright bar and a board against one side (`world::shape`). Each keeps its one id, as the way it
    /// lies is in the voxel's word.
    Slant,
    Post,
    Panel,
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
    /// How many cells a one-block rise eases into a slope over this block, 0 for a hard edge
    /// (`world::slope`). Required, as is `slopes_from`, so that a block that stays square says so.
    /// Tuning, not structural (D-4LRBHAGACUTIZZP6): no stored data depends on it, since a player's
    /// ramp marks are kept apart from it.
    pub ramp_length: u8,
    /// Whose slopes the block takes when it is the ground under one.
    pub slopes_from: SlopesFrom,
    /// What it takes to damage and break the block, or `null` for one nothing can damage, written either
    /// way, as a toughness left unsaid is a mistake and not a default. Not tied to `solid`: what does
    /// not stop a body can still be broken.
    #[serde(deserialize_with = "Option::deserialize")]
    pub toughness: Option<Toughness>,
    /// Visual finish on the block's faces, or `null` for an unfinished block; required so that an
    /// omitted finish is a mistake and not a default. Tuning, not structural (D-4LRBHAGACUTIZZP6).
    #[serde(deserialize_with = "Option::deserialize")]
    pub finish: Option<BlockFinish>,
}

/// Visual finish for an opaque solid cube or slant (`world::finish`): panel size in blocks, tone spread,
/// dirt mix, and corner slide in millimetres.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct BlockFinish {
    pub panel: [u8; 2],
    pub rows: [u8; 2],
    pub upright: bool,
    pub tone_percent: u8,
    pub dirt_colour: [u8; 3],
    pub dirt_percent: u8,
    pub slide_mm: u8,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Toughness {
    /// A hit no stronger than this does no damage, however often it lands.
    pub threshold: u32,
    /// The damage that breaks the block.
    pub durability: u32,
}

/// Which raised blocks' slopes a block takes as ground.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SlopesFrom {
    /// Any raised block's: a neighbour's slope may lie across it.
    Any,
    /// Only its own block's: ground of another block raised beside it leaves it square.
    Own,
}

/// A block that has an id: a written entry, or one facing of a ladder's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExpandedBlock {
    pub block: BlockContent,
    /// `MorkBlock::shape`.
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
            let one = |shape| vec![(name.clone(), shape)];
            let facings: Vec<(String, u8)> = match block.shape {
                BlockShape::Cube => one(MORK_SHAPE_CUBE),
                BlockShape::Slant => one(MORK_SHAPE_SLANT),
                BlockShape::Post => one(MORK_SHAPE_POST),
                BlockShape::Panel => one(MORK_SHAPE_PANEL),
                BlockShape::Ladder => (MORK_SHAPE_LADDER_FIRST..)
                    .zip(FACING_SUFFIXES)
                    .map(|(shape, suffix)| (facing_key(name, suffix), shape))
                    .collect(),
            };
            for (key, shape) in facings {
                if block.shape == BlockShape::Ladder && written.contains_key(&key) {
                    return Err(format!("block {key} is both an entry and a facing of ladder {name}"));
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

    /// The id of the block named `name` for a generator to place, or why there is none, beginning with the name. A
    /// generator says no way for a block to lie, so a slant, a post or a panel is none of its, and it makes ground and
    /// walls, which a ladder is not: only a building lays one. The ladder of the roles is found by [`Self::facing_id`].
    pub(crate) fn generated_id(&self, name: &str) -> Result<MorkBlockId, String> {
        let id = self.id(name).ok_or_else(|| format!("{name}, which is no block"))?;
        if self.blocks.get(name).is_some_and(|block| block.shape != MORK_SHAPE_CUBE) {
            return Err(format!("{name}, a slant, a post, a panel or a ladder, which only a building lays"));
        }
        Ok(id)
    }

    /// Whether `name` is the block of a slant, a post or a panel.
    pub(crate) fn is_shaped(&self, name: &str) -> bool {
        self.blocks
            .get(name)
            .is_some_and(|block| matches!(block.shape, MORK_SHAPE_SLANT | MORK_SHAPE_POST | MORK_SHAPE_PANEL))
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
            let BlockContent {
                opaque,
                emission: _,
                solid: _,
                shape: _,
                colour: _,
                ramp_length: _,
                slopes_from: _,
                toughness: _,
                finish: _,
            } = block;
            into.text(name);
            into.u32(u32::from(*opaque));
            into.u32(u32::from(*shape));
        }
    }
}

impl Identified for BlocksContent {
    fn feed_tunable(&self, into: &mut IdentityHasher) {
        for (_, ExpandedBlock { block, shape: _ }) in self.in_id_order() {
            let BlockContent {
                opaque: _,
                emission,
                solid,
                shape: _,
                colour,
                ramp_length,
                slopes_from,
                toughness,
                finish,
            } = block;
            into.u32(u32::from(*emission));
            into.u32(u32::from(*solid));
            for channel in colour {
                into.u32(u32::from(*channel));
            }
            into.u32(u32::from(*ramp_length));
            into.u32(match slopes_from {
                SlopesFrom::Any => 0,
                SlopesFrom::Own => 1,
            });
            match toughness {
                None => into.u32(0),
                Some(Toughness { threshold, durability }) => {
                    into.u32(1);
                    into.u32(*threshold);
                    into.u32(*durability);
                }
            }
            match finish {
                None => into.u32(0),
                Some(BlockFinish { panel, rows, upright, tone_percent, dirt_colour, dirt_percent, slide_mm }) => {
                    into.u32(1);
                    for span in panel {
                        into.u32(u32::from(*span));
                    }
                    for span in rows {
                        into.u32(u32::from(*span));
                    }
                    into.u32(u32::from(*upright));
                    into.u32(u32::from(*tone_percent));
                    for channel in dirt_colour {
                        into.u32(u32::from(*channel));
                    }
                    into.u32(u32::from(*dirt_percent));
                    into.u32(u32::from(*slide_mm));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
