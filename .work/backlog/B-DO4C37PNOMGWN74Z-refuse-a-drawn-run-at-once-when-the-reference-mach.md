---
created: 2026-12-10
---

# B-DO4C37PNOMGWN74Z Refuse a drawn run at once when the reference machine's monitor is off

## Why
A drawn run deployed to the reference machine while its monitor is in DPMS off fails late and unexplained: walkers' watching client exits, and frame outlives its 720 s guard after its wait for a quiet host, main and branch alike (task/night-tune, 2026-12-10). A screen in DPMS off holds presentation to about once a second (L-BPTSVAKYFEEHHH7C). deploy.sh, or bundle-run.sh before a drawn run, could ask `xset q` and refuse at once with "the target's monitor is off".

## Notes
TODO
