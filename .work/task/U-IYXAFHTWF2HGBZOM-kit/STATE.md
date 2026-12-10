---
phase: execute
parent: U-UPRHFJO5K7EPJW3G
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - 'the spawn kit comes from content (items.json in mork.chemical-lights, the kit in mork.deadvox''s composition): a new or replaced character''s kit row is the spawn kit with the glowstick wielded first; a character taken up again keeps both (characters.rs unit tests and night.rs''s spawn-kit, reconnect and replacement tests)'
  - 'every client sees each actor''s wielded item: the wire half of every_client_sees_the_glowstick_wielded passes, and capi''s actor rows and MorkPlayer carry it'
  - 'content tests: refusals with their detail; names and kit_slots move the structural identity, light values and the spawn kit only the full digest; round trips'
  - kits are plain data in the server's block, no allocation in steady ticks (allocation.rs with the kit table); CI green on linux and windows
  - 'the perf line: the server block''s bytes and the actors datagram before and after, the steady send rate on the reference machine; terrain''s GPU p99 measured interleaved with main on rob1''s Radeon as task 1''s was, staying within its 7 ms share'
---

# task/kit

## Purpose
Night task 2 (slice/night PLAN.md, '2. kit'), the tracer's second step: a spawn kit from content with the glowstick wielded and seen by every client

## Scope
In: items.json (item kinds with a carried light, kit_slots, spawn_kit) in the shared content, mork.chemical-lights' glowstick and
mork.deadvox's spawn kit; the server's kit table in its block, written whole when a character is made or replaced, kept when it is
taken up again; `ActorWire.wielded` told every frame; capi's actor rows (`MorkActorsView.wielded`) and `MorkPlayer.wielded`.
Out: drawing the glowstick and its light (night task 3, the light slots); changing hands or kits (task 4); cone lights (task 6:
`LightShape` holds only `point` until the engine can honour a cone, so content cannot hold a light the engine ignores).

## Context & constraints
Branched from task/action (ACTOR record 35 B there, unmerged), main merged in. The actor record goes 35 → 36 B, so `MAX_ACTORS`
goes 32 → 31, exactly at the `>= 31` assert (protocol.rs): no headroom for another actor byte. Items are numbered by sorted key
from 1, 0 the empty hand (D-KXNRJ3JUHPPXMNEZ). Static allocation (D-PSG42SGCEEZ762OS): kits are sized at start from
`capacity.characters × (kit_slots + 1)`. Budgets are the owner's: terrain must stay within its 7 ms GPU share on rob1.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Code and tests are in. Next: the steady send rate and terrain's GPU p99 on rob1, interleaved with main as task 1 did; then
`mise run check` and the full `mise run test`.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- spawn kit: characters.rs `a_new_character_has_the_spawn_kit_with_its_first_slot_wielded`,
  `a_character_taken_up_again_keeps_its_kit_and_its_hand`, `a_character_put_in_the_place_of_another_starts_with_the_spawn_kit_and_its_first_slot_wielded`;
  night.rs `a_new_character_spawns_with_the_kit_and_its_first_slot_wielded`, `a_character_taken_up_again_keeps_its_kit_and_hand`,
  `a_replaced_character_starts_with_the_spawn_kit`: pass (deb15).
- wire: night.rs `every_client_sees_the_glowstick_wielded` (the watcher's `MorkActorsView.wielded` rows and the carrier's
  `MorkPlayer.wielded`), protocol `an_actor_s_wielded_item_is_its_last_byte_and_any_byte_decodes`, capi remotes tests (both
  tables' rows across a stream and a reused id), server actors `an_actor_is_told_wielding_its_item_and_spawns_empty_handed`: pass.
- content: items/tests.rs (refusals with key and value, numbering from 1, unknown shape/field/missing light refused);
  tools/content identity.rs (item light level, colour, light, spawn kit keep the structural identity; an added item and
  kit_slots move it): pass. Golden pin re-pinned to 9_552_005_465_940_315_638.
- kits in the block: block.rs `the_kits_slots_change_the_declared_bytes_by_a_byte_a_character_each_and_the_block_follows_them`;
  allocation.rs (5 tests, the seat-reusing join writes a kit row): pass.
- bytes: base set's server block 34,481,620 → 34,482,900 B (+1,280 = 256 characters × (4 slots + hand)); an actor 35 → 36 B,
  a full actors datagram 1,146 (26 + 32 × 35) → 1,142 B (26 + 31 × 36).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 main merged in; items content, the kit table and the wielded byte on the wire, with their tests
