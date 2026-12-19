//! A doll (D-L5Z3CAXLHO5IQNRE): skelly-assets' part models seated on a rig of its own and posed by the motions
//! files that name that rig, loaded from the pinned release into the content block. The rig's bones keep the
//! mob body's shape (`rig::Body`), so a doll's clips resolve into the mob clips' frames and `pose` samples and
//! poses both alike: a frame turns each bone about its head in rest-world axes, parents first, as skelly-assets'
//! `site/kinematics.mjs#boneTransforms` poses the doll. What a doll adds is each bone's bind, its eye, and the
//! clips its roles name.
//!
//! The roles are the core's, since a mechanism reads them; which clip plays each, and how the locomotion layers
//! are tuned, is handed in as the kind's `DollContent`. Only the clips the map names are read and kept. Every
//! fault is an error at load naming its file.

use std::fmt;
use std::path::Path;

use serde::Deserialize;

pub use crate::content::{
    ActionAimContent, ActionContent, Airborne, ClipName, DollContent, FirstPersonContent, LowerBodyContent,
    PITCH_SHARES_PERCENT, PitchContent, PitchSharesContent, RoleMap, RoleMapFields,
};

use super::arena::Arena;
use super::compose;
use super::files::{self, at};
use super::manifest::DollFiles;
use super::math::{IDENTITY_Q, Quat, Vec3, mul_mv, quat_to_mat};
use super::motion::Support;
use super::pose::{BoneXform, forward_kinematics};
use super::raw;
use super::rig::{
    Body, Extent, LoadError, Look, PoseClip, PoseRef, Stance, positive, resolve_bone, resolve_pose_clip, resolve_stance,
};
use super::rigs::MAX_BONES;
use crate::build::BuildKind;
use crate::content::{MAX_TICK_HZ, within};
use crate::protocol::LONGEST_BUILD_CLIP_SECONDS;

/// The revision of skelly-assets' doll rig format this reader is written for. Another revision may move or
/// rename what is read here, so it is an error at load, not a guess.
pub const RIG_REVISION: u32 = 15;

/// The name, in a doll's manifest entry, of the part that holds the eyes.
const BUST: &str = "bust";
/// The bone the eye is seated on, which carries the bust's head.
const HEAD_BONE: &str = "head";
/// The bust's anchors whose midpoint is the eye, until skelly-assets exports the eye with the rig (its issue 499).
const EYE_ANCHORS: [&str; 2] = ["eye_left", "eye_right"];
/// The kind of clip a `PoseClip` is read from; a stance names none.
const POSE_KIND: &str = "pose";
/// How far a doll kind's eye height may lie from the doll's standing eye, in metres: a limit of the first-person
/// view, which looks out from the kind's eye height over the posed doll's own eye (D-2A5WZM4ZFZPHHUAU),
/// so the two must agree for every content set, not only the base set.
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

/// The rig: its bones in the mob body's shape, whose joints say which twist last (`rig::Joint::pronates`), and what a
/// doll's bone adds, indexed alike.
#[derive(Clone, Copy)]
pub struct DollRig<'a> {
    pub body: Body<'a>,
    pub binds: &'a [Bind<'a>],
}

/// Where the doll sees from: a point of the doll's model frame at rest, carried by a bone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    pub bone: usize,
    pub at: Vec3,
}

/// A gait's clip and the pace it was drawn for, checked as a mob's walk is (`rigs::Kind`).
#[derive(Clone, Copy)]
pub struct Gait<'a> {
    pub clip: PoseClip<'a>,
    pub speed_metres_per_second: f64,
    /// Metres covered over one span of the clip, which one turn of the doll's gait phase plays.
    pub stride_metres: f64,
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

/// The neighbouring speed-authored gaits, clamped to an endpoint outside their range.
#[derive(Clone, Copy)]
pub struct GaitBlend<'a> {
    pub lower: Gait<'a>,
    pub upper: Gait<'a>,
    pub weight: f64,
}

