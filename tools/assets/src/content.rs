use std::fmt;
use std::path::Path;

use serde::Deserialize;

/// What the game wants from skelly-assets, as content names it.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct AssetContent {
    /// The release tag.
    pub release: String,
    pub packs: Vec<String>,
    /// Model ids; each must be in the release's manifest, under one of `packs`.
    pub models: Vec<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ContentError {
    Unreadable(String),
    Invalid(String),
    /// The manifest lacks a model the content wants.
    Missing(String),
}

impl fmt::Display for ContentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable(why) | Self::Invalid(why) | Self::Missing(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for ContentError {}

#[derive(Deserialize)]
struct Manifest {
    models: Vec<ManifestModel>,
}

#[derive(Deserialize)]
struct ManifestModel {
    id: String,
    pack: String,
}

impl AssetContent {
    pub fn load(path: &Path) -> Result<Self, ContentError> {
        let text = std::fs::read_to_string(path)
            .map_err(|error| ContentError::Unreadable(format!("{}: {error}", path.display())))?;
        serde_json::from_str(&text).map_err(|error| ContentError::Invalid(error.to_string()))
    }

    /// Fails unless every wanted model is in the release's `manifest` text, inside a wanted pack.
    pub fn check_models(&self, manifest: &str) -> Result<(), ContentError> {
        let manifest: Manifest =
            serde_json::from_str(manifest).map_err(|error| ContentError::Invalid(format!("manifest: {error}")))?;
        for id in &self.models {
            let Some(model) = manifest.models.iter().find(|model| &model.id == id) else {
                return Err(ContentError::Missing(format!("model {id} is not in the release")));
            };
            if !self.packs.contains(&model.pack) {
                return Err(ContentError::Missing(format!(
                    "model {id} is in pack {}, which content does not list",
                    model.pack
                )));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = r#"{"models":[{"id":"shambler","pack":"p"},{"id":"other","pack":"q"}]}"#;

    fn content(models: &[&str]) -> AssetContent {
        AssetContent {
            release: "v1".into(),
            packs: vec!["p".into()],
            models: models.iter().map(|model| (*model).to_owned()).collect(),
        }
    }

    #[test]
    fn models_in_a_wanted_pack_are_found() {
        assert_eq!(content(&["shambler"]).check_models(MANIFEST), Ok(()));
    }

    #[test]
    fn an_absent_model_or_an_unlisted_pack_is_refused() {
        assert!(content(&["ghost"]).check_models(MANIFEST).is_err());
        assert!(content(&["other"]).check_models(MANIFEST).is_err());
    }
}
