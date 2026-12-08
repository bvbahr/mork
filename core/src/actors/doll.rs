//! A doll (D-L5Z3CAXLHO5IQNRE): skelly-assets' part models seated on a rig of its own and posed by the motions
//! files that name that rig, loaded from the pinned release into the content block. The rig's bones keep the
//! mob body's shape (`rig::Body`), so a doll's clips resolve into the mob clips' frames and `pose` samples and
//! poses both alike: a frame turns each bone about its head in rest-world axes, parents first, as skelly-assets'
//! `site/kinematics.mjs#boneTransforms` poses the doll. What a doll adds is each bone's bind, its eye, and the
//! clips its roles name.
//!
//! The roles are the core's, since a mechanism reads them; which clip plays each is handed in as a `RoleMap`.
//! Only the clips the map names are read and kept. Every fault is an error at load naming its file.

use std::fmt;
use std::path::Path;

use super::arena::Arena;
use super::manifest::DollFiles;
use super::math::{IDENTITY_Q, Mat3, Quat, Vec3, mul_mv, quat_to_mat};
use super::pose::{BoneXform, forward_kinematics};
use super::raw;
use super::rig::{
    Body, Bone, Joint, LoadError, Look, PoseClip, PoseRef, Stance, positive, resolve_pose_clip, resolve_stance,
};
use super::rigs::MAX_BONES;

/// The revision of skelly-assets' doll rig format this reader is written for. Another revision may move or
/// rename what is read here, so it is an error at load, not a guess.
pub const RIG_REVISION: u32 = 15;

/// The role, in a doll's manifest entry, of the part that holds the eyes.
const BUST_ROLE: &str = "bust";
/// The bone the eye is seated on, which carries the bust's head.
const HEAD_BONE: &str = "head";
/// The bust's anchors whose midpoint is the eye, until skelly-assets exports the eye with the rig (its issue 499).
const EYE_ANCHORS: [&str; 2] = ["eye_left", "eye_right"];
/// What an airborne role names to hold the gait's pose rather than play a clip.
const HOLD: &str = "hold";
/// The kind of clip a `PoseClip` is read from.
const POSE_KIND: &str = "pose";

fn at(path: &Path, why: impl fmt::Display) -> LoadError {
    LoadError(format!("{}: {why}", path.display()))
}

fn read(path: &Path) -> Result<String, LoadError> {
    std::fs::read_to_string(path).map_err(|error| at(path, error))
}

fn parse<'t, T: serde::Deserialize<'t>>(path: &Path, text: &'t str) -> Result<T, LoadError> {
    serde_json::from_str(text).map_err(|error| at(path, error))
}

/// Where a part's model frame sits in its bone's node: a point `q` lands at `rotation * (scale * q) + translation`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seat {
    pub translation: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

/// A box in the doll's model frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub min: Vec3,
    pub max: Vec3,
}

/// The part a bone moves.
#[derive(Clone, Copy, Debug)]
pub struct Bind<'a> {
    /// The part model, by its index in `Doll::parts`.
    pub model: usize,
    /// The part node of that model.
    pub part: &'a str,
    /// The copy's place among the rig's sites, which tells a mirrored copy from the other.
    pub site: usize,
    pub mirror: bool,
    pub rest: Seat,
    /// What the copy's site turns it by after any mirror; the identity where the rig names none.
    pub turn: Quat,
    /// The part at rest in the doll's model frame.
    pub bounds: Bounds,
}

/// The rig: its bones in the mob body's shape, and what a doll's bone adds, indexed alike.
#[derive(Clone, Copy)]
pub struct DollRig<'a> {
    pub body: Body<'a>,
    /// Whether each bone's joint twists last, as a forearm turns the hand (site/kinematics.mjs, `pronates`).
    pub pronates: &'a [bool],
    pub binds: &'a [Bind<'a>],
}

/// Where the doll sees from: a point of the doll's model frame at rest, carried by a bone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    pub bone: usize,
    pub at: Vec3,
}

/// A clip of a motions file, written `motions/clip` (`doll_locomotion/walk`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipName {
    /// The motions file, by its id in the manifest.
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

/// What an airborne role plays: a clip, or the gait's pose held as it left the ground. Each airborne role states
/// which, so a clip that is missing is never a silent fallback.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Airborne {
    Clip(ClipName),
    Hold,
}

