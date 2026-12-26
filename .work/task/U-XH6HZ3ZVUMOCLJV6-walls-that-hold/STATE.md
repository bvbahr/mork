---
phase: execute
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
- D-T5XZ24HUDQ6WR2KP says that every actor breaks everything. By the owner's word that is no longer so: it is replaced when this merges.

## Next
The gates run once more on 301034046, which mends the review's two findings, and the besieged clients' load runs on the reference machine. It merges after the crowd. Then a stage of wood beside brick for the owner.

## Evidence
- 963864170, 2026-12-26: the counted suite run takes 140 s of 158, check and analysis pass. The siege of 256 at walls of wood on the reference machine: tick p99 5,631 µs of 8,000, no missed tick, no check failed (5,440 at brick before). The review ended in MERGE with two low findings, both mended (the shelf's briefs/walls-that-hold-review-result.md).

## Harvest
- [ ] decision: replaces D-T5XZ24HUDQ6WR2KP: a block gives way to whoever is strong enough for it, and an ordinary zombie is not strong enough for brick
