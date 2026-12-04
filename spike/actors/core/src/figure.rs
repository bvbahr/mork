//! A humanoid figure ready to compose: the built body and clips files resolved once, at load, into dense arrays
//! indexed by bone, so that composing a frame looks up no names and allocates nothing.

use std::collections::BTreeMap;
use std::fmt;

use crate::math::{IDENTITY, IDENTITY_Q, Mat3, Quat, Vec3, quat_to_mat};
use crate::raw;

#[derive(Debug)]
pub struct LoadError(pub String);

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for LoadError {}

fn fail<T>(message: impl Into<String>) -> Result<T, LoadError> {
    Err(LoadError(message.into()))
}

/// A bone's joint, for a bone that states both its frame and its limits.
pub struct Joint {
    /// The frame's axes as columns.
    pub frame: Mat3,
    pub flex: [f64; 2],
    pub twist: [f64; 2],
    pub abduct: [f64; 2],
}

pub struct Bone {
    pub parent: Option<usize>,
    pub head: Vec3,
    pub joint: Option<Joint>,
}

pub struct Extent {
    pub bone: usize,
    pub min: Vec3,
    pub max: Vec3,
}

/// How far and how fast the head turns to look; a body that states no limit does not look around.
#[derive(Clone, Copy, Debug, Default)]
pub struct Look {
    /// Radians either side of straight ahead.
    pub yaw_limit: f64,
    /// Radians per second.
    pub turn_rate: f64,
}

pub struct Body {
    pub names: Vec<String>,
    /// Parents first.
    pub bones: Vec<Bone>,
    /// In file order: the ground fit's sum depends on it.
    pub extents: Vec<Extent>,
    pub head: usize,
    pub look: Look,
}

impl Body {
    pub fn bone_index(&self, id: &str) -> Option<usize> {
        self.names.iter().position(|name| name == id)
    }

    fn index_of(&self, id: &str, what: &str) -> Result<usize, LoadError> {
        self.bone_index(id).map_or_else(|| fail(format!("{what} names unknown bone {id}")), Ok)
    }
}

/// A pose: a root translation and one rotation per bone, about the bone's head, in rest-world axes.
#[derive(Clone)]
pub struct Pose {
    pub root: Vec3,
    pub rot: Vec<Mat3>,
}

impl Pose {
    pub fn new(bones: usize) -> Self {
        Self { root: [0.0; 3], rot: vec![IDENTITY; bones] }
    }

    pub fn copy_from(&mut self, other: &Pose) {
        self.root = other.root;
        self.rot.copy_from_slice(&other.rot);
    }
}

