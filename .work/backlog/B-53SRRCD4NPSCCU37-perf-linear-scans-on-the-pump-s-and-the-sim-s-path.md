---
created: 2026-12-08
---

# B-53SRRCD4NPSCCU37 (perf) Linear scans of the view and the slots on the pump's and the sim's paths

## Why
Several paths walk every chunk of the view or every slot where a lookup or a running count would do. Each grows with the view or the slots, and the sim's per-claim work multiplies by every answer a tick starts (L-5CVFCGR2T44F2Q76).

## Notes
perf. Merged from B-GXIFE3EKHV7Z4ABY and B-JSYFN2YQEJG2PN7A's column-completion bullet.
- core/src/replica.rs#farthest_outside walks every place the session holds whenever the held volume is full and the view moves.
- The replica's stats find the view's counts of chunks held and meshed by reading each entry whenever they are read, which the pump does every frame: about 10 us at the old 2197-chunk view, derived on read so it cannot drift; the shipped view is 14157 chunks since fit.
- Finding the chunks a column completion touches scans every entry.
- server/src/lane.rs#free_answer and #next_deliverable walk a client's answer slots at each claim and each send.
Measure each on rob1 at the shipped view and capacities before changing it; running counts, a free list for the answer slots and an order kept as answers are dispatched are the likely shapes.
