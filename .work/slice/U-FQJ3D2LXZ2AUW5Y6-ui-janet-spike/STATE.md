---
phase: finalize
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
Step 5: carry skelly's inventory lessons (skelly-inventory.md): weighted panes with independent scrolling and a splitter, full-height grids, readable labels for small items, list rows for piles, handling-time options per destination with inline reasons, timed move jobs with progress, find that dims, double-click quick moves, keyboard focus; trim the script frame back under 1 ms p50

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Step 1 on branch spike/ui-janet (84bb2a5): a Janet tree drawn through dcimgui; a click emits (:intent :drop-item {:slot 3}); a throwing script and malformed nodes draw as errors, not fatal; normal and ASan+UBSan builds clean, shots exit 0 under xvfb
- Step 2 (spike/ui-janet 78eef1c): safety recipe in the host; 9 adversarial scripts (runaway frame and load, alloc bomb, 800 MB request, deep recursion, 5000-deep tree, macro and try escapes, forbidden symbol) all end in an error or VM reset with the client drawing, clean under ASan+UBSan; hot reload by mtime works. 200 items on the i7-11700KF desktop: script 0.19/0.40 ms p50/p99, walk 0.05/0.10, GC 0.18/0.24, heap 929 KiB after GC (810 KiB is the bare VM)
- Step 2b (spike/ui-janet 31f76c6): the VM runs on its own thread behind lock-free triple buffers and a click queue; 66 adversarial scripts (the reviewer's included) end with the client rendering under normal and ASan+UBSan, TSan clean; uninterruptible hangs (deep compare, sort, format on DAGs) are abandoned to a detached idle thread, the last good list stays up greyed, a fresh VM starts, and after 3 abandonments UI scripts switch off; external stalls never park the UI. 200 items: script+build p50/p99 0.47/0.89 ms, GC 0.40/0.81 ms, render draw 0.06/0.18 ms
- Build: clean 8.1 s (janet.c 6.9 s and imgui.cpp 6.6 s dominate), incremental 0.26 s. Spike tests: adversarial 171 s normal / 227 s ASan, run serially, over the 120 s budget until parallelised
- Step 3 (spike/ui-janet 1d6e864): inventory screen in Janet data trees (worn, 8x5 pockets, hotbar, nested backpack window, tooltips, context menus, drag and drop emitting move intents applied by a fake model) and an always-on HUD. Inventory open: script frame p50/p99 0.88/1.42 ms, render draw 0.065/0.24 ms, heap 962 KiB; HUD only: 0.32/0.65 ms; a closed inventory costs nothing. Spike suite: normal 16-20 s, ASan 24 s, TSan about 30 s, all inside the 120 s budget
- Step 4 (spike/ui-janet 5fa476f): footprint grids with rotation, rog1's grid rules ported to a Rust core staticlib and passing rog1's cases, stacks (merge, split, per-kind limits from content) and pile pockets, a three-column screen (person | selected item details and actions with disabled reasons | vicinity with a plank pile and a crate). Fit ghost (green, red, amber merge) previewed on the render thread through the core: 2 us p50 per hover. Script frame p50/p99 1.32/2.30 ms, render draw 0.085/0.28 ms. Suite 46 s; TSan 0 reports
- step 5 (591a119 on spike/ui-janet): skelly-style three-pane inventory with weighted panes and splitters, timed moves with progress bar and Stop, find box dimming non-matches, floor pile as counted rows with join previews, keyboard play (Tab into panes, arrows, space), shortened names; shots reviewed by the agent. Script frame on this host (panel thread CPU, p50/p99): 0.74/1.14 ms on the new inventory, GC 0.16/0.45 ms, heap 326 KiB, after dc00a5c let the VM drop the core library image (GC had been about half of each frame: 1.08/2.07 ms before). Suite 33 s normal, 35 s ASan+UBSan, all passing.
- rob1 at 591a119 (Xvfb, since the client has no headless GPU path yet; script-thread CPU times do not depend on it): bench 200-item tree frame 0.97/1.21 ms p50/p99 (1.24/1.51 at e2e4406), of which ui call 0.60/0.73, tree build 0.13/0.17, GC 0.23/0.34 (0.52/0.70 before dc00a5c), heap 308 KiB flat; HUD thread 0.13/0.16 ms. Suite 25–27 s: 12 core tests and 73 adversarial scripts pass; reload and abandon failed in both runs (at e2e4406 reload failed 1 in 3, abandon 0 in 3) — fixed sleeps racing a 4.3 s Xvfb start.
- fix round (80801bd on spike/ui-janet): the review's findings fixed (tables nest at most 8 deep, built and drawn; at most 4 inputs with text freed when gone; a double click sends no extra click; :panes takes a measured :footer; pile text comes from the script; timed bars take elapsed and duration), 76 adversarial scripts incl. the step-5 nodes; bar text centred and fixed with an outline (owner's ask); headless on the GPU through EGL with Xvfb only on exit 3; checks wait for the client's 'panel: loaded' line through waitfor. This host, RTX 3080 Ti headless: suite 11 s normal, 12 s ASan, 20 s on the Xvfb fallback, TSan 8 runs clean; bench script frame 0.59/0.78 ms p50/p99. Window input path (src/imgui_window.c) has no automated check: needs a hand run of mise run inventory.
- rob1 at 80801bd, headless on the Radeon HD 8890M through EGL (VERDE, radeonsi): bench 200-item tree, 5050 frames: script frame 0.955/1.191 ms p50/p99, ui call 0.599/0.769, tree build 0.140/0.171, GC 0.205/0.299; draw list 0.108/0.129 ms. Suite 13–14 s normal, 18 s ASan: core and 76 adversarial scripts pass; reload, abandon, pause and rss fail there because the checks call waitfor, a tool of this host only; ASan's def_macro expectation fails on rob1 only. Both sent back to the branch.
- c4fac7c: checks wait on the client's log with a coreutils-only helper (log_wait in scripts/env.sh) and ask for the shot by SIGUSR1; adversarial cases with an expect line run until it shows, no fixed run lengths; legit_busy's own work cut to fit the 16 ms budget on the slowest host and build (it had exceeded it under ASan on rob1). rob1: 4 runs each, normal 9–15 s and ASan 15–18 s, all pass, nothing left running; this host 6 s and 8 s. TSan not rerun (tsan.sh unchanged).
- owner's verdict 2026-12-04: the inventory screen is approved for what it is (spike, demo, example); window input checked by hand. Branch tip c4fac7c passes normal and ASan on rob1 (4 runs each) and here.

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
- [ ] learning: Janet C built-ins (=, <, sort, string/format) on shared-subtree DAGs run unbounded and ignore interrupts; the host must abandon the VM thread, and real code should guard or replace those built-ins
- [ ] learning: :on-drop is the one place a tree carries a function, called by the host inside the budgeted frame; everything else stays plain data
- [ ] backlog: a few audited string and math helpers (split, floor, mapcat) for UI scripts, and window placement relative to other windows
- [ ] perf: done: script frame p50/p99 1.32/2.30 ms at step 4; fit preview 2 µs. Not done: profile of the script frame; turd1 numbers. Gaps: script frame over the 1 ms p50 target since step 4 (step 5 aims to bring it back).
- [ ] backlog: adversarial scripts for the step-5 nodes (:panes, :pile, :entry, actions, timed bars, bad nodes inside a pane)
- [ ] perf: gap: script frame p99 1.14 ms on this host, over the 1 ms target; next is cutting what ui allocates per frame
- [ ] backlog: reload and other checks race the client's start with fixed sleeps; rob1 (4.3 s Xvfb start) fails reload 1 run in 3. Checks wait for a ready line instead.
- [ ] backlog: the UI client renders through Xvfb (llvmpipe) when headless; adopt the EGL device path the other spikes use
- [ ] learning: headless frames run unpaced, so a bench needs a wall-time bound or the script thread is barely timed
- [ ] learning: sokol_imgui must be built without sokol_app to run headless; the client feeds ImGui the window's input itself
- [ ] decision: libEGL stays loaded at exit, unlike chunk-light's seam: unloading it shows the NVIDIA driver's memory as leaked under ASan and fails TSan
- [ ] backlog: perf: cut what the inventory's ui allocates per frame (script frame p99 over 1 ms)
- [ ] learning: a check that waits on a client's log must empty the log before the client starts, or it matches the last run's text and signals a client with no handler yet
- [ ] learning: test fixtures that must fit a time budget are sized for the slowest host and build (rob1 under ASan), or the check fails there for the fixture's own cost

## Log
- 2026-12-04 initialized
- 2026-12-04 phase initialize → execute
- 2026-12-04 independent review of the step-2 host found client crashes (ImGui asserts on titles/ids, window-count overflow), hangs in uninterruptible C built-ins (deep compare on DAGs) and in the walker (shared subtrees), and over-eager parking; report in host-review.md
- 2026-12-04 owner (BR): the UI Janet VM runs on its own thread; the render thread draws the last good draw list, so a hung script freezes the UI, not the client. Step 2b started
- 2026-12-04 skelly's inventory UI studied (skelly-inventory.md): three panes, engine-built vicinity and options, timed move jobs, reworked mistakes; footprint grids already chosen for step 4
- 2026-12-04 phase execute → finalize
