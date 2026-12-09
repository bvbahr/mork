use serde::Deserialize;

use super::BlocksContent;
use crate::identity::{Identified, IdentityHasher};
use crate::world::block::AIR;
use crate::world::worldgen::{MORK_MAX_WALLS, MorkShape, MorkWorldgen};

mod validate;
mod world;

pub use world::*;

/// `worldgen.json`: which block fills each of worldgen's roles, and the numbers its shapes are
/// sized by (D-4E4CXEBLW34HYYGO). Peer-shared and wholly structural: a client generates the
/// chunks nobody has edited, so its terrain must be the server's.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct WorldgenContent {
    pub roles: RolesContent,
    pub shape: MorkShape,
}

/// Each role names a block by its key; one block may fill several.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct RolesContent {
    pub surface: String,
    pub subsoil: String,
    pub rock: String,
    pub slab: String,
    pub window: String,
    pub lamp: String,
    pub walls: Vec<String>,
}

impl RolesContent {
    /// The roles that name one block each, by the role's name.
    fn single(&self) -> [(&'static str, &str); 6] {
        let Self { surface, subsoil, rock, slab, window, lamp, walls: _ } = self;
        [("surface", surface), ("subsoil", subsoil), ("rock", rock), ("slab", slab), ("window", window), ("lamp", lamp)]
    }
}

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

impl Identified for WorldgenContent {
    fn feed_structural(&self, into: &mut IdentityHasher) {
        let Self { roles, shape } = self;
        roles.single().iter().for_each(|(_, name)| into.text(name));
        into.texts(roles.walls.iter().map(String::as_str));
        let MorkShape { overhang, cave_skin, subsoil_depth, plot_margin, storey, foundation, door_height } = *shape;
        for number in [overhang, cave_skin, subsoil_depth, plot_margin, storey, foundation, door_height] {
            into.u32(number.cast_unsigned());
        }
    }

    fn feed_tunable(&self, _: &mut IdentityHasher) {}
}

#[cfg(test)]
mod tests;
