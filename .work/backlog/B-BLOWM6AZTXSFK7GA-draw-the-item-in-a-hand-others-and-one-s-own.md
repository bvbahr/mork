---
created: 2026-12-22
---

# B-BLOWM6AZTXSFK7GA Draw the item in a hand, others' and one's own

## Why
The core fills in the item each actor holds, and no client draws it; and the own figure is never told its own, as `Remotes::tell` returns before it. So nobody sees what another player carries.

## Done-when
- Another player is seen with what they hold, and the own figure holds it where the own figure is drawn; or the owner rules it waits for the own models.

## Notes
From slice/widen, 2026-12-22.
