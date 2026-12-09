---
created: 2026-12-09
priority: '3'
---

# B-WDALCXVYC2XSZPD5 mise run shot saves its default shot in the checkout's own folder

## Why
mise-tasks/shot defaults to $MORK_BUILD/shots/visit.png, which every checkout on the host shares, while its stamp and bundle-run.sh's shot are under MORK_OUT: two worktrees' shots replace each other and a stamp can sit beside another checkout's picture.

## Notes
- From overarching review 18. Default to `$MORK_OUT/shots/visit.png`; a path given stays as given.
