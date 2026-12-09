---
phase: execute
parent: U-MXTSFWNDMKIC4E7Y
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - the held content record holds the palette, block colours, worldgen, the habitus table, the identity and the client's resolved build block and crowd kind besides the kinds, all in the content block, its footprint judged against content_block_budget_bytes
  - MorkConfig and MorkSettings lose the fields PLAN step 3 names; mork_core_content returns the borrowed MorkContent; the C client loads its content block from --content before it connects and reads palette, habitus and build block from it
  - 'PLAN step 3''s tests pass (allocation: no net heap; the BadState cases; null asset folder holds no kinds; each failure sets its MorkDecline), the C client''s tests and shots, CI green on linux and windows'
  - '''perf: the content block''''s and process block''''s bytes before and after on the reference machine'''
---

# task/content-block

## Purpose
Step 3 of slice/cache (PLAN.md; DESIGN.md part 3): the content block holds everything the client's loaded content
becomes, not only the actor kinds, so `MorkConfig` and `MorkSettings` carry no peer-shared content and the held
identity is the one the client judges a server by.

## Scope
In: the held content record (`MorkContent`: identity, palette, block colours, worldgen, the habitus table, the build
block and the crowd's kind) placed in the content block with the kinds; `mork_core_content`; the footprint judged
against `client.json`'s budget; the out `MorkDecline` of footprint and load, with the two declines it names
(`AssetPackMissing`, `ContentUnusable`) appended; a null asset folder; `MorkConfig`'s and `MorkSettings`' fields
going; the net task judging the announcement against the held identity; the C client loading its block from
`--content` at start and reading the content from it.
Out: the cache (task 4), the fetch, `ContentMismatch`, the retired declines and `mork_core_decline_join` (task 5); the
records' amendments (Harvest, for the lead).

## Context & constraints
- A block is sized by the code that fills it (L-26YTUI47V4LIT7B4): footprint and load run one placing, measured and
  filled, and a load leaves no net heap (D-VJ4AJBXXRDPTBKNA).
- The C client never parses content (PILLARS); it reads the held record through `mork_core_content`, borrowed until
  the content is released.
- `MorkDecline`'s codes are the wire's (`capi/src/state.rs`), so the two declines the content load names are appended
  to `protocol::Decline`, with their words in `declines.json`; no peer sends them before task 5.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 the habitus table crosses the C API (`MorkHabitusTable`, `MORK_MAX_ACTOR_KINDS` in the core, as
  `MORK_BLOCK_KINDS` is)
- 2026-12-09 `Decline` appends `AssetPackMissing` and `ContentUnusable`, worded in `declines.json`, for the content
  load's out `MorkDecline` (DESIGN part 3's table); `ContentMismatch` stays task 5's, which no load names
