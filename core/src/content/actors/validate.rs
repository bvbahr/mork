use super::{ActorsContent, KindModel, MORK_MAX_ACTOR_KINDS};
use crate::content::{AssetsContent, Content, SharedFile, validate_entry_key, validate_file_name, within};

impl std::fmt::Display for KindModel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/{}", self.asset_pack, self.name)
    }
}

impl TryFrom<String> for KindModel {
    type Error = String;

    fn try_from(model: String) -> Result<Self, String> {
        let (asset_pack, name) =
            model.split_once('/').ok_or_else(|| format!("model {model:?} is not <asset pack>/<name>"))?;
        validate_file_name("model asset pack", asset_pack)?;
        validate_file_name("model", name)?;
        Ok(Self { asset_pack: asset_pack.to_owned(), name: name.to_owned() })
    }
}

impl ActorsContent {
    /// Fails with the reason when a kind's actors cannot be held to the chunks around them at
    /// `tick_hz` (`MorkHabitus::validate_against_tick`); the first that cannot is named by its key.
    pub fn validate_against_tick(&self, tick_hz: u32) -> Result<(), String> {
        self.kinds.iter().try_for_each(|(key, kind)| {
            kind.habitus.validate_against_tick(tick_hz).map_err(|why| format!("actor kind {key}: {why}"))
        })
    }

    /// Fails with the reason when a kind is drawn as a model of an asset pack `assets` do not list,
    /// which no client has unpacked; the first such kind is named by its key.
    pub fn validate_against_assets(&self, assets: &AssetsContent) -> Result<(), String> {
        self.kinds.iter().try_for_each(|(key, kind)| {
            let KindModel { asset_pack, .. } = &kind.model;
            if assets.asset_packs.contains_key(asset_pack) {
                Ok(())
            } else {
                Err(format!(
                    "actor kind {key}: model {} is in asset pack {asset_pack}, which the assets do not list",
                    kind.model
                ))
            }
        })
    }
}

impl Content for ActorsContent {
    const FILE: &'static str = "actors.json";
    type Kind = SharedFile;

    fn validate(&self) -> Result<(), String> {
        within("kinds", self.kinds.len(), MORK_MAX_ACTOR_KINDS)?;
        for (key, kind) in &self.kinds {
            validate_entry_key("actor kind", key)?;
            kind.habitus.validate().map_err(|why| format!("actor kind {key}: {why}"))?;
        }
        if self.kinds.contains_key(&self.player) {
            Ok(())
        } else {
            Err(format!("player {:?} is not one of the kinds", self.player))
        }
    }
}
