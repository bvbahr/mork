---
phase: execute
parent: U-X5SCOV2KF2G6VDXU
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - 'Measured and in Evidence, each with the host it was taken on and whether that host''s timing counts: the bundle archive''s bytes, `mise run bundle`''s wall time cold and with the build already made, and trial.sh''s results archive step (bytes and time) after a full view trial'
  - Each of those figures has a call, with its reasons, on whether it needs a standing figure or a bound; one that does is added to the line its script already prints, not to a parallel report
  - 'Every budget among them is the owner''s: asked on a sheet whose recommendation pi has checked, the unit held awaiting the owner'
---

# task/bundle-cost

## Purpose
Know what packaging a trial costs before the owner's machine pays it: the bundle archive the owner downloads and unpacks, the time `mise run bundle` takes here, and the results archive trial.sh writes there after every trial.

## Scope
In: measuring the three; a call per figure on a standing figure or a bound; any standing figure added to the line bundle-archive.sh or trial.sh already prints; the owner's sheet for any budget.
Out: shrinking the bundle (B-QC7NA3U4P2F2E7IH); how the archives travel (B-DESVNV74LLHNZ2MQ); setting a budget, which is the owner's.

## Context & constraints
- bundle-archive.sh already prints the archive's size (`bundle: <path> (<du -h>)`) and deploy.sh the bundle folder's; trial.sh prints only the results archive's path.
- Timings on the build host (gpc21, always loaded) are indicative only; the reference machine's run the results archive step as the owner's machine would. The reference machine builds nothing, so `mise run bundle` is timed on the build host alone, where it runs.
- The owner's bundle at 85ccf750cb (served at files.lan) is not touched.

### Origin
Promoted from backlog: B-EUUGFBCFZL2CCRLN perf: measure the bundle archive's size and the packaging's time

### Why
perf (task/trial-driver). Nothing measures the bundle archive's size, nor the time `mise run bundle` (scripts/bundle-archive.sh) and trial.sh's results archive (`trials-<host>-<name>.tar.gz`, rewritten after every trial) take, so the packaging's cost is unknown before the owner's machine runs it.

### Notes
Measure both on the build host and the reference machine and record them: the archive's bytes, `mise run bundle`'s wall time cold and with the build already made, and trial.sh's archive step after a full view trial. Related: B-QC7NA3U4P2F2E7IH (shrink the deploy bundle).


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
