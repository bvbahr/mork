---
created: 2026-12-11
---

# B-HYBVQ3IN6YLZISO6 Stamp the evidence runs that draw and give them the gate's verdict

## Why
pitch, walkers, action and first-person refuse a missing display (task/no-display-refused) but keep no stamp and never reach budget_run_verdict, so the renderer check (tools/harness/src/verdict.rs#run_verdict) never sees them: on a MORK_DISPLAY whose GL is a software renderer they pass where doll-grounded is refused.

## Notes
- One way: pitch and walkers as harness runs with seats (tools/harness/src/run/frame_run.rs), so they stamp as the frame runs do.
- CI runs all four with MORK_SOFTWARE_RENDER=1, which must stay allowed there.
