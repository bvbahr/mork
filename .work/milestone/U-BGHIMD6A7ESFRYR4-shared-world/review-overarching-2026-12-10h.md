# Overarching review 30 (2026-12-10), range 13ab857c..0dedbe83

Run by a fresh reviewer agent on main at 0dedbe83, read-only: nothing was built or run. The range holds four merges:
- task/glow-draw (082de421, with the lead's hand merge of main into it, c808c761);
- review 29's fixes (fix/review-29, 1e68ddb6, not counted as a merge);
- task/prune-keyless (8d107564);
- task/fixtures-pin-key (c4c57fa5).

It also holds the record and drive-log commits.

## Dispositions
Findings 1–6 and 10–14 were fixed on fix/review-30, merged 6e748dfc, CI 48546370913 green (milestone Evidence).
1. Night DESIGN's C API matches what glow-draw shipped, cued by symbol (e8cfe8e8); where the corner becomes camera-relative was glow-shade's to settle, which it did in C.
2. Night DESIGN cues D-SQ2DTK2XMIEMFHXM for an unknown kind, unlit (e8cfe8e8); the owner since answered unknown-kind-light = unlit (night Log).
3. The no-heap claim was reworded to rest on glow-shade's allocation test (3521e02e); that test is on main since glow-shade merged (aa98af73), and its timing dependency is review 31's finding 4 (B-DFD5E7ISSGPXTMQH).
4. The figure-light assertion can fail, a lamp beside the carrier (3521e02e).
5, 14. D-KMHXC6H3SEWTS7QP retitled and its Decision counts the build's paths and their ancestors (1d9eba16).
6. Prune-keyless's and fixtures-pin-key's no-perf-surface lines in the project Evidence (8712a2e1).
7. The lead reviewed glow-draw, prune-keyless and fixtures-pin-key itself, as small diffs, since pi times out on this host (the drive's fallback); from now each such merge's Evidence names that review.
8. Review 29's Dispositions filled in; the judged suite run still waits on the owner's powersave step (task/suite-stamp's Next).
9. CI on main: the runs on 7622c6e0 aborted on the join among seven's 25 s guard (B-LCRKFUSRH743OFQ5, the owner's world-bounds call); main was then green at 0dedbe83 (CI 48542600823, project Log).
10. Machines named by role in limits' Next and D-KMHX (2f182d8e, 1d9eba16).
11. The fixture key stays the whole pin file on purpose: any edit to it, a comment included, remakes the set, which fixtures.sh and the project's line now say (8712a2e1).
12. Measure-test's stray-target check fails on the build host too, by a marker (4a0103c9).
13. A carried light is published in its job's colour (ca3104d6); a colour-only change still costs a whole light job, kept as a rare event (night Log).

## Findings

**The hand-resolved merge is correct.**
- c808c761 had two conflicts, both import lists.
  - `capi/tests/c_api.rs`: the import list keeps main's `mork_core_decline_join` and `mork_core_join`, and the branch's `mork_core_light_slots` and `mork_core_light_slots_taken`.
  - `server/tests/support/mod.rs`: the file keeps main's `Arc`, `ContentFailure`, `MorkDecline` and `answered`, and the branch's `MorkLightSlot(s)`, `MORK_CARRIED_LIGHT_BYTES` and `carried_bytes`.
- Nothing on either side was dropped. 082de421 then merged cleanly.

**The new C API is sound.**
- **Writes on success only.** `mork_core_light_slots` refuses a null `out` before `enter`, and writes through `deliver` only on success. `mork_core_light_slots_taken` refuses a `through` past `changes` and takes nothing.
- **A slot's bytes are never written while the client can read them.** A job writes the buffer that is not published (`1 - carried.buffer`). A slot has at most one job (`slot.job.is_none()`). A withdrawn slot keeps its orphan job, so the next tenant's first job waits for it. So the bytes a slot publishes stay unwritten until a later pump publishes the other buffer.
- **The frame's count closes.** `light_actor(None)` still decrements `expecting`. A frame holds at most `MAX_ACTORS` actors (`protocol.rs:674/776`), which equals `LIGHT_SLOTS`, so `waiting` cannot overflow its `expect`.
- **No panic on the content.** The `expect`s in `CoreApi::light_actor` (`state.rs:1471-1472`) hold, because `release_content` refuses while a replica exists (`state.rs:913`).
- **No heap per frame by construction.** The per-frame path is `LitActor::of`, the `WieldedLights` lookup, `Remotes::light` and `MorkLightSlots::of`. All of it is stack values and fixed arrays; nothing allocates. The gap is the evidence, finding 3.
- **The header constants are pinned.** A const assert holds each to the core's value. `light-job` is in the harness's `TIMINGS`, held by `the_timings_known_are_the_ones_the_core_names`.

**No test was weakened.**
- prune-builds-test.sh's line count changed from `unknown_count + 4` to `dead_count + unknown_count + 2`. With the old two dead folders that is the same number, and the test adds four keyless cases.
- The `items` test adds the frozen table's check for every byte.
- The replica tests only gain the incarnation argument.

**Review 29's fixes hold:**
- `doll_files` refuses a part model or motions id listed twice, with a test, and reference.mjs refuses them too;
- D-SW75 and D-K5AJ match `MORK_HARNESS`;
- the cargo path is tested again (`measure-test.sh:580-590`);
- `remove_on_exit` replaces the work folder's own trap;
- the full server has a 180 s guard;
- the named machine leftovers are fixed in night, limits and B-HLJIO.

The leftovers are in B-HNIR3OZ6MEFIRBP4.

**No parent Evidence line is missing:**
- night `STATE.md:43` has glow-draw's line;
- project `STATE.md:47-48` has prune-keyless's and fixtures-pin-key's lines;
- the milestone STATE has review 29's fixes;
- the drive log counts merges 1, 2 and 3 of 3 since review 29.

Fourteen findings follow: no Must, nine Should and five Nit.

### 1. Should: night DESIGN's C API contract no longer describes the API glow-draw shipped
- **Kind:** docs vs code (open unit's DESIGN)
- **Sides:**
  - `.work/slice/U-UPRHFJO5K7EPJW3G-night/DESIGN.md:299-300` and `:437-446` describe the call this way:
    - `MorkResult_NotConnected` when no session is held;
    - `uint32_t through` / `changed_through`;
    - a `count` field;
    - per slot, a `shape` and the corner "relative to the camera's chunk (as the terrain's pages are camera-relative, D-ZS43UVPNS5JBWJAV)".
  - The code differs on each point:
    - `capi/src/state.rs#light_slots` returns `MorkResult_BadState`;
    - `ffi.rs#mork_core_light_slots_taken` takes a `u64`;
    - `MorkLightSlots` (`capi/src/lights.rs:63-77`) has no `count`, only the `live` mask;
    - `MorkLightSlot::corner` is the world voxel, not camera-relative;
    - there is no shape.
  - DESIGN `:572` also says the C API test "drives a session with a carried light". `the_light_slots_are_read_and_taken_through_the_c_api_within_their_bounds` drives none; the night server test does.
- **Drift:** task/glow-shade is building the GPU mirror from this DESIGN. A coder who follows it either:
  - subtracts a camera chunk the core never added; or
  - stores the absolute corner in a GPU field sized and spaced for camera-relative values. That loses precision far from the origin, which is the reason D-ZS43 keeps terrain camera-relative.
- **Wrong side:** the DESIGN for the result code, the sequence width, `count` and `live` (the code's choices are coherent with `terrain_taken`). The camera-relative corner is a design point. Either the DESIGN drops it, saying the shader makes the corner relative, or the API does it. That is the lead's or the owner's call, because D-ZS43 is structural.
- **Fix:** rewrite DESIGN's C API bullet to cue `capi/src/lights.rs#MorkLightSlots` and `ffi.rs#mork_core_light_slots(_taken)` by symbol, not by restating fields. Settle the corner's frame before glow-shade's shader lands, and say so in D-ZS43's Consequences if it is absolute.

### 2. Should: night DESIGN says a light of an actor of an unknown kind still lights the ground; D-SQ2DTK2XMIEMFHXM and the code say it is unlit
- **Kind:** records vs records, code
- **Sides:**
  - DESIGN `:258-262`: every actor told of whose item has a light "gets its grid, whether or not the client draws its model (an actor of a kind the client lacks, or past `remote_actors`, is undrawn …, and its light still lights the ground)".
  - D-SQ2DTK2XMIEMFHXM: "An actor whose kind the client lacks shows no glow until the content is there".
  - `capi/src/state.rs:1473-1475`: `content.habitus.of(wire.kind)` is `None`, so `light_actor(None)` is called and the slot is withdrawn.
- **Drift:** the decision silently supersedes an owner-reviewed design sentence. A reader of the DESIGN expects a carrier of an unknown kind to light the ground. glow-shade's shots or never-darker test could then be written against the wrong expectation.
- **Wrong side:** the DESIGN, if the decision stands. The DESIGN was the owner's design, so this is a change the owner should see. Lighting such an actor from a default body is the other option, and the decision's Why rejects only the skip, not that.
- **Fix:** replace the DESIGN's parenthesis with a cue to D-SQ2DTK2XMIEMFHXM, keeping "past `remote_actors`", which still holds. Put the change on the owner's next sheet as a one-line note.

### 3. Should: glow-draw's "no heap in the per-frame feed" criterion closed with no evidence of it
- **Kind:** records vs evidence
- **Sides:**
  - glow-draw's criterion 2 (STATE at 4f9db10d^): "no heap in the per-frame feed".
  - The night Evidence line (`night STATE.md:43`) says "no heap a frame".
  - glow-draw's Evidence cites no allocation test.
  - The test that exists, `core/src/replica.rs#the_light_slots_allocate_nothing_across_steady_pumps_a_load_and_a_release`, is task/glow's. It drives the replica directly, not the C API.
  - `server/tests/allocation.rs#the_clients_pumps_allocate_nothing_while_its_chunks_are_meshed` runs `CoreApi::pump`, so it exercises `light_actor`. It does so only for the player's own actor without a light, and never calls `pump_actors` (`Remotes::light`) or `light_slots`.
- **Failure:** a later change that, say, collects `light_slots()` into a `Vec` in `MorkLightSlots::of`, or boxes the closure in `Actors::light`, passes every test. The night record still says no heap.
- **Wrong side:** the evidence. The code allocates nothing today, by reading.
- **Fix:** extend `the_clients_pumps_allocate_nothing_while_its_chunks_are_meshed`, or glow-shade's criterion 3 test, to run under `test-nightfall` with a glowstick. Each counted pump should also call `pump_actors` and `light_slots`/`light_slots_taken`. Until then, change the night line to "no heap a frame by reading; the test is glow-shade's criterion 3".

### 4. Should: the night test's figure-light assertion cannot fail
- **Kind:** test strength
- **Sides:**
  - `server/tests/night.rs:222` asserts `lit.iter().all(|light| light.sky <= 15 && light.block <= 15)`.
  - `Table::set_light` (`core/src/actors/table.rs:525-531`) refuses anything above 15, and the slotless default is `{15, 0}`.
  - The carrier stands under open sky, where the slot's light is also `{15, 0}`.
  - glow-draw's criterion 1 asks for "each actor row's actor light, read back by a C API test with their bounds".
- **Failure:** `Remotes::light`, or `CoreApi::pump_actors`'s lookup, regresses to always giving `MorkActorLight::slotless()`. For example, `actor_light` could be matched on a wrong incarnation, or `light` not called before `pump`. Every test still passes, and actors in caves are drawn fully sky-lit.
- **Wrong side:** the test.
- **Fix:** put one figure where its light differs from the default and assert the row's light equals `replica.actor_light(id, incarnation)`. Two ways to do that:
  - a `support::lamp()` placed beside the watcher, giving `block > 0`;
  - a roof over it, giving `sky < 15`.

### 5. Should: D-KMHXC6H3SEWTS7QP's title, and the start of its Decision, still say only a record can prove a folder dead
- **Kind:** records vs code
- **Sides:**
  - The title (`D-KMHX…md:13`, and what `dev-proc find` lists): "A build output is removed only when its own record proves its checkout gone".
  - The amended Decision (`:19`) and `scripts/prune-builds.sh#built_from` now remove a folder with no record when a path its build names, of its key, is absent.
  - The Decision says "the one among the paths its build names". The code also keys every ancestor of those paths (`built_from`'s awk), and the checkout is an ancestor, not a named path.
  - "(made by cargo run bare)" sits beside L-F2KTXHF442YSOWH6, which describes bare `cargo test`.
- **Drift:** an agent that searches "prune build folders" reads the title and concludes a keyless folder is always kept. That is the opposite of what `--remove`, which the lead runs unattended at every integrate, now does.
- **Wrong side:** the record.
- **Fix:**
  - retitle: "A build output is removed only when the path of its key that it names, by record or by build, is proved absent";
  - say "the paths its build names and their ancestors";
  - say "made by a bare cargo command".

### 6. Should: two units closed without a `perf:` line
- **Kind:** process vs AGENTS.md "Performance is accounted for in every unit"
- **Sides:**
  - task/prune-keyless's Harvest at 6190d6f6^ has a decision, a learning and a backlog item, but no `perf:` line. The cost it measured (about 0.4 s a keyless folder) is only in Evidence.
  - task/fixtures-pin-key's Harvest at 6b19e443^ is empty. Its change remade the fixtures once on CI (198 s), and makes them again at any edit of the pin (finding 11).
  - Both closing commits (7622c6e0, 0dedbe83) carry no perf summary.
- **Drift:** the rule says every unit states its performance work, gaps or none. Two in a row closed without it, and the project's finalize will have nothing to review for them.
- **Wrong side:** the process.
- **Fix:** add the two lines to the project log now:
  - prune-keyless: "a few tenths of a second per keyless folder in prune-builds; no gap";
  - fixtures-pin-key: "a pin edit costs one fixtures rebuild (about 200 s on CI); no gap".

  The lead checks the Harvest for `perf:` before a unit's finalize commit.

### 7. Should: none of the three units records a pi review before its merge
- **Kind:** process vs AGENTS.md Drive "review" and "integrate"
- **Sides:**
  - AGENTS.md: every review runs through `pi -p … --model <review-model>`, and a branch merges "once … a review is addressed".
  - glow-draw's STATE (Evidence and Log, at 4f9db10d^) names no review.
  - prune-keyless's Evidence: "Lead's review of the script".
  - fixtures-pin-key's STATE names none.
  - Review 28's glow-draw narrowing was not a unit review of the C API.
- **Failure:** the new FFI surface (borrowed pointers into the session block, a sequence handshake) went in with no independent read. The DESIGN drift in findings 1 and 2 is the kind a unit review against the DESIGN catches.
- **Wrong side:** the process.
- **Fix:** run the pi review of glow-draw's diff (`13ab857c..082de421 -- capi core/src/replica core/src/actors/table.rs core/src/content/items.rs server/tests`) now, against DESIGN Part 3, and file what it finds. Record the review, or the reason there was none, in each unit's Evidence before merge.

### 8. Should: review 29's Dispositions are blank, and its finding 5 (the judged suite run) is now overdue a third time
- **Kind:** records vs process
- **Sides:**
  - `review-overarching-2026-12-10g.md:10-11` still reads "(The lead fills this in.)". Its fixes merged (1e68ddb6) and its leftovers went to B-HNIR (01c80497).
  - Reviews 27 and 28 have their Dispositions filled.
  - `PILLARS.md` "The cycle stays lean": the whole suite is judged on the build host at each overarching review.
  - The last mention of a judged run is review 28's deferral (project `STATE.md:296`). Review 29 asked for one at 13ab857c, and the log has none since.
  - glow-draw's unjudged suite ran about 70 s without its drawn steps plus 55 s drawn, under load 14-18. That is above the 120 s budget, as review 29's 138-141 s were.
- **Failure:** three reviews in a row now carry the judgement, and a reader can't tell whether review 29's finding 5 was accepted, deferred or forgotten.
- **Wrong side:** the records, and the process for the judged run.
- **Fix:**
  - Fill review 29's Dispositions: per finding, fixed in 1e68ddb6 or moved to B-HNIR, with 5 stated.
  - Run `mise run test --measured`, bare, in `.claude/worktrees/judged` at 0dedbe83 when the coders' suites pause, and log the verdict. If the host never pauses, put "the judged run" on the owner's sheet as a call (a quiet window, or a measured run with all slots stopped).

### 9. Should: main has no green CI logged since 83ddd762; the run on 7622c6e0 aborted and its rerun is not recorded
- **Kind:** process vs the lead's own rule (review 29 finding 4)
- **Sides:**
  - Project `STATE.md:308`: "main green at 83ddd762 (CI 48532762613 …)". Since then:
    - B-LCRKFUSRH743OFQ5's last note: main's CI 48538913471 at 7622c6e0 aborted on the join among seven; "rerun";
    - no "main green" line follows;
    - fixtures-pin-key merged after, with CI on its branch only (48539173480).
- **Failure:** main at 0dedbe83 is the base of glow-shade's next merge. Whether both jobs pass on it is unrecorded, and a real failure would be read as the known flake.
- **Wrong side:** the process.
- **Fix:** dispatch `ci.yml` on main at 0dedbe83, watch the newest run id, and log "main green at 0dedbe83 (CI …)". Log a rerun's outcome beside the abort it reran.

### 10. Nit: new records name the machines
- **Kind:** records vs PILLARS "One reference machine" and AGENTS.md "build host … named in its `CLAUDE.local.md`"
- **Sides:**
  - limits `STATE.md:32` (Next, rewritten in range): "/home/agent2/scratch/mork/build/a2d3871ce67c/… on deb15". It names the build host and an absolute path under its build root, which prune-builds may remove once that checkout goes.
  - limits `STATE.md:46` (Evidence, new): "Results archive on rob1 at ~agent1/…". The archive's own file name carries the stamp's host name, which is data. The sentence's "on rob1" is a name.
  - D-KMHXC6H3SEWTS7QP `:16`: "24G and more on rob1 in one day". This predates the range but was kept through the amendment.
- **Fix:** "the build host", "on the reference machine" and "on the build host then". In limits Next, name the bundle by the commit `mise run bundle` stamps it with, plus "in the build host's build folder of that checkout", not the absolute path.

### 11. Nit: fixtures-pin-key's evidence calls a comment a label, and now a comment edit to the pin remakes the fixtures
- **Kind:** evidence vs code; build cost
- **Sides:**
  - Its Evidence: "a label-only edit to the pin (a comment line) made it 7941d5fc…". `pinned` (`scripts/fixtures.sh:26`) skips `^#` lines, so a comment is not a label.
  - The digest now hashes the whole pin (`:44`), so any comment or whitespace edit changes `--key`. Each such change costs a 198 s fixtures rebuild on CI and on each checkout.
  - L-6DHJQ… asks that a change to the rule be seen to move the pin. It was seen only by hand, and not for a label.
- **Fix:** hash the pin's non-comment lines (`grep -v '^#' "$pin"`), which is what gen.mjs records. Re-take the evidence with a label edit (field 2) and a comment edit. Or keep the whole file and say in the comment at `:39-41` that a comment edit remakes the set on purpose.

### 12. Nit: measure-test's "no target/ outside the build" check can't fail in a checkout that already has one
- **Kind:** test strength
- **Sides:**
  - `scripts/measure-test.sh:584-590` checks only that `$here/target` did not appear (`had_target`).
  - B-HLJIO4XNRWQVLJJX: the main checkout and six worktrees on the build host each still hold a stray `target/` from before glue-folder.
- **Failure:** on the build host, a regression that builds the harness in `target/` again passes the local suite, and only CI's fresh checkout catches it.
- **Fix:** touch a marker in `$work` before the case, and fail if `find "$here/target" -newer "$marker"` names anything. Or close B-HLJIO (the owner's OK), which makes the check bite locally again.

### 13. Nit: a carried light's colour is published from the actor of the moment, its grid from the job
- **Kind:** code vs code
- **Sides:**
  - `core/src/replica/lights.rs:359-364`: `complete_light` publishes `level: job.level` with `colour: actor.colour`, which is the slot's actor now, not when the job was asked for.
  - `tell_light` (`:195-198`) makes a colour-only change due for a whole light job, though the grid does not depend on the colour.
- **Failure:**
  - An item swapped mid-job (a glowstick of level 8 for a lamp of 12 in another colour) is published for a pump or so as the level-8 grid in the lamp's colour. The next job then corrects it.
  - A colour-only change costs a box relight, about 0.8 ms of worker CPU on the build host.
- **Fix:** put the colour in `LightJob`, or carry it beside `job.level` on the slot when the job is asked, so a publication is one moment's state. Optionally, update `carried.colour` in place for a colour-only change without a job.

### 14. Nit: AGENTS.md's prune line and the mise description say "named by the build"; the script judges by the build's paths and their ancestors
- **Kind:** docs vs code
- **Sides:**
  - AGENTS.md Drive "setup" and `mise-tasks/prune-builds:2` say the checkout is the one "their build names".
  - `built_from` takes every ancestor of every path in the dep-info and metadata as a candidate (`scripts/prune-builds.sh:128-137`). The checkout itself is rarely a named path; its sources are.
- **Fix:** none needed in AGENTS.md's short line if D-KMHX states it (finding 5). Fold the ancestor wording into D-KMHX only.

## Summary
- The range's code does what its records say:
  - the carried light's C API is sound across the FFI line;
  - the frame's count closes;
  - nothing allocates per frame;
  - prune-builds' keyless judgement keeps the key match as the only proof;
  - the fixtures' key now moves with the pin;
  - the hand merge kept both sides.
- The drift sits in three places:
  - night DESIGN's C API contract and its unknown-kind sentence no longer match glow-draw's API and decision, while glow-shade is building from that DESIGN;
  - D-KMHX's title still says what it said before its amendment;
  - two of glow-draw's criteria have evidence that cannot fail or is missing (the figure-light assertion, no heap).
- Process has slipped:
  - two units have no `perf:` line;
  - three merged without a recorded pi review;
  - review 29's Dispositions are blank;
  - its judged suite run is still not done;
  - main has no green CI logged since 83ddd762.

**Verdict:** no Must. Main is sound to build on once CI on 0dedbe83 is green.
- Settle findings 1 and 2 before glow-shade's GPU mirror merges.
- Findings 5, 8 (Dispositions) and 10 are direct record fixes.
- Findings 3, 4 and 12 are small test changes.
- Findings 6, 7, 8 (judged run) and 9 are the lead's process items.
- Findings 11, 13 and 14 can go to the backlog.
