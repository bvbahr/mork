# Agent rules for mork

Work here runs through dev-proc (`.work/`). These rules add to it.

## Priorities

The playable game comes first: a survival game, reached milestone by milestone. Clean code, internal consistency,
proper engineering practices and overarching coherence serve it: maintainable means cheap to change where and when
the game will change. Tech debt, a short cut that accrues interest, never reaches main (the tracer rule, under Drive).
Pursued for its own sake, maintainability breeds nitpicks that breed more (owner, 2026-12-16), so a finding is acted
on only when it names a concrete cost: a bug, a change it blocks, or a reader it misleads. Anything else is a nit
(dev-drive's end of a review).

## Pillars

`PILLARS.md` holds the rules every change is held to, with the reasons. Read it before changing code.

## Where unit records are edited

A branch edits its own unit's documents (`STATE.md`, `DESIGN.md`, `PLAN.md`) in the same commits as the code they
describe, so the evidence travels with the change. Everything else under `.work/` (decisions, learnings, the backlog,
other units) is edited on main by the lead, from what the branch's agent reports: two branches editing one record grow
two copies of it that drift apart (owner, 2026-12-08).

## Drive

- host: what differs from one host to another lives in an untracked `AGENTS.local.md` at the top of the main
  checkout, never in a tracked file. That covers its paths, whether it builds and runs locally, where its
  agent-herder role config lives, the tmux session pi runs in, the parallel work it carries, and the hosts it measures and deploys on. A
  Claude lead loads it through an untracked `CLAUDE.local.md` beside it that holds `@AGENTS.local.md`. Every other
  agent is pointed to it here. A worktree has no copy of its own.
- parallel: how many tasks each lead works on at once, set in the host's `AGENTS.local.md` (owner, 2026-12-18).
  Under agent-herder's drive it is what the host can carry.
- roles: lead subagents design; code is written by the coder model and every review (unit and design reviews, verify
  passes, the check of a recommendation to the owner, the overarching review) is done by the review model, both models
  set by agent-herder's roles (the owner, 2026-12-18: the host file points to them and names no model), each run where
  its role puts it: a claude model as the lead's own subagent, a pi model herded in the branch's worktree (or the repo
  top, so the owner can watch and step in), an agy model run by the lead. A review stays read-only whatever runs it:
  under pi it runs with `--tools read,grep,find,ls,report` (read-only apart from reporting its progress), and
  elsewhere, where the tools are not held to it, the brief states the read-only rule. When a review cannot run git, its
  brief carries what git would say (the diff, the log, the files changed), and every review brief names the review's
  output: findings for a review, a verdict per finding for a verify, a verdict per recommendation for a check before the
  owner's sheet. A unit review's brief also carries its dispatched CI run's test times (Adding a test, item 5) and the
  diff of `server/tests/servers.txt`, and asks whether each new entry's reason holds (Adding a test, below). Every
  review brief asks each finding to state its cost (Priorities), and asks the reviewer to check each claim against the
  files before it calls a finding carried out, to keep the output's stated format, and to propose nothing it was not
  asked for, as a review model's first pass slips on all three (the lead's verification still follows). A coder's
  brief has it bound each long run (the
  suite, a build) in wall-clock time (`timeout 10m mise run test`), as a hung test inside one tool call reports nothing
  until the runner's silence rule fires
