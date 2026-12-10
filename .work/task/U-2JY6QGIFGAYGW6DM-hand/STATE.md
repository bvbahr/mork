---
phase: finalize
parent: U-UPRHFJO5K7EPJW3G
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - Input carries hand (a kit slot); the server applies it at the tick boundary; an empty slot empties the hand; the actor's wielded follows and every client sees it (a hand change seen by the other client)
  - a hand past kit_slots is refused by the C API (MorkResult_BadArgument) and, from a raw peer, ends the session as a malformed input with the field, value, bound and peer in the server log (a_hand_past_the_kit_ends_the_session_with_the_detail_in_the_log)
  - client.json controls bind a key to each slot and the client sends the chosen slot; a test content set holds two glowsticks of different levels until task 6 adds the flashlight
  - 'night.rs: a_hand_of_an_empty_slot_empties_the_hand, the hand-change test, and the reconnect test keeps a changed hand; mise run check and mise run test pass; CI green on linux and windows'
  - 'perf: the encoded input message size before and after stated'
---

# task/hand

## Purpose
A player chooses which kit slot it wields (night PLAN step 4, DESIGN Part 4 'Choosing the hand'): the input carries the slot, the server applies it at the tick boundary, and every client sees the wielded item and its light follow.

## Scope
In: the input's hand, the server's check and application of it, the C API and the C client's keys and `--hand`,
the test pack's kit of two lights, the glow-hand shot.
Out: items moving between slots, the flashlight and the spawn kit's second item (task 6), the walking keys in
content (B-VXMLRC5DXCKQLQL7), a UI showing the kit.

## Context & constraints
The kit and wielded slot are the character's (task 2, D-P4LVRTC4GUFM4IHU) and outlive sessions; the actor's
`wielded` is on the wire already and the carried light follows it (task 3).