impl GaitBlend<'_> {
    pub fn stride_metres(self) -> f64 {
        self.lower.stride_metres * (1.0 - self.weight) + self.upper.stride_metres * self.weight
    }
}

impl<'a> DollClips<'a> {
    /// The clip the airborne pose plays for `support`: rising, falling, or landing once grounded; `None` where the
    /// role holds, and the idle stands in.
    pub fn airborne(&self, support: Support) -> Option<PoseClip<'a>> {
        match support {
            Support::Rising => self.rising,
            Support::Falling => self.falling,
            Support::Grounded => self.landing,
        }
    }

    /// The clip a build of `kind` plays, once.
    pub const fn action(&self, kind: BuildKind) -> &PoseClip<'a> {
        match kind {
            BuildKind::Break => &self.breaking,
            BuildKind::Place => &self.placing,
        }
    }

    /// Loading guarantees nonempty, strictly speed-ordered gaits; no search or fallback by clip name.
    pub fn gait_blend(&self, speed: f64) -> GaitBlend<'a> {
        let last = self.gaits.len() - 1;
        let upper = self.gaits.partition_point(|gait| gait.speed_metres_per_second < speed).min(last);
        let lower = upper.saturating_sub(1);
        let (lower, upper) = (self.gaits[lower], self.gaits[upper]);
        let width = upper.speed_metres_per_second - lower.speed_metres_per_second;
        let weight = if width > 0.0 { ((speed - lower.speed_metres_per_second) / width).clamp(0.0, 1.0) } else { 0.0 };
        GaitBlend { lower, upper, weight }
    }
}

/// How the doll's pose fades off the ground and back (`AirborneContent`), in the units the pump fades it in;
/// which clip it fades to is the airborne roles' (`Airborne`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AirborneFade {
    /// Seconds the pose takes to fade into the airborne pose, and out of it on landing.
    pub seconds: f64,
}

/// How the legs follow travel off the facing (`LowerBodyContent`), in the units the pump turns them in: a limited,
/// rate-bounded turn, as a mob's look is (`rig::Look`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LowerBody {
    /// The bone that turns back, a child of the rig's root, whose twist allows `yaw_limit`.
    pub counter_bone: usize,
    /// Radians either side of the facing.
    pub yaw_limit: f64,
    /// Radians a second.
    pub turn_rate: f64,
}

/// How the upper body bends to the pitch (`PitchContent`): looking up and looking down each by their own shares.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pitch<'a> {
    pub up: &'a [PitchShare],
    pub down: &'a [PitchShare],
}

impl<'a> Pitch<'a> {
    /// The shares that bend `pitch` radians: up's above level, down's below. Level bends nothing either way.
    pub fn shares(&self, pitch: f64) -> &'a [PitchShare] {
        if pitch >= 0.0 { self.up } else { self.down }
    }
}

/// A bone's part of one direction's pitch (`PitchSharesContent`): a framed joint that its limits hold.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PitchShare {
    pub bone: usize,
    /// The fraction of the pitch it bends, 0 to 1; a direction's shares make 1.
    pub share: f64,
}

/// How a build plays over the walk (`ActionContent`), in the units the composer plays it in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Action<'a> {
    /// The bone the layer poses, below the rig's root, with every bone below it.
    pub bone: usize,
    /// For each bone of the rig, whether the layer poses it: `bone` and its descendants.
    pub posed: &'a [bool],
    /// Seconds the layer takes to fade in at the clip's start, and out before its end; both fit every action clip.
    pub fade_seconds: f64,
    /// The striking shoulder of the breaking and placing clips, each a bone the layer poses.
    pub aim_breaking: usize,
    pub aim_placing: usize,
    /// Radians above level past which a steeper look aims the strike no higher.
    pub aim_up_limit: f64,
}

