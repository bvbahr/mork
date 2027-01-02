//! Agreements across the checkout, not between a build and whatever tools its host happens to have.

#[path = "checkout/actor_cull.rs"]
mod actor_cull;
#[allow(dead_code)] // checkout.rs checks only the path derivations and wine runner against env.sh.
#[path = "../src/layout.rs"]
mod layout;
#[allow(dead_code)] // The folder is used as its path, never by `path`.
#[path = "../../../test-support/src/scratch.rs"]
mod scratch;
#[path = "checkout/terrain_corners.rs"]
mod terrain_corners;
#[allow(dead_code)] // checkout.rs reads only the content root, as the suite's tests do through `compiled`.
#[path = "../../../test-support/src/content.rs"]
mod test_support_content;
#[path = "checkout/uniforms.rs"]
mod uniforms;
#[path = "checkout/view.rs"]
mod view;

use scratch::Scratch;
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
            "github:anomalyco/blood" => vec!["blood"],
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

/// Names the file `content_readers_probe` writes its answer to: the test binary runs itself with it, as the process
/// whose environment the readers read, so that no test of this binary's own environment is changed. A file, not the
/// probe's output, which libtest's own lines (the test's name under one test thread) mix into.
const PROBE: &str = "MORK_CONTENT_READERS_PROBE";

/// Writes, a line each, the content root the harness's layout and test-support's reader make of this process's
/// environment, to the file `PROBE` names; a plain test run, without `PROBE`, writes nothing.
#[test]
fn content_readers_probe() {
    let Some(answer) = std::env::var_os(PROBE) else { return };
    let harness = layout::Layout::from_env().expect("the layout's environment").content_root();
    let text = format!("{}\n{}\n", harness.display(), test_support_content::root().display());
    std::fs::write(answer, text).expect("the probe's answer is written");
}

