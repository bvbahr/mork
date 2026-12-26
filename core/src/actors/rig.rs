//! A humanoid rig ready to compose: the built body and clips files resolved once, at load, into
//! dense arrays indexed by bone and placed in the content block, so that composing a frame looks
//! up no names and allocates nothing. Only the clips a role plays are kept.

use std::fmt;

use super::arena::{Arena, Full};
use super::math::{IDENTITY_Q, Mat3, Quat, Vec3, quat_to_mat};
use super::raw;
use crate::content::at_least;

/// Why the actors' files did not load, by whose fault: the files', or the shared content's.
#[derive(Debug)]
pub enum LoadError {
    /// The files are unreadable, malformed, or changed since they were measured: the install's fault,
    /// whatever content asks for them.
    Broken(String),
    /// The shared content asks for what the files, the ones its asset packs pin, do not hold: a model,
    /// a motions file or a clip they have not, a clip of another kind than its role plays, an eye
    /// height the doll cannot have. `why` is the reason for the client's log, which may name the
    /// file at fault where it lies; `told` is the same reason by the content's names alone, with no
    /// folder or file of the client's, which a join declined for it tells the server.
    Unusable { why: String, told: String },
}

impl LoadError {
    /// The shared content's fault, for a reason that names nothing of the client's: the log and
    /// the server are told the same.
    pub fn unusable(why: String) -> Self {
        Self::Unusable { told: why.clone(), why }
    }

    /// The reason, whichever the fault.
    pub fn why(&self) -> &str {
        match self {
            Self::Broken(why) | Self::Unusable { why, .. } => why,
        }
    }

    /// The same fault, its reason behind `prefix`: the kind or clip it is about, by the content's
    /// names.
    #[must_use]
    pub fn prefixed(self, prefix: impl fmt::Display) -> Self {
        match self {
            Self::Broken(why) => Self::Broken(format!("{prefix}: {why}")),
            Self::Unusable { why, told } => {
                Self::Unusable { why: format!("{prefix}: {why}"), told: format!("{prefix}: {told}") }
            }
        }
    }
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(self.why())
    }
}

impl std::error::Error for LoadError {}

impl From<Full> for LoadError {
    fn from(_: Full) -> Self {
        Self::Broken("the content block is smaller than its content: the files changed since it was measured".into())
    }
}

fn fail<T>(message: impl Into<String>) -> Result<T, LoadError> {
    Err(LoadError::Broken(message.into()))
}

/// `value`, when it is finite and above 0: a value a pose divides by or wraps at.
pub fn positive(what: impl std::fmt::Display, value: f64) -> Result<f64, LoadError> {
    if value.is_finite() && value > 0.0 { Ok(value) } else { fail(format!("{what} is {value}, not above 0")) }
}

/// A bone's joint, for a bone that states both its frame and its limits. Its turns compose in its own order, each
/// about the axis the earlier ones carried (skelly-assets' site/kinematics.mjs, `localRotation`): a ball joint
/// abducts, twists, then flexes, innermost; one that `pronates` flexes, abducts, then twists, innermost, so its twist
/// rolls the posed bone about its own length, as a forearm turns the hand. The limits hold the turns read in that order
/// (`layers::joint_angles`).
#[derive(Clone, Copy)]
pub struct Joint {
    /// The frame's axes as columns.
    pub frame: Mat3,
    pub flex: [f64; 2],
    pub twist: [f64; 2],
    pub abduct: [f64; 2],
    /// Whether the joint twists last. Only a doll's rig says so of a bone; a mob's joints are all ball joints.
    pub pronates: bool,
}

#[derive(Clone, Copy)]
pub struct Bone {
    pub parent: Option<usize>,
    pub head: Vec3,
    pub joint: Option<Joint>,
}

#[derive(Clone, Copy, Debug)]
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