impl Action<'_> {
    /// The striking shoulder of a build of `kind`.
    pub const fn aim(&self, kind: BuildKind) -> usize {
        match kind {
            BuildKind::Break => self.aim_breaking,
            BuildKind::Place => self.aim_placing,
        }
    }

    /// How much of the pose a clip of `span` seconds takes `played` into it: faded in from its start, out to its end,
    /// and none past it; one cut short fades out from what it took at the cut, over the same fade.
    pub fn weight(&self, played: compose::Action, span: f64) -> f64 {
        let at = |seconds: f64| (seconds.min(span - seconds) / self.fade_seconds).clamp(0.0, 1.0);
        let playing = at(played.seconds);
        match played.cut {
            None => playing,
            Some(cut) => playing.min(at(cut) * (1.0 - (played.seconds - cut) / self.fade_seconds).clamp(0.0, 1.0)),
        }
    }

    /// Seconds into `played`, of a clip of `span` seconds, at which it ends: the clip's end, or a fade past its cut.
    pub fn end(&self, played: compose::Action, span: f64) -> f64 {
        played.cut.map_or(span, |cut| span.min(cut + self.fade_seconds))
    }
}

/// How the doll is drawn seen from its own eyes (`FirstPersonContent`): for each bone of the rig, whether it is
/// collapsed to its joint, the eye's bone and every bone below a hidden one among them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FirstPerson<'a> {
    pub hidden: &'a [bool],
}

#[derive(Clone, Copy)]
pub struct Doll<'a> {
    pub name: &'a str,
    /// The part models by their id, in the order of `DollFiles::parts`, which `Bind::model` indexes.
    pub parts: &'a [&'a str],
    pub rig: DollRig<'a>,
    pub eye: Eye,
    pub clips: DollClips<'a>,
    pub airborne_fade: AirborneFade,
    pub lower_body: LowerBody,
    /// How the upper body bends to the pitch.
    pub pitch: Pitch<'a>,
    /// How a build plays over the walk.
    pub action: Action<'a>,
    /// How it is drawn seen from its own eyes.
    pub first_person: FirstPerson<'a>,
}

impl<'a> Doll<'a> {
    /// Loads the doll of `files` into `arena`, with the clips and tuning `doll_content` names.
    pub fn load(arena: &Arena<'a>, files: &DollFiles, doll_content: &DollContent) -> Result<Self, LoadError> {
        let text = files::text(&files.rig)?;
        let rig: raw::DollRig = files::json(&files.rig, &text)?;
        let parts = arena.collect(files.parts.iter(), |part| arena.str(&part.model))?;
        let resolved = resolve_rig(arena, &files.rig, &rig, parts)?;
        let eye = read_eye(files, &rig, parts, &resolved)?;
        let clips = read_clips(arena, files, &rig, &resolved.body, &doll_content.clips)?;
        let lower_body = read_lower_body(files, &resolved.body, &doll_content.lower_body)?;
        let pitch = read_pitch(arena, files, &resolved.body, &doll_content.pitch)?;
        let action = read_action(arena, files, &resolved.body, &clips, &doll_content.action)?;
        let first_person = read_first_person(arena, files, &resolved.body, eye, &doll_content.first_person)?;
        Ok(Self {
            name: arena.str(&files.name)?,
            parts,
            rig: resolved,
            eye,
            clips,
            airborne_fade: AirborneFade { seconds: f64::from(doll_content.airborne.fade_ms) / 1000.0 },
            lower_body,
            pitch,
            action,
            first_person,
        })
    }

    /// The bytes `load` places for `files` and `doll_content`.
    pub fn footprint(files: &DollFiles, doll_content: &DollContent) -> Result<usize, LoadError> {
        Arena::measure(|arena| Doll::load(arena, files, doll_content).map(drop))
    }

    /// How high the eye stands above the ground in the idle's base frame, which stands the doll on its soles.
    pub fn standing_eye_height(&self) -> f64 {
        let mut bones = vec![BoneXform::IDENTITY; self.rig.body.bones.len()];
        self.eye_in(self.clips.idle.base.pose(), &mut bones)[1]
    }

