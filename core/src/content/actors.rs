use std::collections::BTreeMap;

use serde::Deserialize;

use super::{AssetsContent, Content, MorkHabitus, PeerShared, between, validate_entry_key};
use crate::identity::{Identified, IdentityHasher};

/// The most actor kinds the content block holds: every kind is a draw call a frame.
pub const MAX_ACTOR_KINDS: usize = 64;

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

/// Each kind's habitus by the kind's number, and which kind the players are, as plain data that a
/// server's options hold. Made only from validated content, so the players' kind is one of the
/// kinds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HabitusTable {
    kinds: usize,
    player: u8,
    habitus: [MorkHabitus; MAX_ACTOR_KINDS],
}

impl HabitusTable {
    /// The habitus of the kind numbered `kind`; `None` for a number no kind has.
    pub fn of(&self, kind: u8) -> Option<&MorkHabitus> {
        self.habitus[..self.kinds].get(usize::from(kind))
    }

    /// The number of the kind every player is.
    pub fn player_kind(&self) -> u8 {
        self.player
    }

    /// The habitus of the players' kind.
    pub fn player(&self) -> &MorkHabitus {
        &self.habitus[usize::from(self.player)]
    }

    /// Fails with the reason when a kind's actors cannot be held to the chunks around them at
    /// `tick_hz` (`MorkHabitus::validate_against_tick`); the first that cannot is named by its number,
    /// as the table holds no keys. Content is validated by key, while it has them
    /// (`ActorsContent::validate_against_tick`): this guards the options a server starts on.
    pub fn validate_against_tick(&self, tick_hz: u32) -> Result<(), String> {
        self.habitus[..self.kinds].iter().enumerate().try_for_each(|(kind, habitus)| {
            habitus.validate_against_tick(tick_hz).map_err(|why| format!("actor kind {kind}: {why}"))
        })
    }
}

impl ActorsContent {
    /// Each kind's model, in the order the kinds are numbered.
    pub fn models(&self) -> impl Iterator<Item = &KindModel> {
        self.kinds.values().map(|kind| &kind.model)
    }

    /// The number of the kind keyed `key`, its rank among the keys; `None` when no kind has it.
    pub fn kind_number(&self, key: &str) -> Option<u8> {
        let at = self.kinds.keys().position(|kind| kind == key)?;
        Some(u8::try_from(at).expect("a kind number is below MAX_ACTOR_KINDS"))
    }

    /// The number of the player's kind.
    pub fn player_kind(&self) -> u8 {
        self.kind_number(&self.player).expect("validation found it among the kinds")
    }

    /// The habitus of the player's kind.
    pub fn player_habitus(&self) -> MorkHabitus {
        self.kinds[&self.player].habitus
    }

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