#[derive(Clone, Copy)]
pub struct Body<'a> {
    pub names: &'a [&'a str],
    /// Parents first.
    pub bones: &'a [Bone],
    /// In file order: the ground fit's sum depends on it.
    pub extents: &'a [Extent],
    pub head: usize,
    pub look: Look,
}

impl Body<'_> {
    pub fn bone_index(&self, id: &str) -> Option<usize> {
        self.names.iter().position(|name| *name == id)
    }

    fn index_of(&self, id: &str, what: &str) -> Result<usize, LoadError> {
        self.bone_index(id).map_or_else(|| fail(format!("{what} names unknown bone {id}")), Ok)
    }
}

/// A pose being written: a root translation and one rotation per bone, about the bone's head, in
/// rest-world axes.
pub struct Pose<'p> {
    pub root: Vec3,
    pub rot: &'p mut [Mat3],
}

/// A pose to read.
#[derive(Clone, Copy)]
pub struct PoseRef<'p> {
    pub root: Vec3,
    pub rot: &'p [Mat3],
}

impl Pose<'_> {
    pub fn as_ref(&self) -> PoseRef<'_> {
        PoseRef { root: self.root, rot: self.rot }
    }

    pub fn copy_from(&mut self, other: PoseRef<'_>) {
        self.root = other.root;
        self.rot.copy_from_slice(other.rot);
    }
}

/// A stored pose frame, as quaternions to blend and as matrices to use.
#[derive(Clone, Copy)]
pub struct Frame<'a> {
    pub root: Vec3,
    pub quat: &'a [Quat],
    pub mat: &'a [Mat3],
}

impl<'a> Frame<'a> {
    pub fn pose(&self) -> PoseRef<'a> {
        PoseRef { root: self.root, rot: self.mat }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Easing {
    Linear,
    MinimumJerk,
    EaseIn,
    EaseOut,
}

#[derive(Clone, Copy)]
pub struct PoseClip<'a> {
    pub looping: bool,
    pub frames: &'a [Frame<'a>],
    /// Where each frame stands in the span, rising from 0.
    pub phases: &'a [f64],
    /// How the move from each frame is eased.
    pub easing: &'a [Easing],
    /// Seconds a clip runs over: a finite clip's length, or one cycle of a looping idle.
    pub span: f64,
    pub cycles: Option<f64>,
    pub idle_blend_speed: Option<f64>,
    /// Metres walked over one span of a walk clip.
    pub stride_metres: Option<f64>,
}

/// One bone an oscillator turns.
#[derive(Clone, Copy)]
pub struct Swing {
    pub bone: usize,
    /// 0 x, 1 y, 2 z.
    pub axis: u8,
    pub scale: f64,
}

#[derive(Clone, Copy)]
pub struct Oscillator<'a> {
    pub period: f64,
    pub amplitude: f64,
    pub salt: f64,
    /// In the file's order: the products do not commute.
    pub bones: &'a [Swing],
}

#[derive(Clone, Copy)]
pub struct Stance<'a> {
    pub base: Frame<'a>,
    pub motion: &'a [Oscillator<'a>],
}

#[derive(Clone, Copy)]
pub struct OverlayFrame<'a> {
    pub present: &'a [bool],
    pub angles: &'a [Vec3],
    pub walk_blend_weight: f64,
    pub drop_metres: f64,
}

#[derive(Clone, Copy)]
pub struct QuatOverlayFrame<'a> {
    pub present: &'a [bool],
    pub rotations: &'a [Quat],
    pub walk_blend_weight: f64,
    pub drop_metres: f64,
}

#[derive(Clone, Copy)]
pub struct OverlayClip<'a> {
    pub duration: f64,
    pub hit_at: Option<f64>,
    pub side_scales_z: bool,
    pub walk_blend: &'a [bool],
    pub frames: OverlayFrames<'a>,
}

/// How an overlay clip stores its per-bone turns: skelly's Euler degrees, or a figure's quaternions.
#[derive(Clone, Copy)]
pub enum OverlayFrames<'a> {
    Euler(&'a [OverlayFrame<'a>]),
    Quat(&'a [QuatOverlayFrame<'a>]),
}

