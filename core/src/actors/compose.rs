//! A figure's pose from its game inputs. A mob's is layered in skelly's order: the walk cross-faded into the
//! stance idle, then the attack overlay, the head yaw, and the hit flinch. A doll's is its gaits blended by speed
//! into its idle, faded to its airborne pose off the ground, its lower body turned toward travel, its upper body
//! faded to the strike of a build it plays, and bent to its pitch, the striking shoulder taking what the pitch's
//! bones below it leave. Poses are in the actor's own frame, facing +z; `yaw_of` is the turn that puts it into the
//! world.

use std::f64::consts::{PI, TAU};

use super::arena::{Arena, Full};
use super::doll::Doll;
use super::layers::{
    FitScratch, GROUND_SMOOTHING, apply_bend, apply_head_yaw, apply_motion, apply_overlay, apply_overlay_rotations,
    ground_offset, held, joint_angles, phase_for,
};
use super::math::{
    IDENTITY, Mat3, Vec3, clamp, mat_to_quat, mul_mm, mul_mv, quat_to_mat, rot_x, rot_y, slerp, transpose,
};
use super::motion::Support;
use super::pose::{BoneXform, blend, forward_kinematics, sample_clip};
use super::rig::{Body, Humanoid, Idle, MobLowerBody, OverlayClip, Pose, PoseClip, PoseRef, Stance};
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
    /// Radians the lower body is turned from the facing toward drawn travel (0 for figures without `lower_body`).
    pub lower_body_turn: f64,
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

/// Spine counter-turn (radians) for a mob lower-body yaw `radians`: cancels `|a|` up to
/// `yaw_limit`, holds `yaw_limit` up to `PI - yaw_limit`, and ramps linearly back to `0` at `+-PI`
/// so `+180 deg` and `-180 deg` produce the exact same pose with no jump across the back.
pub(super) fn lower_body_unwind(radians: f64, yaw_limit: f64) -> f64 {
    let a = (radians + PI).rem_euclid(TAU) - PI;
    let mag = a.abs();
    mag.min(yaw_limit).min((PI - mag).max(0.0)).copysign(a)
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
        match &self.idle {
            Idle::Stance { slack, aggravated } => {
                let stance_weight = mob.stance_weight.unwrap_or_else(|| target_stance_weight(mob, &self.attack));
                if common.speed <= 0.0 {
                    // A standing actor's idle is its pose.
                    stance_idle_pose(slack, aggravated, common, stance_weight, &mut pose);
                } else {
                    // A walking one blends the walk into the idle; one walking at full weight never reads the idle.
                    let clip = &self.walk;
                    sample_clip(
                        clip,
                        walk_cursor(mob.gait_phase, clip.cycles.expect("a walk clip needs cycles")),
                        &mut walk,
                    );
                    walk.root[1] = ground_offset(&self.body, walk.rot, GROUND_SMOOTHING, fit);
                    let idle_blend_speed = clip.idle_blend_speed.expect("a standing walk needs idleBlendSpeed");
                    let idle_weight = clamp(1.0 - common.speed / idle_blend_speed, 0.0, 1.0);
                    if idle_weight > 0.0 {
                        stance_idle_pose(slack, aggravated, common, stance_weight, &mut idle);
                    }
                    blend(walk.as_ref(), idle.as_ref(), idle_weight, &mut pose);
                }
                if let Some(time) = attack_clip_time(mob, &self.attack) {
                    apply_overlay(&self.body, &self.attack, &mut pose, time, 0.0, fit);
                }
                apply_head_yaw(&self.body, &mut pose, mob.head_yaw);
                if let Some(time) = mob.hit_flinch_time {
                    apply_overlay(
                        &self.body,
                        &self.flinch,
                        &mut pose,
                        time,
                        flinch_side_for_id(common.id.unwrap_or(0)),
                        fit,
                    );
                }
            }
            Idle::Loop(idle_clip) => {
                if common.speed <= 0.0 {
                    loop_idle_pose(idle_clip, common, &mut pose);
                } else {
                    let clip = &self.walk;
                    let idle_blend_speed = clip.idle_blend_speed.expect("a standing walk needs idleBlendSpeed");
                    let idle_weight = clamp(1.0 - common.speed / idle_blend_speed, 0.0, 1.0);
                    let walk_at = walk_cursor(mob.gait_phase, clip.cycles.expect("a walk clip needs cycles"));
                    if idle_weight > 0.0 {
                        sample_clip(clip, walk_at, &mut walk);
                        loop_idle_pose(idle_clip, common, &mut idle);
                        blend(walk.as_ref(), idle.as_ref(), idle_weight, &mut pose);
                    } else {
                        sample_clip(clip, walk_at, &mut pose);
                    }
                }
                let mut drop = 0.0;
                if let Some(time) = attack_clip_time(mob, &self.attack) {
                    drop += apply_overlay_rotations(&self.attack, &mut pose, time, 0.0);
                }
                apply_head_yaw(&self.body, &mut pose, mob.head_yaw);
                if let Some(time) = mob.hit_flinch_time {
                    drop += apply_overlay_rotations(
                        &self.flinch,
                        &mut pose,
                        time,
                        flinch_side_for_id(common.id.unwrap_or(0)),
                    );
                }
                // Fitted once after locomotion, overlays, and head turn, lowered by both layers' drops.
                pose.root[1] = ground_offset(&self.body, pose.rot, GROUND_SMOOTHING, fit) - drop;
            }
        }
        if mob.lower_body_turn != 0.0
            && let Some(lower) = self.lower_body
        {
            self.turn_lower_body(&mut pose, lower, mob.lower_body_turn);
        }
        *root = pose.root;
        PoseRef { root: *root, rot: pose.rot }
    }

    /// Turns the whole pose by `radians` about the vertical through the actor origin `(0, _, 0)`
    /// (leaving `ground_offset` invariant and keeping planted feet fixed in world space when facing
    /// changes under fixed world leg heading), then unwinds `lower.spine` parent-first by
    /// `lower_body_unwind(radians, lower.yaw_limit)` in the actor's frame so chest, arms, and head
    /// stay aimed within `yaw_limit`, follow past it, and match identically at `+-180 deg`.
    fn turn_lower_body(&self, pose: &mut Pose<'_>, lower: MobLowerBody<'_>, radians: f64) {
        let angle = (radians + PI).rem_euclid(TAU) - PI;
        let turn = rot_y(angle.to_degrees());
        let head = self.body.bones[0].head;
        let moved = mul_mv(&turn, &[head[0] + pose.root[0], 0.0, head[2] + pose.root[2]]);
        pose.root[0] = moved[0] - head[0];
        pose.root[2] = moved[2] - head[2];
        pose.rot[0] = mul_mm(&turn, &pose.rot[0]);
        let unwind = lower_body_unwind(angle, lower.yaw_limit);
        if unwind == 0.0 {
            return;
        }
        for share in lower.spine {
            let parent =
                self.body.bones[share.bone].parent.expect("loading holds every lower_body spine bone below the root");
            let parent_world = frame_turn(&self.body, pose.rot, parent);
            let back = rot_y((-unwind * share.share).to_degrees());
            let local = mul_mm(&transpose(&parent_world), &mul_mm(&back, &parent_world));
            pose.rot[share.bone] = mul_mm(&local, &pose.rot[share.bone]);
        }
    }

    /// Composes the actor and writes every bone's rigid transform, in body order, to `out`.
    pub fn compose(&self, common: &CommonInput, mob: &MobInput, scratch: &mut Scratch<'_>, out: &mut [BoneXform]) {
        let pose = self.compose_pose(common, mob, scratch);
        forward_kinematics(&self.body, pose.root, pose.rot, out);
    }
}

