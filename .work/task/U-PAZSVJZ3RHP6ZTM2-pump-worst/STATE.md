---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - actors-pump's p50, p99 and worst frame on thread CPU at 192 and 256 actors on the reference machine set beside the bench's composing figure for the same crowd
  - The cause of the worst frames named with evidence (a profile or counters on the reference machine), not guessed
  - A fix made if the cause is in mork's code and the fix is clean, judged by interleaved runs on the reference machine; otherwise the levers ranked for the owner
  - Check and the suite pass; a perf Harvest line
---

# task/pump-worst

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-3FGUTOQCAHMLI2S6 Why composing costs three times more in the client than in the bench

### Why
On rob1, composing 300 actors takes 0.73 ms p50 in the bench but 2.4 ms in the client's pump, on the same CPU. Something in the client (cache pressure, the GPU driver's thread, the timing scope) triples the cost.

### Notes
perf. Profile the client's pump on the reference machine before optimising the composer itself; then consider composing across workers and reduced-rate posing for distant actors.
- The client's 2.4 ms was wall time; since task/pump-cpu `timing actors-pump` is the API thread's CPU: re-measure it against the bench first.
- task/pump-live (U-5XCJ4OY5DCMUYVKA) measured the pump's walk over every slot at about 2 us of a pump at 1024 slots on the build host and left it, as the client's table is sized to its crowd: actors-pump's 3.3 to 4.9 ms worst frames at 192 to 256 actors on the reference machine are not the walk. Re-read them on thread CPU when this item is taken up, against the bench's composing figure.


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
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
