//! A figure's pose from its game inputs. A mob's is layered in skelly's order: the walk cross-faded into the
//! stance idle, then the attack overlay, the head yaw, and the hit flinch. A doll's is its gaits blended by speed
//! into its idle, faded to its airborne pose off the ground, its lower body turned toward travel, its upper body
//! faded to the strike of a build it plays, and bent to its pitch, the striking shoulder taking what the pitch's
//! bones below it leave. Poses are in the actor's own frame, facing +z; `yaw_of` is the turn that puts it into the
//! world.

use std::f64::consts::PI;

use super::arena::{Arena, Full};
use super::doll::Doll;
use super::layers::{
    FitScratch, GROUND_SMOOTHING, apply_bend, apply_head_yaw, apply_motion, apply_overlay, ground_offset, held,
    joint_angles,
};
use super::math::{IDENTITY, Mat3, Vec3, clamp, mat_to_quat, mul_mm, quat_to_mat, rot_x, rot_y, slerp, transpose};
use super::motion::Support;
use super::pose::{BoneXform, blend, forward_kinematics, sample_clip};
use super::rig::{Body, Humanoid, OverlayClip, Pose, PoseRef};
use super::rigs::Figure;
use crate::build::BuildKind;

/// What the game says about one actor this frame: what every figure reads, and what its own figure adds.
#[derive(Clone, Debug, PartialEq)]
pub struct ActorInput {
    pub common: CommonInput,
    pub figure: FigureInput,
}

/// What every figure reads.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CommonInput {
    /// The actor's spawn seed, stable for it; it also picks a mob's flinch side. Without one, `seed`
    /// drives the idle.
    pub id: Option<u32>,
    pub seed: f64,
    /// Metres a second over the ground.
    pub speed: f64,
    pub idle_time: Option<f64>,
}

/// What a figure adds to the input, the figure's own.
#[derive(Clone, Debug, PartialEq)]
pub enum FigureInput {
    Mob(MobInput),
    Doll(DollInput),
}

/// A mob's walk, actions, stance and look.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MobInput {
    /// Radians of the walk's gait phase, wrapping at its period.
    pub gait_phase: f64,
    pub chasing: bool,
    pub attack_windup: f64,
    pub attack_windup_seconds: f64,
    /// A persisted cooldown phase, which drives the attack clip even after the wind-up is cancelled.
    pub attack_wait: Option<f64>,
    pub attack_cooldown: Option<f64>,
    /// Slack (0) to aggravated (1); omitted, the target for what the actor is doing.
    pub stance_weight: Option<f64>,
    pub hit_flinch_time: Option<f64>,
    /// Radians.
    pub head_yaw: f64,
}

/// A doll's gait phase, airborne fade, lower-body turn, head turn and pitch; the default is a doll standing as it
/// spawns.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DollInput {
    /// Radians of the gaits' one normalised phase, a turn over a gait clip's span.
    pub gait_phase: f64,
    /// What holds the doll up, and seconds since it last changed: the airborne clip plays from that moment.
    pub support: Support,
    pub stage_seconds: f64,
    /// How far the pose has faded from the ground pose to the airborne one, 0 to 1.
    pub airborne: f64,
    /// Radians the lower body is turned from the facing, toward travel.
    pub lower_body_turn: f64,
    /// Radians the head is turned from the body toward where the player looks, held to the head's joint: the look
    /// less the body's heading, which differ while a climber faces its wall.
    pub head_yaw: f64,
    /// Radians above level the player looks, the server's (`Motion::pitch`).
    pub pitch: f64,
    /// The build it plays, if one is under way.
    pub action: Option<Action>,
}

/// A build a figure plays: what it does, seconds since it took effect, and the seconds into it at which it was cut
/// short, if it was: from there it fades out over the layer's fade, as a build the server refused does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Action {
    pub kind: BuildKind,
    pub seconds: f64,
    pub cut: Option<f64>,
}

impl Action {
    /// A build of `kind`, `seconds` into it, playing on to its clip's end.
    pub const fn playing(kind: BuildKind, seconds: f64) -> Self {
        Self { kind, seconds, cut: None }
    }
}

/// Everything compose needs to work in, placed once for the largest rig it serves and reused for
/// every actor.
pub struct Scratch<'a> {
    pose: &'a mut [Mat3],
    walk: &'a mut [Mat3],
    idle: &'a mut [Mat3],
    root: Vec3,
    fit: FitScratch<'a>,
}

