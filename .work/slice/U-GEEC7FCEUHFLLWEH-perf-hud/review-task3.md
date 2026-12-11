# Review: slice/perf-hud task 3, and verify of task 1 and 2 fixes

No Must. Four Should, the rest Nits. Nothing was built or run; branch-only files were read from the diff, so go by symbol where a line is approximate.

## 1. Verify

### Task 2 findings

| # | Verdict | Where |
|---|---|---|
| S1 | fixed; the test is a weak guard (see below) | `core/src/metrics.rs` `Histogram::record` / `totals`; `capi/src/timings.rs` `Taken::take` |
| S2 | fixed | `FrameRing::recent` (`captured_us`, `lasted`); `MorkRecent` docs; test now expects `frames: 2, span_us: 20_000` |
| S3 | fixed | `every_timing_reaches_the_rows_one_way`; its `cores_own` list is by hand, which is acceptable |
| N1 | fixed | `core/src/workers.rs` `clear_timings` is `#[cfg(test)]` |
| N2 | fixed (documented) | `Timings::clear` doc |
| N3 | fixed | `Histogram::clear` doc |
| N4 | fixed | `#[repr(C)]`, `capture` at offset 8, size test, STATE perf line |
| N5 | fixed | mark moved to `mork_core_write_profile`, after the capacity check, with the reason |
| N6 | fixed | STATE evidence reworded, plus a backlog line for task 5's reader |
| N7 | partly | `ffi.rs` doc is rewrapped; the three DESIGN lines only moved the overflow one line down ("It is not a stamp…", "column, not a new format…", "which frames, which system…") |
| N8 | fixed (updated) | DESIGN Memory: 208 a row, 750 KB; 3600 × 208 = 748 800 agrees |

**S1 in detail**
- **Ordering is sound.** `count.fetch_add(1, Release)` is the last write and `totals` loads the count with `Acquire` first. Each count RMW heads a release sequence the later RMWs continue, so a reader that sees count c sees the micros of all c records, with several workers on one histogram too.
- **The boundary is sound.** `Taken::take` stores only when the count grew, so micros that run ahead wait. Sums are exact; a job can show as `X/0`-merged then `0/1`, as documented.
- **The test can fail the old code, but only by chance.** The old code lost micros only when a boundary saw a count delta of 0 with a micros delta above 0. With a worker recording far faster than the boundaries, that is rare; STATE itself says one run in three. It never fails falsely on the fix.
- **Should (V1):** add a deterministic test of `Taken::take`. `take({micros: X, count: 0})` returns `None` and stores nothing; then `take({X, 1})` returns `X/1`. That pins the boundary half on every run.

### Task 1 verify findings

| Finding | Verdict | Where |
|---|---|---|
| Should: dangling decision refs | fixed in substance, wrong place (V2) | both decision files in the diff |
| fsync in the frame | fixed | `Profiles::write` is a plain `write_all` |
| stray draft | fixed | no draft is made |
| placed but reported unwritten | fixed | no folder sync |
| overwrite not atomic | fixed | `File::create_new` |
| quit row reads `under-way` | harvested | STATE backlog line |
| F9 on a scripted run's last frame | accepted | STATE log |

- **Should (V2):** the branch edits `D-GFA2WEPZTFD5MWA7` and `D-NBONQOCRU2UWE2FN` itself. AGENTS.md says decisions are edited on main by the lead from the branch's report. Either drop the two hunks and report them, or have the lead accept them knowingly at the merge.
- **Nit:** `create_new` gives the profile the umask's mode where `Draft` gave 0600. A profile holds the host name and nothing secret, so this is fine.

## 2. Task 3

**Global allocator (`heap/src/lib.rs`)**
- No findings on reentrancy (atomics only, no thread-local), `alloc_zeroed`, null handling, overflow (i64 live, saturating u32 cells), or memory from before install (a static global allocator has no "before").
- Realloc counts one free and one allocation of the full new size, as test-support did.
- **Nit:** `allocations` and `bytes` therefore include every realloc at full size, so a `Vec` growing to 2 MB reads as 2 MB asked. The realloc doc says so; `HEAP_COLUMNS`' doc does not.
- **Nit:** the four statics share one cache line, and every allocating thread does three locked adds on it. `heap::bench` is single-threaded, so the 24 ns figure is the uncontended cost. The frame run covers contention only loosely (one run each, build host). Say "uncontended" in the perf line.
- The server binary does not link capi (it is a dev-dependency), so it and the server child are uncounted. No findings.

