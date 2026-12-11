---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - in play, the debug text shows fps, frame time, per-system CPU time, GPU time by pass and allocation churn, each over a recent window, from the same instruments the measured runs report
  - a key (and quitting) writes a profile file of the recent frames, naming commit, content and machine, to the player folder; the harness reads it
  - the standing frame run's figures do not move beyond run-to-run spread with the figures shown, but for the draw cost the owner accepted provided the figures are inactive when hidden (drive-calls/2026-12-10-night-floor, debug-text-cost)
  - the owner approves the layout from shots on a dert sheet
  - check, suite and CI green
---

# slice/perf-hud

## Purpose
What the owner feels while playing a branch on their own machine becomes numbers: the client's timings and heap
counts shown live in the debug text, and the recent frames behind them written to a file the owner sends back.

## Scope
In: a ring of per-frame rows beside the core's timing histograms; the debug text's figures over a recent window; the
Rust heap's counts in the shipped client; a profile file in the player folder, on a key and on quitting a play run;
the harness command that reads it.
Out: a span timeline, budgets or verdicts on the owner's machine, allocation by code owner (B-HFQL4VYHNZAJF3MU), the
server's figures, the figures in the Luau UI, keys as content, profiles from measured runs (DESIGN.md, What stays out).

## Context & constraints
- Every duration the client times already reaches histograms in the core, each on its named clock
  (D-NBONQOCRU2UWE2FN, `capi/src/timings.rs`); the figures and the file read those, and measure nothing again.
- The ring is a declared capacity in the block the client lends (D-PSG42SGCEEZ762OS).
- The debug text is C's own (`client/src/screen_text.h`), not the Luau UI (D-KLDRXVXUNT5YLWRL).
- A figure on the owner's machine is a data point, never a judgement against a budget (PILLARS.md, One reference
  machine; D-CBCY4M2MH23FPM7A).
- The owner's calls are on the sheet `drive-calls/2026-12-10-perf-hud` on the shelf.

### Origin
Promoted from backlog: B-24TW37W3BWZJVPCI Performance figures in the client's debug text: fps, frame time, per-system time, memory churn

### Why
The owner tests branches by playing them, and a stutter felt there reaches the lead as words: the numbers exist only
as one summary printed on quit, cumulative since the start, which says neither which frames nor which system.

