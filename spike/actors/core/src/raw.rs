//! The built body and clips files of skelly-assets, as they are written: only the fields the composer reads, in
//! skelly-assets' own names. Everything else (voxel lists, regions, boxes, other clip sets) is skipped by the
//! parser. Content is loaded as data; nothing here is logic.

use std::collections::BTreeMap;
use std::fmt;

use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer};

use crate::math::Vec3;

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

/// The clips of one locomotion set. Pose clips beyond the walk (named by the producer) are kept by name.
#[derive(Debug, Deserialize)]
pub struct ClipSet {
    pub idle: Idle,
    pub walk: PoseClip,
    pub attack: OverlayClip,
    pub flinch: OverlayClip,
    #[serde(flatten)]
    pub other: BTreeMap<String, serde_json::Value>,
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
