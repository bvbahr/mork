---
status: accepted
importance: structural
date: 2026-12-15
read_if:
  - changing what a character keeps between sessions
  - a grant that changes while players are away
refs:
  - server/src/characters.rs#state
  - server/src/actors.rs#rejoin_state
  - server/src/sim.rs#admit
---

# D-O6BDOCIVQ4Z5N5CU A character re-enters walking at every join; its movement mode is not kept

## Context
A character keeps its position and facing between sessions (`server/src/characters.rs`). With movement modes, its mode at the leave could be kept too.

## Decision
A character re-enters walking at every join; the mode is not part of what a character keeps.

## Why
- The grant can change between sessions (a server moved to the playtest set, an admin list edited); a kept flight would outrun a grant withdrawn meanwhile.
- Every join starts from one known mode, the one every kind has, so the welcome's admissions are the only word on what the player may switch to.

## Consequences
A player who left flying or in noclip comes back walking, and falls if left in clear air. Noclip's waiting leave (D-U27KAWA2SGFCIHHV) does not cross sessions: the pilot's ask is reset at the join. A character whose box overlaps solid voxels, whether left there in noclip or built over while away, stands on its column's highest clear standing place, facing as it did, whatever its grant (the owner's ruling, 2026-12-15). Where the column has no such place, the new ground tries the columns beside it, up to 2.5 m each way (`server/src/actors.rs#rejoin_state_faceted`), and only then leaves it walking at its saved position (the owner's ruling, 2027-01-02): fewer come back stuck. The price is known: the place found may be on another floor or in another room, so somebody can arrange to get through a wall that way, which a lock on a room has to reckon with. The old ground keeps to the one column until it goes.
