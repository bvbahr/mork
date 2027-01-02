---
phase: execute
parent: U-PCVPSGR2BQ3ZLP6E
owner:
  - BR
  - claude
created: 2026-12-31
success_criteria:
  - A press of C held lays the player down along the ground beneath them, on flat ground and on slopes of known angle, and a tap and flight keep their keys (D-Q444HUINPIEZKE4O)
  - A prone player crawls on both grounds, predicted by the client as the server steps it, wherever they could stand and their legs have room, and can get up at any time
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
  turning beside a wall is stopped as well**. `WALLS.md` is the design for the last one.
- What collides stays the standing box, always. So there is no safe place and nothing to save, and room is asked for the
  legs alone.
- What is drawn is what is hit. One function in the core lays the body, for picture, hits, sight, light.
- The shipped player gets `prone` in the last step alone, when all of that is there.
- The base game stands on the ground of blocks and moves to the faceted one soon: it holds on both, and nothing is
  built that only the old one needs.
- The step is shared and replayed: the stance is entered by the step, never by a mode asked for (as climbing is).
- No byte free on the wire (L-ZAUYVHHOCIK5VDFF): mode and action take bits, and the ticks left of a change take seven of
  the pitch's in the two changing modes. D-WVI7RZ4E2DOVIKAN has both.
- The body along the ground is a function of the state and the ground, with no memory and no easing.
- Having a lying body (`lying`) is apart from lying down by choice (`prone`): harm lays the down and the dead.
- The worst siege stands at 7.5 to 7.8 of 8 ms on the reference machine: nothing may be added for each hunter.
- There is one lying pose for the player and no crawl clip.
- Beside it: harm (U-72XKQ56JVQXS6L3Q), the moving zombie (U-47SFLRCQGVHL33H7), air and sun (U-SIESWGBNCHR277AI).
  DESIGN.md ends with where they meet.

## Next
Stopped in Rust: the owner lets only the new ground be finished there (2027-01-02, `blood/port-start/port-start.ask.json` on the shelf). Steps 2 to 4 are built in Blood, by milestone/blood's plan, and step 1 is ported as main has it.

Step 2 of PLAN.md, no legs in walls, by `WALLS.md`. Its code gets the normal review; the design had two rounds with astra, and what the second left open was mended and tried by brute force on `trial/prone-walls` (0c2097039, never merged). Open until step 2 has run: whether eight who flick round on strewn ground fit beside the worst siege. Step 3 is graphical and settles how a sight point learns its ground; mork-looks-2 is told before it starts. For step 4: a blow sent just as a getting up ends may miss its own swing on the screen, as the gate goes by the pose last published (`Predictor::lies_by`, astra, low); the blow itself lands.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Step 1, the stance, is built on task/prone (0baea6714, 2026-12-31): 3,284 tests of core, capi and server on both views, 330 of the harness, the client's 48,630 checks. Each new test was seen to fail on a planted break. Not reviewed yet, not merged.
- astra reviewed step 1 (`vehicles/prone/step-1-review-astra.md` on the shelf: four medium, two low), and all are mended in one round (4d9367843 to 50dca8ea4, 2026-12-31); its verification says it may merge (`step-1-verify-astra.md`). A change may last 128 ticks; a step is heard by its speed, lying or not; a pitch is compared on the short grid only where it came from a change's word.
- Step 1 is on main (55e584db5, 2026-12-31). Its gate at d780ea362: the whole suite on deb19, 3,699 tests in 150 of 158 s; CI run 52967217131, whose linux job went over the check's 60 s on a slow runner with every step passed and was green when run again (B-PXFAOHBA47WNWTTF); the load scenario on rob1 (`20261231T132138Z-scenarios`) within every budget, the dearest tick 4.35 of 8 ms as before. One figure is dearer than in the seven runs before: the reduced tier in `hunt128`, 8.2 µs a tick where it was 5.8 to 6.6. The scene's whole tick is as it was (2.43 ms at p99). The cause isn't known: its hunters turned more often than in any of those runs, but an earlier run with about as many ground reads was among the cheapest.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
