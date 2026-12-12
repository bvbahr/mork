//! The trial driver as trial.sh runs it: the harness as a process, under a root whose rung script is a
//! stand-in, so the folders, the re-run of a void rung, the walk and the report are proven without a
//! client or a GPU.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

/// The view trial over three rungs, judged on the GPU's p99 alone.
const TRIALS: &str = r#"{"schema": 1, "memory_cap_percent": 80,
    "budgets": [{"kpi": "gpu.p99", "limit_us": 14000, "ref": "D-CBCY4M2MH23FPM7A"}],
    "trials": {"view": {"rungs": [32, 48, 64], "limits": {"frame": ["gpu.p99"]}}}}"#;

/// The view's rung run, standing in for frame-unsynced.sh: a GPU p99 of 250 us a metre, over the budget
/// at 64 m; its first run at 48 m is void. At 32 m it leaves a process in a session of its own and
/// with no environment, which the driver must end all the same. One that ignores SIGTERM is made to
/// end after the driver's grace, which is too long to wait out here: rung.rs's own test holds that.
const RUNG: &str = r#"#!/usr/bin/env bash
set -euo pipefail
metres=${1#trial-view-}
if [ "$metres" = 32 ]; then
    env -i setsid sh -c "exec sleep 4243" &
fi
if [ "$metres" = 48 ] && [ ! -e "$MORK_RUN_DIR/../../void-once" ]; then
    : > "$MORK_RUN_DIR/../../void-once"
    echo "frame-unsynced is void, neither pass nor fail: a busy host; run it again"
    exit 3
fi
p99=$((metres * 250))
cat > "$MORK_RUN_DIR/frame-unsynced-client.log" <<EOF
window: 1500 frames over 20000 ms, 75.0 fps; process cpu 1 ms; view 1/1/1 chunks at open, 1/1/1 at close, 1 live pages, 1 runs drawn
timing gpu [gpu timer]: p50 1000..1100 p95 2000..2100 p99 $((p99 - 100))..$p99 max $p99 mean 1000 us, 1500 counted
memory at exit: resident 1048576 bytes; gpu memory unknown
EOF
echo "ran $metres m"
"#;

/// The stand-in root: its trials.json and its rung script.
fn root(work: &Path) {
    let made = "the stand-in root is written";
    fs::create_dir_all(work.join("scripts")).expect(made);
    fs::create_dir_all(work.join("tools/harness")).expect(made);
    fs::write(work.join("tools/harness/trials.json"), TRIALS).expect(made);
    let script = work.join("scripts/frame-unsynced.sh");
    fs::write(&script, RUNG).expect(made);
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect(made);
}

#[test]
fn a_trial_reruns_a_void_rung_walks_to_its_limit_and_writes_its_report() {
    let work = std::env::temp_dir().join(format!("mork-harness-{}-trial", std::process::id()));
    let _ = fs::remove_dir_all(&work);
    root(&work);
    let folder = work.join("out/run/trials/view");
    let output = Command::new(env!("CARGO_BIN_EXE_mork-harness"))
        .args(["trial", "run", "view"])
        .arg(&folder)
        .env("MORK_ROOT", &work)
        .env_remove("MORK_MEASURE_LOCK")
        .output()
        .expect("the harness runs");
    let said = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{said}{}", String::from_utf8_lossy(&output.stderr));
    let left = fs::read_dir("/proc")
        .unwrap()
        .filter_map(Result::ok)
        .any(|entry| fs::read(entry.path().join("cmdline")).is_ok_and(|cmdline| cmdline == b"sleep\x004243\x00"));
    assert!(!left, "what the 32 m run left was made to end");
    // Ascend: 32, 64; Narrow: 48, void once and run again; Confirm: 48 and 64 to three runs each.
    let mut rungs: Vec<String> = fs::read_dir(folder.join("rungs"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    rungs.sort();
    assert_eq!(rungs, ["32-1", "48-1", "48-2", "48-3", "48-4", "64-1", "64-2", "64-3"]);
    assert_eq!(fs::read_to_string(folder.join("rungs/48-1/console.log")).unwrap().lines().count(), 1);
    let report: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(folder.join("report.json")).unwrap()).unwrap();
    let limit = &report["limit"]["limits"][0];
    assert_eq!(limit["state"], "settled");
    assert_eq!((limit["value"].as_u64(), limit["next"].as_u64()), (Some(48), Some(64)));
    assert_eq!(limit["bound_by"][0], "gpu.p99");
    assert_eq!(report["rungs"][2]["outcome"], "void", "{report}");
    assert!(said.contains("- limit frame: settled, holds at 48 m, not at 64, bound by gpu.p99"), "{said}");
    assert!(fs::read_to_string(folder.join("report.md")).unwrap().contains("| 48 | 1 | void |"));
    let _ = fs::remove_dir_all(&work);
}
