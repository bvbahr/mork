//! The Rust composer against fixtures that skelly-assets' own JavaScript generates
//! (tools/fixtures/gen.mjs): every output within 1e-11 of the JavaScript's, as matrix entries and
//! metres (D-BRIC4XEFD4VCJ7SO). The port is f64 like the JavaScript, so observed differences are
//! rounding noise, near 1e-15; 1e-11 still catches any logic error. The dolls are read from the
//! unpacked release, as a kind draws them, and checked against the same JavaScript (tools/fixtures/dolls.mjs),
//! their joints in each one's own order among them.

// A pose's `root` and `rot` keep the composer's names.
#![allow(clippy::similar_names)]

mod fixtures;

use std::collections::BTreeMap;

use mork_core::actors::arena::{Arena, OwnedBlock};
use mork_core::actors::compose::{CommonInput, MobInput, Scratch, flinch_side_for_id};
use mork_core::actors::doll::{ClipName, Doll, RoleMap, RoleMapFields};
use mork_core::actors::layers::{
    FitScratch, apply_head_yaw, apply_motion, apply_overlay, ground_offset, held, joint_angles, joint_rotation,
    phase_for,
};
use mork_core::actors::manifest::{Drawn, Manifest};
use mork_core::actors::math::{Mat3, clamp};
use mork_core::actors::pose::{BoneXform, blend, forward_kinematics, sample_clip};
use mork_core::actors::rig::{Body, Humanoid, Idle, Pose, PoseClip, PoseRef};
use mork_core::actors::stamp::STAMP_FILE;
use mork_core::content::KindModel;
use serde_json::{Value, json};

const TOLERANCE: f64 = 1e-11;

/// Every fixture mob, by name, in `arena`.
fn load_all<'a>(arena: &Arena<'a>) -> BTreeMap<String, Humanoid<'a>> {
    let manifest = fixtures::read("manifest.json");
    let names = manifest["mobs"].as_array().expect("the manifest's mobs");
    names
        .iter()
        .map(|name| {
            let name = name.as_str().expect("a mob name");
            let figure =
                Humanoid::from_json(arena, &fixtures::mob_text(name, "body"), &fixtures::mob_text(name, "clips"))
                    .unwrap_or_else(|e| panic!("{name}: {e}"));
            (name.to_string(), figure)
        })
        .collect()
}

fn numbers(value: &Value) -> Vec<f64> {
    match value {
        Value::Array(items) => items.iter().flat_map(numbers).collect(),
        other => vec![other.as_f64().expect("a number")],
    }
}

/// The largest absolute difference per output, over all cases.
#[derive(Default)]
struct Worst(BTreeMap<String, f64>);

impl Worst {
    fn check(&mut self, what: &str, case: &Value, got: &[f64], expected: &Value) {
        let expected = numbers(expected);
        assert_eq!(got.len(), expected.len(), "{what}: length, case {case}");
        let error = got.iter().zip(&expected).map(|(g, e)| (g - e).abs()).fold(0.0, f64::max);
        assert!(error <= TOLERANCE, "{what}: off by {error:e}, case {case}");
        let slot = self.0.entry(what.to_string()).or_insert(0.0);
        *slot = slot.max(error);
    }

    fn report(&self) {
        for (what, error) in &self.0 {
            println!("max error {what}: {error:e}");
        }
    }
}

fn world_of(body: &Body<'_>, pose: PoseRef<'_>) -> Vec<f64> {
    let mut out = vec![BoneXform::IDENTITY; pose.rot.len()];
    forward_kinematics(body, pose.root, pose.rot, &mut out);
    out.iter().flat_map(|x| x.r.into_iter().chain(x.t)).collect()
}

fn f(case: &Value, key: &str) -> f64 {
    case[key].as_f64().unwrap_or_else(|| panic!("{key} of {case}"))
}

