**Review of step 6, slice/test-shape (U-ZNOMEY6DKQTPHO2G)** — read-only; nothing was built or run.

**Must**

1. **A run whose scenario checks failed still passes.** `scenario::world` ends with `checks.print()` (`server/tests/world.rs:956`), and `judge` reads only `figure` lines (`tools/harness/src/scenarios/mod.rs:52`). A crowd that built nothing, walkers that stalled, or pumps whose CPU went unread (so `viewer.pump.p99_high` is wrong) give small figures and a "passed" report. Treat a `check failed:` line as a broken instrument, and cover it with a planted log.
2. **The daily loop is unbounded and can spend the cap every day** (`scripts/scenarios-daily.sh:55-73`, `store.rs:551-570`).
   - A run void in its wait holds no lock, so the cap never counts it. `due` answers `retry` again, and each round is a build and a deploy for as long as the reference machine is busy.
   - A confirmation that comes back broken or void leaves the original unsettled. `Confirm` is returned before the broken-head guard (`store.rs:563` before `:567`), so it repeats up to 4 runs a day, every day.
   - Exit 1 with nothing recorded is accepted as "failed", and `due` repeats its answer.
   - Fix: stop when a round leaves `due`'s answer unchanged or records no entry, and bound attempts per commit.

**Should**

3. **A budget's listed figure is satisfied by any one phase** (`mod.rs:140`). `tick.cpu.p99` is met by `run.tick.cpu.p99` alone, so a phase that drops its tick, `peak` or `missed_ticks` figure is not missed. `world.tick` also holds p95 figures to the p99 limit with no check that the walk and build phases reached 1000 ticks (`walk.ticks` is unread). List the phases, or require every phase the scenario runs.
4. **`NaN` and `inf` parse as figures** (`mod.rs:58`), and `NaN > limit` is false, so such a figure holds. Refuse non-finite and negative values.
5. **Budgets no measured run judges.**
   - The roof's burst and steady rates (`world.rs:846`): DESIGN's table says "M `world`", but the scenario has no roof phase.
   - `resident`, `gpu-memory` and `actors.gpu-share`: no scenario part lists them (`trials.json`, `scenarios`), though the frame-unsynced log gives them.
   - `stand.busiest` is held to the 8,000 burst limit, not the 256 steady one.
   - Either add them or record the gap as the owner's call.
6. **Release-only bounds remain in the suite.** `GENERATION_WORK_P99_LIMIT` is 8 ms in release (`world.rs:59-60`) and the edit share has a release branch (`world.rs:649-651`). The daily run never runs `world`, so nothing scheduled judges them, yet the scenario already prints `generation.work.p99` and `desk.cpu_per_edit`. The 8 ms literal is a second home for a budget. This contradicts the `wall-windows.txt` header ("A test asserts no host's speed") and DESIGN's "Step 6 removed them".
7. **Single-sample times are flagged at 10 %** (`store.rs:369-381`). Only figures the `join` budget holds are shown-only; `phase.*.seconds`, `open.drawn`, `join_among.drawn`, `viewer.near_drawn` and `join.*.welcomed.slowest` are one sample each. Each false flag costs a confirming run and keeps the run out of the baseline. DESIGN's reason for not flagging the join applies to all of them.
8. **The first runs settle against nothing** (`store.rs:338-352`, `:174`). With no anchor pinned and fewer than 5 runs, a main-line run has zero flags and becomes baseline. Refuse to settle a main-line run without a reference; the first run should say "pin me".
9. **An uncompared run starts a chain** (`scripts/scenarios-record.sh:23-24`, `store.rs:481-500`). If `compare` fails after `record`, the entry is never committed to the store. Its confirming run then fails with "is not compared", is itself unsettled, and is owed a confirmation in turn.
10. **The anchor is not in the synced store.** `pin` writes `anchors/` (`store.rs:304`), but `scenarios-record.sh:27-28` commits only `runs/<id>`. Have `pin` commit it, or document the step.
11. **A run labelled main is trusted from the environment** (`store.rs:223-262`). `record` keeps the commit but not the stamp's `changes` or the code identity, which DESIGN's "Recording" says the entry is keyed by. A dirty or branch build with `MORK_SCENARIOS_KIND=main` moves the cursor and enters baselines. Refuse `main` unless the tree was clean, and keep the identity.
12. **D-RD4M4XKIL3AKTVZI still refs `scripts/bench.sh`**, which this change deletes; that ref will no longer resolve on main, and `dev-proc check` is expected to resolve every ref. STATE's Harvest (`:162`) names only backlog items for repointing, and `:147` duplicates it.
13. **Records name the reference machine and the store's path.** `STATE.md:72,73,116,200` say "rob1" and give `/opt/coding/share/mork/scenarios`; `store.rs:719,740,832` use "rob1" in tests. AGENTS.md allows the name only there and in its decision, and the store path is host config.

**Nit**

14. `in_unit` takes any unknown unit as a count (`mod.rs:72`): "ms", "m", "pages". Use an allowlist ("ticks", "loads", "frames").
15. `support::budget` (`server/tests/support/mod.rs:1119-1131`) returns a bare `u64` from whichever limit key it finds first, and repeats the harness's four key names. Take the expected unit.
16. The cursor is the newest valid main entry by id (`store.rs:572`), so a late confirmation of an older commit moves it back. This only causes a rerun.
17. `headroom` mixes `scenarios` with `scenario-world` and machines in one column (`store.rs:635-637`). `compare` checks machine only, where DESIGN says "same machine and parameters" (governor, GPU, render path).
18. A confirmation that does not reproduce the flag still settles the original into the baseline, and a confirmed commit counts twice in the median of 5 (`store.rs:174-180`).
19. `pin` accepts a branch or failed run (`store.rs:304-308`); if intended, say so.
20. Ids have one-second resolution (`store.rs:270`), so two records in the same second lose the second run.
21. A software-rendered `scenarios` deploy prints "not judged", then `record` errors with "passed unjudged" and the deploy exits 1 (`scripts/scenarios.sh:34-38`, `store.rs:241`). Skip the record instead.
22. `--install` bakes no environment (`scripts/scenarios-daily.sh:21-30`). It should say the host config must reach `mise x` (store, deploy host, lock, ssh key without an agent).
23. `STATE.md:159` (the `perf:` line) still reads "design round only… Until step 6".
24. `scripts/bundle-run.sh:4` and `scripts/budget.sh:8,106` have overlong comment lines.
25. AGENTS.md's order of a day's runs (claims, confirmations, bisect midpoints) is implemented nowhere; say it is the lead's rule.

**What holds**

- Void comes before judging, with no report written; over budget fails at once.
- A missing or wrong-unit budgeted figure fails as a broken instrument.
- Budgets are written once in `trials.json`, apart from finding 6.
- The timer and the store are host config, apart from finding 13.
- Entries and comparisons are never written over.
- The docs-only skip is by exclusion and uses first-parent history.
- Test cost: harness unit tests only, no new server tests, and the allowlist is empty.
