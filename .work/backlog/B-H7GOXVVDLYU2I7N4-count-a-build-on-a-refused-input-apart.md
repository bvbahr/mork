---
created: 2026-12-07
---

# B-H7GOXVVDLYU2I7N4 Count a build on a refused input apart

## Why
A build on a refused input is counted only as inputs_refused, so builds refused for lateness hide among other refusals.

## Notes
A refused input (server/src/pilot.rs, Received::Refused) counts inputs_refused (server/src/stats.rs) whatever it carried, and a build on it is lost uncounted. Count builds lost to a refused input apart, beside the builds' Denied counts.
