//! Doll gait selection and posing are mork's orchestration, not claimed by mob conformance.

mod fixtures;

use std::f64::consts::{FRAC_PI_2, TAU};

use mork_core::actors::arena::OwnedBlock;
use mork_core::actors::compose::{Action, CommonInput, DollInput, Scratch};
use mork_core::actors::doll::{Doll, PitchShare};
use mork_core::actors::layers::{apply_bend, joint_angles, joint_rotation};
use mork_core::actors::manifest::{Drawn, Manifest};
use mork_core::actors::math::{IDENTITY, Mat3, mul_mm, mul_mv, rot_x, rot_y, transpose};
use mork_core::actors::motion::Support;
use mork_core::actors::pose::{BoneXform, blend, forward_kinematics, sample_clip};
use mork_core::actors::rig::{Pose, PoseRef};
use mork_core::actors::stamp::STAMP_FILE;
use mork_core::build::BuildKind;
use mork_core::content::SharedContent;

fn with_doll(run: impl FnOnce(Doll<'_>)) {
    let assets = mork_test_support::assets::unpacked(STAMP_FILE);
    let folder = mork_test_support::content::compiled("base");
    let shared = SharedContent::load(&folder).expect("the base shared content loads");
    let actors = shared.actors();
    let model = &actors.kinds[&actors.player].model;
    let manifest = Manifest::load(&assets).expect("manifest");
    let Drawn::Doll(entry) = manifest.resolve(model).expect("model") else {
        panic!("the player is a doll");
    };
    let files = manifest.doll_files(&assets, entry).expect("files");
    let doll_content = fixtures::player_doll();
    let mut block = OwnedBlock::new(Doll::footprint(&files, &doll_content).expect("footprint"));
    let doll = Doll::load(&block.arena(), &files, &doll_content).expect("doll");
    run(doll);
}

fn same_pose(actual: PoseRef<'_>, expected: PoseRef<'_>) {
    for (a, b) in actual.root.iter().zip(expected.root) {
        assert!((a - b).abs() < 1e-11, "root {a} versus {b}");
    }
    for (a, b) in actual.rot.iter().flatten().zip(expected.rot.iter().flatten()) {
        assert!((a - b).abs() < 1e-11, "rotation {a} versus {b}");
    }
}

#[test]
fn gait_selection_clamps_and_interpolates_the_authored_speeds_and_strides() {
    with_doll(|doll| {
        let gaits = doll.clips.gaits;
        assert!(gaits.len() >= 2, "the player doll exercises blending");
        let slow = doll.clips.gait_blend(0.0);
        assert_eq!(slow.lower.speed_metres_per_second, gaits[0].speed_metres_per_second);
        assert_eq!(slow.stride_metres(), gaits[0].stride_metres);
        let last = gaits.last().expect("gaits");
        assert_eq!(doll.clips.gait_blend(last.speed_metres_per_second * 2.0).stride_metres(), last.stride_metres);
        for pair in gaits.windows(2) {
            let speed = pair[0].speed_metres_per_second.midpoint(pair[1].speed_metres_per_second);
            let selected = doll.clips.gait_blend(speed);
            assert_eq!(selected.lower.speed_metres_per_second, pair[0].speed_metres_per_second);
            assert_eq!(selected.upper.speed_metres_per_second, pair[1].speed_metres_per_second);
            assert!((selected.weight - 0.5).abs() < 1e-12);
            assert!((selected.stride_metres() - pair[0].stride_metres.midpoint(pair[1].stride_metres)).abs() < 1e-12);
        }
    });
}

#[test]
fn authored_speeds_sample_their_own_clip_and_intermediate_speeds_share_one_phase() {
    with_doll(|doll| {
        let bones = doll.rig.body.bones.len();
        let mut block = OwnedBlock::new(fixtures::BLOCK_BYTES);
        let mut scratch = Scratch::new(&block.arena(), bones, doll.rig.body.extents.len()).expect("scratch");
        let mut a = vec![IDENTITY; bones];
        let mut b = vec![IDENTITY; bones];
        let mut expected = vec![IDENTITY; bones];
        for cursor in [0.0, 0.25, 0.75] {
            for gait in doll.clips.gaits {
                let mut expected = Pose { root: [0.0; 3], rot: &mut expected };
                sample_clip(&gait.clip, cursor, &mut expected);
                let input = CommonInput { speed: gait.speed_metres_per_second, ..CommonInput::default() };
                let state = DollInput { gait_phase: cursor * TAU, ..DollInput::default() };
                same_pose(doll.compose_pose(&input, &state, &mut scratch), expected.as_ref());
            }
            for pair in doll.clips.gaits.windows(2) {
                let mut a = Pose { root: [0.0; 3], rot: &mut a };
                let mut b = Pose { root: [0.0; 3], rot: &mut b };
                let mut expected = Pose { root: [0.0; 3], rot: &mut expected };
                sample_clip(&pair[0].clip, cursor, &mut a);
                sample_clip(&pair[1].clip, cursor, &mut b);
                blend(a.as_ref(), b.as_ref(), 0.5, &mut expected);
                let speed = pair[0].speed_metres_per_second.midpoint(pair[1].speed_metres_per_second);
                let input = CommonInput { speed, ..CommonInput::default() };
                let state = DollInput { gait_phase: cursor * TAU, ..DollInput::default() };
                same_pose(doll.compose_pose(&input, &state, &mut scratch), expected.as_ref());
            }
        }
    });
}

/// The doll's pose for `input` and `doll`, as world transforms.
fn posed(doll: &Doll<'_>, input: &CommonInput, state: &DollInput, scratch: &mut Scratch<'_>) -> Vec<BoneXform> {
    let mut out = vec![BoneXform::IDENTITY; doll.rig.body.bones.len()];
    doll.compose(input, state, scratch, &mut out);
    out
}

#[test]
fn off_the_ground_the_pose_fades_to_the_held_idle() {
    with_doll(|doll| {
        assert!(doll.clips.rising.is_none() && doll.clips.falling.is_none(), "the player doll's airborne roles hold");
        let bones = doll.rig.body.bones.len();
        let mut block = OwnedBlock::new(fixtures::BLOCK_BYTES);
        let mut scratch = Scratch::new(&block.arena(), bones, doll.rig.body.extents.len()).expect("scratch");
        let gait = doll.clips.gaits[0];
        let moving = CommonInput { speed: gait.speed_metres_per_second, ..CommonInput::default() };
        let standing = CommonInput { speed: 0.0, ..moving };
        let phased = DollInput { gait_phase: 1.0, ..DollInput::default() };
        let mut ground = vec![IDENTITY; bones];
        let mut ground = Pose { root: [0.0; 3], rot: &mut ground };
        ground.copy_from(doll.compose_pose(&moving, &phased, &mut scratch));
        let mut idle = vec![IDENTITY; bones];
        let mut idle = Pose { root: [0.0; 3], rot: &mut idle };
        idle.copy_from(doll.compose_pose(&standing, &phased, &mut scratch));
        for support in [Support::Rising, Support::Falling, Support::Grounded] {
            let air = DollInput { support, stage_seconds: 0.2, airborne: 1.0, ..phased.clone() };
            same_pose(doll.compose_pose(&moving, &air, &mut scratch), idle.as_ref());
            let mut half = vec![IDENTITY; bones];
            let mut half = Pose { root: [0.0; 3], rot: &mut half };
            blend(ground.as_ref(), idle.as_ref(), 0.5, &mut half);
            let fading = DollInput { airborne: 0.5, ..air };
            same_pose(doll.compose_pose(&moving, &fading, &mut scratch), half.as_ref());
        }
    });
}

#[test]
fn the_lower_body_turns_about_the_root_and_the_counter_bone_keeps_the_body_above_on_the_facing() {
    with_doll(|doll| {
        let body = &doll.rig.body;
        let mut block = OwnedBlock::new(fixtures::BLOCK_BYTES);
        let mut scratch = Scratch::new(&block.arena(), body.bones.len(), body.extents.len()).expect("scratch");
        let input = CommonInput { speed: doll.clips.gaits[0].speed_metres_per_second, ..CommonInput::default() };
        let phased = DollInput { gait_phase: 2.0, ..DollInput::default() };
        let counter = doll.lower_body.counter_bone;
        let root = body.bones[counter].parent.expect("the root's child");
        let straight = posed(&doll, &input, &phased, &mut scratch);
        let radians = doll.lower_body.yaw_limit;
        let turned = posed(&doll, &input, &DollInput { lower_body_turn: radians, ..phased }, &mut scratch);
        let turn = rot_y(radians.to_degrees());
        let close = |a: &[f64], b: &[f64]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-9);
        assert!(close(&turned[root].r, &mul_mm(&turn, &straight[root].r)), "the root turns");
        assert!(close(&turned[counter].r, &straight[counter].r), "the counter bone keeps its world turn");
        assert!(close(&turned[body.head].r, &straight[body.head].r), "so does the head above it");
        // A foot, under the root and not the counter bone, turns about the vertical through the root bone's head.
        let foot = body.bone_index("foot.L").expect("a foot");
        let pivot = straight[root].t;
        let at = |x: &BoneXform| {
            let head = body.bones[foot].head;
            let r = mul_mv(&x.r, &head);
            [r[0] + x.t[0], r[1] + x.t[1], r[2] + x.t[2]]
        };
        let (before, after) = (at(&straight[foot]), at(&turned[foot]));
        let pivot_head = {
            let head = body.bones[root].head;
            let r = mul_mv(&straight[root].r, &head);
            [r[0] + pivot[0], r[1] + pivot[1], r[2] + pivot[2]]
        };
        let swung = mul_mv(&turn, &[before[0] - pivot_head[0], before[1] - pivot_head[1], before[2] - pivot_head[2]]);
        let expected = [swung[0] + pivot_head[0], swung[1] + pivot_head[1], swung[2] + pivot_head[2]];
        assert!(close(&after, &expected), "{after:?} against {expected:?}");
    });
}

