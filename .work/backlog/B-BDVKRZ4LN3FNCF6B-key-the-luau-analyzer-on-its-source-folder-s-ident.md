---
created: 2026-12-09
priority: '2'
---

# B-BDVKRZ4LN3FNCF6B Key the Luau analyzer on its source folder's identity, not the commit alone

## Why
scripts/ui-analyze.sh builds the Luau analyzer from `dep_dir luau`, whose folder is keyed by the pin's commit and its selected paths (scripts/env.sh#dep_dir), but keys the analyzer's store folder on the commit alone (`dep_pin luau`) and takes a cache hit before it looks at the source. At one commit, a path selection that leaves out the analyzer's sources passes on a warm host and fails on a cold one: two keying rules for one input.

## Notes
- Overarching review 11, finding 1. Put the source folder's identity (the name `dep_dir luau` gives it, independent of the checkout) in the analyzer's description in place of the bare commit; check that changing only the pin's paths does not reuse the earlier analyzer. CI's outer cache key covers client/deps.pin, but the shared host store has no such guard.
