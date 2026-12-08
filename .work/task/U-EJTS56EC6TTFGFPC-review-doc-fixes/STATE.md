---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-08
success_criteria:
  - Every item of the Scope checklist (both overarching reviews of 2026-12-08) is fixed after checking it against the code, or noted in Evidence as wrong or overtaken
  - No code comment or doc cites a record id that does not exist (a scan shows it)
  - CI green on the branch
---

# task/review-doc-fixes

## Purpose
The comment and doc fixes of both overarching reviews of 2026-12-08 (beside shared-world), and the comments citing record ids the records sweeps dropped, as the Scope checklist lists them.

## Scope
In: the checklist below, each fixed after checking it against the code, or noted in Evidence as wrong or overtaken. R1 is review-overarching-2026-12-08.md, R2 review-overarching-2026-12-08b.md, both beside shared-world; an item names its review and finding, and the place to look where it moved. Comment and doc changes only, except where a finding says the code is wrong (R1 C8's lint reasons).

Dead ids in code and docs (no comment or doc may cite an id that does not exist; scan for them at the end):
- [x] `client/src/world_target.h`: B-AZKRGORUVKFAE62N (deleted; world_target.c implements it): drop. Done: Dropped.
- [x] `core/src/session.rs:12`: B-O4KT (deleted): drop. Done: Dropped.
- [x] `server/src/residency.rs:2`: B-TNUS: cite B-ZD6EKICRGMLAYAMH, which absorbed it. Done: Cites B-ZD6E.
- [x] `server/tests/allocation.rs:5`: B-QT3V, and `:6`: B-KW4EBVR2F5X5OMTY: cite B-7YKVF46JR7RUJEPJ, which absorbed both. Done: One cite of B-7YKV for both.
- [x] R1 C1: `PILLARS.md:67` and `server/src/lib.rs:1` cite D-GB2UEMPM6DXPL7LQ: cite D-B55FU43Y54ZJ5EEM. `capi/src/lib.rs:3-4`'s single-player-links-the-server sentence goes. Done: PILLARS and server/src/lib.rs cite D-B55F; the capi sentence is gone.
- [x] R1 C2: B-A5F2 at `core/src/replica.rs:21` and `server/tests/interest.rs:1`: drop. B-OTZW at `client/src/luau_env.h:9`: repoint to B-PLGINX3NRFRHNRW2 or drop. U-JYAHWXOWSI7GPI4P at `scripts/ui-screen.sh:5`: cite D-CBCY4M2MH23FPM7A. Done: B-A5F2 dropped at both; luau_env.h repointed to B-PLGI (the allowlist's helpers); ui-screen.sh cites D-CBCY.

Comments that say what a decision does not (R2 part 1):
- [x] `core/src/content/mod.rs:3-4`: "a server running inside the client (single-player)"; D-B55FU43Y54ZJ5EEM makes it a child process (R2 D1 is the same). Done: Single-player is named as the client's child process (D-B55F), in the future tense: survival-loop builds it.
- [x] `core/src/content/actors.rs:148-149`: cites D-4LRBHAGACUTIZZP6 for a kind's model and habitus being tuning; cite D-X2RP3UPR2HQ62XAI. Done: Cites D-X2RP.
- [x] `core/src/content/server.rs:139-141`: cites D-NQZOY45L24TQMRQ7 for "held from tick T plus load_ticks"; cite D-EPAZAW7B2F6GAWUE. Done: Cites D-EPAZ.

Top-level docs, CI and scripts:
- [x] R1 C4: `.github/workflows/ci.yml:4` "anything else arrives as a pull request": a branch is run by dispatch. The trigger itself is B-F6YTIXB3WYRK4P3T, not this task. Done: "a branch is run by dispatch"; the trigger stays B-F6YT's.
- [x] R1 C5: `scripts/ui-analyze.sh:16` names `mise run setup`; `scripts/deps.sh` fetches Luau. Done: Names scripts/deps.sh.
- [x] R1 C6: `PILLARS.md:58-59` and `capi/src/ffi.rs:18`: output written only on success, except `why`, which every return writes. Done: Both say: written only on success; `why` is the exception, written on every return. ffi.rs says mostly by `deliver` (three calls copy out themselves, still only on success).
- [x] R1 C7: `PILLARS.md:90-91` and `tools/assets/src/lib.rs:6-7`: a moved tag is checked under `fetch --remote`, in CI. Done: Both say a moved tag is caught by `fetch --remote`, which CI runs.
- [x] R1 C8: `#[allow(unsafe_code)]` without a reason at `core/src/replica.rs` (was :1514); lints off without a reason at `core/src/metrics.rs:75` and `server/tests/support/mod.rs:171`: add the reasons. Done: Reasons beside both `#[allow(unsafe_code)]` test helpers in replica.rs (two now), metrics.rs's casts and support/mod.rs's link_loss_permille cast.
- [x] R1 C9: `scripts/build.sh:4,7`: every variant also builds `ui-test`, linux `world-test`. Done: ui-test in every variant, world-test under linux; asan builds no windowed client.
- [x] R1 C10: `mise-tasks/test:2` and `scripts/test.sh:2-3` list steps: cue `scripts/test.sh` instead. Done: The task's description cues scripts/test.sh; test.sh's header points at the steps below it.
- [x] R2 B1: `PILLARS.md:104-106`, `mise.toml:45`, `.github/workflows/ci.yml:56`: CI runs the software-drawn steps; its budget leaves them out. Done: PILLARS, mise.toml and ci.yml say CI runs the drawn steps and its budget leaves them out.
- [x] R2 B2: `mise.toml:37` "run before every commit": with the owner's ruling on PILLARS' check sentence (Next). Done: mise.toml and PILLARS: CI is the gate, the hook runs where a clone enables it.
- [x] R2 B3: `scripts/stamp-test.sh:3-4`: the judgement voids a measured run that does not count and leaves an unmeasured one unjudged. Done: stamp-test.sh's header says so.
- [x] R2 B4: `mise-tasks/prerequisites.tsv:32`: Xvfb also serves the suite's window steps. Done: its reason names both.

Intent written as present fact (R1 B):
- [x] B1: `core/src/world/light.rs:8-9`, `mesh.rs:8-10`: nothing on the server reads light yet. Done: "once it reads light"; mesh.rs: where the sim "is to" read it.
- [x] B2: `core/src/world/codec.rs:3`, `worldgen.rs:16`, `core/src/identity.rs:38`, and (R2 D7) `core/src/content/blocks.rs:76-77`, `tools/content/tests/identity.rs:2,47`: no save and no content cache exist yet. Done: Each now speaks of the save and the content cache as to come; the two `tools/content` lines too.
- [x] B3: `server/src/server.rs:51-53`: nothing reads the secret seed. Done: "are to be placed from it, and nothing reads it yet".
- [x] B4: `capi/src/state.rs:469-470`: MorkView.trust's doc against trust(); the code side is B-FVALZ2VEDEBN2Q7K. Done: The doc says what the code does (kept until the next join) and cites B-FVAL for the code side.
- [x] B5: `client/src/launch.h:52-53` and launch.c's usage: `--crash-test` is the headless client's. Done: launch.h says the headless client's; the usage marks it (headless). Refusing it in the window client would be behaviour: backlog candidate.

Comments, core:
- [x] R1 E1 `core/src/replica.rs:240`; E2 `core/src/session.rs:921-922`; E3 `protocol.rs:24-26`; E4 `core/src/protocol.rs:266-267`, `core/src/net/server.rs:86-87`; E5 `core/src/net/server.rs:220-222`; E6 `net/client.rs:283,294`; E7 `world/store.rs:4`; E8 `actors/rigs.rs:12`; E9 `actors/compose.rs:16`, `layers.rs:13-14`. Done: E3 cues `Tag::trailing_len` instead of listing; E4 names the server's decline at a join it has no seat for; E9's id is the spawn seed (and layers.rs's phase_for).
- [x] R1 E10 `core/src/world/worldgen.rs:165`; E11 `core/src/world/light.rs:332`; E12 `core/src/movement.rs:324`; E13 `core/src/net/server.rs:98-99,139`; E14 `net/mod.rs:1-2`; E15 `workers.rs:8-9`; E16 `shared.rs:75-76`; E17 `world/coords.rs:12-14`; E18 `world/light.rs:188-189`; E19 `inbox.rs:1-3`; E20 `actors/table.rs:335`, `compose.rs:75`, `capi/src/ffi.rs:653`. Done: E14: quinn and rustls stay behind net; tokio is the callers' too. E16: `announced` is the default after a decline at the hello. E19: shared.rs's `park` too. E20: hits at `hit_at` when that is sooner than the wind-up.
- [x] R1 E21 (low): `actors/table.rs:187,160`; `actors/rig.rs:420`; `core/src/protocol.rs:107-108` (was :82); `protocol.rs:3-6`; `replica.rs:7-9`; `world/table.rs:1-3`; `core/src/content/habitus.rs:65` (was content.rs:312-313). Its replica.rs:1176 is rewritten: drop it. Done: table.rs:160 the step's other refusal (longer than a move); :187 lowest first only from a new table; rig.rs:420's message (at most one, exactly one when it does not loop); protocol.rs steps a metre, and its control-stream list (column wants, refusals); replica.rs:7-9 adds refused neighbours; world/table.rs names the sim's hold; habitus.rs:65's reason no longer claims a tick.
- [x] R2 D2 `core/src/content/server.rs:155-157` (least subscriptions is nine with the kept ring); D3 `server.rs:436` (259 by 259); D4 `client.rs:376` (131 by 131 by 13); D5 `client.rs:19-21` (15925 with the ring); D6 `server.rs:77` (MAX_QUEUE_DEPTH's own reason). Done: D6 states MAX_QUEUE_DEPTH's own reason: each queue is allocated whole at start, some per client.

Comments, server and C API:
- [x] R1 F1 `capi/src/ffi.rs:427` and `:19-20`; F2 `capi/src/timings.rs:14`, `capi/src/ffi.rs:989-990`; F3 `server/src/stats.rs:59`; F4 `capi/src/ffi.rs:880-882`; F5 `server/src/stats.rs:43`, `server/tests/world.rs:41-42`; F6 `capi/src/state.rs:439`. Done: F1: the ffi header says every pointer given is borrowed from a block the client lent; the "one function" sentence is gone. F2 cues `Timings::record_clients`. F4 names `stale_after_ticks`.
- [x] R1 F7, widened by R2 E7: `server/src/main.rs:140-141` "cannot listen on" covers content, block table, worldgen and habitus faults and thread failures: "cannot start". Done: "cannot start on".
- [x] R1 F8 `server/src/residency.rs:553`. Done: "as the empty seats are skipped".
- [x] R1 F9, widened by R2 E6: `server/src/residency.rs:6-7` "a tick never generates" against the desk's edit of an unheld chunk (`server/src/sim.rs:462-465`). Done: Holding never generates on the tick; only the desk's edits of an unheld chunk do (`Sim::edit`).
- [x] R1 F10 (low): `server/src/main.rs:11`; `capi/src/ffi.rs:366-368` omits BadState. Done: main.rs names the key, build, packs and block lines; known_servers names BadState.
- [x] R2 E1 `server/src/sim.rs:1081` (the test set, not the shipped world); E2 `server/tests/scenarios/terrain.rs:38-39,58` (refused by count, not layer); E3 `server/src/sim.rs:353-355` (an overdue input carrying a build keeps its place); E4 `sim.rs:1425-1426` (seat order); E5 `server/src/pacer.rs:102` (eleven). Done: E3 also says an overdue build that finds the queue full is refused (backlog candidate).

Comments, client, content and tools:
- [x] R1 G1 `client/src/ui_tree.h:17`; G2 `client/src/platform.c:1`, `crash_log.c:1` (C23); G4 `client/src/report.h:21-23`, `report.c:8`; G5 `client/src/ui_pool.h:25`; G6 `client/src/walk.h:29`; G7 `client/approved-headers.txt:2-3`; G9 `content/ui/types.luau:56` (settle which side is meant). Done: G1 cues UI_INTENT_VERBS. G9: the types now make a button's id optional, as the host (path-named when absent) and a window's id already are: the lead to confirm.
- [x] R2 F1 `client/src/window_main.c:5-7` (exits 1 on any failed shot); F2 `client/src/visit.h:47-48,54` (`near_drawn` becomes `near_meshed`, comment and field); F3 `content/ui/types.luau:24-25` (one stage); F4 `tools/assets/tests/pin.rs:1-2` (the compiled base set, packs too). Done: F2: field `near_drawn` renamed `near_meshed`; the printed mark name connect-to-near-view is unchanged.

Out:
- Moot since R1, dropped: C3 (AGENTS.md says "a review"), D1-D5 (the records sweeps), D6 (both units closed), D7 (the item is deleted; its cite is above), G3 (set_lines is gone), G8 (the 16 MiB sentence is true at the shipped view), E21's replica.rs:1176.
- R1 C11 and R2 A7, pruning merged branches: the lead's chore. R1 A and R2 A: owner calls and backlog (R2 A1-A3 are B-UZSGESRG7BYYRW2B, B-PNP4AKH5PAA6JZVW, B-HDOSFV24TISTWNTZ).
- R2 C: C1-C4, C10 and C12 were applied on main by task/records-sweep-2; C5-C9 are slice/avatar's; C11 (horde's criterion) is the owner's.
- Renames task/naming-calls makes (R2 N15 among them); this task runs after it merges and re-sites what it moved.

## Context & constraints
Paths and lines are as the reviews read them at 50f3a70 (R2) or earlier (R1, re-sited by R2 G where moved); naming-calls will move more. Comments hold why, not what (PILLARS: zero drift); a fix that would restate code cues it instead.


## Next
The lead's review and merge; CI on the branch is green. The owner's rulings (2026-12-08) are applied in PILLARS.md and mise.toml: CI is the gate and the hook runs where a clone enables it, so setup does not set it; a branch edits only its own unit's documents.

## Evidence
- Every Scope item is fixed; none was moot or wrong at main 3242ec0 (naming-calls moved lines, not findings).
- Dead ids: a scan of every `[BDLU]-` id cited outside `.work/` (and `riff/`) against the record files and unit folders names none that does not exist; before the fixes it named exactly the nine the Scope lists.
- Locally, under the rob1 lock held shared: `cargo fmt --check` and `cargo clippy --workspace --all-targets` clean; `scripts/lint-c.sh` exit 0. Nothing else built or run.
- CI green on 809aaa3 (run 47980433500, linux and windows): check took 15 s of its 60 s budget; the suite but its drawn steps took 79 s of its 105 s budget; the whole suite took 120 s (judged on rob1, not on CI).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] backlog: an overdue input that carries a build keeps its place in the player's queue (`server/src/pilot.rs#receive`), but `input_room` (`server/src/sim.rs`) sizes the queue for one overdue input; a burst of overdue builds from a stalled client fills it and the rest are refused as for a full queue. Size the room for it, or say why refusing them is right. → B-JJEYQYX6YGNPH5B3
- [x] backlog: an attack wind-up longer than the clip's `hit_at` hits at `hit_at`, before the wind-up ends (`core/src/actors/compose.rs#attack_clip_time`). The comments now say so; if the wind-up is meant to hold the hit back, the clip should wait instead. → B-MMTFZ3LIG2S426CI
- [x] backlog: the windowed client accepts `--crash-test` and ignores it (`client/src/launch.c`); refuse it there, or move it out of the shared options (R1 B5's other fix). → B-XCZPWK7FPDMTRAYQ
- [x] decision: a UI button's `id` is optional, as the host names an id-less button by its path (`client/src/ui_tree.c`), and `content/ui/types.luau` now says so (R1 G9); the lead to confirm or reverse. → D-MFPLED3C5NFV6EVX
- [x] perf: no performance surface: comment, doc and message changes only, and one private field renamed.

## Log
- 2026-12-08 initialized
- 2026-12-08 scope written from both overarching reviews (records sweep 2)
- 2026-12-08 phase initialize → execute
- 2026-12-08 top-level docs: the owner's rulings applied in PILLARS.md (CI is the gate and the hook is a clone's opt-in; a branch keeps its own unit's documents, as AGENTS.md says; the lean-cycle paragraph trimmed to its why with a cue to `scripts/budget.sh#budget_judge` and D-4DCUEZRCVRYPM5K4, per R2 A4), with C4, R2 B1, B2 and B4 (86ea0ec)
- 2026-12-08 scripts: C5, C9, C10, R2 B3, and ui-screen.sh's dead id (1988e93)
- 2026-12-08 core: the dead ids, R2 part 1, B1, R1 E1-E21 and R2 D2-D6, C8's core reasons (8ed99a7)
- 2026-12-08 server: the dead ids, C1's lib.rs, C8's support reason, B3, F3-F9, R2 E1-E5 (30a7968)
- 2026-12-08 capi: C1's lib.rs sentence, C6, B4, E20's ffi.rs, F1, F2, F4, F6, F10 (5e90b9d)
- 2026-12-08 client, content and tools: the dead ids, C7's tools/assets, B2's tools/content, B5, G1-G9, R2 F1-F4 (809aaa3); CI green on it (3a37812)
- 2026-12-08 the Fable review approved; its fixes: PILLARS says documents where it means a branch's, MorkView.trust's doc names forget, protocol.rs's trailing bytes, three nits and four re-wrapped paragraphs
- 2026-12-08 phase execute → finalize
