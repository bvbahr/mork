//! Agreements across the checkout, not between a build and whatever tools its host happens to have.

use std::collections::BTreeSet;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).expect("tools/harness")
}

fn mise(args: &[&str]) -> String {
    let output = Command::new("mise").current_dir(root()).args(args).output().expect("run mise");
    assert!(output.status.success(), "mise {args:?}: {}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout).expect("mise output").trim().to_owned()
}

fn pin(key: &str) -> String {
    mise(&["config", "get", "-f", "mise.toml", &format!("tools.{key}")])
}

/// The doctor's floors need not be the pins, but setup must be able to meet them. Ask mise about
/// this file alone: a tool inherited from a parent checkout would hide a missing pin.
#[test]
fn setup_provides_the_doctors_mise_rows_and_the_doctor_checks_every_pin() {
    let configs: serde_json::Value = serde_json::from_str(&mise(&["config", "ls", "--json"])).expect("mise configs");
    let config = configs
        .as_array()
        .expect("configs")
        .iter()
        .find(|c| c["path"] == root().join("mise.toml").to_str().expect("path"))
        .expect("checkout's mise.toml");
    let tools: BTreeSet<_> =
        config["tools"].as_array().expect("tools").iter().map(|t| t.as_str().expect("tool name")).collect();
    let mut checked = BTreeSet::new();
    let mut targets = BTreeSet::new();
    for row in include_str!("../../../mise-tasks/prerequisites.tsv").lines().filter(|row| row.ends_with("\tmise")) {
        let check = row.split('\t').nth(1).expect("check column");
        if let Some(target) = check.strip_prefix("target:") {
            targets.insert(target);
            continue;
        }
        if let Some(tool) = check.strip_prefix("tool:") {
            checked.insert(tool);
            continue;
        }
        let spec = check.strip_prefix("cmd:").expect("mise command");
        let command = spec.split(['>', '=']).next().expect("command");
        let (tool, key) = match command {
            "rustc" | "cargo" => ("rust", "rust.version"),
            "cbindgen" => ("github:mozilla/cbindgen", "\"github:mozilla/cbindgen\".version"),
            "tsc" => ("npm:typescript", "\"npm:typescript\""),
            name => (name, name),
        };
        checked.insert(tool);
        let version = |s: &str| s.split('.').map(|n| n.parse::<u32>().expect("version component")).collect::<Vec<_>>();
        match &spec[command.len()..] {
            "" => (),
            op if op.starts_with("==") => assert_eq!(pin(key), &op[2..], "{spec}"),
            op if op.starts_with(">=") => assert!(version(&pin(key)) >= version(&op[2..]), "{spec}"),
            _ => panic!("unknown version check {spec}"),
        }
    }
    assert_eq!(tools, checked);
    let pinned = pin("rust.targets");
    assert_eq!(targets, pinned.split(',').collect());
    for target in targets {
        assert!(include_str!("../../../scripts/build.sh").contains(&format!("--target {target}\"")), "{target}");
    }
}

/// The workflow itself runs each task, but cannot flag a step someone removed.
#[test]
fn ci_runs_the_gates_and_names_executable_tasks() {
    let ci = include_str!("../../../.github/workflows/ci.yml");
    let commands: Vec<_> = ci.lines().filter_map(|line| line.trim().strip_prefix("run: mise run ")).collect();
    for gate in ["check", "test", "assets -- --remote", "build-windows"] {
        assert!(commands.contains(&gate), "CI no longer runs mise run {gate}");
    }
    for command in commands {
        let task = root().join("mise-tasks").join(command.split_whitespace().next().expect("task name"));
        assert!(task.is_file() && task.metadata().expect("task").permissions().mode() & 0o111 != 0, "{task:?}");
    }
}
