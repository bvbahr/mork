---
created: 2026-12-15
priority: '1'
---

# B-W362CNPYXLJNOCTV A character that rejoins inside blocks stands on its column instead of being held fast

## Why
A character re-enters walking at every join (D-O6BDOCIVQ4Z5N5CU), where it was left. One left inside blocks, in noclip or built over while away, comes back walking held fast: the walk's box test finds a solid face in every direction. Noclip makes this easy to reach. Entering it in `fly_through` would break D-O6BDOCIVQ4Z5N5CU's one known mode at every join and outrun a grant withdrawn meanwhile.

## Done-when
- a character whose box overlaps solid voxels at its join is placed standing on its column (`core/src/movement.rs#stand`), whatever the grant, and re-enters walking
- a server scenario's phase leaves a player in noclip inside a wall, rejoins it, and sees it standing on its column with its box clear

## Notes
- Recommended (task/devtools-noclip, U-ORDM2HGJFZNFVCKL, owner item 2): stand it on its column at the join with `movement::stand`, keeping one known mode at every join. The owner's call (needs: owner): a lift moves the player where they did not ask to go, which the same owner judges for leaving noclip in play (D-U27KAWA2SGFCIHHV).
- Ruling (2026-12-15, stand, sheet drive-calls/2026-12-15-horde-and-backlog.ask.json): yes, a character joining inside solid blocks is stood on its column's highest clear standing place and re-enters walking; needs: owner released.
