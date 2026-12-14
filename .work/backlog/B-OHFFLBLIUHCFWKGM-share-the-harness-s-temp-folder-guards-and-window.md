---
created: 2026-12-14
---

# B-OHFFLBLIUHCFWKGM Share the harness's temp-folder guards and window-close helpers, and check window-close's path

## Why
S1–S3 left copies of the same helpers in `tools/harness`:
- `TempDir` in server.rs and run/client_test.rs;
- the test `Work` drop-guard in process.rs, run/guards.rs, window.rs and tests/supervise.rs;
- the `WindowClient` close-and-finish sequence, and `is_ended_shot`, in run/window_play.rs and run/window_smoke.rs.

Meanwhile, older harness tests (stamp, machine, server, identity, trial) leave `/tmp/mork-*` folders behind. One shared helper each keeps S4–S8 from adding more copies and keeps /tmp clean.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
Overarching review 54, findings 3 and 4. Finding 4 is a gap in `the_harness_layout_agrees_with_env_deploy_and_trial` (tools/harness/tests/checkout.rs): it does not check `Layout::window_close_binary` against `scripts/build.sh`'s `$dir/window-close`. Name build.sh in PILLARS.md's row for that test. Related: B-OIULOP34DF5BCNLK (the same /tmp leak in tools/assets).