- ci: GitHub Actions, used only as compute, never pull requests (the work runs through dev-proc). Gitea does not
  mirror to GitHub (owner, 2026-12-18), so a commit CI must see is pushed to the `github` remote as well as to
  origin: push the branch to both, then `gh workflow run ci.yml --ref <branch>`, wait on that run with `gh run watch <id> --interval 120` (the default 3 s,
  times several agents, spends GitHub's API limit). A merge needs its code passed by one of two routes (`integrate`),
  which don't prove the same: the gate `mise run gate` notes is check, analysis and test on this host, with no Windows
  jobs, no Scenarios step and no comparison with main; a green dispatched run of the branch has all of those (its
  windows-run job runs windows' cross-build on a real Windows runner). What the gate leaves out is shown by main's run
  after the merge, so dispatch a branch run first for a change that touches what only CI has (Windows, the drawn
  scenarios). No merge waits for main's run: `mise run main-runs` prints every run on main since the last overarching
  review that is not green and every code commit without one (a run dispatched at that commit on another branch counts),
  and fails while one is unfinished or missing; a red one gets a merge of its own
- setup: `mise install` and `mise run setup` in the worktree; build output goes under `MORK_BUILD`, which each host sets; `mise run prune-builds` lists the outputs there whose checkout is gone, as their record or else the paths their build names show it (D-KMHXC6H3SEWTS7QP), and as unknown those it cannot judge; `--remove` removes the former only (`scripts/prune-builds.sh`)
- test: the unit's own suite as its plan names it (`mise run test`), whose time counts only on a measured run (`mise run test --measured`, bare, on the measuring host and its performance governor, judged against `TEST_PERFORMANCE_BUDGET_SECONDS` in `mise.toml`, as the build host's load would void it: see measuring host, below), which takes the host's measurement lock (the file MORK_MEASURE_LOCK names) itself: shared for its builds, then, after it waited without the lock for a quiet host for as long as `TEST_QUIET_WAIT_SECONDS` allows (`mise.toml`), exclusively, judging the load again under it, so `flock -s` builds and deploys' builds go on while it waits; exit 3 is a void run, failed or not, to be run again (`scripts/test.sh`)
- test cadence (owner, 2026-12-17, drive-calls/2026-12-17-suite-cost): a unit iterates on its affected tests and runs
  the full suite once, on the candidate it sends to review, again only when later changes invalidate that evidence,
  coverage is unclear, or its plan requires it: the suite is dear and a repeat on unchanged inputs finds nothing, while
  CI, measured runs, the merge gate and the records-only exception stay for what a unit's own runs cannot catch
- light-test: a change to `.work/` only runs `dev-proc check`, as no check, analysis or test reads it and it starts no CI run (cadence, below)
- build host: the host the agents run on, named in its `AGENTS.local.md`, where agents build and run the suite unmeasured (D-RU5OXNOXJ2EKDEIZ)
- measuring host: a quiet machine the agents do not develop on, named in the build host's `AGENTS.local.md`, where the suite's measured run is taken, on the performance governor, and its time judged (D-P3OJF4OCK3VFPXCE, D-4DCUEZRCVRYPM5K4); the reference machine's runs count on the performance governor alone too; the build host takes it there with `mise run suite-measure [commit]`, so that the run is of a commit, not of a working tree, and its judgement stays the suite's own, with the build host's config pointing `MORK_SUITE_HOST` at it (`scripts/suite-measure.sh`)
- reference machine: rob1 (the owner, 2026-12-10, while britkab2 is under maintenance; it builds nothing), where every other measurement is taken and every budget of the game judged; its hardware and what a measured run there needs are in its decision (`dev-proc find reference machine`). Records, docs and code call it the reference machine and name it only here and in its decision; a dated measurement may keep the name of the machine it ran on. A measurement runs there through `mise run deploy <unit> <run>`, bare: deploy builds here, ships a bundle of the measured view's content tree (`content/measured`, the view the budgets are set at; archives and playtests keep the shipped default, and a measuring run from a bundle of any other tree is refused) and runs it there, and the run waits for a quiet machine without the reference machine's measurement lock, then takes it exclusively itself, as the suite's measured run does, while a run there that measures nothing takes it exclusively without the wait and is never void (`scripts/deploy.sh`, `scripts/bundle-run.sh`), with the host's config pointing `MORK_DEPLOY_HOST` and `MORK_DEPLOY_LOCK` at it. A deploy runs alone in its checkout: no commit or local test there until its logs are back, as it builds in the checkout's build folder and stamps its commit (L-7AXGZLQWRJYLKZRV)
- shelf stores: `scripts/shelf.sh` finds `scenarios/` and `sizes/` on the project's `dert shelf` unless
  `MORK_SCENARIOS_STORE` or `MORK_SIZES_STORE` respectively is set. An override must name an existing directory;
  without one, shelf lookup must succeed. The daily timer still needs `MORK_SCENARIOS_STORE` in the host's config: its `mise x` may not
  have dert on PATH
- measured scenarios: the game's budgets are judged by `mise run deploy <unit> scenarios` (`scenario-world` for the
  world alone), which fails at once on any figure over its budget and keeps every judged or void run in the scenarios store
  as a branch's claim unless `MORK_SCENARIOS_KIND` says main or
  bisect, compared with the last standing main-line runs (as many as `tools/harness/src/scenarios/store.rs`'s
  `BASELINE_RUNS`) and the pinned anchor (`scripts/scenarios-store.sh
  pin <id>`, the lead's or the owner's to move; with none pinned the daily run is held). A main-line run that is
  flagged or failed is run again on its commit (`MORK_SCENARIOS_CONFIRMS=<its id>`) before anything is filed, and
  only a confirmed one enters a baseline. The build host's `mork-scenarios.timer` (`scripts/scenarios-daily.sh
  --install`) runs main daily: comparisons owed, confirmations and void retries first, then main's head unless every
  commit since each scenario's last valid main-line run changed only `.work/` or Markdown outside `content/`; at most
  store.rs's `DAILY_CAP` runs a day hold the reference machine, a void one that held its lock counted. The order of the other runs of a
  day is the lead's rule: units' claims first, then confirmations, then bisect midpoints. Budget headroom over the
  runs is `harness scenarios headroom <store> <runs>`, the evidence for proposing a budget change to the owner
- owner-only: feel and visuals judged in play, budgets and scope calls, anything sent to another project
- review: the unit's `## Evidence`, with shots and logs linked through dert; CI's shots come from its run's `shots-<job>` artifact, kept for as long as `ci.yml` says, fetched with `scripts/ci-shots.sh <run id> <folder>`, and the evidence cites the fetched copy
- integrate: merge to main once the branch tip builds and passes and a review is addressed (`reviews` below); at the
  merge commit, before anything else is committed in the main checkout, main is pushed, as CI runs only the tip a
  push leaves (a records-only `.work/` merge starts no CI run and owes no size line; see `cadence` below); then the
  merge is logged and the record pushed; then prune merged branches, then their build outputs with `mise run
  prune-builds --remove`, unattended (the owner, 2026-12-09), reporting the unknown folders it lists with their sizes;
  and last, as it takes minutes, for every code merge `mise run sizes` records its bundle's sizes on the shelf, as
  `mise run sizes results <archive>` does a trial's results archive when one comes back (D-KYQJMLQT7PWN4AUQ); only the
  lead runs the bare `mise run sizes`, as a line names its commit (of a merge, the log commit, whose code is the
  merge's) and not its branch, so a reader takes main's lines by ancestry and the first line of a key. Once the squash
  merge is committed on main with its `Work:` trailers, `mise run integrate
  <unit> <branch> [--reuse-ci] [--review-fix <review>:<finding>]` does all of it, in that order, and logs the merge on
  the project unit (`cadence` below). Only tested code is pushed (owner, 2026-12-27): first, without the lock on main,
  `mise run gate` in the branch's worktree, where nobody works while it runs, puts a clean commit through check,
  analysis and test and notes it; `integrate` merges code that a noted commit holds, the top-level `.work/` left out,
  or, with `--reuse-ci`, that a green `ci.yml` run of the branch tested, naming the run and tree. The lock on main is
  then held without a break from the squash, through `mise run integrate --check <branch> [--reuse-ci]`, which asks the
  same of what is staged, the commit of exactly that, with nothing staged anew, and `integrate`. If main got new code,
  take it into the branch and gate again. Of a stacked branch, compare its difference before and after main is taken
  in. A records merge owes no gate. Integrate pushes main to origin, then github at the same commit, both through the
  pre-push guard, waits for no CI run, and begins with `main-runs`, going on whatever it says. A merge found on origin
  is judged all the same, unless this command's record says it was. It refuses a checkout that is not clean (untracked
  files too), a pre-push guard that is not installed or is passed over, a github main it cannot read or that is ahead
  or apart, an empty diff, a project log it cannot read whole or whose last line lacks its newline, a code commit of
  main since the last review's with no counted or review-fix record (so a run that stopped after its push is caught by
  the next one, whose refusal names the record to log on main), an exemption, in any mode or retry, that names no
  finding of a logged overarching review, a push, to origin or github, whose merge has a second parent or sits over a
  commit the remote lacks that changes code (the push carries the whole ancestry), and a branch whose tip moved, all
  before it writes or pushes anything; looks a few times for the CI run of main's push; prunes the branch only when
  its tip is proved integrated
  (a squash is no ancestry: the proof is that merging the tip into the merge commit's parent gives exactly the merge
  commit's tree, else the branch is kept and reported), removing only clean, unlocked `agent-*` worktrees directly under
  `.claude/worktrees` and never forcing or removing the demo's; and is run again at the same commit after a stop,
  before anything else is committed once the record is, finishing a log record it wrote but did not commit
  (`scripts/integrate.sh`)
- demo: demo servers for the owner's play run from the `.claude/worktrees/demo` worktree (detached; check out the
  commit to play and build there), after `scripts/content.sh` there: a clean server on `:7777` as `mork-server --listen
  0.0.0.0:7777 --content <MORK_OUT>/content/<set> --data <the host's demo data folder>` beside a second, impaired server
  on `:7778` with its own data folder and `--link-latency-ms 50 --link-loss-permille 20` (owner, 2026-12-13,
  `impaired-play: second-server` and `prediction-latency: rtt-100`: the server adds 50 ms and 2 % loss on its sending
  end, matching the client's 50 ms and 2 % for a 100 ms round trip and 2 % independent per-direction loss); the owner's
  client is built from the same commit; a content change to a structural mechanism needs a fresh data folder, since the
  save's identity check refuses it; the counters the servers print on stop go into the milestone's evidence
- cadence: every third merge to main an overarching review is performed (below); each merge logs its CI run on the
  project unit, and a counted merge its count, "drive: <unit> merged <commit>, CI <run id> unfinished; merge n of 3
  since the review at <commit>" ("CI none seen" when the run was not listed yet), so a line missing either reads as
  incomplete, and the run is main's push of that commit, not the branch's dispatch (a merge that reused a branch run
  adds ", gate: run <id> of the branch, tree <tree>" after its CI); a performed review is logged, by the lead, by hand,
  under the project unit's `## Log`, once `mise run main-runs` passes, its red runs reported with the review, the lock
  on main held from that run to the line's commit, as "review <n>: merge 0 of 3 since the review at <commit>" (a record
  opening "review <n> (<from>..<commit>):" ends
  "; the count restarts here, merge 0 of 3 since the review at <commit>"), from which
  `mise run integrate` counts, refusing a log it cannot read and a fourth counted merge before the next review; a
  merge that only fixes an overarching review's findings does not count toward the three and logs "(review-fix
  <review>:<finding>, not counted)", naming what it repairs so that an exemption is a claim a reader can check, though
  the next review's range still covers it; nor does a merge that changes only `.work/` (records, no code), as the
  owner ruled on 2026-12-11; such a merge also owes no CI run and no size line, and its log line says "(records)" (the
  owner, 2026-12-13): neither reads a records-only diff
