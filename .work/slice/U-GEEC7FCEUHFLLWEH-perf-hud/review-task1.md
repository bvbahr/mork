# Review: slice/perf-hud task 1 (U-GEEC7FCEUHFLLWEH)

No Must findings. Six Should, the rest Nits. I read the whole diff, the log, PILLARS.md, AGENTS.md, DESIGN.md and PLAN.md, and main's `timings.rs`, `metrics.rs`, `clock.rs`, `report.c`, `window_main.c` and the `ffi.rs` helpers. Line numbers are for the branch's files, worked out from the diff's hunks, so treat them as approximate and go by the symbol.

## Should

**S1. `capi/src/profile.rs` `Profiles::prune` (~l.128-148): it can delete the profile it just wrote, and the call still returns Ok with its path.**
- Order is by file name alone, and the name comes from `SystemTime::now()`.
- Scenario: the folder holds 8 profiles; the wall clock then steps back (NTP correction, a dual-boot RTC shift, a hand-set date). The new file sorts oldest, `names[..past]` removes it, and the client logs `profile written: <path>` for a file that is gone. Every later F9 does the same until the clock passes the old names.
- This contradicts the content test's stated intent ("the profile just written is kept").
- Fix: never remove the path just written (pass it to `prune`).

**S2. `capi/src/profile.rs` `Profiles::prune` (~l.136-139): any `profile-*.txt` counts as a profile.**
- The comment's claim "a longer name is a later one" holds only for names `path()` made.
- Scenario: the player keeps `profile-1796923966-299 (copy).txt` or `profile-the-cave-stutter.txt`. It is longer, so it sorts newest forever and holds a kept slot. With `profiles_kept: 1` (which the bounds allow) every new profile is deleted on write, as in S1.
- A shorter hand-made name (`profile-a.txt`) is silently deleted instead.
- Fix: accept only `profile-<digits>-<3 digits>.txt` and leave everything else alone.

**S3. `capi/src/profile.rs` `Profiles::write` (~l.117-124): a failed write leaves a truncated file under a real profile name.**
- It uses `create_new` then `write_all` straight into the final name.
- Scenario: the disk fills mid-write. The call returns `ProfileUnwritten`, but `profile-….txt` stays with a header and some rows. It counts toward `profiles_kept`, and the owner can send it; task 5's reader sees a file cut at a line boundary as a short but valid profile.
- The repo's own way is a partial file renamed in and removed on failure (`core/src/content/cache.rs` l.202-209, `core/src/net/trust.rs`). This is a second way of doing one thing.

**S4. `client/src/window_main.c` `frame` (~l.867-870) against DESIGN "Cost" and PLAN task 2: the capture's stall lands in the capturing frame's own row, not "the row after".**
- The profile is written after `cpu_scope_end(Frame)` of frame N. The stall is therefore inside the interval `start_N..start_N+1`, which the next frame records before `mork_core_frame_begin`, so it goes into row N.
- Row N+1 holds nothing of it.
- Scenario: task 2 "marks the row after a capture" as designed and marks the wrong row. Row N's `frame-interval` then reads as a game stutter in the next profile and in the HUD's worst interval for a second after every F9.
- Either the design should say "the capturing frame's row", or the write should move to the top of the next frame, after `frame_begin`.

**S5. `capi/src/timings.rs` `write_summaries` (~l.514-524) against `client/src/report.c#report_timings`: the timing line is formatted in two places with no test that they agree.**
- STATE defers this to a backlog item.
- PILLARS says "where two files must agree, a test says so", and AGENTS.md says to do the proper thing now.
- Scenario: someone adds a field to the C `printf`. The harness reader is updated for logs, and task 5's profile reader then refuses or misreads profiles.
- The cheap fix inside this task is a test in the style of stamp.rs's `gpu.c` test.

**S6. `client/src/window_main.c` `draw_frame_figures` (~l.251-268): three full window scans every frame, and the cost grows with frame rate.**
- Each `recent()` walks every row in the window, and a row is 168 bytes.
- Scenario: uncapped software render at about 1000 fps with `window_ms: 1000` reads 3 × 1000 rows, about 500 KB, per frame. A content set at the bounds (`window_ms: 60000`, `frames_kept: 65536`) is worse.
- That cost lands in `draw`, the timing the HUD reports.
- STATE acknowledges "recomputed every frame until task 4". The cost itself is not recorded, though, and task 1's perf data point (frame mean 42 ms, software render) cannot see it.
- Record it as a perf gap, or have one call return the three timings in one walk.

## Nit

