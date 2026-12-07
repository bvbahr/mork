use std::collections::BTreeMap;

use serde::Deserialize;

use super::{BodyContent, Content, PeerShared, entry_key};
use crate::identity::{Identified, IdentityHasher};

/// The most actor kinds the content block holds: every kind is a draw call a frame.
pub const MAX_ACTOR_KINDS: usize = 64;

/// `actors.json`: the actor kinds, keyed `pack:name` and numbered by their rank among the keys
/// (D-KXNRJ3JUHPPXMNEZ), each with its own body and drawn as a model of one skelly-assets pack.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ActorsContent {
    /// The unpacked pack the kinds' models are read from.
    pub pack: String,
    pub kinds: BTreeMap<String, KindContent>,
    /// The kind every player is, one of `kinds` (D-PEN2IMC2LDAPWBO2: a player is an actor like any
    /// other, so it has a kind like any other).
    pub player: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct KindContent {
    /// The model's name in the pack.
    pub model: String,
    /// How an actor of the kind moves, how large it is, and where it sees and reaches from.
    pub body: BodyContent,
}

/// Each kind's body by the kind's number, as plain data that a server's options hold.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyTable {
    kinds: usize,
    bodies: [BodyContent; MAX_ACTOR_KINDS],
}

impl BodyTable {
    /// The body of the kind numbered `kind`; `None` for a number no kind has.
    pub fn of(&self, kind: u8) -> Option<&BodyContent> {
        self.bodies[..self.kinds].get(usize::from(kind))
    }

    /// Whether every kind's actors can be held to the chunks around them at `tick_hz`
    /// (`BodyContent::check_for_tick`); the first that cannot is named by its number.
    pub fn check_for_tick(&self, tick_hz: u32) -> Result<(), String> {
        self.bodies[..self.kinds].iter().enumerate().try_for_each(|(kind, body)| {
            body.check_for_tick(tick_hz).map_err(|why| format!("actor kind {kind}: {why}"))
        })
    }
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

    /// The body of the player's kind.
    pub fn player_body(&self) -> BodyContent {
        self.kinds[&self.player].body
    }

    /// Each kind's body by its number.
    pub fn bodies(&self) -> BodyTable {
        let first = self.kinds.values().next().expect("validation found a kind").body;
        let mut table = BodyTable { kinds: self.kinds.len(), bodies: [first; MAX_ACTOR_KINDS] };
        for (slot, kind) in table.bodies.iter_mut().zip(self.kinds.values()) {
            *slot = kind.body;
        }
        table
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
            kind.body.validate().map_err(|why| format!("actor kind {key}: {why}"))?;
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
            let KindContent { model, body: _ } = kind;
            into.text(key);
            into.text(model);
        }
    }

    fn feed_tunable(&self, into: &mut IdentityHasher) {
        let Self { pack: _, kinds, player } = self;
        into.text(player);
        for kind in kinds.values() {
            let KindContent { model: _, body } = kind;
            body.feed_tunable(into);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A body that fits every bound, `walk_speed` aside.
    fn body(walk_speed: f32) -> serde_json::Value {
        serde_json::json!({
            "walk_speed": walk_speed, "ground_acceleration": 40.0, "air_acceleration": 8.0, "gravity": 24.0,
            "jump_speed": 8.0, "terminal_speed": 50.0, "step_height": 0.6, "radius": 0.3, "height": 1.8,
            "eye_height": 1.6, "reach": 5.0,
        })
    }

    /// Actors of the asset pack `pack` whose player is `t:player`, of the kinds `(key, model)`,
    /// each walking as fast as its place in the list, plus one.
    fn actors(pack: &str, kinds: &[(&str, &str)]) -> Result<ActorsContent, String> {
        let mut speed = 0.0;
        let kinds: serde_json::Map<_, _> = kinds
            .iter()
            .map(|(key, model)| {
                speed += 1.0;
                ((*key).to_owned(), serde_json::json!({"model": model, "body": body(speed)}))
            })
            .collect();
        ActorsContent::parse(&serde_json::json!({"pack": pack, "kinds": kinds, "player": "t:player"}).to_string())
    }

    #[test]
    fn actor_kinds_are_keyed_with_plain_model_names_and_numbered_by_key() {
        let both = [("t:player", "shambler"), ("a:gore_horn", "gore_horn-2")];
        let parsed = actors("skelly.bestiary", &both).expect("keyed kinds with plain models");
        assert_eq!((parsed.player_kind(), parsed.models().collect::<Vec<_>>()), (1, vec!["gore_horn-2", "shambler"]));
        assert!(actors("skelly.bestiary", &[("t:bogling", "bogling")]).is_err(), "the player is a kind");
        assert!(actors("skelly.bestiary", &[]).is_err());
        assert!(actors("../elsewhere", &[("t:player", "shambler")]).is_err());
        assert!(actors("skelly.bestiary", &[("t:player", "a/b")]).is_err());
        assert!(actors("skelly.bestiary", &[("t:player", "..")]).is_err());
        let bare = [("t:player", "shambler"), ("bogling", "bogling")];
        assert!(actors("skelly.bestiary", &bare).is_err(), "a key names its pack");
        let keys: Vec<_> = (0..MAX_ACTOR_KINDS).map(|n| format!("t:k{n}")).collect();
        let many: Vec<_> = keys.iter().map(|key| (key.as_str(), "x")).chain([("t:player", "x")]).collect();
        assert!(actors("skelly.bestiary", &many).is_err());
    }

    #[test]
    fn each_kind_has_a_body_of_its_own_by_its_number() {
        let both = [("t:player", "shambler"), ("a:gore_horn", "gore_horn")];
        let parsed = actors("skelly.bestiary", &both).expect("two kinds");
        let bodies = parsed.bodies();
        let speed = |kind| bodies.of(kind).map(|body| body.walk_speed);
        assert_eq!((speed(0), speed(1), speed(2)), (Some(2.0), Some(1.0), None), "numbered by key, not by place");
        assert_eq!(parsed.player_body().walk_speed, 1.0);
        let still = serde_json::json!({"model": "m", "body": body(0.0)});
        let still = serde_json::json!({"pack": "p", "player": "t:player", "kinds": {"t:player": still}});
        assert!(ActorsContent::parse(&still.to_string()).is_err(), "a body is held to the bounds of one");
    }
}
