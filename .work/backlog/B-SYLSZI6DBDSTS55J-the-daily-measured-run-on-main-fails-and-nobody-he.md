---
created: 2026-12-22
---

# B-SYLSZI6DBDSTS55J The daily measured run on main fails and nobody hears of it

## Why
The daily run (scripts/scenarios-daily.sh) ended before measuring anything every night from 2026-12-16 at the latest to 2026-12-21: the results store would not pull, because four images in it are readable by their owner's account alone and git takes them for changed. The lead found it by chance, six nights later. While it is down, a regression on main that no merge's own runs caught goes unseen.

## Done-when
- a daily run that ended before it measured is told to the lead at the next drive pass
- files in the store that git cannot read do not stop the run

## Notes
- The four files are the owner's to open (asked 2026-12-22); until then every night fails alike.