/// The harness's layout (binaries, compiled content, wine runner, log-exclusion suffixes) agrees
/// with `scripts/env.sh`, `scripts/deploy.sh` and `scripts/trial.sh` (PILLARS.md, Agreements).
#[test]
fn the_harness_layout_agrees_with_env_deploy_and_trial() {
    let out = Path::new("/tmp/mork-layout-out");
    let cargo = Path::new("/tmp/mork-layout-cargo");
    let run_dir = Path::new("/tmp/mork-layout-run");
    let layout = layout::Layout {
        out: out.to_path_buf(),
        cargo: cargo.to_path_buf(),
        run_dir: run_dir.to_path_buf(),
        measured_view: None,
    };
    let script = r#"
        set -euo pipefail
        . scripts/env.sh
        for v in linux asan windows; do
            printf 'client %s %s\n' "$v" "$(client_binary "$v")"
            printf 'other %s %s\n' "$v" "$(other_digest_client_binary "$v")"
            printf 'server %s %s\n' "$v" "$(server_binary "$v")"
            printf 'client_identity %s %s\n' "$v" "$(client_identity "$v")"
            printf 'server_identity %s %s\n' "$v" "$(server_identity "$v")"
        done
        printf 'content %s\n' "$content_root"
        printf 'assets %s\n' "$assets_dir"
        printf 'window %s\n' "$(variant_dir linux)/client-window"
        printf 'wine %s\n' "$wine_runner"
    "#;
    let output = Command::new("bash")
        .current_dir(root())
        .env("MORK_OUT", out)
        .env("CARGO_TARGET_DIR", cargo)
        .env("MORK_RUN_DIR", run_dir)
        .env_remove("MORK_MEASURED_VIEW")
        .args(["-c", script, "scripts/env.sh"])
        .output()
        .expect("bash runs");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let stdout = String::from_utf8(output.stdout).expect("utf8");
    let mut seen = BTreeMap::new();
    for line in stdout.lines() {
        let (key, value) = match line.split_once(' ') {
            Some(("content", val)) => ("content".to_owned(), val),
            Some(("assets", val)) => ("assets".to_owned(), val),
            Some(("window", val)) => ("window".to_owned(), val),
            Some(("wine", val)) => ("wine".to_owned(), val),
            Some(("player", val)) => ("player".to_owned(), val),
            Some((kind, rest)) => {
                let (variant, val) = rest.split_once(' ').expect("variant and value");
                (format!("{kind}:{variant}"), val)
            }
            None => panic!("unexpected line: {line}"),
        };
        assert!(seen.insert(key, value.to_owned()).is_none());
    }
    for variant in [layout::Variant::Linux, layout::Variant::Asan, layout::Variant::Windows] {
        let v = variant.as_str();
        assert_eq!(seen[&format!("client:{v}")], layout.client_binary(variant).to_str().unwrap());
        assert_eq!(seen[&format!("other:{v}")], layout.other_digest_client_binary(variant).to_str().unwrap());
        assert_eq!(seen[&format!("server:{v}")], layout.server_binary(variant).to_str().unwrap());
        assert_eq!(seen[&format!("client_identity:{v}")], layout.client_identity(variant).to_str().unwrap());
        assert_eq!(seen[&format!("server_identity:{v}")], layout.server_identity(variant).to_str().unwrap());
    }
    assert_eq!(seen["content"], layout.content_root().to_str().unwrap());
    assert_eq!(seen["assets"], layout.assets_dir().to_str().unwrap());
    assert_eq!(seen["window"], layout.window_client_binary().to_str().unwrap());
    assert_eq!(seen["wine"], layout::wine_runner_line());

    // The checkout's shipped tree is the content root when no view is selected, and the selected view's when one
    // is, for env.sh and for the two readers of the environment, the harness's `Layout::from_env` and
    // test-support's `root`, each run as they are in a process of its own with that environment.
    let selected = |selection: Option<&str>, mut command: Command| {
        command.current_dir(root()).env("MORK_ROOT", root()).env("MORK_OUT", out).env("CARGO_TARGET_DIR", cargo);
        command.env("MORK_RUN_DIR", run_dir);
        match selection {
            Some(view) => command.env("MORK_MEASURED_VIEW", view),
            None => command.env_remove("MORK_MEASURED_VIEW"),
        };
        let output = command.output().expect("the process runs");
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        String::from_utf8(output.stdout).expect("utf8")
    };
    for (selection, tree) in [(None, "shipped"), (Some("reference-machine"), "reference-machine")] {
        let mut bash = Command::new("bash");
        bash.args(["-c", r#". scripts/env.sh; printf '%s %s' "$content_root" "$content_tree""#, "scripts/env.sh"]);
        let shell = selected(selection, bash);
        let mut probe = Command::new(std::env::current_exe().expect("this test binary"));
        let folder = Scratch::new(&format!("content-readers-{tree}"));
        let answer = folder.join("answer");
        probe.args(["--exact", "content_readers_probe"]).env(PROBE, &answer);
        selected(selection, probe);
        let probed = std::fs::read_to_string(&answer).expect("the probe wrote its answer");
        let root_of_shell =
            shell.strip_suffix(&format!(" {tree}")).unwrap_or_else(|| panic!("{shell} is not of {tree}"));
        let readers: Vec<&str> = probed.lines().collect();
        let [harness, test_support] = readers[..] else { panic!("the probe wrote {probed}") };
        assert_eq!((harness, test_support), (root_of_shell, root_of_shell), "env.sh, the harness and test-support");
    }

    let data_exclude = format!("--exclude='*{}'", layout::DATA_SUFFIX);
    let player_exclude = format!("--exclude='*{}'", layout::PLAYER_SUFFIX);
    for (name, text) in [
        ("scripts/deploy.sh", include_str!("../../../scripts/deploy.sh")),
        ("scripts/trial.sh", include_str!("../../../scripts/trial.sh")),
    ] {
        assert!(text.contains(&data_exclude), "{name} missing {data_exclude}");
        assert!(text.contains(&player_exclude), "{name} missing {player_exclude}");
    }
}
