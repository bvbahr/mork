//! A doll (D-L5Z3CAXLHO5IQNRE): skelly-assets' part models seated on a rig of its own and posed by the motions
//! files that name that rig, loaded from the pinned release into the content block. The rig's bones keep the
//! mob body's shape (`rig::Body`), so a doll's clips resolve into the mob clips' frames and `pose` samples and
//! poses both alike: a frame turns each bone about its head in rest-world axes, parents first, as skelly-assets'
//! `site/kinematics.mjs#boneTransforms` poses the doll. What a doll adds is each bone's bind, its eye, and the
//! clips its roles name.
//!
//! The roles are the core's, since a mechanism reads them; which clip plays each is handed in as a `RoleMap`.
//! Only the clips the map names are read and kept. Every fault is an error at load naming its file.

use std::f64::consts::TAU;
use std::fmt;
use std::path::Path;

use serde::Deserialize;

use super::arena::Arena;
use super::files::{self, at};
use super::manifest::DollFiles;
use super::math::{IDENTITY_Q, Quat, Vec3, mul_mv, quat_to_mat};
use super::pose::{BoneXform, forward_kinematics};
use super::raw;
use super::rig::{
    Body, Extent, LoadError, Look, PoseClip, PoseRef, Stance, positive, resolve_bone, resolve_pose_clip, resolve_stance,
};
use super::rigs::MAX_BONES;

/// The revision of skelly-assets' doll rig format this reader is written for. Another revision may move or
/// rename what is read here, so it is an error at load, not a guess.
pub const RIG_REVISION: u32 = 15;

/// The name, in a doll's manifest entry, of the part that holds the eyes.
const BUST: &str = "bust";
/// The bone the eye is seated on, which carries the bust's head.
const HEAD_BONE: &str = "head";
/// The bust's anchors whose midpoint is the eye, until skelly-assets exports the eye with the rig (its issue 499).
const EYE_ANCHORS: [&str; 2] = ["eye_left", "eye_right"];
/// What an airborne role names to hold the gait's pose rather than play a clip.
const HOLD: &str = "hold";
/// The kind of clip a `PoseClip` is read from; a stance names none.
const POSE_KIND: &str = "pose";
/// How far a doll kind's eye height may lie from the doll's standing eye, in metres: a limit of the first-person
/// view, which looks out from the kind's eye height over the posed doll's own eye (slice/avatar DESIGN section 4),
/// so the two must agree for every content set, not only the shipped one.
pub const EYE_SLACK_METRES: f64 = 0.01;

/// Where a part's model frame sits in its bone's node: a point `q` lands at `rotation * (scale * q) + translation`.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub struct Seat {
    pub translation: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

/// The part a bone moves.
#[derive(Clone, Copy, Debug)]
pub struct Bind<'a> {
    /// The part's model, by its index in `Doll::parts`.
    pub model: usize,
    /// The model's node the bone moves: a thing's mesh node by its name (`glb::ThingNode::name`).
    pub node: &'a str,
    /// Whether the copy is mirrored, which its rest's scale says again: the assembler holds the two to agree.
    pub mirror: bool,
    pub rest: Seat,
    /// The node's box at rest in the doll's model frame, on this bone, as the rig ships it. Only the tests read it,
    /// holding the assembled mesh to it (core/tests/doll.rs); it is kept because that check needs it from content.
    pub extent: Extent,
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

impl RoleMap {
    /// The map every doll kind loads with until the owner settles where it is read from (slice/avatar DESIGN
    /// section 1, doll-clips), when task doll-load's step 7 replaces it with that source. It is the owner's
    /// interims: the idle, the walk and the run of the doll's locomotion, the jab for both builds, every airborne
    /// role held.
    pub fn interim() -> Self {
        let clip = |motions: &str, clip: &str| ClipName { motions: motions.to_owned(), clip: clip.to_owned() };
        Self {
            idle: clip("doll_locomotion", "idle"),
            gaits: vec![clip("doll_locomotion", "walk"), clip("doll_locomotion", "run")],
            rising: Airborne::Hold,
            falling: Airborne::Hold,
            landing: Airborne::Hold,
            breaking: clip("doll_melee", "unarmed_strike_jab"),
            placing: clip("doll_melee", "unarmed_strike_jab"),
        }
    }
}

/// A gait's clip and the pace it was drawn for, checked as a mob's walk is (`rigs::Kind`).
#[derive(Clone, Copy)]
pub struct Gait<'a> {
    pub clip: PoseClip<'a>,
    pub speed_metres_per_second: f64,
    /// Metres covered over one span of the clip.
    pub stride_metres: f64,
    /// Gait phase over one span of the clip; the phase wraps at it, so it never grows coarse.
    pub gait_period: f64,
}

/// The clips the roles play, resolved into the mob clips' shape, the gaits in the role map's order.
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
    /// The part models by their id, in the order of `DollFiles::parts`, which `Bind::model` indexes.
    pub parts: &'a [&'a str],
    pub rig: DollRig<'a>,
    pub eye: Eye,
    pub clips: DollClips<'a>,
}