#[test]
fn the_pitch_bends_the_upper_body_by_its_shares_and_no_further_than_its_joints() {
    with_doll(|doll| {
        let body = &doll.rig.body;
        let mut block = OwnedBlock::new(fixtures::BLOCK_BYTES);
        let mut scratch = Scratch::new(&block.arena(), body.bones.len(), body.extents.len()).expect("scratch");
        let still = CommonInput::default();
        let mut pitched = |pitch| posed(&doll, &still, &DollInput { pitch, ..DollInput::default() }, &mut scratch);
        let level = pitched(0.0);
        // Where the head looks, as the height of its forward over the ground.
        let rise = |pose: &[BoneXform]| mul_mv(&pose[body.head].r, &[0.0, 0.0, 1.0])[1];
        let (up, down) = (pitched(0.3), pitched(-0.3));
        assert!(rise(&up) > rise(&level) + 0.1 && rise(&down) < rise(&level) - 0.1, "up and down");
        assert!(rise(&pitched(0.6)) > rise(&up), "further up");
        // The legs are no pitch bone's, so they stand as they were.
        let foot = body.bone_index("foot.L").expect("a foot");
        assert_eq!((up[foot].r, up[foot].t), (level[foot].r, level[foot].t));
        let local = |pose: &[BoneXform], bone: usize| -> Mat3 {
            let parent = body.bones[bone].parent.expect("a pitch bone has a parent");
            mul_mm(&transpose(&pose[parent].r), &pose[bone].r)
        };
        // Within the joints' limits each bone bends its own direction's share of the pitch, up's looking up and
        // down's looking down, so the head turns by the whole of it.
        let bent = |pose: &[BoneXform], bone: usize| {
            let turn = mul_mm(&transpose(&local(&level, bone)), &local(pose, bone));
            ((turn[0] + turn[4] + turn[8] - 1.0) / 2.0).clamp(-1.0, 1.0).acos()
        };
        for (pose, shares) in [(&up, doll.pitch.up), (&down, doll.pitch.down)] {
            for share in shares {
                let name = &body.names[share.bone];
                assert!((bent(pose, share.bone) - 0.3 * share.share).abs() < 1e-9, "bone {name} bends its share");
            }
        }
        assert_ne!(doll.pitch.up, doll.pitch.down, "the base doll looks up and down by different shares");
        // Near straight up asks some bones for more than their joints bend back, so they stop at their limits
        // while the others, whose shares are still within their own, bend on. Both rest on content's shares and
        // the rig's limits, which are checked first.
        let steepest = FRAC_PI_2 - 0.05;
        let back = |bone: usize| -body.bones[bone].joint.as_ref().expect("a framed joint").flex[0];
        let (held, bending): (Vec<&PitchShare>, Vec<_>) =
            doll.pitch.up.iter().partition(|share| (share.share * steepest).to_degrees() > back(share.bone));
        assert!(!held.is_empty() && !bending.is_empty(), "some up shares pass their back limits near straight up");
        let (steep, straight_up) = (pitched(steepest), pitched(FRAC_PI_2));
        for share in held {
            for (a, b) in local(&steep, share.bone).iter().zip(&local(&straight_up, share.bone)) {
                assert!((a - b).abs() < 1e-9, "{} is held at its limit: {a} versus {b}", body.names[share.bone]);
            }
        }
        for share in bending {
            assert!(
                (share.share * FRAC_PI_2).to_degrees() < back(share.bone),
                "{} stays within",
                body.names[share.bone]
            );
            assert_ne!(
                local(&steep, share.bone),
                local(&straight_up, share.bone),
                "{} bends on",
                body.names[share.bone]
            );
        }
        // Past what every pitch bone's joint bends back, a steeper pitch bends no further.
        same_bones(&pitched(2.8), &pitched(3.1));
    });
}

