# Overarching review, 2026-12-08, third (main at 9f543f7)

Due after the third merge since the review at 50f3a70 (naming-calls, review-doc-fixes, ci-timeouts). One Fable reviewer, read-only: nothing was built, run or edited but this file. Weighted on `50f3a70..9f543f7`: the owner's naming calls, the two records passes that followed them, review-doc-fixes, ci-timeouts and the avatar slice's design.

How it was checked:
- Every decision's and learning's ref was resolved by script (path exists, `#symbol` found in it).
- Every record id cited anywhere in the tree was matched against the records that exist.
- The old words of each naming call were searched for in code, comments, content, scripts and records.
- Every symbol the avatar DESIGN.md cues was looked up on main.
- Findings of the first two reviews that are backlog items were looked up with `dev-proc find` and are not repeated; where one has changed, the finding says so and names the item.

Not covered: the unmerged branches (task/doll-load, slice/avatar), the shelf's sheets and manual, and a line-by-line reading of comments outside the files the three merges touched.

Each finding ends with its fix: **record/doc fix** (the lead applies it), **backlog**, or **owner call**.

## Summary

| Part | Findings | record/doc fix | backlog | owner call |
|---|---|---|---|---|
| 1. Code against records | 3 | 3 | 0 | 0 |
| 2. Records against each other | 9 | 9 | 0 | 1 |
| 3. Code against itself | 6 | 0 | 4 | 3 |
| 4. Docs against code | 4 | 3 | 0 | 1 |

A finding with two fixes is counted under both (R3-B2, R3-C1).

The naming calls landed cleanly in code: no old word of calls 1 to 6 is left in code, comments, content or scripts. The drift is elsewhere:
- the calls themselves have no lasting record (R3-A1);
- two words the calls introduced collide with words already in use ("hold", R3-C1; "look", R3-C2);
- the records still say "identity" for the player's key (R3-B1, R3-B2).

## 1. Code against records

**R3-A1. The owner's naming calls have no lasting record.**
- Where: `.work/task/U-VRQ5WAI6APVLYGPS-naming-calls/STATE.md:9-15` (the calls, as criteria), `:26` (the lead's rule for the verbs: refuse, decline, deny, error, reject, fail), `:59-62` (Harvest).
- The Harvest carries one decision, the no-`bool` rule into D-4SQBHPR4NLSROU5T, and two backlog items. Nothing records which word names which thing, or the verb rule.
- The task's STATE is deleted at finalize (`PILLARS.md:48-50`: "what lasts is a decision or a learning"). No decision's `read_if` then leads an agent who names a type or writes a comment to the calls.
- This has already cost a round: `StartFailure::ConfigRefused` landed after the ruling and before anything recorded it (second review, N15).
- The record side is wrong: the code follows the calls, and no record carries them.
- Fix: **record/doc fix**. Add a decision to the task's Harvest and record it before the task closes: one word per thing, listing the calls and the verb rule, with `read_if` on naming a type, a content key, a C API result or a player-facing text. B-BCBM5NPZW5TPH7GH, B-UFHUBB5Q6G5HGA45 and B-J2UKKBPN2QHK5ZDR cite it.

**R3-A2. D-4SQBHPR4NLSROU5T says a flag is "checked in one place"; there are two.**
- Where: `.work/decisions/D-4SQBHPR4NLSROU5T-*.md:24`; `capi/src/ffi.rs:68` (`flag`, for an argument: `trust`, `chasing`, `jump`); `core/src/world/block.rs:76-98` (`MorkBlockTable::fault`, for `opaque` and `solid` in a table).
- The record is wrong. A flag in a struct cannot go through `flag`, and `fault` is the right place for the table's. The decision's refs name `ffi.rs#flag` only.
- The same sentence says the core hands over "views into the block the client lent". There are three blocks (D-VJ4AJBXXRDPTBKNA), and `PILLARS.md:63` says "blocks".
- Fix: **record/doc fix**. Write "by `flag` for an argument and by `MorkBlockTable::fault` for a table's", add the ref `core/src/world/block.rs#fault`, and write "blocks".

**R3-A3. The rule the CI timeouts were set by is recorded nowhere.**
- Where: `.work/learnings/L-KOS7KNWLXVIYVDF3-*.md:12-15`; `.github/workflows/ci.yml:28` and `:74`.
- The closed task's Evidence held the rule: at least 1.5 times the slowest run of any kind and twice the slowest warm run, rounded up, because a killed job saves no cache. That file is deleted.
- The learning says only "re-measure". The workflow's two comments each give one job's multiple ("1.5× the slowest run … cold" and "Twice the slowest run, a warm one"), which reads as two rules.
- The record side is wrong: the next agent to re-measure has the numbers and not the rule.
- Fix: **record/doc fix**. Put the rule and its reason in L-KOS7KNWLXVIYVDF3's "Why it matters", and in one comment above `jobs:` in `ci.yml`, so that each job's comment only says which bound binds.

### Checked and holding
- All refs of all 84 decisions and 56 learnings resolve, the renamed files included (`core/src/content/declines.rs`, `server/tests/scenarios/keys.rs`).
- D-MFPLED3C5NFV6EVX (new): `content/ui/types.luau:57` has `id: string?` on a button.
- D-4SQBHPR4NLSROU5T's no-`bool` rule: no `bool` in an `extern "C"` signature or a `repr(C)` type under `capi/src` (the core's `repr(C)` types were not read one by one; `scripts/header.sh` fails a header with one); the three incoming flag arguments all go through `flag`.
- D-SC4FSQVV67QKFLLA against the `pull_request` trigger (`ci.yml:7`) is B-F6YTIXB3WYRK4P3T, still open and still true.
- The avatar Harvest's pending amendments (D-BRIC4XEFD4VCJ7SO, D-X64KZJS6PXJEYSZI, D-L5Z3CAXLHO5IQNRE's refs) are stated as pending and wait on the owner or on code, correctly.

