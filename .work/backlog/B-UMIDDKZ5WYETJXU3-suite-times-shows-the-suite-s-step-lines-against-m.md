---
created: 2026-12-11
---

# B-UMIDDKZ5WYETJXU3 suite-times shows the suite's step lines against main's last counted run

## Why
scripts/suite-times.sh reads only the Rust tests' junit, so a merge that lengthens a window, client, unit or ui step shows nothing at merge; review 40 found main over budget for three merges that way (finding 2). Wanted whatever the owner answers on drive-calls/2026-12-11-review-40 (non-rust-growth).

## Notes
- The step lines come from test.sh's per-step timing; main's last counted run is in the suite-measure records beside the overarching reviews.
