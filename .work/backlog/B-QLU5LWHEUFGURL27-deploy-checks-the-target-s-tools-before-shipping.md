---
created: 2026-12-04
---

# B-QLU5LWHEUFGURL27 Deploy checks the target's tools before shipping

## Why
The bundle's runs need tar, timeout, pkill, pgrep, flock and Xvfb on the target; the scripts start Xvfb themselves (the owner installed xvfb on the reference machine, 2026-12-09). A target that lacks one fails mid-run after the transfer.

## Notes
Check them in one ssh call before the copy, from the same list mise-tasks/prerequisites.tsv keeps for this host.