## 2. Records against each other

**R3-B1. B-YPEDUSCGI6GHPFOL still says "identity failures" and "key folder".**
- Where: `.work/backlog/B-YPEDUSCGI6GHPFOL-*.md:5` and `:8`.
- The record is wrong: call 2 keeps "identity" for content and builds only, and the folder is the player's folder. The records pass at b345a43 missed it.
- Fix: **record/doc fix**. "Test the player-key failures no test reaches"; "a player's folder that cannot keep the key private".

**R3-B2. "Identity" still names the player's key in a decision and in the milestone's own criterion.**
- Where: `.work/decisions/D-PGXHPDFUMPM7NPDX-*.md:18` (title: "Player identity is a client keypair"), `:24` ("the player's identity … in the player's data folder"); `.work/milestone/U-BGHIMD6A7ESFRYR4-shared-world/STATE.md:17` ("keyed by the player's identity"); `PLAN.md` slice 11a's name.
- Code has no "player identity" left. "Data folder" is now the server's word (`server/src/main.rs:8`); the client's is "the player's folder".
- The records are wrong by the call, but a decision's title and a milestone criterion are the owner's words.
- Fix: **record/doc fix** for D-PGXH's line 24 ("the player's key … in the player's folder"). **Owner call** (low) for the title and the criterion: reword to "the player's key", or leave "identity" as the concept and say so in R3-A1's decision.

**R3-B3. B-TGJ3WLXDKC3CF33B names fields that no longer exist.**
- Where: `.work/backlog/B-TGJ3WLXDKC3CF33B-*.md:8` (`world.view.horizontal_m`, `view_horizontal_m`).
- They are `world.view_distance.horizontal_m` (`core/src/content/client.rs:259`) and `view_distance_horizontal_m` (`core/src/content/server.rs:290`). The item's point, nested on the client and flat on the server, still holds.
- Fix: **record/doc fix**.

**R3-B4. B-QOFKQFYNQF2MXYAF cites B-4HIJHV7WGT2HHLLC, which ci-timeouts closed and deleted.**
- Where: `.work/backlog/B-QOFKQFYNQF2MXYAF-*.md:11` ("CI's timeouts are B-4HIJ…").
- Fix: **record/doc fix**. Drop the sentence; the timeouts are set.

