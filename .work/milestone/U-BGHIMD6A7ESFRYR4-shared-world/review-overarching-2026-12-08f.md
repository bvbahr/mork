# Overarching review 5: findings

Reviewed read-only; nothing built, run, edited or committed. The brief names main at 93a4f01; the checkout had moved
to b3cb1ff while I read (88d99df merges task/stamp-racy-index, b3cb1ff logs it), so line numbers are b3cb1ff's and
finding 3 exists because of that merge. Weighted on `5bafd87..HEAD`: suite-stamp, tick-cpu, ci-shots and the lead's
records.

Review 4's fixes were checked against the tree and are applied where its report says: F1 to F8, F10 to F13, H1 to
H8, D6, D7, D9, D11 to D13. B-XJETWKXIM5GP4IO6 (H6) was made and then closed by ci-shots (`world.actor_kind`, the
count stated once, doll-close out of bundle-run.sh's measurements): correct. Both owner calls were answered
(standing key; dolls, in flight on naming-calls-2). Nothing of review 4 is reopened below.

Ordered by severity.

## 1. The core's own main-thread scopes are still on the wall clock, against D-NBON's rule and tick-cpu's reason

- Record: `.work/decisions/D-NBONQOCRU2UWE2FN-*.md:24`: "Main-thread scopes count the thread's CPU time; the frame
  interval alone is wall-clock". Line 30 (added by tick-cpu) says the server's tick is timed on the same thread CPU
  clocks, read by the core.
- Code: `capi/src/timings.rs:22` (`Pump`, "by the wall clock"), `:40` (`ActorsPump`, "by the wall clock; the core
  measures it"), `:64` (`EditShown`); `capi/src/state.rs:759` and `:1055` time them with `Instant::now()`.
  `server/tests/world.rs:1162` holds `PUMP_P99_LIMIT` on that wall time in a test that runs its own server and
  workers in the process.
- Which side is wrong: the code, and the decision's sentence as a description. Before tick-cpu the core had no
  thread CPU clock, so the pump and the actors' pump were wall by necessity. `core/src/thread_cpu.rs#used` now
  exists, and the owner's reason for tick-clock = cpu (a loaded host's wall time is mostly waiting for a CPU,
  L-2F3F3OPZ7SQ2PKS6) holds for a main-thread pump exactly as for the sim's tick. Today two main-thread systems that
  are held to the 3 ms per-system bound (D-CBCY4M2MH23FPM7A) are measured on a different clock from every other
  main-thread system and from the server tick. `EditShown` is a latency and is rightly wall; the decision should say
  so rather than "the frame interval alone".
- Fix, backlog item: **"The core times its main-thread scopes (pump, actors' pump) on the thread's CPU, as the tick
  is"**. Note: record `Pump` and `ActorsPump` from `thread_cpu::used` (capi/src/state.rs#pump, #pump_actors), wall
  beside it only if a use is named; D-NBON line 24 then reads "the frame interval and the latencies (edit-shown,
  worker latency) alone are wall-clock"; world.rs's `PUMP_P99_LIMIT` follows. Add one line to B-MR7P4MBYNIWF7MO2
  (the 3.05 ms pump spike) and B-3FGUTOQCAHMLI2S6 (composing three times dearer in the client than in the bench):
  "both figures are wall time (capi/src/timings.rs); re-read them on thread CPU before looking for a cause in the
  code". B-LCRKFUSRH743OFQ5's "other wall-time bounds remain" does not name this, so it is not a duplicate.

## 2. The thread CPU clock's label is written twice, and D-NBON says it is pinned where it is not

- Code: `core/src/thread_cpu.rs:14,16` (`CLOCK`) and `client/src/platform.c:238,240` (`THREAD_CPU_CLOCK`) hold the
  same two strings by hand; `server/src/stats.rs:422` prints the first, `client/src/report.c:146` the second.
- Record: D-NBONQOCRU2UWE2FN line 30: "what the clock means, and how each line labels it, is pinned here". The
  decision holds no label text, and no test compares the two files.
- Which side is wrong: both. PILLARS (Zero drift): "Where two files must agree, a test says so"; a decision cannot
  pin a string it does not contain, and should not (a copied string drifts). A report reader compares `tick busy
  [thread cpu]` with `timing frame [thread cpu]` on the strength of the label.
- Fix, backlog item: **"One owner for the thread CPU clock's label"**. Note: the client takes the label from the
  core (a C API call or a header constant per target), or a test compares `thread_cpu::CLOCK` with
  `THREAD_CPU_CLOCK`; D-NBON's last sentence then names that test or call instead of "is pinned here".

## 3. B-EHWLN2EK7V5OOUNC is done

- Record: `.work/backlog/B-EHWLN2EK7V5OOUNC-stamp-test-can-read-two-same-size-edits-in-one-sec.md`.
- Code: `scripts/stamp.sh` identity (`cp -p` of the index, with the reason) and `scripts/stamp-test.sh:139` (the
  same-second edit made every run), merged as 88d99df.
