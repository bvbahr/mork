# check-speed, part two: where each check runs, and whether the harness belongs in shell

Unit U-ZKIHKPRSIUMY22VY (task/check-speed), revision 2. This design answers the owner's split-now comment of
2026-12-14: "shellcheck shouldn't run that often. Once per PR/merge is enough. Also, is shell code the proper
place for these checks? Should we re-think its implementation?"

It was read at main a9d8d2c5 and at task/check-speed 44ba5d2a. Stage 0, the plan's cuts 1 and 2
(`/scratch/agent1/mork/U-ZKIHKPRSIUMY22VY-plan/PLAN.md`), was reviewed at 86c8d695 and is merged to main as
5c011c6f.

Figures are CPU-s (user+sys) on gpc21. Wall times are given only where they come from CI logs. Every scratch file
named below is in `/scratch/agent1/mork/U-ZKIHKPRSIUMY22VY-design/`, named after the unit, with its raw output
beside the script that made it.

## Revision 2

This revision answers carbon's review (`/opt/coding/share/mork/agent-herder/mork.check-speed-design-review.01M9T7EHBRXW75RHP7H7W2YQ3V.8.md`).
Each finding was checked against the files before acting on it.

- **Must 1 (the C closure misses core/): confirmed.**
  - `capi/cbindgen.toml` has `parse_deps = true` and `include = ["mork-core"]`, and 21 files in core/src hold
    `#[repr(C)]`.
  - Recounted (`…-c-touch.txt`), C's inputs are touched by 34 % of code commits as revision 1 listed them, 44 %
    with core's and capi's `repr(C)` files and mise.toml, and 54 % with all of core/. Revision 1's 26 % was wrong.
- **Must 2 (scoping on the working tree against HEAD): confirmed.**
  - `core.hooksPath` is unset on this host, so a clean-tree `mise run check` would analyse nothing.
  - The index, untracked-file and deletion cases are real too.
  - The per-commit scope is dropped.
- **Must 3 (the budget with widened analysis and no `together`): confirmed, from STATE's local 54 s.** With
  nothing scoped, the per-commit check holds no analysis to widen, and the budget arithmetic is §5's.