    /// Fails with the reason unless `eye_height`, actor kind `kind`'s, lies within `EYE_SLACK_METRES` of the standing eye.
    pub fn validate_eye_height(&self, kind: &str, eye_height: f64) -> Result<(), LoadError> {
        let standing = self.standing_eye_height();
        if (eye_height - standing).abs() <= EYE_SLACK_METRES {
            return Ok(());
        }
        // To a tenth of a millimetre, every height alike: the kind's is read as an f32, so its own digits would
        // not show.
        let off = (eye_height - standing).abs();
        Err(LoadError::unusable(format!(
            "actor kind {kind}: its eye_height {eye_height:.4} m is {off:.4} m from doll {}'s standing eye at \
             {standing:.4} m, more than the {EYE_SLACK_METRES} m they may differ by",
            self.name
        )))
    }

    /// Where the eye is in `pose`, `bones` being room for the rig's bone transforms.
    pub fn eye_in(&self, pose: PoseRef<'_>, bones: &mut [BoneXform]) -> Vec3 {
        forward_kinematics(&self.rig.body, pose.root, pose.rot, bones);
        self.posed_eye(bones)
    }

    /// Where the eye is in the doll's frame, posed by `bones`, its bones' transforms.
    pub fn posed_eye(&self, bones: &[BoneXform]) -> Vec3 {
        bones[self.eye.bone].apply(&self.eye.at)
    }

    /// Collapses each bone the first person hides to its joint as `bones` pose it: every point it carries lands on
    /// that one point, so its triangles have no area and nothing of it is drawn.
    pub fn hide_for_first_person(&self, bones: &mut [BoneXform]) {
        for ((bone, xform), _) in self
            .rig
            .body
            .bones
            .iter()
            .zip(bones.iter_mut())
            .zip(self.first_person.hidden)
            .filter(|(_, hidden)| **hidden)
        {
            *xform = BoneXform { r: [0.0; 9], t: xform.apply(&bone.head) };
        }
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
    within("bones", rig.bones.len(), MAX_BONES).map_err(|why| at(path, why))?;
    let names = arena.collect(rig.bones.iter(), |bone| arena.str(&bone.id))?;
    let bones = arena.collect(rig.bones.iter().enumerate(), |(index, bone)| {
        let joint = Some((&bone.frame, &bone.limits));
        resolve_bone(names, index, &bone.id, bone.parent.as_deref(), bone.head, joint, bone.pronates)
            .map_err(|error| at(path, error))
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
        // A doll's frames stand it on the ground, so it has no extents to fit; it bends to its pitch
        // (`Doll::pitch`) and turns its head to the look (`DollInput::head_yaw`), not by the mob's look.
        body: Body { names, bones, extents: &[], head, look: Look::default() },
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

/// The lower body's counter bone found in `body`, a child of its root whose twist allows the turn: the counter
/// turn is about the vertical, which in an upright figure is the bone's twist.
fn read_lower_body(files: &DollFiles, body: &Body<'_>, content: &LowerBodyContent) -> Result<LowerBody, LoadError> {
    let name = &content.counter_bone;
    let fault = |why: fmt::Arguments<'_>| {
        at(&files.rig, format_args!("doll {}: lower_body.counter_bone {name}: {why}", files.name))
    };
    let Some(counter_bone) = body.bone_index(name) else {
        return Err(fault(format_args!("no bone of the rig")));
    };
    let bone = body.bones[counter_bone];
    if bone.parent.is_none_or(|parent| body.bones[parent].parent.is_some()) {
        return Err(fault(format_args!("not a child of the rig's root")));
    }
    let Some(joint) = bone.joint else {
        return Err(fault(format_args!("states no joint limits")));
    };
    let yaw_limit = f64::from(content.yaw_limit_degrees);
    let [least_twist, most_twist] = joint.twist;
    if yaw_limit > -least_twist || yaw_limit > most_twist {
        return Err(fault(format_args!(
            "twists {least_twist} to {most_twist} degrees, short of lower_body.yaw_limit_degrees {yaw_limit}"
        )));
    }
    Ok(LowerBody {
        counter_bone,
        yaw_limit: yaw_limit.to_radians(),
        turn_rate: f64::from(content.turn_rate_degrees_per_second).to_radians(),
    })
}

/// The pitch's bones found in the rig, up's and down's: each a framed joint whose limits hold it.
fn read_pitch<'a>(
    arena: &Arena<'a>,
    files: &DollFiles,
    body: &Body<'_>,
    content: &PitchContent,
) -> Result<Pitch<'a>, LoadError> {
    Ok(Pitch {
        up: read_pitch_shares(arena, files, body, "up", &content.up)?,
        down: read_pitch_shares(arena, files, body, "down", &content.down)?,
    })
}

/// One direction's pitch bones found in the rig, as `read_pitch` holds them.
fn read_pitch_shares<'a>(
    arena: &Arena<'a>,
    files: &DollFiles,
    body: &Body<'_>,
    direction: &str,
    content: &PitchSharesContent,
) -> Result<&'a [PitchShare], LoadError> {
    arena.collect(content.share_percent.iter(), |(name, &percent)| {
        let fault = |why: &str| {
            at(&files.rig, format_args!("doll {}: pitch.{direction}.share_percent.{name}: {why}", files.name))
        };
        let Some(bone) = body.bone_index(name) else {
            return Err(fault("no bone of the rig"));
        };
        if body.bones[bone].joint.is_none() {
            return Err(fault("states no joint limits"));
        }
        Ok(PitchShare { bone, share: f64::from(percent) / f64::from(PITCH_SHARES_PERCENT) })
    })
}

