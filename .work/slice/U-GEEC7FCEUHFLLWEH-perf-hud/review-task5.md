**Review: slice/perf-hud task 5** (read-only; `profile.rs` findings are cited by symbol, as I read it from the patch)

No Must findings. Task 5's changes are all present, and the first two shown-bys are met; the third (the owner's profile) is correctly left open, with the task unticked.

## Should

1. **The reader's under-way handling never runs on a real profile, and a quit profile's last frame is dropped.**
   - `mork_core_write_profile` marks the frame under way as the capture before it makes the text (`capi/src/ffi.rs:1557-1559`), for key and quit alike. So every real profile's `under-way` row says `capture yes`.
   - `Profile::stood_out` filters out capture frames, so the under-way row can never be listed. The `under_way` arms of `unsaid` and the "heap: not yet counted" line in `Profile::show` are dead outside the tests.
   - For `cause quit` that row is a whole game frame: `frame()` ran to `sg_commit` and the write comes later, in `cleanup` (`window_main.c:1118-1121`). Its CPU and draw are the game's, and `window_main.c:1118` says a failed play run's last frames "are the ones to send", yet the reader passes it over.
   - The fixture hides this: `made_up()` writes the under-way row with `capture no`, which the writer never does.
   - This is the Harvest item ticked as "done in task 5, `profile.rs#Frame`" (STATE.md): parsed, but never shown.
   - Fix: decide by cause. For quit, the under-way row's CPU counts despite the mark; for key, it is the stall. Make the fixture match the writer (last row `under-way … yes`) and test both causes.

2. **`gpu_arrived` is wrong for a key profile.**
   - A key profile is written at `window_main.c:1010-1013`, before `gpu_timer_begin`/`report_gpu` at 1034-1037, so its under-way row holds no GPU cells yet.
   - `Profile::move_gpu_back` sets `gpu_arrived = later row exists`, so frame `len-1-trail` is said to have arrived when it has not.
   - It also cannot tell this from a result the timer dropped. Either derive it from cause and count, or say "not timed" when the count is 0.

3. **Shared parsing now lives in the wrong module.**
   - `TIMINGS`, `Timing` and `timing()` serve two readers but sit in `trial/logs.rs`, whose header says "a rung run's figures"; `trial/mod.rs` makes `logs` `pub` only for this.
   - The `"the line '{line}' does not read as its kind"` message is now written three times: `logs.rs:234`, and `Profile::read` and `columns()` in `profile.rs`.
   - Move the timing-line reader, the list and the broken-line message to one module both use.

4. **`STANDS_OUT_BY` fails silently on a rename.** In `stood_out`, `filter_map(position)` drops a name that is not in `TIMINGS`, so a renamed timing would quietly stop counting. Resolve with `expect`, or hold places rather than names.

## Nit

- `Profile.made` is a `Vec<String>` indexed by place in `PARTS`; the trail is found by `position("gpu-trail").expect(..)` and the tests use `made[0]`/`made[8]`. A struct, or parsing the trail as the part is read, is cleaner.
- `PARTS` is documented as "in the order the client writes them", but order is not checked, and parts and timing lines may interleave. Enforce it or drop the claim.
- In `Profile::read`, the row-order error "follows the frame under way, or one that began after it" also fires for equal starts.
- `show_heap` prints "resident 0 to N" when the first row has no reading yet (the writer's 0 means unread, `timings.rs` `FrameRow::resident_bytes`).
- The "passed over" count in the frames line is at least 1 on every real profile (the under-way row); it reads as if a key capture happened mid-session.
- `the_heaps_columns_are_the_ones_the_writer_names` scrapes one source line. It has precedent (`logs.rs:503`, `stamp.rs:527`) and fails loudly if rustfmt wraps the array.
- `main.rs` header comment: the edited line runs past the wrap, and the list now reads "…, and the trials…, a play profile…, and the suite's shape".
- `Profile` and `Profile::read` are `pub` but only used in the module.
- README: fine against `core/src/folders.rs:12-13`. `$XDG_DATA_HOME` takes precedence when set, so "(or …)" slightly understates it.

## Verified correct

- **Interval placement.** The interval is recorded before the boundary (`window_main.c:990-1001`), so row N holds N→N+1, as the reader assumes.
- **GPU shift.** The trail is exactly `GPU_TIMER_RING`; late results are dropped, not shifted (`gpu.h:26-30`). `frames[at] ← rows[at+trail]` is the right direction, and a wrapped ring's first `trail` rows are correctly discarded.
- **GPU columns by clock.** A GPU timing with no summary has all-zero cells, so skipping it is harmless.
- **Rows against summary.** Rows can only undercount (saturation, the clear race), so refusing rows > summary is sound.
- **Median and stand-out.** Empty input gives `None`; the lower-middle pick, the usual-0 guard, and the top-10-then-chronological sort are right.
- **Refusals.** First line, missing/duplicate/unknown part, summary, truncated row, cell, kind, capture word, order, row after under-way, no columns line, and unknown/duplicate/missing column are all covered.
- **`window-play.sh:111-116`.** It fails on a harness non-zero exit under `set -e`/`||`. The `^heap: [1-9]` grep hits only the top-level line (per-frame lines are indented), and "heap: no whole frame" and "frames: none" both fail it. It is equivalent to the old awk and stricter on format.
- **Owner's condition evidence.** The cited lines are accurate: `debug_text_step` returns at 955-958 before the walk and formatting; `draw_text` 316-319 is guarded; the boundary is at 1001; the resident read is at 946-954. The resident-bytes syscall still runs at the cadence while hidden; the evidence and DESIGN.md's Cost disclose that. Whether that meets "inactive" is the owner's or lead's reading, not a factual error.
- **Records.** Evidence, Harvest and Log entries hold why and proof, and the `perf:` line is present. Its two suite times are unmeasured runs and labelled so.