- Which side is wrong: the record; the race it describes is closed and proven, by another route than its note
  suggested.
- Fix, record: delete the item, and log on task/suite-stamp "B-EHWLN2EK7V5OOUNC dropped as done by
  task/stamp-racy-index (88d99df)".

## 4. Three records cite a unit that no longer exists, and D-CBCY cites a unit doc that will not last

- Records: D-CBCY4M2MH23FPM7A line 29, B-5MJ655G37MPYXPNP line 13, B-LCRKFUSRH743OFQ5 line 14 cite "task/tick-cpu
  U-GPEZZEPWABPVJMLV"; the unit closed at bd006f8 and its folder is gone. D-CBCY line 35 cites "avatar DESIGN
  section 6".
- Which side is wrong: the records. Review 4's F12 replaced a backlog id with the unit's id while the unit was
  open; closing it left the same dangling cite. PILLARS: a unit's documents are deleted when it finishes, and what
  lasts is a decision.
- Fix, record text:
  - D-CBCY line 29: "(owner, 2026-12-08: a loaded host's wall time is mostly waiting for a CPU;
    `core/src/thread_cpu.rs`, `server/src/stats.rs#ServerStats`)".
  - D-CBCY line 35: "shared-world draws up to nine dolls (about 1 ms estimated; measured at slice/avatar's
    eight-player run)".
  - B-5MJ6 line 13: "(tick-clock = cpu, done: `busy_cpu`)". B-LCRK line 14: "(done: `busy_cpu`,
    D-CBCY4M2MH23FPM7A)". B-LCRK line 16 may keep "as B-W5FFOKWP2UZURTDG": it says the item is done.

## 5. Sentences that wait for ci-shots or a merge that has happened

- `.work/task/U-HHY4JEQIQJ7DFSUV-locomotion/STATE.md:27`: "made on CI once task/ci-shots keeps CI's shots as
  artifacts". `.work/backlog/B-CIRWSNYZCCMJIJB7-*.md:12`: "software-drawn on CI once task/ci-shots lands".
  `.work/task/U-2RO7LTGYAKJ2YYUK-suite-stamp/STATE.md:44` (Next): "The lead, once this branch is merged to main:
  ... run", while its Evidence and Log say run 1 counted and failed on the stamp's own bug and run 2 starts.
- Which side is wrong: the records; ci.yml's "Keep the shots" step and `scripts/ci-shots.sh` are on main.
- Fix, record text:
  - locomotion Next: "Merged to main. Open: shots from a second client (a scripted walker driving a player while a
    windowed watcher draws it), drawn in CI's Scenarios step and fetched with scripts/ci-shots.sh
    (B-CIRWSNYZCCMJIJB7)."
  - B-CIRW line 12, its tail: "software-drawn in CI's Scenarios step, its shots kept as the run's artifact
    (scripts/ci-shots.sh)."
  - suite-stamp Next: "Held open until one judged rob1 run that counts (suite-stamp-close = hold). Run 1 counted
    and failed on the stamp's racy index copy, fixed in 88d99df; run 2: `flock -x <the lock> mise run test` from
    main, its lines into Evidence." (the rest of the paragraph, on which lines to copy, stays).

## 6. The crowd's kind arrived as one kind or all, but B-RETN asks for mobs only; the crowd run is half content

- Record: `.work/backlog/B-RETNLXFQNLMZ63M3-*.md:12` (review 4, F8): "the crowd run names its kinds (mobs only for
  the horde baseline)".
- Code: `core/src/content/client.rs:104` (`actor_kind: Option<String>`), `capi/src/settings.rs:47`
  (`MORK_ACTOR_KIND_MIXED`): one kind or every kind. The base set has two mob kinds, so "mobs only" cannot be said.
  `scripts/crowd.sh:10-13` still calls 300 mixed actors "The horde the actor budget is set for" and sets the count
  with `--actors` (`client/src/launch.c:174` overrides `world.actors`), while doll-close's count and kind are
  content (`content/sets/doll-close.jsonnet:9`).
- Which side is wrong: neither is a defect yet; the record is behind the mechanism, and crowd.sh's comment is wrong
  since the doll joined the mix (a third of the 300 is the player doll, B-H4A3HQP4RZLBSDJG). One scenario states
  itself in content, the other on a command line.
- Fix, record: a note on B-RETNLXFQNLMZ63M3: "ci-shots gave `world.actor_kind`, one kind or all
  (core/src/content/client.rs#ClientWorldContent). The horde baseline needs a set of kinds, or a crowd content set
  per mob kind; with the orbit viewpoint that makes the crowd run a content set like doll-close, count included,
  and crowd.sh's `--actors` and its 'the horde the actor budget is set for' comment go." No new item.

## 7. AGENTS.md says merged branches are pruned; 21 merged branches stand on origin

- Doc: `AGENTS.md:23`: "integrate: ... push main and prune merged branches".
- Fact: `git branch -r --merged main` lists every origin branch but main's five open ones (slice/avatar,
  task/doll-proportions, task/naming-calls-2, task/pitch, task/tick-waits): among them task/tick-cpu,
  task/ci-shots, task/suite-stamp, task/stamp-racy-index, task/locomotion, task/doll-load, task/naming-calls and
  task/green-ci. Locally 34 worktrees beside the main checkout and 28 `worktree-agent-*` branches remain.
