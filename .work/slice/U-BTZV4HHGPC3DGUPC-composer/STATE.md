---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - The composer runs in the shared core (D-BRIC4XEFD4VCJ7SO, D-RU4GBQ3TL5VLVQQ4) with rigs and clips in the content block and live actor tables in the session block (D-VJ4AJBXXRDPTBKNA), allocating nothing after the fill
  - Conformance against the pinned skelly-assets fixtures holds in the suite and in CI; the fixtures are built by the pipeline from the pinned reference (L-FGWD3Z5VANC4GUEC), and skelly's commit is pinned and its preparation checked early (B-3TZH7QINFNQMNZCG)
  - The windowed client draws composed humanoids as instanced rigid bones from a palette texture
  - A stamped rob1 deploy measures the composer's CPU time and the frame's GPU time with many humanoids against D-CBCY4M2MH23FPM7A
  - spike/actors is deleted once its port is merged, or the owner's spikes answer says to keep it
---

# slice/composer

## Purpose
Actors are composed and posed in the real core and drawn by the client, so slice 6's players are actors from the start

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-E4CTA5RAP3AJ5DP3 Actor core allocation against static allocation

### Why
The actor spike's core allocates its tables itself at create and load, not in a block the client owns, which departs from D-PSG42SGCEEZ762OS and D-WAITJHUJJGGWCIPM.

### Notes
Reconcile when the real core API is designed: size from the content announcement, rigs and clips in the content block, live actor tables in the session block (D-VJ4AJBXXRDPTBKNA), freeze after.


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
- 2026-12-04 initialized
- 2026-12-04 phase initialize → execute