## Next
Held for the owner: choosing a slot in play and the second light's look, on the sheet drive-calls/2026-12-10-eyeball-hand (dert shelf), played on the demo at 10.11.1.21:7777 (main). Merged to main after review (fable) and its fixes; suite green on the merge but for B-NX7QXJ3SLDLTOPVP's known flake. On the answers: apply, harvest, close.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- night.rs (10/10 pass): a_hand_of_an_empty_slot_empties_the_hand, a_hand_past_the_kit_ends_the_session_with_the_detail_in_the_log (Violation close, the logged line asserted whole, the loss counted), every_client_sees_a_change_of_hand (the carrier's own view, the watcher's figure and the watcher's light slot at the candle's level), a_character_taken_up_again_keeps_its_kit_and_hand (the hand chosen in the first session); pilot.rs a_hand_is_chosen_once_at_the_tick_its_input_applies and inputs_that_fold_or_apply_together_keep_the_last_hand_any_of_them_chose; characters.rs a_character_wields_what_the_slot_it_takes_holds_and_an_empty_slot_empties_its_hand; protocol.rs an_input_s_hand_is_the_byte_before_its_build_and_any_byte_decodes and the re-pinned wire; client.rs the_kit_slot_keys_are_keys_each_chosen_once_and_no_more_than_a_kit_has_slots; c_api.rs a_build_and_an_aim_are_checked_as_they_come_from_c (BadArgument at kit_slots and 255, Ok at the last slot)
- shots, software-rendered under Xvfb (glow.sh, MORK_SOFTWARE_RENDER=1), the watched player seen from the corner viewpoint: glow, the spawn glowstick's green pad http://10.11.1.21:8765/_/s/syzy74ti5e; glow-hand, the same player after --hand 1 takes the kit's second slot, a dimmer amber glowstick (level 6, against glow's 8) http://10.11.1.21:8765/_/s/dvvazcqvt7; glow-unlit, no light http://10.11.1.21:8765/_/s/7kq3f3g3mm; all six shots http://10.11.1.21:8765/_/s/sv75mxnyxt
- mise run check passes; mise run test passes: 725 tests run, 725 passed, 5 skipped, ui-test 572 checks 0 failed, 72 s of its 120 s budget (identity.rs's kit-slots case now moves the test pack's 3 slots to 4)
- CI run 48594637170 on d1c4a121 (task/hand): linux success, windows success
- review fixes, keys: unit-test kit_keys_checks (a key past the joined kit, the code 0 and an unbound key choose nothing; 29 checks, 0 failed); client-test.sh hand-past-the-kit (--hand 8 against the base kit of 4: the client logs 'walk: slot 8 is past this world's kit of 4 slots: the hand stays' and reports OK, the server counts the session clean)
- review fixes, server: pilot.rs a_refused_input_chooses_no_hand_as_it_makes_no_build (no room and too far: the choice is not kept); the sim asserts a seat holds its actor and character together instead of dropping a hand; protocol encode and keys.rs state why a hand never overflows and what guards the key codes
- after the review fixes: mise run check passes; mise run test passes (726 tests, 726 passed, 5 skipped; unit-test 29 checks 0 failed; client-test hand-past-the-kit ok; 72 s of 120 s); CI run 48598444534 on cb3d9c84: linux success, windows success
- owner, eyeball-hand sheet (2026-12-10): choose-hand ok, second-light-look ok, played on the demo at main d75e88cb

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] (D-TKTNTXRXZDPJEZTA) decision: an input carries a hand choice (an Option, one byte: 0 none, else the slot plus one), sent only when the player chooses, not the absolute slot every input: the hand stays the server's, kept across sessions with no client needing to know it, and a later server-side change of hand (an item used up, a script) never fights a client's stale idea of it
- [x] (D-TKTNTXRXZDPJEZTA) decision: a hand past the kit is judged in the session's input reader (server/src/session.rs#carry_inputs), not in the sim: a breach only content tells from a well-formed input, logged with field, value, bound and peer as declines are, so the sim takes only slots there are (server/src/characters.rs#Kits asserts it)
- [x] (D-UHPSJ722ZYLIDYK3) decision: content names keys through a table of names whose code is sokol's (core/src/content/keys.rs#key_code: digits and capital letters, the code the character typed), the generic mechanism B-VXMLRC5DXCKQLQL7 can grow for the walking keys
- [x] (dropped: D-LBWFFPODJ6TRMWGB holds it) learning: the capi and server test binaries run one core per process; plain cargo test runs them on threads, and the first panic cascades into AlreadyLive in every later test, so run them through cargo nextest as scripts/test.sh does
- [x] (done: the shelf's demo/client-manual.md, "Choosing what you hold") backlog: the client's manual should name the kit slot keys (controls.kit_slot_keys, 1 to 9 by default); until a kit UI exists a change of hand shows only in the light carried
- [x] (in D-TKTNTXRXZDPJEZTA's Consequences) perf: the encoded input message (tag and body) grows by one byte, 41 to 42 bytes; the server adds one bound check an input; the pilot's queued input (net::server::Input) gains an Option<u8>
- [x] (D-UHPSJ722ZYLIDYK3) decision: the client binds slot keys up to MAX_KIT_SLOTS, not the kit's slots, with no content read at the key (client/src/kit_keys.c#kit_key_slot), and drops a choice past the joined kit at send (client/src/walk.c#walk_step; review 32, finding 1): client.json is the client's own and the kit is each world's, known only at the join, so a choice past it is the player's stale idea, never a reason to end the run
- [x] (D-TKTNTXRXZDPJEZTA) decision: a refused input's hand is dropped with it, as its build is (server/src/pilot.rs): the client hears the refusal by refused_seq and choosing again is the player's; keeping a choice until an input carrying it is accepted would need the client to track acknowledgements for the hand alone

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 check, suite and CI green; night PLAN step 4 ticked
- 2026-12-10 merged to main after review and fixes (162981ee, cb3d9c84); held for the owner's eyeball sheet
- 2026-12-10 phase execute → finalize
