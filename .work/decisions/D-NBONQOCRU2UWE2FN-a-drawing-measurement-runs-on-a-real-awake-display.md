---
status: accepted
importance: structural
date: 2026-12-04
read_if:
  - you measure a frame, a GPU time or a main-thread system on a real display
  - you add a measured run or a stamp part
refs:
  - scripts/budget.sh#budget_run_verdict
  - tools/harness/src/verdict.rs#run_verdict
  - server/src/generation.rs#work
  - scripts/env.sh#display_needed
  - scripts/budget.sh#budget_run_display
  - tools/harness/src/runs.rs#TABLE
  - tools/harness/src/run/visit_run.rs#SHOT
  - tools/harness/src/run/common.rs#refuse_without_display
  - core/src/thread_cpu.rs#since
  - capi/src/state.rs#pump
  - core/src/workers.rs#work
  - tools/harness/src/run/frame_run.rs#FRAME
  - tools/harness/src/stamp.rs
  - client/src/gpu.c#gpu_report
  - capi/src/timings.rs#MorkTiming::clock
  - capi/src/ffi.rs#mork_core_timing_line
  - core/src/thread_cpu.rs
---

# D-NBONQOCRU2UWE2FN A drawing measurement runs on a real, awake display, times the main thread in thread CPU and names its render path

## Context
The instruments task's first rob1 runs measured nothing true. With rob1's screen asleep, presentation was held to about one frame a second. A wall-clock draw scope read 15.4 ms, because Mesa makes the frame wait for vsync inside the next frame's first GPU call. A run without a display fell back to software rendering and still passed with a full stamp.

## Decision
- A drawing measurement runs on a real display unless a software run is asked for by name, and its stamp names the render path.
- It wakes the display at each run (owner, 2026-12-04) and then judges the result, not the display's state: it fails if the frame interval's median is well above the screen's refresh period, if an instrument went quiet, or if too many GPU frames went untimed.
- A throughput run, such as the crowd, runs with vsync off and proves it: when its work leaves room in a refresh, its frames must beat the refresh.
- Main-thread scopes count the thread's CPU time; the frame interval and the latencies (edit-shown, worker latency) alone are wall-clock; each reported line names its clock.

## Why
A number taken on a sleeping screen, a software renderer or a wall clock that includes vsync looks like a measurement and is not one. Judging the frame interval catches every kind of throttle, where asking X catches only one. Thread CPU measures the code; wall time inside a frame measures the screen.

## Consequences
Windows thread CPU moves only at each scheduler tick and is labelled coarse; budgets are judged on the reference machine's Linux. D-CBCY4M2MH23FPM7A's instruments are these. The server's tick is timed on the same thread CPU clocks, read by the core (core/src/thread_cpu.rs); the C client keeps its own reading (client/src/platform.c), as it also reads other threads' CPU by handle, which the core has no call for. Rust and C each read the thread CPU clock through their own platform layer: the reading is a forced copy, the label is not (D-GFA2WEPZTFD5MWA7). The label is the core's: the C client prints each timing's line as the core words it, its name and clock included (`mork_core_timing_line`, from `MorkTiming::clock`). The core's own work is timed the same way: the pump and the actors' pump on the API thread's CPU, and the workers' jobs (worker-job, mesh-job, column-job) on the worker thread's, each span read by `thread_cpu::since`, as the tick is; a span whose CPU the system will not tell is left uncounted, never counted on another clock (task/pump-cpu). The server's generation threads time each job they build, an answer or a load, the same way (`generation_work`), counted against the jobs built (`generation_jobs`); no wall reading is kept beside it, as a load's deadline is held by the sim's `load_overruns` (task/generation-cpu). The check is made by the harness's runs in preflight, before their stamp or run folder (tools/harness/src/run/common.rs#refuse_without_display), and by the shell glue through env.sh's display_needed: bundle-run.sh before a run waits, and scenarios.sh and trial.sh before their first part or rung, through budget.sh's budget_run_display. No drawn run keeps no stamp any more. It is made first, as a refused run waiting for a quiet machine could only end void (task/no-display-refused). For a stamped run it is made again once the client has named what drew: the harness's verdict (tools/harness/src/verdict.rs#run_verdict, in budget.sh's gate, budget_run_verdict, given the run's render path) refuses (exit 2) a drawn run on MORK_DISPLAY whose stamp's gpu line names a software renderer, before its void verdict and its client's failure, while a software run asked for by MORK_SOFTWARE_RENDER=1 without a display is not judged (task/renderer-check).