- ladder (owner, 2026-12-16): the current milestone's PLAN.md keeps a ladder of its player-visible rungs in order,
  each with its dependencies and how far it is, as the critical path to the next playable. Each pass's project log
  line or report names the progress on it, so time spent off it shows
- slots (owner, 2026-12-09, the tandem sheet; two frontier slots, owner, 2026-12-18): two slots are the frontier,
  one the depth. Each frontier slot has one slice active at a time, never the other's. It takes the first
  unfinished, approved frontier slice, in the ladder's order, whose dependencies are met (never depth work or a gate that only measures; the owner, 2026-12-16,
  drive-calls/2026-12-16-goal-alignment), so a nearly finished playable is not displaced by new starts, and builds it
  first as a tracer: a narrow increment that runs end to end and can be played. A tracer narrows scope, never
  quality: no shortcuts, duplicate implementations, broken contracts or knowingly wrong behaviour reach main;
  generic mechanisms with the game's choices in content; the cornerstones kept. Merging a tracer does not close its
  slice; the slice's own criteria do. When a frontier slice is blocked (play
  feedback or an owner sheet pending, a depth unit it waits on), it may be suspended, and blocked rungs are skipped
  that same pass, as a blocked frontier otherwise leaves the drive only side work; unreceived feedback is never
  approval. The depth slot hardens and measures what the frontier and play have shown to matter, in the drive's usual
  pick order, limited by the pull rule