impl<'a> Doll<'a> {
    /// Loads the doll of `files` into `arena`, with the clips `roles` names.
    pub fn load(arena: &Arena<'a>, files: &DollFiles, roles: &RoleMap) -> Result<Self, LoadError> {
        let text = files::text(&files.rig)?;
        let rig: raw::DollRig = files::json(&files.rig, &text)?;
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

    /// How high the eye stands above the ground in the idle's base frame, which stands the doll on its soles.
    pub fn standing_eye_height(&self) -> f64 {
        let mut bones = vec![BoneXform::IDENTITY; self.rig.body.bones.len()];
        self.eye_in(self.clips.idle.base.pose(), &mut bones)[1]
    }

    /// An error unless `eye_height`, actor kind `kind`'s, lies within `EYE_SLACK_METRES` of the standing eye.
    pub fn check_eye(&self, kind: &str, eye_height: f64) -> Result<(), LoadError> {
        let standing = self.standing_eye_height();
        if (eye_height - standing).abs() <= EYE_SLACK_METRES {
            return Ok(());
        }
        // To a tenth of a millimetre, every height alike: the kind's is read as an f32, so its own digits would
        // not show.
        let off = (eye_height - standing).abs();
        Err(LoadError(format!(
            "actor kind {kind}: its eye_height {eye_height:.4} m is {off:.4} m from doll {}'s standing eye at \
             {standing:.4} m, more than the {EYE_SLACK_METRES} m they may differ by",
            self.name
        )))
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
        let joint = Some((&bone.frame, &bone.limits));
        resolve_bone(names, index, &bone.id, bone.parent.as_deref(), bone.head, joint).map_err(|error| at(path, error))
    })?;
    let binds = arena.collect(rig.bones.iter().enumerate(), |(index, bone)| {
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
        Ok(Bind {
            model,
            node: arena.str(&bind.node)?,
            mirror: bind.mirror,
            rest: bind.rest,
            extent: Extent { bone: index, min: bind.extent.min, max: bind.extent.max },
        })
    })?;
    let Some(head) = names.iter().position(|name| *name == HEAD_BONE) else {
        return Err(at(path, format_args!("the rig has no bone {HEAD_BONE}")));
    };
    Ok(DollRig {
        // A doll's frames stand it on the ground, so it has no extents to fit; it looks by the pitch layer
        // (slice/avatar, task 4), not by the mob's head yaw.
        body: Body { names, bones, extents: &[], head, look: Look::default() },
        pronates: arena.collect(rig.bones.iter(), |bone| Ok::<_, LoadError>(bone.pronates))?,
        binds,
    })
}

/// The eye: the midpoint of the bust's eye anchors, placed as the bust's site places it, carried by the head bone.
fn read_eye(files: &DollFiles, rig: &raw::DollRig, parts: &[&str], resolved: &DollRig<'_>) -> Result<Eye, LoadError> {
    let bone = resolved.body.head;
    let bind = resolved.binds[bone];
    let bust = files.parts.iter().find(|part| part.name == BUST);
    let Some(bust) = bust.filter(|bust| bust.model == parts[bind.model]) else {
        return Err(at(
            &files.rig,
            format_args!("bone {HEAD_BONE} binds {}, not the doll's {BUST}", parts[bind.model]),
        ));
    };
    let path = files.things.as_path();
    let text = files::text(path)?;
    let things: Vec<raw::Thing> = files::json(path, &text)?;
    let Some(thing) = things.iter().find(|thing| thing.id == bust.model) else {
        return Err(at(path, format_args!("no thing {}", bust.model)));
    };
    let (Some(left), Some(right)) = (thing.anchors.get(EYE_ANCHORS[0]), thing.anchors.get(EYE_ANCHORS[1])) else {
        return Err(at(path, format_args!("{} has no {} and {} anchors", bust.model, EYE_ANCHORS[0], EYE_ANCHORS[1])));
    };
    let mid = [0, 1, 2].map(|i| f64::midpoint(left[i], right[i]));
    // A site mirrors its copy across x, then turns it, then stands it at its point (tools/dollRig.mjs, restOffset).
    // The site is read here alone, from the file: `resolve_rig` held it to be a site of the bust.
    let site = &rig.doll[rig.bones[bone].bind.site];
    let mirrored = if site.mirror { [-mid[0], mid[1], mid[2]] } else { mid };
    let turned = mul_mv(&quat_to_mat(&site.turn.unwrap_or(IDENTITY_Q)), &mirrored);
    Ok(Eye { bone, at: [site.at[0] + turned[0], site.at[1] + turned[1], site.at[2] + turned[2]] })
}

/// A motions file a role names, read once.
struct MotionsFile<'f> {
    id: &'f str,
    path: &'f Path,
    motions: raw::Motions,
}

/// An error about the clip `name` that `role` plays, in the file at `path`.
fn role_error(path: &Path, role: &str, name: &ClipName, why: impl fmt::Display) -> LoadError {
    at(path, format_args!("role {role}'s clip {}: {why}", name.clip))
}

