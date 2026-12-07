use serde::Deserialize;

use super::{Content, PeerShared};
use crate::identity::{Identified, IdentityHasher};

/// The most actor kinds the content block holds: every kind is a draw call a frame.
pub const MAX_ACTOR_KINDS: usize = 64;

/// `actors.json`: the actor kinds the client can draw, by their names in one skelly-assets pack.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ActorsContent {
    /// The unpacked pack the kinds' files are read from.
    pub pack: String,
    /// The kinds, in the order their numbers name them.
    pub kinds: Vec<String>,
    /// The kind every player is drawn as, one of `kinds` (D-PEN2IMC2LDAPWBO2: a player is an actor
    /// like any other, so it has a kind like any other).
    pub player: String,
}

impl ActorsContent {
    /// The number of the player's kind among `kinds`.
    pub fn player_kind(&self) -> u8 {
        let at = self.kinds.iter().position(|kind| *kind == self.player).expect("validation found it among the kinds");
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
        self.kinds.iter().try_for_each(|kind| file_name("kind", kind))?;
        if self.kinds.contains(&self.player) {
            Ok(())
        } else {
            Err(format!("player {:?} is not one of the kinds", self.player))
        }
    }
}

impl Identified for ActorsContent {
    fn feed_structural(&self, into: &mut IdentityHasher) {
        let Self { pack, kinds, player: _ } = self;
        // A kind is told by its number, so the order is part of what a world means; the pack's name
        // stands in for its contents as the assets' do.
        into.text(pack);
        into.texts(kinds.iter().map(String::as_str));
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
    fn actor_kinds_are_plain_names_in_a_bounded_list() {
        let actors = |pack: &str, kinds: &str| {
            ActorsContent::parse(&format!(r#"{{"pack": "{pack}", "kinds": {kinds}, "player": "shambler"}}"#))
        };
        assert!(actors("skelly.bestiary", r#"["shambler", "gore_horn-2"]"#).is_ok());
        assert!(actors("skelly.bestiary", r#"["bogling"]"#).is_err(), "the player is one of the kinds");
        assert!(actors("skelly.bestiary", "[]").is_err());
        assert!(actors("../elsewhere", r#"["shambler"]"#).is_err());
        assert!(actors("skelly.bestiary", r#"["a/b"]"#).is_err());
        assert!(actors("skelly.bestiary", r#"[".."]"#).is_err());
        let many = format!("[{}]", vec![r#""x""#; MAX_ACTOR_KINDS + 1].join(","));
        assert!(actors("skelly.bestiary", &many).is_err());
    }
}
