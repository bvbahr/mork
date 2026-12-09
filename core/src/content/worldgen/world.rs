use std::path::Path;

use super::WorldgenContent;
use crate::content::{BlocksContent, Content, ContentError};
use crate::world::block::MorkBlockTable;
use crate::world::worldgen::MorkWorldgen;

/// What a world is made of: the blocks, and the worldgen that places them, resolved against them.
#[derive(Clone, Debug)]
pub struct WorldContent {
    pub blocks: BlocksContent,
    pub worldgen: MorkWorldgen,
}

impl WorldContent {
    /// Loads both files, refusing a role that names no block.
    pub fn load(folder: &Path) -> Result<Self, ContentError> {
        let blocks = BlocksContent::load(folder)?;
        let worldgen = WorldgenContent::load(folder)?.resolve(&blocks).map_err(|error| {
            ContentError::Invalid(format!("{}: {error}", folder.join(WorldgenContent::FILE).display()))
        })?;
        Ok(Self { blocks, worldgen })
    }

    pub fn table(&self) -> MorkBlockTable {
        self.blocks.table()
    }

    /// Every block's name by id, air's first.
    pub fn names(&self) -> Vec<&str> {
        std::iter::once("air").chain(self.blocks.in_id_order().map(|(name, _)| name)).collect()
    }
}
