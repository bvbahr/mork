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
In: pointer lock in a run for play (`client/src/window_main.c#pointer_event`): a click in the world takes the pointer and does nothing else, Escape or the window's focus going elsewhere frees it, a screen with buttons frees it; the mouse's turn by content (`controls.mouse`: `full_turn_counts`, `invert_pitch`) as a turn asked for (`client/src/turn.h#Turn`), gathered over the frame and spent by the walk with its turn keys' (`client/src/walk.c#walk_step`); a unit test of the mapping (`client/src/mouse_test.c`).
Out: binding the free key in content (it sits beside the walking keys, which B-VXMLRC5DXCKQLQL7 moves to content); scripted and headless runs, which never take the pointer; other control schemes and a third-person camera (B-VQSGKBTRW4UB5PSD), for which the turn asked for is the seam: the input asks, the scheme in use spends, the camera is placed from what it made of it.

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
- Pointer lock (criterion 1): `pointer_event` and `free_pointer_for_ui` (`client/src/window_main.c`), only under `for_play()`; a click while the pointer is free takes it and returns before `dig_event`, so it neither breaks nor places. Not exercised in a window here (no input injector on the build host); the owner's play on the demo is the check.
- Content (criterion 2): `controls.mouse` in `content/local/client.libsonnet`, bounded at load by `MIN_MOUSE_FULL_TURN_COUNTS`..`MAX_MOUSE_FULL_TURN_COUNTS` (`core/src/content/client.rs`, test `a_mouse_turns_the_player_once_around_within_its_bounds_of_counts`); crosses as `MorkMouseSettings`, the flag a byte (`capi/src/settings.rs`, test `a_mouse_turns_a_full_turn_over_its_counts_and_its_flag_crosses_as_a_byte`).
- Same path, no allocation, test (criterion 3): the mouse's `Turn` and the turn keys' are spent together by `walk_step`'s one `spend_turn`; the frame's turn is a value in `app`, no allocation. unit-test's `mouse_checks` (37 checks, 0 failed); a negative control flipping the pitch's sign fails 3 of them.
- check 0 (23 s of 60 s); suite 0 (77 s of 120 s, unmeasured), on the seam commit. On the first commit the suite failed twice on `a_join_with_a_fetch_leaves_no_net_heap_on_the_client` alone under load (avg 8-10) and passed the third time; alone it failed 1 of 5 then passed 12 of 12 as the load fell, as main passed 8 of 8.
- CI 48621560046 on c6b841b6: linux (check and test) and windows green. 48619859103, on a130f25a, had its linux job cancelled by that dispatch's concurrency group.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] backlog: B-VXMLRC5DXCKQLQL7 gains the free-pointer key (`FREE_POINTER_KEY`, Escape, window_main.c) among the keys to move to content; key_code names no Escape yet
- [ ] perf: the mouse adds a few multiplies and adds per move event and one flag call per frame, no allocation and no frame work to measure; no gap

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 pointer lock, the mouse's turn by content and its test on task/mouse-look
- 2026-12-10 the mouse asks for a turn the walk spends, the seam for modal control (owner's design input, B-VQSGKBTRW4UB5PSD)