impl<'a> Scratch<'a> {
    pub fn new(arena: &Arena<'a>, bones: usize, extents: usize) -> Result<Self, Full> {
        Ok(Self {
            pose: arena.slice(bones, IDENTITY)?,
            walk: arena.slice(bones, IDENTITY)?,
            idle: arena.slice(bones, IDENTITY)?,
            root: [0.0; 3],
            fit: FitScratch::new(arena, bones, extents)?,
        })
    }

    /// The pose the last compose ended on, for a rig of `bones` bones.
    pub fn pose(&self, bones: usize) -> PoseRef<'_> {
        PoseRef { root: self.root, rot: &self.pose[..bones] }
    }

    pub fn fit(&mut self) -> &mut FitScratch<'a> {
        &mut self.fit
    }
}

/// Seconds since the attack began: from the persisted cooldown when there is one, else from the wind-up.
fn attack_elapsed(input: &MobInput) -> Option<f64> {
    if let (Some(wait), Some(cooldown)) = (input.attack_wait, input.attack_cooldown) {
        return (wait > 0.0).then(|| 0f64.max(cooldown - wait));
    }
    (input.attack_windup > 0.0).then_some(input.attack_windup_seconds - input.attack_windup)
}

/// How far into the attack clip the actor is, if it still is. A wind-up shorter than the clip's `hit_at` ends on
/// the hit, so it starts the clip part way through; a longer one starts it at its beginning, and hits at `hit_at`
/// — the reference's rule, while the actor table holds a longer wind-up back before it gets here.
pub fn attack_clip_time(input: &MobInput, clip: &OverlayClip<'_>) -> Option<f64> {
    let elapsed = attack_elapsed(input)?;
    let hit_at = clip.hit_at.expect("an attack clip states when it hits");
    let time = 0f64.max(hit_at - input.attack_windup_seconds) + elapsed;
    (time <= clip.duration).then_some(time)
}

/// The stance an actor is heading for: aggravated while chasing, winding up or attacking.
pub fn target_stance_weight(input: &MobInput, attack: &OverlayClip<'_>) -> f64 {
    if input.chasing || input.attack_windup > 0.0 || attack_clip_time(input, attack).is_some() { 1.0 } else { 0.0 }
}

const STANCE_CROSSFADE_SECONDS: f64 = 0.5;

/// The stance weight moved toward its target by `dt` seconds of the cross-fade.
pub fn advance_stance_weight(current: f64, target: f64, dt: f64) -> f64 {
    if dt <= 0.0 {
        return current;
    }
    let delta = target - current;
    let max_delta = dt / STANCE_CROSSFADE_SECONDS;
    if delta.abs() <= max_delta + 1e-12 { target } else { current + delta.signum() * max_delta }
}

/// Which way a hit flinch leans, stable per actor: -1 to 1.
pub fn flinch_side_for_id(id: u32) -> f64 {
    let mut h = id ^ 0x5bad_c0de;
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    f64::from(h % 2000) / 1000.0 - 1.0
}

/// The turn about y that puts an actor, which faces +z, onto `facing`.
pub fn yaw_of(facing: Vec3) -> Mat3 {
    rot_y(facing[0].atan2(facing[2]) * 180.0 / PI)
}

/// The cursor of a walk clip: one wrapped span covers `cycles` gait cycles.
fn walk_cursor(gait_phase: f64, cycles: f64) -> f64 {
    ((gait_phase / (2.0 * PI * cycles) % 1.0) + 1.0) % 1.0
}