- pull rule (owner, 2026-12-16): dev-drive's cap on support work holds, as both review and CI work once held the
  drive while the milestone's rungs stayed unopened. A red run on main is not a defect by
  itself; a confirmed failure on main that blocks game merges pauses that slot's work until it is fixed there, and
  never opens another slot (the owner, 2026-12-16, drive-calls/2026-12-16-goal-alignment). Each increment uses the
  smallest existing measured run that answers its performance question, under the standing deploy and validity
  rules; budget changes stay the owner's
- reviews (owner, 2026-12-16): dev-drive's end of a review holds for unit, design and overarching reviews alike, the build, test and
  tracer-quality gates still applying (the owner, 2026-12-16, drive-calls/2026-12-16-goal-alignment). A correction a
  review makes directly to a record or a doc is held to the same cost and pull rules as any finding
- named suite (owner, 2026-12-18, suite-coverage): the tests the ordinary suite ignores under ope_0401 carry checks
  of light, allocation and the crowd's hunt, so the lead runs `mise run suite-named` before each overarching review
  and on a merge touching light, allocation or the crowd's hunt, or how builds are taken, applied, sent, guessed or
  saved (the dig-together scenario, ignored for its time); a failure blocks the next counted merge until it passes
  or the owner rules (EXEMPTIONS.md)
