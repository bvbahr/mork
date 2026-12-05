---
created: 2026-12-05
---

# B-U2WTGVEDMFAGFFVG Wake only the answered editor at the edit desk

## Why
The desk's condition variable wakes every waiting editor at each reply, so many editors starve it (L-V7VXVJ6B552HKA7J), and a server with many players building at once would see it.

## Notes
- Wake only the editor whose request was answered, or hand replies through per-request slots.
- Measure with 32 editor threads against 4 before and after.
