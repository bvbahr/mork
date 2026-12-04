---
phase: execute
parent: U-SRAXZKE7Q7EQXJKP
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - C + sokol + Dear ImGui (sokol's C bindings) + Janet amalgamation build from one mise task with -Wall -Wextra -Werror and ASan+UBSan, with output under /scratch/$USER/mork
  - A Janet script returns a data tree each frame that C walks into ImGui calls, and it expresses an inventory screen with a grid, nested containers, drag and drop, and tooltips; any thin imperative bindings needed are listed with the reason
  - The script reads only a read-only view model from C and acts only by emitting intents, which C logs
  - 'The safety recipe holds in the host: Janet allocates from a pool in a client-owned block; whitelist env, sandbox, watchdog interrupt, soft limit and VM reset kill and reload a runaway or memory-hungry mod with at most about one frame of hitch'
  - 'With about 200 items on turd1: script time under about 1 ms per frame, GC pauses under 1 ms with a heap of 4 MiB or less'
  - Editing the .janet file hot-reloads the screen
---

# slice/ui-janet-spike

## Purpose
Prove that Janet-authored UI on Dear ImGui is the right UI-mod approach: data trees first, safe in our host, cheap on turd1, pleasant to author. Throwaway code on branch spike/ui-janet; only decisions and learnings return.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


## Next
Independent adversarial review of the host (escape and DoS hunting). Then step 3: the inventory schema (grid, nested containers, tooltips, drag and drop) and the owner's judgement; turd1 numbers

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Step 1 on branch spike/ui-janet (84bb2a5): a Janet tree drawn through dcimgui; a click emits (:intent :drop-item {:slot 3}); a throwing script and malformed nodes draw as errors, not fatal; normal and ASan+UBSan builds clean, shots exit 0 under xvfb
- Step 2 (spike/ui-janet 78eef1c): safety recipe in the host; 9 adversarial scripts (runaway frame and load, alloc bomb, 800 MB request, deep recursion, 5000-deep tree, macro and try escapes, forbidden symbol) all end in an error or VM reset with the client drawing, clean under ASan+UBSan; hot reload by mtime works. 200 items on the i7-11700KF desktop: script 0.19/0.40 ms p50/p99, walk 0.05/0.10, GC 0.18/0.24, heap 929 KiB after GC (810 KiB is the bare VM)

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] learning: this sokol drops simgui_render (simgui_flush before the pass, simgui_draw inside); sokol_app needs gnu17; injected ImGui clicks land three frames later
- [ ] learning: Janet stopped by the watchdog or memory limit is parked until its file changes, not re-run, or it hitches every frame; long C built-ins (string/repeat, fillers, sort on large input) stay a residual hitch risk bounded only by memory
- [ ] decision: UI Janet VM on its own thread, lowered into a bounded C draw list; only the draw list reaches ImGui

## Log
- 2026-12-04 initialized
- 2026-12-04 phase initialize → execute
- 2026-12-04 independent review of the step-2 host found client crashes (ImGui asserts on titles/ids, window-count overflow), hangs in uninterruptible C built-ins (deep compare on DAGs) and in the walker (shared subtrees), and over-eager parking; report in host-review.md
- 2026-12-04 owner (BR): the UI Janet VM runs on its own thread; the render thread draws the last good draw list, so a hung script freezes the UI, not the client. Step 2b started
