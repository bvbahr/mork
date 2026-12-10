---
created: 2026-12-10
---

# B-KYAXFY34D24I3S7G Count the content parses at start

## Why
Perf work. Shared content is parsed more often than it is read: at start the seed parses the --content folder once, then footprint and load each parse the cache entry, and a fetched entry is parsed three times (the net thread's verification, footprint, load). Today the count is read off the code, not measured, so a change that adds a parse goes unseen. An instrument beside the content marks would count them; footprint and load could then share one parse of an entry if the count or its time ever shows in start or join time.

## Notes
Count the content parses at start: an instrument beside the content marks, so the one parse the seed adds (the --content folder read once, then footprint and load each read the cache entry) is measured rather than read off the code. perf. Nothing pulls it now. From task/content-cache (U-5WU43LBYFG2INPNX).
- slice/cache (U-MXTSFWNDMKIC4E7Y) merged its "footprint and load share one parse" item here: on the reference machine (task/content-fetch, one sample) a fetched entry's footprint parse took 0.415 ms and its load's 0.309 ms (0.160 and 0.074 ms warm), against 55.5 ms connect-to-joined with a fetch and 15.3 ms from the cache, so sharing them is not worth the coupling now. The verification parse's own time waits on B-7LYG4K56XVKTE2EC.
