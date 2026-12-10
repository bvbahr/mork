**Verify: review-ph5 fixes, slice/perf-hud task 5** (read-only; nothing built or run; paths under `tools/harness/src/`)

All four Shoulds are fixed and no new Must; one new Should, in the quit handling.

| Finding | Verdict | Where |
|---|---|---|
| S1 under-way row by cause | fixed | `profile.rs:47-59` (`Cause`), `:283-287` (a quit's last row unmarked); the fixture's last row is `under-way … yes` for both causes, each tested |
| S2 `gpu_arrived` for a key | fixed | `profile.rs:299-312`: a key's under-way row is no arrival row, and a zero count reads `Gpu::Untimed` |
| S3 shared parsing | fixed | `timing.rs` holds `TIMINGS`, `Timing`, `timing()`, `broken()`; the message has one site (`timing.rs:51`); `trial/mod.rs` has `mod logs` private |
| S4 silent rename | fixed | `timing.rs` `place()` panics; `profile.rs:333` uses `STANDS_OUT_BY.map(place)`; `should_panic` test |
| Nits | fixed, except the two below | parts order enforced, trail and cause parsed as read, equal-start wording, resident from first reading, passed-over count, `main.rs` header, `Profile` private, README |

Two nits are not changed: `made` is still a `Vec` by place in `PARTS`, and the heap-columns test still scrapes one source line (the review noted it has precedent).

**Cause handling against the writer**
- **Key is correct.** The profile is written at `window_main.c:1010-1013`, before `gpu_timer_begin` at 1037, so `arrivals = len - 1` is right.
- **Quit is correct for a clean quit.** `cleanup` (`window_main.c:1118-1121`) runs after `frame()` reached `sg_commit`, and `mark_capture` at `ffi.rs:1559` marks that row regardless of cause.
- **The three GPU states hold.** Summaries are written only when counted (`capi/src/timings.rs:764-770`), so a session with no live timer has no `gpu` summary and reads `Arrived` with nothing awaited. `gpu_timer_begin` returns `timed[GPU_SPAN_FRAME]`, so a zero frame count means no result.

**New Should**
1. **A failed quit's last frame did not run whole, but the reader says it did.** `frame()` returns early on a failed pump or `play_step` (`window_main.c:1017-1030`) before `gpu_timer_begin` and before the `frame` scope ends at 1093, then `cleanup` writes the quit profile. Line 1118 calls these "the ones to send".
   - The under-way row then has no GPU arrivals, so frame `len-1-trail` is said "untimed on the GPU, its result late" (`profile.rs:437`) when its result was never read.
   - The `Cause::Quit` doc (`profile.rs:55-58`) and the new STATE.md decision line both claim "ran whole".
   - Fix: when a quit's under-way row counted no `frame`, treat it as holding no arrivals, as for a key, and say the frame was cut short. Correct the two texts.

**New Nits**
- `Gpu::Untimed` always says "its result late" (`profile.rs:437`). The session's first frame is never timed (`gpu.c:334-337`) and a frame the GPU could not time is not late; this is likely what the STATE.md evidence hit ("the join's first frame … said untimed"). Say "untimed on the GPU" only.
- A key profile written in the run's last frame leaves a real capture stall that a later quit unmarks (`profile.rs:283-287`). It is rare and the writer cannot tell them apart; worth a line in the `Cause::Quit` doc.
- `after()` is a generic word helper made `pub` in `timing.rs` only for `logs.rs`'s `window:` line.
