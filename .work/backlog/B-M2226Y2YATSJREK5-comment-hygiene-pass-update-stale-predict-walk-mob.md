---
created: 2026-12-13
---

# B-M2226Y2YATSJREK5 Comment hygiene pass: update stale predict-walk, mobs/persist and deleted-unit DESIGN/PLAN comments

## Why
Overarching review 45 (finding 7) found source and script comments that lag `predict-walk`, `mobs`/`persist`, and finalized units whose `DESIGN.md`/`PLAN.md` files were deleted at close (`PILLARS.md` zero-drift rule).

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
- Predicted-walk comment drift (`94509a84`): `capi/src/remotes.rs` (lines 11-12, 55, 97, 226, 363), `capi/src/state.rs` (lines 600, 612-613, 1364-1365), `client/src/walk.h` (lines 40-42).
- Mobs and persistence comment drift: `server/src/actors.rs` (lines 1-2), `core/src/content/server.rs` (lines 109, 248).
- Dangling citations to deleted unit `DESIGN.md` / `PLAN.md` files (repoint to harvested `D-*` decisions):
  - `tools/content/evaluate.mjs` (lines 2, 439), `tools/content/tests/purity.rs` (lines 2, 269), `tools/content/tests/overlay.rs` (line 2);
  - `tools/harness/src/trial/{mod.rs:1,139,plan.rs:2,logs.rs:1,walk.rs:1,63,rung.rs:5,report.rs:1}`, `scripts/trial.sh:13`, `scripts/bundle-archive.sh:3`;
  - `server/tests/world.rs:1085`, `server/tests/support/world.rs:609`;
  - `core/src/content/{cache.rs:1,view.rs:346}`, `core/src/net/client.rs:333`, `core/src/predict/evidence.rs:1` (cites `DESIGN`, which will dangle when `slice/predict-walk` finalizes), `core/src/world/mesh.rs:1222`, `capi/src/{actors.rs:111,161,186,279,state.rs:1060}`, `client/src/terrain.c:124`, `server/tests/{scenarios/cache.rs:1,allocation.rs:904}`.
- Overarching review 47, finding 5: `server/tests/world/predicted_walk.rs:4` (`869b72c0`) cites "evidence is DESIGN's", which dangles when `slice/predict-walk` finalizes; `client/src/window_main.c:1434` names only `window-play.sh` as closing the window by its title, while `scripts/window-smoke.sh` now does too (`737632c2`).
- Overarching review 48, finding 4: `core/src/content/habitus.rs:28-29` still says the client hands its habitus through `MorkSettings::habitus` into `MorkConfig::habitus`, which slice/cache replaced with `MorkContent` (D-VJ4AJBXXRDPTBKNA); `core/src/net/server.rs:317-322` `Session::abandon` has no caller and its comment describes the old tick loop: remove it.
- Overarching review 50, finding 3: `core/src/replica/shown.rs:7-8` (module header lags immediate shown-slot retirement in `clear_overlay` and `Entry::releasing` holding the drawn mesh until a resident mesh `>= release_version`), `core/src/net/client.rs:37-48,388-390` (`PROBE_RETRY_INITIAL_BACKOFF`, `PROBE_RETRY_MAX_BACKOFF`, `next_probe_retry_backoff`, and `join` refusal-retry comment name only a trust probe, omitting cancelled joins), `capi/src/state.rs:682` (`MorkView::prediction` doc mentions only the player's walk), and `capi/src/ffi.rs:1288-1291,1346-1350` (`mork_core_send_input` omits per-build outcomes / `MorkPrediction::builds` / own-strike keep/cut; `mork_core_walk` omits predicted builds and shown-slot drawing).