impl TryFrom<&str> for Airborne {
    type Error = String;

    fn try_from(name: &str) -> Result<Self, String> {
        if name == HOLD {
            Ok(Self::Hold)
        } else {
            ClipName::try_from(name).map(Self::Clip).map_err(|why| format!("{why}, nor {HOLD}"))
        }
    }
}

/// The clip each of a doll's roles plays.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoleMap {
    /// Standing still: a stance, its base and the oscillators over it.
    pub idle: ClipName,
    /// The gaits, each a loop paced by the ground it covers.
    pub gaits: Vec<ClipName>,
    pub rising: Airborne,
    pub falling: Airborne,
    pub landing: Airborne,
    /// Breaking a block.
    pub breaking: ClipName,
    /// Placing a block.
    pub placing: ClipName,
}

/// A gait's clip and the pace it was drawn for.
#[derive(Clone, Copy)]
pub struct Gait<'a> {
    pub clip: PoseClip<'a>,
    /// Metres a second.
    pub speed: f64,
    /// Metres covered over one span of the clip.
    pub stride: f64,
}

/// The clips the roles play, resolved into the mob clips' shape, in the role map's order.
#[derive(Clone, Copy)]
pub struct DollClips<'a> {
    pub idle: Stance<'a>,
    pub gaits: &'a [Gait<'a>],
    /// `None` where the role holds.
    pub rising: Option<PoseClip<'a>>,
    pub falling: Option<PoseClip<'a>>,
    pub landing: Option<PoseClip<'a>>,
    pub breaking: PoseClip<'a>,
    pub placing: PoseClip<'a>,
}

#[derive(Clone, Copy)]
pub struct Doll<'a> {
    pub name: &'a str,
    /// The part models by their id, in the order of the doll's manifest entry.
    pub parts: &'a [&'a str],
    pub rig: DollRig<'a>,
    pub eye: Eye,
    pub clips: DollClips<'a>,
}

impl<'a> Doll<'a> {
    /// Loads the doll of `files` into `arena`, with the clips `roles` names.
    pub fn load(arena: &Arena<'a>, files: &DollFiles, roles: &RoleMap) -> Result<Self, LoadError> {
        let text = read(&files.rig)?;
        let rig: raw::DollRig = parse(&files.rig, &text)?;
        let parts = arena.collect(files.parts.iter(), |part| arena.str(&part.model))?;
        let resolved = resolve_rig(arena, &files.rig, &rig, parts)?;
        let eye = read_eye(files, &rig, parts, &resolved)?;
        let clips = read_clips(arena, files, &rig, &resolved.body, roles)?;
        Ok(Self { name: arena.str(&files.name)?, parts, rig: resolved, eye, clips })
    }

    /// The bytes `load` places for `files` and `roles`.
    pub fn footprint(files: &DollFiles, roles: &RoleMap) -> Result<usize, LoadError> {
        Arena::measure(|arena| Doll::load(arena, files, roles).map(drop))
    }

    /// Where the eye is in `pose`, `bones` being room for the rig's bone transforms.
    pub fn eye_in(&self, pose: PoseRef<'_>, bones: &mut [BoneXform]) -> Vec3 {
        forward_kinematics(&self.rig.body, pose.root, pose.rot, bones);
        let BoneXform { r, t } = bones[self.eye.bone];
        let at = mul_mv(&r, &self.eye.at);
        [at[0] + t[0], at[1] + t[1], at[2] + t[2]]
    }
}