/// A stored pose frame, as quaternions to blend and as matrices to use.
pub struct Frame {
    pub root: Vec3,
    pub quat: Vec<Quat>,
    pub mat: Vec<Mat3>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Easing {
    Linear,
    MinimumJerk,
    EaseIn,
    EaseOut,
}

pub struct PoseClip {
    pub looping: bool,
    pub frames: Vec<Frame>,
    /// Where each frame stands in the span, rising from 0.
    pub phases: Vec<f64>,
    /// How the move from each frame is eased.
    pub easing: Vec<Easing>,
    /// Seconds a finite clip runs over; unused by a loop.
    pub span: f64,
    pub cycles: Option<f64>,
    pub idle_blend_speed: Option<f64>,
    /// Metres walked over one span of a walk clip.
    pub stride_metres: Option<f64>,
}

pub struct Oscillator {
    pub period: f64,
    pub amplitude: f64,
    pub salt: f64,
    /// Bone, axis (0 x, 1 y, 2 z) and scale, in the file's order: the products do not commute.
    pub bones: Vec<(usize, u8, f64)>,
}

pub struct Stance {
    pub base: Pose,
    pub motion: Vec<Oscillator>,
}

pub struct OverlayFrame {
    pub present: Vec<bool>,
    pub angles: Vec<Vec3>,
    pub walk_blend_weight: f64,
    pub drop_metres: f64,
}

pub struct OverlayClip {
    pub duration: f64,
    pub hit_at: Option<f64>,
    pub side_scales_z: bool,
    pub walk_blend: Vec<bool>,
    pub frames: Vec<OverlayFrame>,
}

pub struct Humanoid {
    pub body: Body,
    pub slack: Stance,
    pub aggravated: Stance,
    pub walk: PoseClip,
    /// Every pose clip of the standing set, the walk's too, by its path: its keys joined by `/`.
    pub poses: BTreeMap<String, PoseClip>,
    pub attack: OverlayClip,
    pub flinch: OverlayClip,
    /// The path of the clip each role plays.
    pub roles: RolePaths,
}

/// The paths of the clips a figure's roles play in its standing set, its keys joined by `/`.
#[derive(Debug, PartialEq, Eq)]
pub struct RolePaths {
    pub walk: String,
    pub attack: String,
    pub flinch: String,
}

// The keys a role's clip is filed under in a stance's set, in the order they are looked for. Under a key is the clip,
// or a group of choices whose first clip in file order plays, as skelly-assets' viewer picks them: since skelly-assets
// 0.16.0 a walk may be one of the `move` group's choices, and an attack or a flinch one of its group's.
const WALK_KEYS: &[&str] = &["walk", "move"];
const ATTACK_KEYS: &[&str] = &["attack"];
const FLINCH_KEYS: &[&str] = &["flinch"];

impl Humanoid {
    /// Parses a built body file and the clips file beside it.
    pub fn from_json(body: &str, clips: &str) -> Result<Self, LoadError> {
        let body: raw::Body = serde_json::from_str(body).map_err(|e| LoadError(format!("body: {e}")))?;
        let clips: raw::Clips = serde_json::from_str(clips).map_err(|e| LoadError(format!("clips: {e}")))?;
        let Some(set) = clips.standing else { return fail("a humanoid needs standing clips") };
        let body = resolve_body(&body)?;
        let mut clips = Vec::new();
        clip_entries(&set.nodes, "", &mut clips);
        let mut poses = BTreeMap::new();
        for (path, kind, text) in &clips {
            if *kind == Some("pose") {
                poses.insert(path.clone(), resolve_pose_clip(&body, &parse_clip(path, text)?, path)?);
            }
        }
        let (walk_path, _, walk) = role_clip(&clips, WALK_KEYS)?;
        let (attack_path, _, attack) = role_clip(&clips, ATTACK_KEYS)?;
        let (flinch_path, _, flinch) = role_clip(&clips, FLINCH_KEYS)?;
        Ok(Self {
            slack: resolve_stance(&body, &set.idle.slack)?,
            aggravated: resolve_stance(&body, &set.idle.aggravated)?,
            walk: resolve_pose_clip(&body, &parse_clip(walk_path, walk)?, walk_path)?,
            poses,
            attack: resolve_overlay(&body, &parse_clip(attack_path, attack)?, attack_path)?,
            flinch: resolve_overlay(&body, &parse_clip(flinch_path, flinch)?, flinch_path)?,
            roles: RolePaths { walk: walk_path.clone(), attack: attack_path.clone(), flinch: flinch_path.clone() },
            body,
        })
    }

    /// A pose clip of the standing set by its path.
    pub fn pose_clip(&self, path: &str) -> Option<&PoseClip> {
        self.poses.get(path)
    }
}

/// A clip of the set: its path, its kind if it names one, and its text.
type ClipEntry<'a> = (String, Option<&'a str>, &'a serde_json::value::RawValue);

/// Every clip at or under `nodes`, depth first in file order, with its path.
fn clip_entries<'a>(nodes: &'a [(String, raw::ClipNode)], prefix: &str, out: &mut Vec<ClipEntry<'a>>) {
    for (key, node) in nodes {
        let path = if prefix.is_empty() { key.clone() } else { format!("{prefix}/{key}") };
        match node {
            raw::ClipNode::Clip { kind, text } => out.push((path, kind.as_deref(), text)),
            raw::ClipNode::Group(children) => clip_entries(children, &path, out),
        }
    }
}

