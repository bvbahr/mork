---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-12
success_criteria:
  - every size the C client computes from content, the network or a server-chosen count (allocation sizes, buffer lengths, element counts times strides) uses C23 ckd_* checked arithmetic, and an overflow is refused visibly instead of wrapping; the sites are listed in Evidence
  - a test drives at least one such site with values that would wrap and sees the refusal
  - the C lint (scripts/lint-c.sh, clang-tidy) or a check fails on a new unchecked multiplication feeding an allocation, if a reasonable rule exists; otherwise the reason is recorded
  - mise run check and mise run test pass; branch CI passes on all three jobs
---

# task/checked-sizes

## Purpose
A size that wraps can make the space reserved smaller than the data the client writes.

## Scope
In: client/src external sizes, C23 checks where not already bounded, regression checks and C lint.
Out: other parts of B-CIGVZOGUCJ4RVU6V, changes to capacities, budgets, the core or the C API.

## Context & constraints
Keep exact, frozen blocks (D-VJ4AJBXXRDPTBKNA, D-PSG42SGCEEZ762OS), visible failure and the client's C23 baseline (D-4SQBHPR4NLSROU5T). Both shipped targets are 64-bit (scripts/build.sh).

## Next
Independent review and integration by the lead; no server ledger changes.

## Evidence
### Client size inventory: checked or newly bounded
- launch.c host_open and host_load_content, visit.c session setup: Rust supplies process, content and session footprints directly. platform.c block_alloc now uses block_round for the remaining padding, rejecting invalid alignment or overflow with nullptr; callers report allocation failure. ui_host.c host_layout uses the same rounding and checks the bytecode and script heap ends at sizing and placement. ui_window.c checks the draw heap addition, frees temporary bytecode on failure and records frozen bytes only after a successful open. Thus report.c totals only disjoint allocated blocks, and cleanup of a failed open cannot subtract an unreported block.
- window_main.c and actors_scene.c: --actors in launch.c can replace the validated crowd size. Test presence without addition; check crowd plus remotes once before allocation and reuse the result for the session. actors_render.c checks mesh vertex and index bytes and refuses an index count too large for sg_draw.
- shot.c checks RGBA readback bytes (the actual window can be resized); png.c checks filtered row and image bytes and stored-deflate framing against size_t and the single PNG chunk limit. Source and destination row offsets stay inside these images; block count divides before adding one, each block consumes at most the remaining bytes. Failure returns false to the shot caller.
- platform.c resident_bytes and fdinfo_bytes/memory: check proc page and unit products and per-descriptor and aggregate byte sums. Failure reports the measurement unavailable, not a partial size. visit_log.c keeps the ring cursor and held count within VISIT_LOG_LINES instead of indexing by an ever-growing signed count of messages across retries.

### Already bounded (no duplicate checks)
- terrain.c and terrain_cull.c: core/src/content/client.rs and core/src/session.rs cap pages and resident chunks at MAX_MESH_PAGES and MAX_SLOTS. These bound page, header, changed/next/seen/order, sector and run allocations, staging offsets, sorted spans, ring prefixes, run IDs and draw instances (even pages times PAGE_QUADS fits signed int). terrain_cull_take checks dirty indices, counts and the sector sum (u32 counts summed into u64); live page lists come from core session storage.
- crowd.c arrays (calloc, sort, search) use a u32 count and fixed records, fitting size_t even before session validation. capi/src/actors.rs session_layout checks MAX_DRAWN_ACTORS; core/src/actors/table.rs sizes rows from this capacity and the rig's MAX_BONES (rigs.rs, doll.rs). Hence actors_render.c palette, light and placement buffers, per-kind first-row offsets, row uploads and draw counts fit. Kinds are checked against MORK_MAX_ACTOR_KINDS. beams.c and carried.c use fixed slot strides, static assertions and loops below MORK_LIGHT_SLOTS, not server-sized buffers.
- launch.c, window_main.c, world_target.c and light_check.c: core/src/content/view.rs checks both render dimensions against MAX_WINDOW_EDGE from client.rs. Pixels fit u32, sample bytes fit size_t, and the judge checks its readback capacity. Window settings have the same edge bound. Viewpoint indices stay within MORK_MAX_VIEWPOINTS.
- ui_window.c script input and ui_script.c/ui_pool.c: capi/src/settings.rs and core/src/content/ui.rs bound source, window frames, script and draw heaps. TLSF live bytes fit their region; shrinking subtracts only a smaller request. ui_host.c frame indices are within the configured window or fixed sample ring. ui_tree.c visit/append/room_for bound nodes, text spans, label/line truncation and command offsets consumed by ui_render.c. ui_view_model.c, ui_script.c and devtools_keys.c use the validated tool and mode arrays and fixed intent queues.
- launch.c and ui_window.c token advances consume at most the remaining string including a delimiter; platform.c Windows argument counts and conversion lengths are nonnegative int on success, so terminator and UTF-16/pointer strides fit size_t. File reads reserve the terminator (platform.c, ui_test_main.c). crash_log.c caps paths; visit_log.c, screen_text.c, figures.c, display_line.c, gpu.c, shader and window path builders write into fixed buffers via bounded formatting. No network packet or content-file parser in C.

### Tests and lint
- ui-test test_block_sizes drives SIZE_MAX through block alignment, bytecode placement and heap end, checking nullptr, zero footprint and the explicit overflow reason. unit-test visit_log_checks verifies ordering and extent after two laps. Neither starts a server.
- Both bugprone-implicit-widening-of-multiplication-result and bugprone-misplaced-widening-cast are errors in .clang-tidy. A negative probe with unsigned n and stride failed for malloc(n * stride) and malloc((size_t)(n * stride)), respectively. Neither diagnoses general size_t arithmetic already at full width; the enabled checks are not a proof of all allocations.
- scripts/build.sh cross-builds with Zig targeting x86_64-windows-gnu, not MSVC; the target's stdckdint.h probe passed without a shim. scripts/check.sh runs C analysis, not the Windows build; CI runs that separately.

### Verification
- 75a82991: [local check and suite excerpts](http://10.11.1.21:8765/_/s/si3cnmhksk). `mise run check` passed, then `mise run test` passed (956 Rust tests; Linux and ASan client, unit and UI steps). Time unjudged on the build host.
- [CI 49027238136](https://github.com/bvbahr/mork/actions/runs/49027238136) passed on 75a82991: linux (including check, test and scenarios), windows and windows-run.
- On main merged in (cone fix): mise run test 964 passed, 11 skipped. CI 49030455514 at fcc08372 failed only on main's known cone test, fixed on main since.

## Harvest
- perf: checks are at allocation, capture and reporting boundaries; no per-element checks in bounded draw/upload loops. No performance claim, new measured run or known performance gap.

## Log
- 2026-12-12 initialized
- 2026-12-12 phase initialize → execute
- Audited external sizes, checked the unbounded arithmetic and added module tests and widening lints.
- Initial check and unmeasured suite passed. Recheck after the cleanup and ring edits found GCC flagged the initialized decline fixture's strlen-sized memcpy. Switched that test copy to bounded formatting and separated the decline and ring exercises; no analyzer exemption.
- 2026-12-12 phase execute → finalize: serial check, suite and all CI jobs passed; ready for review.
- 2026-12-12 reviewed (astra: merge; its nit fixed by the lead: fdinfo_memory refuses a read error and a client past the dedup table)