/// How a humanoid stands at rest: skelly's two oscillating stances, or a looping clip.
#[derive(Clone, Copy)]
pub enum Idle<'a> {
    Stance { slack: Stance<'a>, aggravated: Stance<'a> },
    Loop(PoseClip<'a>),
}

/// One spine bone's share of unwinding a mob's lower-body turn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpineShare {
    pub bone: usize,
    pub share: f64,
}

/// How far a mob's spine unwinds a lower-body turn, and which bones carry it (parent-first).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MobLowerBody<'a> {
    /// Maximum spine unwind in radians; any lower-body turn past this rotates the upper body too.
    pub yaw_limit: f64,
    /// Parent-first spine chain whose shares sum to 1.
    pub spine: &'a [SpineShare],
}

#[derive(Clone, Copy)]
pub struct Humanoid<'a> {
    pub body: Body<'a>,
    pub idle: Idle<'a>,
    pub walk: PoseClip<'a>,
    pub attack: OverlayClip<'a>,
    pub flinch: OverlayClip<'a>,
    /// Spine unwind for lower-body turning; `None` keeps legs on facing and drives gait and walk
    /// blend by drawn-way length.
    pub lower_body: Option<MobLowerBody<'a>>,
    /// The path of the clip each role plays.
    pub roles: RolePaths<'a>,
}

/// The paths of the clips a figure's roles play in its standing set, its keys joined by `/`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RolePaths<'a> {
    pub walk: &'a str,
    pub attack: &'a str,
    pub flinch: &'a str,
}

// The keys a role's clip is filed under in a stance's set, in the order they are looked for. Under a key is the clip,
// or a group of choices whose first clip in file order plays, as skelly-assets' viewer picks them: since skelly-assets
// 0.16.0 a walk may be one of the `move` group's choices, and an attack or a flinch one of its group's.
const WALK_KEYS: &[&str] = &["walk", "move"];
const ATTACK_KEYS: &[&str] = &["attack"];
const FLINCH_KEYS: &[&str] = &["flinch"];

impl<'a> Humanoid<'a> {
    /// Parses a built body file and the clips file beside it into `arena`.
    pub fn from_json(arena: &Arena<'a>, body: &str, clips: &str) -> Result<Self, LoadError> {
        let body: raw::Body = serde_json::from_str(body).map_err(|e| LoadError::Broken(format!("body: {e}")))?;
        let set = standing_set(clips)?;
        let body = resolve_body(arena, &body)?;
        let mut clips = Vec::new();
        clip_entries(&set.nodes, "", &mut clips);
        let (walk_path, _, walk) = role_clip(&clips, WALK_KEYS)?;
        let (attack_path, _, attack) = role_clip(&clips, ATTACK_KEYS)?;
        let (flinch_path, _, flinch) = role_clip(&clips, FLINCH_KEYS)?;
        Ok(Self {
            idle: Idle::Stance {
                slack: resolve_stance(arena, &body, &set.idle.slack)?,
                aggravated: resolve_stance(arena, &body, &set.idle.aggravated)?,
            },
            walk: resolve_pose_clip(arena, &body, &parse_clip(walk_path, walk)?, walk_path)?,
            attack: resolve_overlay(arena, &body, &parse_clip(attack_path, attack)?, attack_path)?,
            flinch: resolve_overlay(arena, &body, &parse_clip(flinch_path, flinch)?, flinch_path)?,
            lower_body: None,
            roles: RolePaths {
                walk: arena.str(walk_path)?,
                attack: arena.str(attack_path)?,
                flinch: arena.str(flinch_path)?,
            },
            body,
        })
    }

