---
created: 2026-12-23
---

# B-3P4KORDWFUP7U5XL A scenarios flag whose machine setup is gone can only wait

## Why
A run that breaches a budget is flagged until another run of the same machine and setup confirms or clears it. When the setup is gone, as powersave is since 2026-12-23, no run can, and nothing in the store abandons the flag. Its messages then ask for a confirming run that cannot be taken.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
Found with task/suite-governor. The store's one anchor, `scenarios@rob1`, was also read on powersave: the first full scenarios run that passes on performance is to be pinned (`scripts/scenarios-store.sh pin <id>`).
- 20261223T191428Z-scenarios is pinned as rob1's anchor on performance. The old flags are still in the store.