- after a tracer merges: it goes on the demo server for the owner's play, with the client manual updated; a note "what
  this taught about the big picture" goes beside the milestone; then a direction review runs through pi (how far each
  milestone criterion is; what the frontier taught; what in the plan is now wrong; what backlog nothing pulls any
  more). Changes to scope, budgets, slice criteria or settled decisions go to the owner as proposals; the lead updates
  the plan and records after the ruling. A tracer that changes nothing to see or play owes the note and the direction
  review only; the demo and the manual change when there is something new to play or read (the owner, 2026-12-13)
- one sheet per pass: a pass's owner calls go on one sheet; each direction review lists every open sheet's questions
  together, keeping their ids, gates and unapplied answers

## Overarching review

Purpose: catch drift between what mork says about itself and what it is, across units, while it is cheap to fix. Unit
reviews see one diff; this sees the whole.

It checks:
1. code against records: accepted decisions still hold and their refs point at the code that carries them; no code
   acts against or outside a decision; learnings still true; every cornerstone (`importance: cornerstone`) read in full
   and the code checked against it, and each decision's importance checked against what now rests on it (a local
   decision several units now lean on is raised to structural by the review itself and listed in its report; lowering
   or removing a rank, and every cornerstone move, are the owner's calls; D-DIFJIZBEBYFBX2NZ)