    /// Any pose clip of the standing set in `clips`, by its path, posing this rig. The rig keeps only
    /// the clips its roles play; this reads another, as a tool or a test does.
    pub fn pose_clip(&self, arena: &Arena<'a>, clips: &str, path: &str) -> Result<PoseClip<'a>, LoadError> {
        let set = standing_set(clips)?;
        let mut entries = Vec::new();
        clip_entries(&set.nodes, "", &mut entries);
        match entries.iter().find(|(at, _, _)| at == path) {
            Some((_, Some("pose"), text)) => resolve_pose_clip(arena, &self.body, &parse_clip(path, text)?, path),
            _ => fail(format!("the standing set has no pose clip {path}")),
        }
    }
}

fn standing_set(clips: &str) -> Result<raw::ClipSet, LoadError> {
    let clips: raw::Clips = serde_json::from_str(clips).map_err(|e| LoadError::Broken(format!("clips: {e}")))?;
    clips.standing.map_or_else(|| fail("a humanoid needs standing clips"), Ok)
}

/// A clip of the set: its path, its kind if it names one, and its text.
type ClipEntry<'r> = (String, Option<&'r str>, &'r serde_json::value::RawValue);

/// Every clip at or under `nodes`, depth first in file order, with its path.
fn clip_entries<'r>(nodes: &'r [(String, raw::ClipNode)], prefix: &str, out: &mut Vec<ClipEntry<'r>>) {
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
fn role_clip<'c, 'r>(clips: &'c [ClipEntry<'r>], keys: &[&str]) -> Result<&'c ClipEntry<'r>, LoadError> {
    let under =
        |key: &str, path: &str| path.strip_prefix(key).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'));
    keys.iter()
        .find_map(|key| clips.iter().find(|(path, _, _)| under(key, path)))
        .ok_or_else(|| LoadError::Broken(format!("the standing set has no clip under {}", keys.join(" or "))))
}

fn parse_clip<'r, T: serde::Deserialize<'r>>(
    path: &str,
    text: &'r serde_json::value::RawValue,
) -> Result<T, LoadError> {
    serde_json::from_str(text.get()).map_err(|e| LoadError::Broken(format!("clip {path}: {e}")))
}

fn resolve_body<'a>(arena: &Arena<'a>, raw: &raw::Body) -> Result<Body<'a>, LoadError> {
    let names = arena.collect(raw.bones.iter(), |bone| arena.str(&bone.id))?;
    let bones = arena.collect(raw.bones.iter().enumerate(), |(index, bone)| {
        resolve_bone(
            names,
            index,
            &bone.id,
            bone.parent.as_deref(),
            bone.head,
            bone.frame.as_ref().zip(bone.limits.as_ref()),
            // Mobgen's bones are all ball joints: none twists last.
            false,
        )
    })?;
    let look = match &raw.look_at {
        Some(raw::LookAt { head: Some(limit), turn_rate: Some(rate), .. }) => {
            Look { yaw_limit: limit.yaw.to_radians(), turn_rate: rate.to_radians() }
        }
        _ => Look::default(),
    };
    let mut body = Body { names, bones, extents: &[], head: 0, look };
    let head_id = raw.look_at.as_ref().and_then(|look| look.head_bone.as_deref()).unwrap_or("head");
    body.head = body.index_of(head_id, "the look-at head")?;
    body.extents = arena.collect(raw.extents.0.iter(), |(id, extent)| {
        Ok::<_, LoadError>(Extent { bone: body.index_of(id, "extents")?, min: extent.min, max: extent.max })
    })?;
    Ok(body)
}

/// The bone `id` at `index` of a rig whose bones are `names`, parents first: its parent placed before it, and its joint
/// where it states both a frame and limits, twisting last where it `pronates`.
pub(super) fn resolve_bone(
    names: &[&str],
    index: usize,
    id: &str,
    parent: Option<&str>,
    head: Vec3,
    joint: Option<(&raw::JointFrame, &raw::Limits)>,
    pronates: bool,
) -> Result<Bone, LoadError> {
    let parent = match parent {
        None => None,
        Some(parent) => match names.iter().position(|name| *name == parent) {
            Some(at) if at < index => Some(at),
            _ => return fail(format!("bone {id} has parent {parent}, which is not placed before it")),
        },
    };
    let joint = joint.map(|(f, l)| Joint {
        // The frame's axes as columns.
        frame: [f.x[0], f.y[0], f.z[0], f.x[1], f.y[1], f.z[1], f.x[2], f.y[2], f.z[2]],
        flex: l.flex,
        twist: l.twist,
        abduct: l.abduct,
        pronates,
    });
    Ok(Bone { parent, head, joint })
}

