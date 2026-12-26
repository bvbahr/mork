//! The layers that go on a base pose: idle oscillators, the ground fit, action overlays, head yaw, bends.

use std::f64::consts::PI;

use super::arena::{Arena, Full};
use super::math::{
    IDENTITY, IDENTITY_Q, Mat3, Vec3, clamp, euler_to_mat, mat_to_quat, mul_mm, quat_to_mat, rot_axis, rot_x, rot_y,
    rot_z, slerp, transpose,
};
use super::pose::{BoneXform, forward_kinematics};
use super::rig::{Body, Joint, Oscillator, OverlayClip, OverlayFrames, Pose};

/// How far the ground fit's smooth minimum may undershoot: metres, times ln of the near-tied corners.
pub const GROUND_SMOOTHING: f64 = 0.006;

/// The idle oscillator's phase from a seed and its salt. The seed must be stable for an actor (its spawn
/// seed), or its idle differs between machines.
pub fn phase_for(seed: f64, salt: f64) -> f64 {
    let h = (seed * 12.9898 + salt * 78.233).sin() * 43_758.545_3;
    (h - h.floor()) * 2.0 * PI
}

/// Each oscillator right-multiplies its bones' rotations, in list order; the root is unchanged.
pub fn apply_motion(motion: &[Oscillator<'_>], pose: &mut Pose<'_>, time: f64, seed: f64) {
    for oscillator in motion {
        let angle =
            (2.0 * PI * time / oscillator.period + phase_for(seed, oscillator.salt)).sin() * oscillator.amplitude;
        for swing in oscillator.bones {
            let degrees = angle * swing.scale;
            let turn = match swing.axis {
                0 => rot_x(degrees),
                1 => rot_y(degrees),
                _ => rot_z(degrees),
            };
            pose.rot[swing.bone] = mul_mm(&pose.rot[swing.bone], &turn);
        }
    }
}

/// Room for the ground fit's work: every bone's transform and every extent corner's height, for
/// the largest rig it serves.
pub struct FitScratch<'a> {
    xforms: &'a mut [BoneXform],
    heights: &'a mut [f64],
}

/// An extent box has eight corners.
const CORNERS: usize = 8;

impl<'a> FitScratch<'a> {
    pub fn new(arena: &Arena<'a>, bones: usize, extents: usize) -> Result<Self, Full> {
        Ok(Self { xforms: arena.slice(bones, BoneXform::IDENTITY)?, heights: arena.slice(extents * CORNERS, 0.0)? })
    }

    pub fn xforms(&mut self) -> &mut [BoneXform] {
        self.xforms
    }
}

/// Root height that puts the lowest extent corner on the ground, for these rotations. `smoothing` folds a
/// smooth minimum over the corners instead of a hard one; 0 is exact.
pub fn ground_offset(body: &Body<'_>, rot: &[Mat3], smoothing: f64, scratch: &mut FitScratch<'_>) -> f64 {
    forward_kinematics(body, [0.0; 3], rot, scratch.xforms);
    let mut corners = 0;
    for extent in body.extents {
        let BoneXform { r, t } = scratch.xforms[extent.bone];
        // The corners in the order x, y, z each take min then max.
        for x in [extent.min[0], extent.max[0]] {
            for y in [extent.min[1], extent.max[1]] {
                for z in [extent.min[2], extent.max[2]] {
                    scratch.heights[corners] = r[3] * x + r[4] * y + r[5] * z + t[1];
                    corners += 1;
                }
            }
        }
    }
    let heights = &scratch.heights[..corners];
    if heights.is_empty() {
        return 0.0;
    }
    let lowest = heights.iter().copied().fold(f64::INFINITY, f64::min);
    if smoothing <= 0.0 {
        return -lowest;
    }
    let mut sum = 0.0;
    for h in heights {
        sum += (-(h - lowest) / smoothing).exp();
    }
    -(lowest - smoothing * sum.ln())
}

