use super::WorldgenContent;
use crate::content::{Content, SharedFile, validate_entry_key, within};
use crate::world::worldgen::MORK_MAX_WALLS;

impl Content for WorldgenContent {
    const FILE: &'static str = "worldgen.json";
    type Kind = SharedFile;

    fn validate(&self) -> Result<(), String> {
        for (role, name) in self.roles.single() {
            validate_entry_key(&format!("worldgen role {role}'s block"), name)?;
        }
        validate_entry_key("worldgen role ladder's block", &self.roles.ladder)?;
        within("roles.walls", self.roles.walls.len(), MORK_MAX_WALLS)?;
        self.roles.walls.iter().try_for_each(|name| validate_entry_key("worldgen role walls' block", name))?;
        self.shape.validate().map_err(|why| format!("shape.{why}"))?;
        self.stepped.validate().map_err(|why| format!("stepped.{why}"))?;
        if self.faceted && self.map.is_none() {
            return Err("faceted is set without map".to_owned());
        }
        self.map.as_ref().map_or(Ok(()), |map| map.validate().map_err(|why| format!("map {why}")))
    }
}
