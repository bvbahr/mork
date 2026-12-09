use std::path::Path;

use serde::Deserialize;

use super::{BlocksContent, Content, ContentError, PeerShared, validate_entry_key};
use crate::identity::{Identified, IdentityHasher};
use crate::world::block::{AIR, MorkBlockTable};
use crate::world::worldgen::{MORK_MAX_WALLS, MorkShape, MorkWorldgen};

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

impl Content for WorldgenContent {
    const FILE: &'static str = "worldgen.json";
    type Scope = PeerShared;

    fn validate(&self) -> Result<(), String> {
        for (role, name) in self.roles.single() {
            validate_entry_key(&format!("worldgen role {role}'s block"), name)?;
        }
        if !(1..=MORK_MAX_WALLS).contains(&self.roles.walls.len()) {
            return Err(format!(
                "worldgen role walls lists {} blocks, not 1..={MORK_MAX_WALLS}",
                self.roles.walls.len()
            ));
        }
        self.roles.walls.iter().try_for_each(|name| validate_entry_key("worldgen role walls' block", name))?;
        self.shape.validate().map_err(|why| format!("shape.{why}"))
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

#[cfg(test)]
mod tests {
    use super::super::tests_support::base;
    use super::*;

    #[test]
    fn every_role_names_a_block_and_every_shape_is_bounded() {
        let blocks = BlocksContent::load(&base()).expect("the base blocks load");
        let base = WorldgenContent::load(&base()).expect("the base worldgen loads");
        let resolved = base.resolve(&blocks).expect("the base roles name blocks");
        assert_eq!(resolved.validate_against_blocks(&blocks.table()), Ok(()));
        let mut unknown = base.clone();
        unknown.roles.window = "mork.test:nothing".to_owned();
        assert!(unknown.validate().is_ok() && unknown.resolve(&blocks).is_err(), "a well-formed name of no block");
        let mut unqualified = base.clone();
        unqualified.roles.rock = "stone".to_owned();
        assert!(unqualified.validate().is_err());
        for walls in [vec![], vec![base.roles.slab.clone(); MORK_MAX_WALLS + 1]] {
            let roles = RolesContent { walls, ..base.roles.clone() };
            assert!(WorldgenContent { roles, ..base.clone() }.validate().is_err());
        }
        let low = WorldgenContent { shape: MorkShape { storey: 6, ..base.shape }, ..base.clone() };
        assert_eq!(
            low.validate(),
            Err("shape.storey 6 is outside 7..=32".to_owned()),
            "too low for its windows and lamp"
        );
        let storey = base.shape.storey;
        let through = WorldgenContent { shape: MorkShape { door_height: storey, ..base.shape }, ..base.clone() };
        let ceiling = format!("shape.door_height {storey} is outside 1..={}", storey - 1);
        assert_eq!(through.validate(), Err(ceiling), "a door through the ground floor's ceiling");
        let open = WorldgenContent { shape: MorkShape { cave_skin: -1, ..base.shape }, ..base.clone() };
        assert!(open.validate().is_err_and(|why| why.starts_with("shape.cave_skin -1 ")));
        let walled = |wall_kinds| MorkWorldgen { wall_kinds, ..resolved }.validate_against_blocks(&blocks.table());
        assert_eq!(walled(0), Err(format!("wall_kinds 0 is outside 1..={MORK_MAX_WALLS}")));
    }
}
