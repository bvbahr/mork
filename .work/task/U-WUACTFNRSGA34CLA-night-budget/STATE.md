---
phase: execute
parent: U-UPRHFJO5K7EPJW3G
owner:
  - BR
  - claude
created: 2026-12-12
success_criteria:
  - a measured drawn run of the night scene (night content set, after dark, a watched player carrying the glowstick and the own flashlight on, synced) is listed among bundle-run.sh's runs, measurements and drawn runs, so budget.sh's gate waits for a quiet host, holds its stamp and judges it; it reuses frame-players.sh or the frames runner rather than a new script if it can
  - 'its numbers on the reference machine, from valid measured runs, are reported in Evidence against D-CBCY4M2MH23FPM7A''s shares: terrain and its shadows 7 ms, actors 4 ms, GPU 14 ms p99, main thread 8 ms p99; a gap fails the criterion or goes to the owner as a proposed budget change'
  - mise run check and mise run test pass; branch CI passes
---

# task/night-budget

## Purpose
Judge the mixed-light night scene, which the dusk beam measurements and the unmeasured night shots do not cover.

## Scope
In: a synced frame visit and four valid reference-machine visits against the ordinary shares.
Out: renderer changes, visual approval and budget changes.

## Context & constraints
Use the glow set's two midnight viewpoints at 720p. The watched player keeps the spawn glowstick and the windowed client selects the flashlight. The gate of D-V5L3RY3OGNJDL3DT judges each visit before any frame failure. D-CBCY4M2MH23FPM7A's eight-beam exception does not apply.


## Next
Rerun check, suite and CI with the cone test fix from main. Hold full stamps for the lead's decision: they name the reference machine.

## Evidence
`mise run deploy U-WUACTFNRSGA34CLA frame-beam-night` on clean 8a2152db, reference machine, synced at 720p. Four attempts, four valid passes, no voids. Both viewpoints held the session each time. The beam was published and listed throughout both reported GPU p99 tails in each visit. [Stamp and timing extracts, first visit shots](http://10.11.1.21:8765/_/s/bmpqdrma7t).

Upper ends of the reported p99 bins in ms, whole visit. Each visit judged separately.

| Visit | Terrain incl. shadows / 7 | Actors / 4 | GPU / 14 | Main thread CPU / 8 | Verdict |
| --- | ---: | ---: | ---: | ---: | --- |
| 1 | 5.542 | 0.475 | 8.191 | 2.431 | Pass |
| 2 | 5.567 | 0.475 | 8.127 | 2.431 | Pass |
| 3 | 5.567 | 0.475 | 8.191 | 2.399 | Pass |
| 4 | 5.556 | 0.475 | 8.191 | 2.431 | Pass |

`mise run check` passed. `mise run test` and CI 49030454379 (8a2152db) Linux Test each passed 963 of 964, 11 skipped, failing only the known `world::cone::tests::the_shader_finds_each_voxel_and_block_in_the_published_words` (task/fix-cone-test). CI windows and windows-run passed.

## Harvest
- [x] perf: measured the two-player night scene on the reference machine; all four shares held on every visit. No renderer work or budget change needed. This does not measure eight flashlights.

## Log
- 2026-12-12 initialized
- 2026-12-12 phase initialize → execute
- 2026-12-12 Added frame-beam-night to the drawn measurements on frame-players.sh, reusing glow's content rather than copying the night scene.
- 2026-12-12 Recorded four valid visits and verification; the known cone test blocks a green suite and CI.
- 2026-12-12 Merged main through d05117ef for the cone test fix.
