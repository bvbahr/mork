# Overarching review 29 (2026-12-10), range a43f9a41..13ab857c

Run by a fresh reviewer agent on main at 13ab857c. It was read-only: nothing was built or run except `dev-proc check`, which passed (`ok (1 root)`). The range holds three units:
- task/model-identity (456de6fb, with be75a489's rustfmt);
- task/ci-margin (2168117e);
- task/glue-folder (92b90761).

It also holds review 28's fixes (b5115771) and record commits.

## Dispositions
1–3, 6, 7 and the nits on the client-test guard, the EXIT trap and D-Z32's Consequences: direct fixes on fix/review-29, merged 1e68ddb6 (CI 48529331584). The fixer's leftovers (night PLAN's machine names, night DESIGN's estimates as numbers) are B-HNIR3OZ6MEFIRBP4.
4. CI on main: green at 705b81b2, then at 83ddd762 with the fixes; later runs of main abort on the join among seven's 25 s guard, held by the owner's world-bounds call (B-LCRKFUSRH743OFQ5).
5. The judged suite run waits on the owner's powersave step on the build host (task/suite-stamp, awaiting owner); the unjudged suites keep their times in the units' Evidence.
Nit, branches: task/glow-shade pushed, merged task/content-cache and task/day deleted on both remotes; demo asked of the owner (drive-calls/2026-12-10-glow-crowd).
Nit, ci-margin's release: logged on the project as the lead's call at its merge.

## Findings

**The hand-resolved merges are correct.**
- 456de6fb's `manifest.rs` takes content-fetch's two-text `LoadError::unusable(..)` for the `([], [])` arm, which is the only conflict. Every other arm is the branch's own. The match is exhaustive and correct:
  - `[_, ..], [_, ..]` is both kinds;
  - `(mobs, [])` and `([], dolls)` are reached only with two or more entries.

  The merge was committed unformatted (finding 4).
- 92b90761's `measure-test.sh` keeps ci-margin's `MORK_HARNESS` branch. It also gives glue-folder's fix (`CARGO_TARGET_DIR='$cargo_dir'`) to the cargo fallback, which is the right union of the two.

**No test was weakened.** Each change keeps or adds what its test asserts:
- `read_together` makes the same reads in the same order (`ask_together` joins its callers in order).
- `laying_desk` doubles the edits a tick under the same `assert_tick_budget` and `BURST_KBIT_LIMIT`. The clean roof gains two assertions: no refetch, and a delta for every edit.
- The doll's floors are the same voxels.
- client-test.sh keeps every scenario's counts and texts. Its stale-join stand-in still starts after player_join's first look, which is immediate (`scripts/env.sh:272-273`).
- The fetched-once scenario's client content, short-view-distance, differs from base only in the local `client.json`. Its shared content is base's, so it is still other content than skewed's.

**Review 28's fixes hold:**
- D-2A5W's floor exception, and its refs to `seed_top` and `topmost_below_seeded`;
- D-KYR4's bound and title, and the `joins_in_flight` and `MIN_CONTENT_PATIENCE_MS` docs;
- cache PLAN's ticks and STATE's Context;
- the night Evidence line for task/glow, and the milestone log line for spawn-standing;
- `COVERED` derived from `MAX_BODY_VOXELS`, with its test;
- L-OKVY's ref and wording;
- B-YPZK's ActorBox note;
- night DESIGN Part 3's actor box. Every symbol it now cites exists: `ACTOR_BOX_SIDE/CHUNKS/COLUMNS`, `LIGHT_SLOTS`, `Replica::retire/request/complete/complete_mesh/begin_end`, `Session::cancel_all`, `LightVolume::begin`, `ActorBox::begin`.

The leftovers review 28 left open are finding 6 (the machine names) and finding 7 (night DESIGN).

**No parent Evidence line is missing:**
- avatar `STATE.md` has model-identity's line (456de6fb, CI 48515770634);
- the project `STATE.md:45-46` has ci-margin's and glue-folder's lines;
- the drive log counts the three merges 1, 2 and 3 of 3 since a43f9a41, with review 28's fixes not counted.

Twelve findings follow: no Must, seven Should and five Nit.

### 1. Should: a doll's part models and motions are still chosen by the manifest's order
- **Kind:** code vs records
- **Sides:**
  - `core/src/actors/manifest.rs:197-198` (doc of `resolve`) says pack and id is "the identity `doll_files` finds a doll's parts by, so the manifest's order never picks among entries".
  - D-Z32GZN23UEAK2S5L, Why: resolving by pack and id "makes the manifest's order irrelevant, as D-KRHM3ETE3FE6CWUA requires of an ambiguous model".
  - D-KRHM3ETE3FE6CWUA: "An unavailable or ambiguous model is an error, never a fallback figure."
  - **The code:** `Manifest::doll_files` (`manifest.rs:311-314`) takes each part with `.find(|model| model.id == *id && model.asset_pack == doll.asset_pack)`, the first match. It collects every motions file of the pack and rig, duplicates included (`:328-332`). `core/src/actors/doll.rs:635` then takes the first motions file of a name.
  - `tools/fixtures/reference.mjs:50` collects the motions the same way.
- **Failure:** a release lists `bust` twice in asset pack `q` (two item entries with different paths), or two motions files `walking` for one rig. The doll loads and draws whichever entry comes first, and reversing the manifest silently changes the drawn part or clips. `resolve` alone refuses duplicates, and `a_model_is_its_asset_packs_entry_whatever_the_manifests_order` reverses the lists but checks only `resolve`'s outcome, not `doll_files`'.
- **Also:** D-Z32's Context says `doll_files` "matched a doll by asset pack and id". It is handed the doll, and matches only that doll's parts and motions by pack.
- **Wrong side:** the code, or the overclaiming doc and decision.
- **Fix:** refuse more than one candidate in `doll_files` as `Broken`, both for a part model and for a motions id within a pack and rig, and extend the reversal test to `doll_files`' outcome. If that is deferred, narrow the `resolve` doc and D-Z32's Why to the kind's own model, file a backlog item, and correct D-Z32's Context.

### 2. Should: two decisions still say a checkout's harness always runs through `cargo run`
- **Kind:** code vs records
- **Sides:**
  - `scripts/test.sh:77` exports `MORK_HARNESS=$cargo_dir/debug/mork-harness` once the harness is built.
  - `scripts/env.sh:119-120#harness` then runs that binary directly. Every suite step after the build does so.
  - D-SW75FPCZYXXXX77O, Consequences (`:23`): "In a checkout it is a dev tool, run through `cargo run -p` by env.sh's `harness`".
  - D-K5AJIJIXNXIMPVTI, Context (`:15`): "In a checkout the harness runs through `cargo run -p`, so a stale harness is built by its first call". That still holds for calls before `test.sh:77` and outside the suite, but not for the suite's steps.
  - D-K5AJ:21 ("cold 3.9 s on rob1") and D-SW75:31 ("measurement on rob1") also name the reference machine, against PILLARS "One reference machine". This predates the range and was found in passing.
- **Drift:** an agent reading D-SW75 assumes every harness call in the suite re-checks staleness through cargo. It no longer does: a harness edited during a suite run is not rebuilt.
- **Wrong side:** the records.
- **Fix:**
  - Replace D-SW75's sentence: the suite runs the binary it built, named in `MORK_HARNESS`, and any other caller runs through `cargo run -p`. Add `scripts/test.sh` and `scripts/env.sh#harness` to its refs.
  - Restate D-K5AJ's Context the same way.
  - Say "the reference machine" in both.

### 3. Should: the cargo path of the harness is no longer exercised by the suite, though every deploy from a checkout takes it
- **Kind:** test coverage (cross-unit)
- **Sides:**
  - `scripts/test.sh:77` exports `MORK_HARNESS` before `step "measurement glue"` (`:126`). So the glue's checks never reach two pieces of code:
    - `scripts/env.sh:121-122`, the `cargo run` branch;
    - `scripts/measure-test.sh:528-529`, the stand-in's cargo fallback, which is glue-folder's fix as resolved by hand in 92b90761.

    These include `gated`/`frames_judged`, which call env.sh's `harness`, and the deploy stand-in.
  - Before ci-margin the glue ran the env.sh branch 57 times a suite.
  - `scripts/deploy.sh`, run bare from a checkout, is how every reference-machine measurement starts. It calls `harness lock-held` with `MORK_HARNESS` unset, so on exactly that branch.
- **Failure:** a regression in the cargo branch shows first at a deploy, not in CI, because only the `MORK_HARNESS` branch is tested. Examples: quoting, the `--manifest-path`, or a reintroduced build in `target/` (L-OWVC7D42TOTTMAQK).
- **Also:** glue-folder's Evidence (five concurrent runs, no stray `target/`) was taken before the merge, on the cargo path. The merged code takes the other branch in the suite.
- **Wrong side:** the tests.
- **Fix:** add one cheap case to measure-test.sh that runs a harness call, or one `deployed_with` case, under `env -u MORK_HARNESS`. That costs one warm `cargo run`, about 0.1 s. Assert that it builds nothing outside `$cargo_dir`.

### 4. Should: no CI run is logged on main since the hand-resolved glue-folder merge; the model-identity merge was pushed unformatted
- **Kind:** process vs AGENTS.md / the lead's own rule
- **Sides:**
  - Project `STATE.md:297`: "main green at be75a489 (CI 48519950779 …)". Nothing after it shows CI on 2168117e, 92b90761 or 13ab857c.
  - glue-folder's CI 48521555695 ran on its branch at 606ffe4c, which held main as of be75a489 and not ci-margin's `MORK_HARNESS`. The code on main now, with the hand resolution, has had only "the glue passed and check took 30 s on the merge".
  - 456de6fb was committed with an unformatted hunk, which `mise run check` (rustfmt) fails. be75a489 fixed it nine minutes later. The lead's memory rule is "build all tests and run check before pushing a hand merge".
- **Failure:** the next unit to branch from main inherits a combination nobody ran on both jobs, Windows included.
- **Wrong side:** the process.
- **Fix:** dispatch `ci.yml` on main at 13ab857c, watch the newest run id (a dispatch cancels a same-ref push run), and log "main green at 13ab857c (CI …)". Run check before committing a hand-resolved merge, not after.

### 5. Should: the judged suite run is overdue a second time, and the suite's unjudged times in range exceed the budget
- **Kind:** perf gap vs PILLARS
- **Sides:**
  - `PILLARS.md:118`: the whole suite is judged on the build host "at each overarching review".
  - Review 28 deferred its judged run to an unloaded host (project `STATE.md:294`). No measured run is logged since.
  - Unjudged suite times in the range against the 120 s budget:
    - glue-folder at ce0039c3: 141 s (load 6-14);
    - glow-shade's branch: 138 s;
    - ci-margin's back-to-back runs: 96 s (load 5-9).
- **Failure:** the cycle's budget may already be broken on the build host, and nobody can tell, since only measured runs count. Two reviews in a row now carry it.
- **Wrong side:** neither yet; the judgement has to happen.
- **Fix:** the lead runs `mise run test --measured`, bare, at 13ab857c (for example in `.claude/worktrees/judged`) when the coders' suites pause, and records it in this review's project-log line. If it is over the budget, that is a perf backlog item, or B-KUWWNEWBO6MQD4L5's cuts.

### 6. Should: review 28's machine-name leftovers are all still wrong on main
- **Kind:** records vs PILLARS "One reference machine" and AGENTS.md "build host … named in its `CLAUDE.local.md`"
- **Each leftover, checked at 13ab857c:**
  - night `STATE.md:32` (Context): "confirmed on rob1's Radeon". **Still wrong.**
  - limits `STATE.md:21` (Scope, Out): "confirmed on rob1's Radeon, owner 2026-12-10". **Still wrong.**
  - limits `STATE.md:23` (Plan): "deb15's deploy env sets DRI_PRIME=1". **Still wrong.** 16e67aed fixed only "rob1's trials" in the same sentence.
  - glow-draw `STATE.md:33` (Evidence): "deb15 under load … measures it on rob1". **Still wrong on main.** Its branch (origin/task/glow-draw f6e8c35c) has dropped the line, so it goes at that merge. Main's criteria `:10-12` also still claim the drawing until then.
- **New in range:**
  - B-HLJIO4XNRWQVLJJX:9: "On deb15 the main checkout and six worktrees".
  - The two decisions in finding 2.
- **Wrong side:** the records.
- **Fix:** "the reference machine's Radeon" at night :32 and limits :21. "the build host's deploy env" at limits :23. "the build host" in B-HLJIO. Leave glow-draw to its merge, or edit main's copy now if that merge is far off.

### 7. Should: night DESIGN's leftovers are still wrong, and its "What already exists" table has more dead line refs and a stale row
- **Kind:** docs vs code
- **Review 28's named leftovers, checked at 13ab857c:**
  - `DESIGN.md:29` and `:128` "sim.rs:43–81": **still there and stale.** `struct Clock` is at `server/src/sim.rs:46` and its impl ends about `:91`.
  - `:31` and `:150` "walk.c:54": **still there and stale.** `client/src/walk.c:54` is `walk_script`. The stamp is at `walk.c:95`, and it is `clock_tick + 1`.
  - `:238` "(29)": **still there.** It is a copied value of `CARRIED_GRID_SIDE`.
  - `:238` and `:420` "24,389 bytes": **still there.** It is a copied size, 29³.
- **New dead refs in the same table:**
  - `:30` `capi/src/state.rs:489–490`: `last_server_tick` is at `:530`.
  - `:31` `core/src/net/client.rs:357–369`: now `content_held`. The `Tick` handling is at `:483`.
  - `:33` `light.rs:36`: `perceived` is at `:44`.
- **A stale row:**
  - `:31` "The client's clock … it has no clock of its own" is false since night task 1. `capi/src/sky.rs#Clock` is heard each pump (`capi/src/state.rs:1333`), and `MorkView::clock_tick` stamps walk and dig inputs (`walk.c:95`, `dig.c:37`).
  - `:33` "Nothing calls it with anything but full sky" is likewise pre-task-1.
- **Wrong side:** the DESIGN. glow-draw and glow-shade are built from it.
- **Fix:**
  - Replace each line ref with its symbol: `server/src/sim.rs#Clock`, `client/src/walk.c#walk_step`, `MorkView::last_server_tick`, `core/src/net/client.rs`'s `Message::Tick` arm, `light.rs#perceived`.
  - Cue `CARRIED_GRID_SIDE` and `CARRIED_GRID_VOXELS` instead of 29 and 24,389.
  - Either mark the table "as it stood before task 1" or bring the clock and perception rows up to main.

### 8. Nit: the full server now outlives four scenarios on a guard set for one
- **Kind:** code vs code
- **Sides:**
  - `scripts/client-test.sh:63`: `start_server` guards every server with `timeout 60`.
  - `:196-221` / `:297-303`: the full server is now stopped last, after the changed-key, exposed-key, crash, killed and survivor scenarios. Its comment at `:197-198` says so.
  - `:228`: the changed-key server binds `$trusted_addr` while the full server, on an ephemeral port, is still listening. Before, every earlier server had ended first.
- **Failure:**
  - Under a slow runner (wine or asan on a loaded host), the remaining scenarios pass 60 s from the full server's start. `timeout` kills it, `stop_server 2 0 1 1` fails with "the server failed", and the run is red for a time-out unrelated to the checked behaviour.
  - Rarely, the full server holds the port the clean server freed, and the changed-key server cannot bind.
- **Fix:** start the full server with its own, longer guard, for example an optional guard argument to `start_server`, and note the port overlap. Or move the full scenario after the trust scenarios but before the abrupt ends. That still overlaps its idle wait.

### 9. Nit: measure-test.sh's EXIT trap is not the one env.sh says owns it
- **Kind:** code vs comment
- **Sides:**
  - `scripts/measure-test.sh:30` sets `trap 'rm -rf -- "$work"' EXIT`.
  - `scripts/env.sh:199-205`: `stop_on_exit` is "the one owner of the script's EXIT trap among the helpers here" and overwrites it on each call. `server_start`, `player_join` and `frames_run` call it.
  - measure-test.sh sources env.sh and frames.sh. Today it calls those helpers only inside `bash -euc` subshells, so nothing clashes yet.
- **Failure:** a future glue case that calls `server_start` or `frames_seat` at top level silently drops the work folder's removal. The folder then piles up under `run/`, as B-HLJIO's orphans did.
- **Fix:** a comment at `measure-test.sh:30` that top-level helpers taking the EXIT trap are not to be called here. Or have `stop_on_exit` chain a script's own `on_exit` hook.

### 10. Nit: ci-margin's record was "held for the owner" up to the merge, and the hold's release is not recorded
- **Kind:** records vs records
- **Sides:**
  - ci-margin STATE at f23b8719^, Next: "Held for the owner: … Not merged". Its Log ends "held for the owner".
  - Its Evidence: "The lead accepted the fetched-once scenario's short view distance (same assertions)". The merge followed (2168117e). The project log says only "merged … and closed".
- **Drift:** a reader can't tell whether the owner answered or the lead judged the call to be its own. Nothing in AGENTS.md's owner-only list covers a test's content choice, so the lead's call looks within remit, but the record should say so.
- **Fix:** one log line in the project STATE: what the hold was for, and who released it.

### 11. Nit: branch hygiene against the push rule
- **Kind:** process vs the host's push rule (CLAUDE.local.md)
- **Sides:**
  - task/glow-shade is at 9568c115 locally (commits since its opening, including the over-budget STATE), but origin/task/glow-shade is still at 36b09ba4.
  - Merged branches still on origin: task/content-cache and task/day.
  - Locally: task/measure-contract (scrapped, D-5A4EW7VIGODJF3K7; locked worktree) and three `worktree-agent-*` branches, all merged.
- **Failure:** the owner and the next reviewer read a remote that is behind the work.
- **Fix:** push task/glow-shade to both remotes. Delete the merged branches on both remotes and locally, once their worktrees are released.

### 12. Nit: D-Z32's Consequences say only half of what changed
- **Kind:** records vs code
- **Sides:**
  - D-Z32GZN23UEAK2S5L, Consequences: one bullet, a model only in other packs is refused naming them.
  - The code also makes more than one candidate `LoadError::Broken`: the install's fault, which declines nothing. Its message is "listed N times as a mob/doll". Before, a duplicate silently resolved to the first entry.
- **Fix:** add that consequence. Fold it in with finding 1's narrowing, if that is the route taken.

## Summary
- The three units do what their records say.
- The two hand merges are right.
- ci-margin cut CI's non-drawn steps without weakening any assertion, and the clean roof gained two.
- The drift sits in three places:
  - model identity is enforced for the kind's model, but not for a doll's parts and motions, which the doc and decision imply;
  - the harness decisions predate `MORK_HARNESS`, and the suite no longer exercises the cargo path that deploys use;
  - review 28's named leftovers (machine names, night DESIGN line refs) are untouched, with a few more dead refs beside them.
- Two process items carry forward: no CI on main since the last two merges, and the judged suite run, now overdue twice, while unjudged suites in range ran 138-141 s against 120.

**Verdict:** no Must. Main is sound to build on once CI on 13ab857c is green. Findings 2, 6, 7, 10 and 12 are direct record fixes. Finding 1 is a code fix, or a backlog item with narrowed records. Finding 3 is a one-case test. Findings 4, 5 and 11 are the lead's process items.