fn check_pose(worst: &mut Worst, kind: &str, case: &Value, figure: &Humanoid<'_>, pose: PoseRef<'_>) {
    let expected = &case["expected"];
    worst.check(&format!("{kind} root"), case, &pose.root, &expected["root"]);
    let rotations: Vec<f64> = pose.rot.iter().flatten().copied().collect();
    worst.check(&format!("{kind} rotations"), case, &rotations, &expected["rotations"]);
    worst.check(&format!("{kind} bone transforms"), case, &world_of(&figure.body, pose), &expected["world"]);
}

/// Room for one pose of a rig.
fn rotations(figure: &Humanoid<'_>) -> Vec<Mat3> {
    vec![[0.0; 9]; figure.body.bones.len()]
}

/// A stored pose, copied to be written on.
fn copied(pose: PoseRef<'_>) -> (Vec<Mat3>, [f64; 3]) {
    (pose.rot.to_vec(), pose.root)
}

fn sampled(clip: &PoseClip<'_>, cursor: f64, rot: &mut [Mat3]) -> [f64; 3] {
    let mut pose = Pose { root: [0.0; 3], rot };
    sample_clip(clip, cursor, &mut pose);
    pose.root
}

/// Each role plays the clip skelly-assets' reference picks for it, so the role keys here and there cannot drift apart.
#[test]
fn role_paths_match() {
    let mut block = OwnedBlock::new(fixtures::BLOCK_BYTES);
    let arena = block.arena();
    let figures = load_all(&arena);
    let roles = fixtures::read("manifest.json")["roles"].clone();
    let roles = roles.as_object().expect("the manifest's roles: regenerate the fixtures");
    for (name, expected) in roles {
        let paths = figures[name].roles;
        for (role, path) in [("walk", paths.walk), ("attack", paths.attack), ("flinch", paths.flinch)] {
            assert_eq!(Some(path), expected[role].as_str(), "{name}: the {role} clip");
        }
    }
}

