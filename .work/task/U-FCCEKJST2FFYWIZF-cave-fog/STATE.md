---
phase: finalize
parent: U-UPRHFJO5K7EPJW3G
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - 'Daytime shots of a lamp- or glow-lit cave wall at a distance, today''s fog against fog darkened by the place''s sky light, on the reference machine''s GPU, on an owner sheet (owner: shots-first, 2026-12-11-open-calls)'
  - The owner's pick is in the code, or the item is dropped on keep; check, test and CI green
---

# task/cave-fog

## Purpose
By day a lit cave wall fades toward the sky's colour at a distance, a pale haze underground. The owner judges, from shots, whether fog should instead follow how much sky light reaches the place.

## Scope
In: a daytime evidence set of a glowstick-lit tunnel in fog with an open-ground view beside it; the change that darkens fog by the place's sky light, shot against main's look on the reference machine.
Out: night (the sky's colour is dark then, so the haze does not show); the fog's distances; the light check (task/check).

## Context & constraints
- D-DN5S2O3ILYK6OQWP and D-XYRAJCMSOPZD7246: no light is black; fog is colour only, so the never-darker rule on levels is untouched.
- The chunk spike (removed at 7b8d8073) faded fog to its colour scaled by the place's sky light intensity, the idea reused here.

### Origin
Promoted from backlog: B-VRP67MFGP7V6DLPL Darken fog in caves

### Why
Far cave walls glow sky blue, against the darkness the game rests on (D-DN5S2O3ILYK6OQWP: black without light). The owner judges the look.

### Notes
Unlit fog is black since task/day (client/src/sky.h's fade, used by terrain.c), so dark cave walls no longer glow. Left: lit cave surfaces still fade toward the sky colour; whether lit fog should depend on sky exposure (the spike darkened fog by sky light) is the owner's look call.
- Asked on drive-calls/2026-12-11-open-calls (dert shelf), question cave-fog; shots-first recommended.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Finalize: the lead merges and closes.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Shots, reference machine's GPU, `mise run deploy U-FCCEKJST2FFYWIZF glow-cave-day`: main's look at 166db78c, fog by sky light at f8238315, in drive-calls/2026-12-11-cave-fog (dert shelf): tunnel, behind and open, each -before and -after.
  - tunnel and behind: the glowstick-lit tunnel walls fade to a pale sky haze before, into the dark after; sky-lit walls at the pit's mouth are unchanged.
  - open: ground under the full sky is pixel-identical; the only change is a distant overhang's underside, fogged out entirely, which before melted into the sky and after shows as a dull blue-grey shape, its sky light below full.
- f8238315: `env -u MORK_OUT mise run check` and `mise run test` pass (the suite's time not judged: an unmeasured run).
- Criterion 1 (shots on an owner sheet): the shots above went out on drive-calls/2026-12-11-cave-fog; the owner answered darken.
- Criterion 2 (the pick in the code; check, test, CI):
  - The pick is f8238315's `fade` (client/src/sky.h#SKY_GLSL), carried through main's merge 59d2278f, where fog fades the colour after `lit_checked`, so the never-darker check still reads the light before fog.
  - At 59d2278f `env -u MORK_OUT mise run check` (26 s of 60) and `mise run test` (90 s of 151, unmeasured) pass.
  - At c0d53b55, after the review's comment fixes and main's second merge, `env -u MORK_OUT mise run check` (25 s of 60) and `mise run test` (86 s of 151, unmeasured) pass.
  - CI: the lead waived the branch's run in favour of main's run on the merge push, as for task/check (review of 2026-12-11, M1).
  - The standing frame run on the reference machine (powersave; compositor off; the run lock held), the merge base 82180da1 against 59d2278f, interleaved base, branch for three rounds; every run exit 0, none void, others 0.7 to 1.3 % of the CPU. p99 (the histogram bucket's lower bound) / mean, in ms:

    | round | side | GPU | terrain | actors | frame thread CPU | frame interval |
    |---|---|---|---|---|---|---|
    | 1 | base | 6.78 / 5.42 | 4.10 / 3.38 | 0.69 / 0.62 | 3.20 / 1.61 | 17.15 / 16.60 |
    | 1 | branch | 6.78 / 5.46 | 4.10 / 3.41 | 0.68 / 0.62 | 3.58 / 1.69 | 17.92 / 16.63 |
    | 2 | base | 6.78 / 5.43 | 4.10 / 3.39 | 0.69 / 0.62 | 3.42 / 1.64 | 17.41 / 16.56 |
    | 2 | branch | 6.78 / 5.46 | 4.10 / 3.41 | 0.69 / 0.62 | 3.23 / 1.66 | 17.41 / 16.63 |
    | 3 | base | 6.85 / 5.44 | 4.10 / 3.38 | 0.69 / 0.62 | 3.49 / 1.62 | 17.41 / 16.62 |
    | 3 | branch | 6.72 / 5.43 | 4.10 / 3.38 | 0.69 / 0.62 | 3.39 / 1.67 | 17.41 / 16.64 |

    Terrain's p99 is the base's in every round, its mean about 0.02 ms higher on average (3.38 to 3.41 against 3.38 to 3.39), the GPU's likewise. The frame thread's CPU p99 is within spread; its mean is 1.66 to 1.69 against 1.61 to 1.64, about 0.05 ms higher, which a shader-only change does not explain (Harvest). Every p99 is inside D-CBCY4M2MH23FPM7A's budgets by the buckets' upper bounds: GPU 6.91 at most of 14, terrain 4.16 of 7, actors 0.70 of 4, the frame thread 3.62 of 8. Logs: $MORK_BUILD/U-FCCEKJST2FFYWIZF-runs/{base,branch}-frame-{1,2,3}/ and their .console.
  - `mise run deploy U-FCCEKJST2FFYWIZF scenarios` on the reference machine (powersave, the run lock held, others 0.0 to 1.5 % of the CPU), main 6cc10ef4 against c0d53b55, interleaved base, branch for two rounds (store runs 20261211T112844Z, 113925Z, 114830Z, 115617Z). p99 in µs, rounds base 1, branch 1, base 2, branch 2:

    | scene | GPU | terrain | actors | actors' GPU share | frame thread CPU |
    |---|---|---|---|---|---|
    | frame-players (the crowd) | 8447, 8447, 8191, 8575 | 5503, 5503, 5311, 5631 | 1679, 1679, 1679, 1679 | 1836, 1840, 1830, 1838 | 1695, 1615, 1663, 1567 |
    | frame-eyes | 7167, 7871, 7679, 7743 | 4415, 5119, 4927, 4991 | 1647, 1663, 1711, 1663 | 1812, 1820, 1850, 1808 | 1455, 1439, 1551, 1455 |
    | frame-unsynced | 6079, 6015, 6079, 6079 | 4159, 4158, 4155, 4146 | 695, 695, 695, 703 | 1230, 1230, 1214, 1342 | 2687, 2975, 2975, 3007 |

    The crowd's actor cost is main's: its actors' p99 the same bucket in all four runs, its GPU share within 10 µs. The other figures sit within about 0.2 ms of main's two rounds, above and below, where main's own rounds move up to 0.5 ms (frame-eyes' terrain). All four runs fail on `join`, as main does (`viewer.join_to_playable` 5.21, 5.19, 5.36, 5.27 s against 5 s; B-QXMC4MREPKVBUYV4, the owner's find-then-ask), and branch round 2 also breaks `system.max`, on one frame of frame-eyes' terrain upload, CPU, 4476 µs (p99 484), the spike the owner chose to fix (slice/test-shape, fix-spike). Neither comes from a fragment shader, so no backlog item is filed. Logs: $MORK_BUILD/U-FCCEKJST2FFYWIZF-runs/{base,branch}-scenarios-{1,2}/ and their .console.
  - The frame run's pictures: cave, near and far differ from the base's as two base runs differ; horizon differs in 930 pixels against 1 between base runs, slivers of sheltered terrain at the shipped fog's far end drawn a few levels darker (drive-calls/2026-12-11-cave-fog/at-merge/horizon-before.png, -after.png, -changed.png). The owner judged darken on the 2–14 m evidence fog only, so the lead puts these shipped-fog shots on the owner's next sheet.
  - glow-cave-day at the merge, the merge base with only the set and its run (6df753a4, a detached commit in a scratch checkout) against 59d2278f: the light check judged every viewpoint, 0 darker on both; the shots match the sheet's within the carrier's pose (at most 203 pixels), so the owner's pick still shows as judged (drive-calls/2026-12-11-cave-fog/at-merge/). Logs: $MORK_BUILD/U-FCCEKJST2FFYWIZF-runs/{base,branch}-glow-cave-day/.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] perf: fog by sky light adds a curve evaluation (two pow) per terrain and actor fragment. On the reference machine the standing frame run, three interleaved rounds against the merge base, keeps terrain's p99 at the base's and its mean about 0.02 ms higher. `scenarios`, two interleaved rounds against main, keeps the crowd's actors at main's p99 (1679 µs every run, GPU share 1830 to 1840 µs) and the other drawn figures within about 0.2 ms of main's two rounds, above and below. Every frame budget is held; join breaks as on main, and one branch run breaks on a terrain-upload spike known on main (fix-spike) (Evidence). The frame thread's CPU mean gap is in B-XOSUYHHCYGKILRNI. → closing commit message; slice/night's Evidence
- [x] decision (structural): fog fades a lit place toward the sky by its sky light, and is outside never-darker (D-DN5S2O3ILYK6OQWP, D-XYRAJCMSOPZD7246): a place lit by blocks or a glow with no sky light goes black at the fog's end, by day too. → D-UHPLHWSKSBGO7K5L, raised to structural by the lead (it scopes two structural decisions)
- [x] learning: fog by sky light leaves terrain the sky only partly reaches darker than the sky at the fog's end, where the view's terrain ends. → L-5GIKIV5HAOJP4F54
- [x] backlog: (perf) the frame thread CPU mean about 0.05 ms over the merge base's with only a shader changed. → folded into B-XOSUYHHCYGKILRNI's Notes (task/check's item)
- [x] backlog: glow-cave-day is evidence only, run by no CI job. → B-7DFWEFYU63FJGLLT
- [x] slice/night DESIGN's open item "Fog in caves … by day far cave walls still glow", false after this change → rewritten to point at D-UHPLHWSKSBGO7K5L, and the sky colour's description aligned with `fade`

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 glow-cave-day: a glowstick-lit tunnel by day in fog from 2 m, and open ground in the same fog
- 2026-12-11 main's look shot on the reference machine (166db78c); fog darkened by sky light: `fade` hazes to the sky's colour at the place's sky light's brightness under a full sky
- 2026-12-11 owner (sheet cave-fog, fog): darken
- 2026-12-11 main merged (task/check): fog fades the checked colour, after the light factor the check reads
- 2026-12-11 frame A/B against the merge base on the reference machine, three rounds, every budget held; glow-cave-day shot again at the merge, the check passing
- 2026-12-11 phase execute → finalize
- 2026-12-11 pi's review: comments and records fixed, the harvest recorded on the branch; main merged again (6cc10ef4)
- 2026-12-11 scenarios against main on the reference machine, two rounds: the crowd's actor cost is main's
