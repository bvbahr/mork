---
created: 2026-12-18
---

# B-G3FYYWWTRAUQ6AI5 A replacement seen while joining is told as a timeout and offers Retry

## Why
Review 68 finding 1 (medium, verified): the core queues Connected and then Replaced, and capi can apply both before `visit_step` runs. `client/src/visit.c` sets the replaced cause only in VISIT_LISTEN and VISIT_LEAVE, so a replacement seen while joining waits out the deadline, is told as a timeout, and offers Retry, which can take the character back. That breaks the quit-only ruling on replacement.

## Done-when
- The visit recognises the replaced state while joining, with one classification of the cause.
- A client check covers a first post-welcome view that is already Replaced, and asserts the replacement screen with no Retry.

## Notes
TODO
