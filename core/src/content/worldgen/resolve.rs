use super::WorldgenContent;
use crate::content::BlocksContent;
use crate::world::block::AIR;
use crate::world::worldgen::{MORK_MAX_WALLS, MorkWorldgen};

impl WorldgenContent {
    /// The roles as block ids of `blocks`, and the shape: what generating is handed. Fails with the
    /// reason when a role names no block, which the one load holds (`SharedContent::from_payload`).
    pub(crate) fn resolve(&self, blocks: &BlocksContent) -> Result<MorkWorldgen, String> {
        let id = |role: &str, name: &str| {
            blocks.generated_id(name).map_err(|why| format!("worldgen role {role} names {why}"))
        };
        let [surface, subsoil, rock, slab, window, lamp] = self.roles.single().map(|(role, name)| id(role, name));
        let ladder = &self.roles.ladder;
        let ladder = blocks
            .facing_id(ladder, 0)
            .ok_or_else(|| format!("worldgen role ladder names {ladder}, which is no ladder"))?;
        let mut walls = [AIR; MORK_MAX_WALLS];
        for (wall, name) in walls.iter_mut().zip(&self.roles.walls) {
            *wall = id("walls", name)?;
        }
        Ok(MorkWorldgen {
            surface: surface?,
            subsoil: subsoil?,
            rock: rock?,
            slab: slab?,
            ladder,
            window: window?,
            lamp: lamp?,
            walls,
            wall_kinds: u32::try_from(self.roles.walls.len()).expect("validation held the walls to MORK_MAX_WALLS"),
            shape: self.shape,
            stepped: self.stepped,
            faceted: u8::from(self.faceted),
            walk_slope_sq: self.walk_slope_sq.unwrap_or(0),
        })
    }
}
