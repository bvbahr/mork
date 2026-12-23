---
created: 2026-12-23
---

# B-5YQWF5D2KFHSTFP5 A finished route field could go stale only for the columns it read

## Why
A build starts over only for a change in a column it has read (U-XPX2QVLH4PW5QHTI). A field already placed still goes stale for any change in its box, so it is built again for ground no route of it touches.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
- The set of columns read would have to be kept with each placed field, some 4,000 B a slot.
- Not measured: how often a placed field goes stale for a column it never read.
