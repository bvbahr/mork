---
created: 2026-12-11
needs: owner
---

# B-LZ2XI47JWYOG5NVT Owner call: what a merge that changes only .work/ owes besides no count

## Why
AGENTS.md's Drive rules say what a merge that changes only `.work/` owes the count (nothing: it does not count), but not what it owes otherwise. The cadence bullet asks each merge to log its CI run, so a line without one reads as incomplete, while the three design merges of review 39's range logged "merged (records)" and no run; the integrate bullet asks every merge for `mise run sizes`, with no exemption, and B-O7CSWEY2JLO2SPXX lists f34d5ee5, terrain-cull's design, as owing a size line (review-overarching-2026-12-11e, finding 10, owner call 1).

## Notes
- Owner's call: what does a merge that changes only `.work/` owe, besides no count?
- Recommended (review 39): nothing more. It dispatches no CI run, and its line says "(records)" where the run would stand; it records no sizes, as its code and content are its parent's. The cadence and integrate bullets each gain the clause, and B-O7CSWEY2JLO2SPXX drops f34d5ee5. This matches the three design merges in range and the daily run's existing skip.
- The alternative: it owes a CI run and a size line like any merge, which costs a run and a bundle build for a diff neither reads.
- Review 40, finding 12, adds a clause: whether a tracer that changes nothing visible (task/sector-cull) owes the demo server, the note beside the milestone and the direction review that AGENTS.md's Drive asks after a tracer merges.
- Asked on sheet /opt/coding/share/mork/drive-calls/2026-12-13-owner-calls/2026-12-13-owner-calls.ask.json (2026-12-13).