**R3-B5. B-Z5FCBVQGAJHCDH3T's title still promises the linker warning that ci-timeouts fixed.**
- Where: the item's title ("…and a linker warning") against its own last note ("The linker warning is done").
- Fix: **record/doc fix**. Retitle to the test switches alone.

**R3-B6. Three backlog items give the sim's chunks three words.**
- Where: B-J2UKKBPN2QHK5ZDR's title ("the sim's reach") against its own Why ("the sim's hold"); B-UFHUBB5Q6G5HGA45's Notes ("resident stays the server sim's"); B-I7UWNYQ6KRCGTOBA (reach is the actor's arm, a box takes another word).
- The records disagree with each other, and each is partly right. See R3-C1 for the code side.
- Fix: **record/doc fix**. Make B-J2UK's title say what its body says, and cross-cite the three so one pass settles them. The word itself is R3-C1's call.

**R3-B7. The milestone's log is missing this round's closings.**
- Where: `.work/milestone/U-BGHIMD6A7ESFRYR4-shared-world/STATE.md:72-75`. The last entry is records-sweep-2.
- Missing: the naming-calls merge (3242ec0), review-doc-fixes closed (91112ee), ci-timeouts closed (4aaed36). All three are the milestone's children; the project's log has them.
- The record is wrong. The second review found the same lapse, and line 74 repaired it "not logged when they happened".
- Fix: **record/doc fix**. Add the three lines. The lapse recurs because closing a child does not prompt the parent's log; the lead could log the parent in the closing commit.

**R3-B8. Seven backlog items have "TODO" for their Why.**
- Where: B-JIGSNOXCL7GQDU6Q and B-WXOJH5O4LP5HKW5M (ci-timeouts' harvest), B-ZOND2E2NNMDZ3CSW and B-TMKXP2T44GQ4IJ27 (the avatar design pass), B-JJEYQYX6YGNPH5B3, B-MMTFZ3LIG2S426CI, B-XCZPWK7FPDMTRAYQ.
- All seven were recorded since the second review, which flagged two older ones the same way. Each one's Notes holds the reason, so the Why is a sentence away.
- Fix: **record/doc fix**. Move each reason from Notes to Why.

**R3-B9. The avatar slice's docs on main say task 1 has not started, and that tasks are steps on the slice's branch.**
- Where: `.work/slice/U-LZQRHTQUBT7L3MAF-avatar/PLAN.md:3` ("steps of slice/avatar on its branch") and `:7` ("starts once the owner answers doll-clips"); `STATE.md:42` (Next: "a coder may start them now"); `DESIGN.md` section 7's first line.
- task/doll-load is a unit of its own (U-M3P4GC6S3AP4HBLA), in execute on its own branch; the project log says it started.
- `PLAN.md:7` also contradicts `PLAN.md:31` ("steps 1 to 6 do not wait on it").
- The docs are wrong. A unit with an open child keeps no Next of its own (the template's own comment).
- Fix: **record/doc fix**. `PLAN.md:3` and DESIGN section 7: each task is a child unit on its own branch. `PLAN.md:7`: started, with step 7 waiting on doll-clips. Clear the slice's Next down to the hold.

### Checked
- Dead ids: the only citation of a deleted record that is not a "was B-…" or "merged from" history note is R3-B4's.
- No decision added or edited since 50f3a70 contradicts another. The no-`bool` amendment is in D-4SQB alone, and PILLARS agrees with it.
- suite-stamp and naming-calls each state what holds them in execute.

## 3. Code against itself

### Glossary delta

| Term | Means | Collides with |
|---|---|---|
| declined | a join the server or the client turns down (`Decline`, `MorkDecline`, `declines.json`, stage "declined") | none; consistent end to end |
| an error | a C API call that did not succeed (`CallError`; "the core gave an error for …" in every C module) | none |
| the player's folder | the key and known servers (`player_dir`, `--player`) | none in code; records lag (R3-B1, R3-B2) |
| viewpoint | a named camera stop (`MorkViewpoint`, `--viewpoint-shots`) | none |
| view distance | the box of chunks a client sees (`MorkViewDistance`, `view_distance_*`) | reads as a volume (R3-C3) |
| held volume | what the client holds of the world | "held" is also a stalled step (B-UFHUBB5Q6G5HGA45) |
| the sim's hold | the chunks the sim holds around a player (`residency.rs:4`) | "a hold" is a player's stalled step (R3-C1) |
| process, session, content block | the three lent blocks | none |
| look | not yet renamed | four meanings already (R3-C2) |

### Findings

**R3-C1. "Hold" names two things on the server, one of them introduced by the naming calls.**
- The sim's hold: the chunks the sim holds around a player (`server/src/residency.rs:1-4`, written by the calls' review fixes).
- A hold: a player whose step waits for its chunks (`server/src/pilot.rs:91`, `:265`, `:322`; `server/src/sim.rs:1075`, `:1433`; `steps_held`; D-WOOMKLKSYA4SIZUH; L-A7M3MVIYH64DNZCV).
- The same box is also the sim's reach (`sim_reach_chunks`, `core/src/content/server.rs:162`; the message at `:306`; D-4CXQJOFPTWSCCYRH's `read_if`) and the residency (the module's name; B-UFHU's "resident stays the server sim's").
- Which side is wrong: the new noun. "Hold" already meant the stall where it was introduced, and B-UFHU had proposed "resident" for the sim's chunks and "stalled" for the stall before the calls were applied.
- Fix: **owner call** on the one word for the sim's chunks (hold, residency or reach), since "the sim's hold" is now a called word. Then **backlog**, in B-UFHUBB5Q6G5HGA45's pass with B-I7UWNYQ6KRCGTOBA.

**R3-C2. The held rename of `view.json` to "the look" would be the fifth meaning of "look".**
- A build's aim direction: `build::Look` (`core/src/build.rs:25`), `MorkAim::look` and `MorkBuild::look` in the header (`capi/src/state.rs:376`, `:406`), D-WCYUPM2IJV7XZDQD.
- The UI's styling: `MorkUiLook`, `ui.json`'s `look` (`capi/src/settings.rs:358-365`; "the look's" in `client/src/ui_draw_list.h:37`).
- A rig's look-at: `rig::Look` (`core/src/actors/rig.rs:63`).
- A unit of pump work: `view_distance_looks`, `held_looks`, `mesh_looks` (`core/src/content/client.rs:204-210`), beside `look_from`.
- The second review's N14 named only the last. The first three are new to the question.
- Neither side is wrong yet. `MorkUiLook` is the same sense as the proposed one (how something looks) and argues for it; `MorkAim::look` in the same header argues against.
- Fix: **owner call**, as input to the held look-word call: if `view.json` becomes the look, the aim direction or the pump's unit should give the word up in the same commit.

**R3-C3. "View distance" is used as a volume.**
- Where: `core/src/replica.rs:429-431` ("The view distance: … a box"), `:457-472` (its chunks, its centre, its ring), `:2167` ("a view distance from (5, 0, -5)"), `:2515` ("view distances of one chunk, away from the one held"); `core/src/content/reach.rs:12-14` ("a face of the view distance"); `core/src/content/client.rs:53`. `MorkViewDistance` also carries the levels of detail (`coarse_beyond`).
- The code follows the call exactly (call 3: "the chunk volume is the view distance"). Two volumes now sit side by side, the held volume and the view distance, and only one is called a volume.
- Nothing is wrong by the records. It is a settled call that reads oddly where a distance has faces and a centre.
- Fix: **owner call** (low), to be answered with R3-C1 or left: keep, or let the distance be the numbers and the box they span take a volume's name.

**R3-C4. The verb rule's "full and rejects" has not reached six places.**
- Where: `core/src/session.rs:759` ("whose job the queue refused"); `core/src/shared.rs:135` (a full ring "refused to the caller"); `core/src/actors/table.rs:86` ("Why the table refused a call"); `core/src/world/table.rs:143` (`holds_its_capacity_and_refuses_one_more_but_still_updates`); `core/src/world/store.rs:40` (a full store: "the edit is refused"); `server/src/actors.rs:157` (`a_table_fills_refuses_and_reuses_what_was_let_go`).
- The rule (naming-calls STATE `:26`): a table that fills is full and rejects; "refuse" stays for malformed input, a want's answer and trust.
- The code is wrong by the rule, in comments and test names only. `core/src/content/server.rs:175` already says "full and rejects".
- Fix: **backlog**, small: fold into B-BCBM5NPZW5TPH7GH's rename pass.

**R3-C5. A type named by a preposition: `Within`.**
- Where: `core/src/replica.rs:460` (`struct Within`, "the chunks within the view distance": a centre, two reaches and a walk's cursor), from the calls' review fix that renamed `ViewDistanceFrom`.
- Every other type in the replica is a noun. A reader of `within.chunks` or `Option<Within>` cannot tell what it is without the doc.
- The code is wrong, mildly.
- Fix: **backlog**, small: with B-BCBM5NPZW5TPH7GH, and after R3-C3, which may give the box its noun.

**R3-C6. The world's render size is typed as a window.**
- Where: `core/src/content/view.rs:34` (`pub render: WindowContent`), bounded by `MAX_WINDOW_EDGE` (`:135-136`).
- The type is the client window's (`core/src/content/client.rs:35`); the render target is not a window. Call 5 took "window" away from everything but the client's window.
- The code is wrong: a width-and-height pair was reused under the first user's name.
- Fix: **backlog**, small: a neutral name for the pair, in the commit that renames `view.json`'s types.

### Checked and consistent
- No leftover of: `JoinRefusal`, `MorkRefusal`, `refusals.json`, `UI_STAGE_REFUSED`, `ConfigRefused`, `core_refused`, `core_erred`; `identity_dir`, `--identity`, `NoIdentity`; `MorkViewShape`, `MAX_VIEW_METRES`, `MORK_MAX_VIEWS`, `--view-shots`, `view_horizontal_m`; "core block", "the client's block" for the process block; the replica's "window".
- The remaining "identity" is content's or the build's. The remaining "window" is the client's window, the lead and stream windows, a block role and the UI node.
- The decline path uses one word from the wire to the Luau type; the start failures mirror it.
- "The GPU refuses" is kept deliberately (naming-calls Evidence, call 1).
- `server/tests/interest.rs` testing the view distance, `chunks_resident` printed as "held" (`client/src/window_main.c:174`), and `WORLD_HEIGHT_METRES` bounding horizontal distances are B-UFHUBB5Q6G5HGA45 and B-AIOMJ7QD6BYJOW3U, already recorded.

## 4. Docs against code

**R3-D1. Three docs name CI jobs the workflow does not have.**
- Where: `.work/slice/U-LZQRHTQUBT7L3MAF-avatar/PLAN.md:34` ("check, linux, windows"); `.work/task/U-VRQ5WAI6APVLYGPS-naming-calls/STATE.md:48` and `:50` ("green (check, test, windows)"); `CLAUDE.local.md:17` ("its check, test and windows jobs are the suite").
- `.github/workflows/ci.yml:26` and `:71` have two jobs, `linux` and `windows`. Check and Test are steps of `linux`.
- The docs are wrong. The second review noted the `CLAUDE.local.md` line in passing; it is still there and has since been copied into two unit docs.
- Fix: **record/doc fix** for the two unit docs ("linux and windows"). `CLAUDE.local.md` is the owner's file: the lead proposes the edit.

**R3-D2. `scripts/content.sh`'s header is further from the truth after ci-timeouts.**
- Where: `scripts/content.sh:3-4` ("the suite, the build and the bundle run this first"); `.github/workflows/ci.yml:51` (the new "Key the actor fixtures" step runs it itself); `scripts/fixtures.sh:5-6` ("it needs the content compiled").
- B-UZSGESRG7BYYRW2B records that the build does not run it. It now has a fourth caller, CI's key step, because `fixtures.sh --key` reads compiled content and compiles none.
- The code is the wrong side, as B-UZSG says. This adds a caller to that item; it is not a new one.
- Fix: **record/doc fix**. A note on B-UZSGESRG7BYYRW2B: when one place compiles content, `ci.yml`'s key step drops its own call.

**R3-D3. The avatar STATE's Evidence gives datagram figures the design has since replaced.**
- Where: `.work/slice/U-LZQRHTQUBT7L3MAF-avatar/STATE.md:47` ("wire 962 B ceiling and 31 -> 28 actors").
- `DESIGN.md` section 2 and the code have 1150 B and 37 to 33 (`core/src/protocol.rs:101-105`, task 0 merged). The same line also calls D-L5Z3CAXLHO5IQNRE's Why false; the decision was amended.
- The doc is stale: it is a review's log line that reads as present fact.
- Fix: **record/doc fix**. Mark the two clauses as superseded by task 0 and by the amendment, or cut them.

**R3-D4. PILLARS says the suite "is judged on rob1 at each overarching review"; in three reviews it never has been.**
- Where: `PILLARS.md:101-103`; `mise.toml` (the comment on `TEST_BUDGET_SECONDS`); D-4DCUEZRCVRYPM5K4.
- This review's run, under the exclusive lock, exited as failed, not void: two wall-time tests broke under another project's load before the stamp could judge it (B-LCRKFUSRH743OFQ5's note of 2026-12-08). suite-stamp is still held for its first judged run.
- The practice is the wrong side: the rule is sound and the tooling exists, but a test bound that measures the scheduler ends the run before the judgement. suite-stamp's unpromoted Harvest line says the same ("a measured run whose tests fail stops before its judgement").
- Fix: **owner call**. It is already on the sheet as tick-clock and quiet-rob1; the new fact is that the rule has now missed three reviews. Until it is answered, PILLARS states as practice what has not happened once. Promote suite-stamp's Harvest line to backlog now; it does not wait on the call.

### Checked and holding
- PILLARS and AGENTS use the new words: "an error", "a flag crosses as a byte", "the blocks the client lent it".
- The second review's plain doc fixes that I sampled are in: `mise.toml` on the hook, `pin.rs`'s header, `prerequisites.tsv`'s Xvfb reason, the ring-corrected counts in `core/src/content`, the single-player comment in `content/mod.rs`.
- The avatar DESIGN.md cues code by path and symbol, and every symbol it names is on main: `KindFiles::in_pack` and `flat`, `kind_files`, `AssetContent::check_models`, `KindModel`, `MAX_BONES` (64), `Kind::figure`, `table::Locomotion`, `compose::ActorInput`, `layers::apply_head_yaw`, `pose::sample_clip`, `Actor::advance`'s `idle_time`, `Remotes::advance`, `camera_on_player`, `place_camera`, `FOV_Y_DEGREES`, `NEAR_METRES`, `content::Local`, `EditEvent`, the `BREAK` and `PLACE` tags.
- Its numbers match: `ACTOR_BYTES` 30, the assert of 31, `near_m` 0.1 and 70 degrees in `content/local/view.libsonnet`, eye height 1.6 and height 1.8 in `mork.body.libsonnet`.
- Its words follow the calls: "a denied build", "viewpoints", "view distance", "the content block".
- The second review's items on it (the tagged model form, `body.rs`, the answered questions, the stale line numbers) are folded in.

## Carried from the second review, changed but not re-reported
- `AGENTS.md:23` "prune merged branches": 14 of origin's 16 branches other than main are merged into main (11 at the last review), with 14 locked agent worktrees and 16 `worktree-agent-*` branches locally.
- The milestone PLAN.md still has no avatar slice, and the slice is now in execute with a task running.

## Calls for the owner

1. **The word for the sim's chunks** (R3-C1): "the sim's hold" collides with "a hold", the stalled step. Choose hold, residency or reach for the chunks, and the stall takes B-UFHU's "stalled" either way.
2. **The look** (R3-C2): the held rename meets `MorkAim::look` (an aim direction), `MorkUiLook` (styling), `rig::Look` and the pump's `*_looks`. If `view.json` becomes the look, say which of the others gives the word up.
3. **View distance as a volume** (R3-C3, low): keep, or give the box a volume's name beside the held volume.
4. **"Player identity" in D-PGXH's title and the milestone's criterion 9** (R3-B2, low): reword to "the player's key", or keep "identity" for the concept.
5. **The rob1 judgement at each overarching review** (R3-D4): three reviews without one. Already asked as tick-clock and quiet-rob1; this adds urgency, not a new question.
