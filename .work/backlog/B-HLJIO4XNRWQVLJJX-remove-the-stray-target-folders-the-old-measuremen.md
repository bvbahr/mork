---
created: 2026-12-10
needs: owner
---

# B-HLJIO4XNRWQVLJJX Remove the stray target/ folders the old measurement glue left in each checkout

## Why
Before task/glue-folder, the glue's deploy stand-in built a second harness in each checkout's own target/ (about 102 MB each), outside the build folder where prune-builds looks. On the build host the main checkout and six worktrees under .claude/worktrees hold one; old build folders also keep a small run/measure-test/.

## Notes
Needs the owner's OK: some of the worktrees are other agents'. Once given, delete the target/ folders by hand (literal paths).
- Review 30, finding 12: measure-test's check no longer leans on a checkout without one; it fails on any file written under target/ during the cargo cases, stray folder or not, so removing them is disk space only.
