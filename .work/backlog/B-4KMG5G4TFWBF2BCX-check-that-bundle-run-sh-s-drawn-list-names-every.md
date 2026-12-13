---
created: 2026-12-11
---

# B-4KMG5G4TFWBF2BCX Check that bundle-run.sh's drawn list names every run whose script draws

## Why
scripts/bundle-run.sh's `drawn` list decides which runs hand the renderer gate their render path; a new drawing run left off it escapes the gate silently. task/no-display-refused left the check out as optional, and scripts/measure-test.sh's header no longer claims it (review 41, finding 6). B-HYBVQ3IN6YLZISO6 covers the unstamped evidence runs, not the list.

## Notes
- Check that every script invoked by `scripts/bundle-run.sh` that opens a window or draws (e.g. calls `window_client` or a frame/screen script) appears in `bundle-run.sh`'s `drawn` list, either in `scripts/measure-test.sh` or a `tools/harness/tests/checkout.rs` test.
- Keep `PILLARS.md` Agreements updated if a new checkout check is added.