/// The walk's own rotation scaled toward the identity by `weight`: the same axis, a smaller angle.
/// Keeps skelly's off-diagonal axis formula wherever `sin(angle)` is large enough to divide by, and takes the
/// quaternion's axis otherwise so a half turn does not divide zero by zero.
fn blend_arm_base(base: &Mat3, weight: f64) -> Mat3 {
    if weight >= 1.0 {
        return *base;
    }
    let angle = clamp((base[0] + base[4] + base[8] - 1.0) / 2.0, -1.0, 1.0).acos();
    if weight <= 0.0 || angle < 1e-9 {
        return IDENTITY;
    }
    let sin = angle.sin();
    let axis = if sin > 1e-6 || angle < 1.0 {
        [(base[7] - base[5]) / (2.0 * sin), (base[2] - base[6]) / (2.0 * sin), (base[3] - base[1]) / (2.0 * sin)]
    } else {
        let [qx, qy, qz, qw] = mat_to_quat(base);
        if qw < 0.0 { [-qx, -qy, -qz] } else { [qx, qy, qz] }
    };
    rot_axis(axis, angle * 180.0 * weight / PI)
}

/// The walk's own rotation scaled toward the identity by `weight` via quaternion slerp, for glTF figures.
fn blend_arm_base_quat(base: &Mat3, weight: f64) -> Mat3 {
    if weight >= 1.0 {
        return *base;
    }
    if weight <= 0.0 {
        return IDENTITY;
    }
    quat_to_mat(&slerp(&IDENTITY_Q, &mat_to_quat(base), weight))
}

/// Composes the overlay at `time` onto `pose`, then re-grounds the root and lowers it by the frame's drop.
/// Euler overlays are linear between frames and quaternion overlays slerp between frames; a stored frame is exact.
pub fn apply_overlay(
    body: &Body<'_>,
    clip: &OverlayClip<'_>,
    pose: &mut Pose<'_>,
    time: f64,
    side: f64,
    scratch: &mut FitScratch<'_>,
) {
    let drop = apply_overlay_rotations(clip, pose, time, side);
    pose.root[1] = ground_offset(body, pose.rot, GROUND_SMOOTHING, scratch) - drop;
}

/// Applies the overlay's bone rotations at `time` onto `pose` and returns the frame's vertical drop (m),
/// without re-grounding the root.
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, clippy::cast_sign_loss)] // u is a small frame place
pub(super) fn apply_overlay_rotations(clip: &OverlayClip<'_>, pose: &mut Pose<'_>, time: f64, side: f64) -> f64 {
    match clip.frames {
        OverlayFrames::Euler(frames) => {
            let u = clamp(time / clip.duration, 0.0, 1.0) * (frames.len() - 1) as f64;
            let i = u.floor() as usize;
            let w = u - i as f64;
            let a = &frames[i];
            let b = (w != 0.0).then(|| &frames[i + 1]);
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
                let base =
                    if clip.walk_blend[bone] { blend_arm_base(&pose.rot[bone], walk_weight) } else { pose.rot[bone] };
                pose.rot[bone] = mul_mm(&base, &euler_to_mat(x, y, z * z_scale));
            }
            drop
        }
        OverlayFrames::Quat(frames) => {
            let u = clamp(time / clip.duration, 0.0, 1.0) * (frames.len() - 1) as f64;
            let i = u.floor() as usize;
            let w = u - i as f64;
            let a = &frames[i];
            let b = (w != 0.0).then(|| &frames[i + 1]);
            let lerp = |x: f64, y: f64| x + (y - x) * w;
            let walk_weight = b.map_or(a.walk_blend_weight, |b| lerp(a.walk_blend_weight, b.walk_blend_weight));
            let drop = b.map_or(a.drop_metres, |b| lerp(a.drop_metres, b.drop_metres));
            for bone in 0..pose.rot.len() {
                if !(a.present[bone] || b.is_some_and(|b| b.present[bone])) {
                    continue;
                }
                let rot = match b {
                    None => a.rotations[bone],
                    Some(b) => slerp(&a.rotations[bone], &b.rotations[bone], w),
                };
                let base = if clip.walk_blend[bone] {
                    blend_arm_base_quat(&pose.rot[bone], walk_weight)
                } else {
                    pose.rot[bone]
                };
                pose.rot[bone] = mul_mm(&base, &quat_to_mat(&rot));
            }
            drop
        }
    }
}

