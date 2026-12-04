---
created: 2026-12-04
priority: '1'
---

# B-CQZQRHKMFYTFEDRM Decide the block lifecycle before slice 3: which blocks, sized from what, frozen when

## Why
Four records disagree on the client's memory blocks (D-WAITJHUJJGGWCIPM's one block, D-AHGQ7ATNXARUGNTS's session block, D-PSG42SGCEEZ762OS's freeze after content loads, B-ROC5CRF2MRSSRUMF), and slices 3, 4 and 5 each define a part; whichever merges second reworks the first. Whole-picture review F1 (.work/milestone/U-BGHIMD6A7ESFRYR4-shared-world/review-whole-picture.md).

## Notes
One decision replacing the "one block" sentence and closing B-ROC5CRF2MRSSRUMF: the blocks (process, content, session), each one's footprint call and what sizes it, where the freeze is, and whether "estimate plus N%, clamped" survives declared capacities.
