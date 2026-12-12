//! Agreements across the checkout, not between a build and whatever tools its host happens to have.

#[path = "checkout/uniforms.rs"]
mod uniforms;

use std::collections::{BTreeMap, BTreeSet};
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
    let mut provided = BTreeMap::new();
    for tool in config["tools"].as_array().expect("tools") {
        let tool = tool.as_str().expect("tool name");
        let commands = match tool {
            "rust" => vec!["rustc", "cargo"],
            "github:mozilla/cbindgen" => vec!["cbindgen"],
            "npm:typescript" => vec!["tsc"],
            "npm:@types/node" => {
                provided.insert(format!("tool:{tool}"), tool);
                continue;
            }
            name => vec![name.strip_prefix("pipx:").unwrap_or(name)],
        };
        for command in commands {
            assert!(provided.insert(format!("cmd:{command}"), tool).is_none(), "duplicate {command}");
        }
    }
    let mut checked = BTreeSet::new();
    let mut targets = BTreeSet::new();
    for row in include_str!("../../../mise-tasks/prerequisites.tsv").lines().filter(|row| row.ends_with("\tmise")) {
        let check = row.split('\t').nth(1).expect("check column");
        if let Some(target) = check.strip_prefix("target:") {
            targets.insert(target);
            continue;
        }
        let command = check.split(['>', '=']).next().expect("command");
        let tool = *provided.get(command).unwrap_or_else(|| panic!("mise.toml does not provide {command}"));
        assert!(checked.insert(command), "duplicate {command}");
        let key = match tool {
            "rust" | "github:mozilla/cbindgen" => format!("\"{tool}\".version"),
            _ => format!("\"{tool}\""),
        };
        let version = |s: &str| s.split('.').map(|n| n.parse::<u32>().expect("version component")).collect::<Vec<_>>();
        match &check[command.len()..] {
            "" => (),
            op if op.starts_with("==") => assert_eq!(pin(&key), &op[2..], "{check}"),
            op if op.starts_with(">=") => assert!(version(&pin(&key)) >= version(&op[2..]), "{check}"),
            _ => panic!("unknown version check {check}"),
        }
    }
    assert_eq!(provided.keys().map(String::as_str).collect::<BTreeSet<_>>(), checked);
    let pinned = pin("rust.targets");
    assert_eq!(targets, pinned.split(',').collect());
    for target in targets {
        assert!(include_str!("../../../scripts/build.sh").contains(&format!("--target {target}\"")), "{target}");
    }
}

/// A missing report only warns in CI, so the step itself would stay green after a rename.
#[test]
fn ci_keeps_the_reports_the_scripts_ask_for() {
    let ci = include_str!("../../../.github/workflows/ci.yml");
    let linux = ci.split_once("\n  linux:\n").expect("linux job").1;
    let linux = linux.lines().take_while(|line| line.is_empty() || line.starts_with("    ")).collect::<Vec<_>>();
    let linux = linux.join("\n");
    let times = include_str!("../../../scripts/suite-times.sh");
    let shots = include_str!("../../../scripts/ci-shots.sh");
    let report = mise(&["config", "get", "-f", ".config/nextest.toml", "profile.suite.junit.path"]);
    assert!(linux.contains(&format!("path: ${{{{ env.RUN_DIR }}}}/nextest/suite/{report}\n")));
    assert!(linux.contains(&format!("scripts/suite-times.sh \"$RUN_DIR/nextest/suite/{report}\"")));
    assert!(linux.contains("name: junit-${{ github.job }}\n"));
    assert!(times.contains("artifacts?name=junit-linux\""));
    assert!(times.contains("--name junit-linux "));
    assert!(times.contains(&format!("$main_reports/$run/{report}\"")));
    assert!(linux.contains("name: shots-${{ github.job }}\n"));
    assert!(shots.contains("--pattern 'shots-*'"));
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
