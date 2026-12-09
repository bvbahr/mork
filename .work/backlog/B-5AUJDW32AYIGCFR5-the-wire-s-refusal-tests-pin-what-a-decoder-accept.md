---
created: 2026-12-09
priority: '3'
---

# B-5AUJDW32AYIGCFR5 The wire's refusal tests pin what a decoder accepts by value

## Why
is_well_formed, pitch_is_valid and VoxelWidth::for_kinds decide which bytes decode, outside PROTOCOL_SOURCES, and protocol.rs's refusal tests name only some of their bounds by value (the pitch test follows MAX_PITCH). Two builds of one digest can then disagree on whether an Announce or an Input is readable; literal bounds in protocol.rs make such a change fail there and move the digest (D-4Y4EBIKXBMFBDA77).

## Notes
- Overarching review 13, finding 1 (Fable-verified). Not by widening PROTOCOL_SOURCES: those files carry much unrelated code, and every comment edit there would decline joins.
- Open by value today: name text (its space case is tested only in announcement.rs), block_kinds' upper bound, the pitch bound.
