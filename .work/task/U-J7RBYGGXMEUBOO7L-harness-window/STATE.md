---
phase: finalize
parent: U-H5C44NOYC7ZSJ7F6
owner:
  - BR
  - claude
created: 2026-12-14
success_criteria:
  - 'the harness has a window module: Xvfb on -displayfd read through a pipe and reaped by the supervisor, MORK_DISPLAY woken with xset and refused asleep, the render path, xrandr display mode and refresh, the gpus-at-launch line, window-close and the no-assets folder'
  - window-play reads ticks and tick rate from the compiled set's JSON with serde_json and its profile through profile.rs in-process; window-smoke's client log is read through trial/logs.rs
  - scripts/window-smoke.sh, scripts/window-play.sh and env.sh's window_close are gone and every reference repointed; PILLARS.md's capi-profile Agreements row is proved by window-play; guards are derived from content per Q4
  - unit tests cover the xrandr and display-line readers and the render path's text; the suite's window-without-assets and window-play drawn steps are green; check, analysis and the suite pass, and the measured suite stays within 151 s
---

# task/harness-window

## Purpose
harness-process step S3: the windowed client in the harness, and window-smoke and window-play moved onto it (PLAN.md S3).

## Scope
In:
- `tools/harness/src/window.rs`: supervised `Xvfb` on `-displayfd 3` read via a non-blocking pipe and reaped on drop (9da745b's lesson), `MORK_DISPLAY` wake/sleep check via `xset`, `xrandr` mode and refresh readers, `display:` line and render-path text formatting, `gpus at launch:` line from `/sys/class/drm/renderD*`, `window-close` helper, `-no-assets` working folder, and window-specific content spans (`ViewTiming` for `view.json` camera/measure spans, and `play_hold`) fed into S2's `run::guards`.
- `tools/harness/src/run/guards.rs`: extended `ClientTiming` with `visit_ticks` (and test coverage) so `window-play` and `window-smoke` share one reader of `client.json`/`server.json` and one `GUARD_MARGIN` with `client-test`.
- `tools/harness/src/sys.rs`, `process.rs`, `layout.rs`: `pipe_nonblocking_read`, `inherit_fd`, `spawn_logged_with_header`, `wait_for_log`, `hold_alive`, and windowed binary / assets / player-folder paths.
- `tools/harness/src/run/{window_smoke,window_play}.rs` wired into `run/mod.rs` and `main.rs`, with `window-smoke` parsing its client log through `trial/logs.rs` and `window-play` reading content JSON with `serde_json` and its profile in-process through `profile.rs`.
- Deleting `scripts/window-smoke.sh`, `scripts/window-play.sh` and `env.sh`'s `window_close`, and repointing `scripts/test.sh`, `scripts/build.sh`, `PILLARS.md`, `tools/harness/src/profile.rs`, `client/src/window_close_main.c` and `client/src/window_main.c`.

Out:
- `scripts/window-ui.sh` (S4), `scripts/frames.sh` and frame runs (S5/S7), and the remaining `env.sh` process helpers (S8).
- Shared `.work/` records (decisions, learnings, backlog, other units), which the lead repoints on main.

## Context & constraints
- Builds on S1 (`tools/harness/src/{sys,process,server,layout}.rs`), S2 (`tools/harness/src/run/guards.rs` and `Server` spawn-to-exit guard tracking) and S6 (`runs.rs`), rebased onto `main` at `ba7521c3`.
- All process hang guards come from `run::guards` (`ClientTiming`, `ServerTiming`, `GUARD_MARGIN = 30 s`, `ticks_span`, `visit_span`, `client_guard`, `no_join_client_guard`, `server_guard`, PLAN.md Q4), with `window.rs` supplying only `ViewTiming` (`view.json` camera/measure spans) and `play_hold` — one margin per process and one reader per content file.
- `scripts/test.sh` reads `$run_dir/window-smoke-client.log` for the suite stamp's GPU line; `window-smoke` preserves that log path.
- `tools/harness/Cargo.toml` stays dependency-free of workspace crates (`libc` and `serde_json` only).

## Next
Merge to main, finalize and close.

## Evidence
- Baseline (unmeasured, before edits): `check` 12 s / 60 s; `analysis` 20 s / 60 s (shell analysis 10 s); `test` 97 s / 151 s:
  - `--- window without assets: 6 s`
  - `--- window play: 4 s`
- After rebase onto `main` (`ba7521c3`) and reuse of `run::guards` (unmeasured): `check` 9 s / 60 s; `analysis` 13 s / 60 s (shell analysis 9 s); `test` 92 s / 151 s (1222 Rust tests passed):
  - `--- window without assets: 7 s`
  - `--- window play: 4 s`
- Unit tests in `tools/harness/src/window.rs` and `tools/harness/src/run/guards.rs`: `xrandr_parser_reads_active_mode_and_strips_markers`, `display_line_and_render_path_match_env_sh_text`, `xset_sleep_check_detects_dpms_states`, `gpu_power_reads_sorted_render_nodes_and_handles_missing_files`, `view_timing_and_guards_derive_window_deadlines_and_play_hold` (including measured last viewpoint `camera.viewpoints[last].measure` = 123 s and single-margin server guard = 115.5 s), `view_timing_rejects_malformed_view_json`, and `timing_readers_parse_valid_json_and_refuse_missing_or_zero_fields` (covering `ClientTiming::visit_ticks`).
- Layout agreement test in `tools/harness/tests/checkout.rs`: `the_harness_layout_agrees_with_env_deploy_and_trial` covers `assets_dir()`, `window_client_binary()`, and `Layout::player_folder()`.
- Guard derivation via `run::guards` (PLAN.md Q4, `GUARD_MARGIN = 30 s`, `short-view-distance` `visit.timeout_ms = 30 s`, `visit.ticks = 20`, `camera_path = 13.5 s`, `base` `tick_hz = 30`, `idle_timeout_ms = 10 s`; server guards counted from `Server::start` with one margin):
  - `window-smoke`: `given` client 30 s (`no_join_client_guard`); `no-assets` client 73.5 s (1 attempt + `max(0.334 s, 13.5 s)` + 30 s); server 83.5 s (`server_guard(&[43.5 s], 10 s)` = 43.5 s + 10 s + 30 s, unchanged in value, now counted from spawn).
  - `window-play`: `refused` client 30 s (`no_join_client_guard`); `--ticks 0` client 73.5 s (1 attempt + `max(0.667 s, 13.5 s)` + 30 s); `played` client 62 s (1 attempt + 2 s hold + 30 s); server 115.5 s (`server_guard(&[43.5 s, 32 s], 10 s)` = 43.5 s + 32 s + 10 s + 30 s, down from 145.5 s when two client margins were stacked).
- `rg -n 'window-smoke\.sh|window-play\.sh|window_close\b'` over the tree leaves only `client/src/ui_window.{h,c}` (`ui_window_close`, unrelated), and `.work/` records for the lead to repoint on main.
- Carbon verify after rebase: merge (one Nit, applied at merge). CI 49343051962: check 25 s, analysis 23 s, suite 109 s. Measured suite on 47c5b3f8, reference machine: 120 s of 151 s, other processes 2.3 % / 2.4 % (window without assets 6 s, window ui 5 s, window play 5 s). Merged tree on main: check 6 s, analysis 11 s, unit-test 1564, ui-test 631, suite 94 s (unmeasured), dev-proc check ok.

## Harvest
- [x] perf: no game runtime or performance surface changed (harness process supervision and suite scripts only). After the rebase, unmeasured: suite 92 s (`window without assets` 7 s, `window play` 4 s), `check` 9 s, `analysis` 13 s; measured on the reference machine: 120 s of 151 s.
- [x] process: lead repointed `.work/` records on main at merge: `L-YWYPHZCRLS5MYCWW`, `L-U6YTNNKJWH5T6HJW`, `L-YRNJK3TXR3K7JSKU`, `B-M2226Y2YATSJREK5`, `slice/test-shape/DESIGN.md`, and the `content/sets/short-view-distance.content.ts` header.

## Log
- 2026-12-14 initialized
- 2026-12-14 phase initialize → execute
- 2026-12-14 implemented `tools/harness/src/window.rs` and `run/{window_smoke,window_play}.rs`, removed `scripts/window-{smoke,play}.sh` and `env.sh#window_close`, repointed callers and docs, verified check (4 s), analysis (10 s) and suite (91 s, both window steps green)
- 2026-12-14 addressed all review findings (Must, Should, Nit), verified check (4 s), analysis (11 s) and suite (95 s, 1216 Rust tests, both window steps green)
- 2026-12-14 rebased onto `main` (`ba7521c3`) after S2 merged, dropped `window.rs`'s duplicate `GUARD_MARGIN` and `ContentTimings` in favour of `run::guards` (adding `ClientTiming::visit_ticks` and keeping only `ViewTiming` and `play_hold` in `window.rs`), updated `window-play`'s server guard from 145.5 s to 115.5 s (single margin), verified check (9 s), analysis (13 s), suite (92 s, 1222 Rust tests) and `dev-proc check` (only the 4 expected learnings' refs to deleted scripts)
- 2026-12-14 phase execute → finalize
