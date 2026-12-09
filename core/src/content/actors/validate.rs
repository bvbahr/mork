use super::{ActorsContent, KindModel, MAX_ACTOR_KINDS};
use crate::content::{AssetsContent, Content, PeerShared, between, validate_entry_key};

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
            if assets.asset_packs.contains(asset_pack) {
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

/// Fails with the reason when `name` is not one path component: a content value never reaches
/// outside the asset folder.
fn validate_file_name(what: &str, name: &str) -> Result<(), String> {
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.');
    if !name.is_empty() && name.chars().all(plain) && !name.starts_with('.') {
        Ok(())
    } else {
        Err(format!("{what} {name:?} is not a plain file name"))
    }
}

impl Content for ActorsContent {
    const FILE: &'static str = "actors.json";
    type Scope = PeerShared;

    fn validate(&self) -> Result<(), String> {
        between("kinds", self.kinds.len(), 1, MAX_ACTOR_KINDS)?;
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