/// The angle of the turn from `a` to `b`, in radians.
fn angle_between(a: &Mat3, b: &Mat3) -> f64 {
    let turn = mul_mm(&transpose(a), b);
    ((turn[0] + turn[4] + turn[8] - 1.0) / 2.0).clamp(-1.0, 1.0).acos()
}

/// A build's strike poses the layer's bones as its clip does in the actor's frame and leaves the legs walking, over
/// a turned lower body too; it fades in from its start and out to its end; and under a pitch the striking shoulder
/// takes what the spine's share leaves, so the strike turns with the look, up to the aim's upward limit.
#[test]
fn a_strike_poses_the_upper_body_over_the_walk_fades_in_and_out_and_follows_the_look() {
    with_doll(|doll| {
        let body = &doll.rig.body;
        let bones = body.bones.len();
        let mut block = OwnedBlock::new(fixtures::BLOCK_BYTES);
        let mut scratch = Scratch::new(&block.arena(), bones, body.extents.len()).expect("scratch");
        let walking = CommonInput { speed: doll.clips.gaits[0].speed_metres_per_second, ..CommonInput::default() };
        let phased = DollInput { gait_phase: 2.0, ..DollInput::default() };
        let (kind, clip, fade) = (BuildKind::Break, doll.clips.breaking, doll.action.fade_seconds);
        let striking =
            |seconds, state: &DollInput| DollInput { action: Some(Action::playing(kind, seconds)), ..state.clone() };
        let walk = posed(&doll, &walking, &phased, &mut scratch);
        let mid = clip.span / 2.0;
        assert!(fade < mid, "the base doll's strike is whole between its fades");
        // The clip's own turns in the actor's frame at `seconds`, which the layer's bones take whole between the fades.
        let clip_at = |seconds: f64| {
            let mut sampled = vec![IDENTITY; bones];
            let mut sampled = Pose { root: [0.0; 3], rot: &mut sampled };
            sample_clip(&clip, seconds, &mut sampled);
            let mut clip_world = vec![BoneXform::IDENTITY; bones];
            forward_kinematics(body, sampled.root, sampled.rot, &mut clip_world);
            clip_world
        };
        let clip_world = clip_at(mid);
        let turned = DollInput { lower_body_turn: doll.lower_body.yaw_limit, ..phased.clone() };
        for state in [&phased, &turned] {
            let under = posed(&doll, &walking, state, &mut scratch);
            let struck = posed(&doll, &walking, &striking(mid, state), &mut scratch);
            for bone in 0..bones {
                let name = &body.names[bone];
                if doll.action.posed[bone] {
                    let off =
                        struck[bone].r.iter().zip(&clip_world[bone].r).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
                    assert!(off < 1e-9, "{name} takes the clip's turn, off by {off}");
                } else {
                    assert_eq!((struck[bone].r, struck[bone].t), (under[bone].r, under[bone].t), "{name} walks on");
                }
            }
        }
        let names = |posed: bool| (0..bones).filter(move |&bone| doll.action.posed[bone] == posed);
        assert!(
            names(true).any(|bone| body.names[bone] == "hand.L")
                && names(false).any(|bone| body.names[bone] == "foot.L")
        );
        // At its start and from its end the strike takes nothing; between, it is on its way.
        same_bones(&posed(&doll, &walking, &striking(0.0, &phased), &mut scratch), &walk);
        same_bones(&posed(&doll, &walking, &striking(clip.span, &phased), &mut scratch), &walk);
        // Half way through each fade it is half there: the layer's root, under a parent the strike leaves walking,
        // turns half the way from the walk's turn to the clip's, along the shortest arc; and the hand is neither where
        // the walk has it nor where the clip has it.
        let (root, hand) = (doll.action.bone, body.bone_index("hand.L").expect("a hand"));
        for (fading, seconds) in [("in", fade / 2.0), ("out", clip.span - fade / 2.0)] {
            let partial = posed(&doll, &walking, &striking(seconds, &phased), &mut scratch);
            let full = clip_at(seconds);
            let whole_way = angle_between(&walk[root].r, &full[root].r);
            assert!(whole_way > 1e-2, "the strike turns the layer's root at {seconds} s");
            let (gone, left) =
                (angle_between(&walk[root].r, &partial[root].r), angle_between(&partial[root].r, &full[root].r));
            assert!(
                (gone - whole_way / 2.0).abs() < 1e-9 && (left - whole_way / 2.0).abs() < 1e-9,
                "fading {fading}, the root has turned {gone} and has {left} to go of {whole_way}"
            );
            for (from, what) in [(&walk, "the walk's"), (&full, "the clip's")] {
                let off = angle_between(&partial[hand].r, &from[hand].r);
                assert!(off > 1e-3, "fading {fading}, the hand is off {what} by {off}");
            }
        }
        // Under a pitch the shoulder's world turn follows the look about the actor's sideways axis: the spine's
        // share through the spine, the rest at the shoulder; a look up steeper than the aim's limit aims at the limit.
        let shoulder = doll.action.aim(kind);
        assert_eq!(body.names[shoulder], "upperArm.L");
        let still = CommonInput::default();
        let up_limit = doll.action.aim_up_limit;
        let steep = 1.2;
        assert!(0.4 < up_limit && up_limit < steep, "the base strike's aim is limited between the looks tried");
        for pitch in [0.4, -0.4, steep] {
            let level = posed(&doll, &still, &striking(mid, &DollInput::default()), &mut scratch);
            let looking = DollInput { pitch, ..DollInput::default() };
            let aimed = posed(&doll, &still, &striking(mid, &looking), &mut scratch);
            let turn = angle_between(&level[shoulder].r, &aimed[shoulder].r);
            let aim = pitch.min(up_limit);
            assert!((turn - aim.abs()).abs() < 1e-6, "the shoulder turns {turn} for a pitch of {pitch}, not {aim}");
            // The turn in the actor's frame is about its sideways axis, lifting what points ahead for a look up.
            let world = mul_mm(&aimed[shoulder].r, &transpose(&level[shoulder].r));
            let about_x = rot_x(-aim.to_degrees());
            let off = world.iter().zip(&about_x).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
            assert!(off < 1e-6, "the strike turns toward the look {pitch}, off by {off}");
        }
    });
}

