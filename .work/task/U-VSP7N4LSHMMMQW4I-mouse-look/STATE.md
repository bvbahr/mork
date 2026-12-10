---
phase: execute
parent: U-LZQRHTQUBT7L3MAF
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - In a play run the window client looks with the mouse under pointer lock, the OS cursor hidden while locked; a key or focus loss frees the pointer for the UI
  - Sensitivity (and invert, if any) is a content value in the client's controls, bounds-checked
  - The look applies through the same path the arrow keys use, with no per-frame allocation; a test covers the mouse-delta to look mapping
  - check, the suite and CI green; the owner judges the feel on the demo
---

# task/mouse-look

## Purpose
The owner plays the LAN demo by looking with the mouse, as a first-person game is played, instead of the arrow keys alone with the OS cursor in the way.

## Scope
In: pointer lock in a run for play (`client/src/window_main.c#pointer_event`): a click in the world takes the pointer and does nothing else, Escape or the window's focus going elsewhere frees it, a screen with buttons frees it; the mouse's turn by content (`controls.mouse`: `full_turn_counts`, `invert_pitch`), through the arrow keys' `walk_turn`; a unit test of the mapping (`client/src/mouse_test.c`).
Out: binding the free key in content (it sits beside the walking keys, which B-VXMLRC5DXCKQLQL7 moves to content); scripted and headless runs, which never take the pointer.

## Context & constraints
- Escape is free: the UI takes events only while a screen with buttons is up (`ui_window_event`), and binds no key. slice/perf-hud takes F3 and F9 on its branch.
- sokol keeps a lock asked for across a focus loss and takes it again on the focus's return; the client asks for none on focus loss, so the pointer comes back only with a click.

### Origin
Promoted from backlog: B-LUQI7LBVWEMFIXB5 Mouse look with pointer lock in the window client

### Why
The owner, in the LAN demo: looking is arrow keys only and the OS cursor stays visible; play wants mouse look.

### Notes
Pointer lock, a sensitivity setting; the owner judges the feel.


## Next
CI on task/mouse-look, then the lead's review and merge; the owner judges the feel on the demo.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] backlog: B-VXMLRC5DXCKQLQL7 gains the free-pointer key (`FREE_POINTER_KEY`, Escape, window_main.c) among the keys to move to content; key_code names no Escape yet
- [ ] perf: the mouse adds two multiplies and walk_turn per move event and one flag call per frame, no allocation and no frame work to measure; no gap

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 pointer lock, the mouse's turn by content and its test on task/mouse-look
