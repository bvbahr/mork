---
created: 2026-12-11
---

# B-4KMG5G4TFWBF2BCX Check that the harness's drawn list names every run whose script draws

## Why
tools/harness/src/runs.rs's `drawn` flag (moved from scripts/bundle-run.sh in S6) decides which runs hand the renderer gate their render path; a new drawing run left off it escapes the gate silently. task/no-display-refused left the check out as optional, and scripts/measure-test.sh's header no longer claims it (review 41, finding 6). B-HYBVQ3IN6YLZISO6 covers the unstamped evidence runs, not the list.

## Notes
- Check that every script invoked by `scripts/bundle-run.sh` that opens a window or draws (e.g. calls `window_client` or a frame/screen script) has `drawn: true` in `tools/harness/src/runs.rs`, either in `scripts/measure-test.sh` or a `tools/harness/tests/checkout.rs` test (closes at S8 when every window opens through the table).
- Keep `PILLARS.md` Agreements updated if a new checkout check is added.
