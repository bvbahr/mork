//! Client-only doll presentation. Before authoritative posing reads selection, this must become
//! peer-shared and identity-covered (D-BRIC4XEFD4VCJ7SO); Local selection must never influence gameplay.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::Deserialize;

use super::{ActorsContent, Content, Local, MAX_ACTOR_KINDS, at_least, between, validate_entry_key, within};

/// `dolls.json`: for each actor kind drawn as a doll, the clips its roles play and how its layers are tuned.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct DollsContent {
    pub kinds: BTreeMap<String, DollContent>,
}

/// One doll kind's entry of `dolls.json`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct DollContent {
    pub clips: RoleMap,
    pub airborne: AirborneContent,
    pub lower_body: LowerBodyContent,
    pub pitch: PitchContent,
}

/// The most a cross-fade may take: past it a jump has landed before its pose has arrived.
pub const MAX_FADE_MS: u32 = 2000;
/// The most the lower body may turn from the facing, in degrees: past a quarter turn the legs would face away
/// from travel that the reverse already plays backwards (`table`, the doll's lower-body turn).
pub const MAX_LOWER_BODY_YAW_LIMIT_DEGREES: u32 = 90;
/// The fastest the lower body may turn, in degrees a second: a whole turn in a tenth of a second is a snap.
pub const MAX_LOWER_BODY_TURN_RATE_DEGREES_PER_SECOND: u32 = 3600;

/// How the doll leaves the ground and comes back: its ground pose fades over `fade_ms` to the rising or falling
/// role's clip, or to the idle where the role holds, and on landing fades back out of the landing role's.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct AirborneContent {
    pub fade_ms: u32,
}

/// How the legs follow travel that is not along the facing, a limited and rate-bounded turn as a mob's look is: the
/// lower body turns toward it, at most `yaw_limit_degrees` and at `turn_rate_degrees_per_second`, and
/// `counter_bone`, a child of the rig's root, turns back so the upper body keeps the facing. Travel behind the facing
/// plays the gait backwards. Asset resolution checks the bone and that its twist allows `yaw_limit_degrees`
/// (`doll::read_lower_body`).
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct LowerBodyContent {
    pub counter_bone: String,
    pub yaw_limit_degrees: u32,
    pub turn_rate_degrees_per_second: u32,
}

/// How the upper body bends to where the player looks, up and down apart: looking up goes mostly to the neck and
/// head, so a steep look up does not read as a backbend, while looking down keeps the spine's lean that shows the
/// player their legs. Each direction's shares make the whole of its pitch, so the head points along the look until a
/// joint reaches its limit. Asset resolution checks each bone is a joint that the limits hold (`doll::read_pitch`).
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PitchContent {
    pub up: PitchSharesContent,
    pub down: PitchSharesContent,
}

/// One direction's bend: each bone named takes `share_percent` of the pitch, and the shares make the whole of it.
/// Each bend is held to its bone's joint limits, so a steep pitch bends as far as the rig allows and no further.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PitchSharesContent {
    pub share_percent: BTreeMap<String, u32>,
}

/// What a direction's pitch shares add up to: all of the pitch.
pub const PITCH_SHARES_PERCENT: u32 = 100;

impl PitchContent {
    fn validate(&self) -> Result<(), String> {
        self.up.validate().map_err(|why| format!("up.{why}"))?;
        self.down.validate().map_err(|why| format!("down.{why}"))
    }
}

impl PitchSharesContent {
    fn validate(&self) -> Result<(), String> {
        at_least("share_percent", self.share_percent.len(), 1)?;
        for (bone, &share) in &self.share_percent {
            within(&format!("share_percent.{bone}"), share, PITCH_SHARES_PERCENT)?;
        }
        let total: u32 = self.share_percent.values().sum();
        if total != PITCH_SHARES_PERCENT {
            return Err(format!("share_percent adds up to {total}, not {PITCH_SHARES_PERCENT}"));
        }
        Ok(())
    }
}