### Notes
The owner asked on 2026-12-10, while planning to play branches on their own machine: the debug text (client/src/window_main.c#draw_text) should show performance figures live: fps, frame time, how long each system takes, and memory churn. Today the text shows only the visit's state (connection, ticks, chunks, terrain runs, actors, link); the numbers exist only in measured runs' reports.

The instruments are already there to read from rather than duplicate: client/src/measure.c (frame CPU and GPU times, main-thread systems in thread CPU, per D-NBONQOCRU2UWE2FN) and the counting allocator (allocation counts per frame; B-HFQL4VYHNZAJF3MU is allocation by code owner). One source for the report and the overlay, so they cannot disagree.

Open for design: a smoothed or windowed figure (mean and worst over the last second) rather than a flickering per-frame one; the GPU timer's cost and its vsync caveats (L-BPTSVAKYFEEHHH7C, L-OZNIB5CZTFPYQMXY) when it runs in play; whether the figures are always on or toggled by a key; layout is the owner's taste (shots on a sheet).
- notes The owner added on 2026-12-10: a way to collect profiles while testing in play. A key (or the client's quit) writes what the overlay reads, per frame over a recent window (frame, GPU and per-system times, allocations), with the commit, content and machine named, to a file in the player folder that the owner can send back (dert drop or files.lan) and the lead can read with the harness's tools, so a stutter seen in play becomes a profile to study. Same instruments and one source as the overlay; the file's shape is the reports' where it can be. A deeper capture (a Tracy-like timeline) is a design option to weigh, not assumed.
- notes The client already prints a timing summary on quit (per-system thread CPU, GPU timer by pass, frame interval, p50 to max; seen in the owner's play run of task/hand, 2026-12-10). The capture can start from that: the same summary, plus the per-frame window, written to the player folder.


## Next
Close: the harvest's pi review, then dev-proc close.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Task 1, the ring: `capi/src/timings.rs`'s tests (a row a frame, the oldest taken over, the rows counting what the
  histograms count, cleared with them, a recent window's whole frames, mean and worst); the content's bounds in
  `core/src/content/client.rs#profiling_keeps_a_frame_besides_the_one_under_way_a_window_and_a_profile_within_bounds`.
- Task 1, the calls: `capi/tests/c_api.rs` drives `mork_core_frame_begin`, `mork_core_recent_frames` and
  `mork_core_write_profile` (bad arguments write nothing; a profile in the player's folder whose rows sum to the
  summary); the block grows by the rows kept.
- Task 1, a play run (`scripts/window-play.sh`, base set, software render): the quit wrote
  `profiles/profile-1796923966-299.txt` in the player's folder and logged its path; the scenario run wrote none. Its
  245 rows' frame CPU sum to 724140 us over 245 counted, the summary's `mean 2955 us, 245 counted`.
- Task 1, the line on screen: [the debug text's frames line](http://10.11.1.21:8765/_/s/c3irrgul7q), software render.
- Task 1, check and suite green at 035fdfce (740 tests); CI run 48609678318 green on linux and windows at eba15fae.
  Run 48607515243 at 035fdfce failed on linux on the known flake B-NX7QXJ3SLDLTOPVP and
  `eight_players_opening_their_view_distances_at_once_keep_the_tick_rate` (the sim waited for loads), both server
  timing on the runner; both passed locally and on the rerun.
- Task 2, the rows: `capi/src/timings.rs`'s tests (jobs finished between two boundaries land in that row and no
  other; a measured window that opens leaves no row and no job from before it; the rows count what every recorded
  timing's histogram counts, the pumps, the jobs and the edits shown included; the frame a profile is written in is
  marked and passed over by the recent figures); `core/src/metrics.rs`'s running totals; `capi/tests/c_api.rs`'s
  profile has a column for every timing, its trail, and its last row marked.
- Task 2, a play run (`scripts/window-play.sh`, base set, software render): the quit's profile names `gpu-trail 4`,
  has 247 rows and a column for all 20 timings, and each column that counted sums to its summary's count (pump 247,
  worker-job and worker-latency 300, mesh-job 125, column-job 49, light-job 1, frame 247, gpu 242), as no job
  finished after the last boundary: a quit's row under way holds none of those, which its summaries do; its row
  under way alone is marked the capture's.
- Task 2's review fixed: a worker's job recorded across a boundary enters the rows whole
  (`the_rows_count_every_job_a_worker_finishes_while_the_frames_begin`, two threads, 20000 boundaries; the old
  boundary failed it in one run of three, the fixed one in none of eight; and on every run
  `a_duration_is_taken_once_its_count_is_and_its_micros_wait_for_it`); every timing reaches the rows one way
  (`every_timing_reaches_the_rows_one_way`); the capture's frame and its time are out of the recent window's frames
  and span.
- Task 3, the heap: `heap/src/lib.rs`'s test (an allocation and its free counted in the process);
  `capi/src/timings.rs`'s tests (an allocation shows in its frame's row and its free in the frame it is freed in; the
  resident bytes stay in the rows until the next reading); `capi/tests/c_api.rs`'s profile has the five heap columns
  and the resident bytes handed over; test-support's allocation tests pass unchanged, counting through `mork-heap`.
- Task 3, a play run (`scripts/window-play.sh`, base set, software render, `profile-1796930590-763.txt`): joining,
  rows of 260, 167 and 237 allocations (3107181 and 3080612 bytes) and live bytes rising from 8.93 MB to 11.99 MB; in
  steady play 0 to 4 allocations a frame, under 420 bytes, live bytes settled at 8.95 MB; resident bytes 137 MB, then
  170 MB from the second reading. The process block is 1418688 bytes with 3600 rows kept.
- Task 3, the shipped library counts: the suite's play run (`scripts/window-play.sh`) fails unless the quit's profile
  has a whole row that counted an allocation, so a build without `heap-counts` fails it.
- Task 4, the lines: `client/src/figures_test.c` formats the compact lines and the table from a made-up window (the
  fps, the four worst systems, the heap and resident figures in every unit, falling ones included, an empty window's
  one line), steps both readings' cycles, says which blocks each level shows, and fails if the figures are made
  every frame or never (`figures_due`); `core/src/content/keys.rs` names F1 to F12, refuses F0, F01 and F13, and
  lists the walk's keys once; `core/src/content/client.rs` refuses two controls on one key, a control on a key the
  walk or the pointer holds, a cycle that repeats a level or lacks play's start, and a cadence beyond the window or a profile's
  showing out of bounds; `capi/src/timings.rs` counts a window's durations and sums its heap;
  `capi/tests/c_api.rs` drives `mork_core_recent_heap`.
- Task 4, the levels on screen (software render, one held view on the short view distance, a scripted visit per
  level): the shots on the sheet `drive-calls/2026-12-10-debug-text` on the shelf
  (http://10.11.1.21:8765/_/s/dyhzgfdq44); the time line shows with the
  compact lines and with the table, and the visit's log gives way to the table.
- Criterion 3, the frame run on the reference machine (build e8d3a4e593, eight rounds ABBA, 2026-12-10
  21:43 to 21:55 UTC, each valid: other processes at most 1.5 % of the CPU during a run), p99's lower bound and the
  mean, figures shown (`figures-shown`, rounds 1, 4, 5, 8) against the state lines alone (`figures-off`, 2, 3, 6,
  7):
  - `frame` p99 3392 to 3680 us against 3200 to 4352, mean 1598 to 1698 against 1593 to 1657: within the spread.
  - `gpu` p99 6528 to 7296 us against 6528 to 7424: within the spread.
  - `ui` p99 59 to 78 us against 64 to 71: within the spread.
  - `draw` p99 432 to 480 us against 400 to 424, mean 174 to 188 against 165 to 175: beyond the spread, by some
    45 us at p99 and 13 us in the mean, the figures' two lines drawn through Dear ImGui each frame, as DESIGN.md's
    Cost has it. The last round's shot shows the compact lines over the run.
- Criterion 3, the owner's condition (the figures inactive when hidden), checked in `client/src/window_main.c`: at a
  level that shows no figures, hidden included, the window's walk and the lines' formatting are skipped
  (`debug_text_step`) and the lines are not drawn (`draw_text`). What runs regardless is the
  profile's one source, not the text's: the frame's row and the heap's counts at the boundary
  (`mork_core_frame_begin`), and the resident bytes read at the text's cadence, not each frame (`debug_text_step`), so a
  profile's rows hold them whatever the text showed (DESIGN.md, Cost). No change was needed.
- Task 5, the reader: `tools/harness/src/profile.rs`'s tests over a made-up profile: what made it and the frames read,
  the GPU's times moved back by the trail and none for the trail's last frames; a broken line fails the read (the
  first line, a part missing, twice or unknown, the trail, a summary, a row cut short, a cell, a row's kind, capture
  word, order, a row after the one under way, no columns line); an unknown column, one twice and one missing are
  refused; rows counting more than their summary disagree; the frames that stand out are found (an interval, a GPU
  time moved back), the capture's passed over, and past ten the worst shown in order. The heap's columns are checked
  against the writer's list (`capi/src/timings.rs`).
- Task 5's review fixed (review-task5.md), in the same tests over a made-up profile written for each cause, its last row
  `under-way` and marked the capture's as the writer marks it: a quit's last frame is read as the game's, its CPU and
  the GPU's times arrived in it counted and eligible to stand out; a key's is passed over as the stall and no GPU time
  arrived in it, so the frames whose times would have are said not arrived; a GPU result arrived as none is said
  untimed. The parts are read in their order before the summaries, and a cause other than key or quit fails the read.
  The timing line, `TIMINGS` and the broken-line message are one module both readers use
  (`tools/harness/src/timing.rs`), and a timing the code names that `TIMINGS` does not hold panics
  (`a_name_the_code_holds_that_is_no_timing_fails_loudly`). Read on the suite's quit profile (build 5a3ac8eede): 198
  frames, none passed over, the join's first frame the one that stood out, said untimed on the GPU (the session's
  first frame never is timed). The verify's fixes (review-task5-verify.md): a quit whose last row counted no `frame`, a failure's,
  reads it as cut short, no GPU time arrived in it (`a_failed_quits_last_frame_is_cut_short_and_no_gpu_time_arrived_in_it`).
- Task 5's review fixes, check (22 s of 60) and the suite (86 s of 120) green at this commit's tree; the play step 4 s,
  as before; `window ui` 25 s against 15 s the run before, the host's load at 17 from other worktrees' builds.
- Task 5, the play step: `scripts/window-play.sh` has the harness read the quit's profile into
  `window-play-profile.txt` and fails unless it reads and its whole frames counted an allocation, so the client's
  file and the harness's reader must agree. Read on a task 4 play profile (build b69f9deb03, software render): 243
  frames over 2144.5 ms, 2 that stood out (the join's first frame, `frame` and `draw` 2.3x with 260 allocations; one
  at 1287.7 ms, `frame-interval` and `gpu` 2.0x).
- Task 5, check (32 s of 60) and the suite (74 s of 120) green at this commit's tree; the suite's play step read its
  quit's profile (build 5a3ac8eede, 198 frames, the join's first frame the one that stood out).
- Tasks 2 to 5, CI green on main: run 48660909159 at 994d4231, holding tasks 1 to 4 (merged at 2478c256), and run
  48666946357 at 8efc4998, holding task 5 (merged at f88dbc00).
- Task 5, the owner's play (drive-calls/2026-12-11-play-profile, sent through dert's Drop page, no note): `harness profile` reads profile-1796996589-247.txt (build b9ee4e4536, an i7-1185G7 with Iris Xe, quit's profile) whole: 2613 frames over 43.5 s, frame-interval median 16.6 ms (p99 22.0, max 44.5), frame CPU median 1.7 ms, GPU median 4.0 ms (gpu-terrain 3.0); heap usual 2 allocations and 349 bytes a frame, live 8.93 to 8.96 MB, resident 113 to 247 MB. 103 frames stood out: nearly all GPU-terrain spikes of 18 to 41 ms that the frame interval absorbed (16.5 ms), and one 34 ms CPU frame early (frame 75, visit 28.4 ms, at 1.2 s). Readout kept as read.txt in the build host's build folder, U-GEEC7FCEUHFLLWEH-owner-profile.
- Criterion 4, the owner's word on the layout: the perf-hud sheet's mockups chose both layouts (2026-12-10 17:47
  UTC); the debug-text sheet then showed shots of the built levels, and the owner chose its four steps
  (`four-table-beside-state`) and the log giving way (`log-gives-way`) from them, without comment (2026-12-10 21:41
  UTC). The lines' formatting (`client/src/figures.c`) is unchanged since those shots (e1655916); e8d3a4e5 set the
  cycle to the chosen four.
- Criterion 5, CI on main green holding the whole slice: run 48800681985 at 00d9ffc7.
- Task 6, check (41 s of 60) and the suite (100 s of 151, unmeasured) green at 8892f7df's clean tree; branch CI is the lead's before the merge.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision (D-IQJ6MADYRW2U22CP, structural): the per-frame rows live in the core beside the histograms, and the debug text, the profile and the reports read that one source (DESIGN.md, One source)
- [x] decision (D-57S2MQ6CN7OCSSDO): a play profile names its build, content and machine but is no stamp and is never judged against a budget
- [x] backlog: a note on B-HFQL4VYHNZAJF3MU that the shipped client's counter and test-support's totals are one mechanism since this slice (done by fix/review-34: B-HFQL names the one counting mechanism, `mork-heap`)
- [x] perf (closing commit): (to be stated at close) the row's and the allocator's cost, and criterion 3's rounds
- [x] perf (closing commit): criterion 3 on the reference machine, eight rounds ABBA at e8d3a4e593: the figures shown cost `draw` some 13 us mean and
  45 us p99 (432 to 480 against 400 to 424), beyond the rounds' spread; `frame`, `gpu` and `ui` within it
- [x] perf (closing commit): task 1, a data point on the build host, software render, one run each: the frame run's `frame` mean 42350
  us (p99 58368..58879) and `draw` mean 41469 us beside main a98ece9c's 47402 us (p99 70656..71679) and 46367 us;
  the process block 669568 bytes on main, 1274368 with 3600 rows kept
- [x] perf (closing commit): the frames line walks the recent window once a frame for its three timings (`mork_core_recent_frames`
  takes an array), reading of each row in the window its start, the capture's mark beside it, and the three timings'
  cells, some three cache lines of its 208 bytes, the heap's counts last and not read: at 60 fps and the base set's
  1000 ms some 11 KB a frame, at 1000 fps some 190 KB, and at the bounds (65536 rows) some 12 MB, all of it in
  `draw`; since task 4 it is read at the text's cadence (base set 250 ms), with the heap's counts beside it, and not
  at all when the level shows no figures
- [x] perf (closing commit): task 2, the frame's boundary (`frame_boundary::bench`, release, build host, one run): 61 ns p50, 77 ns
  p99 a boundary on the thread's CPU, six histograms' totals read and differenced and a row begun; the row grows to
  176 bytes with the capture's mark, the process block to 1303424 bytes with 3600 rows kept
- [x] decision (D-I5GSIHYGAOW5AU7W): a timing counted off the frame's calls (the workers' jobs, the edit shown) enters the rows as its
  histogram's running totals' growth between boundaries, so a job lands in the frame it finished in; a histogram
  keeps its count beside its buckets for it
