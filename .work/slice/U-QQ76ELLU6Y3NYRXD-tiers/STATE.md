---
phase: initialize
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - claude
created: 2026-12-22
success_criteria:
  - With L512 (504 zombie_1 and 8 players at four sites), the measured world scenario on the reference machine holds the server's tick CPU p99 at most 8 ms; R128's concentrated tick, moved here from slice 1, holds the same bound; P256's pursuit holds it with its edit burst laying walls across the pursuers' routes, and the run shows route rebuilds
  - 'A mob beyond the players'' 16 m reach moves instead of freezing, and its promotion to the full tier passes the support and clearance checks against held blocks: a module test covers a top over a cave, a non-solid opaque top and a gap too low for zombie_1, and the scenario counts promotions moved or held back'
  - Tiers, staggering and the walkability graph's regions follow tick, id and position only and replay identically on the same build; regions are sized at freeze with a saturated fixture, allocate nothing in steady ticks and ship with their first consumer
  - With R256, concentrated and spread, the busiest of eight concurrent full-view clients holds 500 kbit/s
---

# slice/tiers

## Purpose
A horde the size the game needs lives on the server without slowing the tick: 512 live actors, 504 zombies and eight players, the zombies near a player at full care, the others cheaper, and none frozen because nobody stands close (horde PLAN.md, slice 5 and its workload table).

## Scope
In: where the server's tick goes with a horde near players, attributed first; the reduced tier and its promotion; staggered or cached perception; the graph's regions with their first consumer; the scale gates L512, P256 and R256, and R128's tick.
Out: abstract hordes and their catch-up (slice 6), predicting mobs (slice 7), bashing (survival-loop), what a client draws.

## Context & constraints
- The tick is over its 8 ms already with 32 hunters, and 128 cost about the same, so the horde's count is likely not what leads it (B-IZCKTFB64LTVZQRD). Tiers designed before that is known would save on the wrong thing.
- A step stays deterministic and the same for every actor (D-276Z5EFVMZJ73CIW, D-PEN2IMC2LDAPWBO2); pools are sized at freeze (D-PSG42SGCEEZ762OS).
- The sim's blocks and its column tops are held only for the chunks and columns within 16 m of players (`server/src/residency.rs#column_tops` gives none for a column that is not held). Tops for the columns beyond are the reduced tier's to hold, so DESIGN.md sizes and prices them, and they propose places without proving them.
- Regions carried from flow have two open findings to resolve before they start (horde PLAN.md, section 5).


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Attribute the tick on the reference machine, by stage and by cause; then the design from what leads it.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
