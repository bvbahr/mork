//! The built body and clips files of skelly-assets, and a doll's rig, motions and things index, as they are
//! written: only the fields the composer reads, in skelly-assets' own names. Everything else (voxel lists, regions,
//! boxes, other clip sets) is skipped by the parser. Content is loaded as data; nothing here is logic.

use std::collections::BTreeMap;
use std::fmt;

use serde::de::{Error as _, MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::value::RawValue;

use super::math::{Quat, Vec3};

/// A JSON object kept in file order, which a plain map would lose. The ground fit sums over the extents in
/// that order, and floating-point sums depend on it.
#[derive(Debug)]
pub struct Ordered<V>(pub Vec<(String, V)>);

impl<'de, V: Deserialize<'de>> Deserialize<'de> for Ordered<V> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct InOrder<V>(std::marker::PhantomData<V>);
        impl<'de, V: Deserialize<'de>> Visitor<'de> for InOrder<V> {
            type Value = Ordered<V>;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("an object")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut entries = Vec::new();
                while let Some(entry) = map.next_entry()? {
                    entries.push(entry);
                }
                Ok(Ordered(entries))
            }
        }
        deserializer.deserialize_map(InOrder(std::marker::PhantomData))
    }
}

#[derive(Debug, Deserialize)]
pub struct Body {
    pub bones: Vec<Bone>,
    pub extents: Ordered<Extent>,
    #[serde(rename = "lookAt")]
    pub look_at: Option<LookAt>,
}

#[derive(Debug, Deserialize)]
pub struct Bone {
    pub id: String,
    pub parent: Option<String>,
    pub head: Vec3,
    pub frame: Option<JointFrame>,
    pub limits: Option<Limits>,
}

#[derive(Debug, Deserialize)]
pub struct JointFrame {
    pub x: Vec3,
    pub y: Vec3,
    pub z: Vec3,
}

#[derive(Debug, Deserialize)]
pub struct Limits {
    pub flex: [f64; 2],
    pub twist: [f64; 2],
    pub abduct: [f64; 2],
}

#[derive(Debug, Deserialize)]
pub struct Extent {
    pub min: Vec3,
    pub max: Vec3,
}

#[derive(Debug, Deserialize)]
pub struct LookAt {
    #[serde(rename = "headBone")]
    pub head_bone: Option<String>,
    pub head: Option<LookLimit>,
    #[serde(rename = "turnRateDegPerRealSecond")]
    pub turn_rate: Option<f64>,
}

#[derive(Debug, Deserialize)]
pub struct LookLimit {
    #[serde(rename = "yawDeg")]
    pub yaw: f64,
}

#[derive(Debug, Deserialize)]
pub struct Clips {
    pub standing: Option<ClipSet>,
}

/// The clips of one locomotion set: its idle, and every other node in file order. A node is a clip, or a group of
/// choices filed under one key (`move/trudge`); which clip plays a role is the figure's to decide.
#[derive(Debug)]
pub struct ClipSet {
    pub idle: Idle,
    pub nodes: Vec<(String, ClipNode)>,
}

/// A clip, kept as its text until the figure knows what kind it reads it as, or a group of nodes in file order. An
/// idle's motion is a clip of no kind.
#[derive(Debug)]
pub enum ClipNode {
    Clip { kind: Option<String>, text: Box<RawValue> },
    Group(Vec<(String, ClipNode)>),
}

/// What tells a clip from a group, as skelly-assets' isClipNode (site/clipFrames.mjs) tells them: a clip names its
/// kind, or is an idle's motion.
#[derive(Deserialize)]
struct Marks {
    kind: Option<serde_json::Value>,
    motion: Option<serde_json::Value>,
}

impl ClipNode {
    /// The node `text` holds; None for a value that is neither a clip nor a group.
    fn parse(text: Box<RawValue>) -> Result<Option<Self>, serde_json::Error> {
        if !text.get().trim_start().starts_with('{') {
            return Ok(None);
        }
        let marks = serde_json::from_str::<Marks>(text.get())?;
        let kind = marks.kind.as_ref().and_then(serde_json::Value::as_str).map(String::from);
        if kind.is_some() || marks.motion.as_ref().is_some_and(serde_json::Value::is_array) {
            return Ok(Some(ClipNode::Clip { kind, text }));
        }
        Ok(Some(ClipNode::Group(nodes(serde_json::from_str(text.get())?)?)))
    }
}

fn nodes(entries: Ordered<Box<RawValue>>) -> Result<Vec<(String, ClipNode)>, serde_json::Error> {
    let mut nodes = Vec::new();
    for (key, text) in entries.0 {
        if let Some(node) = ClipNode::parse(text)? {
            nodes.push((key, node));
        }
    }
    Ok(nodes)
}

impl<'de> Deserialize<'de> for ClipSet {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut entries = Ordered::<Box<RawValue>>::deserialize(deserializer)?;
        let Some(at) = entries.0.iter().position(|(key, _)| key == "idle") else {
            return Err(D::Error::missing_field("idle"));
        };
        let (_, idle) = entries.0.remove(at);
        let idle = serde_json::from_str(idle.get()).map_err(D::Error::custom)?;
        Ok(ClipSet { idle, nodes: nodes(entries).map_err(D::Error::custom)? })
    }
}

