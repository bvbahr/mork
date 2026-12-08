//! Poses: sampling a clip, blending two poses, and forward kinematics to rigid bone transforms. Every function
//! writes into a caller-owned buffer.

use super::math::{IDENTITY, Mat3, Vec3, clamp, mat_to_quat, quat_to_mat, slerp};
use super::rig::{Body, Easing, Pose, PoseClip, PoseRef};

/// A bone's rigid transform from rest to posed: `p' = r * p + t`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoneXform {
    pub r: Mat3,
    pub t: Vec3,
}

impl BoneXform {
    pub const IDENTITY: Self = Self { r: IDENTITY, t: [0.0; 3] };
}

/// World transforms of every bone for `rot` about each bone's head, the root translated by `root`.
/// `T_b = T_parent * translate(head) * R_b * translate(-head)`; bones come parents first.
pub fn forward_kinematics(body: &Body<'_>, root: Vec3, rot: &[Mat3], out: &mut [BoneXform]) {
    for (i, bone) in body.bones.iter().enumerate() {
        let r = &rot[i];
        let [hx, hy, hz] = bone.head;
        let ltx = hx - (r[0] * hx + r[1] * hy + r[2] * hz);
        let lty = hy - (r[3] * hx + r[4] * hy + r[5] * hz);
        let ltz = hz - (r[6] * hx + r[7] * hy + r[8] * hz);
        let Some(parent) = bone.parent else {
            out[i] = BoneXform { r: *r, t: [ltx + root[0], lty + root[1], ltz + root[2]] };
            continue;
        };
        let BoneXform { r: pr, t: pt } = out[parent];
        out[i] = BoneXform {
            r: [
                pr[0] * r[0] + pr[1] * r[3] + pr[2] * r[6],
                pr[0] * r[1] + pr[1] * r[4] + pr[2] * r[7],
                pr[0] * r[2] + pr[1] * r[5] + pr[2] * r[8],
                pr[3] * r[0] + pr[4] * r[3] + pr[5] * r[6],
                pr[3] * r[1] + pr[4] * r[4] + pr[5] * r[7],
                pr[3] * r[2] + pr[4] * r[5] + pr[5] * r[8],
                pr[6] * r[0] + pr[7] * r[3] + pr[8] * r[6],
                pr[6] * r[1] + pr[7] * r[4] + pr[8] * r[7],
                pr[6] * r[2] + pr[7] * r[5] + pr[8] * r[8],
            ],
            t: [
                pr[0] * ltx + pr[1] * lty + pr[2] * ltz + pt[0],
                pr[3] * ltx + pr[4] * lty + pr[5] * ltz + pt[1],
                pr[6] * ltx + pr[7] * lty + pr[8] * ltz + pt[2],
            ],
        };
    }
}

/// `a` at `t` of 0 and `b` at 1: the root by lerp, each rotation by quaternion slerp.
pub fn blend(a: PoseRef<'_>, b: PoseRef<'_>, t: f64, out: &mut Pose<'_>) {
    if t <= 0.0 {
        out.copy_from(a);
        return;
    }
    if t >= 1.0 {
        out.copy_from(b);
        return;
    }
    for k in 0..3 {
        out.root[k] = a.root[k] * (1.0 - t) + b.root[k] * t;
    }
    for ((o, ra), rb) in out.rot.iter_mut().zip(a.rot).zip(b.rot) {
        *o = quat_to_mat(&slerp(&mat_to_quat(ra), &mat_to_quat(rb), t));
    }
}

/// `pose` moved toward `other` by `t`, as `blend` writes it from the two.
pub fn blend_toward(pose: &mut Pose<'_>, other: PoseRef<'_>, t: f64) {
    if t <= 0.0 {
        return;
    }
    if t >= 1.0 {
        pose.copy_from(other);
        return;
    }
    for k in 0..3 {
        pose.root[k] = pose.root[k] * (1.0 - t) + other.root[k] * t;
    }
    for (o, rb) in pose.rot.iter_mut().zip(other.rot) {
        *o = quat_to_mat(&slerp(&mat_to_quat(o), &mat_to_quat(rb), t));
    }
}

fn ease(easing: Easing, w: f64) -> f64 {
    match easing {
        Easing::Linear => w,
        Easing::MinimumJerk => w * w * w * (10.0 - 15.0 * w + 6.0 * w * w),
        Easing::EaseIn => w * w,
        Easing::EaseOut => w * (2.0 - w),
    }
}

/// The two stored frames a cursor falls between and the weight of the later one. A loop's cursor is its phase,
/// wrapped; a finite clip's is seconds over its span, held at its ends.
fn clip_keys(clip: &PoseClip<'_>, cursor: f64) -> (usize, usize, f64) {
    let count = clip.frames.len();
    if count == 1 {
        return (0, 0, 0.0);
    }
    let phase = if clip.looping { ((cursor % 1.0) + 1.0) % 1.0 } else { clamp(cursor / clip.span, 0.0, 1.0) };
    let i = clip.phases.iter().rposition(|&at| at <= phase).unwrap_or(0);
    if !clip.looping && i == count - 1 {
        return (i, i, 0.0);
    }
    let j = (i + 1) % count;
    let end = if j == 0 { 1.0 } else { clip.phases[j] };
    (i, j, ease(clip.easing[i], (phase - clip.phases[i]) / (end - clip.phases[i])))
}

/// The clip's pose at `cursor`; a stored frame exactly at a key.
pub fn sample_clip(clip: &PoseClip<'_>, cursor: f64, out: &mut Pose<'_>) {
    let (i, j, w) = clip_keys(clip, cursor);
    let a = &clip.frames[i];
    if w == 0.0 {
        out.copy_from(a.pose());
        return;
    }
    let b = &clip.frames[j];
    for k in 0..3 {
        out.root[k] = a.root[k] + (b.root[k] - a.root[k]) * w;
    }
    for (bone, o) in out.rot.iter_mut().enumerate() {
        *o = quat_to_mat(&slerp(&a.quat[bone], &b.quat[bone], w));
    }
}