- **N1. `capi/src/ffi.rs` `mork_core_write_profile` (~l.1500-1506): a GPU name that is not UTF-8 refuses the whole profile.** `gpu_describe` truncates with `snprintf` at 512 bytes, which can cut a multi-byte character, and a driver may return Latin-1. The player then sees "no profile was written (result BadArgument)" with an empty `why`. A lossy conversion would lose nothing that matters. Separately, a `\n` in the GPU string would forge profile lines, so replace control characters.
- **N2. Same function: the text is built before the path's capacity is checked.** `api.profile()` formats every row, some hundreds of kilobytes, and the result is discarded on `BadArgument`. Check the path first.
- **N3. `capi/src/timings.rs` `FrameRow::add`: the row's cell saturates at `u32::MAX` µs (about 71 minutes), while the histogram caps at 2^40 µs.** A frame interval across a suspend longer than that makes the rows and the summary disagree, against the "cannot disagree" claim in the module's top comment. The doc on `metrics::micros` ("the two agree to the microsecond") overstates it.
- **N4. `capi/src/timings.rs` `write_rows`: the last row is the frame under way, and nothing in the file says so.** On F9 it has its CPU but `0/0` interval. On quit it is the last finished frame. Task 5's reader has to infer this.
- **N5. `capi/src/timings.rs` `write_rows`: three near-identical tokens.** The header line starts `frames:`, each row starts `frame `, and the first column is the timing `frame`. A prefix match on "frame" confuses them, and the c_api test already depends on the exact trailing space or colon.
- **N6. `client/src/window_main.c` `event` (~l.673): F9's key-down is swallowed but its key-up still reaches the UI and the walk.** It is harmless today. Also, `profile_asked` set while the core has not started is never consumed.
- **N7. `client/src/window_main.c` `cleanup` (~l.892): a quit profile is written even when `core_failed`.** That is probably wanted, but the comment does not say so.
- **N8. `FrameRing::begin` and `Timings::begin_frame`: the row's start is the core's clock at the call, while the interval is the client's `now_ns()` taken earlier.** In between sit `measure_frame_begin` and the interval record. The fps from `span_us` and 1/mean-interval can differ slightly. Passing `start` in would make them one reading.
- **N9. DESIGN/PLAN drift:**
  - DESIGN says "a scripted run writes one only when its command line asks", and no task in PLAN carries that option.
  - DESIGN "Risks" still says "the first task proves the workspace's tests and the client both link" about the allocator, which is task 3.
  - PLAN task 1 says "a play run on the demo", and the evidence is `window-play.sh` on software render.
- **N10. `core/src/content/client.rs` `MAX_FRAMES_KEPT` comment: "and the rows outgrow the block" is unclear.** The block is sized from the rows. Say what the bound actually protects, which is about 11 MB of rows.

## Checked, no findings

- **Ring indexing and wrap:** `begin`, `add`, `kept`, `recent`, the empty ring and a one-row ring are sound. The frame under way is excluded from the window.
- **Window maths and units:** ms to µs, `span_us`, fps, mean over counted frames and `ms_of` are right.
- **Interval placement:** the interval lands in the row of the frame it starts, as the doc on `mork_core_frame_begin` says.
- **Clearing:** `timings_clear` followed by `frame_begin` on a window's opening frame works.
- **Races:** every writer and reader goes through `enter`, which admits only the owning thread, so the non-atomic load-and-store add is sound.
- **Block layout:** `ROWS_AT`, the alignment assertion, the footprint, zeroing before the slice is made, and `init_in_place` overwriting the zeroed reference are correct.
- **FFI contract:** null, length and capacity handling is right; `path` is written only on Ok; `why` is written on every return; a dead or foreign handle is refused; nothing is written to disk on `BadArgument`.
- **Allocation in steady play:** `frame_begin`, `record` and `recent` allocate nothing. Only the profile write allocates.
- **File growth:** bounded by `frames_kept` and `profiles_kept` (subject to S1-S3).
- **Folder:** `<player_dir>/profiles`.
- **Windows:** nothing breaks. `machine.rs` gives "unknown" there, which the Harvest notes; the file names are legal.
- **Content:** the bounds are validated both at load and in `MorkConfig::validate`. Every `MorkConfig` constructor in the tree sets `profiling`.
- **`gpu.c` and the stamp test:** the refactor and the reworked test agree.

## Not checked

- Nothing was built or run. I took the green check, suite and CI from STATE.
- The cornerstone decision records D-PSG42SGCEEZ762OS and D-EXHBTKQYWWCHTYMC were not opened; I relied on DESIGN's and AGENTS.md's account of them.
- Not opened: `kit_keys.h` and `keys.rs` (the "no kit slot can be given F9" claim), `options.c` (`options_for_play`), `scripts/window-play.sh`, the generated header and `scripts/header.sh`, and the C banned-function list against the new `snprintf`.
- Whether other content sets or fixtures carry `profiling`; I checked only the base libsonnet and the test JSON in the diff.
- The dert shot and the evidence's numbers.
