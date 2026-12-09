use std::path::Path;

use super::WorldgenContent;
use crate::content::{BlocksContent, Content, ContentError};
use crate::world::block::{AIR, MorkBlockTable};
use crate::world::worldgen::{MORK_MAX_WALLS, MorkWorldgen};

impl WorldgenContent {
    /// The roles as block ids of `blocks`, and the shape: what generating is handed.
    pub fn resolve(&self, blocks: &BlocksContent) -> Result<MorkWorldgen, String> {
        let id = |role: &str, name: &str| {
            blocks.id(name).ok_or_else(|| format!("worldgen role {role} names {name}, which is no block"))
        };
        let [surface, subsoil, rock, slab, window, lamp] = self.roles.single().map(|(role, name)| id(role, name));
        let mut walls = [AIR; MORK_MAX_WALLS];
        for (wall, name) in walls.iter_mut().zip(&self.roles.walls) {
            *wall = id("walls", name)?;
        }
        Ok(MorkWorldgen {
            surface: surface?,
            subsoil: subsoil?,
            rock: rock?,
            slab: slab?,
            window: window?,
            lamp: lamp?,
            walls,
            wall_kinds: u32::try_from(self.roles.walls.len()).expect("validation held the walls to MORK_MAX_WALLS"),
            shape: self.shape,
        })
    }
}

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
