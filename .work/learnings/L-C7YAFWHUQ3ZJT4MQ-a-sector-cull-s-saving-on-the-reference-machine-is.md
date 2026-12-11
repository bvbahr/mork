---
date: 2026-12-11
read_if:
  - changing how the terrain cull walks or skips pages
  - projecting a cull's time on the reference machine from the build host
refs:
  - client/src/terrain_cull.c#terrain_cull_list
  - core/src/pages.rs#PageList
---

# L-C7YAFWHUQ3ZJT4MQ A sector cull's saving on the reference machine is smaller than the pages it skips: about a third of the time for over two thirds of the pages

## Observation
Culling sectors of 4 chunks examined about 28 % of the live pages (5,694 of 20,081) in an unjudged build-host benchmark and took 45 % of the page-by-page cull's mean time there. On the reference machine, in three frame-unsynced runs interleaved with three of the page-by-page base, it took about two thirds of the base's time: terrain-cull p99 1,296..1,343 µs against 1,904..2,079, run for run 65 to 68 %, with the mean and p50 at 61 to 75 %. In the same benchmark, walking each sector's pages as a chain cost within 8 % of walking them as one contiguous range (4 % hot, 8 % with the caches flushed).

## Why it matters
The pages examined are not the whole of the cull's cost on the reference machine, so a cut in them saves less there than the build host shows: projected from the build host, the sector cull's p99 was about 0.9 ms, and it measured 1.3. Judge a cull change by interleaved runs there (L-YI4MHUBTJH6IPEKV), and look past the pages examined, at what a page costs to reach, before taking the next lever.