#[test]
fn low_level_cases_match() {
    let mut block = OwnedBlock::new(fixtures::BLOCK_BYTES);
    let arena = block.arena();
    let figures = load_all(&arena);
    let max_bones = figures.values().map(|f| f.body.bones.len()).max().expect("mobs");
    let max_extents = figures.values().map(|f| f.body.extents.len()).max().expect("mobs");
    let mut fit = FitScratch::new(&arena, max_bones, max_extents).expect("room");
    let mut clips: BTreeMap<(String, String), PoseClip<'_>> = BTreeMap::new();
    let mut worst = Worst::default();
    for case in fixtures::read("low.json").as_array().expect("cases") {
        let kind = case["kind"].as_str().expect("a kind");
        // A case of no mob (a phase, a flinch side) reads no figure.
        let name = || case["mob"].as_str().expect("a mob").to_string();
        let figure = || &figures[&name()];
        match kind {
            "clip" => {
                let (name, figure) = (name(), figure());
                let mut rot = rotations(figure);
                let path = case["clip"].as_str().expect("a clip path").to_string();
                let clip = clips.entry((name.clone(), path.clone())).or_insert_with(|| {
                    figure.pose_clip(&arena, &fixtures::mob_text(&name, "clips"), &path).expect("the clip")
                });
                let root = sampled(clip, f(case, "cursor"), &mut rot);
                check_pose(&mut worst, kind, case, figure, PoseRef { root, rot: &rot });
            }
            "motion" => {
                let figure = figure();
                let Idle::Stance { slack, aggravated } = &figure.idle else { panic!("skelly mob uses stances") };
                let stance = if case["stance"] == "slack" { slack } else { aggravated };
                let (mut rot, root) = copied(stance.base.pose());
                let mut pose = Pose { root, rot: &mut rot };
                apply_motion(stance.motion, &mut pose, f(case, "time"), f(case, "seed"));
                check_pose(&mut worst, kind, case, figure, pose.as_ref());
            }
            "overlay" => {
                let figure = figure();
                let Idle::Stance { slack, .. } = &figure.idle else { panic!("skelly mob uses stances") };
                let clip = if case["role"] == "attack" { &figure.attack } else { &figure.flinch };
                let (mut rot, root) = copied(slack.base.pose());
                let mut pose = Pose { root, rot: &mut rot };
                apply_overlay(&figure.body, clip, &mut pose, f(case, "time"), f(case, "side"), &mut fit);
                check_pose(&mut worst, kind, case, figure, pose.as_ref());
            }
            "ground" => {
                let figure = figure();
                let mut rot = rotations(figure);
                sampled(&figure.walk, f(case, "cursor"), &mut rot);
                let value = ground_offset(&figure.body, &rot, f(case, "smoothing"), &mut fit);
                worst.check(kind, case, &[value], &case["expected"]["value"]);
            }
            "walkToIdle" => {
                let figure = figure();
                let Idle::Stance { slack, aggravated } = &figure.idle else { panic!("skelly mob uses stances") };
                let mut rot = rotations(figure);
                let walk_root = sampled(&figure.walk, f(case, "cursor"), &mut rot);
                let mut idle_rot = rotations(figure);
                let mut idle = Pose { root: [0.0; 3], rot: &mut idle_rot };
                blend(slack.base.pose(), aggravated.base.pose(), f(case, "stanceWeight"), &mut idle);
                apply_motion(slack.motion, &mut idle, 1.5, 9.0);
                let t = clamp(1.0 - f(case, "speed") / figure.walk.idle_blend_speed.expect("a walk blend"), 0.0, 1.0);
                let mut out_rot = rotations(figure);
                let mut out = Pose { root: [0.0; 3], rot: &mut out_rot };
                blend(PoseRef { root: walk_root, rot: &rot }, idle.as_ref(), t, &mut out);
                check_pose(&mut worst, kind, case, figure, out.as_ref());
            }
            "headYaw" => {
                let figure = figure();
                let mut rot = rotations(figure);
                let root = sampled(&figure.walk, f(case, "cursor"), &mut rot);
                let mut pose = Pose { root, rot: &mut rot };
                apply_head_yaw(&figure.body, &mut pose, f(case, "headYaw"));
                check_pose(&mut worst, kind, case, figure, pose.as_ref());
            }
            "phase" => {
                worst.check(kind, case, &[phase_for(f(case, "seed"), f(case, "salt"))], &case["expected"]["value"]);
            }
            "flinchSide" => {
                let id = u32::try_from(case["id"].as_u64().expect("an id")).expect("a u32 id");
                worst.check(kind, case, &[flinch_side_for_id(id)], &case["expected"]["value"]);
            }
            other => panic!("unknown case kind {other}"),
        }
    }
    worst.report();
}

/// A case's input, as the mob's composer takes it.
fn input_of(spec: &Value) -> (CommonInput, MobInput) {
    let opt = |key: &str| spec.get(key).and_then(Value::as_f64);
    let required = |key: &str| opt(key).unwrap_or_else(|| panic!("{key} of {spec}"));
    let common = CommonInput {
        id: spec.get("id").and_then(Value::as_u64).map(|id| u32::try_from(id).expect("a u32 id")),
        seed: required("seed"),
        speed: required("speed"),
        idle_time: opt("idleTime"),
    };
    let mob = MobInput {
        gait_phase: required("gaitPhase"),
        chasing: spec["chasing"].as_bool().expect("chasing"),
        attack_windup: required("attackWindup"),
        attack_windup_seconds: required("attackWindupSeconds"),
        attack_wait: opt("attackWait"),
        attack_cooldown: opt("attackCooldown"),
        stance_weight: opt("stanceWeight"),
        hit_flinch_time: opt("hitFlinchTime"),
        head_yaw: required("headYaw"),
        lower_body_turn: 0.0,
    };
    (common, mob)
}

