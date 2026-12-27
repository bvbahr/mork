---
created: 2026-12-27
---

# B-2CS5FBT3EPCWPOAA Far zombies' turns on the new ground are charged by what they cost

## Why
On the new ground a far zombie's turn reads whole chunks and columns of plants, and its budget (`TICK_READS`, 500 a tick) charges 16 for a chunk and 4 for a column, whatever they cost. That is some 31 chunks a tick. The hordes' bench on the reference machine (2026-12-27, 3ef8ae2dd) reckons a chunk with a house at 172 microseconds and one without at 12, so a tick over a town could pass 3 ms. This is reckoned from the hordes' figures and not measured for the turns. It has to be settled before the new ground reaches main, and follows task/hordes-on-facets, whose way of counting (weights measured on the reference machine) it can take over.

## Done-when
- A bench on the reference machine times a tick of far turns, walking and falling, over a cold town on the new ground
- The budget's weights come from measured costs, and the dearest lawful tick stays within the far zombies' share, 1 ms at the 99th percentile
- A turn that finds no room in a tick is made later, the same in every run whatever the workers' speed

## Notes
TODO
