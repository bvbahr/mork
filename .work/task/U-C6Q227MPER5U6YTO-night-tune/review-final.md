**Review: task/night-tune final commit** — no Must; the floor and the three decisions are sound against the code, with five Shoulds before merge. Nothing was built or run, and I could not read the night-floor sheet itself (dert shelf).

## Must
- None.

## Should
1. **The lead's corner-grid recommendation is recorded nowhere** (`D-POPK6KKQKG2YHS3Z:22,27`, `DESIGN.md:136-138`, `STATE.md:75,100`). The owner answered "without comments", yet Why bullet 3 reads as the owner's reasoning. Say "the owner chose ship-blend against the lead's recommendation of the corner grid" and attribute the reasons to the sheet's option text.
2. **"Seven carriers is a stress scene, not a judged one under D-CBCY4M2MH23FPM7A" is unsupported** (`D-POPK6KKQKG2YHS3Z:27`). That decision names no stress scenes, and this unit's own `STATE.md:29` and Evidence judge walkers against the 7 ms budget. Drop the citation or ground it elsewhere.
3. **"At its 7 ms budget" understates one round at 7.10, which is over** (`D-POPK6KKQKG2YHS3Z:17,32`). `STATE.md:67` says it honestly ("one round over by a bucket"). Since criterion 2 is "inside the … terrain budget", the decision is what accepts the gap and should say "at or just over, accepted by the owner".
4. **The reference machine is named in lines this commit adds or edits**: `STATE.md:86` (the new backlog line, which the lead copies into the backlog), `:87` (perf) and the `:99` log line. Older ones are at `:59`, `:61`, `:88` and `:98`. Write "the reference machine". The three decisions are clean.
5. **`core/src/world/day.rs:197-209` still builds the night at floor 1** under the doc "The base set's day, as `mork.day-cycle` has it", with asserts at `:263`, `:284` and `:321`. Content now says 2; update the mirror or drop the claim.

## Nit
- `D-XYRAJCMSOPZD7246:30`: "half the brightness of open moonlight" holds only encoded (2/15 against 4/15); in linear light it is about 22 %. Say "encoded", as the same sentence does for 0.07.
- `D-XYRAJCMSOPZD7246:25` repeats content values (2 and 1) that will drift from the libsonnet. Keep the why (bullet `:30`) and point to the content file already in refs.
- AGENTS.md says decisions are edited on main by the lead; these three are created on the branch. They are new files, so no second copy exists, but it is the lead's to confirm.
- On main the lead still owes an amended-by pointer in D-DN5S2O3ILYK6OQWP, whose line 23 still reads "Night is black without light".

## Checked and sound
- **Floor 2 at night only**: `mork.day-cycle.libsonnet:11-12` has night 2 and day 1; both night phases (dawn 5 h, night 20.5 h) share the `night` local.
- **Why day stays 1**: `light.rs:54-56` scales sky light by level/15, so at level 15 any reaching light is at least 1 and the floor is inert. A day floor of 2 would lift the deepest reach. The comment, `DESIGN.md:149-150` and the decision agree.
- **Never-darker at floor 2**: the sim rounds the mixed floor down (`day.rs:73-75`) and the picture draws it unrounded, so the picture stays at or above the sim through dusk. `validate.rs:31` bounds the floor by the level, and the ramp test covers floors 1 to 3 (`mesh.rs:767`).
- **Refs** all resolve: `light.rs:53`, `time.rs:40`, `view.rs:76`, `sky.h:41`, `terrain.c:151`, and the libsonnet.
- **Figures** in D-POPK6KKQKG2YHS3Z match `STATE.md:62-67` (6.02/6.08 → 7.10/6.98; GPU 12.03 → 12.80/12.93; 244 KB and 162 KB).
- **Importance**: D-XYRAJCMSOPZD7246 and D-IKUFEJPLYD5D3JUI structural (slice 12 leans on both) and D-POPK6KKQKG2YHS3Z local are sensible.
- **Amendment**: D-DN5S2O3ILYK6OQWP is structural, not a cornerstone, and neither amendment contradicts its never-darker rule. D-IKUFEJPLYD5D3JUI's "nothing depends on it yet" rests on the earlier review's finding that `perceived` has no callers outside tests, which I did not re-check.