    /// Each kind's habitus by its number, and the player's kind.
    pub fn habitus_table(&self) -> HabitusTable {
        let mut habitus = [self.player_habitus(); MAX_ACTOR_KINDS];
        for (slot, kind) in habitus.iter_mut().zip(self.kinds.values()) {
            *slot = kind.habitus;
        }
        HabitusTable { kinds: self.kinds.len(), player: self.player_kind(), habitus }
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

impl Identified for ActorsContent {
    fn feed_structural(&self, into: &mut IdentityHasher) {
        let Self { kinds, player: _ } = self;
        // A kind is told by its number, which its key gives. What it is drawn as is its model,
        // which is tuning (D-X2RP3UPR2HQ62XAI), as its habitus is.
        into.texts(kinds.keys().map(String::as_str));
    }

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
mod tests {
    use super::*;

    /// A habitus that fits every bound, `walk_speed` aside.
    fn habitus(walk_speed: f32) -> serde_json::Value {
        serde_json::json!({
            "walk_speed": walk_speed, "ground_acceleration": 40.0, "air_acceleration": 8.0, "gravity": 24.0,
            "jump_speed": 8.0, "terminal_speed": 50.0, "step_height": 0.6, "radius": 0.3, "height": 1.8,
            "eye_height": 1.6, "reach": 5.0,
        })
    }

    /// Actors whose player is `t:player`, of the kinds `(key, model)`, each walking as fast as its
    /// place in the list, plus one.
    fn actors(kinds: &[(&str, &str)]) -> Result<ActorsContent, String> {
        let mut speed = 0.0;
        let kinds: serde_json::Map<_, _> = kinds
            .iter()
            .map(|(key, model)| {
                speed += 1.0;
                ((*key).to_owned(), serde_json::json!({"model": model, "habitus": habitus(speed)}))
            })
            .collect();
        ActorsContent::parse(&serde_json::json!({"kinds": kinds, "player": "t:player"}).to_string())
    }

    #[test]
    fn actor_kinds_are_keyed_with_models_of_an_asset_pack_and_numbered_by_key() {
        let both = [("t:player", "skelly.bestiary/shambler"), ("a:gore_horn", "other.pack/gore_horn-2")];
        let parsed = actors(&both).expect("keyed kinds with plain models");
        let models: Vec<_> = parsed.models().map(|model| (model.asset_pack.as_str(), model.name.as_str())).collect();
        assert_eq!(parsed.player_kind(), 1);
        assert_eq!(models, [("other.pack", "gore_horn-2"), ("skelly.bestiary", "shambler")]);
        assert!(actors(&[("t:bogling", "p/bogling")]).is_err(), "the player is a kind");
        assert!(actors(&[]).is_err());
        for model in ["shambler", "../elsewhere/shambler", "p/a/b", "p/..", "/shambler", "p/"] {
            assert!(actors(&[("t:player", model)]).is_err(), "{model} is no <asset pack>/<name> of plain names");
        }
        let bare = [("t:player", "p/shambler"), ("bogling", "p/bogling")];
        assert!(actors(&bare).is_err(), "a key names its content pack");
        let keys: Vec<_> = (0..MAX_ACTOR_KINDS).map(|n| format!("t:k{n}")).collect();
        let many: Vec<_> = keys.iter().map(|key| (key.as_str(), "p/x")).chain([("t:player", "p/x")]).collect();
        let past = MAX_ACTOR_KINDS + 1;
        assert_eq!(actors(&many), Err(format!("kinds {past} is outside 1..={MAX_ACTOR_KINDS}")));
    }

    #[test]
    fn each_kind_has_a_habitus_of_its_own_by_its_number() {
        let both = [("t:player", "p/shambler"), ("a:gore_horn", "p/gore_horn")];
        let parsed = actors(&both).expect("two kinds");
        let table = parsed.habitus_table();
        let speed = |kind| table.of(kind).map(|habitus| habitus.walk_speed);
        assert_eq!((speed(0), speed(1), speed(2)), (Some(2.0), Some(1.0), None), "numbered by key, not by place");
        assert_eq!((table.player_kind(), table.player().walk_speed), (1, 1.0), "the table knows the player's");
        assert_eq!(parsed.player_habitus().walk_speed, 1.0);
        let still = serde_json::json!({"model": "p/m", "habitus": habitus(0.0)});
        let still = serde_json::json!({"player": "t:player", "kinds": {"t:player": still}});
        let held = ActorsContent::parse(&still.to_string());
        assert!(
            held.is_err_and(|why| why.starts_with("actor kind t:player: walk_speed 0 ")),
            "held to a habitus's bounds"
        );
    }

    /// A kind that content cannot run is named by the key the author edits, not by its number.
    #[test]
    fn a_kind_the_tick_or_the_assets_cannot_hold_is_named_by_its_key() {
        let both = actors(&[("t:player", "p/shambler"), ("a:gore_horn", "q/gore_horn")]).expect("two kinds");
        assert_eq!(both.validate_against_tick(30), Ok(()));
        let slow = both.validate_against_tick(1);
        assert!(
            slow.is_err_and(|why| why.starts_with("actor kind a:gore_horn: an actor reaches ")),
            "keys sort a: first"
        );
        let assets = |asset_packs: &[&str]| AssetsContent {
            release: "v1".to_owned(),
            asset_packs: asset_packs.iter().map(|&name| name.to_owned()).collect(),
        };
        assert_eq!(both.validate_against_assets(&assets(&["p", "q"])), Ok(()));
        assert_eq!(
            both.validate_against_assets(&assets(&["q"])),
            Err("actor kind t:player: model p/shambler is in asset pack p, which the assets do not list".to_owned())
        );
    }
}
