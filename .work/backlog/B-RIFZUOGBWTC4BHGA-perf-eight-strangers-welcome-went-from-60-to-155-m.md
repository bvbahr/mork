---
created: 2026-12-08
---

# B-RIFZUOGBWTC4BHGA Perf: eight strangers' welcome went from 60 to 155 ms after dig merged

## Why
Eight strangers' welcome on rob1 went from about 60 ms to 121-155 ms after main with dig merged into slice identity; known players stayed at about 34 ms. The cause was not found, and the join budget (5 s) hides it.

## Notes
perf. Measured by server/tests/world.rs's join test through scripts/world.sh. Bisect between the identity branch at afb177c and the merge 19fa120.
- Re-measure on main before bisecting: the handshake and the server's join path have changed since 19fa120. Drop the item if the welcome is back near 60 ms.