fn resolve_frame<'a>(arena: &Arena<'a>, body: &Body<'_>, frame: &raw::PoseFrame) -> Result<Frame<'a>, LoadError> {
    let quat = arena.slice(body.bones.len(), IDENTITY_Q)?;
    for (id, value) in &frame.rotations {
        quat[body.index_of(id, "a frame")?] = *value;
    }
    let mat = arena.collect(quat.iter(), |q| Ok::<_, LoadError>(quat_to_mat(q)))?;
    Ok(Frame { root: frame.root, quat, mat })
}

pub(super) fn resolve_stance<'a>(
    arena: &Arena<'a>,
    body: &Body<'_>,
    stance: &raw::Stance,
) -> Result<Stance<'a>, LoadError> {
    let motion = arena.collect(stance.motion.iter(), |oscillator| {
        let bones = arena.collect(oscillator.bones.iter(), |target| {
            let axis = match target.axis.as_str() {
                "x" => 0,
                "y" => 1,
                "z" => 2,
                other => return fail(format!("oscillator axis {other} is none of x, y, z")),
            };
            Ok(Swing { bone: body.index_of(&target.bone, "an oscillator")?, axis, scale: target.scale })
        })?;
        Ok::<_, LoadError>(Oscillator {
            period: positive("an oscillator's period", oscillator.period)?,
            amplitude: oscillator.amplitude,
            salt: oscillator.salt,
            bones,
        })
    })?;
    Ok(Stance { base: resolve_frame(arena, body, &stance.base)?, motion })
}

fn easing_named(name: &str) -> Result<Easing, LoadError> {
    match name {
        "minimum-jerk" => Ok(Easing::MinimumJerk),
        "ease-in" => Ok(Easing::EaseIn),
        "ease-out" => Ok(Easing::EaseOut),
        other => fail(format!("clip easing {other} is none of minimum-jerk, ease-in, ease-out")),
    }
}

#[allow(clippy::cast_precision_loss)] // frame counts are small
#[allow(clippy::float_cmp)] // the key phases must be exactly 0 and 1 at the ends, as skelly-assets writes them
pub(super) fn resolve_pose_clip<'a>(
    arena: &Arena<'a>,
    body: &Body<'_>,
    clip: &raw::PoseClip,
    name: &str,
) -> Result<PoseClip<'a>, LoadError> {
    let count = clip.frames.len();
    at_least("frames", count, 1).map_err(|why| LoadError::Broken(format!("clip {name}: {why}")))?;
    if clip.cursor.as_deref().is_some_and(|cursor| cursor == "progress") {
        return fail(format!("clip {name}: progress cursors are not ported"));
    }
    let phases = arena.slice(count, 0.0)?;
    match &clip.key_phases {
        Some(given) if given.len() == count => phases.copy_from_slice(given),
        Some(_) => return fail(format!("clip {name}: key phases are not {count} rising places from 0")),
        None => {
            let divisor = if clip.looping { count } else { count - 1 };
            for (k, at) in phases.iter_mut().enumerate() {
                *at = k as f64 / divisor as f64;
            }
        }
    }
    let rising = phases.windows(2).all(|pair| pair[1] > pair[0]);
    if count > 1 && (phases[0] != 0.0 || !rising) {
        return fail(format!("clip {name}: key phases are not {count} rising places from 0"));
    }
    if count > 1 && !clip.looping && phases[count - 1] != 1.0 {
        return fail(format!("clip {name}: a finite clip's last key phase is 1"));
    }
    let easing = arena.slice(count, Easing::Linear)?;
    match &clip.easing {
        None => {}
        Some(raw::Easing::One(one)) => easing.fill(easing_named(one)?),
        Some(raw::Easing::Each(each)) => {
            for (slot, one) in easing.iter_mut().zip(each) {
                *slot = easing_named(one)?;
            }
        }
    }
    let span = match (clip.duration_sim, clip.duration_real) {
        (Some(span), None) | (None, Some(span)) => span,
        (None, None) if clip.looping => 0.0,
        _ => {
            return fail(format!(
                "clip {name}: a clip carries at most one of durationSimSeconds, durationRealSeconds, and one that does not loop exactly one"
            ));
        }
    };
    Ok(PoseClip {
        looping: clip.looping,
        frames: arena.collect(clip.frames.iter(), |frame| resolve_frame(arena, body, frame))?,
        phases,
        easing,
        span,
        cycles: clip.cycles,
        idle_blend_speed: clip.idle_blend_speed,
        stride_metres: clip.stride_metres,
    })
}

