---
created: 2026-12-26
---

# B-75QK3F4DMGJOBXGW A player on a ladder's top over an open hatch is out of every zombie's reach

## Why
A player who stands on a ladder's top over an open hatch cannot be reached from below, though the ladder is within a zombie's reach. What a hunter may strike above its head is only what is solid, and a ladder's top bears a body without being solid. Whoever builds a ladder has a safe place against any number of zombies, which the owner's yes to bashing above and below was meant to rule out.

## Done-when
- A pack under a player on a ladder's top over an open hatch breaks the ladder's top and the player falls or has to leave.
- A ladder that nobody stands on is struck from below no more than today.

## Notes
`server/src/sim/states.rs#between`: seen from above a ladder's top already counts as the block that bears the player, so from below it should count the same way. Found by mork-looks-1 in its review of the buildings, 2026-12-25; read in the code, not played.
