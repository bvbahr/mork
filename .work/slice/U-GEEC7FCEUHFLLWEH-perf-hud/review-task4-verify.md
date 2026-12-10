# Verify: slice/perf-hud before merge

**No Must. Two Should, both in records; the code is fit to merge.** Nothing was built or run. Line numbers are the branch worktree's where I opened the file, otherwise by symbol. The generated header is not in the tree, so the ABI points are read from the Rust side and `cbindgen.toml`.

## 1. ph4 findings

| # | Verdict | Where |
|---|---|---|
| S1 levels | fixed | The owner ruled four steps (STATE log, "owner, debug-text sheet"). `content/local/client.libsonnet:47`; DESIGN "The toggle"; PLAN task 4. |
| S2 table overflow | fixed | `figures.c#debug_level_shows_log` (state and not table); `window_main.c#draw_text`; tested in `figures_test.c#level_checks`. |
| S3 walking keys | fixed | `core/src/content/client.rs:312` (`held_key` in `validate_keys`); `keys.rs#MorkHeldKey`, `HELD_KEYS`; `window_main.c:425-442`. |
| S4 cadence untested | fixed | `figures.c#figures_due`, `figures_test.c#due_checks`; `debug_text_step` calls it. `draw_text`'s choice of blocks is tested through the `debug_level_shows_*` functions. |
| S5 shots | partly | STATE Evidence now cites the sheet `drive-calls/2026-12-10-debug-text` "on the shelf" in place of the host path, but gives no dert link (see Should 2). |
| nit: `FIGURE_LINES` / `append` | fixed | `figures.h` (20, "which fills them"); `append` returns on `full` or `count == 0`; `table_checks` asserts 20 and not full. |
| nit: unused heap fields | fixed | `bytes_worst` is shown in both shapes; `frames` is gone from `MorkRecentHeap` (`timings.rs:211-224`). |
| nit: profile line | fixed | `app.debug.profile[SCREEN_TEXT_LINE_BYTES]`; `say_profile` takes the first line and adds an ellipsis. |
| nit: worst list nesting | answered | Comment in `figures_compact` says why the named systems are disjoint. I did not check that claim against the scopes. |
| nit: `redraw_ms` > window | fixed | `client.rs#DebugTextContent::validate` (`between(redraw_ms, 1, window_ms)`), tested. |
| nit: untested formatting | fixed | `compact_checks` covers B, GiB, negative live bytes and a falling resident change. |
| nit: "owner's mockups" | fixed | Gone from `figures_test.c`. |
| nit: "appended, never renumbered" | fixed | Gone from the `MorkDebugLevel` doc. |
| nit: `static HEAP` under clippy | fixed | `scripts/check.sh:15`. |
| nit: STATE task 3 perf line stale | fixed | Now "once at the text's cadence (base set 250 ms)", STATE.md:168. |
| nit: overlong lines | partly | `scripts/world.sh` is fixed; `PLAN.md:53` is still over, and new ones appeared (see Nits). |

## 2. The merge of main (a50bee83)

Both sides survived in all seven files; nothing is lost or doubled, and there are no conflict markers in the tree.

- **`capi/Cargo.toml`:** `heap-counts` and `test-inputs = ["mork-core/test-peers"]` are both there, once each. `server/Cargo.toml` keeps both as dev-dependencies beside `mork-heap`.
- **`capi/src/settings.rs`:** one merged `use` of `mork_core::content` with `MouseContent`, `MorkDebugText` and `MorkProfiling`. `debug_text_key` and `profile_key` sit before `mouse: MorkMouseSettings`, and `from_content` fills all three.
- **`unit_test.h`, `unit_test_main.c`, `build.sh`:** `figures` and `mouse` are both declared, called and listed in both source lists.
- **`client.libsonnet`:** `controls.mouse` and the two keys, `profiling` and `debug_text`, once each.
- **`client.rs`:** `ControlsContent` holds `mouse` and both keys. The test JSON has all of them, and main's mouse test stands beside the new ones.
- **`window_main.c`:** main's pointer lock is intact (`take_pointer`, `free_pointer`, `pointer_event`, `watch_pointer`, `free_pointer_for_ui`, `mouse_turn(&app.settings.mouse, …)`). `event` (832-866) takes the two content keys first, then the UI, the pointer and the walk, as main ordered them.
- **`build.sh:147`:** `--features mork-capi/heap-counts` is added to main's cargo line. The server's `test-inputs` is a dev-dependency, so the shipped library does not take it.