fn resolve_rig<'a>(
    arena: &Arena<'a>,
    path: &Path,
    rig: &raw::DollRig,
    parts: &[&str],
) -> Result<DollRig<'a>, LoadError> {
    if rig.revision != RIG_REVISION {
        return Err(at(path, format_args!("rig revision {}, where this reader reads {RIG_REVISION}", rig.revision)));
    }
    if rig.bones.is_empty() || rig.bones.len() > MAX_BONES {
        return Err(at(path, format_args!("{} bones, not 1 to {MAX_BONES}", rig.bones.len())));
    }
    let names = arena.collect(rig.bones.iter(), |bone| arena.str(&bone.id))?;
    let bones = arena.collect(rig.bones.iter().enumerate(), |(index, bone)| {
        let parent = match &bone.parent {
            None => None,
            Some(id) => match names.iter().position(|name| name == id) {
                Some(parent) if parent < index => Some(parent),
                _ => {
                    return Err(at(
                        path,
                        format_args!("bone {} has parent {id}, which is not placed before it", bone.id),
                    ));
                }
            },
        };
        let (f, l) = (&bone.frame, &bone.limits);
        let frame: Mat3 = [f.x[0], f.y[0], f.z[0], f.x[1], f.y[1], f.z[1], f.x[2], f.y[2], f.z[2]];
        Ok(Bone {
            parent,
            head: bone.head,
            joint: Some(Joint { frame, flex: l.flex, twist: l.twist, abduct: l.abduct }),
        })
    })?;
    let binds = arena.collect(rig.bones.iter(), |bone| {
        let bind = &bone.bind;
        let Some(model) = parts.iter().position(|part| *part == bind.model) else {
            return Err(at(
                path,
                format_args!("bone {} binds model {}, which the doll's manifest entry lacks", bone.id, bind.model),
            ));
        };
        if rig.doll.get(bind.site).is_none_or(|site| site.model != bind.model) {
            return Err(at(
                path,
                format_args!("bone {} binds site {}, which is no site of {}", bone.id, bind.site, bind.model),
            ));
        }
        let raw::Seat { translation, rotation, scale } = bind.rest;
        Ok(Bind {
            model,
            part: arena.str(&bind.part)?,
            site: bind.site,
            mirror: bind.mirror,
            rest: Seat { translation, rotation, scale },
            turn: bind.turn.unwrap_or(IDENTITY_Q),
            bounds: Bounds { min: bind.bounds.min, max: bind.bounds.max },
        })
    })?;
    let Some(head) = names.iter().position(|name| *name == HEAD_BONE) else {
        return Err(at(path, format_args!("the rig has no bone {HEAD_BONE}")));
    };
    Ok(DollRig {
        // A doll's frames stand it on the ground, so it has no extents to fit; its looking is task 2's.
        body: Body { names, bones, extents: &[], head, look: Look::default() },
        pronates: arena.collect(rig.bones.iter(), |bone| Ok::<_, LoadError>(bone.pronates))?,
        binds,
    })
}

/// The eye: the midpoint of the bust's eye anchors, placed as the bust's site places it, carried by the head bone.
fn read_eye(files: &DollFiles, rig: &raw::DollRig, parts: &[&str], resolved: &DollRig<'_>) -> Result<Eye, LoadError> {
    let bone = resolved.body.head;
    let bind = resolved.binds[bone];
    let bust = files.parts.iter().find(|part| part.role == BUST_ROLE);
    let Some(bust) = bust.filter(|bust| bust.model == parts[bind.model]) else {
        return Err(at(
            &files.rig,
            format_args!("bone {HEAD_BONE} binds {}, not the doll's {BUST_ROLE}", parts[bind.model]),
        ));
    };
    let path = files.things.as_path();
    let text = read(path)?;
    let things: Vec<raw::Thing> = parse(path, &text)?;
    let Some(thing) = things.iter().find(|thing| thing.id == bust.model) else {
        return Err(at(path, format_args!("no thing {}", bust.model)));
    };
    let (Some(left), Some(right)) = (thing.anchors.get(EYE_ANCHORS[0]), thing.anchors.get(EYE_ANCHORS[1])) else {
        return Err(at(path, format_args!("{} has no {} and {} anchors", bust.model, EYE_ANCHORS[0], EYE_ANCHORS[1])));
    };
    let mid = [0, 1, 2].map(|i| f64::midpoint(left[i], right[i]));
    // A site mirrors its copy across x, then turns it, then stands it at its point (tools/dollRig.mjs, restOffset).
    let site = &rig.doll[bind.site];
    let mirrored = if site.mirror { [-mid[0], mid[1], mid[2]] } else { mid };
    let turned = mul_mv(&quat_to_mat(&site.turn.unwrap_or(IDENTITY_Q)), &mirrored);
    Ok(Eye { bone, at: [site.at[0] + turned[0], site.at[1] + turned[1], site.at[2] + turned[2]] })
}

/// A motions file a role names, read once.
struct MotionsFile<'f> {
    id: &'f str,
    path: &'f Path,
    text: String,
}

