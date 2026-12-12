---
date: 2026-12-12
read_if:
  - you merge two branches the same day, and one adds a test that reads or pins the other's code
refs:
  - core/src/world/cone/tests.rs#the_shader_finds_each_voxel_and_block_in_the_published_words
---

# L-7E653K576BHR6ISO A test that pins another branch's code can pass on both branches and fail on their merge

## Observation
On 2026-12-12 task/agree-tests added a test pinning the beam shader's walk, line by line, while task/beam rewrote that walk. Each branch's CI passed. Both merged to main the same evening, git merged the files cleanly, and the lead ran only `mise run check` on the merge, which runs no tests. Main CI then failed on the pinned lines.

## Why it matters
`check` on a merge result does not cover semantic conflicts between two branches that were each green. When the branch being merged was cut before another merge that touched the same subsystem, run the affected tests (or `mise run test`) on the merge result before pushing. Pushing a red main also leaves every branch cut from it with a known failure. This stops mattering if CI runs on the merge result before main moves (a merge queue).
