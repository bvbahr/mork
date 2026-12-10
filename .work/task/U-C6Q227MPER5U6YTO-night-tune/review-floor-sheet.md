**Verdict: both first options are sound, but each question needs fixes before it goes out.**

## floor: recommendation (2) defensible, argued unevenly

Checked and true:
- **Drawn levels:** 0.07 / 0.13 / 0.20 / 0.27 follow from level/15 at exponent 2.2 (DESIGN.md table, `client/src/sky.h:49`).
- **Main's 0.23 minimum:** the old floor of 0.04 linear encodes to 0.23.
- **Means:** 0.077 / 0.031 / 0.042 / 0.057 match STATE's Evidence.
- **Content-only:** `sky_floor: 1` is at `mork.day-cycle.libsonnet:10-11`.

Fixes:
1. **Black share has no source and contradicts itself.** I could not find 8 / 17 / 13 / 12% in STATE or DESIGN. If black meant "where no sky light reaches", it would be the same at every floor. Say how it was thresholded, or drop the parenthetical.
2. **The shots show something the text denies.** In `main-under.png` the right-hand rock is visible; it is black at every floor, including 3. The cause is probably the ramp below sky light 1 (`sky.h:46`), where main drew any level above 0 at 0.23; I did not confirm this. Add a sentence that no floor brings that region back.
3. **"3: near main's" is overstated.** The mean under the rock is 0.057 against main's 0.077, and floor 3 is visibly darker in the shot.
4. **Floor 3's objection applies equally to main.** Floor 3 is 0.20 against 0.27 open (ratio 0.74); main was 0.23 against 0.33 (0.70). The owner never complained that main's shelter was hard to tell from open ground. Reword to "about main's contrast between shelter and open ground, a little darker overall".
5. **Floor 2's "walls and shapes show" is contradicted by DESIGN.** DESIGN (B, "Never darker") calls levels 1 and 2 "near black on most screens". In `floor2-under.png` shapes are only faintly there. Say "faintly, on a dark-adapted screen; may read black on a phone in daylight", and tell the reader to judge the shots at full brightness.
6. **Minor:** in the mouth and above shots, every floor is darker than main (open moonlight 0.27 against 0.33). "Barely change" is true between floors, not against main; say so.

## blend: recommendation (corner grid) sound, context needs four fixes

Checked and true:
- **Seven-carrier figures:** the retained client logs show `gpu-terrain` p99 6080..6143 on main and 6976..7039 on the branch, and `gpu` 12032 against 12928. The 7.10 round's log is no longer in the deploy folder, so that figure rests on STATE.
- **One-carrier figures:** 4.10 terrain and about 7.3 GPU on both (`measure/*-frame-*.log`).
- **Walkers is not judged:** its `run/measures` file reads "walkers measures nothing".

Your three questions:
- **What "terrain" is:** it is `gpu-terrain [gpu timer]`, the terrain pass's GPU time. It is not CPU and belongs to no thread. It is the "terrain and its shadows 7" share inside the 14 ms GPU budget (D-CBCY Decision).
- **Whether seven carriers is held to the budget:** formally no. D-CBCY judges the standing frame scenario and the world scenario, and seven carriers is in neither. But the owner has twice treated seven carriers at or over the line as a miss to fix: D-DM4OXZNMGQ7R2LQA:17,27 ("seven-at-line: merge-then-gpu") and D-U7L7SO3U36QOEKYE:15.
- **Whether the corner grid cuts the cost:** by design yes, but it is unmeasured. It reads four values a light per fragment, as main does (main `terrain.c:204`), against nine on the branch (`terrain.c:206`). So expect about main's 6.0–6.1 ms, which is still only about 0.9 ms inside the budget.

Fixes:
1. **Name terrain properly.** The sheet lists "terrain" and "GPU" side by side as if they were separate resources. Write "terrain's share of GPU time (7 of the 14 ms)".
2. **Add the precedent.** Without it, ship-blend's "can follow when a scene with many carriers is judged" reads stronger than the record supports.
3. **State what the corner grid is expected to buy and cost.** The sheet implies it restores headroom; it restores main's thin margin. Its costs are also missing: +244 KB session block, +162 KB GPU, and changes to the light job, actor shader, and merge and never-darker tests (DESIGN, A). "Reads one value a corner instead of nine voxels a light" should be "four reads a light instead of nine".
4. **Tighten the measurement wording.**
   - The 6.98 round's bucket spans 6.976–7.039, so it is at the line, not under it.
   - 7.10 is the second bucket above 7.0, not one bucket over.
   - Each run is 586 frames, so p99 is about the sixth-worst frame.
   - DESIGN planned ten interleaved runs; two were done.
   - The cost itself is robust: p50 rises 4.35 to 4.80 and the mean 4.36 to 4.82.