impl Humanoid<'_> {
    /// The actor's pose: root and a rotation per bone, in `scratch`.
    ///
    /// # Panics
    /// If the rig is larger than `scratch` was placed for.
    pub fn compose_pose<'s>(&self, common: &CommonInput, mob: &MobInput, scratch: &'s mut Scratch<'_>) -> PoseRef<'s> {
        let bones = self.body.bones.len();
        let Scratch { pose, walk, idle, root, fit } = scratch;
        let mut pose = Pose { root: *root, rot: &mut pose[..bones] };
        let mut walk = Pose { root: [0.0; 3], rot: &mut walk[..bones] };
        let mut idle = Pose { root: [0.0; 3], rot: &mut idle[..bones] };
        let stance_weight = mob.stance_weight.unwrap_or_else(|| target_stance_weight(mob, &self.attack));
        if common.speed <= 0.0 {
            // A standing actor's idle is its pose.
            self.idle_pose(common, stance_weight, &mut pose);
        } else {
            // A walking one blends the walk into the idle; one walking at full weight never reads the idle.
            let clip = &self.walk;
            sample_clip(clip, walk_cursor(mob.gait_phase, clip.cycles.expect("a walk clip needs cycles")), &mut walk);
            walk.root[1] = ground_offset(&self.body, walk.rot, GROUND_SMOOTHING, fit);
            let idle_blend_speed = clip.idle_blend_speed.expect("a standing walk needs idleBlendSpeed");
            let idle_weight = clamp(1.0 - common.speed / idle_blend_speed, 0.0, 1.0);
            if idle_weight > 0.0 {
                self.idle_pose(common, stance_weight, &mut idle);
            }
            blend(walk.as_ref(), idle.as_ref(), idle_weight, &mut pose);
        }
        if let Some(time) = attack_clip_time(mob, &self.attack) {
            apply_overlay(&self.body, &self.attack, &mut pose, time, 0.0, fit);
        }
        apply_head_yaw(&self.body, &mut pose, mob.head_yaw);
        if let Some(time) = mob.hit_flinch_time {
            apply_overlay(&self.body, &self.flinch, &mut pose, time, flinch_side_for_id(common.id.unwrap_or(0)), fit);
        }
        *root = pose.root;
        PoseRef { root: *root, rot: pose.rot }
    }

    /// The stance idle: the slack and aggravated bases blended, with the chosen stance's oscillators on top.
    fn idle_pose(&self, common: &CommonInput, stance_weight: f64, out: &mut Pose<'_>) {
        blend(self.slack.base.pose(), self.aggravated.base.pose(), stance_weight, out);
        let stance = if stance_weight < 0.5 { &self.slack } else { &self.aggravated };
        let seed = common.id.map_or(common.seed, f64::from);
        apply_motion(stance.motion, out, common.idle_time.unwrap_or(0.0), seed);
    }

    /// Composes the actor and writes every bone's rigid transform, in body order, to `out`.
    pub fn compose(&self, common: &CommonInput, mob: &MobInput, scratch: &mut Scratch<'_>, out: &mut [BoneXform]) {
        let pose = self.compose_pose(common, mob, scratch);
        forward_kinematics(&self.body, pose.root, pose.rot, out);
    }
}

