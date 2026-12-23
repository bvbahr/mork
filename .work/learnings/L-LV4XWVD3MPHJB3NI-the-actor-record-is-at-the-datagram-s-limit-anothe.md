---
date: 2026-12-10
read_if:
  - adding a field to the actor record, or changing MAX_ACTORS or the datagram size
refs:
  - core/src/protocol.rs#MAX_ACTORS
  - core/src/protocol.rs#MAX_PART_ACTORS
---

# L-LV4XWVD3MPHJB3NI The actor record is bounded by part capacity and the told budget: another actor byte costs both, and needs a decision

## Observation
History: with task/action's last build and night's wielded item, the actor record filled the one actors datagram so that MAX_ACTORS sat exactly at the floor its assert held (eight players and the mobs around them), and one more byte failed the build. The flags byte is full too: grounded, the movement mode and the incarnation take 1 + 2 + 5 bits (D-WVI7RZ4E2DOVIKAN).

Since the told wire (D-PLHL4VJV6T22U665) that floor no longer breaks the build: a tick's actors travel in parts, part zero with its own capacity (it carries the header with the pilot's held intent and placement generation) and later parts with theirs.

## Why it matters
A byte more per actor raises the charge of every actor told, and so can shrink what a part holds (`MAX_ACTORS`, `MAX_PART_ACTORS`), can raise the parts a tick needs (the packed workload decides), and spends the per-client byte budget and its reservation on every actor told. A part loses an actor only where its division crosses a boundary: at the bound of 1,150 bytes, a 66-byte part-zero header and a 12-byte later one (`core/src/protocol.rs` states them as they are now), a record of 36 bytes fits part zero 30 times and later parts 31, and one of 37 only 29 and 30, under the floor the build asserts. So it needs a decision against the told wire's capacity and budget bounds, not a re-pin. A field in part zero's header costs part zero alone. Plans written before task/action (the night slice's) counted the record smaller.
