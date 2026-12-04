---
created: 2026-12-04
priority: '1'
---

# B-WO2TYSL3V5FJNEGE Deploy built bundles to rob1 instead of building there

## Why
Owner's idea (2026-12-04). Building on rob1 drags the whole toolchain and the repo's history there (git bundles, mise installs, cmake pins, a worktree per unit), makes every rob1 run wait on a slow build, and measures a binary nobody ships. The foundation's builds are already portable: zig cc with a checked glibc 2.31 floor, no CPU-specific flags, so this host's i7-11700KF builds run on rob1's i7-6820HQ.

## Notes
A mise task that builds the release bundle here (binaries plus content and the bench and check scripts the run needs), copies it to a folder named after the unit and commit on rob1, runs the named bench or check there, and pulls the logs back. rob1 then needs only a shell and its GPU driver. Sanitizer runs stay on the build host, since their runtimes tie them to its compiler. Belongs right after foundation merges, before the composer or world slices measure on rob1. The UI spike's ImGui and Luau build is not on zig yet, so spikes keep the current way.
