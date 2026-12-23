//! The trial driver as trial.sh runs it: the harness as a process, under a root whose rung script is a
//! stand-in, so the folders, the re-run of a void rung, the walk and the report are proven without a
//! server or a client. The players trial is the one whose rung is still a script (world.sh); the crowd's
//! and the view's rungs are runs of the harness itself, proven by rung.rs's table and the frame runs.

#[allow(dead_code)] // The folder is used as its path, never by `path`.
#[path = "../../../test-support/src/scratch.rs"]
mod scratch;

use scratch::Scratch;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

/// The players trial over three rungs, judged by the scenario's own verdict.
const TRIALS: &str = r#"{"schema": 1, "memory_cap_percent": 80,
    "budgets": [{"kpi": "gpu.p99", "limit_us": 14000, "ref": "D-CBCY4M2MH23FPM7A"}],
    "trials": {"players": {"rungs": [1, 2, 3], "limits": {"server": "scenario"}}}}"#;

/// The players' rung run, standing in for world.sh: the scenario holds below three players and breaks
/// at them; its first run at two is void. At one it leaves a process in a session of its own and with
/// no environment, which the driver must end all the same. One that ignores SIGTERM is made to end
/// after the driver's grace, which is too long to wait out here: rung.rs's own test holds that.
const RUNG: &str = r#"#!/usr/bin/env bash
set -euo pipefail
[ "$*" = "--ignored players_limit" ]
players=$MORK_TRIAL_PLAYERS
if [ "$players" = 1 ]; then
    env -i setsid sh -c "exec sleep 4243" &
fi
if [ "$players" = 2 ] && [ ! -e "$MORK_RUN_DIR/../../void-once" ]; then
    : > "$MORK_RUN_DIR/../../void-once"
    echo "world is void, neither pass nor fail: a busy host; run it again"
    exit 3
fi
if [ "$players" = 3 ]; then
    verdict="trial: breaks world.tick 9ms over 8ms"
else
    verdict="trial: holds"
fi
cat > "$MORK_RUN_DIR/world.log" <<EOF

running 1 test
test players_limit ...
players: $players seated, $players of $players at their places when the window opened and $players at the fewest in it, the farthest 0 m from the centre; the last joiner's view distance held 3.20s after its join began (meshing tail 2.08s); window 20s of 600 ticks: tick busy [thread cpu] p50 53..53 p95 66..66 p99 73..73 max 95 mean 51 us, 600 counted, [wall] p50 61..61 p95 75..75 p99 83..83 max 104 mean 59 us, 600 counted; lateness p50 164..165 p95 272..275 p99 288..291 max 379 mean 180 us, 600 counted; steady 79 kbit/s to the busiest; uplink 21 kbit/s from the busiest; 0 ticks missed, 0 loads waited for; inputs late 0, refused 0; the process's CPU 1480 ms, of which the sim thread's ticks 30 ms and the rest the scripted clients' and the server's other threads
$verdict
ok

EOF
echo "ran $players players"
"#;

/// The stand-in root: its trials.json and its rung script.
fn root(work: &Path) {
    let made = "the stand-in root is written";
    fs::create_dir_all(work.join("scripts")).expect(made);
    fs::create_dir_all(work.join("tools/harness")).expect(made);
    fs::write(work.join("tools/harness/trials.json"), TRIALS).expect(made);
    let script = work.join("scripts/world.sh");
    fs::write(&script, RUNG).expect(made);
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect(made);
}

#[test]
fn a_trial_reruns_a_void_rung_walks_to_its_limit_and_writes_its_report() {
    let work = Scratch::new("harness-trial");
    root(&work);
    let folder = work.join("out/run/trials/players");
    let output = Command::new(env!("CARGO_BIN_EXE_mork-harness"))
        .args(["trial", "run", "players"])
        .arg(&folder)
        .env("MORK_ROOT", work.as_os_str())
        .env_remove("MORK_MEASURE_LOCK")
        .output()
        .expect("the harness runs");
    let said = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{said}{}", String::from_utf8_lossy(&output.stderr));
    let left = fs::read_dir("/proc")
        .unwrap()
        .filter_map(Result::ok)
        .any(|entry| fs::read(entry.path().join("cmdline")).is_ok_and(|cmdline| cmdline == b"sleep\x004243\x00"));
    assert!(!left, "what the one-player run left was made to end");
    // Ascend: 1, 3; Narrow: 2, void once and run again; Confirm: 2 and 3 to three runs each.
    let mut rungs: Vec<String> = fs::read_dir(folder.join("rungs"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    rungs.sort();
    assert_eq!(rungs, ["1-1", "2-1", "2-2", "2-3", "2-4", "3-1", "3-2", "3-3"]);
    assert_eq!(fs::read_to_string(folder.join("rungs/2-1/console.log")).unwrap().lines().count(), 1);
    let report: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(folder.join("report.json")).unwrap()).unwrap();
    let limit = &report["limit"]["limits"][0];
    assert_eq!(limit["state"], "settled");
    assert_eq!((limit["value"].as_u64(), limit["next"].as_u64()), (Some(2), Some(3)));
    assert_eq!(limit["bound_by"][0], "world.tick");
    assert_eq!(report["rungs"][2]["outcome"], "void", "{report}");
    assert!(said.contains("- limit server: settled, holds at 2 players, not at 3, bound by world.tick"), "{said}");
    assert!(fs::read_to_string(folder.join("report.md")).unwrap().contains("| 2 | 1 | void |"));
}
