---
phase: execute
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - claude
created: 2026-12-26
success_criteria:
  - On the reference machine a client whose server tells it 256 actors in the near framing (half of them within 20 m, D-VP6ESNZQGZGOZOFU) holds D-CBCY4M2MH23FPM7A's frame by day, and at night with a glowstick and a flashlight carried in view
  - Two clients play against a horde at night, with the far tier and folded hordes beyond
  - The whole load scenario holds every limit on the code this slice ends on
  - The owner has played it with a second player, and what they said and the figures are recorded
---

# slice/horde-night

## Purpose
Two players against a horde at night, with everything the milestone built working together, and the milestone's figures taken on it.

## Scope
In: a night two players can play now, the frame of a horde the server tells at the density the owner settled, the milestone's figures on the code that ends it, and the owner's verdict.
Out: harm in either direction between players and zombies (survival-loop's), a horde denser than the near framing (a new question to the owner by D-VP6ESNZQGZGOZOFU), the new ground and the new zombie (they take the night over when they come to main).

## Context & constraints
- When the slice began, every night run of a crowd drew the client's own crowd, and the one run of a crowd the server tells was `crowd-d128-told`, by day, seen from 52 m. The near horde told by day and by night is on main since 5fc980b6a.
- A told horde that hunts a standing player closes in to arm's length, which is denser than the near framing. Whether that holds the actors' 4 ms is B-P7NVUMM65PAO6QLC's to measure, and the owner's to rule on if it does not.
- A client plays sets of 256 actors at most, players and zombies together (D-PAK4L33SHA4XJCYR). The frame's D256 is 254 zombies and two players, as the milestone's workloads have it; the night to play keeps eight seats.

## Next
The nights to play and to measure are on main (20fad1144, 901c445d, 5fc980b6a), and every full run of the load scenario judges the two told runs (9ef265077). What is left:
1. The owner plays the night with a second player on a demo server, and says what they found.
2. It goes to main with the new ground, whose branch holds the new zombie and the scenario's part at arm's length.

## Evidence
- Step 1, the night to play: the set `demo-horde-night`, merged as 20fad1144, main's CI run 52027038814. The layout tests hold it as they hold demo-hordes. Two reviews: the first's findings are mended; the second found that the texts promised a horde at a home walked to at once, which is false, and they were rewritten to what was measured.
- What a player of the night meets, measured on 2026-12-27 with a module test that is not kept, 16 seeds a row, ten minutes from the join, the first zombie within 20 m. A round past the homes: every time, after 35 s at most on a server just started, and on one up for 30 minutes or two hours within two minutes in 28 of 32, 201 s at worst. Standing where one joins: 11 and 12 of 16 in two runs on a fresh server, 9 of 16 on one up for 30 minutes. Straight to one home at once: 7 and 8 of 16, the home empty on arrival each time, since no zombie comes out near a player.
- Seven other layouts were measured the same way (six or eight smaller hordes, homes at 60 to 90 m, roams of 40 to 115 m). None gave a player who stands still a zombie within five minutes in more than 10 of 16 nights, so the plan's four hordes at 75 m stay. Six hordes of 40 at 75 m, roaming 90 m, came nearest to better: 18 of 32 against 13. They are the first to try if the owner finds the night too quiet.
- Where zombies come into view in the crossing test, since review 99:2 (ec04f7176): at 91 m or more on a clean link; on the lossy one at 88 m or more, with at most two client ticks under 91 m. One flight each on 2026-12-27: 352 came into view on either link, the nearest at 95.67 m clean and 92.86 m lossy, none under 91 m. The two ticks make the lossy flight a weaker witness: by estimate a fault that adds one 15-tick interval is caught in about three flights of four, and a smaller delay may pass.
- Step 3, the horde at arm's length: merged as 901c445d. Actors and upload at p99 on rob1, 4 ms allowed: 7.21 before, 4.97 to 5.04 with nearest first (four runs), 2.10 to 2.13 with nearest first and the coarser zombie that stands in for the new one (three runs of a trial that is not on main).
- Step 2, the frame of a horde the server tells in the near framing: merged as 5fc980b6a. On rob1 at 40b1b4b64 (the merged code differs from it in two comments), 256 actors, p99 of three runs each. By day: 9.79 to 9.85 ms of GPU for the frame (14 allowed), 3.70 to 3.80 for the actors (4). At night with a glowstick and a flashlight carried in view: 10.58 to 10.67 and 3.76 to 3.77. All seven runs, the client's own crowd among them: 2.24 to 2.46 ms of the client's time for a frame (8) and at most 1.38 ms for its slowest system (3). So the first criterion holds; the actors by day have 5 % to spare. The GPU's memory can't be read on rob1. The client's own crowd by the same light, one run, took 10.75 ms for the frame and 3.06 for the actors, over dearer terrain (6.4 ms against 5.7), so the runs compare the actors and not the ground. Figures: gpc21:/opt/coding/share/mork/briefs/told-horde-frame-figures.txt.
- Step 2, the two told runs in the load scenario: merged as 9ef265077. The first run with all ten parts passes on rob1, 20261227T040736Z-scenarios, at bfce4dd60, whose code is the merged one, and is the anchor now. Told, the actors take 3.70 ms by day and 3.73 at night of their 4, and a frame's interval at p99 is 10.6 and 11.4 ms. Against the anchor of 23 December none of the 171 judged figures they share rose by more than 9 per cent of its limit. The server's worst tick reads 4.48 ms of 8 where that anchor's was 2.46: it is the pursuit's (`p256.burst`), a phase that anchor did not have. One run, so it says nothing of the spread.
- Step 3, the horde at arm's length with the new zombie, on the new ground: `new-ground-d256-night-lit` on rob1 at 77982174c, 2026-12-30, 0.5 % of the CPU taken by others: actors and upload 3.09 ms of 4 at p99, the graphics card's whole frame 6.78 of 14, the client's own time for a frame 3.2 of 8, the server's tick 3.5 of 8, exit 0. Seen twice before at 2.88 and 2.91 for the actors alone (zombie-cost/in-game.md on the shelf). It is the load scenario's last part since then.
- Step 4, the whole load scenario with all eleven parts on rob1 at 507250ae8, 2026-12-30 (`20261230T003552Z-scenarios` in the shelf's store): passed, at most 0.8 % of the CPU taken by others in any part, all 20 budgets held. Worst tick p99 4.35 ms of 8 (the pursuit's burst), actors and upload 3.09 of 4 (this night at arm's length), GPU p99 9.09 of 14, a frame's own time 3.2 of 8, edits beside a horde 496 of 500 kbit/s, the tightest. It has no anchor of its setup yet, so nothing is compared.

## Harvest
- [x] backlog: the comment on `EDGE_MIN_DISTANCE_IMPAIRED_M` (server/tests/support/world/hordes.rs) says that its lower bound hides nothing. A class's word that goes missing on the lossy link alone, after a lost admission, could pass at 89 to 91 m, and the clean flight does not rule that out. Reword it with the next change there. Done with review 99:2 (ec04f7176).
- [ ] learning: with players in view two pictures of a still scene are never the same, since figures idle; a comparison needs a repeat of its own run beside it
- [ ] learning: a carried light of level n reaches n - 1 voxels along the axes, so a glowstick's green lies within 3.5 m of who holds it
- [ ] backlog: a software run over much terrain can meet the visit's 30 s limit on a loaded host; its probe set needs a longer `visit.timeout_ms`
- [ ] backlog: told zombies stand on the land that pierces a laid ground (`MorkSteppedGround`), while the client's own crowd stays on its plane, so the two crowds match only where no land pierces it
