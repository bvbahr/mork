---
date: 2026-12-04
read_if:
  - you stop a remote or background run and everything it started
  - a server outlives the script or connection that started it
refs:
  - scripts/bundle-run.sh
  - scripts/env.sh#kill_tree
---

# L-DC3NCOM2VDYIVQR5 A run that must die with its connection needs an explicit process-tree kill

## Observation
timeout puts its child in a process group of its own, so a pty hangup from a dropped ssh session misses it and the server keeps running. A command started in the background of a non-interactive shell ignores SIGINT, so a test that sends INT proves nothing; send TERM or use a real terminal.

## Why it matters
Both leave processes running on the reference machine that skew the next measurement.
