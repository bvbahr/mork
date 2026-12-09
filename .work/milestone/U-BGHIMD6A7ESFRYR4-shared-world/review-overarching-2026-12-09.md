# Overarching review 6: findings

Reviewer: openai-codex/gpt-6.2-astra through `pi -p` (CLAUDE.local.md review-model), read-only, on main at 1625f73. Brief: the lead's, with git's log and diff stat attached.

## 1. The stamp can certify two different source trees as the same build

`scripts/stamp.sh:54–71` promises an identity of the working files and says that, if copying the index fails, starting with an empty index is “slower and as right.” It is not equivalent: a tracked file can match an ignore rule. With the copied index, `git add -A` includes that file; with an empty index, it omits it. Two different contents of that file can then produce the same stamp. `scripts/build.sh:75,170–171` relies on those stamps to detect a checkout changing during a build, as required by `.work/decisions/D-APOFYGVUKEGASUON-*.md:18–21`.

**Wrong side:** the fallback, not the build-identity decision. Preserving the index time fixes the same-second case; it does not make an empty index authoritative about which files are tracked.

**Backlog item: “Do not issue a build identity after losing the tracked-file list.”** Fail the stamp if an existing index cannot be copied, or rebuild the tracked-file list from an authoritative source. Cover a tracked file matching an ignore rule on the fallback path.

## 2. A schema-only join decline tells the player to change packs

`core/src/announcement.rs:71–76,143–151` includes `STRUCTURAL_SCHEMA` in the structural digest. Thus identical content packs and asset packs can produce `StructuralContent` when the builds use different schemas. `core/src/protocol.rs:160–162` correctly names all three possibilities; `content/local/declines.libsonnet:4` asserts that packs differ and advises matching game content. That advice cannot fix a schema mismatch.

**Wrong side:** the player text and the proposed two-way diagnosis in `.work/backlog/B-TGJ3WLXDKC3CF33B-*.md:17`. The existing item already owns distinguishing content packs from asset packs. Its missing case is **neither**. The asset-skew check at `scripts/client-test.sh:130–131` also accepts the ambiguous “content packs **or** asset packs differ.”

**Record fix — add to B-TGJ3:** “Cover a schema-only disagreement with identical packs. Name an asset-pack mismatch when established; equal asset-pack names do not prove a content-pack mismatch. If the schema cannot be distinguished, say ‘The server and client disagree about how this world is encoded. Use compatible game builds and content.’ Test the distinct messages, not their common suffix.”

## 3. The server content docs give the wrong condition for a player to step

`core/src/content/server.rs:127–132` says an actor moves only when **all** chunks within the sim’s reach are held. `server/src/sim.rs:673` calls `holds_around`, which checks only the in-world neighbours within `STEP_REACH` (`server/src/residency.rs:330–333`). The distinction matters: the larger box loads ground *ahead* of the player. `.work/decisions/D-4CXQJOFPTWSCCYRH-*.md:17,23–24` gets the step rule right but calls the larger box “the sim’s hold,” the very name retired by `.work/decisions/D-WBK5FRXWG7ZVCJJW-*.md:57`.

**Wrong side:** the field comment and the decision’s consequence, not the sim. Waiting for the whole configurable box would change movement.

**Doc fixes:**
- Field comment: “The sim’s reach is the box it keeps resident around each player. A step waits only for the in-world chunks `Residency::holds_around` checks.”
- D-4CXQ, line 24: “Increasing the sim’s vertical reach in the base set loaded ground ahead of walkers; in the eight-walker rob1 run no walking step was held.”
- The sweep instructions still name a key a modder cannot set: in `.work/backlog/B-2FX4KSGVN4YCPKWC-*.md:11,13`, replace `sim_vertical_m` with `world.sim_reach.vertical_m` (`content/local/server.libsonnet:29`).

## 4. The naming decision collapses distinct startup errors into `ConfigError`

