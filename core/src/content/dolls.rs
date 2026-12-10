use std::collections::BTreeMap;
use std::ops::Deref;

use serde::Deserialize;

use super::Identified;
use crate::identity::IdentityHasher;

mod validate;

/// `dolls.json`: for each actor kind drawn as a doll, the clips its roles play and how its layers are tuned.
/// Peer-shared tuning (D-BRIC4XEFD4VCJ7SO): a server's kinds come with their dolls' entries, and how a doll is
/// posed is no input to what a world stores or generates, so nothing here is structural.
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
    pub action: ActionContent,
    pub first_person: FirstPersonContent,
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

/// How a build plays over the walk: the breaking or placing clip poses `bone` and every bone below it, faded in and
/// out over `fade_ms` at each end of the clip, so the legs keep walking under a strike. The bone named for the role in
/// `aim` is the striking shoulder: it takes the pitch its parents' shares leave, so the strike follows the look, up to
/// `aim.up_limit_degrees` above level, past which a steeper look aims the strike no higher. Asset
/// resolution checks the bones are the rig's, each aim within the layer, and that the clips are long enough for both
/// fades (`doll::read_action`).
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ActionContent {
    pub bone: String,
    pub fade_ms: u32,
    pub aim: ActionAimContent,
}

/// How the player's own doll is drawn seen from its eyes: the bones in `hides` collapse to their joints, so no part
/// of what they carry is drawn around the eye. Asset resolution checks each is a bone of the rig, that the eye's bone
/// is among them, and that every bone below one of them is too (`doll::read_first_person`).
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct FirstPersonContent {
    pub hides: Vec<String>,
}

/// The striking shoulder of each build's clip, and the steepest look up, in degrees, that the strike follows: seen from
/// the eyes, an arm aimed steeply up swings across the eye, nearer it than the near plane (`core/tests/first_person.rs`).
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ActionAimContent {
    pub breaking: String,
    pub placing: String,
    pub up_limit_degrees: u32,
}

/// The most a strike's aim may be held to above level, in degrees: a quarter turn, the steepest a look goes, so a limit
/// of it holds nothing.
pub const MAX_AIM_UP_LIMIT_DEGREES: u32 = 90;

/// One direction's bend: each bone named takes `share_percent` of the pitch, and the shares make the whole of it.
/// Each bend is held to its bone's joint limits, so a steep pitch bends as far as the rig allows and no further.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PitchSharesContent {
    pub share_percent: BTreeMap<String, u32>,
}

/// What a direction's pitch shares add up to: all of the pitch.
pub const PITCH_SHARES_PERCENT: u32 = 100;

/// A named clip of a motions file, written `motions/clip`. It is an asset id, not a file path.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(try_from = "String")]
pub struct ClipName {
    pub motions: String,
    pub clip: String,
}

/// Explicitly play a clip, or hold: the gait phase holds and the pose fades to the idle; a missing airborne clip is
/// not a fallback.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(try_from = "String")]
pub enum Airborne {
    Clip(ClipName),
    Hold,
}

/// The clips a doll's roles play, validated as it is made (`TryFrom<RoleMapFields>`), so no role map that fails
/// validation exists: its fields are read through `RoleMapFields` and never written.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(try_from = "RoleMapFields")]
pub struct RoleMap(RoleMapFields);

/// A role map's fields before validation. The core owns these supported roles; content selects their clips. Asset
/// resolution validates rig/kind/metadata, strictly increasing gait speeds of one cycle each and airborne clips that
/// play once. Unique resolved names bound selection by the available asset clips, without an arbitrary extra
/// gait-count limit.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct RoleMapFields {
    pub idle: ClipName,
    pub gaits: Vec<ClipName>,
    pub rising: Airborne,
    pub falling: Airborne,
    pub landing: Airborne,
    pub breaking: ClipName,
    pub placing: ClipName,
}

impl Deref for RoleMap {
    type Target = RoleMapFields;

    fn deref(&self) -> &RoleMapFields {
        &self.0
    }
}

impl ClipName {
    fn feed(&self, into: &mut IdentityHasher) {
        let Self { motions, clip } = self;
        into.text(motions);
        into.text(clip);
    }
}

impl Airborne {
    fn feed(&self, into: &mut IdentityHasher) {
        match self {
            Self::Hold => into.u32(0),
            Self::Clip(name) => {
                into.u32(1);
                name.feed(into);
            }
        }
    }
}

impl Identified for DollsContent {
    fn feed_tunable(&self, into: &mut IdentityHasher) {
        let Self { kinds } = self;
        into.texts(kinds.keys().map(String::as_str));
        for doll in kinds.values() {
            let DollContent { clips, airborne: AirborneContent { fade_ms }, lower_body, pitch, action, first_person } =
                doll;
            let RoleMapFields { idle, gaits, rising, falling, landing, breaking, placing } = &**clips;
            idle.feed(into);
            into.u32(u32::try_from(gaits.len()).expect("a content list is short"));
            for gait in gaits {
                gait.feed(into);
            }
            for airborne in [rising, falling, landing] {
                airborne.feed(into);
            }
            breaking.feed(into);
            placing.feed(into);
            into.u32(*fade_ms);
            let LowerBodyContent { counter_bone, yaw_limit_degrees, turn_rate_degrees_per_second } = lower_body;
            into.text(counter_bone);
            into.u32(*yaw_limit_degrees);
            into.u32(*turn_rate_degrees_per_second);
            let PitchContent { up, down } = pitch;
            for PitchSharesContent { share_percent } in [up, down] {
                into.texts(share_percent.keys().map(String::as_str));
                for share in share_percent.values() {
                    into.u32(*share);
                }
            }
            let ActionContent { bone, fade_ms, aim: ActionAimContent { breaking, placing, up_limit_degrees } } = action;
            into.text(bone);
            into.u32(*fade_ms);
            into.text(breaking);
            into.text(placing);
            into.u32(*up_limit_degrees);
            let FirstPersonContent { hides } = first_person;
            into.texts(hides.iter().map(String::as_str));
        }
    }
}

#[cfg(test)]
mod tests;
