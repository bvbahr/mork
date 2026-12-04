# Agent rules for mork

Work here runs through dev-proc (`.work/`). These rules add to it.

## Performance is accounted for in every unit

Every unit's Harvest has a `perf:` line stating the performance work done, the work not done, and the gaps left. Each
gap is fixed before close, recorded as a backlog item marked as performance work, or accepted by a decision that says
why. A unit with no performance surface says so, with the reason. A parent reviews its children's performance backlog
at its finalize, and the closing commit carries the summary. Why: D-N7G7P7MV55V2NHX2.
