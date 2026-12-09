---
phase: initialize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - 'server time drives day and night from content values (D-ACRGUUGY43XFEXGW): the server''s tick-derived time of day reaches every client, and the sky''s light follows it'
  - night is black where no light reaches and moonlit blue under open sky; the sim's light model and the picture agree, and the picture is never darker than the sim (D-DN5S2O3ILYK6OQWP)
  - 'the spawn kit, from content, holds a glowstick: the first held item and the first moving light, its light from content, seen by every client'
  - the shadow-casting flashlight (D-ZS43UVPNS5JBWJAV) as the other held light
  - night shots with and without the glowstick pass the never-darker check; scenario tests prove the server's time, the kit and the held light; the frame budget is measured on the reference machine for the night scene
  - 'the tracer first (CLAUDE.local.md''s Drive): a narrow end-to-end increment of full quality merges and goes to the owner''s play before the slice deepens'
---

# slice/night

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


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
- 2026-12-10 initialized