/// A bend turns a joint's flex in the joint's own order and keeps its twist and abduct, held to its limits: a twisted
/// forearm, which twists last, bends at the elbow's hinge, as the spine, a ball joint, bends about its own.
#[test]
fn a_bend_turns_the_flex_of_a_joint_in_its_own_order() {
    with_doll(|doll| {
        let body = &doll.rig.body;
        for (name, pronates, turns) in [("forearm.L", true, [60.0, 50.0, 0.0]), ("spine", false, [10.0, 30.0, 15.0])] {
            let bone = body.bone_index(name).expect("a bone of the rig");
            let joint = body.bones[bone].joint.expect("a framed joint");
            assert_eq!(joint.pronates, pronates, "{name} twists last or not");
            for radians in [0.3, -0.3, 2.5, -2.5] {
                let mut rot = vec![IDENTITY; body.bones.len()];
                rot[bone] = joint_rotation(&joint, turns);
                let mut pose = Pose { root: [0.0; 3], rot: &mut rot };
                apply_bend(body, &mut pose, bone, radians);
                let [flex, twist, abduct] = joint_angles(&joint, &pose.rot[bone]);
                let bent = (turns[0] - radians.to_degrees()).clamp(joint.flex[0], joint.flex[1]);
                for (what, got, want) in
                    [("flex", flex, bent), ("twist", twist, turns[1]), ("abduct", abduct, turns[2])]
                {
                    assert!((got - want).abs() < 1e-9, "{name} bent {radians}: {what} {got}, not {want}");
                }
            }
        }
    });
}

