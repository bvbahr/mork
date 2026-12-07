# Agent rules for mork

Work here runs through dev-proc (`.work/`). These rules add to it.

## Pillars

`PILLARS.md` holds the rules every change is held to, with the reasons. Read it before changing code.

## Unit records live on main

`.work/` is edited on main only. An agent working on another branch reports its evidence and harvest to the lead,
who records them on main; a branch that edits `.work/` grows a second copy of the record that drifts from the first.

## Drive

- parallel: what the host can carry, which each host sets under `## Drive` in its untracked `CLAUDE.local.md`
- setup: `mise install` and `mise run setup` in the worktree; build output goes under `MORK_BUILD`, which each host sets
- test: the unit's own suite as its plan names it (`mise run test`); measurements run on rob1, the reference machine, through `mise run deploy`
- owner-only: feel and visuals judged in play, budgets and scope calls, anything sent to another project
- review: the unit's `## Evidence`, with shots and logs linked through dert
- integrate: merge to main once the branch tip builds and passes and an Opus review is addressed; push main and prune merged branches

## Performance is accounted for in every unit

Every unit's Harvest has a `perf:` line stating the performance work done, the work not done, and the gaps left. Each
gap is fixed before close, recorded as a backlog item marked as performance work, or accepted by a decision that says
why. A unit with no performance surface says so, with the reason. A parent reviews its children's performance backlog
at its finalize, and the closing commit carries the summary. Why: D-N7G7P7MV55V2NHX2.

## Development status

`mork` is pre-pre-alpha, and as such, breaking changes are expected.
`mork` owes no backwards compatibility.
It is always valid to break compatibility if fixing tech debt (improving maintainability).

