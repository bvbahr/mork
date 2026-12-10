# Overarching review 33 (2026-12-10), range 28378639..f4058807

Scope: fix/review-32, task/deploy-bundle-identity, task/mouse-look and the records around them. Read-only: nothing built, run or measured. All six cornerstones and PILLARS.md were read.

**Findings: 0 Must, 4 Should, 8 Nit.**

## Findings

### 1. Should — The eye's own facing is a design call with no record
- **Check:** 1, against cornerstone D-B55FU43Y54ZJ5EEM ("render what the server replicates").
- **Evidence:** `client/src/window_main.c:323`, `:355`; `client/src/dig.c:33`; `client/src/walk.c:106-109`; `client/src/walk.h:37-42`; mouse-look `STATE.md:28` and its Harvest.
- **Wrong side:** the record, which is missing. The eye, the own body and the aim now use the walk's local yaw, seeded once from the server at the join. This is the first own-player state shown ahead of the server's echo.
- The server stays the authority (it sets facing from the input; others see its value), so the cornerstone holds in substance.
- The hazard is written only in a code comment: a server that sets facing itself (teleport, respawn) is turned back by the next input unless the walk re-seeds. B-W4TQ5CVEYA62KRNH (respawn) and B-WCS5BNFSZN6HY5B6 (prediction) do not mention it.
- mouse-look's Harvest has no decision line for it.
- **Disposition:** fix directly. Add a Harvest decision line on mouse-look, to record at its close, and a one-line note on B-W4TQ5CVEYA62KRNH. Mention it on the owner's play sheet, since it touches a cornerstone's wording.

### 2. Should — Nothing tests the facing seeded at the join
- **Check:** 3, a test gap; PILLARS "where two files must agree, a test says so".
- **Evidence:** `client/src/walk.c:106-109`; mouse-look `STATE.md:47` (V1: "untested … the owner's rejoin is the check"); `client/src/mouse_test.c` covers only `mouse_turn`.
- **Wrong side:** neither; a gap. If the seed is dropped, every rejoin's first input snaps the kept facing to 0, and every check still passes.
- `walk_step` needs a core, so `unit-test` cannot reach it today.
- **Disposition:** backlog item, "A check holds that the walk takes the server's facing at the join (headless client reports its facing, or spend/seed split from the send)".

### 3. Should — task/mouse-look sits under a slice that scopes mouse look out
- **Check:** 2.
- **Evidence:** mouse-look `STATE.md:3` (`parent: U-LZQRHTQUBT7L3MAF`); avatar `STATE.md` Scope ("Out: dressing (a later slice), mouse look, third-person view").
- **Wrong side:** mouse-look's parent. The task came from the backlog on the owner's demo feedback, not from avatar's plan. Avatar's finalize would then review a child's perf line for work it excluded.
- **Disposition:** fix directly. Reparent to the milestone, U-BGHIMD6A7ESFRYR4.

### 4. Should — review-fix-32's decision faults were sent to a branch and are still on main
- **Check:** 1 and 4, against AGENTS.md "Where unit records are edited" (decisions are edited on main by the lead).
- **Evidence:** project `STATE.md:326` ("record faults go to slice/test-shape"); `review-fix-32.md` section 2; D-NQZOY45L24TQMRQ7:31 and D-CBCY4M2MH23FPM7A:32 ("from slice/test-shape's step 4b"); D-XZPKTZAKR3B25SHE Context (the "names that step" sentence); test-shape `PLAN.md` step 7.
- **Wrong side:** the route, and so the records. Three faults stand on main:
  - The network live bytes are cited to step 4b, but they become a `world` figure at step 5 and are compared at step 6.
  - D-XZPK promises that every sentence an open step makes true names its step, while its own Decision bullets do not.
  - Nothing in PLAN step 7 removes the "slice/test-shape's step N" cues at close.
- **Disposition:** fix directly on main, by the lead:
  - D-CBCY and D-NQZO: "asserted until step 4b, a printed figure from then, a `world` figure from step 5, compared from step 6".
  - D-XZPK Context: "the Decision describes the state after step 6; cues name the step where given".
  - The PLAN step 7 item goes to the branch.