#[derive(Debug, Deserialize)]
pub struct Idle {
    pub slack: Stance,
    pub aggravated: Stance,
}

#[derive(Debug, Deserialize)]
pub struct Stance {
    pub base: PoseFrame,
    pub motion: Vec<Oscillator>,
}

#[derive(Debug, Deserialize)]
pub struct Oscillator {
    #[serde(rename = "periodSimSeconds")]
    pub period: f64,
    #[serde(rename = "amplitudeDeg")]
    pub amplitude: f64,
    pub salt: f64,
    pub bones: Vec<OscillatorBone>,
}

#[derive(Debug, Deserialize)]
pub struct OscillatorBone {
    pub bone: String,
    pub axis: String,
    pub scale: f64,
}

#[derive(Debug, Deserialize)]
pub struct PoseFrame {
    pub root: Vec3,
    pub rotations: BTreeMap<String, [f64; 4]>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum Easing {
    One(String),
    Each(Vec<String>),
}

#[derive(Debug, Deserialize)]
pub struct PoseClip {
    #[serde(default, rename = "loop")]
    pub looping: bool,
    pub cursor: Option<String>,
    pub frames: Vec<PoseFrame>,
    #[serde(rename = "keyPhases")]
    pub key_phases: Option<Vec<f64>>,
    pub easing: Option<Easing>,
    #[serde(rename = "durationSimSeconds")]
    pub duration_sim: Option<f64>,
    #[serde(rename = "durationRealSeconds")]
    pub duration_real: Option<f64>,
    pub cycles: Option<f64>,
    #[serde(rename = "idleBlendSpeed")]
    pub idle_blend_speed: Option<f64>,
    #[serde(rename = "strideMetres")]
    pub stride_metres: Option<f64>,
    /// The pace a doll's gait was drawn for.
    #[serde(rename = "speedMetresPerSecond")]
    pub speed_metres_per_second: Option<f64>,
}

#[derive(Debug, Deserialize)]
pub struct OverlayClip {
    #[serde(rename = "durationSimSeconds")]
    pub duration: f64,
    #[serde(rename = "hitAtSimSeconds")]
    pub hit_at: Option<f64>,
    #[serde(rename = "sideScalesZ")]
    pub side_scales_z: bool,
    #[serde(rename = "walkBlendBones")]
    pub walk_blend_bones: Vec<String>,
    pub frames: Vec<OverlayFrame>,
}

#[derive(Debug, Deserialize)]
pub struct OverlayFrame {
    pub angles: BTreeMap<String, Vec3>,
    #[serde(rename = "walkBlendWeight")]
    pub walk_blend_weight: f64,
    #[serde(rename = "dropMetres")]
    pub drop_metres: f64,
}

/// A doll's rig file (`motions/doll.rig.json`): its bones, parents first, in the frame of the doll's model.
#[derive(Debug, Deserialize)]
pub struct DollRig {
    pub id: String,
    pub revision: u32,
    pub bones: Vec<DollBone>,
    /// Where each part model stands at rest, by the index a bind's `site` names.
    pub doll: Vec<DollSite>,
}

#[derive(Debug, Deserialize)]
pub struct DollBone {
    pub id: String,
    pub parent: Option<String>,
    pub head: Vec3,
    pub frame: JointFrame,
    pub limits: Limits,
    /// Whether the joint twists last, as a forearm turns the hand (skelly-assets' site/kinematics.mjs).
    #[serde(default)]
    pub pronates: bool,
    pub bind: Bind,
}

/// The part a bone moves: which model and which of its part nodes, the copy's site, and where it rests.
#[derive(Debug, Deserialize)]
pub struct Bind {
    pub model: String,
    pub part: String,
    pub site: usize,
    pub mirror: bool,
    pub rest: Seat,
    pub turn: Option<Quat>,
    #[serde(rename = "box")]
    pub bounds: Bounds,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Seat {
    pub translation: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Bounds {
    pub min: Vec3,
    pub max: Vec3,
}

#[derive(Debug, Deserialize)]
pub struct DollSite {
    pub model: String,
    pub at: Vec3,
    #[serde(default)]
    pub mirror: bool,
    pub turn: Option<Quat>,
}

/// A motions file: the rig its clips pose, and its clips by name, each kept as its text until a role names it.
#[derive(Debug, Deserialize)]
pub struct Motions {
    pub rig: RigRef,
    pub clips: BTreeMap<String, Box<RawValue>>,
}

/// The kind a motions file's clip names: `pose` for one read as a `PoseClip`; none for an idle.
#[derive(Debug, Deserialize)]
pub struct ClipKind {
    pub kind: Option<String>,
}

/// The rig a motions file's clips pose, by the rig file's id and revision.
#[derive(Debug, Deserialize)]
pub struct RigRef {
    pub id: String,
    pub revision: u32,
}

/// An entry of a pack's things index: a model's anchors, by the model's id.
#[derive(Debug, Deserialize)]
pub struct Thing {
    pub id: String,
    #[serde(default)]
    pub anchors: BTreeMap<String, Vec3>,
}
