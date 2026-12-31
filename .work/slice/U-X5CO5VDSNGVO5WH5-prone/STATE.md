---
phase: execute
parent: U-PCVPSGR2BQ3ZLP6E
owner:
  - BR
  - claude
created: 2026-12-31
success_criteria:
  - A press of C held lays the player down along the ground beneath them, on flat ground and on slopes of known angle, and a tap and flight keep their keys (D-Q444HUINPIEZKE4O)
  - A prone player crawls on both grounds, predicted by the client as the server steps it, and gets up only where there is room
  - 'Eyes, hit box and what the hordes see are the lying body''s: a hit lands on the body that is drawn, and a second player sees the same pose'
  - 'prone::bench: eight prone players crawl on rough ground among 256 hunters within the tick''s standing budget on the reference machine'
  - The owner has seen the pose in a picture and accepted it
---

# slice/prone

## Purpose
A player can lie down along the ground, crawl and get up, so that they can make themselves small and hard to see. It
is lane B's step B1 of the vehicles milestone, and the first stance beside standing.

## Scope
In: lying down, crawling and getting up on both grounds; the lying body along the slope, for the picture, hits, sight
and light; the key (C held); `prone::bench`.

Out: low gaps, the lower box that collides, and zombies that crawl (part two, DESIGN.md, section 7, on the owner's yes);
crouch (only what must stay open for it); aiming while lying (harm); swimming; making clips.

## Context & constraints
- The owner's answers of 2026-12-31 (sheet `vehicles/prone/prone.ask.json` on the shelf): low gaps are decided after playing
  the first version, so part two waits for that; the body may glide in a still pose while we play among ourselves, and the
  crawl is made before anybody else plays it; **no legs in walls: you can't lie down where a wall is too close behind, and
  turning beside a wall is stopped as well**. DESIGN.md's "it keeps its whole length, at a wall too" gives way to the last one.
- What collides stays the standing box, always. So there is no safe place, no room to ask for and nothing to save.
- What is drawn is what is hit, at a wall too. One function in the core lays the body, for picture, hits, sight, light.
- The shipped player gets `prone` in the last step alone, when all of that is there.
- The base game stands on the ground of blocks and moves to the faceted one soon: it holds on both, and nothing is
  built that only the old one needs.
- The step is shared and replayed: the stance is entered by the step, never by a mode asked for (as climbing is).
- No byte free on the wire (L-ZAUYVHHOCIK5VDFF): mode and action take bits, and the ticks left of a change take seven of
  the pitch's in the two changing modes. The mode's third bit revises D-WVI7RZ4E2DOVIKAN.
- The body along the ground is a function of the state and the ground, with no memory and no easing.
- Having a lying body (`lying`) is apart from lying down by choice (`prone`): harm lays the down and the dead.
- The worst siege stands at 7.5 to 7.8 of 8 ms on the reference machine: nothing may be added for each hunter.
- There is one lying pose for the player and no crawl clip.
- Beside it: harm (U-72XKQ56JVQXS6L3Q), the moving zombie (U-47SFLRCQGVHL33H7), air and sun (U-SIESWGBNCHR277AI).
  DESIGN.md ends with where they meet.

## Next
Step 1 is in its gate, then it merges; nothing shipped can lie down by it. Beside it the planner works the owner's answer about walls into the design (`vehicles/prone/walls.md` on the shelf), for a step of its own before the body's. For step 3: a blow sent just as a getting up ends may miss its own swing on the screen, as the gate goes by the pose last published (`Predictor::lies_by`, astra, low); the blow itself lands.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Step 1, the stance, is built on task/prone (0baea6714, 2026-12-31): 3,284 tests of core, capi and server on both views, 330 of the harness, the client's 48,630 checks. Each new test was seen to fail on a planted break. Not reviewed yet, not merged.
- astra reviewed step 1 (`vehicles/prone/step-1-review-astra.md` on the shelf: four medium, two low), and all are mended in one round (4d9367843 to 50dca8ea4, 2026-12-31); its verification says it may merge (`step-1-verify-astra.md`). A change may last 128 ticks; a step is heard by its speed, lying or not; a pitch is compared on the short grid only where it came from a change's word.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