fn resolve_overlay<'a>(
    arena: &Arena<'a>,
    body: &Body<'_>,
    clip: &raw::OverlayClip,
    name: &str,
) -> Result<OverlayClip<'a>, LoadError> {
    at_least("frames", clip.frames.len(), 1).map_err(|why| LoadError::Broken(format!("clip {name}: {why}")))?;
    let bones = body.bones.len();
    let walk_blend = arena.slice(bones, false)?;
    for id in &clip.walk_blend_bones {
        // A blend bone the body lacks can never be among a frame's angles, so it changes nothing.
        if let Some(bone) = body.bone_index(id) {
            walk_blend[bone] = true;
        }
    }
    let frames = arena.collect(clip.frames.iter(), |frame| {
        let present = arena.slice(bones, false)?;
        let angles = arena.slice(bones, [0.0; 3])?;
        for (id, angle) in &frame.angles {
            let bone = body.index_of(id, "an overlay")?;
            present[bone] = true;
            angles[bone] = *angle;
        }
        Ok::<_, LoadError>(OverlayFrame {
            present,
            angles,
            walk_blend_weight: frame.walk_blend_weight,
            drop_metres: frame.drop_metres,
        })
    })?;
    Ok(OverlayClip {
        duration: positive(format_args!("clip {name}'s duration"), clip.duration)?,
        hit_at: clip.hit_at,
        side_scales_z: clip.side_scales_z,
        walk_blend,
        frames: OverlayFrames::Euler(frames),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actors::arena::OwnedBlock;

    #[test]
    fn a_clip_of_no_frames_is_refused_as_a_count() {
        let mut block = OwnedBlock::new(0);
        let arena = block.arena();
        let body = Body { names: &[], bones: &[], extents: &[], head: 0, look: Look::default() };
        let pose: raw::PoseClip = serde_json::from_str(r#"{"loop": true, "frames": []}"#).expect("a pose clip");
        let error = resolve_pose_clip(&arena, &body, &pose, "motion/idle").err().expect("refused");
        assert_eq!(error.why(), "clip motion/idle: frames 0 is outside 1..");
        let overlay: raw::OverlayClip = serde_json::from_str(
            r#"{"durationSimSeconds": 0.5, "sideScalesZ": false, "walkBlendBones": [], "frames": []}"#,
        )
        .expect("an overlay clip");
        let error = resolve_overlay(&arena, &body, &overlay, "attack").err().expect("refused");
        assert_eq!(error.why(), "clip attack: frames 0 is outside 1..");
    }

    #[test]
    fn a_value_divided_by_must_be_finite_and_above_zero() {
        assert_eq!(positive("a period", 0.5).ok(), Some(0.5));
        for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            let error = positive("a period", bad).expect_err("refused");
            assert!(error.why().starts_with("a period is"), "{}", error.why());
        }
    }
}
