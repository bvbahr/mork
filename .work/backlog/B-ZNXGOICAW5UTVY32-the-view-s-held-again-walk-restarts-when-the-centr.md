---
created: 2026-12-08
priority: '2'
---

# B-ZNXGOICAW5UTVY32 The view distance's held-again walk restarts when the centre moves, starving the outer chunks

## Why
core/src/replica.rs#look_from resets the walk of the view distance (ring and position) each time the centre changes, so a player who keeps moving has the nearest rings looked at again and again while the outer ones wait; far terrain fills late, or not at all, during a long walk.

## Notes
Resume the walk from where it was, offset by the move, or walk the new rings first; a test walking a straight line long enough should show every ring reached.
