---
phase: finalize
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
Branched from task/action, main merged in after task/action landed (the actor record 35 B on main then). The actor record goes 35 → 36 B, so `MAX_ACTORS`
goes 32 → 31, exactly at the `>= 31` assert (protocol.rs): no headroom for another actor byte. Items are numbered by sorted key
from 1, 0 the empty hand (D-KXNRJ3JUHPPXMNEZ). Static allocation (D-PSG42SGCEEZ762OS): kits are sized at start from
`capacity.characters × (kit_slots + 1)`. Budgets are the owner's: terrain must stay within its 7 ms GPU share on rob1.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Measured and merged with main (d96ff35f). Next: the lead's CI run on linux and windows, review, merge.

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
- Terrain's GPU cost, interleaved as task 1's (frame runs, `mise run deploy U-IYXAFHTWF2HGBZOM frame`, rob1's Radeon,
  powersave), order main, branch, branch, main, main, branch, branch, main, main, branch; pairs 1–2 … 9–10. main e90a86e7
  (the main task/kit merged first) against task/kit 6e61d27a (task/action's tip, that main and kit). All ten valid
  (other processes 0.4–1.0 % of the CPU), none void. Terrain GPU p99 in µs (bins' lower edges):

  | pair | main | branch | Δ p99 |
  |---|---|---|---|
  | runs 1–2 | 5568 | 5440 | −128 |
  | runs 3–4 | 5440 | 5440 | 0 |
  | runs 5–6 | 5568 | 4864 | −704 |
  | runs 7–8 | 5376 | 5184 | −192 |
  | runs 9–10 | 5376 | 4928 | −448 |

  Mean Δ −294 µs, range −704 to 0; the branch's highest terrain p99 5440 µs, inside its 7 ms share. Frame GPU p99:
  main 7808–8192, branch 7552–7936 µs. Logs: the scratchpad's U-IYXAFHTWF2HGBZOM/ab-*.txt and
  $MORK_OUT/deploy/U-IYXAFHTWF2HGBZOM-*/frame.
- Steady send rate (the same runs, one client, 20 s): main 1,915,909–1,943,500 B (mean 1,927,951, 771 kbit/s), branch
  1,905,834–1,947,637 B (mean 1,923,290, 769 kbit/s): the +1 B an actor a frame is inside run-to-run spread.
- main 81b2c6dd (task/action at f828c217, hud-look, budget-labels) merged at d96ff35f: no conflict.
- Suite on deb15 after the merge (load average about 11 on 8 cores from other agents): `mise run check` green; `mise run
  test` twice, 650 of 651 Rust tests passed each time, world `a_join_among_seven_idle_players_misses_no_tick` aborting at
  its 20 s step limit ("the view distance did not open", 23 s) both times, and passing alone (10.8 s); the steps after the
  Rust tests, run by hand in the suite's order (doc tests, client/unit/ui linux, ui analyze, the window steps, asan): pass.
- Review (fallback reviewer, pi timing out on this host): no Must or Should; five nits. Fixed: pack comments no longer copy values, Context's stale line, the LightShape line filed as backlog for night task 6. Accepted: kit_slots or level past a byte are refused by the JSON parser naming value and position but not key (still refused, not defaulted). For the lead on main: the night DESIGN's actor-byte lines.
- Merged to main as a2437ca4. Full suite on the merged tree: 650 of 651 rust tests; the one failure a_join_among_seven_idle_players_misses_no_tick at load 12 (B-LCRKFUSRH743OFQ5), passed alone.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision (D-P4LVRTC4GUFM4IHU): a character's kit is a plain-data row in the server's block, `characters × (kit_slots + 1)` bytes, written
  whole from the spawn kit when a character is made or replaced, kept when taken up again (text: the lead's scratchpad,
  U-IYXAFHTWF2HGBZOM/decision-kit-table.md)
  perf: base set's server block +1,280 B (34,481,620 → 34,482,900); no allocation in steady ticks (allocation.rs)
- [x] learning (L-LV4XWVD3MPHJB3NI): the actor record is at the datagram's limit: 36 B, MAX_ACTORS 31 = the assert's floor; another actor
  byte needs a decision, not a re-pin; slice/night DESIGN's 32 → 33 B / 35 → 34 predates task/action's bytes
  (text: U-IYXAFHTWF2HGBZOM/learning-actor-bytes-at-limit.md)
  perf: actor 35 → 36 B, full actors datagram 1,146 → 1,142 B, send rate 771 → 769 kbit/s (spread); terrain GPU p99
  mean Δ −0.29 ms, highest 5.44 of 7 ms
- [x] backlog (B-7HLZBAHHXMOUANL6, night task 6: add `Cone` and its range bound): `LightShape` holds only `point`: DESIGN's cone waits for night task 6, so content cannot hold a light the
  engine would ignore; task 6 adds the variant and its range bound
  perf: none (content only)

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 main merged in; items content, the kit table and the wielded byte on the wire, with their tests
- 2026-12-10 terrain measured interleaved with main on rob1 (ten runs, within its share); main merged again after task/action
- 2026-12-10 phase execute → finalize
