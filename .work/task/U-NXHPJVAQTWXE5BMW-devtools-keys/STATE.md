---
phase: execute
parent: U-EX6NCONVBB2LK22F
owner:
  - BR
  - claude
created: 2026-12-12
success_criteria:
  - 'Each tool in the client content''s devtools list names its own key (content, rebindable), checked at load: unique among the tools, not the devtools key, not Escape; the base set binds every tool it lists (core content tests)'
  - While the panel is open, a tool's key toggles that tool as pressing its control does, and the key does nothing else (not the walk, not another binding); while the panel is closed, the key does what it did before (window UI scenario shots taken by key presses, and a client module test)
  - The panel shows each tool's key beside its words, in the UI script, so a modder changes how it reads with no code change (shot)
  - A tool the server does not grant ignores its key, and the panel still shows it as not granted (a shot on devtools-denied)
  - env -u MORK_OUT mise run check and mise run test pass on the branch tip
---

# task/devtools-keys

## Purpose
The owner tried the devtools (2026-12-12): they work, but must be 100% keyboard driven, so each item in the panel has its own key, live only while the panel is open. Arrow-and-Space navigation alone is not enough.

## Scope
In:
- client content: `key` on each tool in `devtools.tools` (`content/local/client.libsonnet`, flight bound to `"F"`), validated at load in `core/src/content/client.rs` (known key name, unique among tools, neither `controls.devtools_key`, `debug_text_key`, `profile_key` nor Escape; play bindings may overlap), and carried to C in `MorkDevtool` (`capi/src/settings.rs`);
- client routing: `devtools_keys` module (`client/src/devtools_keys.{h,c}`) and its `unit-test` checks (`client/src/devtools_keys_test.c`), wired into `ui_window.c` so a tool's key raises its `tool` intent while the panel is open, ignores denied tools, and passes through while closed;
- UI view model and script: `key` on `UiTool` (`client/src/ui_view_model.{h,c}`, `client/src/ui_script.c`, `content/ui/types.luau`) and shown beside each tool's words in `content/ui/base.luau`;
- verification: core content tests, `unit-test` routing checks, `ui-test` panel checks, and `scripts/window-ui.sh` shots taken by tool key presses on the base set and `devtools-denied`.

Out:
- new devtools or mechanisms (flight remains the base tool);
- changing how F12, Escape, or Dear ImGui's arrow/Tab/Space navigation work.

## Context & constraints
- D-UHPSJ722ZYLIDYK3: content names keys by `core/src/content/keys.rs#key_code` (sokol codes).
- D-KLDRXVXUNT5YLWRL & D-XWZZ4ZLC54CTEBWR: the base UI is a Luau script; the script formats each tool's key beside its words so a modder can change how it reads with no code change.
- AGENTS.md, Adding a test: test module behaviour without a server first, extend existing scenarios (`window-ui.sh`), add no new server.

## Next
Client routing (`devtools_keys`), view model, UI script, `ui-test` and `window-ui.sh` updates.

## Evidence
- Content and load checks (criterion 1): `content/local/client.libsonnet` binds flight to `"F"`; `core/src/content/client.rs` validates each tool's `key` (known key name, unique among tools, not `controls.devtools_key`/`debug_text_key`/`profile_key`, not Escape; walk and kit overlaps allowed), tested by `each_devtool_has_its_own_key_neither_the_devtools_key_nor_escape_and_may_overlap_play` and `the_devtools_are_a_bounded_list_of_tools_each_named_once_in_words_a_player_reads`; `capi/src/settings.rs` exposes `key_name` and `key_code` on `MorkDevtool`.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] perf: no performance surface: tool key lookup scans at most `MORK_MAX_DEVTOOLS` (16) entries on key events while the panel is open, and `UiTool.key` is a 16-byte fixed field in the existing view model.

## Log
- 2026-12-12 initialized
- 2026-12-12 phase initialize → execute
- 2026-12-12 added per-tool `key` to client content, core validation and tests, and `MorkDevtool` in the C API