/// The clips `roles` names, each motions file read once and only if a role names one of its clips.
fn read_clips<'a>(
    arena: &Arena<'a>,
    files: &DollFiles,
    rig: &raw::DollRig,
    body: &Body<'_>,
    roles: &RoleMap,
) -> Result<DollClips<'a>, LoadError> {
    if roles.gaits.is_empty() {
        return Err(LoadError(format!("doll {}: the role map names no gait", files.name)));
    }
    let airborne = [&roles.rising, &roles.falling, &roles.landing];
    let named = std::iter::once(&roles.idle)
        .chain(&roles.gaits)
        .chain(airborne.into_iter().filter_map(|role| match role {
            Airborne::Clip(name) => Some(name),
            Airborne::Hold => None,
        }))
        .chain([&roles.breaking, &roles.placing]);
    let mut read_files: Vec<MotionsFile<'_>> = Vec::new();
    for name in named {
        if read_files.iter().any(|file| file.id == name.motions) {
            continue;
        }
        let Some((id, path)) = files.motions.iter().find(|(id, _)| *id == name.motions) else {
            return Err(LoadError(format!(
                "doll {}: clip {name} names motions {}, which no motions file of the doll's rig is",
                files.name, name.motions
            )));
        };
        read_files.push(MotionsFile { id, path, text: read(path)? });
    }
    let mut motions = Vec::with_capacity(read_files.len());
    for file in &read_files {
        let parsed: raw::Motions = parse(file.path, &file.text)?;
        if parsed.rig.id != rig.id || parsed.rig.revision != rig.revision {
            return Err(at(
                file.path,
                format_args!(
                    "poses rig {} revision {}, not the doll's {} revision {}",
                    parsed.rig.id, parsed.rig.revision, rig.id, rig.revision
                ),
            ));
        }
        motions.push((file, parsed));
    }
    let clip = |name: &ClipName| -> Result<(&Path, &str), LoadError> {
        let (file, parsed) =
            motions.iter().find(|(file, _)| file.id == name.motions).expect("every named file is read");
        match parsed.clips.get(&name.clip) {
            Some(text) => Ok((file.path, text.get())),
            None => Err(at(file.path, format_args!("no clip {}", name.clip))),
        }
    };
    let pose_raw = |name: &ClipName| -> Result<(&Path, raw::PoseClip), LoadError> {
        let (path, text) = clip(name)?;
        let kind: raw::ClipKind = parse(path, text)?;
        if kind.kind.as_deref() != Some(POSE_KIND) {
            return Err(at(path, format_args!("clip {} is not a {POSE_KIND} clip", name.clip)));
        }
        Ok((path, parse(path, text)?))
    };
    let resolve = |path: &Path, name: &ClipName, raw: &raw::PoseClip| {
        resolve_pose_clip(arena, body, raw, &name.to_string()).map_err(|error| at(path, error))
    };
    let pose = |name: &ClipName| -> Result<PoseClip<'a>, LoadError> {
        let (path, raw) = pose_raw(name)?;
        resolve(path, name, &raw)
    };
    let airborne = |role: &Airborne| match role {
        Airborne::Clip(name) => pose(name).map(Some),
        Airborne::Hold => Ok(None),
    };
    let idle = {
        let (path, text) = clip(&roles.idle)?;
        let raw: raw::Stance = parse(path, text)?;
        resolve_stance(arena, body, &raw)
            .map_err(|error| at(path, format_args!("clip {}: {error}", roles.idle.clip)))?
    };
    let gaits = arena.collect(roles.gaits.iter(), |name| {
        let (path, raw) = pose_raw(name)?;
        let (Some(speed), Some(stride), true) = (raw.speed_metres_per_second, raw.stride_metres, raw.looping) else {
            return Err(at(
                path,
                format_args!(
                    "clip {} is no gait: a gait loops and states its speedMetresPerSecond and strideMetres",
                    name.clip
                ),
            ));
        };
        let gait = |what: &str, value| positive(format_args!("clip {}'s {what}", name.clip), value);
        Ok(Gait {
            speed: gait("speedMetresPerSecond", speed).map_err(|error| at(path, error))?,
            stride: gait("strideMetres", stride).map_err(|error| at(path, error))?,
            clip: resolve(path, name, &raw)?,
        })
    })?;
    Ok(DollClips {
        idle,
        gaits,
        rising: airborne(&roles.rising)?,
        falling: airborne(&roles.falling)?,
        landing: airborne(&roles.landing)?,
        breaking: pose(&roles.breaking)?,
        placing: pose(&roles.placing)?,
    })
}
