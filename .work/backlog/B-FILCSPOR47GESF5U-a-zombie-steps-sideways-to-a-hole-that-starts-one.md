---
created: 2026-12-26
---

# B-FILCSPOR47GESF5U A zombie steps sideways to a hole that starts one block up

## Why
A zombie beside a doorway or a breach whose lowest block still stands does not step sideways to it, though it could step over that block: the door's rule asks for an opening free from the feet up. It goes on hitting the wall beside the hole. One that meets the hole head-on steps over it.

## Done-when
- A pack beside a wall with a hole that starts one block up goes in through it, within the time the owner set for a door.
- The door courses of today keep their times.

## Notes
Seen in the review of the new ground (2026-12-26); main has it too. The rule is `Span` in server/src/spacing/door.rs. A lintel over neighbouring columns has to leave room for one body at one height.
