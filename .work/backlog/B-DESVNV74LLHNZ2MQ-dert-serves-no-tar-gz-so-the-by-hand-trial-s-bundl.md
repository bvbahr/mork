---
created: 2026-12-10
---

# B-DESVNV74LLHNZ2MQ dert serves no .tar.gz, so the by-hand trial's bundle has no dert link

## Why
The limits DESIGN hands the owner `mise run bundle`'s archive through a dert link, but dert refuses .gz files (`dert serves no .gz files; dert.types in the config can add the type`). The first bundle (2026-12-10, 58 MB) had to be handed over as a path on the build host.

## Notes
Either the owner adds a tar.gz type to dert.types in ~/.config/agentic-tools/config.toml (the owner's file), or the bundle and the results archive travel another way and DESIGN says which. The results archive coming back has the same shape.