- Which side is wrong: the practice. The rule is cheap and its reason is live: this review's brief had to list
  which branches are in flight, because the branch list no longer says it.
- Fix, lead's action, no record: delete the merged origin branches and their worktrees (not slice/avatar's or the
  demo worktree, which CLAUDE.local.md keeps), and do it at each merge as the rule says.

## 8. AGENTS.md copies two durations out of the files that hold them

- Doc: `AGENTS.md:20` "queue behind it for up to an hour" (`mise.toml` `TEST_QUIET_WAIT_SECONDS`); `AGENTS.md:22`
  "kept 7 days" (`.github/workflows/ci.yml` `retention-days`, repeated in `scripts/ci-shots.sh:3`).
- Which side is wrong: the doc, by PILLARS' own rule: "Counts, lists, flags and durations belong to the file that
  enforces them."
- Fix, doc text: line 20: "...so deploys and `flock -s` builds queue behind it for as long as
  `TEST_QUIET_WAIT_SECONDS` allows (`mise.toml`); ...". Line 22: "...its run's `shots-<job>` artifact, kept for as
  long as `ci.yml` says, fetched with `scripts/ci-shots.sh <run id> <folder>`...". D-4DCUEZRCVRYPM5K4 may keep its
  numbers: a decision records the value that was decided.

## 9. Small record and name mismatches left by tick-cpu

- `.work/learnings/L-2F3F3OPZ7SQ2PKS6-*.md:7` refs `a_join_among_seven_idle_players_misses_no_tick`, but its
  Observation is the eight simultaneous joins, which is
  `server/tests/world.rs:899#eight_players_opening_their_view_distances_at_once_keep_the_tick_rate`, the test whose
  comment (line 897) cites the learning. The record is wrong. Fix: replace that ref with the eight-players test.
- Both tests now also hold the tick budget (`assert_tick_budget`, world.rs:935 and :991) and their doc comments say
  so, but their names still say only "keep the tick rate" and "misses no tick". The names are behind. Fix: a note
  on B-LCRKFUSRH743OFQ5, which reworks these tests' bounds: "rename the two join tests for what they hold when
  their bounds are settled". Not worth a commit of its own.
- `scripts/stamp.sh:2` credits D-RD4M4XKIL3AKTVZI with the stamp's CPU governor; the decision's list (hardware,
  load, commit, clean checkout) has none. The record is behind: suite-stamp added the part. Fix, when suite-stamp
  closes: D-RD4M's Decision gains "the CPU governor" after "the machine's load around the run", or stamp.sh's
  header cites D-4DCUEZRCVRYPM5K4 and L-B4FDU6J4UGHQGRBS for it.

## Not judged, for the lead

- The whole suite on rob1 (PILLARS, at each overarching review): run 1 counted and failed on the stamp's own bug;
  run 2 after 88d99df is the review's measurement and suite-stamp's closing evidence. It is the lead's to run.
- task/tick-waits will amend D-CBCY4M2MH23FPM7A for the sim's waits. Finding 4's edits touch the same decision:
  apply them on main before that branch's records are carried, or hand them to it. Finding 1 belongs beside it but
  is not its scope (it is the client's pump, not the sim's tick).
- No call for the owner came out of this review: every finding has a side that is plainly behind.

## Applied (lead, 2026-12-08)

- 1: B-3NCM2M2I7ER7NRNT recorded (priority 3); notes on B-MR7P4MBYNIWF7MO2 and B-3FGUTOQCAHMLI2S6; D-NBONQOCRU2UWE2FN names the latencies as the wall-clock lines.
- 2: B-SPP6YLLTA6QMKTXC recorded; D-NBON's last sentence points at it.
- 3: B-EHWLN2EK7V5OOUNC dropped, logged on task/suite-stamp.
- 4: B-5MJ6 and B-LCRK fixed. D-CBCY4M2MH23FPM7A lines 29 and 35 follow once task/tick-waits, which amends the same decision, is on main.
- 5: locomotion Next, B-CIRWSNYZCCMJIJB7 and suite-stamp Next fixed as given.
- 6: note on B-RETNLXFQNLMZ63M3.
- 7: merged branches and worktrees pruned by the lead after this commit.
- 8: AGENTS.md lines 20 and 22 fixed as given.
- 9: L-2F3F's ref fixed; note on B-LCRK; scripts/stamp.sh's header cites D-4DCUEZRCVRYPM5K4 and L-B4FDU6J4UGHQGRBS for the governor.
- The whole suite on rob1: judged run 2 is running from main after 88d99df.
