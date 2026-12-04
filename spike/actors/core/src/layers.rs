//! The layers that go on a base pose: idle oscillators, the ground fit, action overlays, head yaw.

use std::f64::consts::PI;

use crate::figure::{Humanoid, OverlayClip, Oscillator, Pose};
use crate::math::{
    IDENTITY, Mat3, Vec3, clamp, euler_to_mat, mul_mm, rot_axis, rot_x, rot_y, rot_z, transpose,
};
use crate::pose::{BoneXform, forward_kinematics};

/// How far the ground fit's smooth minimum may undershoot: metres, times ln of the near-tied corners.
pub const GROUND_SMOOTHING: f64 = 0.006;

/// The idle oscillator's phase from a seed and its salt. The seed must be stable for an actor (its handle
/// index), or its idle differs between machines.
pub fn phase_for(seed: f64, salt: f64) -> f64 {
    let h = (seed * 12.9898 + salt * 78.233).sin() * 43_758.5453;
    (h - h.floor()) * 2.0 * PI
}

/// Each oscillator right-multiplies its bones' rotations, in list order; the root is unchanged.
pub fn apply_motion(motion: &[Oscillator], pose: &mut Pose, time: f64, seed: f64) {
    for oscillator in motion {
        let angle = (2.0 * PI * time / oscillator.period + phase_for(seed, oscillator.salt)).sin() * oscillator.amplitude;
        for &(bone, axis, scale) in &oscillator.bones {
            let turn = match axis {
                0 => rot_x(angle * scale),
                1 => rot_y(angle * scale),
                _ => rot_z(angle * scale),
            };
            pose.rot[bone] = mul_mm(&pose.rot[bone], &turn);
        }
    }
}

/// Room for the ground fit's work: every bone's transform and every extent corner's height.
pub struct FitScratch {
    xforms: Vec<BoneXform>,
    heights: Vec<f64>,
}

impl FitScratch {
    pub fn new(figure: &Humanoid) -> Self {
        Self {
            xforms: vec![BoneXform::IDENTITY; figure.body.bones.len()],
            heights: Vec::with_capacity(figure.body.extents.len() * 8),
        }
    }

    pub fn xforms(&mut self) -> &mut [BoneXform] {
        &mut self.xforms
    }
}

/// Root height that puts the lowest extent corner on the ground, for these rotations. `smoothing` folds a
/// smooth minimum over the corners instead of a hard one; 0 is exact.
pub fn ground_offset(figure: &Humanoid, rot: &[Mat3], smoothing: f64, scratch: &mut FitScratch) -> f64 {
    forward_kinematics(&figure.body, [0.0; 3], rot, &mut scratch.xforms);
    scratch.heights.clear();
    for extent in &figure.body.extents {
        let BoneXform { r, t } = scratch.xforms[extent.bone];
        // The corners in the order x, y, z each take min then max.
        for x in [extent.min[0], extent.max[0]] {
            for y in [extent.min[1], extent.max[1]] {
                for z in [extent.min[2], extent.max[2]] {
                    scratch.heights.push(r[3] * x + r[4] * y + r[5] * z + t[1]);
                }
            }
        }
    }
    if scratch.heights.is_empty() {
        return 0.0;
    }
    let lowest = scratch.heights.iter().copied().fold(f64::INFINITY, f64::min);
    if smoothing <= 0.0 {
        return -lowest;
    }
    let mut sum = 0.0;
    for h in &scratch.heights {
        sum += (-(h - lowest) / smoothing).exp();
    }
    -(lowest - smoothing * sum.ln())
}

/// The walk's own rotation scaled toward the identity by `weight`: the same axis, a smaller angle.
fn blend_arm_base(base: &Mat3, weight: f64) -> Mat3 {
    if weight >= 1.0 {
        return *base;
    }
    let angle = clamp((base[0] + base[4] + base[8] - 1.0) / 2.0, -1.0, 1.0).acos();
    if weight <= 0.0 || angle < 1e-9 {
        return IDENTITY;
    }
    let sin = angle.sin();
    let axis = [(base[7] - base[5]) / (2.0 * sin), (base[2] - base[6]) / (2.0 * sin), (base[3] - base[1]) / (2.0 * sin)];
    rot_axis(axis, angle * 180.0 * weight / PI)
}

/// Composes the overlay at `time` onto `pose`, then re-grounds the root and lowers it by the frame's drop.
/// Values are linear between frames, a stored frame exactly at one.
pub fn apply_overlay(
    figure: &Humanoid,
    clip: &OverlayClip,
    pose: &mut Pose,
    time: f64,
    side: f64,
    scratch: &mut FitScratch,
) {
    let u = clamp(time / clip.duration, 0.0, 1.0) * (clip.frames.len() - 1) as f64;
    let i = u.floor() as usize;
    let w = u - i as f64;
    let a = &clip.frames[i];
    let b = (w != 0.0).then(|| &clip.frames[i + 1]);
    let lerp = |x: f64, y: f64| x + (y - x) * w;
    let walk_weight = b.map_or(a.walk_blend_weight, |b| lerp(a.walk_blend_weight, b.walk_blend_weight));
    let drop = b.map_or(a.drop_metres, |b| lerp(a.drop_metres, b.drop_metres));
    let z_scale = if clip.side_scales_z { side } else { 1.0 };
    for bone in 0..pose.rot.len() {
        if !(a.present[bone] || b.is_some_and(|b| b.present[bone])) {
            continue;
        }
        let from = a.angles[bone];
        let [x, y, z] = b.map_or(from, |b| {
            let to = b.angles[bone];
            [lerp(from[0], to[0]), lerp(from[1], to[1]), lerp(from[2], to[2])]
        });
        let base = if clip.walk_blend[bone] { blend_arm_base(&pose.rot[bone], walk_weight) } else { pose.rot[bone] };
        pose.rot[bone] = mul_mm(&base, &euler_to_mat(x, y, z * z_scale));
    }
    pose.root[1] = ground_offset(figure, &pose.rot, GROUND_SMOOTHING, scratch) - drop;
}

/// A joint's turns in degrees (flex, twist, abduct) from a rotation, in its frame.
fn joint_angles(frame: &Mat3, rotation: &Mat3) -> Vec3 {
    let local = mul_mm(&transpose(frame), &mul_mm(rotation, frame));
    let deg = 180.0 / PI;
    [local[7].atan2(local[8]) * deg, clamp(-local[6], -1.0, 1.0).asin() * deg, local[3].atan2(local[0]) * deg]
}

fn joint_rotation(frame: &Mat3, angles: Vec3) -> Mat3 {
    mul_mm(frame, &mul_mm(&mul_mm(&rot_z(angles[2]), &mul_mm(&rot_y(angles[1]), &rot_x(angles[0]))), &transpose(frame)))
}

/// Turns the head `yaw` radians about its own y, innermost, held to its limits where it is a framed joint.
pub fn apply_head_yaw(figure: &Humanoid, pose: &mut Pose, yaw: f64) {
    if yaw == 0.0 {
        return;
    }
    let head = figure.body.head;
    let turned = mul_mm(&pose.rot[head], &rot_y(yaw * 180.0 / PI));
    pose.rot[head] = match &figure.body.bones[head].joint {
        None => turned,
        Some(joint) => {
            let [flex, twist, abduct] = joint_angles(&joint.frame, &turned);
            let held = [
                clamp(flex, joint.flex[0], joint.flex[1]),
                clamp(twist, joint.twist[0], joint.twist[1]),
                clamp(abduct, joint.abduct[0], joint.abduct[1]),
            ];
            joint_rotation(&joint.frame, held)
        }
    };
}