**Feature gating**
- No findings on correctness. `heap-counts` is named only by `scripts/build.sh`. `check.sh` and `test.sh` use no `--all-features`. Test binaries see the feature off. A stray `--features` on a test build fails at compile with a two-allocators error.
- **Should (T1):** nothing tests that the shipped library counts. Every Rust test runs with the feature off, and `c_api.rs` checks only the column names. If `--features` is dropped from `build.sh`, every row silently reads 0; PILLARS: where two files must agree, a test says so. Have the suite's play run (task 5 reads a real client's profile) assert some row has `allocations > 0`, or do it in `client-test.sh` now.
- **Nit:** the `static HEAP` lines are compiled only by `build.sh`, never by clippy.

**One set of totals and the cycle reasoning**
- No findings. `mork-heap` is a leaf linked once per artifact. The DESIGN reasoning holds: the core's test build and test-support's normal core would be two crates.
- test-support keeps `signed` and its group counters, and `Counts` and `live_bytes` read through `HeapCounts`.

**Resident bytes**
- Read by the existing `resident_bytes` (`client/src/platform.c:283`): `/proc/self/statm` on Linux, `GetProcessMemoryInfo` on Windows with psapi already linked. Cadence is once a `window_ms`, on the frame thread after the boundary.
- **Should (T2):** the Linux read is `fopen`/`fscanf`/`fclose`, which is a libc malloc and three system calls. It now runs in steady play once a window, inside the `frame` timing, in every run including measured ones. Neither the cost nor the C-side allocation is in the `perf:` line, and D-PSG42SGCEEZ762OS's "arenas and pools in the C client" is not addressed. Either read with `open`/`read` into a stack buffer, or state and accept it.
- **Nit:** `mork_core_frame_resident` returns Ok when no row is under way (before the first `frame_begin`, or with an empty ring). The reading is dropped, against its `must_use` text.
- **Nit:** after `mork_core_timings_clear` the rows read resident 0 until the client's next reading, up to a window later. The doc says only "rows before the first reading".
- **Nit:** if content allows `window_ms` 0, the read happens every frame. I could not see the bound.

**Row layout and size test**
- No findings. Offsets work out to `start` 0, `capture` 8, `micros` 12, `counts` 92, `allocations` 172, `frees` 176, `bytes` 184, `live` 192, `resident` 200, total 208. All are zero-valid, as is `HeapTaken`.
- `FrameRow::clear` covers every field. `begin` reads the carried resident before clearing, which is right for a ring of one.
- **Nit:** the size test's comment cites DESIGN.md, which is deleted at finalize.

**Boundary, per-frame and static allocation**
- No findings. `begin_frame` adds four loads, three swaps and five stores, with no allocation, lock or system call. The first boundary and the one after a clear drop the delta because no row is under way.
- **Nit:** `frame_boundary::bench`'s 61 ns is task 2's figure and was not re-taken with the heap's work.
- **Nit:** `HeapTaken::swap` could be plain stores, since only the API thread writes it.

**C API**
- No findings. `mork_core_frame_resident` goes through `enter`, takes a null or dead handle as `BadArgument` (tested), and changes the digest through the generated header.

**Docs against code**
- **Nit:** "the process's heap" and "the C client's heap" (`capi/src/lib.rs`, `FrameRow`, `heap/src/lib.rs`) overstate. Only Rust's allocations are counted; sokol, the GL driver, ImGui and Luau are not. A reader will meet `live-bytes` 9 MB beside `resident-bytes` 137 MB. Say "the Rust heap" in the column doc or the profile.
- **Nit:** new overlong lines: the `scripts/world.sh` header ("…counting allocator. The scenarios print…"), STATE's S1 evidence line and its "three cache lines of its 208 bytes" perf line, and the `test-support/src/lib.rs` doc ("on top. The counts are…").
- DESIGN's "some 20 ns" agrees with 24 against 5. "Once a recent window until task 4" agrees with `note_resident`.

## Not checked

- Nothing was compiled or run. The 24/5 ns bench, the frame runs, the play profile and the 1 418 688-byte block are taken from STATE.
- That a `--bundle` build leaves the `heap-counts` `libmork_capi.a` in place. `cargo test … world --no-run` rebuilds capi without the feature after it. I believe cargo does not copy a dependency's staticlib over it, and `test-inputs` on main is the same case, but a bundle client's profile showing non-zero allocations would settle it.
- The branch's `window_main.c` beyond its hunks: that `note_resident` runs after `mork_core_frame_begin`, and the profiling content's bounds on `window_ms` and `frames_kept`.
- That `core/src/net/trust.rs` on the branch still imports `OpenOptions` and `io::Write` for the returned `Draft`, and that no capi caller of `Pool::clear_timings` remains (main still has one at `capi/src/timings.rs:280`).
- `bundle-run.sh` and `budget.sh` treatment of `heap::bench` as a measurement, the generated header, `lint-c.sh`, and the Windows build.
