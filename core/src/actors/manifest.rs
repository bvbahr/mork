//! The pinned skelly-assets release's manifest, read for what each actor kind is drawn as. A kind's
//! model is named `pack/name` in content (D-X2RP3UPR2HQ62XAI); whether that name is a mob or a doll,
//! and where its files lie in its pack, is the manifest's to say, so mork copies none of skelly-assets'
//! layout. The asset tool looks every kind up here at fetch and the core again at load, so a wrong
//! name fails before play and both find a model the one way.
//!
//! Only the fields the lookup reads are parsed, in skelly-assets' own names; the manifest is the
//! release's, pinned by its digest, so fields it adds are skipped rather than refused.

use serde::Deserialize;

use crate::content::{ActorsContent, AssetsContent, KindModel};

/// The manifest's file name, in the release and beside the packs the asset tool unpacks.
pub const MANIFEST_FILE: &str = "manifest.json";

/// The manifest's `kind` of a model drawn as a mob: one GLB of rigid bones, with its body and clips.
const MOB: &str = "mob";

/// What the manifest says of the models, dolls and motions a kind can be drawn with.
#[derive(Debug, Deserialize)]
pub struct Manifest {
    pub models: Vec<ModelEntry>,
    pub dolls: Vec<DollEntry>,
}

/// A model of the release. Paths are under its pack's folder.
#[derive(Debug, Deserialize)]
pub struct ModelEntry {
    pub id: String,
    pub kind: String,
    pub pack: String,
    pub path: String,
    /// A mob's body file.
    pub body: Option<String>,
    /// A mob's clips file.
    pub clips: Option<String>,
}

/// A doll of the release: part models seated on a rig of its own.
#[derive(Debug, Deserialize)]
pub struct DollEntry {
    pub id: String,
    pub pack: String,
    /// The rig file, under the pack's folder.
    pub rig: String,
}

/// What a kind's model is in the release.
#[derive(Clone, Copy, Debug)]
pub enum Drawn<'m> {
    Mob(&'m ModelEntry),
    Doll(&'m DollEntry),
}

impl Manifest {
    pub fn parse(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|error| format!("{MANIFEST_FILE}: {error}"))
    }

    /// What `model` is: a mob or a doll of the release in its pack, which must be one of `packs`.
    pub fn resolve(&self, model: &KindModel, packs: &[String]) -> Result<Drawn<'_>, String> {
        let mob = self.models.iter().find(|entry| entry.kind == MOB && entry.id == model.name);
        let doll = self.dolls.iter().find(|entry| entry.id == model.name);
        let (pack, drawn) = match (mob, doll) {
            (Some(mob), None) => (&mob.pack, Drawn::Mob(mob)),
            (None, Some(doll)) => (&doll.pack, Drawn::Doll(doll)),
            (None, None) => return Err(format!("model {model} is neither a mob nor a doll of the release")),
            (Some(_), Some(_)) => return Err(format!("model {model} is both a mob and a doll of the release")),
        };
        if *pack != model.pack {
            return Err(format!("model {model} is in pack {pack} of the release, not in {}", model.pack));
        }
        if !packs.contains(pack) {
            return Err(format!("model {model} is in pack {pack}, which the assets do not list"));
        }
        Ok(drawn)
    }

    /// What each kind of `actors` is drawn as, in the order the kinds are numbered; the first that is
    /// not found is named with its model.
    pub fn kinds(&self, actors: &ActorsContent, assets: &AssetsContent) -> Result<Vec<Drawn<'_>>, String> {
        actors
            .kinds
            .iter()
            .map(|(key, kind)| {
                self.resolve(&kind.model, &assets.packs).map_err(|why| format!("actor kind {key}: {why}"))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A manifest of a mob and an item in `p`, a doll in `q`, and a name that is both a mob and a doll.
    const MANIFEST: &str = r#"{
        "models": [
            {"id": "shambler", "kind": "mob", "pack": "p", "path": "a/shambler.glb", "body": "b.json", "clips": "c.json"},
            {"id": "bust", "kind": "item", "pack": "q", "path": "a/bust.glb"},
            {"id": "twin", "kind": "mob", "pack": "p", "path": "a/twin.glb", "body": "b.json", "clips": "c.json"}
        ],
        "dolls": [
            {"id": "player", "pack": "q", "rig": "motions/doll.rig.json", "models": {"bust": "bust"}},
            {"id": "twin", "pack": "p", "rig": "r.json", "models": {}}
        ],
        "motions": []
    }"#;

    fn model(text: &str) -> KindModel {
        KindModel::try_from(text.to_owned()).expect("pack/name")
    }

    fn packs(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn a_mob_and_a_doll_are_found_in_a_listed_pack() {
        let manifest = Manifest::parse(MANIFEST).expect("parses");
        let listed = packs(&["p", "q"]);
        assert!(
            matches!(manifest.resolve(&model("p/shambler"), &listed), Ok(Drawn::Mob(mob)) if mob.path == "a/shambler.glb")
        );
        assert!(
            matches!(manifest.resolve(&model("q/player"), &listed), Ok(Drawn::Doll(doll)) if doll.rig == "motions/doll.rig.json")
        );
    }

    #[test]
    fn a_name_in_neither_list_in_both_or_in_another_pack_is_refused_by_name() {
        let manifest = Manifest::parse(MANIFEST).expect("parses");
        let listed = packs(&["p", "q"]);
        let refused = |name: &str, packs: &[String]| manifest.resolve(&model(name), packs).expect_err(name);
        assert!(refused("p/ghost", &listed).contains("p/ghost is neither a mob nor a doll"));
        assert!(refused("q/bust", &listed).contains("q/bust is neither"), "an item is not a mob");
        assert!(refused("p/twin", &listed).contains("p/twin is both a mob and a doll"));
        assert!(refused("p/player", &listed).contains("is in pack q of the release, not in p"));
        assert!(refused("q/player", &packs(&["p"])).contains("q/player is in pack q, which the assets do not list"));
    }
}
