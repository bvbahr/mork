use super::WorldgenContent;
use crate::content::{Content, SharedFile, validate_entry_key, within};
use crate::world::worldgen::{MORK_MAX_WALLS, walk_slope};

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
        // A faceted world's ground is its map's, so the floor `stepped` asks for would not be laid: a set would run on
        // other ground than the one it names, with nothing to say so.
        if self.faceted && self.stepped.is_laid() {
            return Err("faceted is set with stepped, whose floor only the noise ground is laid over".to_owned());
        }
        match self.walk_slope_sq {
            None if self.faceted => return Err("faceted is set without walk_slope_sq".to_owned()),
            Some(squared) => walk_slope(squared)?,
            None => {}
        }
        if let Some(map) = &self.map {
            map.validate().map_err(|why| format!("map {why}"))?;
        }
        if let Some(plants) = &self.plants {
            let Some(map) = &self.map else {
                return Err("plants is set without map".to_owned());
            };
            plants.validate(map).map_err(|why| format!("plants {why}"))?;
        }
        Ok(())
    }
}