#[test]
fn orchestrated_humanoids_match() {
    let mut block = OwnedBlock::new(fixtures::BLOCK_BYTES);
    let arena = block.arena();
    let figures = load_all(&arena);
    let max_bones = figures.values().map(|f| f.body.bones.len()).max().expect("mobs");
    let max_extents = figures.values().map(|f| f.body.extents.len()).max().expect("mobs");
    // One scratch for every rig, as the actor table composes them.
    let mut scratch = Scratch::new(&arena, max_bones, max_extents).expect("room");
    let mut worst = Worst::default();
    for case in fixtures::read("orchestrated.json").as_array().expect("cases") {
        let figure = &figures[case["mob"].as_str().expect("a mob")];
        let bones = figure.body.bones.len();
        let mut out = vec![BoneXform::IDENTITY; bones];
        let (common, mob) = input_of(&case["input"]);
        figure.compose(&common, &mob, &mut scratch, &mut out);
        let world: Vec<f64> = out.iter().flat_map(|x| x.r.into_iter().chain(x.t)).collect();
        worst.check("bone transforms", case, &world, &case["expected"]["world"]);
        worst.check("root", case, &scratch.pose(bones).root, &case["expected"]["root"]);
    }
    worst.report();
}

#[test]
fn walk_and_idle_are_reached_by_the_cases() {
    // A guard on the fixtures themselves: the generator's inputs must reach every layer, or a passing
    // conformance run proves less than it seems to.
    let cases = fixtures::read("orchestrated.json");
    let inputs: Vec<&Value> = cases.as_array().expect("cases").iter().map(|c| &c["input"]).collect();
    let any = |test: &dyn Fn(&Value) -> bool| inputs.iter().any(|input| test(input));
    assert!(any(&|i| i["speed"].as_f64() == Some(0.0)), "standing cases");
    assert!(any(&|i| i["speed"].as_f64().is_some_and(|s| s > 0.0 && s < 0.3)), "walk blended into idle");
    assert!(any(&|i| i["speed"].as_f64().is_some_and(|s| s >= 0.3)), "full walk");
    assert!(any(&|i| i["attackWindup"].as_f64().is_some_and(|w| w > 0.0)), "attack by wind-up");
    assert!(any(&|i| i.get("attackWait").is_some()), "attack by cooldown");
    assert!(any(&|i| i.get("hitFlinchTime").is_some()), "flinch");
    assert!(any(&|i| i["headYaw"].as_f64().is_some_and(|y| y != 0.0)), "head yaw");
    assert!(any(&|i| i.get("stanceWeight").is_none()), "derived stance weight");
}

/// The doll `doll` of `asset_pack` from the unpacked release, posing `stance` as its idle, handed to `check`: the
/// stance is the role map's only clip the cases read, so the configured map has its idle swapped.
fn with_doll<T>(asset_pack: &str, doll: &str, stance: &str, check: impl for<'a> FnOnce(Doll<'a>) -> T) -> T {
    let assets = mork_test_support::assets::unpacked(STAMP_FILE);
    let manifest = Manifest::load(&assets).expect("the placed manifest loads");
    let model = KindModel::try_from(format!("{asset_pack}/{doll}")).expect("<asset pack>/<name>");
    let Ok(Drawn::Doll(entry)) = manifest.resolve(&model) else {
        panic!("{asset_pack}/{doll} is no doll of the placed manifest");
    };
    let files = manifest.doll_files(&assets, entry).expect("its files");
    let mut doll_content = fixtures::player_doll();
    let idle = ClipName::try_from(stance).expect("motions/clip");
    doll_content.clips =
        RoleMap::try_from(RoleMapFields { idle, ..(*doll_content.clips).clone() }).expect("the role map validates");
    let mut block = OwnedBlock::new(Doll::footprint(&files, &doll_content).expect("the doll measures"));
    let arena: Arena<'_> = block.arena();
    check(Doll::load(&arena, &files, &doll_content).unwrap_or_else(|e| panic!("{asset_pack}/{doll}: {e}")))
}

