use super::WorldgenContent;
use crate::content::{Content, PeerShared, validate_entry_key, within};
use crate::world::worldgen::MORK_MAX_WALLS;

impl Content for WorldgenContent {
    const FILE: &'static str = "worldgen.json";
    type Scope = PeerShared;

    fn validate(&self) -> Result<(), String> {
        for (role, name) in self.roles.single() {
            validate_entry_key(&format!("worldgen role {role}'s block"), name)?;
        }
        within("roles.walls", self.roles.walls.len(), MORK_MAX_WALLS)?;
        self.roles.walls.iter().try_for_each(|name| validate_entry_key("worldgen role walls' block", name))?;
        self.shape.validate().map_err(|why| format!("shape.{why}"))
    }
}
