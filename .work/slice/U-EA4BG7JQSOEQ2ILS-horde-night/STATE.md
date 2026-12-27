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
- Every night run of a crowd draws the client's own crowd today. The one run of a crowd the server tells is `crowd-d128-told`, by day, seen from 52 m.
- A told horde that hunts a standing player closes in to arm's length, which is denser than the near framing. Whether that holds the actors' 4 ms is B-P7NVUMM65PAO6QLC's to measure, and the owner's to rule on if it does not.
- A client plays sets of 256 actors at most, players and zombies together (D-PAK4L33SHA4XJCYR). The frame's D256 is 254 zombies and two players, as the milestone's workloads have it; the night to play keeps eight seats.

## Next
Step 1 and step 3's bench are on main (901c445d); the bench is over its 4 ms until the new zombie comes (B-P7NVUMM65PAO6QLC). Step 2, the frame of a told horde in the near framing, is being built on task/told-horde-frame (brief briefs/told-horde-frame.md on the shelf) and takes its series on the reference machine itself. The owner plays the night with a second player on a demo server.

## Evidence
- Step 1, the night to play: the set `demo-horde-night`, merged as 20fad1144, main's CI run 52027038814. The layout tests hold it as they hold demo-hordes. Two reviews: the first's findings are mended; the second found that the texts promised a horde at a home walked to at once, which is false, and they were rewritten to what was measured.
- What a player of the night meets, measured on 2026-12-27 with a module test that is not kept, 16 seeds a row, ten minutes from the join, the first zombie within 20 m. A round past the homes: every time, after 35 s at most on a server just started, and on one up for 30 minutes or two hours within two minutes in 28 of 32, 201 s at worst. Standing where one joins: 11 and 12 of 16 in two runs on a fresh server, 9 of 16 on one up for 30 minutes. Straight to one home at once: 7 and 8 of 16, the home empty on arrival each time, since no zombie comes out near a player.
- Seven other layouts were measured the same way (six or eight smaller hordes, homes at 60 to 90 m, roams of 40 to 115 m). None gave a player who stands still a zombie within five minutes in more than 10 of 16 nights, so the plan's four hordes at 75 m stay. Six hordes of 40 at 75 m, roaming 90 m, came nearest to better: 18 of 32 against 13. They are the first to try if the owner finds the night too quiet.
- Where zombies come into view in the crossing test, since review 99:2 (ec04f7176): at 91 m or more on a clean link; on the lossy one at 88 m or more, with at most two client ticks under 91 m. One flight each on 2026-12-27: 352 came into view on either link, the nearest at 95.67 m clean and 92.86 m lossy, none under 91 m. The two ticks make the lossy flight a weaker witness: by estimate a fault that adds one 15-tick interval is caught in about three flights of four, and a smaller delay may pass.
- Step 3, the horde at arm's length: merged as 901c445d. Actors and upload at p99 on rob1, 4 ms allowed: 7.21 before, 4.97 to 5.04 with nearest first (four runs), 2.10 to 2.13 with nearest first and the coarser zombie that stands in for the new one (three runs of a trial that is not on main).

## Harvest
- [x] backlog: the comment on `EDGE_MIN_DISTANCE_IMPAIRED_M` (server/tests/support/world/hordes.rs) says that its lower bound hides nothing. A class's word that goes missing on the lossy link alone, after a lost admission, could pass at 89 to 91 m, and the clean flight does not rule that out. Reword it with the next change there. Done with review 99:2 (ec04f7176).
