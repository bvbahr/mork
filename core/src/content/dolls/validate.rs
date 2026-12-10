use std::collections::BTreeSet;
use std::fmt;

use super::{
    Airborne, ClipName, DollContent, DollsContent, FirstPersonContent, MAX_AIM_UP_LIMIT_DEGREES, MAX_FADE_MS,
    MAX_LOWER_BODY_TURN_RATE_DEGREES_PER_SECOND, MAX_LOWER_BODY_YAW_LIMIT_DEGREES, PITCH_SHARES_PERCENT, PitchContent,
    PitchSharesContent, RoleMap, RoleMapFields,
};
use crate::content::{
    ActorsContent, Content, MORK_MAX_ACTOR_KINDS, SharedFile, at_least, between, validate_entry_key, within,
};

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
    /// Its role map validated itself as it was made (`RoleMap`).
    fn validate(&self) -> Result<(), String> {
        within("airborne.fade_ms", self.airborne.fade_ms, MAX_FADE_MS)?;
        within("lower_body.yaw_limit_degrees", self.lower_body.yaw_limit_degrees, MAX_LOWER_BODY_YAW_LIMIT_DEGREES)?;
        within(
            "lower_body.turn_rate_degrees_per_second",
            self.lower_body.turn_rate_degrees_per_second,
            MAX_LOWER_BODY_TURN_RATE_DEGREES_PER_SECOND,
        )?;
        self.pitch.validate().map_err(|why| format!("pitch.{why}"))?;
        within("action.fade_ms", self.action.fade_ms, MAX_FADE_MS)?;
        between("action.aim.up_limit_degrees", self.action.aim.up_limit_degrees, 0, MAX_AIM_UP_LIMIT_DEGREES)?;
        self.first_person.validate().map_err(|why| format!("first_person.{why}"))
    }
}

impl FirstPersonContent {
    /// The eye's bone must be among the hides, which asset resolution checks, so there is always one.
    fn validate(&self) -> Result<(), String> {
        at_least("hides", self.hides.len(), 1)?;
        let mut named = BTreeSet::new();
        match self.hides.iter().find(|bone| !named.insert(*bone)) {
            Some(bone) => Err(format!("hides names {bone} twice")),
            None => Ok(()),
        }
    }
}

impl Content for DollsContent {
    const FILE: &'static str = "dolls.json";
    type Kind = SharedFile;

    fn validate(&self) -> Result<(), String> {
        between("kinds", self.kinds.len(), 0, MORK_MAX_ACTOR_KINDS)?;
        for (key, doll) in &self.kinds {
            validate_entry_key("doll kind", key)?;
            doll.validate().map_err(|why| format!("doll kind {key}: {why}"))?;
        }
        Ok(())
    }
}

impl DollsContent {
    /// Fails with the reason when a named kind is none of `actors`'. Which kinds must have an entry, and which must
    /// not, is the release manifest's to say (`Manifest::kinds`).
    pub fn validate_against_actors(&self, actors: &ActorsContent) -> Result<(), String> {
        match self.kinds.keys().find(|key| !actors.kinds.contains_key(*key)) {
            Some(key) => Err(format!("unknown actor kind {key}")),
            None => Ok(()),
        }
    }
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

/// A role map plays some gaits, each once.
impl TryFrom<RoleMapFields> for RoleMap {
    type Error = String;

    fn try_from(fields: RoleMapFields) -> Result<Self, String> {
        at_least("gaits", fields.gaits.len(), 1)?;
        let mut names = BTreeSet::new();
        if let Some(gait) = fields.gaits.iter().find(|gait| !names.insert(*gait)) {
            return Err(format!("gaits names {gait} twice"));
        }
        Ok(Self(fields))
    }
}