/// The stance idle: the slack and aggravated bases blended, with the chosen stance's oscillators on top.
fn stance_idle_pose(
    slack: &Stance<'_>,
    aggravated: &Stance<'_>,
    common: &CommonInput,
    stance_weight: f64,
    out: &mut Pose<'_>,
) {
    blend(slack.base.pose(), aggravated.base.pose(), stance_weight, out);
    let stance = if stance_weight < 0.5 { slack } else { aggravated };
    let seed = common.id.map_or(common.seed, f64::from);
    apply_motion(stance.motion, out, common.idle_time.unwrap_or(0.0), seed);
}

/// A looping idle sampled at the actor's time plus its seed-derived phase in turns.
fn loop_idle_pose(clip: &PoseClip<'_>, common: &CommonInput, out: &mut Pose<'_>) {
    let seed = common.id.map_or(common.seed, f64::from);
    let phase = phase_for(seed, 0.0) / TAU;
    sample_clip(clip, common.idle_time.unwrap_or(0.0) / clip.span + phase, out);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actors::arena::OwnedBlock;
    use crate::actors::layers::apply_overlay;
    use crate::actors::math::{IDENTITY_Q, euler_to_mat, rot_z};
    use crate::actors::rig::{
        Bone, Easing, Extent, Frame, Look, OverlayFrame, OverlayFrames, QuatOverlayFrame, RolePaths, SpineShare,
    };

    /// Builds a 4-bone `Idle::Loop` humanoid with two foot extents, distinct idle keys across the seam,
    /// a wide-stride walk, and faded strike/flinch overlays that move both the arm and the hips.
    fn synthetic_loop_humanoid<'a>(arena: &Arena<'a>) -> Humanoid<'a> {
        let names = arena.collect(["hip", "leg_l", "leg_r", "arm"].into_iter(), |s| arena.str(s)).expect("names");
        let bones = arena
            .collect(
                [
                    Bone { parent: None, head: [0.0, 0.9, 0.0], joint: None },
                    Bone { parent: Some(0), head: [-0.12, 0.85, 0.0], joint: None },
                    Bone { parent: Some(0), head: [0.12, 0.85, 0.0], joint: None },
                    Bone { parent: Some(0), head: [0.25, 1.3, 0.0], joint: None },
                ]
                .into_iter(),
                Ok::<_, Full>,
            )
            .expect("bones");
        let extents = arena
            .collect(
                [
                    Extent { bone: 1, min: [-0.18, 0.0, -0.08], max: [-0.06, 0.08, 0.14] },
                    Extent { bone: 2, min: [0.06, 0.0, -0.08], max: [0.18, 0.08, 0.14] },
                ]
                .into_iter(),
                Ok::<_, Full>,
            )
            .expect("extents");
        let body = Body { names, bones, extents, head: 0, look: Look { yaw_limit: 0.5, turn_rate: 2.0 } };

        let frame = |root: Vec3, rots: [f64; 4]| -> Frame<'a> {
            let mat = arena.collect(rots.into_iter().map(rot_x), Ok::<_, Full>).expect("mat");
            let quat = arena.collect(mat.iter().map(mat_to_quat), Ok::<_, Full>).expect("quat");
            Frame { root, quat, mat }
        };
        let phases = arena.collect((0..4).map(|k| f64::from(k) / 4.0), Ok::<_, Full>).expect("phases");
        let easing = arena.slice(4, Easing::Linear).expect("easing");

        // Wild stored Y values verify that `Idle::Loop` always replaces root[1] via `ground_offset`.
        let idle_keys = [
            frame([0.0, 5.0, 0.0], [0.0, 0.0, 0.0, 0.0]),
            frame([0.0, 5.0, 0.0], [6.0, 10.0, -8.0, 20.0]),
            frame([0.0, 5.0, 0.0], [12.0, 20.0, -4.0, 40.0]),
            frame([0.0, 5.0, 0.0], [18.0, 10.0, -16.0, 60.0]),
        ];
        let idle_clip = PoseClip {
            looping: true,
            frames: arena.collect(idle_keys.into_iter(), Ok::<_, Full>).expect("idle frames"),
            phases,
            easing,
            span: 1.0,
            cycles: None,
            idle_blend_speed: None,
            stride_metres: None,
        };

        let walk_keys = [
            frame([0.0, -3.0, 0.0], [5.0, -35.0, 35.0, 25.0]),
            frame([0.0, -3.0, 0.0], [12.0, 0.0, 0.0, 0.0]),
            frame([0.0, -3.0, 0.0], [5.0, 35.0, -35.0, -25.0]),
            frame([0.0, -3.0, 0.0], [12.0, 0.0, 0.0, 0.0]),
        ];
        let walk_clip = PoseClip {
            looping: true,
            frames: arena.collect(walk_keys.into_iter(), Ok::<_, Full>).expect("walk frames"),
            phases,
            easing,
            span: 1.0,
            cycles: Some(1.0),
            idle_blend_speed: Some(0.3),
            stride_metres: Some(1.34),
        };

        let (attack, flinch) = synthetic_overlays(arena);
        Humanoid {
            body,
            idle: Idle::Loop(idle_clip),
            walk: walk_clip,
            attack,
            flinch,
            lower_body: None,
            roles: RolePaths { walk: "walk", attack: "attack", flinch: "flinch" },
        }
    }

    fn synthetic_overlays<'a>(arena: &Arena<'a>) -> (OverlayClip<'a>, OverlayClip<'a>) {
        let overlay_frame = |hip_x: f64, arm_angles: Vec3, drop: f64| -> QuatOverlayFrame<'a> {
            let present = arena.collect([true, false, false, true].into_iter(), Ok::<_, Full>).expect("present");
            let rotations = arena
                .collect(
                    [
                        mat_to_quat(&rot_x(hip_x)),
                        IDENTITY_Q,
                        IDENTITY_Q,
                        mat_to_quat(&euler_to_mat(arm_angles[0], arm_angles[1], arm_angles[2])),
                    ]
                    .into_iter(),
                    Ok::<_, Full>,
                )
                .expect("rotations");
            QuatOverlayFrame { present, rotations, walk_blend_weight: 1.0, drop_metres: drop }
        };
        let walk_blend = arena.slice(4, false).expect("walk_blend");
        let attack_frames = arena
            .collect(
                [
                    overlay_frame(0.0, [0.0; 3], 0.0),
                    overlay_frame(8.0, [30.0, -10.0, 8.0], 0.04),
                    overlay_frame(16.0, [60.0, -20.0, 15.0], 0.08),
                    overlay_frame(8.0, [30.0, -10.0, 8.0], 0.04),
                    overlay_frame(0.0, [0.0; 3], 0.0),
                ]
                .into_iter(),
                Ok::<_, Full>,
            )
            .expect("attack frames");
        let attack = OverlayClip {
            duration: 0.5,
            hit_at: Some(0.25),
            side_scales_z: false,
            walk_blend,
            frames: OverlayFrames::Quat(attack_frames),
        };
        let flinch_frames = arena
            .collect(
                [
                    overlay_frame(0.0, [0.0; 3], 0.0),
                    overlay_frame(-10.0, [-20.0, 10.0, 0.0], 0.03),
                    overlay_frame(-6.0, [-10.0, 5.0, 0.0], 0.02),
                    overlay_frame(0.0, [0.0; 3], 0.0),
                ]
                .into_iter(),
                Ok::<_, Full>,
            )
            .expect("flinch frames");
        let flinch = OverlayClip {
            duration: 0.3,
            hit_at: None,
            side_scales_z: false,
            walk_blend,
            frames: OverlayFrames::Quat(flinch_frames),
        };
        (attack, flinch)
    }

    /// Angle in degrees between two rotation matrices.
    fn mat_angle_deg(a: &Mat3, b: &Mat3) -> f64 {
        let d = mul_mm(&transpose(a), b);
        let sx = d[5] - d[7];
        let sy = d[6] - d[2];
        let sz = d[1] - d[3];
        let sin_t = 0.5 * (sx * sx + sy * sy + sz * sz).sqrt();
        let cos_t = 0.5 * (d[0] + d[4] + d[8] - 1.0);
        sin_t.atan2(cos_t).to_degrees()
    }

    fn attack_mob(elapsed: f64) -> MobInput {
        let mut mob =
            MobInput { attack_windup_seconds: 0.25, attack_windup: (0.25 - elapsed).max(0.0), ..MobInput::default() };
        let (cd, wait) = if elapsed > 0.0 { (elapsed * 2.0, elapsed) } else { (1.0, 1.0) };
        mob.attack_cooldown = Some(cd);
        mob.attack_wait = Some(wait);
        mob
    }

    struct LayerEdgeCase {
        duration: f64,
        steps: i32,
        is_attack: bool,
        start_offset: f64,
        head_yaw: f64,
    }

    /// Plays an overlay over its start and end in 1/60 s steps at sub-key idle times, comparing root height
    /// frame-by-frame against the same figure without the layer, subtracting authored clip motion over the
    /// straddling frame and holding the residual edge discontinuity strictly below 1 mm.
    fn check_layer_edges(
        humanoid: &Humanoid<'_>,
        scratch_a: &mut Scratch<'_>,
        scratch_b: &mut Scratch<'_>,
        case: &LayerEdgeCase,
    ) {
        let &LayerEdgeCase { duration, steps, is_attack, start_offset, head_yaw } = case;
        let dt = 1.0 / 60.0;
        let t0 = 0.11; // strictly between idle keys (0.0, 0.25, 0.5, 0.75)
        let still = MobInput { head_yaw, ..MobInput::default() };
        let mut samples: Vec<(f64, bool, f64)> = Vec::new();
        let mut max_mid_diff = 0.0_f64;
        let mut max_arm_delta = 0.0_f64;
        for step in -3..=(steps + 3) {
            let elapsed = f64::from(step) * dt + start_offset;
            let common = CommonInput { id: Some(3), seed: 0.0, speed: 0.0, idle_time: Some(t0 + f64::from(step) * dt) };
            let active = (0.0..=duration).contains(&elapsed);
            let mob = if active {
                if is_attack {
                    let mut m = attack_mob(elapsed);
                    m.head_yaw = head_yaw;
                    m
                } else {
                    MobInput { hit_flinch_time: Some(elapsed), ..still.clone() }
                }
            } else {
                still.clone()
            };
            let with_layer = humanoid.compose_pose(&common, &mob, scratch_a);
            let without_layer = humanoid.compose_pose(&common, &still, scratch_b);
            let diff = with_layer.root[1] - without_layer.root[1];
            if active {
                max_mid_diff = max_mid_diff.max(diff.abs());
                max_arm_delta = max_arm_delta.max(mat_angle_deg(&with_layer.rot[3], &without_layer.rot[3]));
            } else {
                assert!(diff.abs() < 1e-12, "inactive frame must match layerless twin");
            }
            if start_offset == 0.0 && (step == 0 || step == steps) {
                assert!(diff.abs() < 1e-12, "exact layer edge must differ by 0.0 mm, got {diff}");
            }
            samples.push((elapsed, active, diff));
        }
        assert!(max_mid_diff > 0.015, "layer must genuinely move root height mid-clip ({max_mid_diff})");
        assert!(max_arm_delta > 10.0, "layer must genuinely move arm mid-clip ({max_arm_delta} deg)");
        assert_edge_residuals(&samples, duration, dt, "single overlay");
    }

    /// Subtracts the clip's own linear motion over the active portion of the start and end boundary frames
    /// and holds the remaining discontinuity below 1 mm.
    fn assert_edge_residuals(samples: &[(f64, bool, f64)], duration: f64, dt: f64, label: &str) {
        let first = samples.iter().position(|&(_, active, _)| active).expect("has active start");
        let last = samples.iter().rposition(|&(_, active, _)| active).expect("has active end");
        assert!(!samples[first - 1].1 && samples[first + 1].1, "{label}: need inactive before and active after start");
        assert!(samples[last - 1].1 && !samples[last + 1].1, "{label}: need active before and inactive after end");

        let start_active_dt = samples[first].0;
        let start_authored = (samples[first + 1].2 - samples[first].2) * (start_active_dt / dt);
        let start_residual = (samples[first].2 - samples[first - 1].2) - start_authored;
        assert!(
            start_residual.abs() < 1e-3,
            "{label}: start edge discontinuity {:.4} mm >= 1.0 mm",
            start_residual.abs() * 1000.0
        );

        let end_remaining_dt = duration - samples[last].0;
        let end_authored = (samples[last].2 - samples[last - 1].2) * (end_remaining_dt / dt);
        let end_residual = (samples[last + 1].2 - samples[last].2) - end_authored;
        assert!(
            end_residual.abs() < 1e-3,
            "{label}: end edge discontinuity {:.4} mm >= 1.0 mm",
            end_residual.abs() * 1000.0
        );
    }

    /// Plays a flinch starting in the middle of a strike's drop and ending before the strike ends,
    /// checking that both layers' drops accumulate and neither flinch edge jumps beyond 1 mm.
    fn check_overlapping_flinch_during_strike(
        humanoid: &Humanoid<'_>,
        scratch_a: &mut Scratch<'_>,
        scratch_b: &mut Scratch<'_>,
        start_offset: f64,
        head_yaw: f64,
    ) {
        let dt = 1.0 / 60.0;
        let flinch_start_in_attack = 0.12;
        let flinch_dur = humanoid.flinch.duration;
        let steps = 18; // 0.30 s / (1/60 s)
        let t0 = 0.07;
        let mut samples: Vec<(f64, bool, f64)> = Vec::new();
        let mut max_extra_drop = 0.0_f64;
        for step in -3..=(steps + 3) {
            let flinch_t = f64::from(step) * dt + start_offset;
            let attack_t = flinch_start_in_attack + flinch_t;
            assert!(
                attack_t > 0.05 && attack_t < humanoid.attack.duration - 0.02,
                "strike must stay active with drop across the entire flinch window"
            );
            let common = CommonInput { id: Some(3), seed: 0.0, speed: 0.0, idle_time: Some(t0 + f64::from(step) * dt) };
            let mut strike_only = attack_mob(attack_t);
            strike_only.head_yaw = head_yaw;
            let active = (0.0..=flinch_dur).contains(&flinch_t);
            let mut both = strike_only.clone();
            if active {
                both.hit_flinch_time = Some(flinch_t);
            }
            let with_both = humanoid.compose_pose(&common, &both, scratch_a);
            let with_strike = humanoid.compose_pose(&common, &strike_only, scratch_b);
            let diff = with_both.root[1] - with_strike.root[1];
            if active {
                max_extra_drop = max_extra_drop.max((-diff).max(0.0));
            } else {
                assert!(diff.abs() < 1e-12, "inactive flinch frame must match strike-only twin");
            }
            if start_offset == 0.0 && (step == 0 || step == steps) {
                assert!(diff.abs() < 1e-12, "aligned flinch edge during strike must preserve drop exactly, got {diff}");
            }
            samples.push((flinch_t, active, diff));
        }
        // When `head_yaw != 0` turns the tilted hip, flinch's hip pitch shifts one leg down and partially offsets
        // the 30 mm authored drop via `ground_offset`, leaving > 5 mm net extra drop (> 15 mm when straight).
        let min_expected = if head_yaw == 0.0 { 0.015 } else { 0.005 };
        assert!(
            max_extra_drop > min_expected,
            "flinch must add its own drop on top of strike ({max_extra_drop} m <= {min_expected} m)"
        );
        assert_edge_residuals(&samples, flinch_dur, dt, "flinch during strike");
    }

    /// Checks quaternion slerp midpoint (`IDENTITY` to `Rz(90)·Rx(90)`) and half-turn walk-release
    /// (`[1, 0, 0, 0]` and `1e-7 rad` short of it, half let go) on both figure and skelly overlay paths.
    fn check_overlay_slerp_and_half_turn(arena: &Arena<'_>, body: &Body<'_>, fit: &mut FitScratch<'_>) {
        // 1. Quaternion overlay midpoint: IDENTITY -> Rz(90)·Rx(90) stands at slerp midpoint, not Rz(45)·Rx(45).
        let target_mat = mul_mm(&rot_z(90.0), &rot_x(90.0));
        let target_q = mat_to_quat(&target_mat);
        let expected_mid = quat_to_mat(&slerp(&IDENTITY_Q, &target_q, 0.5));
        let euler_mid = mul_mm(&rot_z(45.0), &rot_x(45.0));
        assert!(mat_angle_deg(&expected_mid, &euler_mid) > 10.0, "slerp and Euler midpoints must differ");

        let present = arena.collect([false, false, false, true].into_iter(), Ok::<_, Full>).expect("present");
        let walk_blend_none = arena.slice(4, false).expect("walk_blend_none");
        let f0 = QuatOverlayFrame {
            present,
            rotations: arena.slice(4, IDENTITY_Q).expect("f0"),
            walk_blend_weight: 1.0,
            drop_metres: 0.0,
        };
        let f1 = QuatOverlayFrame {
            present,
            rotations: arena
                .collect([IDENTITY_Q, IDENTITY_Q, IDENTITY_Q, target_q].into_iter(), Ok::<_, Full>)
                .expect("f1"),
            walk_blend_weight: 1.0,
            drop_metres: 0.0,
        };
        let slerp_clip = OverlayClip {
            duration: 1.0,
            hit_at: None,
            side_scales_z: false,
            walk_blend: walk_blend_none,
            frames: OverlayFrames::Quat(arena.collect([f0, f1].into_iter(), Ok::<_, Full>).expect("slerp frames")),
        };
        let mut rot = [IDENTITY; 4];
        let mut pose = Pose { root: [0.0; 3], rot: &mut rot };
        apply_overlay(body, &slerp_clip, &mut pose, 0.5, 0.0, fit);
        assert!(mat_angle_deg(&pose.rot[3], &expected_mid) < 1e-10, "overlay must slerp to quaternion midpoint");

        // 2. Half-turn walk release (exact [1, 0, 0, 0] and 1e-7 rad short of it, half let go -> finite 90 deg).
        let near_half = (PI - 1e-7) * 0.5;
        let bases = [
            ("exact half-turn", [1.0, 0.0, 0.0, 0.0]),
            ("1e-7 rad short (+)", [near_half.sin(), 0.0, 0.0, near_half.cos()]),
            ("1e-7 rad short (-)", [-near_half.sin(), 0.0, 0.0, near_half.cos()]),
        ];
        let walk_blend_arm = arena.collect([false, false, false, true].into_iter(), Ok::<_, Full>).expect("walk_blend");
        let quat_half = OverlayClip {
            duration: 1.0,
            hit_at: None,
            side_scales_z: false,
            walk_blend: walk_blend_arm,
            frames: OverlayFrames::Quat(
                arena
                    .collect(
                        [QuatOverlayFrame {
                            present,
                            rotations: arena.slice(4, IDENTITY_Q).expect("id"),
                            walk_blend_weight: 0.5,
                            drop_metres: 0.0,
                        }]
                        .into_iter(),
                        Ok::<_, Full>,
                    )
                    .expect("quat half"),
            ),
        };
        let euler_half = OverlayClip {
            duration: 1.0,
            hit_at: None,
            side_scales_z: false,
            walk_blend: walk_blend_arm,
            frames: OverlayFrames::Euler(
                arena
                    .collect(
                        [OverlayFrame {
                            present,
                            angles: arena.slice(4, [0.0; 3]).expect("zero"),
                            walk_blend_weight: 0.5,
                            drop_metres: 0.0,
                        }]
                        .into_iter(),
                        Ok::<_, Full>,
                    )
                    .expect("euler half"),
            ),
        };
        for (path_name, clip) in [("figure quat", &quat_half), ("skelly euler", &euler_half)] {
            for (label, q) in bases {
                let base_mat = quat_to_mat(&q);
                let mut rot = [IDENTITY; 4];
                rot[3] = base_mat;
                let mut pose = Pose { root: [0.0; 3], rot: &mut rot };
                apply_overlay(body, clip, &mut pose, 0.0, 0.0, fit);
                let out = pose.rot[3];
                assert!(out.iter().all(|v| v.is_finite()), "{path_name} {label}: non-finite matrix {out:?}");
                let ortho = mul_mm(&transpose(&out), &out);
                for (a, b) in ortho.iter().zip(IDENTITY.iter()) {
                    assert!((a - b).abs() < 1e-11, "{path_name} {label}: not orthonormal {ortho:?}");
                }
                let deg_from_id = mat_angle_deg(&IDENTITY, &out);
                let deg_from_base = mat_angle_deg(&base_mat, &out);
                assert!((deg_from_id - 90.0).abs() < 1e-4, "{path_name} {label}: angle from id {deg_from_id}");
                assert!((deg_from_base - 90.0).abs() < 1e-4, "{path_name} {label}: angle from base {deg_from_base}");
            }
        }
    }

    /// Checks continuity at `1e-6 m/s` and `idle_blend_speed - 1e-6`, prints the `1/256 m/s` step,
    /// and verifies slow-blend soles stay at or above the ground.
    fn check_speed_boundaries(humanoid: &Humanoid<'_>, scratch_a: &mut Scratch<'_>, scratch_b: &mut Scratch<'_>) {
        let blend_speed = humanoid.walk.idle_blend_speed.expect("blend speed");
        let mut max_low_jump = 0.0_f64;
        let mut max_high_jump = 0.0_f64;
        let mut max_quantum_step = 0.0_f64;
        let mut min_sole_y = f64::INFINITY;
        let mut xforms = [BoneXform::IDENTITY; 4];

        for it in 0..8 {
            let idle_time = f64::from(it) * 0.137;
            for gp in 0..8 {
                let gait_phase = f64::from(gp) * TAU / 8.0;
                let mob = MobInput { gait_phase, ..MobInput::default() };
                let at_speed = |speed: f64, scratch: &mut Scratch<'_>| -> f64 {
                    let common = CommonInput { id: Some(5), seed: 5.0, speed, idle_time: Some(idle_time) };
                    humanoid.compose_pose(&common, &mob, scratch).root[1]
                };
                let y0 = at_speed(0.0, scratch_a);
                max_low_jump = max_low_jump.max((at_speed(1e-6, scratch_b) - y0).abs());
                max_quantum_step = max_quantum_step.max((at_speed(1.0 / 256.0, scratch_b) - y0).abs());
                let y_below = at_speed(blend_speed - 1e-6, scratch_a);
                let y_full = at_speed(blend_speed, scratch_b);
                max_high_jump = max_high_jump.max((y_full - y_below).abs());

                for speed in [0.05, 0.10, 0.15, 0.20, 0.25] {
                    let common = CommonInput { id: Some(5), seed: 5.0, speed, idle_time: Some(idle_time) };
                    humanoid.compose(&common, &mob, scratch_a, &mut xforms);
                    for extent in humanoid.body.extents {
                        for x in [extent.min[0], extent.max[0]] {
                            for y in [extent.min[1], extent.max[1]] {
                                for z in [extent.min[2], extent.max[2]] {
                                    min_sole_y = min_sole_y.min(xforms[extent.bone].apply(&[x, y, z])[1]);
                                }
                            }
                        }
                    }
                }
            }
        }
        println!("looping_idle speed 0 -> 1/256 m/s max root[1] step: {:.4} mm", max_quantum_step * 1000.0);
        assert!(max_low_jump < 1e-3, "speed 0 -> 1e-6 jump {max_low_jump} m >= 1 mm");
        assert!(max_high_jump < 1e-3, "speed blend-1e-6 -> blend jump {max_high_jump} m >= 1 mm");
        assert!(min_sole_y >= 0.0, "slow-blend sole dipped below ground: {min_sole_y} m");
    }

    #[test]
    fn looping_idle_ground_fit_and_seam() {
        let mut block = OwnedBlock::new(64 * 1024);
        let arena = block.arena();
        let humanoid = synthetic_loop_humanoid(&arena);
        let mut scratch_a = Scratch::new(&arena, 4, 2).expect("scratch a");
        let mut scratch_b = Scratch::new(&arena, 4, 2).expect("scratch b");
        let stand = |seed: f64, id: Option<u32>, time: f64| CommonInput { id, seed, speed: 0.0, idle_time: Some(time) };
        let still = MobInput::default();

        // 1. Seam interpolation between key N-1 (3, t=0.75) and key 0 (t=1.0 == 0.0): no pause or speed-up.
        let p_k0 = humanoid.compose_pose(&stand(0.0, Some(0), 0.0), &still, &mut scratch_a);
        let k0_rot = p_k0.rot.to_vec();
        let k0_y = p_k0.root[1];
        let p_wrap = humanoid.compose_pose(&stand(0.0, Some(0), 1.0), &still, &mut scratch_b);
        assert!((k0_y - p_wrap.root[1]).abs() < 1e-12, "wrap height mismatch");
        assert!(mat_angle_deg(&k0_rot[3], &p_wrap.rot[3]) < 1e-12, "wrap arm mismatch");

        let p_k3 = humanoid.compose_pose(&stand(0.0, Some(0), 0.75), &still, &mut scratch_a);
        let k3_arm = p_k3.rot[3];
        let p_mid = humanoid.compose_pose(&stand(0.0, Some(0), 0.875), &still, &mut scratch_b);
        let mid_arm = p_mid.rot[3];
        assert!((mat_angle_deg(&k3_arm, &mid_arm) - 30.0).abs() < 1e-9, "first half of seam");
        assert!((mat_angle_deg(&mid_arm, &k0_rot[3]) - 30.0).abs() < 1e-9, "second half of seam");
        assert!((k0_y - 5.0).abs() > 1.0, "ground fit replaced stored idle root[1]");

        // 2. Per-actor seed phase: measured in turns (phase_for / TAU), same seed rule as oscillators, repeatable.
        let s1 = humanoid.compose_pose(&stand(0.0, Some(1), 0.1), &still, &mut scratch_a);
        let s1_arm = s1.rot[3];
        let s1_repeat = humanoid.compose_pose(&stand(0.0, Some(1), 0.1), &still, &mut scratch_b);
        assert_eq!(s1_arm, s1_repeat.rot[3], "same actor seed must repeat identically");
        let s2 = humanoid.compose_pose(&stand(0.0, Some(2), 0.1), &still, &mut scratch_b);
        assert!(mat_angle_deg(&s1_arm, &s2.rot[3]) > 1.0, "different seeds must stand at different loop places");
        let by_id = humanoid.compose_pose(&stand(999.0, Some(7), 0.2), &still, &mut scratch_a);
        let by_seed = humanoid.compose_pose(&stand(7.0, None, 0.2), &still, &mut scratch_b);
        assert_eq!(by_id.rot[3], by_seed.rot[3], "id and fallback seed match oscillator rule");
        let expected_time = phase_for(7.0, 0.0) / TAU;
        let shifted = humanoid.compose_pose(&stand(0.0, Some(0), expected_time), &still, &mut scratch_a);
        let seeded = humanoid.compose_pose(&stand(0.0, Some(7), 0.0), &still, &mut scratch_b);
        assert!(mat_angle_deg(&shifted.rot[3], &seeded.rot[3]) < 1e-11, "phase must be phase_for / TAU");

        // Confirm turning the tilted head bone (`head = 0`, ancestor of both ground bones) genuinely changes the
        // ground fit (> 10 mm), so the head_yaw = 0.6 edge checks below exercise the head-dependent fit path.
        let straight_y = humanoid.compose_pose(&stand(0.0, Some(3), 0.11), &still, &mut scratch_a).root[1];
        let turned_y = humanoid
            .compose_pose(&stand(0.0, Some(3), 0.11), &MobInput { head_yaw: 0.6, ..still.clone() }, &mut scratch_b)
            .root[1];
        assert!(
            (turned_y - straight_y).abs() > 0.010,
            "tilted head ancestor with head_yaw = 0.6 must shift ground fit > 10 mm, got {:.3} mm",
            (turned_y - straight_y).abs() * 1000.0
        );

        // 3. Layer edges (strike 0.5 s = 30 steps; flinch 0.3 s = 18 steps), aligned and offset across 1/60 s ticks,
        // including when `head` carries tilted ground bones and is turned (non-zero head_yaw).
        for head_yaw in [0.0, 0.6] {
            for case in [
                LayerEdgeCase { duration: 0.5, steps: 30, is_attack: true, start_offset: 0.0, head_yaw },
                LayerEdgeCase { duration: 0.5, steps: 30, is_attack: true, start_offset: 0.005, head_yaw },
                LayerEdgeCase { duration: 0.3, steps: 18, is_attack: false, start_offset: 0.0, head_yaw },
                LayerEdgeCase { duration: 0.3, steps: 18, is_attack: false, start_offset: 0.005, head_yaw },
            ] {
                check_layer_edges(&humanoid, &mut scratch_a, &mut scratch_b, &case);
            }

            // 4. Flinch starting mid-strike drop and ending before strike ends keeps strike's drop at both edges.
            check_overlapping_flinch_during_strike(&humanoid, &mut scratch_a, &mut scratch_b, 0.0, head_yaw);
            check_overlapping_flinch_during_strike(&humanoid, &mut scratch_a, &mut scratch_b, 0.005, head_yaw);
        }

        // 5. Quaternion slerp overlay midpoint and half-turn walk-release singularity on both overlay paths.
        check_overlay_slerp_and_half_turn(&arena, &humanoid.body, scratch_a.fit());

        // 6. Speed boundaries and slow-blend ground clearance.
        check_speed_boundaries(&humanoid, &mut scratch_a, &mut scratch_b);
    }

    fn synthetic_pitched_lower_body_humanoid<'a>(arena: &Arena<'a>, yaw_limit_deg: f64) -> Humanoid<'a> {
        // 6-bone pitched rig: 0:pelvis -> 1:spine_01 -> 2:spine_02 -> 3:spine_03 (head), 4:arm (3), 5:leg (0).
        let names = arena
            .collect(["pelvis", "spine_01", "spine_02", "spine_03", "arm", "leg"].into_iter(), |s| arena.str(s))
            .expect("names");
        let bones = arena
            .collect(
                [
                    Bone { parent: None, head: [0.01, 0.86, -0.17], joint: None },
                    Bone { parent: Some(0), head: [0.01, 0.98, -0.16], joint: None },
                    Bone { parent: Some(1), head: [0.01, 1.12, -0.12], joint: None },
                    Bone { parent: Some(2), head: [0.01, 1.28, -0.06], joint: None },
                    Bone { parent: Some(3), head: [0.22, 1.32, -0.04], joint: None },
                    Bone { parent: Some(0), head: [0.10, 0.80, -0.17], joint: None },
                ]
                .into_iter(),
                Ok::<_, Full>,
            )
            .expect("bones");
        let extents = arena
            .collect([Extent { bone: 5, min: [0.05, 0.0, -0.10], max: [0.15, 0.08, 0.20] }].into_iter(), Ok::<_, Full>)
            .expect("extents");
        let body = Body { names, bones, extents, head: 3, look: Look { yaw_limit: 0.6, turn_rate: 2.0 } };

        let rots_base = [
            euler_to_mat(14.0, -6.0, 4.0),
            euler_to_mat(18.0, 5.0, -3.0),
            euler_to_mat(12.0, -4.0, 2.0),
            euler_to_mat(-8.0, 3.0, -2.0),
            euler_to_mat(25.0, -15.0, 10.0),
            rot_x(-22.0),
        ];
        let mat = arena.collect(rots_base.into_iter(), Ok::<_, Full>).expect("mat");
        let quat = arena.collect(mat.iter().map(mat_to_quat), Ok::<_, Full>).expect("quat");
        let f0 = Frame { root: [0.05, 0.0, -0.04], quat, mat };
        let clip = PoseClip {
            looping: true,
            frames: arena.slice(2, f0).expect("frames"),
            phases: arena.collect([0.0, 0.5].into_iter(), Ok::<_, Full>).expect("phases"),
            easing: arena.slice(2, Easing::Linear).expect("easing"),
            span: 1.0,
            cycles: Some(1.0),
            idle_blend_speed: Some(0.3),
            stride_metres: Some(1.34),
        };
        let atk_present =
            arena.collect([false, false, false, false, true, false].into_iter(), Ok::<_, Full>).expect("p");
        let atk_rots = arena
            .collect(
                [
                    IDENTITY_Q,
                    IDENTITY_Q,
                    IDENTITY_Q,
                    IDENTITY_Q,
                    mat_to_quat(&euler_to_mat(-30.0, 12.0, 8.0)),
                    IDENTITY_Q,
                ]
                .into_iter(),
                Ok::<_, Full>,
            )
            .expect("r");
        let atk_frame =
            QuatOverlayFrame { present: atk_present, rotations: atk_rots, walk_blend_weight: 1.0, drop_metres: 0.02 };
        let empty_frame = QuatOverlayFrame {
            present: arena.slice(6, false).expect("p"),
            rotations: arena.slice(6, IDENTITY_Q).expect("r"),
            walk_blend_weight: 1.0,
            drop_metres: 0.0,
        };
        let attack = OverlayClip {
            duration: 1.0,
            hit_at: Some(0.4),
            side_scales_z: false,
            walk_blend: arena.slice(6, false).expect("wb"),
            frames: OverlayFrames::Quat(arena.slice(2, atk_frame).expect("af")),
        };
        let flinch = OverlayClip {
            duration: 0.3,
            hit_at: None,
            side_scales_z: false,
            walk_blend: arena.slice(6, false).expect("wb"),
            frames: OverlayFrames::Quat(arena.slice(2, empty_frame).expect("ff")),
        };
        let spine = arena
            .collect(
                [
                    SpineShare { bone: 1, share: 1.0 / 3.0 },
                    SpineShare { bone: 2, share: 1.0 / 3.0 },
                    SpineShare { bone: 3, share: 1.0 / 3.0 },
                ]
                .into_iter(),
                Ok::<_, Full>,
            )
            .expect("spine");
        Humanoid {
            body,
            idle: Idle::Loop(clip),
            walk: clip,
            attack,
            flinch,
            lower_body: Some(MobLowerBody { yaw_limit: yaw_limit_deg.to_radians(), spine }),
            roles: RolePaths { walk: "walk", attack: "attack", flinch: "flinch" },
        }
    }

    #[test]
    fn mob_lower_body_turn_and_spine_unwind() {
        let mut block = OwnedBlock::new(64 * 1024);
        let arena = block.arena();
        let yaw_limit_deg = 60.0;
        let with_lower = synthetic_pitched_lower_body_humanoid(&arena, yaw_limit_deg);
        let without_lower = Humanoid { lower_body: None, ..with_lower };

        let mut scratch_a = Scratch::new(&arena, 6, 1).expect("sa");
        let mut scratch_b = Scratch::new(&arena, 6, 1).expect("sb");
        let common = CommonInput { id: Some(3), seed: 3.0, speed: 0.9, idle_time: Some(0.2) };
        let base_mob = MobInput {
            gait_phase: 1.2,
            head_yaw: 0.35,
            attack_windup: 0.2,
            attack_windup_seconds: 0.4,
            ..MobInput::default()
        };

        let mut base_xf = [BoneXform::IDENTITY; 6];
        with_lower.compose(&common, &base_mob, &mut scratch_a, &mut base_xf);
        let base_pose_root = scratch_a.pose(6).root;
        let base_pose_rot = scratch_a.pose(6).rot.to_vec();

        // Fault: turning a figure that has no `lower_body` entry would break skelly / no-entry figures.
        let mut no_entry_xf = [BoneXform::IDENTITY; 6];
        without_lower.compose(
            &common,
            &MobInput { lower_body_turn: 90.0_f64.to_radians(), ..base_mob.clone() },
            &mut scratch_b,
            &mut no_entry_xf,
        );
        assert_eq!(no_entry_xf, base_xf, "figure without lower_body must ignore lower_body_turn bit-for-bit");

        // Fault: turn_lower_body mutating pose at lower_body_turn == 0 would break bit-exact 0 deg straight walk.
        let mut zero_xf = [BoneXform::IDENTITY; 6];
        with_lower.compose(&common, &base_mob, &mut scratch_b, &mut zero_xf);
        assert_eq!(zero_xf, base_xf, "0 deg turn must match base bit-for-bit");

        let foot_rest = [0.10, 0.0, 0.12];
        let base_foot = base_xf[5].apply(&foot_rest);

        // Faults caught: wrong hip rotation sign, missing actor-origin root rotation, spine unwind broken on
        // pitched chain, spine reversal jump at +-180 deg, or ground_offset height drift under turn.
        for deg in [
            -180.0_f64, -179.0, -150.0, -120.0, -105.0, -90.0, -60.0, -45.0, 45.0, 60.0, 90.0, 105.0, 120.0, 150.0,
            179.0, 180.0,
        ] {
            let rad = deg.to_radians();
            let mob = MobInput { lower_body_turn: rad, ..base_mob.clone() };
            let mut xf = [BoneXform::IDENTITY; 6];
            with_lower.compose(&common, &mob, &mut scratch_b, &mut xf);

            let turn = rot_y(deg);
            let want_leg_r = mul_mm(&turn, &base_xf[5].r);
            assert!(
                mat_angle_deg(&xf[5].r, &want_leg_r) < 1e-11,
                "deg={deg}: leg orientation drifted by {} deg",
                mat_angle_deg(&xf[5].r, &want_leg_r)
            );

            // Rule 4 unwind: |a| on 0..60, 60 on 60..120, 180 - |a| on 120..180, 0 at +-180.
            let a_deg = (deg + 180.0).rem_euclid(360.0) - 180.0;
            let unwind_deg = a_deg.abs().min(yaw_limit_deg).min((180.0 - a_deg.abs()).max(0.0)).copysign(a_deg);
            let leftover = rot_y(deg - unwind_deg);
            for upper in [3, 4] {
                let want_upper = mul_mm(&leftover, &base_xf[upper].r);
                assert!(
                    mat_angle_deg(&xf[upper].r, &want_upper) < 1e-11,
                    "deg={deg} bone={upper}: upper orientation drifted by {} deg",
                    mat_angle_deg(&xf[upper].r, &want_upper)
                );
            }

            // Each spine bone carries exact 1/3 of unwind_deg, never past yaw_limit_deg / 3 (20 deg).
            let turned_rot = scratch_b.pose(6).rot;
            for bone in [1, 2, 3] {
                let delta = mul_mm(&turned_rot[bone], &transpose(&base_pose_rot[bone]));
                let joint_deg = mat_angle_deg(&IDENTITY, &delta);
                let want_joint = (unwind_deg / 3.0).abs();
                assert!(
                    (joint_deg - want_joint).abs() < 1e-10,
                    "deg={deg} spine bone={bone}: joint turned {joint_deg} deg, want {want_joint} deg"
                );
            }

            // Foot rotates about vertical through actor origin (0, _, 0) and keeps exact ground height.
            let foot = xf[5].apply(&foot_rest);
            let want_foot = mul_mv(&turn, &base_foot);
            for axis in 0..3 {
                assert!(
                    (foot[axis] - want_foot[axis]).abs() < 1e-12,
                    "deg={deg} axis={axis}: foot {} != expected {}",
                    foot[axis],
                    want_foot[axis]
                );
            }
            assert!((scratch_b.pose(6).root[1] - base_pose_root[1]).abs() < 1e-12, "deg={deg}: ground height drifted");
        }

        check_lower_body_back_seam(&with_lower, &common, &base_mob, &mut scratch_a, &mut scratch_b);
    }

    fn check_lower_body_back_seam(
        with_lower: &Humanoid<'_>,
        common: &CommonInput,
        base_mob: &MobInput,
        scratch_a: &mut Scratch<'_>,
        scratch_b: &mut Scratch<'_>,
    ) {
        // Point 1: +180 deg and -180 deg produce the exact same pose, and +179 -> -179 moves upper body
        // by 4 deg (legs 2 deg), never reversing the spine by 122 deg.
        let mut xf_pos180 = [BoneXform::IDENTITY; 6];
        let mut xf_neg180 = [BoneXform::IDENTITY; 6];
        with_lower.compose(
            common,
            &MobInput { lower_body_turn: 180.0_f64.to_radians(), ..base_mob.clone() },
            scratch_a,
            &mut xf_pos180,
        );
        with_lower.compose(
            common,
            &MobInput { lower_body_turn: -180.0_f64.to_radians(), ..base_mob.clone() },
            scratch_b,
            &mut xf_neg180,
        );
        assert_eq!(xf_pos180, xf_neg180, "+180 deg and -180 deg must produce identical poses");

        let mut xf_pos179 = [BoneXform::IDENTITY; 6];
        let mut xf_neg179 = [BoneXform::IDENTITY; 6];
        with_lower.compose(
            common,
            &MobInput { lower_body_turn: 179.0_f64.to_radians(), ..base_mob.clone() },
            scratch_a,
            &mut xf_pos179,
        );
        with_lower.compose(
            common,
            &MobInput { lower_body_turn: -179.0_f64.to_radians(), ..base_mob.clone() },
            scratch_b,
            &mut xf_neg179,
        );
        assert!((mat_angle_deg(&xf_pos179[5].r, &xf_neg179[5].r) - 2.0).abs() < 1e-10, "legs must turn 2 deg");
        for upper in [3, 4] {
            let step = mat_angle_deg(&xf_pos179[upper].r, &xf_neg179[upper].r);
            assert!((step - 4.0).abs() < 1e-10, "upper bone {upper} jumped {step} deg across +-180 deg, want 4 deg");
        }
    }
}
