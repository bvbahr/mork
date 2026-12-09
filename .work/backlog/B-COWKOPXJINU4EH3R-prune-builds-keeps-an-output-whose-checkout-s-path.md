---
created: 2026-12-09
priority: '2'
---

# B-COWKOPXJINU4EH3R prune-builds keeps an output whose checkout's path cannot be looked up

## Why
D-KMHXC6H3SEWTS7QP removes a build output only on proof that its checkout's path is absent. `-e` and `-L` (scripts/prune-builds.sh) are also false when a parent cannot be searched, so such a live checkout's output reads as dead and `--remove` removes it.

## Notes
From overarching review 15.
- Absent means the nearest existing ancestor is a searchable directory, or is not a directory. Anything else is unknown, at classification and at the re-check before rm.
- prune-builds-test.sh gains the case of a parent with mode 000: listed unknown, kept under --remove.
- It cannot arise on rob1 today (every checkout is the same user's); it lands before any unattended --remove (B-Z2G566HU4QPTEJET).
- The header's limit on unmounted filesystems is the same class and stays a stated limit.
