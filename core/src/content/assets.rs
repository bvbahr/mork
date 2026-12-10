use std::collections::BTreeMap;

use serde::Deserialize;

use crate::content::Identified;
use crate::identity::IdentityHasher;

mod validate;

pub use validate::validate_release;

/// The most asset packs content may want, and the bytes of an asset pack's name and a NUL: bounds of
/// the content, so that a stamp, a log line and a decline's detail that name them stay short.
pub const MAX_ASSET_PACKS: usize = 8;
pub const ASSET_PACK_NAME_BYTES: usize = 33;

/// `assets.json`: the release the art comes from, the digest of its manifest and the asset packs the game
/// wants of it, each by its name to its archive's SHA-256, the digests the asset pin names; which of their
/// models a kind is drawn as is the kind's (`KindContent::model`). Keyed by name, so it reads sorted
/// (D-KXNRJ3JUHPPXMNEZ) and no order of the source reaches the identities.
/// Tuning only (D-2SMYAVH65PNJUJ37): the server holds no asset pack, so nothing a world stores or
/// generates depends on one, and the full digest covers all of it.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct AssetsContent {
    pub release: String,
    pub manifest: String,
    pub asset_packs: BTreeMap<String, String>,
}

impl Identified for AssetsContent {
    fn feed_tunable(&self, into: &mut IdentityHasher) {
        let Self { release, manifest, asset_packs } = self;
        into.text(release);
        into.text(manifest);
        into.texts(asset_packs.keys().map(String::as_str));
        into.texts(asset_packs.values().map(String::as_str));
    }
}

#[cfg(test)]
mod tests;