- [x] decision (D-5QPEDHF3UKEQ3AYX): the frame a profile is written in is marked in its row, and the debug text's figures pass it over,
  its time included, so the frame rate is the game's
- [x] decision (in D-I5GSIHYGAOW5AU7W): a histogram's count is its last write, released, and its running totals read the count first, so a
  boundary that waits for the count to grow takes every duration's micros with it or before it (review task 2, S1;
  `core/src/metrics.rs#totals`)
- [x] decision (D-NCJSPMDO3C5R73WT): the profile's GPU trail is the GPU timer's ring depth (`GPU_TIMER_RING`), which the client hands to
  `mork_core_write_profile`: a frame's times are read as its query comes round, that many frames later
- [x] decision (D-XVWXYN6GFWMFU3RM): the client's content holds the profiling group, the rows kept, the recent window's length and the
  profiles a player's folder keeps, so no figure of the ring or the folder is a literal
- [x] backlog (B-AXYGBFVQIU2HCM7K): a row's cell holds some 71 minutes (u32 microseconds) where the histogram keeps 2^40 us, so a frame
  across a suspend reads less in its row than in the summary; widening the cells costs 80 bytes a row, half again,
  for a frame no stutter is, so the rows stay u32 until a reader needs it (review task 1, N3)
- [x] perf (closing commit): task 3, the counting allocator (`heap::bench`, release, build host, one run, one thread so uncontended):
  an allocation of 64 bytes and its free 24 ns p50 counted against 5 ns the system's alone; the frame's boundary
  with the heap's counts taken (`frame_boundary::bench`, re-taken) 61 ns p50, 79 ns p99; the resident bytes' read
  on Linux, a descriptor into a stack buffer, some 2.0 us p50 on the thread's CPU (2.4 us p99) against 2.4 us
  through stdio, once at the text's cadence (base set 250 ms) in the `frame` timing; the row grows to 208 bytes, the process block to
  1418688 bytes with 3600 rows kept; the frame run (software render, one run each, the same build with and without
  `heap-counts`): `pump` mean 275 us against 285, `mesh-job` mean 340 us against 345, `frame` mean 53405 us against
  54342, within run-to-run spread