/// Whether `bone` is `ancestor` or below it in `body`.
fn is_at_or_below(body: &Body<'_>, bone: usize, ancestor: usize) -> bool {
    let mut at = Some(bone);
    while let Some(here) = at {
        if here == ancestor {
            return true;
        }
        at = body.bones[here].parent;
    }
    false
}

/// The action layer found in the rig: its bone below the root, so the legs walk on under it, the bones it poses,
/// each role's aim among them, and a fade that both ends of each action clip have room for.
fn read_action<'a>(
    arena: &Arena<'a>,
    files: &DollFiles,
    body: &Body<'_>,
    clips: &DollClips<'_>,
    content: &ActionContent,
) -> Result<Action<'a>, LoadError> {
    let fault = |field: &str, why: fmt::Arguments<'_>| {
        at(&files.rig, format_args!("doll {}: action.{field}: {why}", files.name))
    };
    let name = &content.bone;
    let Some(bone) = body.bone_index(name) else {
        return Err(fault("bone", format_args!("{name} is no bone of the rig")));
    };
    if body.bones[bone].parent.is_none() {
        return Err(fault("bone", format_args!("{name} is the rig's root, which would pose the legs too")));
    }
    let posed = arena.collect(0..body.bones.len(), |at| Ok::<_, LoadError>(is_at_or_below(body, at, bone)))?;
    let ActionAimContent { breaking, placing, up_limit_degrees } = &content.aim;
    let aim = |role: &str, name: &str| {
        let field = format!("aim.{role}");
        match body.bone_index(name) {
            None => Err(fault(&field, format_args!("{name} is no bone of the rig"))),
            Some(aim) if !posed[aim] => Err(fault(&field, format_args!("{name} is not posed by the layer's bone"))),
            Some(aim) if body.bones[aim].joint.is_none() => {
                Err(fault(&field, format_args!("{name} states no joint limits")))
            }
            Some(aim) => Ok(aim),
        }
    };
    let fade_seconds = f64::from(content.fade_ms) / 1000.0;
    for (role, clip) in [("breaking", &clips.breaking), ("placing", &clips.placing)] {
        if 2.0 * fade_seconds > clip.span {
            return Err(fault(
                "fade_ms",
                format_args!("{} ms in and out is longer than role {role}'s clip of {} s", content.fade_ms, clip.span),
            ));
        }
    }
    Ok(Action {
        bone,
        posed,
        fade_seconds,
        aim_breaking: aim("breaking", breaking)?,
        aim_placing: aim("placing", placing)?,
        aim_up_limit: f64::from(*up_limit_degrees).to_radians(),
    })
}

