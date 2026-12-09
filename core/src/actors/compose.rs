//! A figure's pose from its game inputs. A mob's is layered in skelly's order: the walk cross-faded into the
//! stance idle, then the attack overlay, the head yaw, and the hit flinch. A doll's is its gaits blended by speed
//! into its idle, faded to its airborne pose off the ground, its lower body turned toward travel, and its upper body
//! bent to its pitch. Poses are in the actor's own frame, facing +z; `yaw_of` is the turn that puts it into the
//! world.

use std::f64::consts::PI;

use super::arena::{Arena, Full};
use super::doll::Doll;
use super::layers::{
    FitScratch, GROUND_SMOOTHING, apply_bend, apply_head_yaw, apply_motion, apply_overlay, ground_offset,
};
use super::math::{IDENTITY, Mat3, Vec3, clamp, mul_mm, rot_y, transpose};
use super::motion::Support;
use super::pose::{BoneXform, blend, forward_kinematics, sample_clip};
use super::rig::{Humanoid, OverlayClip, Pose, PoseRef};
use super::rigs::Figure;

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

/// A doll's gait phase, airborne fade, lower-body turn and pitch; the default is a doll standing as it spawns.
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
    /// Radians above level the player looks, the server's (`Motion::pitch`).
    pub pitch: f64,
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
/// the hit, so it starts the clip part way through; a longer one starts it at its beginning, and hits at `hit_at`.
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
            // A walking one blends the walk into the idle.
            self.idle_pose(common, stance_weight, &mut idle);
            let clip = &self.walk;
            sample_clip(clip, walk_cursor(mob.gait_phase, clip.cycles.expect("a walk clip needs cycles")), &mut walk);
            walk.root[1] = ground_offset(&self.body, walk.rot, GROUND_SMOOTHING, fit);
            let idle_blend_speed = clip.idle_blend_speed.expect("a standing walk needs idleBlendSpeed");
            blend(walk.as_ref(), idle.as_ref(), clamp(1.0 - common.speed / idle_blend_speed, 0.0, 1.0), &mut pose);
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
    /// `doll.airborne`; its lower body turned by `doll.lower_body_turn`; its upper body bent by `doll.pitch`, each
    /// pitch bone its share of looking up or down and no further than its joint allows. A mob's attack, flinch and head yaw do not reach
    /// the doll; its own action layer follows separately.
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
            let mut ground = Pose { root: [0.0; 3], rot: idle };
            self.ground_pose(common, doll.gait_phase, pose, walk, &mut ground);
            let mut airborne = Pose { root: [0.0; 3], rot: walk };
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
        for share in self.pitch.shares(doll.pitch) {
            apply_bend(&self.rig.body, &mut pose, share.bone, doll.pitch * share.share);
        }
        *root = pose.root;
        PoseRef { root: *root, rot: pose.rot }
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
