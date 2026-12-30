---
created: 2026-12-30
---

# B-DYAGMTW2Q5IUPEZ4 Small faults of zombies on the new ground: falls, ladders, tight doors, trees behind, a swing after a jump

## Why
Small faults of zombies on the new ground, found by reviews of 2026-12-27 and left, as none has shown in play or in a bench. Together, so that whoever next works at one of these places can take them along.
- **A crowd that falls far from everyone comes down at under half speed.** A fall is charged some three times what it takes on warm ground (504 falls took 0.60 ms at p99 and were charged 1,900 of a tick's 850 units).
- **A zombie put down by a join or a spawn asks the store for ladders voxel by voxel** (`StoreFacetGround` in `server/src/actors.rs`), as does a chunk with more than eight runs of them. The test that shared and single steps agree has no climbing in it.
- **A body as wide as its opening less a skin never lines up with it** (`aligned` in `server/src/spacing/door.rs`): one of 0.5 m radius stays before a 1 m door. No kind that looks for doors is that wide today.
- **A tree behind a hunter can veto a clear door**: the first box of the way is asked against its trunk with corners that the body doesn't fill.
- **A hunter that slides along a wall right after a jump is judged by its wish until it gets on**, so it may swing at the wall too soon.
- **The core says yes to a jump on any leaning face** (`clears` in `core/src/movement/facets/step.rs`), also one that the body then slides down.

## Done-when
- Each of them is mended with a test that fails without the cure, or dropped with its reason

## Notes
TODO
