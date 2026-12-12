---
created: 2026-12-12
---

# B-ZUUK5KMW4SSQJQCZ Perf: separate frame-beams loading misses from terrain p99 scatter

## Why
On one build, terrain p99 ranged from about 9 to 25 ms and two of four attempts missed near-meshed. The owner's exception covers the two GPU limits on valid visits, not missing marks or the cause of the spread.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
Performance work from U-5DSCAMANDQYKV3QI. Separate incomplete loading from variation among valid visits. Compare the published and listed distributions and both tails from beam-exposure; they do not establish overlap. Keep the ordinary acceptance workload and validity rules intact.
