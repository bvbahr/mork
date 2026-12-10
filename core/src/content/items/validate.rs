use super::{ItemsContent, LightContent, MAX_KIT_SLOTS, MORK_MAX_ITEM_KINDS};
use crate::content::{Content, SharedFile, between, validate_entry_key, validate_full_value, within};
use crate::world::light::MAX_LIGHT;

impl Content for ItemsContent {
    const FILE: &'static str = "items.json";
    type Kind = SharedFile;

    fn validate(&self) -> Result<(), String> {
        between("kinds", self.kinds.len(), 0, MORK_MAX_ITEM_KINDS)?;
        for (key, kind) in &self.kinds {
            validate_entry_key("item kind", key)?;
            if let Some(light) = &kind.light {
                validate_light(*light).map_err(|why| format!("item kind {key}: light {why}"))?;
            }
        }
        within("kit_slots", usize::from(self.kit_slots), MAX_KIT_SLOTS)?;
        between("spawn_kit", self.spawn_kit.len(), 0, usize::from(self.kit_slots))
            .map_err(|why| format!("{why}, the kit's slots"))?;
        match self.spawn_kit.iter().find(|key| !self.kinds.contains_key(*key)) {
            Some(key) => Err(format!("spawn_kit names {key}, which is no item kind")),
            None => Ok(()),
        }
    }
}

fn validate_light(light: LightContent) -> Result<(), String> {
    within("level", light.level, MAX_LIGHT)?;
    validate_full_value("colour", light.colour)
}
