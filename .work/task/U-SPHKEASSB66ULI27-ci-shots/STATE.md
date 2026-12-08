---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-08
success_criteria:
  - ci.yml uploads the shots the linux job draws (window-smoke, ui, doll-close and crowd scenes where they run headless) as a named artifact per run
  - A script fetches a run's shots into a folder (gh run download) for the lead to link
  - CI green on linux and windows; the step adds a bounded time, recorded against the job timeouts (L-KOS7KNWLXVIYVDF3)
---

# task/ci-shots

## Purpose
CI keeps the software-drawn shots its tests make as run artifacts, so shot evidence comes from GitHub Actions, not rob1 (owner: GH Actions over local CPU).

## Scope
In: the linux job keeps every PNG under the run folder as the artifact `shots-linux`, failed runs' too; a CI step
draws the doll close up and a small crowd under the software renderer for their shots; scripts/ci-shots.sh fetches a
run's shots; the linux timeout re-measured. From the Fable review: the doll close-up names the kind it draws
(client.json's `world.actor_kind` beside `world.actors`, resolved to `MorkSettings::actor_kind`), as CI now keeps its shot as doll evidence.
Out: the scripted-walker shot (a later task; it writes its PNGs under the run folder and is kept unchanged); the frame
scenario and the crowd in the suite itself (B-ZMJ5UBTQ43G7MLIE); the windows job, which draws nothing.

## Context & constraints
- The suite's drawn steps, window-smoke and window-ui, already run on CI under Xvfb (llvmpipe) and write their shots
  under the run folder (scripts/env.sh's run_dir): window-smoke.png, window-smoke-viewpoints/, window-ui-shots/ and
  window-ui-{trusted,forget}.png. ui-test and client-test draw nothing.
- doll-close and crowd are frames_run scenarios (scripts/frames.sh): without MORK_DISPLAY they need
  MORK_SOFTWARE_RENDER=1, judge no refresh, and need the suite's builds, content and unpacked assets. Each writes
  `<name>.png` and `<name>-viewpoints/`. The crowd runs 30 actors for 300 ticks, as the doll-mesh shot did, not its
  300-actor stress default: CI wants the shot, not the measurement.
- The client writes its PNGs uncompressed (client/src/png.h), so the artifact takes the upload's default compression.
- The doll close-up showed the doll only because crowd.c's hash gave actor 0 the player's kind among three. Its set now
  names the kind (`world.actor_kind`, the base's player), states the count once (`world.actors: 1`, not doll-close.sh's
  `--actors`), and bundle-run.sh no longer lists it among the measurements.
- Timeouts follow the rule above `jobs:` in ci.yml (L-KOS7KNWLXVIYVDF3).

## Next
Review, then merge by the lead.

## Evidence
- Run 48155309428 (https://github.com/roobie/mork/actions/runs/48155309428), green on linux and windows, warm:
  the scenarios 43 s (doll-close, 165 frames, 4 untimed; crowd 30 actors, 296 frames, 4 untimed; llvmpipe under Xvfb),
  Keep the shots 2 s, 28 PNGs. The linux job took 9.8 min. The upload's root was the build folder, so every
  path carried the checkout's hash folder; the next commit roots it at the run folder.
- Run 48158376265 (https://github.com/roobie/mork/actions/runs/48158376265), green on linux (9.1 min, warm) and
  windows: artifact `shots-linux` rooted at the run folder, 28 PNGs. `scripts/ci-shots.sh 48158376265 <folder>`
  fetched them into <folder>/shots-linux/ (crowd.png, crowd-viewpoints/, doll-close.png, doll-close-viewpoints/,
  window-smoke.png, window-smoke-viewpoints/, window-ui-*.png, window-ui-shots/), 98 MB, in about four minutes from
  rob1. The doll close up and the crowd's near viewpoint were looked at: the doll stands, the crowd's dolls and mobs
  are drawn.
- Run 48162525368 (https://github.com/roobie/mork/actions/runs/48162525368), the review's changes, green on linux
  (10.0 min, warm) and windows: Scenarios 41 s (doll-close `actors: 1`, 167 frames, 4 untimed; crowd 30 actors, 351
  frames, 4 untimed), Keep the shots 3 s; `shots-linux` compressed is 6.2 MB (it was 98 MB stored), and
  `scripts/ci-shots.sh 48162525368 <folder>` fetched its 28 shots in 8 s; a second fetch into the same folder is
  refused (exit 2). The close-up's `close` viewpoint shows the doll, now as the kind its set names.
- Run 48167248623 (https://github.com/roobie/mork/actions/runs/48167248623), the second review's changes merged with
  main (91a8fed), green on linux (9.5 min, warm) and windows: Scenarios 40 s (doll-close `actors: 1`, 4 of 169
  untimed; crowd 30 actors, 4 of 355), Keep the shots 4 s. `scripts/ci-shots.sh 48167248623 <folder>` fetched 28
  shots; the close-up's `close` viewpoint shows the doll mid-stride, of the kind `world.actor_kind` names. Run
  48165890807 before it failed clippy (absurd_extreme_comparisons): with MORK_ACTOR_KIND_MIXED at u32::MAX an
  assertion that it reaches MORK_MAX_ACTOR_KINDS cannot fail, so it was dropped.
- Timeout: linux 23 → 24 min, the cold bound (1.5 × (14.9 + 0.75) min, the scenarios and the upload taking 44 s);
  2× the slowest warm run (10.0 min) is 20 min.
- Merged to main as cfe2f47 after two Fable reviews; CI 48170512156 green on the merged result (linux, windows).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] backlog: B-ZMJ5UBTQ43G7MLIE is half met (noted on the item): doll-close and a 30-actor crowd now draw on CI in the Scenarios step,
  and a failed draw fails the run before merge; the frame scenario still runs only on rob1, and none of it is in the
  suite.
- [x] backlog (drop): B-XJETWKXIM5GP4IO6 dropped; the doll close-up naming its kind, which another agent records on main, is done on this branch.
- [x] perf: none; the Scenarios step draws under llvmpipe and judges no refresh, so its numbers measure nothing of the
  GPU (D-NBONQOCRU2UWE2FN). It and the upload add a bounded time to the linux job, recorded against its timeout.

## Log
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
- 2026-12-08 merged origin/main (91a8fed): MORK_API_VERSION set to 20, main's 19 plus this branch's field; doll-close's header takes main's gait wording
- 2026-12-08 phase execute → finalize