/// The first person's hidden bones found in the rig: each named a bone of it, the eye's bone among them, and every
/// bone below a hidden one hidden too, as a bone left drawn under a collapsed one would hang in the air.
fn read_first_person<'a>(
    arena: &Arena<'a>,
    files: &DollFiles,
    body: &Body<'_>,
    eye: Eye,
    content: &FirstPersonContent,
) -> Result<FirstPerson<'a>, LoadError> {
    let fault =
        |why: fmt::Arguments<'_>| at(&files.rig, format_args!("doll {}: first_person.hides: {why}", files.name));
    let mut named = Vec::with_capacity(content.hides.len());
    for name in &content.hides {
        let Some(bone) = body.bone_index(name) else {
            return Err(fault(format_args!("{name} is no bone of the rig")));
        };
        named.push(bone);
    }
    let hidden = arena.collect(0..body.bones.len(), |bone| Ok::<_, LoadError>(named.contains(&bone)))?;
    if !hidden[eye.bone] {
        let name = body.names[eye.bone];
        return Err(fault(format_args!("the eye's bone {name} is not among them, so the eye would look out of it")));
    }
    if let Some((bone, parent)) =
        body.bones.iter().enumerate().find_map(|(bone, of)| {
            of.parent.filter(|parent| hidden[*parent] && !hidden[bone]).map(|parent| (bone, parent))
        })
    {
        let (bone, parent) = (body.names[bone], body.names[parent]);
        return Err(fault(format_args!("{bone} is not among them, below {parent}, which is")));
    }
    Ok(FirstPerson { hidden })
}

/// A motions file a role names, read once.
struct MotionsFile<'f> {
    id: &'f str,
    path: &'f Path,
    motions: raw::Motions,
}

/// An error about the clip `name` that `role` plays, in the file at `path`: the file's fault, in
/// the clip's values.
fn role_error(path: &Path, role: &str, name: &ClipName, why: impl fmt::Display) -> LoadError {
    at(path, format_args!("role {role}'s clip {}: {why}", name.clip))
}

/// An error about the clip `name` that `role` plays, in the file at `path`: the shared content's
/// fault, which names a clip the file has not, or one of another kind than the role plays. The
/// server is told the file by its motions id in the content, not by where it lies.
fn role_unusable(path: &Path, role: &str, name: &ClipName, why: impl fmt::Display) -> LoadError {
    let told = format!("motions {}: role {role}'s clip {}: {why}", name.motions, name.clip);
    LoadError::Unusable { why: role_error(path, role, name, why).why().to_owned(), told }
}

