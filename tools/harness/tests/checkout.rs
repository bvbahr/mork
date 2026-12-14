//! Agreements across the checkout, not between a build and whatever tools its host happens to have.

#[path = "checkout/uniforms.rs"]
mod uniforms;
#[path = "checkout/view.rs"]
mod view;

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

// The workflow uses block mappings. Bound a key's children by its own indentation, not a
// particular number of spaces per level. Blank lines and comments are already removed.
fn workflow_block<'a>(lines: &'a [&'a str], key: &str) -> &'a [&'a str] {
    let index = lines.iter().position(|line| line.trim() == key).unwrap_or_else(|| panic!("missing {key}"));
    let rest = &lines[index + 1..];
    let len = rest.iter().take_while(|line| indent(line) > indent(lines[index])).count();
    &rest[..len]
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// A missing report only warns in CI, so the step itself would stay green after a rename.
#[test]
fn ci_keeps_the_reports_the_scripts_ask_for() {
    let ci = include_str!("../../../.github/workflows/ci.yml");
    let lines: Vec<_> = ci.lines().filter(|s| !s.trim().is_empty() && !s.trim_start().starts_with('#')).collect();
    let linux = workflow_block(&lines, "linux:");
    let steps = workflow_block(linux, "steps:");
    let times = include_str!("../../../scripts/suite-times.sh");
    let shots = include_str!("../../../scripts/ci-shots.sh");
    let config: toml::Table = include_str!("../../../.config/nextest.toml").parse().expect("nextest config");
    let report = config["profile"]["suite"]["junit"]["path"].as_str().expect("report name");
    let suite = include_str!("../../../scripts/test.sh");
    assert!(suite.lines().any(|line| line == "nextest_store=$run_dir/nextest"));
    assert!(suite.lines().any(|line| line == format!("junit=$nextest_store/suite/{report}")));
    // One `with` per upload step. Never borrow the path from the next step or its comments.
    let mut uploads = BTreeMap::new();
    let level = indent(steps[0]);
    for step in steps.chunk_by(|_, next| indent(next) > level) {
        let mut keys = step.iter().map(|line| line.trim().trim_start_matches("- ").trim_start());
        if !keys.any(|key| key.starts_with("uses: actions/upload-artifact@")) {
            continue;
        }
        let inputs = workflow_block(step, "with:");
        let input = |key: &str| {
            inputs
                .iter()
                .find_map(|s| s.trim().strip_prefix(key))
                .unwrap_or_else(|| panic!("missing {key} in {step:?}"))
                .trim()
        };
        assert!(uploads.insert(input("name:"), input("path:")).is_none());
    }
    assert_eq!(uploads["junit-${{ github.job }}"], format!("${{{{ env.RUN_DIR }}}}/nextest/suite/{report}"));
    assert_eq!(uploads["shots-${{ github.job }}"], "${{ env.RUN_DIR }}/**/*.png");
    assert!(linux.join("\n").contains(&format!("scripts/suite-times.sh \"$RUN_DIR/nextest/suite/{report}\"")));
    assert!(times.contains("artifacts?name=junit-linux\""));
    assert!(times.contains("--name junit-linux "));
    assert!(times.contains(&format!("$main_reports/$run/{report}\"")));
    assert!(shots.contains("--pattern 'shots-*'"));
}

/// The workflow itself runs each task, but cannot flag a step someone removed or reordered.
#[test]
fn ci_runs_the_gates_and_names_executable_tasks() {
    let ci = include_str!("../../../.github/workflows/ci.yml");
    let lines: Vec<_> = ci.lines().filter(|s| !s.trim().is_empty() && !s.trim_start().starts_with('#')).collect();
    let linux = workflow_block(&lines, "linux:");
    let linux_commands: Vec<_> = linux.iter().filter_map(|line| line.trim().strip_prefix("run: mise run ")).collect();
    let check_pos = linux_commands.iter().position(|c| *c == "check").expect("linux runs mise run check");
    let analysis_pos = linux_commands.iter().position(|c| *c == "analysis").expect("linux runs mise run analysis");
    let test_pos = linux_commands.iter().position(|c| *c == "test").expect("linux runs mise run test");
    assert!(
        check_pos < analysis_pos && analysis_pos < test_pos,
        "linux must run check, analysis, then test; found {linux_commands:?}"
    );
    let commands: Vec<_> = ci.lines().filter_map(|line| line.trim().strip_prefix("run: mise run ")).collect();
    for gate in ["check", "analysis", "test", "assets -- --remote", "build-windows"] {
        assert!(commands.contains(&gate), "CI no longer runs mise run {gate}");
    }
    for command in commands {
        let task = root().join("mise-tasks").join(command.split_whitespace().next().expect("task name"));
        assert!(task.is_file() && task.metadata().expect("task").permissions().mode() & 0o111 != 0, "{task:?}");
    }
}

/// `bundle-run.sh`'s dispatch `case "$run" in` must handle every run in the harness's run table,
/// and no others.
#[test]
fn bundle_run_handles_every_run_in_the_harness_table() {
    let output = Command::new(env!("CARGO_BIN_EXE_mork-harness")).args(["runs", "--list"]).output().expect("harness");
    assert!(output.status.success(), "harness runs --list: {}", String::from_utf8_lossy(&output.stderr));
    let table: Vec<&str> = std::str::from_utf8(&output.stdout).expect("utf8").lines().collect();

    let script = include_str!("../../../scripts/bundle-run.sh");
    let mut lines = script.lines();
    assert!(lines.any(|line| line.trim() == r#"case "$run" in"#), "bundle-run.sh missing case \"$run\" in");
    let mut dispatched = Vec::new();
    for line in lines {
        let trimmed = line.trim();
        if trimmed == "esac" {
            break;
        }
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let pattern = trimmed.split_once(')').expect("case pattern").0;
        for name in pattern.split('|').map(str::trim) {
            dispatched.push(name);
        }
    }
    assert_eq!(dispatched, table, "bundle-run.sh's case arms and tools/harness/src/runs.rs differ");
}
