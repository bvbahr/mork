# Agent rules for mork

Work here runs through dev-proc (`.work/`). These rules add to it.

## Pillars

`PILLARS.md` holds the rules every change is held to, with the reasons. Read it before changing code.

## Where unit records are edited

A branch edits its own unit's documents (`STATE.md`, `DESIGN.md`, `PLAN.md`) in the same commits as the code they
describe, so the evidence travels with the change. Everything else under `.work/` (decisions, learnings, the backlog,
other units) is edited on main by the lead, from what the branch's agent reports: two branches editing one record grow
two copies of it that drift apart (owner, 2026-12-08).

## Drive

- parallel: what the host can carry, which each host sets under `## Drive` in its untracked `CLAUDE.local.md`
- setup: `mise install` and `mise run setup` in the worktree; build output goes under `MORK_BUILD`, which each host sets; `mise run prune-builds` lists the outputs there whose recorded checkout is gone, and as unknown those it cannot judge; `--remove` removes the former only (`scripts/prune-builds.sh`)
- test: the unit's own suite as its plan names it (`mise run test`), whose time is judged only on a measured run (`mise run test --measured`, bare), which takes the host's measurement lock (the file MORK_MEASURE_LOCK names) itself: shared for its builds, then, after it waited without the lock for a quiet host for as long as `TEST_QUIET_WAIT_SECONDS` allows (`mise.toml`), exclusively, judging the load again under it, so `flock -s` builds and deploys' builds go on while it waits; exit 3 is a void run, failed or not, to be run again (`scripts/test.sh`)
- build host: rob1, where agents build and the suite's time is judged (D-4DCUEZRCVRYPM5K4)
- reference machine: rob1 (the owner, 2026-12-10, while britkab2 is under maintenance; it is also the build host), where every other measurement is taken and every budget of the game judged; its hardware and what a measured run there needs are in its decision (`dev-proc find reference machine`). Records, docs and code call it the reference machine and name it only here and in its decision. A measurement runs there through `mise run deploy <unit> <run>`, bare: deploy builds here, ships a bundle and runs it there, and the run waits for a quiet machine without the reference machine's measurement lock, then takes it exclusively itself, as the suite's measured run does, while a run there that measures nothing takes it exclusively without the wait and is never void (`scripts/deploy.sh`, `scripts/bundle-run.sh`), with the host's config pointing `MORK_DEPLOY_HOST` and `MORK_DEPLOY_LOCK` at it
- owner-only: feel and visuals judged in play, budgets and scope calls, anything sent to another project
- review: the unit's `## Evidence`, with shots and logs linked through dert; CI's shots come from its run's `shots-<job>` artifact, kept for as long as `ci.yml` says, fetched with `scripts/ci-shots.sh <run id> <folder>`, and the evidence cites the fetched copy
- integrate: merge to main once the branch tip builds and passes and a review is addressed; push main and prune merged branches, then their build outputs with `mise run prune-builds --remove`, unattended (the owner, 2026-12-09), reporting the unknown folders it lists with their sizes

## Performance is accounted for in every unit

Every unit's Harvest has a `perf:` line stating the performance work done, the work not done, and the gaps left. Each
gap is fixed before close, recorded as a backlog item marked as performance work, or accepted by a decision that says
why. A unit with no performance surface says so, with the reason. A parent reviews its children's performance backlog
at its finalize, and the closing commit carries the summary. Why: D-N7G7P7MV55V2NHX2.

## Development status

`mork` is pre-pre-alpha, and as such, breaking changes are expected.
`mork` owes no backwards compatibility.
It is always valid to break compatibility if fixing tech debt (improving maintainability).

