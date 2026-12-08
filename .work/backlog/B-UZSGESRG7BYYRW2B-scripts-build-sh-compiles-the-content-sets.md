---
created: 2026-12-08
priority: '2'
---

# B-UZSGESRG7BYYRW2B scripts/build.sh compiles the content sets

## Why
scripts/content.sh says the suite, the build and the bundle compile content first (D-4YGMDV6C6WHJW46H), but build.sh does not; only test.sh, bundle.sh and mise-tasks/assets do. mise run run, frame, shot and bench build and then read a compiled set through content_dir (scripts/env.sh), so on a fresh checkout they fail, and after a content edit they run whatever an earlier suite compiled under a stamp that names the current checkout.

## Notes
From the second overarching review of 2026-12-08 (part 3 P6, part 4 A1). build.sh (or the build task) runs content.sh, so every run reads content compiled from its own checkout.
- A fourth caller since task/ci-timeouts: ci.yml's "Key the actor fixtures" step runs scripts/content.sh itself, because scripts/fixtures.sh --key reads compiled content and compiles none. Once one place compiles content, that step drops its own call (overarching review 3, R3-D2).
