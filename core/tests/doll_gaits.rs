//! Doll gait selection and posing are mork's orchestration, not claimed by mob conformance.

mod fixtures;

use std::f64::consts::TAU;

use mork_core::actors::arena::OwnedBlock;
use mork_core::actors::compose::{ActorInput, Scratch};
use mork_core::actors::doll::Doll;
use mork_core::actors::manifest::{Drawn, Manifest};
use mork_core::actors::math::IDENTITY;
use mork_core::actors::pose::{blend, sample_clip};
use mork_core::actors::rig::{Pose, PoseRef};
use mork_core::content::{ActorsContent, Content};

fn with_doll(run: impl FnOnce(Doll<'_>)) {
    let assets = mork_test_support::assets::unpacked();
    let folder = mork_test_support::content::compiled("base");
    let actors = ActorsContent::load(&folder).expect("actors");
    let model = &actors.kinds[&actors.player].model;
    let manifest = Manifest::load(&assets).expect("manifest");
    let Drawn::Doll(entry) = manifest.resolve(model, std::slice::from_ref(&model.pack)).expect("model") else {
        panic!("the player is a doll");
    };
    let files = manifest.doll_files(&assets, entry).expect("files");
    let roles = fixtures::doll_roles();
    let mut block = OwnedBlock::new(Doll::footprint(&files, &roles).expect("footprint"));
    let doll = Doll::load(&block.arena(), &files, &roles).expect("doll");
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
        assert!(gaits.len() >= 2, "the shipped figure exercises blending");
        let slow = doll.clips.gait_blend(0.0);
        assert_eq!(slow.lower.speed_metres_per_second, gaits[0].speed_metres_per_second);
        assert_eq!(slow.stride_metres(), gaits[0].stride_metres);
        let last = gaits.last().expect("gaits");
        assert_eq!(doll.clips.gait_blend(last.speed_metres_per_second * 2.0).stride_metres(), last.stride_metres);
        for pair in gaits.windows(2) {
            let speed = (pair[0].speed_metres_per_second + pair[1].speed_metres_per_second) / 2.0;
            let selected = doll.clips.gait_blend(speed);
            assert_eq!(selected.lower.speed_metres_per_second, pair[0].speed_metres_per_second);
            assert_eq!(selected.upper.speed_metres_per_second, pair[1].speed_metres_per_second);
            assert!((selected.weight - 0.5).abs() < 1e-12);
            assert!((selected.stride_metres() - (pair[0].stride_metres + pair[1].stride_metres) / 2.0).abs() < 1e-12);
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
                let input = ActorInput {
                    speed: gait.speed_metres_per_second,
                    gait_phase: cursor * TAU,
                    ..ActorInput::default()
                };
                same_pose(doll.compose_pose(&input, &mut scratch), expected.as_ref());
            }
            for pair in doll.clips.gaits.windows(2) {
                let mut a = Pose { root: [0.0; 3], rot: &mut a };
                let mut b = Pose { root: [0.0; 3], rot: &mut b };
                let mut expected = Pose { root: [0.0; 3], rot: &mut expected };
                sample_clip(&pair[0].clip, cursor, &mut a);
                sample_clip(&pair[1].clip, cursor, &mut b);
                blend(a.as_ref(), b.as_ref(), 0.5, &mut expected);
                let input = ActorInput {
                    speed: (pair[0].speed_metres_per_second + pair[1].speed_metres_per_second) / 2.0,
                    gait_phase: cursor * TAU,
                    ..ActorInput::default()
                };
                same_pose(doll.compose_pose(&input, &mut scratch), expected.as_ref());
            }
        }
    });
}
