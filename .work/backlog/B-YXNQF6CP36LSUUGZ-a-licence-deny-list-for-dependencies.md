---
created: 2026-12-08
---

# B-YXNQF6CP36LSUUGZ A licence deny list for dependencies

## Why
Every named dependency is permissive today, but nothing stops a copyleft or unknown licence from arriving with a new crate, and relicensing later is costly. A deny list checked in CI catches it at the change that adds it.

## Notes
From the founding review's negative space (riff review-1, Lens 3), never recorded until the records sweep of 2026-12-08. cargo-deny's licence check in the check script; a CLA or DCO decision only if outside contributions are ever taken.