/// The clip filed under the first of `keys` the set has: the clip there, or the first of the group there, since the
/// entries are in file order.
fn role_clip<'c, 'a>(clips: &'c [ClipEntry<'a>], keys: &[&str]) -> Result<&'c ClipEntry<'a>, LoadError> {
    let under = |key: &str, path: &str| path.strip_prefix(key).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'));
    keys.iter()
        .find_map(|key| clips.iter().find(|(path, _, _)| under(key, path)))
        .ok_or_else(|| LoadError(format!("the standing set has no clip under {}", keys.join(" or "))))
}

fn parse_clip<'a, T: serde::Deserialize<'a>>(path: &str, text: &'a serde_json::value::RawValue) -> Result<T, LoadError> {
    serde_json::from_str(text.get()).map_err(|e| LoadError(format!("clip {path}: {e}")))
}

fn resolve_body(raw: &raw::Body) -> Result<Body, LoadError> {
    let names: Vec<String> = raw.bones.iter().map(|bone| bone.id.clone()).collect();
    let mut bones = Vec::with_capacity(names.len());
    for (index, bone) in raw.bones.iter().enumerate() {
        let parent = match &bone.parent {
            None => None,
            Some(id) => match names.iter().position(|name| name == id) {
                Some(parent) if parent < index => Some(parent),
                _ => return fail(format!("bone {} has parent {id}, which is not placed before it", bone.id)),
            },
        };
        let joint = match (&bone.frame, &bone.limits) {
            (Some(f), Some(l)) => Some(Joint {
                frame: [f.x[0], f.y[0], f.z[0], f.x[1], f.y[1], f.z[1], f.x[2], f.y[2], f.z[2]],
                flex: l.flex,
                twist: l.twist,
                abduct: l.abduct,
            }),
            _ => None,
        };
        bones.push(Bone { parent, head: bone.head, joint });
    }
    let look = match &raw.look_at {
        Some(raw::LookAt { head: Some(limit), turn_rate: Some(rate), .. }) => {
            Look { yaw_limit: limit.yaw.to_radians(), turn_rate: rate.to_radians() }
        }
        _ => Look::default(),
    };
    let mut body = Body { names, bones, extents: Vec::new(), head: 0, look };
    let head_id = raw.look_at.as_ref().and_then(|look| look.head_bone.as_deref()).unwrap_or("head");
    body.head = body.index_of(head_id, "the look-at head")?;
    for (id, extent) in &raw.extents.0 {
        let bone = body.index_of(id, "extents")?;
        body.extents.push(Extent { bone, min: extent.min, max: extent.max });
    }
    Ok(body)
}

fn dense_quats(body: &Body, rotations: &BTreeMap<String, Quat>) -> Result<Vec<Quat>, LoadError> {
    let mut quats = vec![IDENTITY_Q; body.bones.len()];
    for (id, quat) in rotations {
        quats[body.index_of(id, "a frame")?] = *quat;
    }
    Ok(quats)
}

fn resolve_frame(body: &Body, frame: &raw::PoseFrame) -> Result<Frame, LoadError> {
    let quat = dense_quats(body, &frame.rotations)?;
    let mat = quat.iter().map(quat_to_mat).collect();
    Ok(Frame { root: frame.root, quat, mat })
}

fn resolve_stance(body: &Body, stance: &raw::Stance) -> Result<Stance, LoadError> {
    let base = resolve_frame(body, &stance.base)?;
    let mut motion = Vec::new();
    for oscillator in &stance.motion {
        let mut bones = Vec::new();
        for target in &oscillator.bones {
            let axis = match target.axis.as_str() {
                "x" => 0,
                "y" => 1,
                "z" => 2,
                other => return fail(format!("oscillator axis {other} is none of x, y, z")),
            };
            bones.push((body.index_of(&target.bone, "an oscillator")?, axis, target.scale));
        }
        motion.push(Oscillator { period: oscillator.period, amplitude: oscillator.amplitude, salt: oscillator.salt, bones });
    }
    Ok(Stance { base: Pose { root: base.root, rot: base.mat }, motion })
}

