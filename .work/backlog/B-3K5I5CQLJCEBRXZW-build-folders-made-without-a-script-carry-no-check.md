---
created: 2026-12-09
priority: '3'
---

# B-3K5I5CQLJCEBRXZW Build folders made without a script carry no checkout record, so prune-builds keeps them though their checkout is gone

## Why
prune-builds.sh removes a checkout's build folder only by its `checkout` record, which env.sh writes when a script runs. Five folders (7.6 GB, 2026-12-09) had none: their key was the sha of a worktree path that no longer existed, and their builds named that worktree, so they were dead but read as unknown and were kept. A worktree whose builds were all bare targeted `cargo test` runs into the shared target never runs a script, so it leaves no record.

## Notes
- Either every way into MORK_BUILD writes the record (a cargo config or wrapper the coders use), or prune-builds also proves a folder dead when the path whose key is its name is absent, which is the same proof of absence D-KMHX already makes for a recorded path.
- One unknown folder (6a06bd3cec67, 2.9 GB) names the main checkout inside it but is not its key; its origin is unknown and it is kept.
