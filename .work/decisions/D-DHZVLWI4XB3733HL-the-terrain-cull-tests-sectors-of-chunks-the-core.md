---
status: accepted
date: 2026-12-11
read_if:
  - changing how the terrain cull lists pages or how the core keeps the live pages
  - the terrain step or its cull goes over its frame budget
  - sizing a sector or a view distance farther than the shipped one
refs:
  - core/src/pages.rs#PageList
  - core/src/session.rs#SECTOR_CHUNKS
  - capi/src/state.rs#MorkTerrain
  - client/src/terrain_cull.c#terrain_cull_list
  - client/src/terrain_cull.c#terrain_sector_box
---

# D-DHZVLWI4XB3733HL The terrain cull tests sectors of chunks the core keeps the live pages grouped in, then their pages

## Context
The terrain step broke its 3 ms system budget (D-CBCY4M2MH23FPM7A) on the reference machine because its cull tested every live page every frame: up to 22,115 pages at the 128 m view's wide end, about two thirds of them rejected, and tuning that loop moved nothing (L-HG74MGKXZUORH7OS). Only a test that rejects many pages at once bounds a cost that grows with the view. Three places for such a test were weighed: a grouping the core keeps, the cull on a thread of its own, and the cull on the GPU.

## Decision
- The core keeps the live pages grouped by sector, a world-aligned cube of `SECTOR_CHUNKS` chunks a side ("sector", not "block", D-WBK5FRXWG7ZVCJJW), each sector a chain of its pages, and hands the sectors and the chains out in `MorkTerrain` in place of a flat live list.
- The client's cull tests each sector's box first, then each chunk of a sector that may be seen once, then its pages; pages in sectors behind or beside the frustum cost nothing.
- A sector is 4 chunks a side.
- The sector's box takes its high corner from its last chunk's box, and the sector and the page are tested by one function, so that a rejected sector's pages would each have been rejected too and the cull lists what the page-by-page cull did.
- Everything is sized from the session's declared capacities (D-PSG42SGCEEZ762OS): the links from its mesh pages, the sectors from its resident chunks.

## Why
- The core already changes the live set in exactly two places, as a mesh is shown and hidden in the pump, and knows each mesh's chunk there, so keeping the grouping costs O(1) a page off the frame. A grouping the client rebuilt each frame would still grow with every live page; one it kept from changes would be a mirror of the core's live set, which drifts (D-KFVSEX4SLQPSYIIH).
- A cull off the frame thread moves its cost off the budget's figures (the main thread's CPU) while the frame still waits on it, so the figures would stop measuring what they are for; a cull for the last frame's camera would be a visible change.
- A GPU cull would add a compute pass to terrain's GPU share, the tightest budget, and make the runs drawn a delayed read-back; it is the lever for a farther view distance, not this one.
- The edge of 4 rests on an unjudged benchmark on the build host, loaded at the time, and on the judged runs. At 20,081 live pages in a held volume of the base set's shape, edges of 2, 4 and 8 chunks examined 4,098, 5,694 and 9,374 pages in 2,263, 400 and 72 sectors, at a mean of 172, 180 and 238 µs against 398 page by page; 4 costs about what 2 does with a sixth of the sectors, so a smaller table and fewer tests as the view grows. Like the run length (D-ZNEPML7YU2PGJMU4), it trades two costs of the mechanism, so it is a limit of the code, not content.
- The box rounding matters because the frustum test is monotone in a box's corners: a high corner computed as the sector's low corner plus its edge is rounded at another magnitude and can fall below its last page's.
- Three judged frame-unsynced runs on the reference machine, interleaved with three of the base, put terrain-cull p99 at 1,296..1,343 µs against 1,904..2,079 and the terrain step's max at 1,509..1,995 against 2,188..3,199, two of the base's three over 3 ms; terrain's GPU time stayed in its bucket and what is drawn is unchanged.

- The full `20261212T192307Z-scenarios` run on the reference machine confirmed the margin after 840e3908. On main commit 75944808 the [frame-unsynced terrain step](http://10.11.1.21:8765/_/s/blp5torp4s) (`terrain-upload`) peaked at 1,399 µs against 3 ms. The store records a branch claim, not a daily baseline.

## Consequences
- The cull still grows with the pages of the sectors the frustum may see, about two thirds of the page-by-page cost at the base set's view, more than the pages it examines predict (L-C7YAFWHUQ3ZJT4MQ). The next levers, if a view needs them: each sector's pages as a contiguous range, then each sector's chunk positions beside its chain, then the GPU cull.
- The client copies the whole chain links each upload, O(the session's pages) rather than O(the live ones); on the reference machine that is terrain-pages p99 63..70 µs against 45..49.
