# Review: slice/perf-hud task 2 (U-GEEC7FCEUHFLLWEH)

No Must findings; three Should, the rest Nits. Nothing was built or run. Line numbers are approximate (branch files exist only in the diff), so go by the symbol.

## Should

**S1. `capi/src/timings.rs` `Timings::begin_frame` with `core/src/metrics.rs` `Histogram::totals`: a torn read loses a job's microseconds from the rows for good.**
- `record` adds `total_micros` then `count`; `totals` loads `total_micros` then `count`. A worker can be between its two adds, or do both between the reader's two loads, so either can be one job ahead.
- `begin_frame` always stores both totals (`taken.swap(now)`) but only adds to the row `if counted.count > 0`.
- Scenario A: a mesh job is between its two adds at the boundary. The delta is `micros X, count 0`, so it is dropped but stored. The next boundary sees `micros 0, count 1` and the row gets `0/1`. X is in the summary and in no row.
- Scenario B: the reader loads micros, the worker does both adds, the reader loads count. Row N gets `0/1`; frame N+1's delta is `X/0` and is dropped unless another job of that timing finishes in it.
- This breaks the module's claim that the rows and summaries "cannot disagree", and the test name "land in that row and no other". The doc on `totals` admits the tear; `begin_frame` does not handle it.
- Fix: load `count` before `total_micros` in `totals`. Since `record` adds micros first, micros can then only be ahead of count, never behind. In `begin_frame`, do not advance `taken` when the count did not grow, so early micros wait for their count. Sums are then exact, and a job's micros are at worst one row early.
- No test records from a second thread across boundaries; one that asserts the rows' sum equals the totals would cover it.

**S2. `capi/src/timings.rs` `FrameRing::recent`: the capture frame is skipped for mean and worst but still counted in `frames` and `span_us`, so the HUD's frame rate reads the stall as the game's.**
- The new test pins it: `frames: 3, span_us: 30_000` with the capture frame inside.
- `MorkRecent::span_us` is documented as what `frames` over it gives the frame rate of.
- Scenario: F9 stalls 200 ms with a 1000 ms window. The frames line dips by about a fifth for a second.
- This contradicts DESIGN "Cost" ("the stall is never read as the game's … the debug text's figures pass it over") and the `mark_capture` doc.
- Fix: leave the capture row's own duration and its frame out of `span_us` and `frames`, or narrow the docs to "mean and worst".

**S3. `capi/src/timings.rs` `BETWEEN_FRAMES`: nothing ties the three ways a timing reaches a row to `MorkTiming::ALL`.**
- A timing is in a row through `record_clients`, through `record_pump`/`record_actors_pump`, or through `BETWEEN_FRAMES`.
- Scenario: a new worker histogram is added to `histogram()` (the match is exhaustive, so that is forced) but not to `BETWEEN_FRAMES`. Its column is `0/0` forever while its summary counts. `write_rows` now prints every timing, so the file looks whole.
- The test `the_rows_count_what_every_recorded_timing…` lists six timings by hand; the "all 20 columns sum" evidence is a manual play run.
- Fix: a test that every `MorkTiming` is exactly one of `clients(..).is_some()`, pump/actors-pump, or in `BETWEEN_FRAMES` (PILLARS: where two must agree, a test says so).

## Nit

