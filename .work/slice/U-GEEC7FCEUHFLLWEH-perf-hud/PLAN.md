# Plan

Each step is a task, done in order on this branch; DESIGN.md says why. The owner answered the sheet on 2026-12-10:
task 4 applies the layout, levels and keys, task 5 the road back. What churn counts is settled (DESIGN.md, Allocation
churn).

## Steps

- [x] **1. Tracer: one figure from the ring to the screen and to a file.**
  - Changes: the frame ring beside the histograms (`capi/src/timings.rs`), filled by the calls that fill them, its
    capacity a value of the client's content (`core/src/content/`, `content/local/client.libsonnet`) and its rows part
    of the process block's footprint; the C API's three calls (the frame's boundary, the recent window summed up, the
    profile written) in `capi/src/ffi.rs`; the client marks the boundary where it records the frame interval, draws
    one line in `draw_text` (fps, frame interval, main-thread CPU and GPU, mean and worst), and writes a profile on a
    fixed key and when a run for play quits, saying the path in its log. The file holds what made it, the summaries
    and the rows, for the client's own timings only.
  - Shown by: unit tests of the ring (a row per frame, the oldest overwritten, cleared with the timings, a window's
    mean and worst) and of the content bounds; `capi/tests/c_api.rs` drives the three calls; a play run
    (`scripts/window-play.sh`, software render) shows the line and leaves a file whose rows' frame CPU sum to the
    summary's total within the rows kept.
  - Perf: the frame run's `frame` and `draw` timings with this build, beside main's, as a data point on the build
    host; the block's footprint line before and after.

- [x] **2. Every timing in a row: the core's own and the workers'.**
  - Changes: the pump's and the actors' pump's durations fill the row as they are recorded; the workers' job timings
    (worker, mesh, column, light, and the two latencies, the worker's and the edit shown's) enter it as the difference
    of their running totals between frames (`core/src/metrics.rs`, `core/src/workers.rs`), read without summing a
    histogram's buckets; the file names how many frames the GPU's figures trail by (`client/src/gpu.h`, the timer's
    ring) and marks the row after a capture, the frame the key's profile is written in as it begins, which the recent
    figures pass over.
  - Shown by: a core test that jobs finished between two boundaries land in that row and no other; a test that a
    measured window's open leaves no row from before it; the profile of a play run has a column for every timing
    that counted.
  - Perf: the boundary call's own cost, timed in a bench beside `mesh_job::bench`'s kind (L-VVX6UCWSC4IZLENN,
    `frame_boundary::bench`), since it is too small for a frame run to see.

- [x] **3. The heap's counts.**
  - Changes: the counting allocator's process totals in a place the client's library and `test-support` both reach,
    `test-support/src/lib.rs` counting its totals through it; the client's library installs it under a feature
    `scripts/build.sh` names; each row takes the frame's allocations, frees and bytes, the live bytes, and the
    resident bytes the client hands over at the text's cadence (`client/src/platform.c#resident_bytes`).
  - Shown by: the workspace's tests and both clients link (the server's tests link the client's library with their
    own allocator); the existing allocation tests pass unchanged in what they assert; a test that a counted
    allocation shows in the next row; a play profile's heap columns are not all zero while joining and settle in
    steady play.
  - Perf: the allocator's cost per allocation in a bench; the frame run's worker and pump timings against task 2's,
    as a data point.

- [x] **4. The figures' layout, levels and keys, as the owner picked them.**
  - Changes: the recent window's compact lines for play and its table for a closer look in `draw_text` through
    `client/src/screen_text.h`, formatted at the cadence and drawn each frame; the levels the key steps through as
    a content cycle, the owner's four (state lines and compact figures, state lines and table, compact figures
    alone, nothing; DESIGN.md, The toggle), the visit's log giving way to the table, a play run starting with the state lines and the compact figures and a
    scripted run keeping today's text, the state lines keeping today's in-game time line (day, hour and minute, sky
    level) at the play-start level in both layouts, the compact one included; the level key (F3) and the capture
    key (F9) as content beside `controls.kit_slot_keys`, F9 leaving `window_main.c`, with names for the function
    keys in `core/src/content/keys.rs` and the walk's keys refused to them; the window's cadence and the start level
    as content, with content sets for the figures shown and off (`figures-shown`, `figures-off`); the path of a written profile shown in the text
    for a while; the client manual's keys.
  - Shown by: shots of each level over a held view, on the dert sheet `drive-calls/2026-12-10-debug-text`, which the
    owner answered (criterion 4); a unit test of the lines' text from a made-up window
    (`client/src/display_line_test.c`'s kind) and of the cadence; scripted runs' existing shots unmoved at their
    content's level.
  - Perf: criterion 3. The standing frame run through `mise run deploy` on the reference machine, interleaved rounds
    of one build with the figures shown and off; `frame`, `draw`, `ui`, `gpu` p99 beside their spread between rounds.

- [x] **5. The harness reads a profile.** Merged at f88dbc00; the owner's play profile read on 2026-12-11.
  - Changes: a `profile` command in `tools/harness` that reads the file's parts, summaries and rows, shifts the GPU
    columns by the trail, and prints what made it, that it is a play profile and no measurement, and the frames that
    stood out with their systems and heap counts; `scripts/window-play.sh` has its play run's quit profile read by
    it; the client manual says how a profile is sent back: dert's Drop page with a note, and the profiles folder's
    path to paste.
  - Shown by: the harness's tests over a made-up profile (a broken line fails the read; an unknown column is
    refused; the frames that stand out are found); the suite's play step, which fails when the client's file and the
    harness's reader disagree; a profile from the owner's play, read by the lead.
  - Perf: none of the game's; the suite's time for the play step before and after, against its budget (`mise.toml`).

- [x] **6. Close out.** Check, the suite (`mise run test`) and CI (`gh workflow run ci.yml --ref slice/perf-hud`)
  green; the Harvest's `perf:` line; the decisions and learnings the Harvest names, reported to the lead.

## Children
None planned: the tasks are steps of this branch, each a commit or a few. Task 3 becomes a child task of its own if
moving the counter out of test-support grows past its rows here.

## Verification
- Criterion 1 (the figures, from the same instruments): tasks 1 to 4; the test that a profile's rows sum to the
  summary's totals is the proof that the text, the file and the report read one source.
- Criterion 2 (a key and quitting write a profile the harness reads): tasks 1 and 5; the suite's play step.
- Criterion 3 (the frame run does not move): task 4's interleaved rounds on the reference machine.
- Criterion 4 (the owner approves the layout): task 4's shots on a sheet, of the layout the owner chose on
  `drive-calls/2026-12-10-perf-hud`.
- Criterion 5 (check, suite, CI): task 6.
