---
phase: execute
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - mork2ag2
created: 2026-12-16
success_criteria:
  - 'slice/told''s PLAN.md step 4a states how refreshes are spread over the ticks: id-phased sends as a scheduling preference, or a reasoned rejection, with the interval derived from the content''s tick rate'
  - The rule keeps every guarantee told already makes (the 0.5 s deadline, counted departures, the overload policy, the byte budget), including when the told set falls in one phase; an independent review confirms it against told's plan and D-X64KZJS6PXJEYSZI
  - If adopted, step 4a's evidence names a module test showing that a burst of actors due together is spread over the interval without missing a deadline
---

# task/told-send-phase

## Purpose
Decide how slice/told's sender spreads each told actor's 0.5 s refresh floor over the ticks, so a join, a re-entry of the told set or an overload release does not make many actors due on one tick and spike the per-player byte budget. Veloren phases far entities' sends by (tick + id) mod N; a reviewed reading of it says mork may take the phasing only as a scheduling preference. High priority (owner, 2026-12-16): settle it before told's step 4a is built.

## Scope
In: the scheduling of told's floor refreshes over the ticks (step 4a of `.work/slice/U-O6ZRFZEWIYDI3LLB-told/PLAN.md`), folded into told's plan; its test if adopted.
Out: Veloren's distance-banded rates in place of told's guarantees; hysteresis at told-set edges (a later idea in the same source); building the sender itself, which is told's.

## Context & constraints
- Source: Veloren `server/src/sys/entity_sync.rs:261-300` sends a far entity when `(tick + id) % N == 0`, with N growing by distance; no queue, no per-entity state. Write-up and the astra reviews that checked it: `gpc21:/opt/coding/share/mork/research/veloren.md` (section "Phase far actors' sends by id").
- The review's limits: phasing alone guarantees neither an even share (a sparse told set can sit in one residue class), nor age, nor bytes. It is a preference under told's deadline, departure, overload and budget rules, never a replacement for them.
- Must stay true: per-build determinism (D-276Z5EFVMZJ73CIW), so the phase follows tick and a stable key only; static allocation (D-PSG42SGCEEZ762OS); versioned state is truth (D-X64KZJS6PXJEYSZI). The key is the actor's stable handle or slot, never its place in an iteration.
- Told owns step 4a; this task changes told's plan through told's owner, and runs before 4a is built.


## Next
The rule is agreed (revision 4: a class assigned at admission replaces the slot phase) and built and reviewed in told's step 4a (core/src/told/budget.rs, server/src/told.rs, its module courses). Write the admission-class rule into told's PLAN.md step 4a with that evidence, then finalize this task before told's documents close (review 70, low 4).

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- The told lead agreed the rule at revision 4 of research/told-send-phase-lead.md on the mork shelf (2026-12-16): a class assigned at admission replaces the slot phase. Revision 4's text is astra's, from the review of told's wire design (step 3a). astra checked the wire design against it through rounds 3-5, ending in adopt (9dbd1594). Step 4a can be written into told's PLAN from revision 4.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-16 initialized
- 2026-12-16 phase initialize → execute
