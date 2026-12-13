---
created: 2026-12-12
---

# B-JFXWCTK3AA5HLI52 Content cache: a concurrent prune can remove a folder between create_dir_all and its check

## Why
A loaded suite run on the build host failed placing a cache entry with "File exists" (OS error 17) on the test's private owner folder. The prune in `core/src/content/cache.rs` can remove that folder after `create_dir_all` meets it and before it is verified. Under load the suite fails at random until the bounded folder-creation retry covers this race.

## Notes
- Found by task/bundle-wait's run 2 (2026-12-12), judged a real race by its review (agent-herder bundle-wait-review); the log is on the mork shelf under U-RES5UPKXPJ4REYQT.
- Keep the concurrent test that found it.
