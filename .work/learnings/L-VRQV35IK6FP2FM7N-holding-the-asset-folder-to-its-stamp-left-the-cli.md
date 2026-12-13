---
date: 2026-12-09
read_if:
  - you change how the content load reads or checks the asset folder
  - you weigh the cost of a check inside the content load
refs:
  - core/src/actors/stamp.rs#Stamp
  - capi/src/actors.rs#kind_files
---

# L-VRQV35IK6FP2FM7N Holding the asset folder to its stamp left the client's start-up content marks unchanged

## Observation
Holding the asset folder to `assets.json` through its stamp (task/asset-packs, `Stamp::load` and
`Stamp::validate_against_assets` inside `kind_files`) left the client's start-up content marks unchanged on the
reference machine: content-footprint 14.60 ms before (main e677f954) and 13.50 ms after (3a72a092), content-load
10.23 ms before and 10.13 ms after, means of two interleaved frame runs a side (`mise run deploy U-HHOROA5CM6S4EFSS
frame`), each on a quiet host. The footprint's drop is most likely run-to-run noise, not the change.

## Why it matters
Reading, parsing and comparing one small stamp per load costs nothing the marks show, so later steps need not avoid
the check for speed. What this does not show: Windows' load was not measured (the reference machine is Linux; CI's
headless `windows-run` tests the cross-build on Windows without measuring load timings, and Windows world drawing is
tracked in B-QIIXAJKYZDVFKWZY), and two samples a side do not establish how small a difference
the marks resolve, so a regression smaller than their spread (about 0.8 ms on content-load after) would not show.
