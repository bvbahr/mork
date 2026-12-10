---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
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
- The eye faces the walk's own facing (`walk_yaw_radians`), not the server's echo: the server sets the player's facing to the input's (`core/src/movement.rs`), and the walk takes the server's facing once at the join, as the server keeps a character's facing between visits (`facing_heard`), so the two agree but for the echo's tick and round trip, which a mouse would show as a lagging, stepped yaw beside an immediate pitch. The server stays authoritative for the actor others see.
- Known limits: a platform that refuses the pointer (another program's grab, a session that allows none) leaves the cursor shown, and every click asks again instead of breaking or placing; the window says so once on stderr (`watch_pointer`). On X11 without XInput2 sokol hides the pointer and reports no movement. On X11, sokol's raw motion (`_sapp_x11_on_genericevent`, the pin and upstream master alike) keeps the last dx/dy and sends a move for any raw event, so a scroll while held is expected to repeat the last movement's turn: read, not reproduced.

### Origin
Promoted from backlog: B-LUQI7LBVWEMFIXB5 Mouse look with pointer lock in the window client

### Why
The owner, in the LAN demo: looking is arrow keys only and the OS cursor stays visible; play wants mouse look.

### Notes
Pointer lock, a sensitivity setting; the owner judges the feel.


## Next
Held for the owner's play on main (f8c91a09): feel, pointer cases, lock on click or entry, on drive-calls/2026-12-10-mouse-look/2026-12-10-mouse-look.ask.json (dert shelf). On the answers: tune content if asked, finalize and close

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Pointer lock (criterion 1): `pointer_event`, `free_pointer_for_ui` and `watch_pointer` (`client/src/window_main.c`), each only under `for_play()`; a click while the pointer is free takes it and returns before `dig_event`, so it neither breaks nor places. Not exercised in a window here (no input injector on the build host); the owner's play is the check, covering: the locking click breaks nothing, Escape frees, alt-tab away and back leaves it free, leaving facing one way and rejoining faces the same way, a screen with buttons frees it, a scroll while held (the X11 limit above), and Windows.
- pi review (`review.md`): S1 the eye's yaw is the walk's own; S2 read in the pinned sokol and upstream master, no patch route (sokol is fetched clean by commit, `scripts/deps.sh`), so Harvest; S3 `watch_pointer` and the limit above; S4 the play list above; N1 gated; N6 wrapped; N2-N5 Harvest. Its verify (`review-verify.md`): V1 the walk takes the server's facing once at the join (`walk_step`), untested: the unit test binary links no core and the headless client reports no facing, so the owner's rejoin is the check; V2 `MorkPlayer.heading_radians`, read by nothing left, removed from the C API (the seed reads the exact `yaw`); V3 the watch runs from the first click while the pointer is not held; V4 its threshold is 500 ms; V5, the crosshair a frame behind in yaw while turning, accepted.
- Content (criterion 2): `controls.mouse` in `content/local/client.libsonnet`, bounded at load by `MIN_MOUSE_FULL_TURN_COUNTS`..`MAX_MOUSE_FULL_TURN_COUNTS` (`core/src/content/client.rs`, test `a_mouse_turns_the_player_once_around_within_its_bounds_of_counts`); crosses as `MorkMouseSettings`, the flag a byte (`capi/src/settings.rs`, test `a_mouse_turns_a_full_turn_over_its_counts_and_its_flag_crosses_as_a_byte`).
- Same path, no allocation, test (criterion 3): the mouse's `Turn` and the turn keys' are spent together by `walk_step`'s one `spend_turn`; the frame's turn is a value in `app`, no allocation. unit-test's `mouse_checks` (37 checks, 0 failed); a negative control flipping the pitch's sign fails 3 of them.
- check 0 (23 s of 60 s); suite 0 (77 s of 120 s, unmeasured), on the seam commit. On the first commit the suite failed twice on `a_join_with_a_fetch_leaves_no_net_heap_on_the_client` alone under load (avg 8-10) and passed the third time; alone it failed 1 of 5 then passed 12 of 12 as the load fell, as main passed 8 of 8.
- CI 48621560046 on c6b841b6: linux (check and test) and windows green. 48619859103, on a130f25a, had its linux job cancelled by that dispatch's concurrency group.
- On the review's fixes (85ad277f): check 0 (48 s of 60 s). Locally the suite failed once on `clients_agree_on_every_chunk_after_edits_on_a_lossy_link` ("the sim skipped ticks", load 15) and, rerun once, on `a_join_with_a_fetch_leaves_no_net_heap_on_the_client` (load 40), 730 of 731 passed each time; neither touches the client's C. CI 48632373330's first linux attempt failed on that same allocation test (3 MB left, B-NX7QXJ3SLDLTOPVP, as main's 48548226154 and slice/test-shape's 48630435429 did); its linux job rerun once went green, with windows green.
- On the verify's fixes (7cfd88f7): check 0 (22 s of 60 s); suite 0 the first time (76 s of 120 s, 731 passed, unit-test 37 checks); CI 48637394611 linux and windows green on its first attempt.
- Owner's play (drive-calls/2026-12-10-mouse-look, dert shelf): feel good as it is; pointer all fine (no case went wrong, rejoin facing included); lock on the first click as now

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [x] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] backlog: B-VXMLRC5DXCKQLQL7 gains the free-pointer key (`FREE_POINTER_KEY`, Escape, window_main.c) among the keys to move to content; key_code names no Escape yet
- [x] backlog: on X11 a scroll while the pointer is held repeats the last mouse movement's turn: sokol's `_sapp_x11_on_genericevent` (pin 53d67d8a and master) neither zeroes dx/dy nor skips raw events without valuators 0 and 1; fix upstream and bump the pin, or carry a patch once deps.sh can (confirm in play first)
- [x] backlog: keys held when the window loses focus stay held, as no key-up comes; pointer lock makes alt-tab mid-walk likelier (review N3)
- [x] backlog: Escape is taken even while the pointer is free, so whoever gives it a second meaning moves the pointer's use of it (review N2); belongs with B-VXMLRC5DXCKQLQL7's key table
- [x] backlog: `full_turn_counts` is in raw device counts, which differ between a mouse and an X11 touchpad, and Windows under Remote Desktop reports absolute raw positions sokol marks untested (review N4, N5); a note for whoever tunes the mouse per device
- [x] decision (D-HR6SQVUPUB32GVK5): the eye, the own body and the aim face the walk's local facing, seeded once from the server's at the join; the server stays the authority (it sets facing from the input), and a server that sets facing itself (teleport, respawn) needs the walk to take it again
- [x] perf: the mouse adds a few multiplies and adds per move event and one flag call per frame, no allocation and no frame work to measure; no gap

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 pointer lock, the mouse's turn by content and its test on task/mouse-look
- 2026-12-10 the mouse asks for a turn the walk spends, the seam for modal control (owner's design input, B-VQSGKBTRW4UB5PSD)
- 2026-12-10 pi review's fixes: the eye faces the walk's own facing, a refused pointer is said once, the limits recorded
- 2026-12-10 CI 48632373330 green on 85ad277f, linux after one rerun past B-NX7QXJ3SLDLTOPVP
- 2026-12-10 the verify's fixes: the walk takes the server's facing at the join, heading_radians gone, the pointer watch by time; CI 48637394611 green
- 2026-12-10 merged f8c91a09 (check + suite green on the merge); harvest recorded: B-64ZSMWMD5FLKFPLA, B-GNGCRCL62SKUF27Q, B-C6LMKZAYII7TLV4Q, a note on B-VXMLRC5DXCKQLQL7
- 2026-12-10 overarching review 33: reparented from slice/avatar (U-LZQRHTQUBT7L3MAF), whose scope leaves mouse look out, to milestone/shared-world; the eye's facing gains a decision line in Harvest; the pi outputs kept beside the unit
- 2026-12-10 owner: mouse look good, pointer all fine, first-click lock kept
- 2026-12-10 phase execute → finalize