- [x] decision (D-VAAD24RDEIIVB3Y6, structural): the process's heap totals are one leaf crate, `mork-heap`, which the client's library installs under
  `heap-counts` (named by `scripts/build.sh`) and test-support counts through; not in the core, where test-support's
  dev-dependency cycle would link two sets of totals
- [x] decision (D-3VDU7EYUH6OTQACC): a row's live bytes are the process's at the frame's end, and its resident bytes the last reading,
  carried until the next
- [x] decision (D-PIAEOLWOK77F3LCH): a profile is a plain write that never replaces a file (`File::create_new`), not synced: it is
  written in a frame, and a data point needs no player's keys' durability (verify of task 1's review, nits)
- [x] decision (D-N7PZZQLOWDUEVKMN, overarching review 35, finding 12): a profile capture, asked for by the player (the profile key), formats its rows and prunes old profiles on mork's own Rust heap, in the frame it is written in; that heap is transient, freed before mork_core_write_profile returns, and the row it falls in is marked (capture); the always-on path (the frame's row, the boundary, the recent figures) allocates nothing. It is a transient exception beside a load's (D-VJ4AJBXXRDPTBKNA) under D-PSG42SGCEEZ762OS.
- [x] backlog: task 5's reader takes a quit profile's last row, `under-way`, as the last frame with its CPU but no
  interval and none of the jobs after its boundary, not as an empty row (done in task 5, `profile.rs#Cause`: a
  quit's last row is shown as the game's frame, its capture mark set aside; a key's stays the stall)
- [x] decision (D-LW2OXSGM5EGUZVDO): the reader reads the frame under way by the profile's cause: a quit's profile is written after its
  last frame, so that frame is the game's though the writer marks it the capture's, and cut short, holding none of
  the GPU's times, when it counted no `frame`, the quit a failure's; a key's is written as the frame begins, so its
  row is the capture's stall and holds none of the GPU's times (`profile.rs#Cause`)
- [x] backlog (B-L6DFM4FIGSZDCETQ): the profile's host and cpu-model are unknown on Windows (`core/src/machine.rs` reads /proc)
- [x] decision (D-A3HBOSADRIICXLOX): the debug text's levels are a cycle in the client content, the base content's the owner's four
  (`drive-calls/2026-12-10-debug-text`): the state lines with the compact figures, with the table, the compact
  figures alone, nothing; play starts at the first, a scripted run at the state lines alone
- [x] decision (in D-A3HBOSADRIICXLOX): the visit's log gives way while the table shows beside the state lines, so the text fits a 720-line
  window (the owner, the same sheet)
- [x] decision (D-UHPSJ722ZYLIDYK3's consequences, updated): no two controls share a key: the kit slot keys, the debug text's key and the profile's are checked
  together when the content loads, and against the keys the client holds for the walk and for freeing the pointer
  (Escape), which the core lists (`MorkHeldKey`) and the client asserts are its own; they move into content with
  B-VXMLRC5DXCKQLQL7
- [x] backlog: a note on B-VXMLRC5DXCKQLQL7, and D-UHPSJ722ZYLIDYK3's consequences, that the function keys' names
  and the clash check against the held keys landed with this slice; what is left is the held keys into content
  (done by fix/review-34)
- [x] decision (in D-XVWXYN6GFWMFU3RM): the text's cadence is at most the recent window, so the resident change it shows spans a reading
- [x] backlog (B-5TXNVR7YIQOGKJ7F): a deeper capture (a sampling profile from the join script, span events, or Tracy), pulled when a
  profile cannot explain a stutter
- [x] decision (D-ZLBCE3LC52AB4MYZ): the profile reader shows a frame as standing out when its interval, its main thread's CPU or its
  GPU's time is twice the profile's usual or more, the usual being the median over the frames that are whole and no
  capture's; at a steady refresh twice the interval is a frame a refresh late, and the median is moved little by the
  frames that stood out (`tools/harness/src/profile.rs#STANDS_OUT`)
- [x] decision (in D-ZLBCE3LC52AB4MYZ): the reader refuses rows that count more of a timing than its summary does, and knows which timings
  are the GPU's by the clock the profile's summaries name, so the file says what to move back by the trail
- [x] perf (closing commit): task 5, none of the game's: the harness (dev build) reads the suite's 198-frame profile in 2 ms; the
  suite's play step took 5 s on main (the suite 79 s of its 120 s budget) and 4 s with the read (the suite 74 s), one
  unmeasured run each on the build host, within the step's spread
- [x] backlog (perf, B-XOH63T5ZA743IE4T, waiting on a recurrence): on Iris Xe the GPU's terrain pass spikes to 18 to 41 ms in about 4 % of frames without a missed
  interval (the owner's play profile, task 5's Evidence); recorded if it recurs

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 designed: DESIGN.md and PLAN.md; six owner's calls on the sheet drive-calls/2026-12-10-perf-hud
- 2026-12-10 task 1 in code: the frame ring, the three calls, the line and the profile on F9 and on quitting play
- 2026-12-10 task 1 done: a play run's profile, the shot, the frame run beside main's
- 2026-12-10 the lead settled the keys (content beside the kit slot keys) and churn (DESIGN.md); the design's memory
  claim is of the rows, the block passing a mebibyte
- 2026-12-10 owner, perf-hud sheet: layout both (compact lines for play, the table for a closer look); levels step
  state lines and figures, figures alone, nothing, a play run starting with state lines and figures, scripted runs
  keeping today's text; keys F3 steps the text and F9 writes a profile, both content beside kit_slot_keys; timeline
  rows only, a deeper capture to the backlog; send-back through dert's Drop page with a note
- 2026-12-10 owner, chat: the debug text shows the in-game time, to judge darkness by; the `time` line (day, hour and
  minute, sky level, from `MorkView::sky`) is already among the state lines, and task 4 keeps it at the play-start level in both
  layouts, the compact one included; no new clock work
- 2026-12-10 drive: task 1's pi review (review-task1.md: 0 Must, 6 Should, 10 Nit) waits for fixes on slice/perf-hud when a coder slot frees; then task 1 merges.
- 2026-12-10 task 1's review fixed: every Should and Nit in code or docs, N3 to the Harvest; the profile's rows read
  `columns:`, `whole` and `under-way`, the key's profile is written as the next frame begins, the client's timing
  line is the core's (`mork_core_timing_line`), and the frames line is one call
- 2026-12-10 task 2 done: every timing in a row, the jobs and the edits shown by their running totals at the frame's
  boundary; the profile names the GPU's trail and marks the capture's row
- 2026-12-10 task 3 done: the shipped client counts the Rust heap through `mork-heap`, each row holding the frame's
  allocations, frees and bytes, the live bytes and the resident bytes
- 2026-12-10 task 2's review fixed (review-task2.md): S1 to S3, N1, N3 to N5 and N7 in code or
  docs; N2 and N6 said where they hold; N8's figures are task 3's
- 2026-12-10 task 1's verify fixed: D-GFA2WEPZTFD5MWA7 and D-NBONQOCRU2UWE2FN name `mork_core_timing_line`; a
  profile is a plain write, so no sync stalls the frame, no draft is left behind and none is replaced; `Draft`
  stays in trust.rs, its only user; an F9 in a scripted run's last frame stays unwritten, as a scripted run writes
  no profile
- 2026-12-10 task 3's review fixed (review-task3.md): V1 a test of the boundary's take
  on every run; T1 the suite's play run fails unless the shipped library counted an allocation; T2 the resident
  bytes read with a descriptor into the stack, its cost in the perf line; the nits in docs and code, a resident
  reading before the first frame dropped as documented, `window_ms` bounded from 1 already; V2 the lead accepts at
  the merge
- 2026-12-10 task 4 in code: the compact lines and the table at the text's cadence, the four levels on F3, F9 from
  content, the start levels, cadence and profile's showing as content, the sets figures-shown and figures-hidden (now figures-off) for
  criterion 3's rounds, the manual's keys
- 2026-12-10 criterion 3's first round timed out on the reference machine, its display's VT inactive; the rounds
  wait for the display
- 2026-12-10 task 3's fixes and task 4 reviewed (review-task4.md, no Must; the verify before the merge,
  review-task4-verify.md, no Must): the levels a content cycle, both readings on
  the sheet `drive-calls/2026-12-10-debug-text`, the base content the owner's three steps as written until the
  answer; the log gives way to the table; the walk's keys refused to the controls; the cadence a tested function;
  the worst heap request shown and the heap window's frame count dropped; the profile's line the text's, its first
  line only; the client library's counting allocator under clippy; the worst list's figures disjoint, as said
  beside it
- 2026-12-10 main merged (mouse look, test-shape 4a to 4c): the controls hold the mouse beside the slice's keys,
  and Escape, the pointer's freeing key, is a held key content's controls are refused
- 2026-12-10 owner, debug-text sheet: levels four steps, the table beside the state lines and the compact figures
  alone (four-table-beside-state); the log gives way to the table (log-gives-way); the reference machine's display
  is on screen
- 2026-12-10 criterion 3's eight rounds on the reference machine: `draw` beyond the spread by some 45 us at p99, the rest within it
- 2026-12-10 tasks 1-4 merged to main (2478c256); criterion 3's draw cost asked on drive-calls/2026-12-10-night-floor (question debug-text-cost)
- 2026-12-10 owner (drive-calls/2026-12-10-night-floor, debug-text-cost): accept the draw cost, provided the figures are inactive when hidden
- 2026-12-10 task 5 in code: `harness profile` reads a play profile and shows the frames that stood out; the
  suite's play step reads the quit's profile through it; the manual says how a profile is sent back
- 2026-12-10 task 5's review fixed (review-task5.md, S1 to S4 and the nits): the frame under way read by the cause, the
  GPU's arrival by it and an untimed result said, the timing line one module, a renamed timing a loud failure, the
  parts in their order, the reader private, the manual's data folder `$XDG_DATA_HOME` first
- 2026-12-10 task 5's fix verify answered (review-task5-verify.md): a failed quit's last frame cut short, untimed said plainly,
  a key in the last frame named in `Cause::Quit`, the word helper local to each reader
- 2026-12-11 review 34's items for the slice (findings 3, 5, 8, 9): CI runs in Evidence, the reviews named beside
  the unit, the profile's transient heap a Harvest decision, the docs in the code's words, the set that shows the
  state lines alone named figures-off
- 2026-12-11 fix/review-35 (overarching review 35, finding 12): the profile capture's transient heap recorded as D-N7PZZQLOWDUEVKMN, which D-VJ4AJBXXRDPTBKNA now names beside a load's
- 2026-12-11 phase execute → finalize
- 2026-12-11 task 6: criteria checked against Evidence, check and suite green at 8892f7df, finalize, harvest recorded
- 2026-12-11 the harvest's pi review (review-close.md: 1 Must, 8 Should, 9 Nit) fixed in the records and the perf line; MAX_FRAMES_KEPT's doc says the 224-byte rows' 15 MB
