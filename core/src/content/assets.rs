use serde::Deserialize;

use super::{Content, PeerShared};
use crate::announcement::{MORK_ASSET_PACK_NAME_BYTES, MORK_MAX_ASSET_PACKS};
use crate::identity::{Identified, IdentityHasher};

/// `assets.json`: the release the art comes from and the asset packs the game wants of it; which of their
/// models a kind is drawn as is the kind's (`KindContent::model`).
/// The server announces its asset packs, and the content identities cover all of it. `PeerShared`: a
/// world is made of what the asset packs hold.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct AssetsContent {
    pub release: String,
    pub asset_packs: Vec<String>,
}

impl Content for AssetsContent {
    const FILE: &'static str = "assets.json";
    type Scope = PeerShared;

    fn validate(&self) -> Result<(), String> {
        if self.release.is_empty() {
            return Err("release is empty".to_owned());
        }
        if self.asset_packs.len() > MORK_MAX_ASSET_PACKS {
            return Err(format!(
                "{} asset packs are more than the {MORK_MAX_ASSET_PACKS} an announcement carries",
                self.asset_packs.len()
            ));
        }
        for asset_pack in &self.asset_packs {
            if asset_pack.is_empty()
                || asset_pack.len() >= MORK_ASSET_PACK_NAME_BYTES
                || !asset_pack.bytes().all(|byte| byte.is_ascii_graphic())
            {
                return Err(format!(
                    "asset pack '{asset_pack}' is not 1..{MORK_ASSET_PACK_NAME_BYTES} printable ASCII characters"
                ));
            }
        }
        Ok(())
    }
}

impl Identified for AssetsContent {
    fn feed_structural(&self, into: &mut IdentityHasher) {
        let Self { asset_packs, release: _ } = self;
        // The names stand in for what the asset packs hold until slice 5c hashes the contents: a world
        // made with other asset packs is another world, and a name is all that can say so before then.
        into.texts(asset_packs.iter().map(String::as_str));
    }

    fn feed_tunable(&self, into: &mut IdentityHasher) {
        let Self { release, asset_packs: _ } = self;
        into.text(release);
    }
}
