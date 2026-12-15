---
phase: finalize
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
- client content: `key` on each tool in `devtools.tools` (`content/local/client.ts`, flight bound to `"F"`), validated at load in `core/src/content/client.rs` (known key name, unique among tools, neither `controls.devtools_key`, `debug_text_key`, `profile_key` nor Escape; play bindings may overlap), and carried to C in `MorkDevtool` (`capi/src/settings.rs`);
- client routing: `devtools_keys` module (`client/src/devtools_keys.{h,c}`) and its `unit-test` checks (`client/src/devtools_keys_test.c`), wired into `ui_window.c` so a tool's key raises its `tool` intent while the panel is open, ignores denied tools, and passes through while closed;
- UI view model and script: `key` on `UiTool` (`client/src/ui_view_model.{h,c}`, `client/src/ui_script.c`, `content/ui/types.luau`) and shown beside each tool's words in `content/ui/base.luau`;
- verification: core content tests, `unit-test` routing checks, `ui-test` panel checks, and `harness run window-ui` shots taken by tool key presses on the base set and `devtools-denied`.

Out:
- new devtools or mechanisms (flight remains the base tool);
- changing how F12, Escape, or Dear ImGui's arrow/Tab/Space navigation work.

## Context & constraints
- D-UHPSJ722ZYLIDYK3: content names keys by `core/src/content/keys.rs#key_code` (sokol codes).
- D-KLDRXVXUNT5YLWRL & D-XWZZ4ZLC54CTEBWR: the base UI is a Luau script; the script formats each tool's key beside its words so a modder can change how it reads with no code change.
- AGENTS.md, Adding a test: test module behaviour without a server first, extend existing scenarios (`harness run window-ui`), add no new server.

## Next
Close: every criterion holds, the feel judged good by the owner (2026-12-15), and the harvest is recorded.