### 5. Nit — The merge count is still not logged per merge
- **Check:** 4, AGENTS.md cadence.
- **Evidence:** project `STATE.md:326-329`; review 32's finding 8 and its disposition.
- **Wrong side:** the log. deploy-bundle-identity's and mouse-look's merge lines carry no "merge n of 3 since the review at <commit>". fix/review-32 was counted as 1 of 3, though review 32's disposition started the count after it and review 29's fix was "not counted as a merge".
- **Disposition:** fix directly. Add the counts, and add one clause to AGENTS.md's cadence saying whether a review-fix merge counts.

### 6. Nit — Unit records cite host paths and a scratchpad
- **Check:** 4, AGENTS.md Drive (host paths live in `CLAUDE.local.md`; a review's stdout is saved as the findings).
- **Evidence:** mouse-look `STATE.md:42` and night-tune `STATE.md:29` (`/opt/coding/share/mork/drive-calls/…`); mouse-look `STATE.md:47` ("findings in the lead's scratchpad, review-ml/findings.md").
- **Wrong side:** the records. Other units write "drive-calls/<sheet> (dert shelf)" and keep `review-*.md` beside the unit. The scratchpad copy will not outlive the session, and the evidence rests on it.
- **Disposition:** fix directly. Use shelf-relative sheet names, and save the two pi outputs beside the unit as `review.md` and `review-verify.md`.

### 7. Nit — D-4DCU calls the reference machine the build host
- **Check:** 2; PILLARS "One reference machine".
- **Evidence:** D-4DCUEZRCVRYPM5K4:29 ("iterating on rob1, the build host"), edited in this range; D-RU5OXNOXJ2EKDEIZ:25-26 ("rob1 builds nothing … this decision alone name[s] it"); D-CBCY4M2MH23FPM7A names it about a dozen times.
- **Wrong side:** the records. D-4DCU's Context is false since the host move. The name appears across many decisions and learnings, against the rule; reviews 10g and 10h noted this in passing and no item tracks it.
- **Disposition:** fix directly for D-4DCU:29 ("on the build host"). One backlog item for the rest, "Records name the reference machine: sweep them or narrow the rule to present-tense claims". The second half is an owner call if the rule is to be relaxed.

### 8. Nit — "look intent" in the backlog is `Turn` in the code
- **Check:** 3, one word per thing.
- **Evidence:** B-VQSGKBTRW4UB5PSD:13 ("a look intent the active scheme consumes"); `client/src/turn.h` ("a turn the player asks for"); mouse-look `STATE.md` Scope.
- **Wrong side:** the backlog note, written before the seam commit.
- **Disposition:** fix directly: "into a turn asked for (`client/src/turn.h#Turn`) that the scheme in use spends".

### 9. Nit — `turns` names both a change and the facing
- **Check:** 3.
- **Evidence:** `client/src/turn.h` (`Turn.turns`, a change); `client/src/walk.h:36` (`Walk.turns`, the facing); `walk_yaw_radians`; `camera_facing(float yaw, …)`; `core/src/actors/table.rs:65` ("heading").
- **Wrong side:** the code's names. `spend_turn` reads `walk->turns += turn.turns`. Facing, yaw and heading are three words for one angle across four files.
- **Disposition:** a note on B-BCBM7NPZW5TPH7GH if its scope fits, else a backlog item "One name for the facing and one for a change of it in the client". I did not open B-BCBM.

### 10. Nit — Two of hand's Harvest lines left no record
- **Check:** 2.
- **Evidence:** hand's deleted `STATE.md` Harvest; `.work/learnings` and `.work/backlog` hold no match for "AlreadyLive", "nextest" or "manual".
- **Wrong side:** possibly neither, since finalize may drop a line. The two are:
  - the learning that plain `cargo test` cascades into `AlreadyLive` in the capi and server binaries, so they run through nextest;
  - the backlog item that the client manual should name the kit slot keys.
- The learning describes a trap an agent will hit again.
- **Disposition:** the lead confirms the drop against the closing commit; if it was not deliberate, record the learning.

### 11. Nit — bundle.sh cites the wrong decision for the ship-by-rule
- **Check:** 1, a ref.
- **Evidence:** `scripts/bundle.sh:12-13` ("not a list kept per run (D-ZPKOLVF6FK4D3ZIK)"); D-PWALBU6IOERJVPIA's first Decision bullet has the same words.
- **Wrong side:** the comment, probably. D-ZPKO was read only by its title and one line.
- **Disposition:** fix directly: cite D-PWALBU6IOERJVPIA.

### 12. Nit — New and touched backlog items are unfinished
- See the list below.
- **Disposition:** fix directly.

## Backlog: stale, done or duplicated
- **B-C6LMKZAYII7TLV4Q, B-GNGCRCL62SKUF27Q:** Notes are "TODO".
- **B-7YKVF46JR7RUJEPJ:14:** still cites the deleted B-NQ3YZEI32CKFWL4S. review-fix-32 raised it; the "wording nits fixed on main" did not include it. Cite D-KYR4DJWGXA6T6D4N or drop the id.
- **B-VXMLRC5DXCKQLQL7:** the title still leads with solidity, which its own note says is done. It now holds five things: walking keys, the spawn, key names, the clash check and the free-pointer key. Retitle it, and consider splitting the spawn out.
- **B-AHDLGENGYCIIONZC:** its last note says it is "absorbed by harness step 2 (B-TFJJWMMNKLCORSTS)". Either merge it there or drop the note. The file slug still says "loaded host", which is done.
- **Gone cleanly:** B-LUQI7LBVWEMFIXB5 and B-H7KKFYFX45U4RXGY are cited only as origin and in old reports.

## Still open from review 32 (not new)
- **Finding 4:** perf-hud `DESIGN.md:105-106` on main still says every key is in the C table; the revision is on its branch. `FREE_POINTER_KEY` is now a third way to bind a key in C, beside `KEYS` and content, and is tracked on B-VXML.
- **Finding 6:** the `remote_easing` rename is a Harvest line on step-ease, as dispositioned.

## Holding
- **Cornerstones:**
  - Static allocation: the mouse adds a value in `app` and allocates nothing.
  - Determinism: no sim or worldgen change.
  - Server authority: see finding 1.
  - The client still parses no content: `controls.mouse` is bounded in the core and crosses as `MorkMouseSettings`, its flag a byte.
- **C API:** `heading_radians` is gone from `MorkPlayer` and nothing in C, docs or open designs reads it.
- **New decisions:** D-TKTNTXRXZDPJEZTA's and D-UHPSJ722ZYLIDYK3's refs resolve (`carry_inputs`, `Kits`, `key_code`, `kit_key_slot`, `walk_step`) and match the code.
- **Review 32's fixes landed as dispositioned:** `hand_event` reads no content; D-DM4O and night's docs cite D-U7L7; `wall.rs` and `nextest.toml` are reworded; B-NN2I is filed; README names both key homes.
- **Bundle identity:** D-PWALBU6IOERJVPIA, `env.sh`'s `build_lock` comment, `build.sh`, `bundle.sh`, `deploy.sh` and `bundle-archive.sh` say one thing. `measure-test.sh` covers the wait, the same-code accept and the other-code refusal. No other caller uses `bundle.sh` or `--bundle` the old way.
- **Review route:** this range's reviews ran through pi, as AGENTS.md says.

## Not checked
- The C and shell changes compiling; sokol's pointer-lock behaviour on any platform.
- `core/src/movement.rs` and the server's facing path beyond `characters.rs:47-52` and `pilot.rs:148`.
- `tools/harness` (`stamp built`, the identity's fields).
- The generated header, `ci.yml`, `mise.toml`, `scripts/wall-check.sh`.
- Decisions other than the cornerstones and those in the diff; learnings other than by grep; backlog items other than those named.
- The branch-side copies of perf-hud, test-shape and night-tune.
- Closing commits' messages (the perf summaries of hand and deploy-bundle-identity).
- The client manual on the dert shelf.
- The suite's time on the build host.
- `dev-proc check`'s format rules.
