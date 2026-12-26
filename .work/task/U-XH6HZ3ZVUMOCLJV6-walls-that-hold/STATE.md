---
phase: finalize
parent: U-X66PFEM7EX3253ZX
owner:
  - BR
  - claude
created: 2026-12-25
success_criteria:
  - The game's zombie never damages brick, concrete or stone, however many hits; it breaks wood, glass, lamp, ladder, dirt and grass. A content test says so block by block
  - A pack at a closed wooden wall comes through to the player behind it; at the same wall of brick no block is damaged, and those that no longer see or hear the player give up after their kind's give_up_s
  - B256 and the besieged R256 keep walls that give way, of the same hits as before, and hold their limits
  - The owner sees wood give way and brick hold on a stage
---

# task/walls-that-hold

## Purpose
What a wall is made of decides whether it stops an ordinary horde. The owner, 2026-12-25: "brick walls damage resistance should be high enough that ordinary zombies can't break it. Wooden walls should have just low enough for ordinary zombies to break it".

## Scope
In: the toughness of the base set's blocks, a wooden block, and the tests and runs that stood on brick giving way.
Out: how buildings are laid out and what they are built of (slice/buildings), how wood is to look (task/wall-finish), a choice of blocks in the player's hand, zombies strong enough for brick.

## Context & constraints
- The zombie's strength is 10, and a hit damages only what has a lower threshold. So brick goes above 10 and wood just under it. Wood takes the hits brick took, eight.
- **Two readings of the lead's, for the owner to confirm on the stage.** Concrete and stone are harder than brick today and stay so, hence they hold too. What a player places is wood and no longer brick: there is one such block, and of brick anybody could wall themselves in for good.
- What follows from it: an upper floor of concrete can no longer be broken from under a player, as every building has today. Floors of wood are slice/buildings' to lay.
- The numbers are tunable and refuse no save; the new block does, once.
- The rule and its reasons are D-SZX7757CNX3HFAQY, in place of the one by which every actor broke everything.

## Next
Closed with the owner's answers of 2026-12-26.

## Evidence
- 963864170, 2026-12-26: the counted suite run takes 140 s of 158, check and analysis pass. The siege of 256 at walls of wood on the reference machine: tick p99 5,631 µs of 8,000, no missed tick, no check failed (5,440 at brick before). The review ended in MERGE with two low findings, both mended (the shelf's briefs/walls-that-hold-review-result.md).
- 03c1a6ad3: check 27 s, analysis 29 s, the counted suite on deb19 134 s of 158 (others 3.4 %).
- rob1, rings of wood: B256 at 963864170 5,631 µs p99 of 8,000 and no missed tick; besieged R256 at 03c1a6ad3 429 kbit/s of 500 (worst reckoned 482), no skipped tick, no datagram dropped, 248 hunting throughout, 43 to 66 breaks a fifth, no check failed.
- The one hunter 'inside a wall' of the besieged run at 963864170 was the check's rounding: of 209,600 readings of 64 zombies breaking through four walls no body was deeper than 0.9943 mm (the sim allows 1), 31 were told a hair past it, and none past it by a step of the wire, which the check now allows for.
- The stage, 2026-12-26 (03c1a6ad3, a wall in thirds of wood, brick and concrete before a pack of eight): in the simulated run all eight are through the wood in 20.8 to 30.0 s, and brick and concrete hold for the whole 90 s. Watched in the real client: the wood cracks and the pack comes through, the brick is whole after 28 s of hits. On main as ed42605da.
- The owner, 2026-12-26 (sheet drive-calls/2026-12-26-open-questions on the shelf, walls = all-right): wood breaks and brick holds, concrete and stone hold too, and players place wood. The last criterion holds.

## Harvest
- [x] decision: a block gives way to whoever is strong enough for it, and an ordinary zombie is not strong enough for brick (D-SZX7757CNX3HFAQY)
- [x] perf: the siege of 256 at walls of wood takes 5.63 of 8 ms at p99 and the besieged download 429 of 500 kbit/s on the reference machine; no gap left
