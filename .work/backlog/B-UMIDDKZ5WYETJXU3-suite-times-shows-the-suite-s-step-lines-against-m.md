---
created: 2026-12-11
---

# B-UMIDDKZ5WYETJXU3 suite-times shows the suite's step lines against main's last counted run

## Why
scripts/suite-times.sh reads only the Rust tests' junit, so a merge that lengthens a window, client, unit or ui step shows nothing at merge; review 40 found main over budget for three merges that way (finding 2). The owner ruled on 2026-12-12 (review-40 sheet, `AGENTS.md` Adding a test item 5) that a unit lengthening any non-Rust step takes a counted `mise run suite-measure` before merge; having `suite-times` compare step lines automates spotting that growth.

## Notes
- The step lines come from test.sh's per-step timing; main's last counted run is in the suite-measure records beside the overarching reviews.