impl DollContent {
    fn validate(&self) -> Result<(), String> {
        self.clips.validate().map_err(|why| format!("clips.{why}"))?;
        within("airborne.fade_ms", self.airborne.fade_ms, MAX_FADE_MS)?;
        within("lower_body.yaw_limit_degrees", self.lower_body.yaw_limit_degrees, MAX_LOWER_BODY_YAW_LIMIT_DEGREES)?;
        within(
            "lower_body.turn_rate_degrees_per_second",
            self.lower_body.turn_rate_degrees_per_second,
            MAX_LOWER_BODY_TURN_RATE_DEGREES_PER_SECOND,
        )?;
        self.pitch.validate().map_err(|why| format!("pitch.{why}"))
    }
}

impl Content for DollsContent {
    const FILE: &'static str = "dolls.json";
    type Scope = Local;

    fn validate(&self) -> Result<(), String> {
        between("kinds", self.kinds.len(), 0, MAX_ACTOR_KINDS)?;
        for (key, doll) in &self.kinds {
            validate_entry_key("doll kind", key)?;
            doll.validate().map_err(|why| format!("doll kind {key}: {why}"))?;
        }
        Ok(())
    }
}

impl DollsContent {
    /// Fails with the reason when a named kind is none of `actors`'. Doll coverage and non-doll
    /// entries need the manifest, so `Manifest::kind_files` validates them when resolving the assets.
    pub fn validate_against_actors(&self, actors: &ActorsContent) -> Result<(), String> {
        for key in self.kinds.keys() {
            if !actors.kinds.contains_key(key) {
                return Err(format!("{}: unknown actor kind {key}", Self::FILE));
            }
        }
        Ok(())
    }
}

/// A named clip of a motions file, written `motions/clip`. It is an asset id, not a file path.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(try_from = "String")]
pub struct ClipName {
    pub motions: String,
    pub clip: String,
}

impl fmt::Display for ClipName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.motions, self.clip)
    }
}

impl TryFrom<&str> for ClipName {
    type Error = String;

    fn try_from(name: &str) -> Result<Self, String> {
        match name.split_once('/') {
            Some((motions, clip)) if !motions.is_empty() && !clip.is_empty() && !clip.contains('/') => {
                Ok(Self { motions: motions.to_owned(), clip: clip.to_owned() })
            }
            _ => Err(format!("clip {name:?} is not motions/clip")),
        }
    }
}

impl TryFrom<String> for ClipName {
    type Error = String;

    fn try_from(name: String) -> Result<Self, String> {
        Self::try_from(name.as_str())
    }
}

/// Explicitly play a clip, or hold: the gait phase holds and the pose fades to the idle; a missing airborne clip is
/// not a fallback.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(try_from = "String")]
pub enum Airborne {
    Clip(ClipName),
    Hold,
}

impl TryFrom<&str> for Airborne {
    type Error = String;

    fn try_from(name: &str) -> Result<Self, String> {
        if name == "hold" {
            Ok(Self::Hold)
        } else {
            ClipName::try_from(name).map(Self::Clip).map_err(|why| format!("{why}, nor hold"))
        }
    }
}

impl TryFrom<String> for Airborne {
    type Error = String;

    fn try_from(name: String) -> Result<Self, String> {
        Self::try_from(name.as_str())
    }
}

/// The core owns these supported roles; content selects their clips. Asset resolution validates
/// rig/kind/metadata, strictly increasing gait speeds of one cycle each and airborne clips that play once. Unique
/// resolved names bound selection by the available asset clips, without an arbitrary extra gait-count limit.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct RoleMap {
    pub idle: ClipName,
    pub gaits: Vec<ClipName>,
    pub rising: Airborne,
    pub falling: Airborne,
    pub landing: Airborne,
    pub breaking: ClipName,
    pub placing: ClipName,
}

