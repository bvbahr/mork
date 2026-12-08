//! A figure's pose from its game inputs. A mob's is layered in skelly's order: the walk cross-faded into the
//! stance idle, then the attack overlay, the head yaw, and the hit flinch. A doll blends its speed-authored gaits
//! into its idle. Poses are in the
//! actor's own frame, facing +z; `yaw_of` is the turn that puts it into the world.

use std::f64::consts::PI;

use super::arena::{Arena, Full};
use super::doll::Doll;
use super::layers::{FitScratch, GROUND_SMOOTHING, apply_head_yaw, apply_motion, apply_overlay, ground_offset};
use super::math::{IDENTITY, Mat3, Vec3, clamp, rot_y};
use super::pose::{BoneXform, blend, forward_kinematics, sample_clip};
use super::rig::{Humanoid, OverlayClip, Pose, PoseRef};
use super::rigs::Figure;

/// What the game says about one actor this frame.
#[derive(Clone, Debug, Default)]
pub struct ActorInput {
    /// The actor's spawn seed, stable for it; it also picks the flinch side. Without one, `seed`
    /// drives the idle.
    pub id: Option<u32>,
    pub seed: f64,
    /// Radians of gait phase walked.
    pub gait_phase: f64,
    pub speed: f64,
    pub chasing: bool,
    pub attack_windup: f64,
    pub attack_windup_seconds: f64,
    /// A persisted cooldown phase, which drives the attack clip even after the wind-up is cancelled.
    pub attack_wait: Option<f64>,
    pub attack_cooldown: Option<f64>,
    pub idle_time: Option<f64>,
    /// Slack (0) to aggravated (1); omitted, the target for what the actor is doing.
    pub stance_weight: Option<f64>,
    pub hit_flinch_time: Option<f64>,
    /// Radians.
    pub head_yaw: f64,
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
fn attack_elapsed(input: &ActorInput) -> Option<f64> {
    if let (Some(wait), Some(cooldown)) = (input.attack_wait, input.attack_cooldown) {
        return (wait > 0.0).then(|| 0f64.max(cooldown - wait));
    }
    (input.attack_windup > 0.0).then_some(input.attack_windup_seconds - input.attack_windup)
}

/// How far into the attack clip the actor is, if it still is. A wind-up shorter than the clip's `hit_at` ends on
/// the hit, so it starts the clip part way through; a longer one starts it at its beginning, and hits at `hit_at`.
pub fn attack_clip_time(input: &ActorInput, clip: &OverlayClip<'_>) -> Option<f64> {
    let elapsed = attack_elapsed(input)?;
    let hit_at = clip.hit_at.expect("an attack clip states when it hits");
    let time = 0f64.max(hit_at - input.attack_windup_seconds) + elapsed;
    (time <= clip.duration).then_some(time)
}

/// The stance an actor is heading for: aggravated while chasing, winding up or attacking.
pub fn target_stance_weight(input: &ActorInput, attack: &OverlayClip<'_>) -> f64 {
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
    pub fn compose_pose<'s>(&self, input: &ActorInput, scratch: &'s mut Scratch<'_>) -> PoseRef<'s> {
        let bones = self.body.bones.len();
        let Scratch { pose, walk, idle, root, fit } = scratch;
        let mut pose = Pose { root: *root, rot: &mut pose[..bones] };
        let mut walk = Pose { root: [0.0; 3], rot: &mut walk[..bones] };
        let mut idle = Pose { root: [0.0; 3], rot: &mut idle[..bones] };
        let stance_weight = input.stance_weight.unwrap_or_else(|| target_stance_weight(input, &self.attack));
        if input.speed <= 0.0 {
            // A standing actor's idle is its pose.
            self.idle_pose(input, stance_weight, &mut pose);
        } else {
            // A walking one blends the walk into the idle.
            self.idle_pose(input, stance_weight, &mut idle);
            let clip = &self.walk;
            sample_clip(clip, walk_cursor(input.gait_phase, clip.cycles.expect("a walk clip needs cycles")), &mut walk);
            walk.root[1] = ground_offset(&self.body, walk.rot, GROUND_SMOOTHING, fit);
            let idle_blend_speed = clip.idle_blend_speed.expect("a standing walk needs idleBlendSpeed");
            blend(walk.as_ref(), idle.as_ref(), clamp(1.0 - input.speed / idle_blend_speed, 0.0, 1.0), &mut pose);
        }
        if let Some(time) = attack_clip_time(input, &self.attack) {
            apply_overlay(&self.body, &self.attack, &mut pose, time, 0.0, fit);
        }
        apply_head_yaw(&self.body, &mut pose, input.head_yaw);
        if let Some(time) = input.hit_flinch_time {
            apply_overlay(&self.body, &self.flinch, &mut pose, time, flinch_side_for_id(input.id.unwrap_or(0)), fit);
        }
        *root = pose.root;
        PoseRef { root: *root, rot: pose.rot }
    }

    /// The stance idle: the slack and aggravated bases blended, with the chosen stance's oscillators on top.
    fn idle_pose(&self, input: &ActorInput, stance_weight: f64, out: &mut Pose<'_>) {
        blend(self.slack.base.pose(), self.aggravated.base.pose(), stance_weight, out);
        let stance = if stance_weight < 0.5 { &self.slack } else { &self.aggravated };
        let seed = input.id.map_or(input.seed, f64::from);
        apply_motion(stance.motion, out, input.idle_time.unwrap_or(0.0), seed);
    }

    /// Composes the actor and writes every bone's rigid transform, in body order, to `out`.
    pub fn compose(&self, input: &ActorInput, scratch: &mut Scratch<'_>, out: &mut [BoneXform]) {
        let pose = self.compose_pose(input, scratch);
        forward_kinematics(&self.body, pose.root, pose.rot, out);
    }
}

impl Doll<'_> {
    /// The doll's idle and speed-authored gaits, sampled at one normalised phase. The lowest gait's authored
    /// speed is where its blend from idle completes. A mob's attack, flinch and head yaw do not reach the doll;
    /// its own airborne, action and look layers follow separately.
    ///
    /// # Panics
    /// If the rig is larger than `scratch` was placed for.
    pub fn compose_pose<'s>(&self, input: &ActorInput, scratch: &'s mut Scratch<'_>) -> PoseRef<'s> {
        let bones = self.rig.body.bones.len();
        let Scratch { pose, walk, idle, root, .. } = scratch;
        let mut pose = Pose { root: *root, rot: &mut pose[..bones] };
        let cursor = input.gait_phase / (2.0 * PI);
        let first = &self.clips.gaits[0];
        if input.speed <= 0.0 {
            self.idle_pose(input, &mut pose);
        } else if input.speed < first.speed_metres_per_second {
            let mut walk = Pose { root: [0.0; 3], rot: &mut walk[..bones] };
            let mut idle = Pose { root: [0.0; 3], rot: &mut idle[..bones] };
            sample_clip(&first.clip, cursor, &mut walk);
            self.idle_pose(input, &mut idle);
            blend(idle.as_ref(), walk.as_ref(), input.speed / first.speed_metres_per_second, &mut pose);
        } else {
            let gaits = self.clips.gait_blend(input.speed);
            if gaits.weight <= 0.0 {
                sample_clip(&gaits.lower.clip, cursor, &mut pose);
            } else if gaits.weight >= 1.0 {
                sample_clip(&gaits.upper.clip, cursor, &mut pose);
            } else {
                let mut lower = Pose { root: [0.0; 3], rot: &mut walk[..bones] };
                let mut upper = Pose { root: [0.0; 3], rot: &mut idle[..bones] };
                sample_clip(&gaits.lower.clip, cursor, &mut lower);
                sample_clip(&gaits.upper.clip, cursor, &mut upper);
                blend(lower.as_ref(), upper.as_ref(), gaits.weight, &mut pose);
            }
        }
        *root = pose.root;
        PoseRef { root: *root, rot: pose.rot }
    }

    /// Composes the actor and writes every bone's rigid transform, in body order, to `out`.
    pub fn compose(&self, input: &ActorInput, scratch: &mut Scratch<'_>, out: &mut [BoneXform]) {
        let pose = self.compose_pose(input, scratch);
        forward_kinematics(&self.rig.body, pose.root, pose.rot, out);
    }

    fn idle_pose(&self, input: &ActorInput, out: &mut Pose<'_>) {
        let idle = &self.clips.idle;
        out.copy_from(idle.base.pose());
        apply_motion(idle.motion, out, input.idle_time.unwrap_or(0.0), input.id.map_or(input.seed, f64::from));
    }
}

impl Figure<'_> {
    /// Composes the actor and writes every bone's rigid transform, in body order, to `out`.
    pub fn compose(&self, input: &ActorInput, scratch: &mut Scratch<'_>, out: &mut [BoneXform]) {
        match self {
            Figure::Mob { humanoid, .. } => humanoid.compose(input, scratch, out),
            Figure::Doll(doll) => doll.compose(input, scratch, out),
        }
    }
}
