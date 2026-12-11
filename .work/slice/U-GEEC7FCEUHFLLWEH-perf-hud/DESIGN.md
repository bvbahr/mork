# Design

## Problem
The owner judges a branch by playing it on their own machine, and what they feel there (a stutter, a slow area) reaches
the lead as words. The numbers that would say what happened exist, but only as one summary printed when the client
quits (`client/src/report.c#report_timings`) or when a measured window closes: cumulative since the start, so a
stutter of three frames is a slightly higher max an hour later, and nothing says which frames, which system, or what
the heap did.

Two things are missing, and they are one thing seen twice:
- the figures, live, in the debug text (`client/src/window_main.c#draw_text`), over a recent window;
- the frames behind those figures, written to a file the owner can send back and the lead can read.

What the client times today, and on which clock, is settled (D-NBONQOCRU2UWE2FN, `capi/src/timings.rs#MorkTiming`):
every duration, the client's own included, is handed to histograms in the core. Nothing keeps a duration per frame,
and the shipped client counts no allocation at all: the counting allocator is the tests' (`test-support/src/lib.rs`).

## Approach

### One source: rows of the timings, kept beside their histograms
The core's timings gain a **frame ring**: one row per frame, holding for each timing what it counted in that frame
(its sum and how many durations made it), the frame's start on the run's clock, and the heap's counts. A row is filled
by the same calls that fill the histograms (`Timings::record_clients`, the core's own pump timings) and, for what
is counted off the frame's calls (the worker threads' jobs, and how soon an edit shows, which the replica counts into
its own histogram), by the difference of their histograms' running totals between two frames: a job lands in the row
of the frame it finished in. The client marks the frame boundary with one call a frame, where it records the frame
interval today.

So there is one path a duration takes, and three readers of what it left:

| Reader | Reads | Through |
|---|---|---|
| the quit and window summaries | the histograms, whole run or window | `mork_core_timing_summary` (unchanged) |
| the debug text | the ring's newest rows | a new call that sums up a recent window |
| the profile file | the whole ring, and the same summaries | a new call that writes it |

They cannot disagree about a frame because none of them measures anything: a figure that is wrong is wrong in all
three, and found once.

