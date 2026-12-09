use serde::Deserialize;

use crate::content::{Identified, Structural};
use crate::identity::IdentityHasher;

mod validate;

pub use validate::validate_release;

/// `assets.json`: the release the art comes from and the asset packs the game wants of it; which of their
/// models a kind is drawn as is the kind's (`KindContent::model`).
/// The server announces its asset packs, and the content identities cover all of it. Shared: a
/// world is made of what the asset packs hold.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct AssetsContent {
    pub release: String,
    pub asset_packs: Vec<String>,
}

impl Structural for AssetsContent {
    fn feed_structural(&self, into: &mut IdentityHasher) {
        let Self { asset_packs, release: _ } = self;
        // The names stand in for what the asset packs hold until slice 5c hashes the contents: a world
        // made with other asset packs is another world, and a name is all that can say so before then.
        into.texts(asset_packs.iter().map(String::as_str));
    }
}

impl Identified for AssetsContent {
    fn feed_tunable(&self, into: &mut IdentityHasher) {
        let Self { release, asset_packs: _ } = self;
        into.text(release);
    }
}

#[cfg(test)]
mod tests;
