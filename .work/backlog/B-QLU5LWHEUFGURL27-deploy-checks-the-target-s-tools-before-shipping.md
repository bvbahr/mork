---
created: 2026-12-04
---

# B-QLU5LWHEUFGURL27 Deploy checks the target's tools before shipping

## Why
The bundle's runs need tar, timeout, pkill, pgrep and, for hosts without a display, xvfb-run on the target. rob1 has them, but a new target fails mid-run after the transfer.

## Notes
Check them in one ssh call before the copy, from the same list mise-tasks/prerequisites.tsv keeps for this host.