- **N1. `core/src/workers.rs` `Pool::clear_timings`** is still `pub`, though after this diff only tests call it (`workers.rs`, the light bench in `replica.rs`). It clears the histograms without resetting `Timings::taken`. A later caller on a live core would silently lose every job until the totals pass the stale stored ones (`since` saturates to zero). Remove it or make it test-only.
- **N2. `Timings::clear` then `begin_frame`:** a worker job finishing between the two is in the window's summary but in no row, because the ring has no frame under way and `frames.add` drops it. Same for a record racing `clear` between a histogram's clear and the `taken` reset. It is microseconds wide, but the `clear` doc says "its rows and its summaries cover the same frames".
- **N3. `core/src/metrics.rs` `Histogram::clear` doc** still says a concurrent record may be kept as "its bucket but not its total, or the reverse". There is now a third part, `count`, and it can stay one off `summary().count` (the bucket sum) for the whole window.
- **N4. `FrameRow.capture` and task 1's S6:** if the flag is laid out after the cells (offset 168 of 176), `recent` touches one more cache line per row on the per-frame HUD scan. STATE's task 1 perf line still says "three cache lines of its 168 bytes". Update the line; consider folding the mark into `start_us` or a cell.
- **N5. `capi/src/state.rs` `CoreApi::profile`** reads as a getter but marks the row. The mark is set before the write, so a `ProfileUnwritten` still leaves the row marked. A quit profile marks the last row, which had no stall in it. All harmless; say so in the doc or move the mark into the ffi call.
- **N6. Quit profile:** the under-way row lacks the between-frames jobs since its boundary, while the summaries hold them. `write_rows` documents it. STATE's evidence "each column that counted sums to its summary's count" is therefore luck on a quit profile, not an invariant.
- **N7. Overlong lines:** the `mork_core_write_profile` doc in `capi/src/ffi.rs` ("…written in. It removes the oldest…") and two DESIGN lines in "The profile file" run past the wrap.
- **N8. DESIGN "Memory"** copies "176 a row", "630 KB", "750 KB" into prose. It will be stale when task 3 lands; the unit doc is deleted at finalize, so this is low cost.

## Checked, no findings

- **Atomics and ordering:** `Relaxed` is right for counters. `Taken` and the row cells are written by the API thread only. The `Taken::swap` pairs are not torn against anything.
- **Wrap:** the totals are `u64`. The cell and count saturate at `u32::MAX`, as documented.
- **Clear:** `clear` resets the ring, every histogram (through `histogram()`, one way) and `taken`. The new test covers a job before the clear and one after.
- **Wrong row:**
  - Jobs before the first frame are dropped, not put in row 0.
  - The delta is added before `frames.begin`, so it lands in the frame that ends.
  - `EditShown` is recorded on the API thread inside the pump, so it has no tear and lands in its own frame.
- **Capture mark placement:** with the key's write after `frame_begin` of N+1, the stall falls in the interval recorded into row N+1, the marked row. `FrameRow::clear` resets the mark on reuse.
- **GPU trail:** `gpu_timer_begin` advances the slot and reads the frame that last used it, `GPU_TIMER_RING` frames back. It runs after the frame's boundary, so the row offset is the ring depth. A late result is dropped, never recorded later.
- **Per-frame allocation:** `begin_frame`, `histogram()`, `jobs()`, `record` and `recent` allocate nothing.
- **Static allocation (D-PSG42SGCEEZ762OS, by DESIGN's account):** `Taken` (96 bytes) and the 8 bytes per histogram are zero-valid under `init_in_place`'s `write_bytes(0)`, as is `AtomicBool`. Rows are 176 bytes, and 3600 × 176 matches DESIGN's "some 630 KB".
- **C API:** `gpu_trail: u32` is added. The one C caller in the diff (`window_main.c`) and the Rust test caller are updated; no other caller exists on main. `GPU_TIMER_RING` moved to `gpu.h` with no second definition left.
- **Removed `Pool` accessors:** `summaries`, `meshing`, `topping`, `lighting` have no caller left on main beyond those the diff rewrites.
- **Bench:** it fills the ring (4000 > 3600) before timing. `world.sh`'s header names it.

## Not checked

- Nothing compiled or run; the green suite and CI, the bench's 61/77 ns and the play-run profile are taken from STATE.
- The branch's `window_main.c` around `mork_core_frame_begin`, the pending-profile write and `draw_frame_figures`. I relied on the diff and task 1's review for call order, including that the boundary precedes `gpu_timer_begin`.
- Whether `FrameRow` is `repr(C)` (N4 depends on the layout), and the block's size and alignment assertions on the branch.
- Decision records D-PSG42SGCEEZ762OS and L-VVX6UCWSC4IZLENN were not opened.
- The generated header and `scripts/lint-c.sh` on the `int` to `uint32_t` argument.
- The D3D11 path beyond reading it, and whether `bundle-run.sh`'s lists treat the new bench as a measurement.
