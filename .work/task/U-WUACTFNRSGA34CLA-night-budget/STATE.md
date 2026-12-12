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
Deploy frame-beam-night, saving each visit before the next, then check, test and dispatch CI.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-12 initialized
- 2026-12-12 phase initialize → execute
- 2026-12-12 Added frame-beam-night to the drawn measurements on frame-players.sh, reusing glow's content rather than copying the night scene.
