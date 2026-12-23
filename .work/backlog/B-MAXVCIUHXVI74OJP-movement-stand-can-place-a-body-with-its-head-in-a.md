---
created: 2026-12-23
---

# B-MAXVCIUHXVI74OJP movement::stand can place a body with its head in a ceiling

## Why
`core/src/movement.rs#stand`, which places a spawn, looks at `ceil(height / 0.5)` layers over the ground. A body exactly 2 m or 1 m tall then stands with its head on a ceiling's face, and `overlaps` counts the ceiling as entered. Over 80 ground layers it happened 55 times at 2.0 m and 60 at 1.0 m, and never at 1.8, 2.2 or 0.8. No shipped kind has such a height, a modder's may.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
- Found by task/slide-rounding (U-3JP2J27SIURVISSZ), which mends the same kind of fault in the step.
- The mend must also change the loop's `below = blocked - tall`, or it can go on forever.
- The same edge may decide which cells navigation takes as standable for such a body; that was not tried.
