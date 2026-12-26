---
created: 2026-12-26
priority: '1'
---

# B-ZR5I2MMP3GBEVHOT The main checkout is free while CI runs on a merge

## Why
While CI runs on a merge, 14 to 23 minutes, `integrate` holds the main checkout: a commit there meanwhile, records too, stops it ("main moved"). So the next merge cannot be prepared and no record can be written, by either lead. About 8 of 51 hours went by so (measured 2026-12-26). The owner agreed the same day to have it changed.

## Done-when
- after the push, records and the next squash can be committed on main while CI runs, and `integrate` still ends with the merge's log record on origin's main
- a second code merge is not pushed before the first one's CI has ended green, and a red run is still told and logged as today
- the checks that guard the push (clean, at the merge's commit, the gate accounted for, the count of merges since the last review) hold as before
- `scripts/integrate-test.sh` covers a commit made on main during the wait, by this lead and by another

## Notes
The wait asserts the checkout and origin in four places (`assert_checkout`, `assert_origin`, `log-commit`'s child check) and `prune-builds` runs from the same checkout. The log commit has to go on top of whatever main holds by then.
- The gate's rule in the same change (D-DOPSLJLRFM5PMA55, AGENTS.md's integrate paragraph), told to the owner on 2026-12-26: a green branch run is reused where the trees are the same outside .work/, since records commits of either lead otherwise undo it; and a counted run of the squash on the measuring host stands for the local mise run test, when that host is free. Five such runs took 356 to 424 s with their builds, mise run test in a gate here 6 to 20 min. A void run (exit 3) is run again or taken here.
