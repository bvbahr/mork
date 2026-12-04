//! A standing humanoid's pose from its game inputs, layered in skelly's order: the walk cross-faded into the
//! stance idle, then the attack overlay, the head yaw, and the hit flinch. Poses are in the actor's own frame,
//! facing +z; `yaw_of` is the turn that puts it into the world.

use std::f64::consts::PI;

use crate::figure::{Humanoid, OverlayClip, Pose};
use crate::layers::{FitScratch, GROUND_SMOOTHING, apply_head_yaw, apply_motion, apply_overlay, ground_offset};
use crate::math::{Mat3, Vec3, clamp, rot_y};
use crate::pose::{BoneXform, blend, forward_kinematics, sample_clip};

/// What the game says about one actor this frame.
#[derive(Clone, Debug, Default)]
pub struct ActorInput {
    /// Handle index of the actor; it also picks the flinch side. Without one, `seed` drives the idle.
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

/// Everything compose needs to work in, allocated once per figure shape and reused for every actor.
pub struct Scratch {
    pose: Pose,
    walk: Pose,
    idle: Pose,
    fit: FitScratch,
}

impl Scratch {
    pub fn new(figure: &Humanoid) -> Self {
        let bones = figure.body.bones.len();
        Self { pose: Pose::new(bones), walk: Pose::new(bones), idle: Pose::new(bones), fit: FitScratch::new(figure) }
    }

    /// The pose the last compose ended on.
    pub fn pose(&self) -> &Pose {
        &self.pose
    }

    pub fn fit(&mut self) -> &mut FitScratch {
        &mut self.fit
    }
}

/// Seconds since the attack began: from the persisted cooldown when there is one, else from the wind-up.
fn attack_elapsed(input: &ActorInput) -> Option<f64> {
    if let (Some(wait), Some(cooldown)) = (input.attack_wait, input.attack_cooldown) {
        return (wait > 0.0).then(|| 0f64.max(cooldown - wait));
    }
    (input.attack_windup > 0.0).then(|| input.attack_windup_seconds - input.attack_windup)
}

/// How far into the attack clip the actor is, if it still is. The wind-up ends on the hit, so a short wind-up
/// starts the clip part way through.
pub fn attack_clip_time(input: &ActorInput, clip: &OverlayClip) -> Option<f64> {
    let elapsed = attack_elapsed(input)?;
    let hit_at = clip.hit_at.expect("an attack clip states when it hits");
    let time = 0f64.max(hit_at - input.attack_windup_seconds) + elapsed;
    (time <= clip.duration).then_some(time)
}

/// The stance an actor is heading for: aggravated while chasing, winding up or attacking.
pub fn target_stance_weight(input: &ActorInput, attack: &OverlayClip) -> f64 {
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

impl Humanoid {
    /// The actor's pose: root and a rotation per bone, in `scratch`.
    pub fn compose_pose<'s>(&self, input: &ActorInput, scratch: &'s mut Scratch) -> &'s Pose {
        let Scratch { pose, walk, idle, fit } = scratch;
        let stance_weight = input.stance_weight.unwrap_or_else(|| target_stance_weight(input, &self.attack));
        // A standing actor's idle is its pose; a walking one blends the walk into the idle.
        let idle_target: &mut Pose = if input.speed <= 0.0 { &mut *pose } else { &mut *idle };
        self.idle_pose(input, stance_weight, idle_target);
        if input.speed > 0.0 {
            let clip = &self.walk;
            sample_clip(clip, walk_cursor(input.gait_phase, clip.cycles.expect("a walk clip needs cycles")), walk);
            walk.root[1] = ground_offset(self, &walk.rot, GROUND_SMOOTHING, fit);
            let idle_blend_speed = clip.idle_blend_speed.expect("a standing walk needs idleBlendSpeed");
            blend(walk, idle, clamp(1.0 - input.speed / idle_blend_speed, 0.0, 1.0), pose);
        }
        if let Some(time) = attack_clip_time(input, &self.attack) {
            apply_overlay(self, &self.attack, pose, time, 0.0, fit);
        }
        apply_head_yaw(self, pose, input.head_yaw);
        if let Some(time) = input.hit_flinch_time {
            apply_overlay(self, &self.flinch, pose, time, flinch_side_for_id(input.id.unwrap_or(0)), fit);
        }
        pose
    }

    /// The stance idle: the slack and aggravated bases blended, with the chosen stance's oscillators on top.
    fn idle_pose(&self, input: &ActorInput, stance_weight: f64, out: &mut Pose) {
        blend(&self.slack.base, &self.aggravated.base, stance_weight, out);
        let stance = if stance_weight < 0.5 { &self.slack } else { &self.aggravated };
        let seed = input.id.map_or(input.seed, f64::from);
        apply_motion(&stance.motion, out, input.idle_time.unwrap_or(0.0), seed);
    }

    /// Composes the actor and writes every bone's rigid transform, in body order, to `out`.
    pub fn compose(&self, input: &ActorInput, scratch: &mut Scratch, out: &mut [BoneXform]) {
        let pose = self.compose_pose(input, scratch);
        forward_kinematics(&self.body, pose.root, &pose.rot, out);
    }
}
