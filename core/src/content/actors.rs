use std::collections::BTreeMap;

use serde::Deserialize;

use super::{Content, PeerShared, entry_key};
use crate::identity::{Identified, IdentityHasher};

/// The most actor kinds the content block holds: every kind is a draw call a frame.
pub const MAX_ACTOR_KINDS: usize = 64;

/// `actors.json`: the actor kinds, keyed `pack:name` and numbered by their rank among the keys
/// (D-KXNRJ3JUHPPXMNEZ), each drawn as a model of one skelly-assets pack.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ActorsContent {
    /// The unpacked pack the kinds' models are read from.
    pub pack: String,
    pub kinds: BTreeMap<String, KindContent>,
    /// The kind every player is, one of `kinds` (D-PEN2IMC2LDAPWBO2: a player is an actor like any
    /// other, so it has a kind like any other).
    pub player: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct KindContent {
    /// The model's name in the pack.
    pub model: String,
}

impl ActorsContent {
    /// Each kind's model, in the order the kinds are numbered.
    pub fn models(&self) -> impl Iterator<Item = &str> {
        self.kinds.values().map(|kind| kind.model.as_str())
    }

    /// The number of the player's kind.
    pub fn player_kind(&self) -> u8 {
        let at = self.kinds.keys().position(|kind| *kind == self.player).expect("validation found it among the kinds");
        u8::try_from(at).expect("a kind number is below MAX_ACTOR_KINDS")
    }
}

/// A name that is one path component: a content value never reaches outside the asset folder.
fn file_name(what: &str, name: &str) -> Result<(), String> {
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
        file_name("pack", &self.pack)?;
        if !(1..=MAX_ACTOR_KINDS).contains(&self.kinds.len()) {
            return Err(format!("{} kinds is outside 1..={MAX_ACTOR_KINDS}", self.kinds.len()));
        }
        for (key, kind) in &self.kinds {
            entry_key("actor kind", key)?;
            file_name("model", &kind.model)?;
        }
        if self.kinds.contains_key(&self.player) {
            Ok(())
        } else {
            Err(format!("player {:?} is not one of the kinds", self.player))
        }
    }
}

impl Identified for ActorsContent {
    fn feed_structural(&self, into: &mut IdentityHasher) {
        let Self { pack, kinds, player: _ } = self;
        // A kind is told by its number, which its key gives, and drawn as its model; the pack's
        // name stands in for its contents as the assets' do.
        into.text(pack);
        for (key, kind) in kinds {
            let KindContent { model } = kind;
            into.text(key);
            into.text(model);
        }
    }

    fn feed_tunable(&self, into: &mut IdentityHasher) {
        let Self { pack: _, kinds: _, player } = self;
        into.text(player);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actor_kinds_are_keyed_with_plain_model_names_and_numbered_by_key() {
        let actors = |pack: &str, kinds: &str| {
            ActorsContent::parse(&format!(r#"{{"pack": "{pack}", "kinds": {{{kinds}}}, "player": "t:player"}}"#))
        };
        let both = r#""t:player": {"model": "shambler"}, "a:gore_horn": {"model": "gore_horn-2"}"#;
        let parsed = actors("skelly.bestiary", both).expect("keyed kinds with plain models");
        assert_eq!((parsed.player_kind(), parsed.models().collect::<Vec<_>>()), (1, vec!["gore_horn-2", "shambler"]));
        assert!(actors("skelly.bestiary", r#""t:bogling": {"model": "bogling"}"#).is_err(), "the player is a kind");
        assert!(actors("skelly.bestiary", "").is_err());
        assert!(actors("../elsewhere", r#""t:player": {"model": "shambler"}"#).is_err());
        assert!(actors("skelly.bestiary", r#""t:player": {"model": "a/b"}"#).is_err());
        assert!(actors("skelly.bestiary", r#""t:player": {"model": ".."}"#).is_err());
        let bare = r#""t:player": {"model": "shambler"}, "bogling": {"model": "bogling"}"#;
        assert!(actors("skelly.bestiary", bare).is_err(), "a key names its pack");
        let many: Vec<_> = (0..=MAX_ACTOR_KINDS).map(|n| format!(r#""t:k{n}": {{"model": "x"}}"#)).collect();
        let many = format!(r#""t:player": {{"model": "x"}}, {}"#, many.join(","));
        assert!(actors("skelly.bestiary", &many).is_err());
    }
}
