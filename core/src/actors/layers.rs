//! The layers that go on a base pose: idle oscillators, the ground fit, action overlays, head yaw, bends.

use std::f64::consts::PI;

use super::arena::{Arena, Full};
use super::math::{IDENTITY, Mat3, Vec3, clamp, euler_to_mat, mul_mm, rot_axis, rot_x, rot_y, rot_z, transpose};
use super::pose::{BoneXform, forward_kinematics};
use super::rig::{Body, Joint, Oscillator, OverlayClip, Pose};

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
fn blend_arm_base(base: &Mat3, weight: f64) -> Mat3 {
    if weight >= 1.0 {
        return *base;
    }
    let angle = clamp((base[0] + base[4] + base[8] - 1.0) / 2.0, -1.0, 1.0).acos();
    if weight <= 0.0 || angle < 1e-9 {
        return IDENTITY;
    }
    let sin = angle.sin();
    let axis =
        [(base[7] - base[5]) / (2.0 * sin), (base[2] - base[6]) / (2.0 * sin), (base[3] - base[1]) / (2.0 * sin)];
    rot_axis(axis, angle * 180.0 * weight / PI)
}

/// Composes the overlay at `time` onto `pose`, then re-grounds the root and lowers it by the frame's drop.
/// Values are linear between frames, a stored frame exactly at one.
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, clippy::cast_sign_loss)] // u is a small frame place
pub fn apply_overlay(
    body: &Body<'_>,
    clip: &OverlayClip<'_>,
    pose: &mut Pose<'_>,
    time: f64,
    side: f64,
    scratch: &mut FitScratch<'_>,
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
    pose.root[1] = ground_offset(body, pose.rot, GROUND_SMOOTHING, scratch) - drop;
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

/// `rotation` held to the limits of `joint`, where the bone is a framed joint.
fn held(joint: Option<&Joint>, rotation: Mat3) -> Mat3 {
    let Some(joint) = joint else { return rotation };
    let [flex, twist, abduct] = joint_angles(&joint.frame, &rotation);
    let held = [
        clamp(flex, joint.flex[0], joint.flex[1]),
        clamp(twist, joint.twist[0], joint.twist[1]),
        clamp(abduct, joint.abduct[0], joint.abduct[1]),
    ];
    joint_rotation(&joint.frame, held)
}

/// Turns the head `yaw` radians about its own y, innermost, held to its limits where it is a framed joint.
pub fn apply_head_yaw(body: &Body<'_>, pose: &mut Pose<'_>, yaw: f64) {
    if yaw == 0.0 {
        return;
    }
    let head = body.head;
    let turned = mul_mm(&pose.rot[head], &rot_y(yaw * 180.0 / PI));
    pose.rot[head] = held(body.bones[head].joint.as_ref(), turned);
}

/// Bends the framed joint `bone` `radians` up, innermost (down when negative), held to its limits. A rig's flex
/// is forward, so up is against it. The limits hold in flex, twist, abduct order, which a bone that twists last
/// (`DollRig::pronates`) does not keep, so the doll's loading refuses to bend one. The pose bent is taken to be
/// within the limits already, as the clips' authored poses are: the limits hold the bent pose, so a clip past them
/// would be pulled back to them by any bend at all.
pub fn apply_bend(body: &Body<'_>, pose: &mut Pose<'_>, bone: usize, radians: f64) {
    if radians == 0.0 {
        return;
    }
    let joint = body.bones[bone].joint.as_ref().expect("a bent bone is a framed joint");
    let bend = joint_rotation(&joint.frame, [-radians * 180.0 / PI, 0.0, 0.0]);
    pose.rot[bone] = held(Some(joint), mul_mm(&pose.rot[bone], &bend));
}
