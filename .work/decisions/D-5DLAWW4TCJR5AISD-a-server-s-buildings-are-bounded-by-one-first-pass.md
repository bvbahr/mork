---
status: accepted
date: 2026-12-29
read_if:
  - you add a field to the buildings content, or a check that reads it
  - you change a limit on what a server's buildings may be
refs:
  - core/src/content/buildings/validate/limits.rs#check_limits
  - core/src/content/buildings.rs#MAX_BUILDING_CHECK_VOXELS
---

# D-5DLAWW4TCJR5AISD A server's buildings are bounded by one first pass, the work of checking them included

## Context
A client checks every buildings file a server sends it, before it joins. The checks ran over whatever the file named first and bounded it afterwards, so a file could make the client take memory or time out of all proportion before it was refused.

## Decision
One pass goes over every count, length and coordinate of the buildings content before anything else reads it, and refuses with C00. The work of checking is bounded there too: at most 16,000,000 voxels over all variants of all plans. A field added to the format states its bound in that pass, which takes each struct apart field by field, so that one without a bound doesn't compile. A limit is no tighter than the checks behind it need, unless its own comment says what work it holds down.

## Why
- Bounding each check on its own had left gaps three times, as each check trusts what another was to have looked at.
- Single limits don't bound the sum: plans, layouts, looks and stretches that are each legal take minutes together.
- The bound is the client's, not the server's to raise, since the client is whom it protects.

## Consequences
- The dearest file found that passes takes up to 2.7 s of checking on an i7-4790. All sets we ship take 10 to 15 ms.
- Trim has a bound of its own, in bytes. It is laid no further than there is room for.
- Four limits are tighter than the checks before them: roles of a look, names, loft windows of a roof, a chimney's shoulder.