`.work/decisions/D-WBK5FRXWG7ZVCJJW-*.md:54` says a start for which the core gave an error is `StartFailure::ConfigError`, and cues `CallError` as the C API result. `client/src/launch.c:212–233` assigns `ConfigError` to a failed footprint query; an init error instead becomes `KeyUnusable` or `CoreNotStarted`. The C caller receives `MorkResult`; `CallError` is the Rust-side result code with explanatory text (`capi/src/state.rs:147–153,185–196`; `capi/src/ffi.rs:266–273`).

**Wrong side:** the decision. Following it would turn an unusable player key into a misleading configuration error.

**Record fix — replace line 54:** “A fallible C API call reports an error through `MorkResult`. `StartFailure::ConfigError` means the core could not size the process block for the supplied config; an error from init is classified separately by `client/src/launch.c`.” Add `capi/src/state.rs#MorkResult` to the refs.

## 5. The tick-budget explanation claims more about lock waits than the counters establish

`.work/decisions/D-CBCY4M2MH23FPM7A-*.md:36` calls the desk wait short by construction because taking a request does not block. `server/tests/support/mod.rs:660–665` adds that replying waits only on callers’ pushes. But `Desk::reply` takes the blocking mutex; callers also hold it while scanning for and collecting replies (`server/src/desk.rs:66–83,112–123`). The sim can also wait on the generation queue mutex when it submits a load (`server/src/residency.rs:266`; `server/src/generation.rs:75–86,101–111`). Neither lock wait is measured separately.

**Wrong side:** the explanation, not the assertions. `server/tests/support/mod.rs:685–688` enforces exactly the owner’s two checks: no overdue load and no skipped tick. Passing does not establish how long an individual lock acquisition took.

**Doc fix — use in the decision and helper:** “`load_overruns` counts loads unfinished when due. Other waits, including contention when replying at the desk or submitting generation work, have no separate bound here; `missed_ticks` catches them only if the tick skips a period. Taking a desk request does not block.” No new instrument or budget is needed for this correction.

## 6. The suite-stamp cursor still directs the lead to repeat an invalidated run

`.work/task/U-2RO7LTGYAKJ2YYUK-suite-stamp/STATE.md:44` still instructs the lead to start run 2 from main. The same file at `:89` says run 2 did not count because main moved during the build, and identifies the detached worktree for run 3. Review 5’s applied fix to `Next` was overtaken by that event.

**Wrong side:** `Next`. Following it repeats the checkout-sharing mistake; the log establishes the next attempt, not its outcome.

**Record fix — replace the run instruction, retaining the evidence checklist:** “Run 2 did not count: main changed during the build. Collect run 3’s result from the detached worktree at `5281212`. If it did not count, repeat from a dedicated checkout that no other work changes; finalize on a judged result.”

## 7. Live work orders still prescribe retired names and completed renames

These are fixes to **existing instructions**, not new items for work already in the backlog:

| Wrong record | What main actually carries | Replacement text |
|---|---|---|
| `.work/backlog/B-B5CAF5MOADMQS6X2-*.md:8,12` says the base rename is next. | `core/src/content/mod.rs:136–138` already uses `base()`. The overlay still calls any input `base` (`content/lib/overlay.libsonnet:10–13`), and the list is still in `content/packs/mork.deadvox.libsonnet:1–14`. | “The base rename is complete. Remaining: name the overlay input for any set; move the base set’s content-pack list out of `content/packs/`; distinguish the compiled test set from its content pack in helper descriptions.” |
| `.work/backlog/B-TGJ3WLXDKC3CF33B-*.md:8,14–15` says the server keeps flat pairs and assigns nesting to the naming coder. | `core/src/content/server.rs:106,132,143` uses `ExtentContent` for all three fields. | “The server’s view distance, sim’s reach and interest already use `ExtentContent`. Remaining: the test content pack’s shape, Jsonnet style, the location of local dolls content, and the structural-decline text.” |
| `.work/backlog/B-RP6QHI6TQCLNHFD5-*.md:8,11` instructs the next coder to provide `shipped()`; `.work/backlog/B-GE4IO7DBECSNTNTK-*.md:12` names two tests that no longer exist. | `core/src/content/mod.rs:136,184,197` contains the live names. | Use `base()`, `the_base_set_is_valid`, and `every_base_habitus_fits_the_chunks_held_around_an_actor`. Delete “Name the shipped set as the owner calls it”; the owner has called it. |
| `.work/backlog/B-TUZO3ZKYZIM5XKAT-*.md:5,12–13` asks for a doll kind’s “figure values.” | `core/src/content/dolls.rs:11–24` calls the per-kind entry `DollContent`; `core/src/actors/rigs.rs:23,45` uses `Figure` for the mob-or-doll poser. | “Give the test content pack a doll kind with its own `DollContent`; load the test doll through one helper.” |