/// `clip`, which `role` plays for a build, if it ends before the build's age saturates at the fastest tick rate.
fn told_whole<'a>(path: &Path, role: &str, name: &ClipName, clip: PoseClip<'a>) -> Result<PoseClip<'a>, LoadError> {
    if clip.span > LONGEST_BUILD_CLIP_SECONDS {
        return Err(role_unusable(
            path,
            role,
            name,
            format_args!(
                "a clip of {} s, longer than the {LONGEST_BUILD_CLIP_SECONDS} s a build's age is told for at the \
                 fastest tick rate, {MAX_TICK_HZ} Hz",
                clip.span
            ),
        ));
    }
    Ok(clip)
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
            return Err(LoadError::unusable(format!(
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
    let motions = read_motions(files, rig, roles)?;
    // The clip `role` names, its file, and the kind it names.
    let clip = |role: &str, name: &ClipName| -> Result<(&Path, &str, Option<String>), LoadError> {
        let file = motions.iter().find(|file| file.id == name.motions).expect("every named file is read");
        let Some(text) = file.motions.clips.get(&name.clip) else {
            return Err(role_unusable(file.path, role, name, "no such clip"));
        };
        let kind: raw::ClipKind = files::json(file.path, text.get())?;
        Ok((file.path, text.get(), kind.kind))
    };
    let pose_raw = |role: &str, name: &ClipName| -> Result<(&Path, raw::PoseClip), LoadError> {
        let (path, text, kind) = clip(role, name)?;
        if kind.as_deref() != Some(POSE_KIND) {
            return Err(role_unusable(path, role, name, format_args!("not a {POSE_KIND} clip")));
        }
        Ok((path, files::json(path, text)?))
    };
    let resolve = |path: &Path, role: &str, name: &ClipName, raw: &raw::PoseClip| {
        resolve_pose_clip(arena, body, raw, &name.to_string()).map_err(|error| role_error(path, role, name, error))
    };
    // An action clip plays once from the moment its build took effect, as long as its age is told: a longer one
    // would be cut short where the age saturates.
    let action = |role: &str, name: &ClipName| -> Result<PoseClip<'a>, LoadError> {
        let (path, raw) = pose_raw(role, name)?;
        if raw.looping {
            return Err(role_unusable(path, role, name, "a looping clip, where a build plays once"));
        }
        resolve(path, role, name, &raw).and_then(|clip| told_whole(path, role, name, clip))
    };
    // An airborne clip plays once from the moment its stage starts, and holds its last frame.
    let airborne = |role: &str, airborne: &Airborne| match airborne {
        Airborne::Clip(name) => {
            let (path, raw) = pose_raw(role, name)?;
            if raw.looping {
                return Err(role_unusable(path, role, name, "a looping clip, where an airborne role plays once"));
            }
            resolve(path, role, name, &raw).map(Some)
        }
        Airborne::Hold => Ok(None),
    };
    let idle = {
        let (role, name) = ("idle", &roles.idle);
        let (path, text, kind) = clip(role, name)?;
        if let Some(kind) = kind {
            return Err(role_unusable(path, role, name, format_args!("a {kind} clip, not a stance")));
        }
        let raw: raw::Stance = files::json(path, text)?;
        resolve_stance(arena, body, &raw).map_err(|error| role_error(path, role, name, error))?
    };
    let mut previous_speed = 0.0;
    let gaits = arena.collect(roles.gaits.iter(), |name| {
        let role = "gait";
        let (path, raw) = pose_raw(role, name)?;
        let (Some(speed), Some(stride), Some(cycles), true) =
            (raw.speed_metres_per_second, raw.stride_metres, raw.cycles, raw.looping)
        else {
            return Err(role_unusable(
                path,
                role,
                name,
                "no gait: a gait loops and states its speedMetresPerSecond, strideMetres and cycles",
            ));
        };
        let checked = |what: &str, value| positive(what, value).map_err(|error| role_error(path, role, name, error));
        let speed = checked("speedMetresPerSecond", speed)?;
        if speed <= previous_speed {
            // The roles list the gaits, so their order is the shared content's.
            return Err(role_unusable(path, role, name, "gait speeds must be distinct and strictly increasing"));
        }
        previous_speed = speed;
        // The doll's phase turns once over a gait's whole span and every gait plays at that one phase, so a gait
        // is one cycle: two would put one gait's left step on another's right.
        if cycles.to_bits() != 1f64.to_bits() {
            return Err(role_error(
                path,
                role,
                name,
                format_args!("cycles {cycles}, where a doll's gait is one cycle"),
            ));
        }
        Ok(Gait {
            speed_metres_per_second: speed,
            stride_metres: checked("strideMetres", stride)?,
            clip: resolve(path, role, name, &raw)?,
        })
    })?;
    Ok(DollClips {
        idle,
        gaits,
        rising: airborne("rising", &roles.rising)?,
        falling: airborne("falling", &roles.falling)?,
        landing: airborne("landing", &roles.landing)?,
        breaking: action("breaking", &roles.breaking)?,
        placing: action("placing", &roles.placing)?,
    })
}