## Evidence
- Content and load checks (criterion 1): `content/local/client.ts` binds flight to `"F"`; `core/src/content/client.rs` validates each tool's `key` (known key name, unique among tools, not `controls.devtools_key`/`debug_text_key`/`profile_key`, not Escape; walk and kit overlaps allowed), tested by `each_devtool_has_its_own_key_neither_the_devtools_key_nor_escape_and_may_overlap_play` and `the_devtools_are_a_bounded_list_of_tools_each_named_once_in_words_a_player_reads`; `capi/src/settings.rs` exposes `key_name` and `key_code` on `MorkDevtool`.
- Key routing while open vs closed (criterion 2): `client/src/devtools_keys.{h,c}` (`DevtoolsKeys`) routes F12, Escape, and each tool's key against the live panel state and retained mode admissions, claiming tool keys while open before Dear ImGui and the walk, delivering an accepted intent even if the panel closes before the next frame while still in the world, and passing every tool key through while closed or disabled; tested by `devtools_keys_checks` in `client/src/devtools_keys_test.c` (`unit-test`), which keeps up to `DEVTOOLS_KEYS_PENDING` (8) accepted tool presses in order between updates (a press finding the queue full is dropped, so the earlier ones keep their order) and hands on one a frame through `devtools_keys_arbitrate`, a rendered action going first and leaving the presses waiting; `client/src/walk.h#walk_key_event` ignores OS key repeats (a key the panel took the press of, held across Escape, starts no walking) while key-ups still arrive, the walk's flaw of its kind (`hand_event` already ignores repeats and `dig_event` takes mouse buttons); `client/src/mouse.c#mouse_key_down` makes `pointer_event` take an Escape repeat without freeing the pointer, since the panel's closing by Escape has just restored a borrowed pointer and the repeat would free it again (an earlier version of this note wrongly said the repeat frees only an already free pointer); `devtools_keys_observe` clears the press queue the moment the world ends, so a press from a left world cannot be delivered after re-entry (`unit-test`). The outer input gate `client/src/ui_input.{h,c}` (`UiInput`), wired into `client/src/ui_window.c#ui_window_holds_input`, `ui_window_event`, and `ui_window_update`, records the panel state each rendered draw list was built for (`UiDrawList.devtools_open`, set in `ui_tree_build`) and treats a list whose state differs from the live panel (`devtools_keys.open`) as stale: `ui_window_update` draws it disabled (its controls cannot act, and none counts as interactive), `UI_EVENT_IMGUI` is routed only for a current list that holds input (a stale list with the panel live-open routes `UI_EVENT_HELD`, kept from play and Dear ImGui), and a stale list holds no input of its own. The gate is: live panel open, or (list current and interactive). Live focus transitions (`ui_input_sync_focus`, `UiInputAction.focus`) are applied via `client/src/ui_render.c#ui_render_focus` (clearing Dear ImGui's event queue and held input on focus loss before adding the focus event). So Escape or F12 closing the panel releases input at once whatever the panel's look (only the panel, a custom window with a non-tool button, or a persistent HUD), F12 opening holds play keys before the next list arrives, a persistent HUD takes input again once a list built for the new state arrives, and held/queued navigation keys clear across a same-frame or cross-frame close-and-reopen; tested end-to-end against rendered Luau screens and Dear ImGui in `client/src/ui_test_main.c#test_input_gate` ( with `ui_input_list_stale` always false, 9 of them fail, and with the stale list drawn enabled the sweep of clicks and Space on the old tool toggle fails). `scripts/window-ui.sh` `trusted` phase opens the panel with `key:devtools`, toggles flight on and off with `key:F,key:F`, and closes with `key:devtools`, asserting `devtools: flight asks for mode fly;movement: mode fly;devtools: flight asks for mode walk;movement: mode walk;` in order; shots on the shelf in `devtools-keys/`: `playing-5-F.png` (off), `playing-6-F.png` (on), `playing-7-devtools.png` (off again).
- Key shown in the UI script (criterion 3): `UiTool.key` (`client/src/ui_view_model.{h,c}`, `client/src/ui_script.c`, `content/ui/types.luau`) hands the key name to Luau; `content/ui/base.luau` formats `"[" .. tool.key .. "] " .. tool.words`, tested in `client/src/ui_test_main.c#test_base_devtools` (`[F] Flight`, `[H] Hover`) and visible in the shots above.
- Denied tool ignores its key (criterion 4): `devtools_keys_event` claims the key without raising an intent for `NotGranted` and `KindCannot`; `scripts/window-ui.sh` `forget` phase on `content/sets/devtools-denied.content.ts` opens the panel, presses `key:F`, asserts no `devtools:` ask and no `movement: mode fly`, and closes on `key:escape`; shots on the shelf in `devtools-keys/`, `forget/playing-8-F.png` and `forget/playing-9-escape.png`, show `[F] Flight` greyed out with `"This server does not grant it to you."`.
- Check and suite (criterion 5), at 38443666: `mise run test` passed (`unit-test` 1488 checks, `ui-test` 620 linux / 623 asan checks, 0 failed; 178 s of 151 s, unmeasured on the loaded build host; log in the build host's scratch, `U-NXHPJVAQTWXE5BMW-test.log`); `env -u MORK_OUT mise run check` ran clean at 63 s, over on the build host's shell analysis (41 s), which task/check-headroom cuts.
- No counted pre-merge suite run is recorded for the added unit-test and ui-test work. Review 44's subsequent counted run of main b712a76b passed at 149 s of 151; unit linux 1 s, ui linux 1 s, unit asan 3 s, ui asan 3 s, window ui 30 s. This is post-merge evidence, not the pre-merge run AGENTS.md requires.

- Reserved-key list (D-UHPSJ722ZYLIDYK3, amended), at 420ad4bd: `core/src/content/client.rs#DevtoolsContent::validate` holds one `reserved` list (`controls.devtools_key`, `controls.debug_text_key`, `controls.profile_key`, Escape as the pointer's, and each earlier tool's key as it is accepted), each refusal naming its holder; walk and kit keys are not on it. Tested by `each_devtool_has_its_own_key_neither_the_devtools_key_nor_escape_and_may_overlap_play` (a distinct message for Escape, F12, F3, F9 and a second tool on F; W, A, S, D, 1, 9, F, F1 accepted). `env -u MORK_OUT mise run check` passed (38 s of 60; a first run on the loaded host took 100 s). `mise run test` on the loaded build host (load 44) stopped at the Rust tests twice on `mork-server::allocation steady_ticks_allocate_nothing_on_the_sim_and_generation_threads` (a 60 s allocation-hunt wait, SIGABRT) and once also on `scenarios link::a_client_joins_hears_the_ticks_and_leaves_cleanly`; both passed on their own rerun (24 s); the change touches no server or client code, so the client's `unit-test`, `ui-test` and window phases did not run on this tip. Logs: `U-NXHPJVAQTWXE5BMW-test{,2}.log` in the build host's scratch.
- Reserved-key list (420ad4bd, 285e81ac): astra review found the rule enforced exactly; counted suite on the measuring host at 5a90d159 passed, 141 s of 151; branch CI 48975320822 green on rerun (first attempt hit the lossy-link world flake, B-43HEZHLN7VXEVTIQ).
- The revised keys' look and feel in play: the owner judged them good (owner, 2026-12-15, sheet 2026-12-15-owner-gates, devtools-keys-feel = good).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: devtools tool keys are checked at load against `controls.debug_text_key` and `controls.profile_key` as well as `controls.devtools_key` and Escape, because `window_main.c#event` consumes F3 and F9 before `ui_window_event`, so a tool bound to either would silently be unreachable; play bindings (walk, kit) are allowed to overlap. → D-UHPSJ722ZYLIDYK3's Consequences (the reserved list, now with its reason)
- [x] decision: a UI draw list built for another devtools panel state is inert until one built for the live state arrives → D-VZPQDJVWHHPG62Y5
- [x] backlog: a flight toggle pressed twice before the server acknowledges the first mode change requests flight twice; serialize toggles against the outstanding transition (devtools-keys verify 5) → B-SSH5KSN6OQL55IUE
- [x] perf (→ the closing commit message): no performance surface: tool key lookup scans at most `MORK_MAX_DEVTOOLS` (16) entries on key events while the panel is open, and `UiTool.key` is a 16-byte fixed field in the existing view model.

## Log
- 2026-12-12 initialized
- 2026-12-12 phase initialize → execute
- 2026-12-12 added per-tool `key` to client content, core validation and tests, and `MorkDevtool` in the C API (8c584a0c)
- 2026-12-12 wired client tool-key routing (`devtools_keys`), view model, Luau script `[key] words`, `unit-test`/`ui-test` checks, `window-ui.sh` key-press shots, and README controls
- 2026-12-12 review Must fix: routed devtools keys against live panel state and retained mode admissions, delivering accepted intents across a same-frame close while in-world, with unit-test coverage for F12+tool and tool+Escape sequences (c1eb339e)
- 2026-12-12 review Should fix: checked each toggle command's own text against its expected label in `ui_test_main.c#test_base_devtools` (72378c1a)
- 2026-12-12 review Nit fix: removed unreachable Escape branch and unused `MorkHeldKey` import in `core/src/content/client.rs` (cc55de3a)
- 2026-12-12 verify Must fix: extracted `ui_input.{h,c}` outer input gate following live panel state and `UiDrawList.devtools_open` so closing the panel releases input immediately, with full-path tests in `ui_test_main.c#test_input_gate` (8449c52f)
- 2026-12-12 verify2 Must fixes: separated non-panel interactivity (`UiRendered.other_interactive`) from `UI_INTENT_TOOL` controls so a persistent HUD keeps holding input when the panel closes, and synced live Dear ImGui focus transitions (`ui_input_sync_focus`, `ui_render_focus`) inside `ui_window_event` and `ui_window_update` so rapid close-and-reopen between frames clears queued and held keys; added persistent-HUD and rapid-toggle tests to `ui_test_main.c#test_input_gate`
- 2026-12-12 verify3 Must fixes: replaced the tool-intent split with a recorded panel state per draw list: a list built for another panel state is stale and inert (drawn disabled, no ImGui events, holds no input) until one built for the live state arrives; removed `UiRendered.other_interactive`; tests for the panel alone, a custom window with a non-tool button, a persistent HUD, the stale tool toggle, F12 opening, and rapid toggles
- 2026-12-12 verify4 fixes: the walk ignores OS key repeats so a tool key held across Escape starts no walking (`walk_key_event`); accepted tool presses queue in order (8 deep) and a rendered action no longer discards a pending one (`devtools_keys_arbitrate`); unit-test checks for both
- 2026-12-12 verify5 Should fixes: leaving the world clears the press queue at observation; an Escape key repeat is taken without freeing the pointer (`mouse_key_down`); unit-test checks for both; the toggle-twice finding went to the Harvest as a backlog item
- 2026-12-12 verify 6 (astra): both verify-5 fixes hold, no Must; merge
- 2026-12-12 owner (2026-12-12, review-44 tool-key-overlap): amend — a tool key may share a walk or kit key; D-UHPSJ722ZYLIDYK3 amended on main
- 2026-12-15 owner's play verdict asked on sheet /opt/coding/share/mork/drive-calls/2026-12-15-owner-gates.ask.json, question devtools-keys-feel
- 2026-12-15 owner (sheet 2026-12-15-owner-gates, devtools-keys-feel): good
- 2026-12-15 phase execute → finalize