- **Must 4 (a standalone analysis's prerequisites): confirmed.** `analysis.sh` prepares deps.sh and header.sh
  itself.
- **The recommendation is now carbon's Q1 option 1, with one addition.**
  - clang-tidy's checks other than `clang-analyzer-*` stay per commit. Over the 59 measured TUs they cost 1.87 CPU-s,
    against 20.68 for the whole (the plan's `c-perfile.txt`, column 5).
  - They hold the bugprone and cert rules, which follow the C client's memory-safety reasons in PILLARS, at
    almost no cost.
- **Carbon's re-review** (`/opt/coding/share/mork/agent-herder/mork.check-speed-design-rereview.01M9T8H1HPF7RTNGHPFDBKSFDR.6.md`),
  each claim checked:
  - the gate on deleting `together` is now a controlled test;
  - the harness build is no longer counted as a difference between Q3's options, and stage 3 prepares the
    harness;
  - the temporary cold-cache commit is dropped before the tip's CI;
  - Stage 0's commits are corrected;
  - c-perfile's sums are noted as covering 59 TUs;
  - `lint-c.sh analysis` guards its inputs;
  - mise.toml's tool comment and the check task's description are added to stage 1.
- **Shoulds and nits:**
  - the check's implementation is the owner's question (§7, Q3);
  - the analysis budget is 60 s now, tightened after 15–20 runs;
  - Stage 1's interfaces, agreements and faults are spelt out;
  - Stage 0 merges first;
  - the raw outputs are saved (`…-sc-cost.txt`, `…-c-rules-cost.txt`, `…-split-bench.txt`, re-run at load 0.5);
  - D-BICKFKUA46XDTJ2L is superseded, and PILLARS is edited;
  - the counts are corrected.

## 1. Recommendation

1. The per-commit check (pre-commit hook, local runs, CI's Check step) keeps:
   - every lint whose cost follows the change: fmt, both clippies, tsc, actionlint, the wall check;
   - cheap whole-tree rules: the shell mode gate; C's lists and header; `gcc -Werror -fsyntax-only` and
     clang-tidy without `clang-analyzer-*` over every TU, about 3.7 CPU-s together.
2. The path-sensitive, whole-program analyses (`shellcheck -x`, clang-tidy's `clang-analyzer-*`, gcc
   `-fanalyzer`) run once per CI run, over everything, as a budgeted "Analysis" step between Check and Test.
   That is the owner's "once per merge", since CI runs every branch before its merge and main after it.
3. Expected CI times: Check about 18–20 s on fast runners and 26–29 s on the slowest; Analysis 20–23 s and at most
   35 s. The pre-commit check sheds about 45 CPU-s on every commit. Analyzer findings arrive at the branch's CI run
   instead of the commit.
4. Nothing is scoped, so the check is a line of steps again and `budget.sh#together` is deleted, unless a measured
   local run shows it is still needed (§5).
5. The process layer of env.sh and frames.sh moves into tools/harness as the already-designed harness step 2
   (B-TFJJWMMNKLCORSTS), which splits them by construction. wall-check.sh and header.sh's naming checks follow as
   stage 3. Whether the check scripts themselves leave shell is the owner's question (§7, Q3).

## 2. Facts

### 2.1 What the check spends

These figures come from the plan's §1 (`/scratch/agent1/mork/U-ZKIHKPRSIUMY22VY-plan/`, `c-perfile.txt` for
the C columns). They assume warm third-party deps and a cold workspace, as on CI. The C sums cover the 59 TUs at
0375b22e. Two small ones have been added since (`walk_report.c`, `walk_report_test.c`, 240 lines together), making
61 today.

| Part | CPU-s | Cost scales with |
|---|---:|---|
| workspace clippy | 25.1 | the change, locally (cargo is incremental); the whole workspace on CI |
| client-library clippy | 6.2, one core | the same |
| clang-tidy | 20.68, of which 1.87 without `clang-analyzer-*` | the whole client, every run |
| gcc `-Werror -fanalyzer` | 7.98; `-fsyntax-only` alone 1.50 | the whole client, every run |
| `shellcheck -x` | 20.48, of which 17.60 re-analyses sourced libraries | every script, every run, times the libraries it sources |
| fmt, actionlint, wall check, tsc ×4 (content, impure, tools/content, tools/fixtures) | 4.2 | the tree, but cheap |

The three analyses are 49.1 of the check's ~85 CPU-s. They redo the whole tree on every commit, whatever the
commit touched. Leaving the cheap halves behind (1.87 + 1.50), the analysis step takes about 45.7 CPU-s out of
the per-commit check.

These measurements were taken for this design:

- **shellcheck per file** (`…-sc-cost.sh` → `…-sc-cost.txt`, load 0.5, median of three):
  - env.sh alone takes 0.15, frames.sh 0.14 and budget.sh 0.03.
  - frame.sh takes 0.40 with `-x` and 0.006 without, so a frame script is nearly all library re-analysis.
- **The minimal split** (`…-split-bench.sh` → `…-split-bench.txt`, load 0.5):
  - 26 scripts source env.sh but call nothing of its process layer (`server_start` … `display_refresh_hz`).
  - Linted against env.sh cut to its base half (paths, binaries, `harness`, exit handlers, `remote`), they take
    3.06 instead of 5.75, a saving of **2.7 CPU-s**.
  - The frame scripts gain nothing, because every one needs `frames_run` and so the whole process layer.
- **Shellcheck by library group** (the plan's `sc-perfile.txt`, grouped with `…-sources.txt`):
  - the 16 files that source frames.sh (15 frame scripts and measure-test.sh) take 9.55;
  - the 42 that source env.sh but not frames.sh take 10.17;
  - the other 22 take 0.65.
- **C** (`…-c-cost.txt` for four hot TUs; `…-c-rules-cost.txt` for the rest):
  - `ui_tree.c` takes 4.10 in clang-tidy, against 0.09 without the analyzer.
  - `gcc -E` of all 61 TUs takes 1.13, cbindgen 0.28, and the mode gate's reads 0.04.

### 2.2 What commits touch

Counted with `git log --no-merges --since=2026-12-01 main` (`…-commits.txt`, `…-c-touch.txt`). Of 1213 commits
that change anything outside `.work/`:

- 424 (35 %) touch shell and 154 (13 %) a shell library or lint-shell.sh;
- 416 (34 %) touch the client's C, its lists, deps.pin, `.clang-tidy`, lint-c.sh, header.sh, deps.sh or capi/;
- 537 (44 %) do so once core's and capi's `repr(C)` files and mise.toml count;
- 655 (54 %) do so once anything under core/ counts.

These figures argue against scoping the C analysis per commit. The generated header ties C to the core, so about
half of all code commits would widen to every TU.

### 2.3 The shell

- **Size:** 6.8k lines in 81 tracked files: 75 scripts (100755), 5 libraries (100644) and one data file.
- **The libraries:**
  - env.sh, 549 lines: lines 1–232 are paths, the store, deps, variants, binaries, `harness`, the build lock,
    wine and the exit handlers; lines 233–528 are the process layer; the rest is `remote`/`quote`.
  - frames.sh, 420 lines. It sources budget.sh.
  - budget.sh, 173 lines on main. Stage 0 adds `together`, 45 lines.
  - shelf.sh, 60 lines; prerequisites.sh, 88 lines.
- **Who sources what:**
  - 58 of the 75 scripts source env.sh.
  - 16 files source frames.sh: the 15 frame scripts and measure-test.sh.
  - 9 scripts, and the library frames.sh, source budget.sh directly.
- **By D-SW75FPCZYXXXX77O's rule:**
  - Harness code still in shell: the process layer plus the 15 frame scripts (544 lines), client-test,
    window-ui, window-smoke, window-play and play (791), and bundle-run (119). These are steps 2 and 3, already
    in the backlog (B-TFJJWMMNKLCORSTS, B-4O4VMLQQ3L2N3C5S).
  - measure-test.sh (996 lines) mostly tests budget.sh's and frames.sh's shell from shell. It is the costliest
    file to lint (1.28).
  - The check's own scripts parse and judge too:
    - wall-check.sh, an awk lexer of Rust and C, 266 lines, with its 123-line shell test;
    - header.sh's `sed`/`grep` judging of the generated declarations;
    - lint-shell.sh's source-graph walk and weighted chunks (stage 0's cut 2);
    - lint-c.sh's resolution of the pipx wrapper;
    - the `wait -n` pools in both lint scripts.
- **A stray source:** first-person.sh sources frames.sh but calls nothing of it (`…-sc-cost.txt`: 0.39 with
  `-x`, against about 0.25 for a script that sources only env.sh).

### 2.4 The Rust harness

- **Size:** tools/harness is 11.5k lines: the stamp, locks, waits and verdicts, the budget arithmetic
  (D-EO3FNQ5PABCIKKM3), trials, scenarios, sizes and suite times. Scripts reach it through `env.sh#harness`.
- **Dependencies:** none from the workspace, and external crates only from the lockfile (D-SW75FPCZYXXXX77O).
- **Its clippy cost:** 1.6 + 1.0 CPU-s, off the critical path (mork-core's 7.2 s). That is about 0.23 CPU-s per
  thousand lines, paid once per crate. Shell pays shellcheck once per script that sources a library.
- **The settled rule** (D-SW75FPCZYXXXX77O, L-RLM7NDACFBP3CHRR): code that supervises processes, parses
  structured data or judges a result is harness code. Glue that runs tools in a line stays shell. The
  harness-language design kept check.sh, lint-c.sh and budget.sh's step runner as glue. Stage 0's pools and the
  scripts listed in §2.3 have since grown past "in a line" (§4.1).

## 3. Where each check runs

### 3.1 The rule

A lint runs per commit when its cost follows the change, or when it is cheap over the whole tree. The budget's
reason (PILLARS, "Static analysis": a slow check gets skipped) holds for work a commit needs. A path-sensitive or
whole-program analysis redoes the whole tree every run, with a cost that grows with the codebase rather than the
change, so it runs once per CI run.

| Lint | Check (per commit, `CHECK_BUDGET_SECONDS`) | Analysis (CI, `ANALYSIS_BUDGET_SECONDS`) |
|---|---|---|
| rust format, both clippies | yes | — |
| actionlint, wall check, content typecheck, impure content, javascript typecheck | yes | — |
| shell rules: one shell, the mode gate | yes | — |
| C rules: banned functions, approved headers, header.sh, the ignored-result negative control | yes | — |
| `gcc -Wall -Wextra -Wpedantic -Werror -fsyntax-only` over every TU | yes | — |
| clang-tidy over every TU with `--checks=-clang-analyzer-*` appended to `.clang-tidy` | yes | — |
| clang-tidy over every TU with `.clang-tidy` as it is | — | yes |
| gcc `-Wall -Wextra -Wpedantic -Werror -fanalyzer` over every TU | — | yes |
| `shellcheck -x` over every script and library, in stage 0's weighted chunks | — | yes |

`.clang-tidy` stays the one list of checks. The per-commit run subtracts the analyzer family on its command line,
and the analysis runs the file as written. A check family added to the file then runs in both, and an analyzer
excluded there stays excluded, so neither half keeps a second list. The analysis's re-run of the cheap clang-tidy
checks costs 1.87 CPU-s at merge time, which buys that single source.

The generated header changes with core/ and capi/ (§2.2). Because `-fsyntax-only` and the cheap clang-tidy run
over every TU on every commit, a `repr(C)` change that breaks an unchanged C caller still fails at the commit.

### 3.2 What it costs in feedback and safety

- **Safety: none lost at the gate.**
  - CI is the gate (PILLARS). Every branch run before a merge, and every push to main, runs all three analyses
    over every file before the tests.
  - D-SC4FSQVV67QKFLLA's "a branch is only as checked as its last dispatched run" already holds.
  - Every TU still compiles with warnings as errors, under clang-tidy's non-analyzer rules, on every commit.
- **Feedback: an analyzer finding arrives at the branch's CI run, not at the commit.**
  - The price is a fix commit and a re-dispatch, about 12 to 15 minutes of the linux job, once per finding.
  - The hook is not enabled on this host (`core.hooksPath` unset), so agents' commits are checked only when
    someone runs `mise run check`. That is unchanged.
  - `mise run analysis` gives the whole-tree run locally to anyone who wants it before dispatching. It never
    runs beside check or test in the same checkout (L-BZNCOJTZ6AWDXIY5: both write the generated header).
- **Feedback: shell commits lose their early lint.** They are 35 % of code commits. The mode gate and the
  one-shell rule stay per commit; what moves is shellcheck's findings, as the owner asked.
- **Unmeasured:** how often an analyzer has failed CI or a local check. This would size the feedback cost.

### 3.3 How it fits PILLARS and the decisions

- **PILLARS, "Static analysis":**
  - "It has a time budget, enforced where it runs": both steps keep a budget that holds wherever they run,
    `CHECK_BUDGET_SECONDS` for check and a new `ANALYSIS_BUDGET_SECONDS` for analysis.
  - The analysis cannot be skipped on CI, so its budget's reason is the lean cycle's (D-4DCUEZRCVRYPM5K4: times
    visible, never raised by drift), not skipping.
  - The first paragraph becomes: the check runs before each commit and in CI, and the analysis runs in CI
    between the check and the tests.
  - The second paragraph's "shell in `scripts/lint-shell.sh`" and "CI by the tools `mise-tasks/check` runs" are
    updated to name both tasks.
  - In the Agreements table, the ci.yml ↔ mise-tasks row gains the order check of §5.
- **D-SC4FSQVV67QKFLLA:** stands. Builds and fetches stay outside both budgets (`prepare`), including cut 1's
  dependency check and the analysis's deps and header.
- **D-EO3FNQ5PABCIKKM3:** stands. Both budgets go through `budget_finish` → `harness budget`.
- **D-BICKFKUA46XDTJ2L:** superseded (§6). lint-shell.sh's rules are check's, and its shellcheck is the analysis's.

### 3.4 Rejected

- **Change-scoped analysis per commit, as revision 1 had it.**
  - Scoped against HEAD it analyses nothing on a clean tree, and the hook is not enabled here.
  - It needs the index, untracked files and deletions handled. It needs a list of C inputs that must follow
    cbindgen's `parse_deps`.
  - It widens to every TU on about half of code commits (§2.2), which the 60 s budget cannot hold in series on
    this host.
  - It is kept as Q1's second option, since it would give earlier findings if the hook were enabled.
- **Moving only shellcheck and keeping C's analyzers per commit.** This is Q1's third option. CI's check stays
  near stage 0's ~51 s on the slowest runner, and `together` must stay.
- **A content-keyed pass cache.** It is sound for C (`gcc -E` of every TU costs 1.13) and for shell if any library
  change invalidates every script. It is only worth having in a Rust runner (Q3's second option), and CI must
  run the whole tree anyway.
- **Moving the client-library clippy to merge time.** That would lose the per-commit check of the shipped
  library's configuration, and the check does not need the time.
- **Simplifying the C functions clang's analyzer is slow on** (the plan's option b). With the analyzer at merge
  time under its own budget, there is no speed reason.

## 4. Whether the harness belongs in shell

### 4.1 Layer by layer

- **The check and the analysis.**
  - After stage 1, check.sh is a line of steps again and needs no lanes.
  - The analysis is two tools, each a pool over files.
  - What is left that is not glue sits inside the lint scripts and header.sh (§2.3): pools, a source-graph walk,
    a wrapper's resolution, judging declarations from text.
  - Shell keeps these working, but by D-SW75FPCZYXXXX77O's own rule they are harness code. The owner asked this
    question directly, so it goes to the owner as Q3 rather than being decided here.
  - My recommendation is Q3's first option. Once the check is linear the remaining supervision is two ~15-line
    `wait -n` loops. A Rust runner would add a few hundred lines of runner, pool and graph code to replace about
    250 lines of shell, before scheduling or a pass cache needs it. The check builds and runs the harness either
    way (`budget_finish`), so that build does not separate the two options.
  - Where Rust pays now is the parsers that judge: wall-check.sh and header.sh's naming checks, which move as
    stage 3. lint-shell.sh's source graph stays shell under the first option and moves only under the second.
  - The trigger for the second option: the check needs scheduling again, or a pass cache is wanted.
- **Test orchestration: shell, as decided.**
  - test.sh is a step list over budget.sh's step runner.
  - Its judging already lives in the harness (`harness judge`, `harness budget`).
- **The shared libraries: the process layer and the frame runs move; the paths stay.**
  - env.sh's lines 233–528 and frames.sh are supervision, waits on log lines and judgement: harness step 2
    (B-TFJJWMMNKLCORSTS), already designed (`dev-proc dig U-TVC5SXMRLGBEEUFG`, "Migration").
  - What remains of env.sh is configuration, which is glue's data and stays shell.

### 4.2 The minimal split against the move

The owner chose "design the env.sh/frames.sh split now". Measured, it saves 2.7 of 20.5 CPU-s, all of it in the
merge-time analysis after stage 1. Harness step 2 makes that split by construction.

| | env.sh/frames.sh split alone | harness step 2 |
|---|---|---|
| Shellcheck saved | 2.7 CPU-s, measured; the frame scripts nothing | estimated 12 to 14 of 20.5 (the 15 frame scripts and the step-2 scripts leave shell, env.sh shrinks to its base half); unmeasured |
| Effect on the per-commit check after stage 1 | none | none |
| Code | the `.` lines of ~58 scripts rearranged, plus a new library | ~2.5 to 3.5k lines of Rust replacing ~1.9k of shell, in one unit |
| What it fixes | shellcheck time only | one EXIT trap per shell, four ways to start a server, six wait-for-a-line loops, globals as returns |
| Churn | step 2 deletes the new library again | — |

**Verdict:** no standalone split. The stray `. frames.sh` in first-person.sh goes in stage 1.

### 4.3 The cornerstones

None of this touches the product:

- **D-EXHBTKQYWWCHTYMC** (C client, Rust server and core): the harness is a dev tool already accepted in Rust,
  and no language is added. The C client is held to every analysis on every CI run, and compiled with warnings
  as errors and clang-tidy's rules on every commit.
- **D-PSG42SGCEEZ762OS** (static allocation), **D-276Z5EFVMZJ73CIW** (determinism), **D-B55FU43Y54ZJ5EEM**
  (authoritative server), **D-KLDRXVXUNT5YLWRL** (mods) and **D-3POLEMZNRYHNLS6C** (platform): untouched. The
  harness's no-workspace-dependency rule keeps it from linking the core it measures.

## 5. Staged plan

CI times are a linux job's step time. They are projected from the 17 runs in task/check-speed's STATE Evidence,
whose steps ran one after another, so each figure is that step's own:

- **Slowest runners** (49177733069 a1, 49174716362 a1): fmt 1–2, clippy 13, capi-lib 6, wall 4–5, js 1–2,
  others 0, c 22, shell 13.
- **Fast runners** (49178999610, 49175829486): fmt 1, clippy 9, capi-lib 4, wall 2–3, js 1, c 12–13,
  shell 8–10.

Those runs predate stage 0's lint-c and wall-check speed-ups, so the projections err high.

### Stage 0: cuts 1 and 2 (reviewed; merges to main first)

It ends the cold-cache overruns on main at once: about 40 s on a 9V74 runner and 46–56 s on the slowest, cold or
warm. The unit stays open for stage 1.

### Stage 1: check and analysis (this unit, on task/check-speed rebased onto stage 0)

**Interfaces:**

- **`scripts/lint-c.sh <rules|analysis>`, one file, one required mode.** Shared: the sources, flags, the native
  clang-tidy and the pool.
  - `rules` runs:
    - the banned-function and approved-header lists;
    - `scripts/header.sh`;
    - per TU, `gcc … -Werror -fsyntax-only` and clang-tidy with `--checks=-clang-analyzer-*`;
    - the ignored-result negative control.
  - `analysis` runs, per TU, clang-tidy as configured and gcc `-fanalyzer`.
  - When run directly, either mode first runs `scripts/deps.sh`, a no-op when warm, and stops with a clear error
    if `$include_dir/mork_core.h` is missing or empty, so it never analyses against no header or a half-made one.
- **`scripts/lint-shell.sh <rules|analysis>`.**
  - `rules` is the mode gate and the one-shell lines.
  - `analysis` is stage 0's weighted `shellcheck -x` chunks.
- **`scripts/check.sh` steps in order:**
  1. `prepare "third-party sources"` and cut 1's `prepare "rust dependencies"`;
  2. `rust format`;
  3. `rust clippy, the client's library`;
  4. `rust clippy`;
  5. `actionlint`;
  6. `wall check`;
  7. `content typecheck`;
  8. `impure content refused`;
  9. `javascript typecheck`;
  10. `c rules`;
  11. `shell rules`.

  Then `budget_finish check "$CHECK_BUDGET_SECONDS"`. No `together`.
- **`mise-tasks/analysis` → `scripts/analysis.sh`, steps in order:**
  1. `prepare "third-party sources" scripts/deps.sh`;
  2. `prepare "core header" scripts/header.sh`;
  3. `c analysis`;
  4. `shell analysis`.

  Then `budget_finish analysis "$ANALYSIS_BUDGET_SECONDS"`. It runs on its own in a fresh worktree.
- **mise.toml:**
  - `ANALYSIS_BUDGET_SECONDS = "60"`;
  - the budgets' comment names both tasks and where each runs;
  - the comment over clang-tidy and shellcheck ("run by `mise run check`") names both tasks.
- **`mise-tasks/check`'s `#MISE description`** names what check now holds, and `mise-tasks/analysis` has its own.
- **.github/workflows/ci.yml:** an `Analysis` step (`mise run analysis`) between `Check` and `Test` in `linux`.
- **budget.sh and its tests:**
  - budget.sh loses `together`, and measure-test.sh loses its lane tests, but only if the local measurement below
    holds.
  - env.sh keeps `kill_tree`, which bundle-run uses.
- **scripts/first-person.sh:** drops `. frames.sh`.

**Agreements:**

- tools/harness/tests/checkout.rs's `ci_runs_the_gates_and_names_executable_tasks` asserts that `linux` runs
  `mise run check`, `mise run analysis` and `mise run test` in that order. That holds PILLARS' "before a test"
  rule.
- PILLARS' Agreements row for ci.yml ↔ mise-tasks names it.
- No scope list exists, so no list has to agree with cbindgen's `[parse]`.

**Unit records:**

- STATE's Scope and Evidence describe both steps.
- The second criterion becomes "every lint the check ran still runs on every CI run, with the same coverage"
  (Q5).

**Expected time:**

- **CI Check:** 18–20 s on fast runners and 26–29 s on the slowest. That is the Rust and tail steps above, plus
  about 2 s of C and shell rules (3.7 CPU-s spread over the runner's cores).
- **CI Analysis:** 20–23 s fast and at most 35 s slowest.
- **gpc21:** the per-commit check sheds about 45.7 CPU-s.
- **Locally on gpc21:** stage 0's STATE has the Rust lane at 54 s on the loaded host, but that was while C and
  shell analysis took 27 s beside it. The serial check without them is unmeasured, hence the gate below.

**Verification:**

- **Planted faults**, each in a scratch commit and reverted:
  1. A variable that frame.sh reads through frames.sh is removed from budget.sh (two hops): check passes and
     analysis fails with SC2154.
  2. SC2086 in a script: check passes and analysis fails.
  3. A script committed 100644: check fails at `shell rules`.
  4. `bugprone-suspicious-semicolon` in a .c: check fails at `c rules`.
  5. A null dereference that only clang's analyzer finds: check passes and analysis fails.
  6. `-Werror=analyzer-null-dereference` from gcc: check passes and analysis fails.
  7. A wrong argument type in a call: check fails at `c rules` (`-fsyntax-only`).
  8. A `#[repr(C)]` field renamed in core/src that an unchanged .c uses: check fails at `c rules`.
  9. A banned function in an unchanged .c: check fails.
- **A standalone analysis:** `rm -f "$MORK_OUT/include/mork_core.h"`, then `mise run analysis` passes, and it
  passes in a fresh worktree.
- **The gate on CI:**
  - On a throwaway branch carrying fault 5, CI's Check passes, its Analysis fails and Test does not run.
  - Then the remote branch is deleted with `git push origin --delete <branch>`.
- **The tip:** `timeout 10m mise run check`, `timeout 10m mise run analysis`, `timeout 10m mise run test` and
  `dev-proc check` pass.
- **The gate on deleting `together`:** a controlled test of the serial check under a drive's load (`parallel: 3`).
  - **Before each run:** clean only the workspace's own artifacts, so both clippies recheck every workspace
    target while the third-party ones stay warm and cut 1's `rust dependencies` stays absent. The command is
    `mise x -- cargo clean -p mork-core -p mork-test-support -p mork-heap -p mork-capi -p mork-server -p mork-assets -p mork-tool-support -p mork-content -p mork-harness`.
    A bare `cargo clean` is not used.
  - **Three runs** of `mise run check`, with `uptime` recorded before and after each.
  - **At least one run pinned to a third of gpc21** (`taskset -c 0,1,2,8,9,10 mise run check`: three cores and
    their hyperthreads, per `lscpu -e`), taken when the load is below 6, so the test holds the share one of three
    drive slots gets.
  - The step lines, the `uptime`s and the pinning go in STATE.
  - If any run passes 50 s, `together` stays, with one lane for the two clippies and one for the tail and both
    rule steps.

**Measurement:**

- Two dispatched CI runs, cold then warm, with both steps' lines and the runner's CPU model in STATE Evidence.
  - For the cold run, a temporary commit may give the linux job's rust-cache a branch-only `prefix-key` with
    `save-if: false`, so main's cache is not evicted.
  - That commit is dropped afterwards, as stage 0 dropped its own. CI must then pass again on the clean tip that
    merges (AGENTS.md, "integrate").
- Locally: the three runs above, as CPU-s (`TIMEFORMAT='%U %S'`) and step lines.
- measure-test.sh only shortens, so no `suite-measure` is owed.

### Stage 2: harness step 2 (B-TFJJWMMNKLCORSTS, its own unit)

- **Change:** as that item and its design.
- **Expected time:**
  - Check: unchanged, plus at most 1 CPU-s of clippy off the critical path.
  - Analysis: shellcheck from ~20.5 to an estimated 6–8 CPU-s, about −6 s on CI.
- **Verification:** its design's, the scenarios run end to end.
- **Measurement:** the plan's `sc-bench.sh` on the unit's tip, CI's Analysis step times, the harness build's
  ceiling (D-SW75FPCZYXXXX77O), and a `suite-measure`.

### Stage 3: the check's parsers into the harness (backlog item to file)

- **Change:**
  - `harness wall-check` replaces scripts/wall-check.sh, and wall-check-test.sh's cases become unit tests.
  - header.sh's naming checks become a harness subcommand over the generated header.
  - Generation stays cbindgen's.
  - check.sh and analysis.sh `prepare "build harness" cargo build --quiet -p mork-harness` and export
    `MORK_HARNESS` to the built binary, as test.sh does. On CI rust-cache drops workspace binaries, so without
    that the harness's cold build would land inside the timed `wall check` step. Every later call, `budget_finish`'s
    among them, then runs the binary without asking cargo.
- **Expected time:** check −0.8 CPU-s locally, and CI's wall step from about 3 s to under 1 s.
- **Verification:** every wall-check-test.sh case carried over, plus planted hits in a test, a comment and a
  string. Planted unprefixed `#define`s and type names fail the header check.
- **Measurement:** the check's step lines, local and CI.

### Not staged

The check and lint scripts move into a `harness check`/`harness analysis` runner only if the owner chooses Q3's
second option.

## 6. Records affected

- **D-BICKFKUA46XDTJ2L** (structural): superseded through `dev-proc record --supersedes`. The new record keeps one
  shell and the mode gate, says that lint-shell.sh's rules run in check and its weighted shellcheck in the
  analysis, and updates `read_if` and `refs`.
- **A new structural decision**, the owner's: "The check holds the lints whose cost follows the change and the
  cheap whole-tree rules; the path-sensitive and whole-program analyses run once per CI run, between the check and
  the tests, under a budget of their own."
- **PILLARS:** "Static analysis", both paragraphs, and the Agreements row (§3.3).
- **Stage 0's draft Harvest decision** (two balanced lanes through `together`): not recorded if the gate in §5
  deletes the lanes. Its other halves (prepare for third-party fetches, the clippies in series) go into the new
  decision's consequences.
- **D-SW75FPCZYXXXX77O:** stands. If Q3's first option is taken, a consequence names the trigger in §4.1.
- **D-EO3FNQ5PABCIKKM3, D-SC4FSQVV67QKFLLA, D-4DCUEZRCVRYPM5K4:** stand.
- **AGENTS.md, Drive, "ci":** "check and test are steps of linux" gains analysis.
- **The plan's option (a)** (split env.sh/frames.sh): folded into B-TFJJWMMNKLCORSTS, whose Why gains the
  measured pool. **Option (b)** is dropped.
- **New backlog:** stage 3.

## 7. Open questions for the owner

Each gives the recommended answer first.

1. **Where do shellcheck and C's path analyzers run?**
   1. **Once per CI run only.** `shellcheck -x`, clang's analyzer and gcc `-fanalyzer` move into a CI Analysis
      step before the tests. The commit keeps the cheap rules, `gcc -Werror -fsyntax-only` and clang-tidy's other
      checks (3.7 CPU-s), so C still compiles clean and keeps its bugprone and cert rules on every commit.
      `together` can go. This is your "once per merge". C's analyzers are paired with shellcheck because they
      are the same kind of whole-tree cost. `mise run analysis` can still be run locally on demand.
   2. **Scoped per commit, and the whole tree in CI.** Earlier findings, but it needs the hook enabled, and
      because of the generated header about half of code commits widen to every C file. `together` stays.
   3. **Only shellcheck moves to CI.** C's analyzers stay per commit, CI's check stays near 51 s on the slowest
      runner, and `together` stays.
2. **The analysis's budget.**
   1. **60 s now, enforced wherever it runs.** Tighten it once 15–20 CI runs cover the slowest runner class
      (about 35 s today, so about 45 s), as CI's test budget was set.
   2. **No budget,** only the job's timeout.
3. **Where does the check's implementation live?** ("is shell code the proper place for these checks?") Your
   split-now choice is answered by stage 2: the env.sh/frames.sh split alone measured −2.7 of 20.5 CPU-s, and
   harness step 2 makes it anyway.
   1. **Thin shell for the steps, Rust for the parsers.** check.sh, analysis.sh, lint-c.sh and lint-shell.sh stay
      shell, a line of tool runs without lanes. wall-check.sh and header.sh's naming checks move into tools/harness
      (stage 3), and env.sh's process layer and frames.sh with harness step 2.
   2. **The check itself into the harness.** Also move the check runner and the lint scripts' pools, source graph
      and wrapper resolution into a `harness check`/`harness analysis`, leaving `mise-tasks/{check,analysis}` thin
      wrappers. It opens the way to a pass cache, but adds a few hundred lines of runner, pool and graph code to
      the harness to replace about 250 lines of shell, before scheduling or a pass cache needs it. The check
      builds and runs the harness under either option.
4. **When does harness step 2 run?**
   1. **The depth slot's next harness unit once stage 1 merges,** since your question counts as the ask under the
      pull rule.
   2. **Leave it to the pull rule,** as no budget needs it now.
5. **Stage 1's home and criteria.**
   1. **This unit.** Stage 0 merges to main now, so main stops overrunning, and stage 1 follows on task/check-speed,
      with the second criterion reworded to "every lint the check ran still runs on every CI run, with the same
      coverage".
   2. **Close check-speed at stage 0** and open a new task for stage 1.

## 8. Unmeasured

- The CI times of stages 1 and 2. They are projected from step times measured one after another (§5), not run.
- The serial local check on gpc21 without the analyses. It is §5's gate on deleting `together`.
- Stage 2's shellcheck saving, estimated from per-file costs.
- How often analyzers have failed CI or local checks. This would size the feedback lost by moving them to merge
  time.