fn same_bones(actual: &[BoneXform], expected: &[BoneXform]) {
    for (a, b) in actual.iter().zip(expected) {
        for (a, b) in a.r.iter().chain(&a.t).zip(b.r.iter().chain(&b.t)) {
            assert!((a - b).abs() < 1e-9, "{a} versus {b}");
        }
    }
}

/// A climber's head turns toward the look by the look less the body (`DollInput::head_yaw`), about its own vertical
/// and no further than its joint allows: a look past the joint's twist, behind the body included, holds the head
/// twisted as far as it goes that way, and nothing but the head turns.
#[test]
fn the_head_turns_to_the_look_no_further_than_its_joint() {
    with_doll(|doll| {
        let body = &doll.rig.body;
        let joint = body.bones[body.head].joint.as_ref().expect("the head is a framed joint");
        let [low, high] = joint.twist;
        assert!(low > -90.0 && high < 90.0, "the head turns short of a quarter turn: {low}..{high}");
        let mut block = OwnedBlock::new(fixtures::BLOCK_BYTES);
        let mut scratch = Scratch::new(&block.arena(), body.bones.len(), body.extents.len()).expect("scratch");
        let still = CommonInput::default();
        let climbing = DollInput { support: Support::Rising, airborne: 1.0, ..DollInput::default() };
        let mut turned = |degrees: f64| {
            let head_yaw = degrees.to_radians();
            posed(&doll, &still, &DollInput { head_yaw, ..climbing.clone() }, &mut scratch)
        };
        // Where the head faces, as a heading about the vertical from +z toward +x.
        let heading = |pose: &[BoneXform]| {
            let [x, _, z] = mul_mv(&pose[body.head].r, &[0.0, 0.0, 1.0]);
            x.atan2(z).to_degrees()
        };
        let straight = turned(0.0);
        let local = |pose: &[BoneXform]| {
            let parent = body.bones[body.head].parent.expect("the head has a parent");
            mul_mm(&transpose(&pose[parent].r), &pose[body.head].r)
        };
        for degrees in [-170.0, -90.0, -30.0, -10.0, 10.0, 30.0, 90.0, 170.0] {
            let pose = turned(degrees);
            let [flex, twist, abduct] = joint_angles(joint, &local(&pose));
            let within = |angle: f64, [low, high]: [f64; 2]| angle >= low - 1e-9 && angle <= high + 1e-9;
            assert!(
                within(flex, joint.flex) && within(twist, joint.twist) && within(abduct, joint.abduct),
                "looking {degrees} degrees off the body, the head is held to its joint: {flex}, {twist}, {abduct}"
            );
            let turn = heading(&pose) - heading(&straight);
            if (low..=high).contains(&degrees) {
                assert!((turn - degrees).abs() < 1.0, "looking {degrees} degrees off the body turns the head {turn}");
            } else {
                let limit = if degrees > 0.0 { high } else { low };
                assert!((twist - limit).abs() < 1e-6, "looking {degrees} degrees off the body twists the head {twist}");
                assert!(turn * degrees > 0.0, "looking {degrees} degrees off the body turns the head {turn}");
            }
            for bone in (0..body.bones.len()).filter(|&bone| bone != body.head) {
                assert_eq!(
                    (pose[bone].r, pose[bone].t),
                    (straight[bone].r, straight[bone].t),
                    "{} stays as it was",
                    body.names[bone]
                );
            }
        }
        let mut past = |degrees: f64| turned(degrees)[body.head].r;
        assert_eq!(past(90.0), past(170.0), "a look past the joint holds the head at its twist");
        assert_eq!(past(-90.0), past(-170.0), "the other way too");
    });
}