impl Doll<'_> {
    /// The doll's pose: its idle and speed-authored gaits sampled at one normalised phase, the lowest gait's
    /// authored speed being where its blend from the idle completes; faded toward the airborne pose by
    /// `doll.airborne`; its lower body turned by `doll.lower_body_turn`; its upper body faded to the strike of
    /// `doll.action`; its head turned by `doll.head_yaw`, no further than its joint allows, before the pitch bends it
    /// so that it looks up and down the way it faces; bent by `doll.pitch`, each pitch bone its share of looking up or
    /// down and no further than its joint allows; and the strike's shoulder turned by what of the pitch, up to the
    /// strike's upward limit, the bones below it did not take. A mob's attack and flinch do not reach the doll.
    ///
    /// # Panics
    /// If the rig is larger than `scratch` was placed for.
    pub fn compose_pose<'s>(
        &self,
        common: &CommonInput,
        doll: &DollInput,
        scratch: &'s mut Scratch<'_>,
    ) -> PoseRef<'s> {
        let bones = self.rig.body.bones.len();
        let Scratch { pose, walk, idle, root, .. } = scratch;
        let (pose, walk, idle) = (&mut pose[..bones], &mut walk[..bones], &mut idle[..bones]);
        let mut pose = if doll.airborne > 0.0 {
            // The ground pose goes to `idle`, the airborne one to `walk`, and the two blend into `pose`.
            let mut ground = Pose { root: [0.0; 3], rot: &mut *idle };
            self.ground_pose(common, doll.gait_phase, pose, walk, &mut ground);
            let mut airborne = Pose { root: [0.0; 3], rot: &mut *walk };
            match self.clips.airborne(doll.support) {
                Some(clip) => sample_clip(&clip, doll.stage_seconds, &mut airborne),
                None => self.idle_pose(common, &mut airborne),
            }
            let mut out = Pose { root: *root, rot: pose };
            blend(ground.as_ref(), airborne.as_ref(), doll.airborne, &mut out);
            out
        } else {
            let mut out = Pose { root: *root, rot: pose };
            self.ground_pose(common, doll.gait_phase, walk, idle, &mut out);
            out
        };
        if doll.lower_body_turn != 0.0 {
            self.turn_lower_body(&mut pose, doll.lower_body_turn);
        }
        let strike = doll.action.and_then(|action| {
            let weight = self.action.weight(action, self.clips.action(action.kind).span);
            (weight > 0.0).then_some((action, weight))
        });
        // The striking shoulder's turn in the actor's frame before the pitch bends what carries it.
        let shoulder = strike.map(|(action, weight)| {
            self.strike(&mut pose, action, weight, walk);
            let shoulder = self.action.aim(action.kind);
            (shoulder, frame_turn(&self.rig.body, pose.rot, shoulder), weight)
        });
        let head_yaw = self.head_turn(&pose, doll.head_yaw);
        apply_head_yaw(&self.rig.body, &mut pose, head_yaw);
        for share in self.pitch.shares(doll.pitch) {
            apply_bend(&self.rig.body, &mut pose, share.bone, doll.pitch * share.share);
        }
        if let Some((bone, level, weight)) = shoulder {
            self.aim(&mut pose, bone, &level, doll.pitch, weight);
        }
        *root = pose.root;
        PoseRef { root: *root, rot: pose.rot }
    }

    /// `head_yaw` held to what is left of the head's twist in `pose`: a turn far past it, a look behind the body,
    /// would be read back from the turned head as a flip over its other axes, which its limits would then hold to a
    /// head tipped sideways.
    fn head_turn(&self, pose: &Pose<'_>, head_yaw: f64) -> f64 {
        let body = &self.rig.body;
        let Some(joint) = &body.bones[body.head].joint else { return head_yaw };
        let [_, twist, _] = joint_angles(joint, &pose.rot[body.head]);
        head_yaw.clamp((joint.twist[0] - twist).to_radians(), (joint.twist[1] - twist).to_radians())
    }

    /// Composes the actor and writes every bone's rigid transform, in body order, to `out`.
    pub fn compose(&self, common: &CommonInput, doll: &DollInput, scratch: &mut Scratch<'_>, out: &mut [BoneXform]) {
        let pose = self.compose_pose(common, doll, scratch);
        forward_kinematics(&self.rig.body, pose.root, pose.rot, out);
    }

    /// The gaits by speed into the idle at `gait_phase`, `walk` and `idle` being room for two more poses.
    fn ground_pose(
        &self,
        common: &CommonInput,
        gait_phase: f64,
        walk: &mut [Mat3],
        idle: &mut [Mat3],
        out: &mut Pose<'_>,
    ) {
        let cursor = gait_phase / (2.0 * PI);
        let first = &self.clips.gaits[0];
        if common.speed <= 0.0 {
            self.idle_pose(common, out);
        } else if common.speed < first.speed_metres_per_second {
            let mut walk = Pose { root: [0.0; 3], rot: walk };
            let mut idle = Pose { root: [0.0; 3], rot: idle };
            sample_clip(&first.clip, cursor, &mut walk);
            self.idle_pose(common, &mut idle);
            blend(idle.as_ref(), walk.as_ref(), common.speed / first.speed_metres_per_second, out);
        } else {
            let gaits = self.clips.gait_blend(common.speed);
            if gaits.weight <= 0.0 {
                sample_clip(&gaits.lower.clip, cursor, out);
            } else if gaits.weight >= 1.0 {
                sample_clip(&gaits.upper.clip, cursor, out);
            } else {
                let mut lower = Pose { root: [0.0; 3], rot: walk };
                let mut upper = Pose { root: [0.0; 3], rot: idle };
                sample_clip(&gaits.lower.clip, cursor, &mut lower);
                sample_clip(&gaits.upper.clip, cursor, &mut upper);
                blend(lower.as_ref(), upper.as_ref(), gaits.weight, out);
            }
        }
    }

    fn idle_pose(&self, common: &CommonInput, out: &mut Pose<'_>) {
        let idle = &self.clips.idle;
        out.copy_from(idle.base.pose());
        apply_motion(idle.motion, out, common.idle_time.unwrap_or(0.0), common.id.map_or(common.seed, f64::from));
    }

    /// Fades the action layer's bones `weight` of the way to the strike `action.seconds` into its clip, sampled into
    /// `room`. The layer's own bone takes the clip's turn in the actor's frame, whatever the bones under it do, so
    /// the strike keeps the facing over hips turned toward travel or swaying in a gait; the bones above it take
    /// the clip's turns on it.
    fn strike(&self, pose: &mut Pose<'_>, action: Action, weight: f64, room: &mut [Mat3]) {
        let body = &self.rig.body;
        let layer = self.action.bone;
        let mut struck = Pose { root: [0.0; 3], rot: room };
        sample_clip(self.clips.action(action.kind), action.seconds, &mut struck);
        let parent = body.bones[layer].parent.expect("loading holds the action's bone below the root");
        // `held * on = struck` in the actor's frame gives the layer bone's turn on its parent as posed.
        let on = mul_mm(&transpose(&frame_turn(body, pose.rot, parent)), &frame_turn(body, struck.rot, layer));
        for (bone, _) in self.action.posed.iter().enumerate().filter(|(_, posed)| **posed) {
            let target = if bone == layer { on } else { struck.rot[bone] };
            pose.rot[bone] = quat_to_mat(&slerp(&mat_to_quat(&pose.rot[bone]), &mat_to_quat(&target), weight));
        }
    }

    /// Turns the striking `shoulder`, whose turn in the actor's frame was `level` before the pitch bent what carries
    /// it, `weight` of the way to `level` turned by the whole `pitch` radians about the actor's sideways axis, or by
    /// the action's upward limit when the look is steeper: it takes whatever of that the bones below it did not, so
    /// the strike follows the look. Held to its limits.
    fn aim(&self, pose: &mut Pose<'_>, shoulder: usize, level: &Mat3, pitch: f64, weight: f64) {
        let pitch = pitch.min(self.action.aim_up_limit);
        if pitch == 0.0 {
            return;
        }
        let body = &self.rig.body;
        let parent = body.bones[shoulder].parent.expect("loading holds the shoulder below the action's bone");
        // The actor faces +z, so a turn about x by a negative angle lifts what points ahead.
        let looking = mul_mm(&rot_x(-pitch.to_degrees()), level);
        let on = mul_mm(&transpose(&frame_turn(body, pose.rot, parent)), &looking);
        let aimed = slerp(&mat_to_quat(&pose.rot[shoulder]), &mat_to_quat(&on), weight);
        let joint = body.bones[shoulder].joint.as_ref().expect("loading holds the shoulder to be a framed joint");
        pose.rot[shoulder] = held(joint, &quat_to_mat(&aimed));
    }

    /// Turns the whole pose by `radians` about the vertical through the root bone's head, and the counter bone,
    /// the root's child, back by as much in the world, so the legs turn and the body above keeps the facing.
    fn turn_lower_body(&self, pose: &mut Pose<'_>, radians: f64) {
        let counter = self.lower_body.counter_bone;
        let root = self.rig.body.bones[counter].parent.expect("loading holds the counter bone to be the root's child");
        let turn = rot_y(radians.to_degrees());
        // The root bone turns about its head, so its head, and `pose.root` with it, stays where it stands.
        let held = pose.rot[root];
        pose.rot[root] = mul_mm(&turn, &held);
        // The counter bone's world turn `held * counter` is kept: `turn * held * back = held` gives `back`.
        let back = mul_mm(&transpose(&held), &mul_mm(&transpose(&turn), &held));
        pose.rot[counter] = mul_mm(&back, &pose.rot[counter]);
    }
}

/// The turn of `bone` in the actor's frame in a pose of `rot`: its parents' turns and its own, outermost first.
fn frame_turn(body: &Body<'_>, rot: &[Mat3], bone: usize) -> Mat3 {
    let mut turn = rot[bone];
    let mut at = body.bones[bone].parent;
    while let Some(parent) = at {
        turn = mul_mm(&rot[parent], &turn);
        at = body.bones[parent].parent;
    }
    turn
}

impl Figure<'_> {
    /// Composes the actor and writes every bone's rigid transform, in body order, to `out`.
    ///
    /// # Panics
    /// If `input` is another figure's.
    pub fn compose(&self, input: &ActorInput, scratch: &mut Scratch<'_>, out: &mut [BoneXform]) {
        match (self, &input.figure) {
            (Figure::Mob { humanoid, .. }, FigureInput::Mob(mob)) => humanoid.compose(&input.common, mob, scratch, out),
            (Figure::Doll(doll), FigureInput::Doll(state)) => doll.compose(&input.common, state, scratch, out),
            _ => panic!("a figure is composed from its own figure's input"),
        }
    }
}
