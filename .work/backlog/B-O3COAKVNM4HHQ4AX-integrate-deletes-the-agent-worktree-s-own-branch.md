---
created: 2026-12-16
---

# B-O3COAKVNM4HHQ4AX integrate deletes the agent worktree's own branch

## Why
After `mise run integrate` pruned a Claude agent's worktree, the harness's own `worktree-agent-<id>` branch was still there, so the lead had to delete it by hand. This happened first with 222b6112's integrate.

## Done-when
- When integrate prunes an agent worktree whose tip is proved integrated, it deletes the worktree's `worktree-agent-<id>` branch too, and a test covers it.
- It never deletes such a branch while the branch holds commits that are not on main.

## Notes
- This is harness work, below game work under game-facing first. Pull it only when it blocks game work, or on the owner's word.