impl RoleMap {
    pub fn validate(&self) -> Result<(), String> {
        at_least("gaits", self.gaits.len(), 1)?;
        let mut names = BTreeSet::new();
        for gait in &self.gaits {
            if !names.insert(gait) {
                return Err(format!("gaits names {gait} twice"));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn dolls() -> serde_json::Value {
        json!({"kinds": {"test:player": {"clips": {
            "idle": "motion/idle", "gaits": ["motion/walk", "motion/run"],
            "rising": "hold", "falling": "hold", "landing": "hold",
            "breaking": "motion/strike", "placing": "motion/strike"
        },
        "airborne": {"fade_ms": 150},
        "lower_body": {"counter_bone": "spine", "yaw_limit_degrees": 60, "turn_rate_degrees_per_second": 360},
        "pitch": {
            "up": {"share_percent": {"spine": 20, "neck": 40, "head": 40}},
            "down": {"share_percent": {"spine": 30, "neck": 30, "head": 40}}
        }
        }}})
    }

    #[test]
    fn every_role_is_explicit_and_unknown_fields_are_errors() {
        let value = dolls();
        assert!(DollsContent::parse(&value.to_string()).is_ok());
        for role in ["idle", "gaits", "rising", "falling", "landing", "breaking", "placing"] {
            let mut missing = value.clone();
            missing["kinds"]["test:player"]["clips"].as_object_mut().expect("roles").remove(role);
            let error = DollsContent::parse(&missing.to_string()).expect_err("missing role");
            assert!(error.contains(role), "{error}");
        }
        for key in ["gait", "future_role"] {
            let mut unknown = value.clone();
            unknown["kinds"]["test:player"]["clips"][key] = json!("motion/walk");
            assert!(DollsContent::parse(&unknown.to_string()).expect_err("unknown role").contains(key));
        }
        let mut unknown = value;
        unknown["kinds"]["test:player"]["future_field"] = json!(1);
        assert!(DollsContent::parse(&unknown.to_string()).is_err());
    }

    #[test]
    fn a_doll_plays_some_gaits_each_once() {
        let with_gaits = |gaits: serde_json::Value| {
            let mut value = dolls();
            value["kinds"]["test:player"]["clips"]["gaits"] = gaits;
            DollsContent::parse(&value.to_string()).map(|_| ())
        };
        assert!(with_gaits(json!(["motion/walk"])).is_ok(), "one gait is enough");
        assert_eq!(with_gaits(json!([])), Err("doll kind test:player: clips.gaits 0 is outside 1..".to_owned()));
        assert_eq!(
            with_gaits(json!(["motion/walk", "motion/walk"])),
            Err("doll kind test:player: clips.gaits names motion/walk twice".to_owned())
        );
    }

    #[test]
    fn the_doll_kinds_are_counted_to_the_actor_kinds() {
        let counted = |count: usize| {
            let doll = dolls()["kinds"]["test:player"].clone();
            let kinds: serde_json::Map<_, _> = (0..count).map(|n| (format!("test:k{n}"), doll.clone())).collect();
            DollsContent::parse(&json!({"kinds": kinds}).to_string()).map(|_| ())
        };
        assert!(counted(0).is_ok(), "no actor kind need be drawn as a doll");
        assert!(counted(MAX_ACTOR_KINDS).is_ok(), "every actor kind may be drawn as a doll");
        let past = MAX_ACTOR_KINDS + 1;
        assert_eq!(counted(past), Err(format!("kinds {past} is outside 0..={MAX_ACTOR_KINDS}")));
    }

    #[test]
    fn locomotion_tuning_is_held_to_what_the_layers_can_play() {
        for (field, key, bad) in [
            ("airborne", "fade_ms", 0),
            ("airborne", "fade_ms", MAX_FADE_MS + 1),
            ("lower_body", "yaw_limit_degrees", 0),
            ("lower_body", "yaw_limit_degrees", MAX_LOWER_BODY_YAW_LIMIT_DEGREES + 1),
            ("lower_body", "turn_rate_degrees_per_second", 0),
            ("lower_body", "turn_rate_degrees_per_second", MAX_LOWER_BODY_TURN_RATE_DEGREES_PER_SECOND + 1),
        ] {
            let mut value = dolls();
            value["kinds"]["test:player"][field][key] = json!(bad);
            let error = DollsContent::parse(&value.to_string()).expect_err("out of bounds");
            assert!(error.contains(key), "{error}");
        }
    }

    #[test]
    fn each_direction_s_pitch_shares_are_each_some_and_make_the_whole() {
        for direction in ["up", "down"] {
            for (shares, key) in [
                (json!({}), "share_percent 0 is outside 1.."),
                (json!({"spine": 0, "neck": 60, "head": 40}), "share_percent.spine"),
                (json!({"spine": 101}), "share_percent.spine"),
                (json!({"spine": 30, "neck": 30, "head": 30}), "adds up to 90"),
                (json!({"spine": 30, "neck": 30, "head": 50}), "adds up to 110"),
            ] {
                let mut value = dolls();
                value["kinds"]["test:player"]["pitch"][direction]["share_percent"] = shares;
                let error = DollsContent::parse(&value.to_string()).expect_err("not shares of the whole");
                assert!(error.contains(&format!("pitch.{direction}.")) && error.contains(key), "{error}");
            }
            let shared = |shares: serde_json::Value| {
                let mut value = dolls();
                value["kinds"]["test:player"]["pitch"][direction]["share_percent"] = shares;
                DollsContent::parse(&value.to_string()).map(|_| ())
            };
            let refused = |why: &str| Err(format!("doll kind test:player: pitch.{direction}.{why}"));
            assert_eq!(shared(json!({})), refused("share_percent 0 is outside 1.."));
            // The total bounds the bones: each takes at least 1 of the 100, so a 101st takes more than the whole.
            let many: serde_json::Map<_, _> = (0..=PITCH_SHARES_PERCENT).map(|n| (format!("b{n}"), json!(1))).collect();
            assert_eq!(
                shared(json!(many)),
                refused(&format!("share_percent adds up to {}, not 100", PITCH_SHARES_PERCENT + 1))
            );
            let mut value = dolls();
            value["kinds"]["test:player"]["pitch"][direction]["share_percent"] = json!({"head": 100});
            assert!(DollsContent::parse(&value.to_string()).is_ok());
            value["kinds"]["test:player"]["pitch"].as_object_mut().expect("a pitch").remove(direction);
            assert!(DollsContent::parse(&value.to_string()).expect_err("no direction").contains(direction));
        }
        let mut value = dolls();
        value["kinds"]["test:player"]["pitch"]["share_percent"] = json!({"head": 100});
        assert!(DollsContent::parse(&value.to_string()).expect_err("the old key").contains("share_percent"));
        value["kinds"]["test:player"].as_object_mut().expect("a doll entry").remove("pitch");
        assert!(DollsContent::parse(&value.to_string()).expect_err("no pitch").contains("pitch"));
    }

    #[test]
    fn selections_are_named_nonempty_and_unique() {
        for selection in [json!([]), json!(["motion/walk", "motion/walk"]), json!(["walk"])] {
            let mut value = dolls();
            value["kinds"]["test:player"]["clips"]["gaits"] = selection;
            assert!(DollsContent::parse(&value.to_string()).is_err());
        }
        for bad in ["", "fallback", "motion/", "/clip", "motion/clip/extra"] {
            let mut value = dolls();
            value["kinds"]["test:player"]["clips"]["rising"] = json!(bad);
            assert!(DollsContent::parse(&value.to_string()).is_err(), "{bad}");
        }
        let mut value = dolls();
        let entry = value["kinds"]["test:player"].take();
        value["kinds"] = json!({"player": entry});
        assert!(DollsContent::parse(&value.to_string()).is_err());
    }
}