/// The motions files whose clips `roles` names, each read once and checked to pose `rig`.
fn read_motions<'f>(
    files: &'f DollFiles,
    rig: &raw::DollRig,
    roles: &RoleMap,
) -> Result<Vec<MotionsFile<'f>>, LoadError> {
    let airborne = [("rising", &roles.rising), ("falling", &roles.falling), ("landing", &roles.landing)];
    let named = std::iter::once(("idle", &roles.idle))
        .chain(roles.gaits.iter().map(|gait| ("gait", gait)))
        .chain(airborne.iter().filter_map(|(role, airborne)| match airborne {
            Airborne::Clip(name) => Some((*role, name)),
            Airborne::Hold => None,
        }))
        .chain([("breaking", &roles.breaking), ("placing", &roles.placing)]);
    let mut read: Vec<MotionsFile<'f>> = Vec::new();
    for (role, name) in named {
        if read.iter().any(|file| file.id == name.motions) {
            continue;
        }
        let Some((id, path)) = files.motions.iter().find(|(id, _)| *id == name.motions) else {
            return Err(LoadError(format!(
                "doll {}: role {role}'s clip {name} names motions {}, which no motions file of the doll's rig is",
                files.name, name.motions
            )));
        };
        let motions: raw::Motions = files::json(path, &files::text(path)?)?;
        if motions.rig.id != rig.id || motions.rig.revision != rig.revision {
            return Err(at(
                path,
                format_args!(
                    "poses rig {} revision {}, not the doll's {} revision {}",
                    motions.rig.id, motions.rig.revision, rig.id, rig.revision
                ),
            ));
        }
        read.push(MotionsFile { id, path, motions });
    }
    Ok(read)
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
    let motions = read_motions(files, rig, roles)?;
    // The clip `role` names, its file, and the kind it names.
    let clip = |role: &str, name: &ClipName| -> Result<(&Path, &str, Option<String>), LoadError> {
        let file = motions.iter().find(|file| file.id == name.motions).expect("every named file is read");
        let Some(text) = file.motions.clips.get(&name.clip) else {
            return Err(role_error(file.path, role, name, "no such clip"));
        };
        let kind: raw::ClipKind = files::json(file.path, text.get())?;
        Ok((file.path, text.get(), kind.kind))
    };
    let pose_raw = |role: &str, name: &ClipName| -> Result<(&Path, raw::PoseClip), LoadError> {
        let (path, text, kind) = clip(role, name)?;
        if kind.as_deref() != Some(POSE_KIND) {
            return Err(role_error(path, role, name, format_args!("not a {POSE_KIND} clip")));
        }
        Ok((path, files::json(path, text)?))
    };
    let resolve = |path: &Path, role: &str, name: &ClipName, raw: &raw::PoseClip| {
        resolve_pose_clip(arena, body, raw, &name.to_string()).map_err(|error| role_error(path, role, name, error))
    };
    let pose = |role: &str, name: &ClipName| -> Result<PoseClip<'a>, LoadError> {
        let (path, raw) = pose_raw(role, name)?;
        resolve(path, role, name, &raw)
    };
    let airborne = |role: &str, airborne: &Airborne| match airborne {
        Airborne::Clip(name) => pose(role, name).map(Some),
        Airborne::Hold => Ok(None),
    };
    let idle = {
        let (role, name) = ("idle", &roles.idle);
        let (path, text, kind) = clip(role, name)?;
        if let Some(kind) = kind {
            return Err(role_error(path, role, name, format_args!("a {kind} clip, not a stance")));
        }
        let raw: raw::Stance = files::json(path, text)?;
        resolve_stance(arena, body, &raw).map_err(|error| role_error(path, role, name, error))?
    };
    let gaits = arena.collect(roles.gaits.iter(), |name| {
        let role = "gait";
        let (path, raw) = pose_raw(role, name)?;
        let (Some(speed), Some(stride), Some(cycles), true) =
            (raw.speed_metres_per_second, raw.stride_metres, raw.cycles, raw.looping)
        else {
            return Err(role_error(
                path,
                role,
                name,
                "no gait: a gait loops and states its speedMetresPerSecond, strideMetres and cycles",
            ));
        };
        let checked = |what: &str, value| positive(what, value).map_err(|error| role_error(path, role, name, error));
        Ok(Gait {
            speed_metres_per_second: checked("speedMetresPerSecond", speed)?,
            stride_metres: checked("strideMetres", stride)?,
            gait_period: TAU * checked("cycles", cycles)?,
            clip: resolve(path, role, name, &raw)?,
        })
    })?;
    Ok(DollClips {
        idle,
        gaits,
        rising: airborne("rising", &roles.rising)?,
        falling: airborne("falling", &roles.falling)?,
        landing: airborne("landing", &roles.landing)?,
        breaking: pose("breaking", &roles.breaking)?,
        placing: pose("placing", &roles.placing)?,
    })
}