The ring lives in the core, not in the C client, for the reasons the histograms do (`capi/src/timings.rs`, top): the
core already receives every duration and makes some the client never sees (the pump, the workers' jobs); what a
client's report states must be stated the same way by any client on the C API (D-GFA2WEPZTFD5MWA7, D-3HPAQES75JLJC2T7);
and the player folder's contents are the core's, which is where the file goes. The C client keeps what only it can
know and hands it over: the frame boundary, its GPU's name, how many frames the GPU timer's results trail by, and the
process's resident bytes (`client/src/platform.c`, which reads them on both systems already).

The ring is static (D-PSG42SGCEEZ762OS): its rows are a declared capacity in the client's content, it is part of the
process block the client lends, sized at the footprint and frozen with it. A full ring overwrites its oldest row,
which is what "recent" means; nothing grows.

A measured window that opens clears the ring with the histograms (`mork_core_timings_clear`), so a window's rows and
its summary cover the same frames.

### Windowing: mean and worst over about a second, redrawn a few times a second
A per-frame figure flickers too fast to read, and a percentile over sixty frames is one frame's value under another
name. So a shown figure is the **mean and the worst** per frame over the recent window, which are both true of sixty
frames, and the pair says what a percentile is asked for: the usual cost, and whether a frame stood out. The text is
recomputed at a cadence slower than the frame, so its digits hold still long enough to read; between two recomputes
the same lines are drawn again, not formatted again.

The window's length and the cadence are content (`content/local/client.libsonnet`), with the ring's capacity, how
many profile files are kept and what the text shows at start: values a tester wants different, bounded by the
mechanism in the core's content types.

The fps is the frames in the window over the wall time they spanned, and the frame interval (wall) is shown beside the
main thread's CPU and the GPU's time, not folded into them: the gap between the interval and the work is vsync's wait
and presenting (L-BPTSVAKYFEEHHH7C, L-OZNIB5CZTFPYQMXY), and showing the three apart is what keeps an fps far above
the refresh, or a wait, from being read as work.

The GPU's times are those of timed frames only: the timer drops a result that is late rather than wait for it
(`client/src/gpu.h`), so the text says how many of the window's frames were timed, as the summaries say how many went
untimed. A GPU figure arrives some frames after its frame was drawn: the timer reads a frame's result as its query
comes round again, the depth of its ring later. A row holds what arrived in it, the file names the trail (the ring's
depth, which the client hands over), and the reader shifts the GPU columns by it; the debug text's window is long
against the trail and needs no shift.

No budget is drawn beside a figure and no figure changes colour over one. A budget is judged on the reference machine,
on a measured run, under a stamp (PILLARS.md, One reference machine); a number on the owner's desktop, composited and
at whatever governor (L-HIBYQSNT77ESV437, L-B4FDU6J4UGHQGRBS), set against it would look like a verdict.

### Allocation churn: the Rust heap's counts, and the process's resident bytes
The client's own code allocates nothing in steady play (C mallocs at its start and for a shot, not each frame); what
can churn in play is the third-party
heap behind the core's boundary (tokio and quinn on the net runtime), which D-PSG42SGCEEZ762OS names as the measured
exception, and which nothing measures in a shipped client. So the client's library installs a counting allocator:
allocations, frees, bytes asked for and live bytes, process totals, read into each row as the frame's difference.
The text shows them a frame (mean and worst) with the live bytes, and the resident bytes with their change over the
window, which also catches what the allocator cannot see: C's malloc in the graphics driver and sokol.

The counter is one mechanism, not a second beside the tests': it lives where both the client's library and
test-support can reach it without test-support being linked into a binary, and test-support's allocator counts the
process totals through it, keeping its own thread groups on top. It is installed only in the library the C client
links (a feature the client's build names), because a server test binary links the client's library and installs
test-support's allocator itself, and a process has one. It is a crate of its own, `mork-heap`, depending on nothing:
in the core, test-support would reach it through a dev-dependency cycle (the core's tests install test-support's
allocator), which links two copies of the core and so two sets of totals.

Live bytes are the process's at the frame's end, not a difference, and the resident bytes stay in the rows from one
reading to the next, a row before the first holding none, as do the rows after the timings are cleared until the
next reading. The process's totals are never cleared: clearing the
timings takes them again, so the first row after counts from there.

Attribution by owner of the code and peak bytes stay B-HFQL4VYHNZAJF3MU's; this slice gives the shipped client its
first count, not that rework.

### In the debug text, drawn by C
The debug text is the window's own, drawn by C through `client/src/screen_text.h`, and is not the Luau UI
(D-KLDRXVXUNT5YLWRL's UI is the HUD and the screens). The figures join it there and not in the base UI script: they
time the UI and its script, so they must not be drawn by them; they must show while a script is parked; and a UI
script sees only what the player's client shows a mod, which a profiler is not yet. The call that sums up the window
is on the C API, so putting the figures in the UI's view model later is a field, not a second instrument.

### The toggle
The figures come in two shapes, as the owner chose: compact lines for play, and a table for a closer look. One key
steps the debug text through its levels, as the owner chose (the sheet `drive-calls/2026-12-10-debug-text`): the
state lines with the compact figures, then with the table in their place, then the compact figures alone, then
nothing, and round again; a play run starts at the first. The table stands beside the state lines because a closer
look at a stutter wants what the world was doing beside it. The steps are a cycle in the content
(`debug_text.cycle`), so a player or a mod may choose others. Beside the state lines the table and the visit's log
overflow a 720-line window, so the log gives way while the table shows, as the owner chose; it is in the client's
output still. The state lines keep the in-game time, the
day, its hour and minute and the sky's level from the clock the client holds (`MorkView::sky`, the `time` line
`draw_text` draws already), which the owner reads darkness by: it shows at the play-start level in both layouts, the
compact lines included. Another key writes a profile. The level a run
starts at is content, so a scripted run keeps today's text and the shots compared by it, and the A/B run of criterion 3
is two content sets on one build. Both keys are content values beside the kit slot keys (`controls.kit_slot_keys` in
`content/local/client.libsonnet`, named through `core/src/content/keys.rs`), as the content holds the values; keys.rs
gains names for the function keys. The base content's defaults are F3 to step the text and F9 to write a profile,
and no two controls share a key: the content's controls are checked against each other and against the keys
`window_main.c` holds for the walk and for freeing the pointer, which the core lists (`MorkHeldKey`) and the client
asserts it holds, so the two lists cannot part. A scripted run starts at the state lines alone, today's text.

### Cost
- **Always, shown or not:** a row is filled as its timings are recorded (an add beside each histogram's), and stepped
  once a frame (the workers' totals and the heap's counters read, one row written). No allocation, no lock, no system
  call. This is always on because the capture is retrospective: a stutter the owner just felt must already be in the
  ring when they press the key, whatever the text showed.
- **The allocator:** a few relaxed atomic adds per Rust allocation, some 20 ns an allocation and its free on the
  build host, uncontended (`heap::bench`, one thread). The API thread makes few in steady play, so the cost falls
  mostly on the net runtime's threads.
- **The resident bytes** are read at the text's cadence, not per frame: it is a system call. On Linux the read is a
  descriptor into a stack buffer, so it allocates nothing on the C side. They are read at every level, hidden
  included, so a profile's rows hold them whatever the text showed.
- **Shown:** the window summed up and the lines formatted at the cadence; the lines drawn each frame through Dear
  ImGui with the rest of the text. That lands in the `draw` timing and in the GPU's UI share, where criterion 3
  measures it.
- **The GPU timer** already runs in every windowed run, play included (`window_main.c#init`); the slice adds nothing
  to it.
- **Writing a profile** stalls a frame on the main thread for as long as the file takes. The key's profile is written
  as the frame after the asking one begins, so it holds the asking frame whole and the stall falls in the row after
  the capture, the one under way in the file; that row is marked as the capture's, so the stall is never read as the
  game's: the file says so of the row, and the debug text's figures pass it over. It follows the window it captured,
  so it cannot be in it.
- **Memory:** the ring's rows, stated with the process block's footprint, and bounded by the rows the content keeps
  (`MorkProfiling::frames_kept`, at most `MAX_FRAMES_KEPT`). A row has a cell for every timing from the first task, so
  the core's and the workers' timings (task 2) add no bytes, and the capture's mark adds eight with its padding, 176
  a row; the heap's counts (task 3) add 32, 208 a row. At the base content's 3600 rows the rows are some 630 KB, about
  750 KB with the heap's counts, under a mebibyte of rows; the process block, 0.67 MB before them, grows by that much
  and so passes a mebibyte itself, which the footprint line states.

### The profile file
A profile is a text file of lines, in the shapes the harness already reads, because that is what both ends have: the
client's reports and the stamp are lines (`client/src/report.h`, `tools/harness/src/stamp.rs`), and a file a person
can open says what a stutter was before any tool is run.

- **What made it**, a part and its value per line, as a stamp's parts are: the build (the core's `BUILD_ID`, which is
  the commit and the tree's changes), both content identities, the host, its CPU and thread count, the GPU that drew
  and the frames its figures trail by, when it was taken and by what (the key, or quitting). These name the commit,
  the content and the machine. It is not a stamp: it says nothing of the machine's load, governor or power, which a
  play session cannot answer for, and the reader says so.
- **The summaries**, the `timing` lines the client prints on quit, for the run so far, from the same histograms.
- **The rows**, a line naming the columns and then a line per frame, oldest first, each saying whether a profile was
  written in it. The columns are every timing, named by the core's timing names, so a timing added later is a
  column, not a new format, and a reader refuses a column it does not know as it refuses a misspelt timing today
  (`tools/harness/src/timing.rs#TIMINGS`).

It goes to `profiles/` in the player folder, named by when it was taken; the folder keeps the newest few and the core
removes the oldest as it writes, a bound like every other. The client says the path it wrote in its log and, for a
few seconds, in the debug text, so the owner knows what to send.

A profile is written when the capture key is pressed, and when a run for play quits. A scripted run writes none: the
suite's play step (`scripts/window-play.sh`) is a run for play, so its quit's profile is the one the suite reads.

**Sending it back** is through dert's Drop page, as the owner chose: it takes the file and a note from the browser,
and the lead finds it with `dert drops --latest`. The client manual gives the profiles folder's path to paste, as
the player folder is hidden.

**Reading it** is a harness command over the file: it prints what made it, says it is a play profile and no
measurement, and then the frames that stood out, each with its systems, GPU spans and heap counts beside the window's
usual ones. A line that does not read as its kind fails the read as a broken instrument, as a rung's logs do. The
harness links nothing of the workspace (`tools/harness/Cargo.toml`), so the writer and the reader are two files that
must agree, and the suite's play run says so: it has the real client write a profile and the harness read it.

## What stays out
- **A span timeline** (Tracy, or begin and end events per scope): the owner chose the rows only. The rows answer
  "which frames, which system, how much"; a timeline answers "in what order, nested how", which no stutter has yet
  needed. Tracy's client is C++ and its own allocation and threads inside the measured process, against the lean
  client (D-3HPAQES75JLJC2T7).
- **Budgets and verdicts on the owner's machine**, as above.
- **Allocation by owner, peaks, and the C side's malloc** (B-HFQL4VYHNZAJF3MU).
- **The server's figures.** A profile is the client's; the server prints its counters when it stops. A single-player
  server's tick in the same file waits for a need.
- **The figures in the Luau UI**, and **the walk's keys as content**: they stay in `window_main.c`'s table
  (B-VXMLRC5DXCKQLQL7); only the slice's two keys join the kit slot keys in content.
- **Profiles from measured runs.** A measured run's evidence stays its log and stamp; the rows could serve it later
  through the same call.
- **Uploading from the client.** The client writes a file; a person sends it.

## Alternatives considered
- **The ring in the C client.** It sees the frame, but not the pump's or the workers' timings without new reads of the
  core, and it would write into a folder whose contents are the core's with file calls the client's platform layer
  lacks on one system. Lost to one mechanism beside the histograms.
- **A second recording path for the overlay** (the client keeping its own last-second averages). The shortest to
  write and exactly the duplicate the owner's note rules out.
- **Percentiles in the debug text**, to match the reports. Sixty frames do not hold a p99.
- **JSON rows.** The harness could read them, but the C client's reports and the stamp are lines, a person reads
  lines, and the client has no JSON writer to keep honest.
- **Recording only while shown or after a key.** Cheaper by nanoseconds, and the stutter that made the owner reach
  for the key is gone.
- **Resident bytes alone as churn.** No allocator in the shipped client, but steady play moves the resident set by
  nothing while the net runtime allocates every frame; it would show a flat line over the thing asked about.
- **Writing the file from another thread.** No stall, but a copy of the ring to hand over, for a stall that falls
  outside the captured window.

## Risks & open questions
- The owner answered the sheet `drive-calls/2026-12-10-perf-hud` on 2026-12-10 (the layout, the levels, the keys, the
  timeline, the road back, as above); what churn counts is the lead's, settled as Allocation churn above. The
  owner settled the levels' reading and the log under the table on `drive-calls/2026-12-10-debug-text`.
- A global allocator in the client's library conflicts with a test binary that links it and installs its own. The
  feature is the guard; task 3 proves the workspace's tests and the client both link.
- The worker totals are read while workers record. A duration being recorded may be in the micros and not yet the
  count, never the reverse, so a boundary that waits for the count to grow takes every duration's micros with it or
  before it (`core/src/metrics.rs#Histogram::totals`). A row may therefore hold a job's micros a frame before its
  count; it is one frame's reading, not an invariant, and the reader must not assert that a row's sum divides by its
  count.
- The host's name and CPU model are read by the core on Linux as the harness reads them
  (`tools/harness/src/machine.rs`), a second reading the harness's crate rule forces; where the system does not say,
  the part says unknown.
- Each new call changes the API digest, and the content's new values change the client's content types: client,
  core and content move together, as the header check enforces.
- Criterion 3 is judged on the reference machine against p99s that move by a tenth of a millisecond between rounds
  (L-TREXIWCPV5R5QWPQ), so the A/B is interleaved rounds of one build, figures shown (`figures-shown`) against the state lines alone (`figures-off`), not one run of each.
