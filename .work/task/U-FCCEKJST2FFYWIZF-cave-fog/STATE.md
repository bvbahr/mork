---
phase: execute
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
Darken (the owner's pick) on main's merge: check and test, then the frame cost against the merge base's on the reference machine, and the cave views shot again.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Shots, reference machine's GPU, `mise run deploy U-FCCEKJST2FFYWIZF glow-cave-day`: main's look at 166db78c, fog by sky light at f8238315, in drive-calls/2026-12-11-cave-fog (dert shelf): tunnel, behind and open, each -before and -after.
  - tunnel and behind: the glowstick-lit tunnel walls fade to a pale sky haze before, into the dark after; sky-lit walls at the pit's mouth are unchanged.
  - open: ground under the full sky is pixel-identical; the only change is a distant overhang's underside, fogged out entirely, which before melted into the sky and after shows as a dull blue-grey shape, its sky light below full.
- f8238315: `env -u MORK_OUT mise run check` and `mise run test` pass (the suite's time not judged: an unmeasured run).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] perf: fog by sky light adds a curve evaluation (two pow) per terrain and actor fragment; not measured. If the owner picks it, `scenario-world` cannot answer (undrawn), so `scenarios` on the reference machine judges it before merge.
- [ ] learning: fog by sky light keeps terrain sheltered from the sky (overhang undersides, cave mouths) from melting into the sky at the fog's end, so it shows against the sky where the view's chunks end.

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 glow-cave-day: a glowstick-lit tunnel by day in fog from 2 m, and open ground in the same fog
- 2026-12-11 main's look shot on the reference machine (166db78c); fog darkened by sky light: `fade` hazes to the sky's colour at the place's sky light's brightness under a full sky
- 2026-12-11 owner (sheet cave-fog, fog): darken
- 2026-12-11 main merged (task/check): fog fades the checked colour, after the light factor the check reads
