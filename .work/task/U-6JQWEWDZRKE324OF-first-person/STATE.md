---
phase: finalize
parent: U-LZQRHTQUBT7L3MAF
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - the own player has its own actor row, drawn as the doll in first person; mork_core_actors_pump takes a nullable first-person eye (position, yaw, pitch), and with none, the own row draws whole as any player's
  - the camera anchors horizontally at the posed eye and the bones DESIGN §4 names collapse, so no part of the head is seen from inside it; the check of the eye against the camera holds at content load, not only in a test
  - the own break or place plays the action layer on the click, before the server's echo, and the echo does not replay it
  - 'the sweep test passes: over the pitch range and the gaits, nothing the collapse hides is drawn in front of the camera'
  - 'shots linked through dert: ahead, down at the legs, walking, digging, placing; CI green on the branch'
---

# task/first-person

## Purpose
Avatar step 6 (slice/avatar PLAN and DESIGN §4): the own player is drawn as the full doll in first person, with the camera at its posed eye, and its own action shows at the click.

## Scope
In: the own actor as a table row (Remotes stops skipping it); `mork_core_actors_pump`'s nullable `MorkFirstPersonEye`;
the horizontal anchor of the posed eye; the collapse of `dolls.json`'s `first_person.hides`, checked at load; the own
strike started at the click (`State::send_input`) and its echo ignored; the near plane's corner held inside
`FIRST_PERSON_CLEARANCE_METRES` at view content's load, and `near_m` 0.05; the sweep test; the windowed client's eye
and its `--eyes` scripted run; the first-person shots.
Out: the region mask (dressing); hiding in a shadow pass (slice 10); judging the look in play (task 7).

## Context & constraints
The eye-height check at load (`Doll::validate_eye_height`, 1 cm) is task 2's and holds. Strikes are content
(D-I6VP3EWLJR2UUE7C) and their last build travels as state with its age (D-N6QU5CUSP5XM562R): the own row ignores the
echo, so its strike runs from the click. The own row's feet are the server's; the camera stays the gameplay eye.


## Next
Held for the owner's five calls on drive-calls/2026-12-10-first-person (dert shelf: strike-up, feet-pitch, mob-kind-own, refused-swing, eyes-option); merged to main as e23a2c42 and harvested, so on the answers: apply any that change code as a follow-up task, then close.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- core/tests/first_person.rs sweeps pitch -90..90 by 5 degrees x idle, walk 1.5, run 4, 5 m/s, strafe, diagonal, backward, jump x no strike, break, place (52688 frames), measuring the eye's distance to every drawn face (the clamped closest point of each triangle with a corner left drawn, since the near plane clips faces): nearest 0.1006 m (strafe, 25 degrees up, break frame 5) > FIRST_PERSON_CLEARANCE_METRES 0.1; the posed eye within 1e-4 m of the camera's vertical every frame; grounded idle soles within 3 cm of the ground at every pitch. Without a strike the nearest is 0.223 m (level). Strikes aimed above 25 degrees up are exempt, an owner question, and pinned: at 30 degrees they come to 0.092 m, which the test asserts fails the clearance, and at 85 degrees to 0.0014 m
- a null eye no longer means the actors draw as before: the own row is drawn whole as any player's, one more doll in every connected run without an eye, so measured visits are not like-for-like with numbers taken before this task
- a first-person eye on a gone actor is ActorError::StaleHandle (core/tests/actor_table.rs handles_are_generational_and_the_table_is_fixed)
- scripts/first-person.sh (in bundle-run and CI's Scenarios) draws the windowed client in software from the own eyes with --eyes PATH while the session holds: ahead (no body), down at -0.2 turns (both feet), walking at -0.22 forward (a stepping leg and the belly), digging and placing (the striking arm, shot 150-250 ms after a scripted build); shots http://10.11.1.15:8765/_/s/2iwyjgc4wu
- mise run test at c65cab9e: 638 of 641 passed; mork-content::dolls' two cases lacked first_person in their dolls fixture (fixed, 2/2 pass), and mork-server::world a_join_among_seven_idle_players_misses_no_tick aborted under the host's load (the view distance did not open in time) and passes alone (6.9 s)
- Merged to main as e23a2c42 after CI 48501788595 (linux and windows green, non-drawn steps 94 of 105 s) and the full suite on 21ad2711 (655 passed). Review (fallback reviewer, pi timing out): no Must; five findings fixed in 4a2ef92c and 47c99316.
- Owner, first-person sheet: strike-up = cap-aim (cap the strike's upward aim in content), feet-pitch = fine, mob-kind-own = hide-own (a kind with no hides list hides its whole own body; 'otherwise the camera is inside a model'), refused-swing = cut-swing ('what a player sees is also what the others see'), eyes-option = keep. The three code changes go to task/first-person-calls.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision (D-AU2CCJZVZMBZ6TH4): the near plane's corner stays inside the own body's first-person clearance (`FIRST_PERSON_CLEARANCE_METRES`, 0.1 m), checked at view content's load; base `near_m` 0.05 (text: scratchpad U-6JQWEWDZRKE324OF/decision-near-corner.md)
- [x] decision (D-XBNNKJR7UBBUIRZK): the own actor's strike runs from the click (`State::send_input` hands the build to the core); the server's echo of the own last build is never played, so a denied build still swings
- [x] backlog (B-SZ7D6AW2VY3772TZ): a mod doll's first-person clearance is proven only for the base doll, by test; a doll whose unhidden body comes nearer the eye than `FIRST_PERSON_CLEARANCE_METRES` loads unchallenged
- [x] backlog (B-ZOND2E2NNMDZ3CSW, filed before; this unit's notes added there): hiding the own head belongs to the eye pass only, once slice 10's flashlight casts shadows from a light inside the head (DESIGN §4)
- [x] backlog (owner's call, sheet drive-calls/2026-12-10-first-person, strike-up): a strike aimed steeply up crosses the eye (0.0014 m at 85 degrees, inside the clearance from 30 degrees up); how it is seen from the eyes is the owner's call
- [x] backlog (B-4MBROETX27KVWG7W): the windowed client's `--eyes PATH` shot is timed by the window's clock (150-250 ms after a scripted build); the headless client could draw the own body from its eyes instead, deterministic by tick, once it draws actors
- [x] perf (recorded in D-AU2CCJZVZMBZ6TH4's test ref; no record of its own): core/tests/first_person.rs runs 52688 pumps in about 5 s on deb15 under load 5 (opt-level 2): faces are measured exactly only within 0.25 m of the eye, culled by bounding spheres of each bone and of patches of 32 of its faces; without the cull the face measure took 28-30 s. Gap: a null eye now draws the own row whole, one more doll in every connected run without an eye (its CPU pump, `core/src/actors/table.rs#pump`, and its GPU draw), so frame and actor baselines taken before e23a2c42 shift and are not like-for-like; not measured here, carried by avatar step 7 (own-body fill)

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 own row, nullable eye, anchor, collapse, own strike at the click, near-corner check at load and the sweep test
- 2026-12-10 windowed --eyes PATH shot from the own eyes, first-person scenario and its shots
- 2026-12-10 review fixes: the sweep measures faces, the strike exemption is named and pinned, a stale first-person handle is refused
- 2026-12-10 the sweep culls faces by bone and patch spheres against a 0.25 m margin: 5 s, its findings unchanged
- 2026-12-10 merged main (task/kit): the server tests' others_wielded passes no eye and leaves the own row out
- 2026-12-10 phase execute → finalize