fn easing_named(name: &str) -> Result<Easing, LoadError> {
    match name {
        "minimum-jerk" => Ok(Easing::MinimumJerk),
        "ease-in" => Ok(Easing::EaseIn),
        "ease-out" => Ok(Easing::EaseOut),
        other => fail(format!("clip easing {other} is none of minimum-jerk, ease-in, ease-out")),
    }
}

fn resolve_pose_clip(body: &Body, clip: &raw::PoseClip, name: &str) -> Result<PoseClip, LoadError> {
    let count = clip.frames.len();
    if count == 0 {
        return fail(format!("clip {name} has no frames"));
    }
    if clip.cursor.as_deref().is_some_and(|cursor| cursor == "progress") {
        return fail(format!("clip {name}: progress cursors are not ported"));
    }
    let phases = clip.key_phases.clone().unwrap_or_else(|| {
        let divisor = if clip.looping { count } else { count - 1 };
        (0..count).map(|k| k as f64 / divisor as f64).collect()
    });
    let rising = phases.iter().enumerate().all(|(k, at)| k == 0 || *at > phases[k - 1]);
    if count > 1 && (phases.len() != count || phases[0] != 0.0 || !rising) {
        return fail(format!("clip {name}: key phases are not {count} rising places from 0"));
    }
    if count > 1 && !clip.looping && phases[count - 1] != 1.0 {
        return fail(format!("clip {name}: a finite clip's last key phase is 1"));
    }
    let easing = match &clip.easing {
        None => vec![Easing::Linear; count],
        Some(raw::Easing::One(one)) => vec![easing_named(one)?; count],
        Some(raw::Easing::Each(each)) => {
            let mut list = each.iter().map(|one| easing_named(one)).collect::<Result<Vec<_>, _>>()?;
            list.resize(count, Easing::Linear);
            list
        }
    };
    let span = match (clip.duration_sim, clip.duration_real) {
        (Some(span), None) | (None, Some(span)) => span,
        (None, None) if clip.looping => 0.0,
        _ => return fail(format!("clip {name}: a finite clip carries exactly one of durationSimSeconds, durationRealSeconds")),
    };
    let frames = clip.frames.iter().map(|frame| resolve_frame(body, frame)).collect::<Result<_, _>>()?;
    Ok(PoseClip {
        looping: clip.looping,
        frames,
        phases,
        easing,
        span,
        cycles: clip.cycles,
        idle_blend_speed: clip.idle_blend_speed,
        stride_metres: clip.stride_metres,
    })
}

fn resolve_overlay(body: &Body, clip: &raw::OverlayClip, name: &str) -> Result<OverlayClip, LoadError> {
    if clip.frames.is_empty() {
        return fail(format!("clip {name} has no frames"));
    }
    let mut walk_blend = vec![false; body.bones.len()];
    for id in &clip.walk_blend_bones {
        // A blend bone the body lacks can never be among a frame's angles, so it changes nothing.
        if let Some(bone) = body.bone_index(id) {
            walk_blend[bone] = true;
        }
    }
    let mut frames = Vec::with_capacity(clip.frames.len());
    for frame in &clip.frames {
        let mut present = vec![false; body.bones.len()];
        let mut angles = vec![[0.0; 3]; body.bones.len()];
        for (id, angle) in &frame.angles {
            let bone = body.index_of(id, "an overlay")?;
            present[bone] = true;
            angles[bone] = *angle;
        }
        frames.push(OverlayFrame { present, angles, walk_blend_weight: frame.walk_blend_weight, drop_metres: frame.drop_metres });
    }
    Ok(OverlayClip { duration: clip.duration, hit_at: clip.hit_at, side_scales_z: clip.side_scales_z, walk_blend, frames })
}
