# Review: slice/test-shape step 5 (and fix2, a4651fa9)

Read-only: nothing was built or run, and I could not see git, so the tip's identity is unconfirmed. No blocking defect in the code; one Must is conditional on the tip's CI.

## Must
- **M1. CI at the tip.** STATE's last green run is 48665413530 at 13d1d48c. If a4651fa9 (fix2) is later than that, the tip needs its own dispatched run with the targets gate before merge (AGENTS, integrate). If 13d1d48c already contains it, say so in Evidence.

## Should
- **S1. `server/tests/support/world.rs:452`: the measured walk check is knowingly wrong.** `least` scales the 12 m ratio linearly with `ticks`. STATE's smoke run says the ratio holds 300 ticks and not 1,000 (25.8 m against 40), so every `scenario::world` run will print `check failed: walk: …`. Hold the floor at the suite's span only, or make it a floor that does not scale, before step 6's judge reads those lines.
- **S2. Rate ceilings are dropped with no record.** The steady ≤ 256 kbit/s (walk) and burst ≤ 8,000 (view walked, build) assertions are gone in debug and release; `BURST_KBIT_LIMIT` is deleted. DESIGN intends this (rates become figures), but PLAN still says "No budget loses its check: the release limits stay asserted … until step 6". Between this merge and step 6 nothing judges either ceiling. Say so in PLAN's risk section, or keep them until 6.
- **S3. `server/tests/world.rs:35-36`: the counting allocator covers the whole binary, not just `scenario::world`.** That includes `players_limit`, whose `process_cpu` figure (world.rs:1070, 1078) now pays two atomics and a TLS write per allocation on the client and network threads. The comment argues only the sim and the pump. "The trial unchanged" (DESIGN:85) no longer strictly holds; tell slice/limits, and widen the comment to say what it does cost. The deviation itself is sound for the tick and pump figures, and `heap::bench` passes its allocators explicitly.
- **S4. `server/tests/servers.txt:101`: the viewer's reason is stale.** "beside the crowd so that neither starves the other" contradicts the nextest group, which never runs them beside each other. The reason that holds is L-2F3F3OPZ7SQ2PKS6: eight clients at the full view in one process starve the server.
- **S5. Figures the view-walked test printed are gone without a word.**
  - Dropped: the slowest `look_from` (DESIGN:194 lists it as "prints `report` → M"), the fill's pump and input latency, `pages_live` first and most, session and table bytes, and the edit-drawn `live_pages() > 0` assertion.
  - Left with no caller: `support/mod.rs:711` `live_pages`, `:753` `session_bytes`, `:773` `edit_timing`. Remove them, or report the figures in `Viewer`.
- **S6. DESIGN disagrees with the code in four places.**
  - DESIGN:182 still gives the inbox test as "kept", waiting on `parks_waited`; both went.
  - DESIGN:280 says "each player in its own chunk, so no gather"; DESIGN:192 and `support/world.rs:383` say gathered, in one another's reach.
  - DESIGN:284 "a phase whose precondition failed is skipped and named" is not implemented.
  - DESIGN:285 "link conditions and capacities are parameters of `support::world`" is not implemented (`start_world_server`, world.rs:127, takes none).
  - Fix the doc or the code; I'd fix the doc.
- **S7. `server/tests/world.rs:1246` `steady_kbit` copies arithmetic the core still has.** It is the removed `Traffic::kbit_per_s`, comment included, beside `Traffic::sent_kbit_per_s` (core/src/net/server.rs:111). PLAN's "no rate over wall time is left to compare" is then true only outside `measure`; say so there.

## Nit
- **N1.** STATE Harvest's `test-hooks` line still lists `parks_waited` among what the feature gates.
- **N2.** `scripts/wall-check.sh:23`: the `report` row lost a space and no longer lines up; the `measure` text wraps at :21-22.
- **N3.** `tools/harness/src/suite_times.rs:319-320`: `fail` prefixes "suite-times:" for `suite-targets`' read errors too.
- **N4.** `.work/slice/U-X5SCOV2KF2G6VDXU-limits/DESIGN.md:69` names `walk_for`, `join_and_open` and `sent_kbit_per_s_since` as world.rs helpers; they are gone or moved. For the lead or limits.
- **N5.** PLAN step 5 is still `[ ]` though each done-when has evidence; tick it or name what is open. The smoke run is at bb63ffdb, before the nextest group and the merge; fine as a smoke run, but say it was not repeated.
- **N6.** The branch edits three learnings, where AGENTS says the lead edits them on main. The STATE Log gives the reason (the record check fails on an unresolved ref), and it is a repoint only; the lead should accept it knowingly.

## Checked and sound
- **Deviations.**
  - Join twice: 16 sessions held as a delta, and `JOIN_LIMIT` kept in release for both.
  - Fresh join-among client: the seat is waited free first.
  - Build before walk: the walk starts from held ground, with stalled steps and refused inputs as deltas.
  - Targets gate in `test.sh`: under `set -e`, with no EXIT trap on CI, after the 105 s hold. A target whose test did not run fails, so a rename cannot orphan one.
  - nextest group: the world override comes first so its priority 20 wins; ended at 300 s; output kept for the phase lines.
- **Build accounting.** The identity `applied + ignored == sent` is held by the wait, and the allowed denial set is 6 of 8 (`Unplaceable` and `NotHeld` excluded), as DESIGN:192 says. `applied × 4 ≥ sent × 3` goes by design.
- **View-walked assertions.** Every one is in `Viewer::walk`, and the tick budget holds over the whole run in both tests.
- **Core test for the inbox test.** `a_reader_aborted_while_it_runs_has_its_buffer_freed` holds the one leak the old test could reach.
- **Rename.** No `test-peers` is left in code, scripts or Cargo files. `build.sh:147` enables only `heap-counts`. The module name `test_peers` still fits what it holds. D-IBRULKICUTKAUGUH:18 and B-UBMNFYIX2FMYCVAR:11 still say `test-peers` and are the lead's at the merge, as Harvest says.
- **Wall check.** `measure` is Rust-only, and the C plant fails. There are nine marked reads in `players_limit`, with `steady_kbit`'s `.age` standing in for the removed call. The allowlist's three `support/world.rs` lines match `join_together`.
- **Learnings' refs.** All three resolve: `support/world.rs#open_together`, `#pump_current`, and the renamed allocation test. `servers.txt` matches the renames and the eight removals.