2. records against each other: contradicting or silently superseded decisions; backlog items stale, done or duplicated
3. code against itself: the codebase is homogeneous: the same term for the same thing everywhere (code, comments, docs,
   content), one way of doing one thing, patterns that diverged between slices, shortcuts that became tech debt
4. docs against code: PILLARS.md, AGENTS.md, open units' docs and code comments against what the code does
5. the suite against the rule for adding a test (below): a fresh suite run's test times held against main's last
   passing CI runs (`scripts/suite-times.sh <junit>`, run by the lead and saved beside the report) and the entries
   `server/tests/servers.txt` gained since the last review, each reason judged against the shared scenarios that could
   have held the test; the named suite (Drive, `named suite`) is run by the lead before the review, and its result goes
   in the brief, as the review itself runs nothing
6. the drive against the goal: whether it is on the shortest path up the milestone's ladder to the next playable, and
   what work is off it

Either side can be wrong. A mismatch is not settled by assuming the docs are right: sometimes the code is wrong,
sometimes the docs rest on an incorrect assumption. Each finding says which side is wrong and why.

Not: a bug hunt or re-review of unit diffs, a performance pass, or a redesign. A settled call that no longer fits is
flagged to the owner, not changed.

Output: a report beside the milestone, each finding with its cost (Priorities): each finding a backlog item, or a
plain record or doc error fixed directly, either one pulled like any other work (Drive's pull rule and reviews); calls
for the owner on one sheet. Read-only, nothing built or run.

## Adding a test

A test per feature is the easy thing, and it grows the suite until it is run less; extending what exists is made the
cheaper path, and skipping it shows at the merge (D-XZPKTZAKR3B25SHE).
1. A module's behaviour is tested in the module first, with no server.
2. Behaviour that needs a server and players extends a shared scenario, a test that already sets up the server and
   players it needs, before it becomes a test of its own.
3. A test that starts a server or a scripted client is listed in `server/tests/servers.txt` with the reason no shared
   scenario holds it, and the unit review judges the reason. Support's start functions refuse a test that is not
   listed; a test that starts a server around them, or outside `server/tests`, is not refused, and the review catches
   it.
4. No assertion on wall time but a hang guard or a lower bound on a timer the code owns; performance is a printed
   figure, judged on the reference machine (`scripts/wall-check.sh` holds the line).
5. The suite's growth shows at every merge against main (`scripts/suite-times.sh`), and the lead reads it before
   merging: of a branch run, in the linux job's summary or, as no API gives a summary, its "Test times against main"
   step's log (`gh run view <run> --log`); of a gate, from `mise x -- scripts/suite-times.sh <junit>` in the worktree,
   on the report its test step wrote (`run/nextest/suite/junit.xml` under `MORK_OUT`). That comparison covers the Rust
   tests only, so a unit that lengthens any other step of the suite takes one counted `mise run suite-measure` before it merges, and puts that run's step lines in its
   Evidence (the owner, 2026-12-12, review-40 sheet).
6. A unit's performance claim uses the smallest existing measured run that answers it, `scenario-world` before
   `scenarios` and either before a run of its own.

## Performance is accounted for in every unit

Every unit's Harvest has a `perf:` line stating the performance work done, the work not done, and the gaps left. Each
gap is fixed before close, recorded as a backlog item marked as performance work, or accepted by a decision that says
why. A unit with no performance surface says so, with the reason. A parent reviews its children's performance backlog
at its finalize, and the closing commit carries the summary. Why: D-N7G7P7MV55V2NHX2.

## Development status

`mork` is pre-pre-alpha, and as such, breaking changes are expected.
`mork` owes no backwards compatibility.
It is always valid to break compatibility if fixing tech debt (improving maintainability).

