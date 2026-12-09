use std::collections::BTreeMap;

use serde::Deserialize;

use super::MorkHabitus;
use crate::content::{Identified, Structural};
use crate::identity::IdentityHasher;

mod kinds;
mod validate;

pub use kinds::*;

/// `actors.json`: the actor kinds, keyed `<content pack>:<name>` and numbered by their rank among the keys
/// (D-KXNRJ3JUHPPXMNEZ), each with its own habitus and drawn as a model of an asset pack of skelly-assets.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ActorsContent {
    pub kinds: BTreeMap<String, KindContent>,
    /// The kind every player is, one of `kinds` (D-PEN2IMC2LDAPWBO2: a player is an actor like any
    /// other, so it has a kind like any other).
    pub player: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct KindContent {
    /// What the kind is drawn as.
    pub model: KindModel,
    /// How an actor of the kind moves, how large it is, and where it sees and reaches from.
    pub habitus: MorkHabitus,
}

/// A model of an unpacked asset pack of skelly-assets, written `<asset pack>/<name>` in content: each part one plain
/// file name, so that a content value never reaches outside the asset folder.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(try_from = "String")]
pub struct KindModel {
    /// The asset pack the model is unpacked from, one of those the assets list.
    pub asset_pack: String,
    /// The model's name in the asset pack.
    pub name: String,
}

impl ActorsContent {
    /// The number of the kind keyed `key`, its rank among the keys; `None` when no kind has it.
    pub fn kind_number(&self, key: &str) -> Option<u8> {
        let at = self.kinds.keys().position(|kind| kind == key)?;
        Some(u8::try_from(at).expect("a kind number is below MORK_MAX_ACTOR_KINDS"))
    }
}

impl Structural for ActorsContent {
    fn feed_structural(&self, into: &mut IdentityHasher) {
        let Self { kinds, player: _ } = self;
        // A kind is told by its number, which its key gives. What it is drawn as is its model,
        // which is tuning (D-X2RP3UPR2HQ62XAI), as its habitus is.
        into.texts(kinds.keys().map(String::as_str));
    }
}

impl Identified for ActorsContent {
    fn feed_tunable(&self, into: &mut IdentityHasher) {
        let Self { kinds, player } = self;
        into.text(player);
        for kind in kinds.values() {
            let KindContent { model: KindModel { asset_pack, name }, habitus } = kind;
            into.text(asset_pack);
            into.text(name);
            habitus.feed_tunable(into);
        }
    }
}

#[cfg(test)]
mod tests;
