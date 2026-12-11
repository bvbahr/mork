---
created: 2026-12-10
---

# B-DO4C37PNOMGWN74Z Refuse a drawn run at once when the reference machine's monitor is off

## Why
A drawn run deployed to the reference machine while its monitor is in DPMS off fails late and unexplained: walkers' watching client exits, and frame outlives its 720 s guard after its wait for a quiet host, main and branch alike (task/night-tune, 2026-12-10). A screen in DPMS off holds presentation to about once a second (L-BPTSVAKYFEEHHH7C). deploy.sh, or bundle-run.sh before a drawn run, could ask `xset q` and refuse at once with "the target's monitor is off".

## Notes
From task/night-tune's close (U-C6Q227MPER5U6YTO, 171c2dff), its process line: nothing covered it. Seen on main and the branch alike, so it says nothing about the change under test, and each such run costs its guard's time on the reference machine and a rerun. Where it goes: scripts/deploy.sh, or scripts/bundle-run.sh before a drawn run (the measured scenarios' frame-unsynced and ui-screen parts among them).