/// A joint's turns in degrees (flex, twist, abduct) from a rotation, read in the joint's frame and its own order
/// (`Joint::pronates`), as skelly-assets' site/kinematics.mjs `jointAngles` reads them. The middle turn reads back
/// within a quarter turn either way: a ball joint's twist, a pronating joint's abduct.
pub fn joint_angles(joint: &Joint, rotation: &Mat3) -> Vec3 {
    let local = mul_mm(&transpose(&joint.frame), &mul_mm(rotation, &joint.frame));
    let deg = 180.0 / PI;
    if joint.pronates {
        [local[7].atan2(local[4]) * deg, local[2].atan2(local[0]) * deg, clamp(-local[1], -1.0, 1.0).asin() * deg]
    } else {
        [local[7].atan2(local[8]) * deg, clamp(-local[6], -1.0, 1.0).asin() * deg, local[3].atan2(local[0]) * deg]
    }
}

/// The rotation of a joint's turns in degrees (flex, twist, abduct), composed in its own order in its frame, as
/// site/kinematics.mjs `jointRotation` composes them: a ball joint abducts, twists, then flexes, innermost; one that
/// pronates flexes, abducts, then twists, innermost.
pub fn joint_rotation(joint: &Joint, [flex, twist, abduct]: Vec3) -> Mat3 {
    let local = if joint.pronates {
        mul_mm(&rot_x(flex), &mul_mm(&rot_z(abduct), &rot_y(twist)))
    } else {
        mul_mm(&rot_z(abduct), &mul_mm(&rot_y(twist), &rot_x(flex)))
    };
    mul_mm(&joint.frame, &mul_mm(&local, &transpose(&joint.frame)))
}

/// The turns held to the limits of `joint`.
fn clamped(joint: &Joint, [flex, twist, abduct]: Vec3) -> Vec3 {
    [
        clamp(flex, joint.flex[0], joint.flex[1]),
        clamp(twist, joint.twist[0], joint.twist[1]),
        clamp(abduct, joint.abduct[0], joint.abduct[1]),
    ]
}

/// `rotation` held to the limits of `joint`, its turns read and rebuilt in the joint's order, as site/kinematics.mjs
/// holds a bone (`held`: `jointRotation` of `clampJointAngles` of `jointAngles`).
pub fn held(joint: &Joint, rotation: &Mat3) -> Mat3 {
    joint_rotation(joint, clamped(joint, joint_angles(joint, rotation)))
}

/// Turns the head `yaw` radians about its own y, innermost, held to its limits where it is a framed joint.
pub fn apply_head_yaw(body: &Body<'_>, pose: &mut Pose<'_>, yaw: f64) {
    if yaw == 0.0 {
        return;
    }
    let head = body.head;
    let turned = mul_mm(&pose.rot[head], &rot_y(yaw * 180.0 / PI));
    pose.rot[head] = match &body.bones[head].joint {
        Some(joint) => held(joint, &turned),
        None => turned,
    };
}

/// Bends the framed joint `bone` `radians` up (down when negative): its flex turns by that much in the joint's own
/// order, its twist and abduct kept, held to its limits. A rig's flex is forward, so up is against it. Flex is a ball
/// joint's innermost turn and a pronating joint's outermost, so a forearm bends at the elbow's hinge whatever its
/// twist. The pose bent is taken to be within the limits already, as the clips' authored poses are: the limits hold
/// the bent pose, so a clip past them would be pulled back to them by any bend at all.
pub fn apply_bend(body: &Body<'_>, pose: &mut Pose<'_>, bone: usize, radians: f64) {
    if radians == 0.0 {
        return;
    }
    let joint = body.bones[bone].joint.as_ref().expect("a bent bone is a framed joint");
    let [flex, twist, abduct] = joint_angles(joint, &pose.rot[bone]);
    pose.rot[bone] = joint_rotation(joint, clamped(joint, [flex - radians * 180.0 / PI, twist, abduct]));
}