## 8. The handshake measurement item mistakes a fixed wire cost for a cost per asset pack

`.work/backlog/B-HJKT3FBRVACT5PKE-*.md:8,11` says the announcement grows with “packs,” attributing the growth first to 5c, then to 5b. `core/src/protocol.rs:52–55,590–592` sizes and writes **every asset-pack field**, including unused ones. Adding another asset pack within the limit does not lengthen the announcement.

**Wrong side:** the item’s rationale, not its request to measure the handshake.

**Record fix — replace the growth claim:** “Measure bytes in each direction and time to Welcome. Today the announcement sends a fixed table of asset-pack names regardless of how many entries are used; a wire-format change, not adding an asset pack within that table, can change its size.”

## 9. The naming rule has not reached the documents people use to author content and scenarios

`.work/decisions/D-WBK5FRXWG7ZVCJJW-*.md:56,59` distinguishes a viewpoint from a view distance and requires *content pack* or *asset pack*. The code makes the useful distinction explicit: a content key is `<content pack>:<name>` (`core/src/content/mod.rs:109–124`), a model is `<asset pack>/<name>` (`core/src/content/actors.rs:31–38`), and camera stops are `viewpoints` (`core/src/content/view.rs:114–123`). The live prose still obscures all three.

**Wrong side and exact doc fixes:**
- In `.work/decisions/D-BAKQADQCDHI5VPAG-*.md:5,14,17,20,23` and `.work/decisions/D-KXNRJ3JUHPPXMNEZ-*.md:22,25`, use “content pack” for the namespace owner and `<content pack>:<name>` for its key. In `.work/slice/U-LZQRHTQUBT7L3MAF-avatar/DESIGN.md:46,53,56,254`, use `<asset pack>/<name>`, “in an asset pack,” and “beside the asset packs.” The two separators identify different owners; this is not just a wording preference.
- In `.work/milestone/U-BGHIMD6A7ESFRYR4-shared-world/PLAN.md:22,54,67`, use “asset-pack digests,” “list of asset packs,” and “asset-pack fetch.” At `:82,112`, replace “in the views the scenario suite flies” with “from the viewpoints the scenario suite flies.” This does not reopen the separate *near view / far view* call.
- `.work/decisions/D-3HPAQES75JLJC2T7-*.md:22` and `.work/decisions/D-WAITJHUJJGGWCIPM-*.md:51` call the C API “the product,” which D-WBK5 reserves for the game at `:58`. Use “the public contract for replacement clients” in both. That preserves the architectural decision without giving “the product” a second meaning.

## 10. Two comments still point outside the source that owns the fact

- `core/src/actors/doll.rs:43–45` cites “slice/avatar DESIGN section 4” for the eye-height constraint. `PILLARS.md:50–51` says unit docs disappear at close; `.work/decisions/D-2A5WZM4ZFZPHHUAU-*.md:27` already carries this exact rule. **Comment fix:** replace `(slice/avatar DESIGN section 4)` with `(D-2A5WZM4ZFZPHHUAU)`.
- `scripts/ci-shots.sh:3` still copies the retention duration owned by `.github/workflows/ci.yml:105`. Review 5 corrected `AGENTS.md:22` but left the same drift risk in the fetch tool. **Comment fix:** “`ci.yml` sets how long each job’s `shots-<job>` artifact is kept; its layout matches the job’s run folder.”

## Applied

The fixes were merged to main as 36b5990 (task/review-6-fixes, CI 48185317826 green); finding items went to the backlog then (B-IDEIVQTQMJ7AFTIP among them). Section added by the lead at review 7, which found it missing.