#[test]
fn doll_cases_match() {
    let dolls = fixtures::read("dolls.json");
    let mut worst = Worst::default();
    let mut kinds = BTreeMap::<&str, usize>::new();
    // The joints checked, by whether they twist last.
    let mut orders = BTreeMap::<bool, usize>::new();
    for doll in dolls.as_array().expect("dolls") {
        let (asset_pack, name) =
            (doll["assetPack"].as_str().expect("an asset pack"), doll["doll"].as_str().expect("a doll"));
        for case in doll["cases"].as_array().expect("cases") {
            let kind = case["kind"].as_str().expect("a case kind");
            *kinds.entry(kind).or_default() += 1;
            // A case of no stance reads the configured idle, which it never poses.
            let stance =
                case["clip"].as_str().map_or_else(|| fixtures::player_doll().clips.idle.to_string(), str::to_owned);
            with_doll(asset_pack, name, &stance, |doll| {
                let body = &doll.rig.body;
                let rest = vec![[1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]; body.bones.len()];
                let rest = PoseRef { root: [0.0; 3], rot: &rest };
                let mut bones = vec![BoneXform::IDENTITY; body.bones.len()];
                let expected = &case["expected"];
                match kind {
                    "rest" => {
                        worst.check("doll rest", case, &world_of(body, rest), &expected["world"]);
                    }
                    "eye" => {
                        worst.check("doll eye", case, &doll.eye_in(rest, &mut bones), &expected["at"]);
                    }
                    "stance" => {
                        let idle = doll.clips.idle;
                        let (mut rot, root) = copied(idle.base.pose());
                        let mut pose = Pose { root, rot: &mut rot };
                        apply_motion(idle.motion, &mut pose, f(case, "time"), f(case, "seed"));
                        worst.check("doll stance root", case, &pose.root, &expected["root"]);
                        worst.check("doll stance", case, &world_of(body, pose.as_ref()), &expected["world"]);
                    }
                    "standingEye" => {
                        let at = doll.eye_in(doll.clips.idle.base.pose(), &mut bones);
                        worst.check("doll standing eye", case, &at, &expected["at"]);
                        worst.check(
                            "doll standing eye height",
                            case,
                            &[doll.standing_eye_height()],
                            &expected["at"][1],
                        );
                    }
                    "joints" => {
                        for bone in case["bones"].as_array().expect("bones") {
                            let name = bone["bone"].as_str().expect("a bone");
                            let index = body.bone_index(name).unwrap_or_else(|| panic!("no bone {name}"));
                            let joint = body.bones[index].joint.as_ref().unwrap_or_else(|| panic!("{name}: no joint"));
                            assert_eq!(Some(joint.pronates), bone["pronates"].as_bool(), "{name} pronates");
                            *orders.entry(joint.pronates).or_default() += 1;
                            for sample in bone["samples"].as_array().expect("samples") {
                                let shown = json!({ "bone": name, "sample": sample });
                                let rotation = matrix(&sample["rotation"]);
                                if !sample["angles"].is_null() {
                                    let angles = numbers(&sample["angles"]);
                                    let built = joint_rotation(joint, [angles[0], angles[1], angles[2]]);
                                    worst.check("doll joint rotation", &shown, &built, &sample["rotation"]);
                                }
                                let expected = &sample["expected"];
                                worst.check(
                                    "doll joint angles",
                                    &shown,
                                    &joint_angles(joint, &rotation),
                                    &expected["angles"],
                                );
                                worst.check("doll joint held", &shown, &held(joint, &rotation), &expected["held"]);
                            }
                        }
                    }
                    other => panic!("unknown doll case kind {other}"),
                }
            });
        }
    }
    worst.report();
    // A guard on the fixtures themselves, as for the mobs': every kind of case is reached, and the joints of both
    // orders.
    for kind in ["rest", "eye", "stance", "standingEye", "joints"] {
        assert!(kinds.contains_key(kind), "no doll case of kind {kind}");
    }
    for pronates in [false, true] {
        assert!(orders.contains_key(&pronates), "no doll joint whose pronates is {pronates}");
    }
}

/// A row-major 3x3 matrix from the fixtures.
fn matrix(value: &Value) -> Mat3 {
    numbers(value).try_into().unwrap_or_else(|_| panic!("a 3x3 matrix: {value}"))
}
