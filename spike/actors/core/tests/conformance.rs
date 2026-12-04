//! The Rust composer against fixtures that skelly-assets' own JavaScript generates (`fixtures/gen.mjs`):
//! every output within 1e-9 of the JavaScript's, as matrix entries and metres. The port is f64 like the
//! JavaScript, so observed differences are rounding noise, near 1e-15; 1e-9 still catches any logic error.

use std::collections::BTreeMap;
use std::path::PathBuf;

use actors_core::compose::flinch_side_for_id;
use actors_core::layers::{FitScratch, apply_head_yaw, apply_motion, apply_overlay, ground_offset, phase_for};
use actors_core::math::clamp;
use actors_core::pose::{blend, forward_kinematics, sample_clip};
use actors_core::{ActorInput, BoneXform, Humanoid, Pose, Scratch};
use serde_json::Value;

const TOLERANCE: f64 = 1e-9;

fn fixtures() -> PathBuf {
    PathBuf::from(std::env::var("ACTORS_FIXTURES").expect("ACTORS_FIXTURES: run the tests through `mise run test`"))
}

fn read(path: &str) -> Value {
    let text = std::fs::read_to_string(fixtures().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn load(name: &str) -> Humanoid {
    let read_text = |kind: &str| std::fs::read_to_string(fixtures().join(format!("mobs/{name}.{kind}.json"))).unwrap();
    Humanoid::from_json(&read_text("body"), &read_text("clips")).unwrap_or_else(|e| panic!("{name}: {e}"))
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

fn world_of(figure: &Humanoid, pose: &Pose) -> Vec<f64> {
    let mut out = vec![BoneXform::IDENTITY; pose.rot.len()];
    forward_kinematics(&figure.body, pose.root, &pose.rot, &mut out);
    out.iter().flat_map(|x| x.r.into_iter().chain(x.t)).collect()
}

fn f(case: &Value, key: &str) -> f64 {
    case[key].as_f64().unwrap_or_else(|| panic!("{key} of {case}"))
}

fn check_pose(worst: &mut Worst, kind: &str, case: &Value, figure: &Humanoid, pose: &Pose) {
    let expected = &case["expected"];
    worst.check(&format!("{kind} root"), case, &pose.root, &expected["root"]);
    let rotations: Vec<f64> = pose.rot.iter().flatten().copied().collect();
    worst.check(&format!("{kind} rotations"), case, &rotations, &expected["rotations"]);
    worst.check(&format!("{kind} bone transforms"), case, &world_of(figure, pose), &expected["world"]);
}

fn walk_pose(figure: &Humanoid, cursor: f64) -> Pose {
    let mut pose = Pose::new(figure.body.bones.len());
    sample_clip(&figure.walk, cursor, &mut pose);
    pose
}

/// Each role plays the clip skelly-assets' reference picks for it, so the role keys here and there cannot drift apart.
#[test]
fn role_paths_match() {
    let roles = read("manifest.json")["roles"].clone();
    let roles = roles.as_object().expect("the manifest's roles: regenerate the fixtures");
    for (name, expected) in roles {
        let paths = load(name).roles;
        let got = [("walk", &paths.walk), ("attack", &paths.attack), ("flinch", &paths.flinch)];
        for (role, path) in got {
            assert_eq!(Some(path.as_str()), expected[role].as_str(), "{name}: the {role} clip");
        }
    }
}

#[test]
fn low_level_cases_match() {
    let mut worst = Worst::default();
    let mut figures: BTreeMap<String, Humanoid> = BTreeMap::new();
    let cases = read("low.json");
    for case in cases.as_array().unwrap() {
        let kind = case["kind"].as_str().unwrap();
        let name = case["mob"].as_str().unwrap_or("shambler").to_string();
        let figure = figures.entry(name.clone()).or_insert_with(|| load(&name));
        let mut scratch = Scratch::new(figure);
        let bones = figure.body.bones.len();
        match kind {
            "clip" => {
                let mut pose = Pose::new(bones);
                sample_clip(figure.pose_clip(case["clip"].as_str().unwrap()).unwrap(), f(case, "cursor"), &mut pose);
                check_pose(&mut worst, kind, case, figure, &pose);
            }
            "motion" => {
                let stance = if case["stance"] == "slack" { &figure.slack } else { &figure.aggravated };
                let mut pose = stance.base.clone();
                apply_motion(&stance.motion, &mut pose, f(case, "time"), f(case, "seed"));
                check_pose(&mut worst, kind, case, figure, &pose);
            }
            "overlay" => {
                let clip = if case["role"] == "attack" { &figure.attack } else { &figure.flinch };
                let mut pose = figure.slack.base.clone();
                apply_overlay(figure, clip, &mut pose, f(case, "time"), f(case, "side"), scratch.fit());
                check_pose(&mut worst, kind, case, figure, &pose);
            }
            "ground" => {
                let pose = walk_pose(figure, f(case, "cursor"));
                let value = ground_offset(figure, &pose.rot, f(case, "smoothing"), &mut FitScratch::new(figure));
                worst.check(kind, case, &[value], &case["expected"]["value"]);
            }
            "walkToIdle" => {
                let walk = walk_pose(figure, f(case, "cursor"));
                let mut idle = Pose::new(bones);
                blend(&figure.slack.base, &figure.aggravated.base, f(case, "stanceWeight"), &mut idle);
                apply_motion(&figure.slack.motion, &mut idle, 1.5, 9.0);
                let t = clamp(1.0 - f(case, "speed") / figure.walk.idle_blend_speed.unwrap(), 0.0, 1.0);
                let mut pose = Pose::new(bones);
                blend(&walk, &idle, t, &mut pose);
                check_pose(&mut worst, kind, case, figure, &pose);
            }
            "headYaw" => {
                let mut pose = walk_pose(figure, f(case, "cursor"));
                apply_head_yaw(figure, &mut pose, f(case, "headYaw"));
                check_pose(&mut worst, kind, case, figure, &pose);
            }
            "phase" => worst.check(kind, case, &[phase_for(f(case, "seed"), f(case, "salt"))], &case["expected"]["value"]),
            "flinchSide" => {
                let id = case["id"].as_u64().unwrap() as u32;
                worst.check(kind, case, &[flinch_side_for_id(id)], &case["expected"]["value"]);
            }
            other => panic!("unknown case kind {other}"),
        }
    }
    worst.report();
}

fn input_of(spec: &Value) -> ActorInput {
    let opt = |key: &str| spec.get(key).and_then(Value::as_f64);
    ActorInput {
        id: spec.get("id").and_then(Value::as_u64).map(|id| id as u32),
        seed: opt("seed").unwrap(),
        gait_phase: opt("gaitPhase").unwrap(),
        speed: opt("speed").unwrap(),
        chasing: spec["chasing"].as_bool().unwrap(),
        attack_windup: opt("attackWindup").unwrap(),
        attack_windup_seconds: opt("attackWindupSeconds").unwrap(),
        attack_wait: opt("attackWait"),
        attack_cooldown: opt("attackCooldown"),
        idle_time: opt("idleTime"),
        stance_weight: opt("stanceWeight"),
        hit_flinch_time: opt("hitFlinchTime"),
        head_yaw: opt("headYaw").unwrap(),
    }
}

#[test]
fn orchestrated_humanoids_match() {
    let mut worst = Worst::default();
    let mut figures: BTreeMap<String, (Humanoid, Scratch)> = BTreeMap::new();
    let cases = read("orchestrated.json");
    for case in cases.as_array().unwrap() {
        let name = case["mob"].as_str().unwrap().to_string();
        let (figure, scratch) = figures.entry(name.clone()).or_insert_with(|| {
            let figure = load(&name);
            let scratch = Scratch::new(&figure);
            (figure, scratch)
        });
        let mut out = vec![BoneXform::IDENTITY; figure.body.bones.len()];
        figure.compose(&input_of(&case["input"]), scratch, &mut out);
        let world: Vec<f64> = out.iter().flat_map(|x| x.r.into_iter().chain(x.t)).collect();
        worst.check("bone transforms", case, &world, &case["expected"]["world"]);
        worst.check("root", case, &scratch.pose().root, &case["expected"]["root"]);
    }
    worst.report();
}

#[test]
fn walk_and_idle_are_reached_by_the_cases() {
    // A guard on the fixtures themselves: the generator's inputs must reach every layer, or a passing
    // conformance run proves less than it seems to.
    let cases = read("orchestrated.json");
    let inputs: Vec<&Value> = cases.as_array().unwrap().iter().map(|c| &c["input"]).collect();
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