## 3. Escape, the asserts, the refusal, the tests

- **Escape:** `MorkHeldKey::Escape = 256` is in `HELD_KEYS`, and `FREE_POINTER_KEY` is `MorkHeldKey_Escape` (`window_main.c:459`).
- **Asserts:** `window_main.c:435` checks `KEYS` + 1 == `MORK_HELD_KEYS`; `:437-442` checks all ten codes against sokol's. `settings.rs` asserts `MORK_HELD_KEYS == HELD_KEYS.len()`. Sound.
- **Refusal:** `"{control} {name:?} is {holder} already"`, with `holder()` giving "the walk's" or "the pointer's"; a clash between two controls names the earlier one.
- **Tests:** `the_debug_text_and_profile_keys_are_keys_no_other_control_has` covers W, A, S, D on the debug key and S on a kit slot. It also covers Escape being unnameable and no name reaching its code. `keys.rs` tests `held_key(256)` and both holders.

## 4. The cycle

They agree. Base content is `["state-and-figures", "state-and-table", "figures", "hidden"]`, play starts at the first and scripted runs at `state`, and the content test asserts it ("the owner's four steps"). DESIGN "The toggle", PLAN task 4 and README:36-40 say the same four in the same order.

## 5. What could break main

- **ABI:** fine. `MorkHeldKey` and `MorkProfileCause` are in cbindgen's `include`. `MorkRecent::durations` is last and `MorkRecentHeap` has no `frames`. `MorkSettings` grows mid-struct, which the header digest covers. `mork_core_timing_info` is gone and nothing in `client/` calls it (`report.c` uses `mork_core_timing_line`).
- **Per-frame allocation:** none found. `frame_begin`, `frame_resident`, `recent_frames` and `recent_heap` take slices or stack values; `MorkText::written` writes in place. `FigureWindow` is on the stack and `FigureLines` is static. `resident_bytes` reads a descriptor into the stack, at the cadence. Only `write_profile` allocates, on the key or at quit.
- **`servers.txt`:** unchanged. The two new benches are `#[ignore]`, and one starts a `ScriptedClient` inside `world.rs`.

### Should

- **S1. STATE names the reference machine.** "rob1" appears in Evidence (criterion 3), in a Harvest `perf:` line and in the log. AGENTS.md says records call it the reference machine and name it only there and in its decision. The Harvest line is promoted at finalize, so fix it now.
- **S2. Evidence for the level shots has no dert link** (ph4 S5, half done). AGENTS.md "review" wants shots linked through dert; task 1's shot is, and task 4's is a sheet name only.

### Nit

- **Decision records edited on the branch:** D-GFA2WEPZTFD5MWA7 and D-NBONQOCRU2UWE2FN change here, against "Where unit records are edited". Their refs would dangle otherwise (`mork_core_timing_info` is removed), so the lead should accept this at the merge knowingly.
- **PLAN is behind:** task 4 is still `[ ]` while STATE's Next moves to task 5. PLAN's criterion 4 line names only the perf-hud sheet, though the shots and the ruling are on the debug-text sheet.
- **Overlong lines:** `PLAN.md:53`, `README.md:37`, `STATE.md:109,168,210`, and `window_main.c:818` at 121 columns. DESIGN "The toggle" is ragged mid-paragraph.
- **`MorkDebugLevel` order:** `Table = 5` sits after `Hidden = 4`, a leftover of append-only numbering now that the doc line is gone. Nothing depends on the order.
- **`window_main.c:435`:** the assert counts `KEYS` but does not hold "each once"; a doubled W with Space missing would pass. The comment at 422-424 claims more than the assert checks.
- **Harvest provenance:** two `decision:` lines carry "(review task 2, S1)" and "(verify of task 1's review, nits)". Drop these when promoting, as a decision holds only the why.

## Not checked

- The generated header and digest, since nothing was built.
- The Windows build of `figures.c` and `platform.c`.
- CI's test times against main.
- `capi/src/profile.rs`, `timings.rs` internals and `heap/src/lib.rs`, beyond what earlier reviews covered.
