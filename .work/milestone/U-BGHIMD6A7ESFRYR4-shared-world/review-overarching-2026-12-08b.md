# Overarching review, 2026-12-08, second (main at 50f3a70)

Due after the third merge since the review at 513e90f (datagram ceiling, ci-budget, inputs race), run once fit and content landed: since then also identity follow-ups, the input-stream tidy with fit, suite-stamp and content. Four Fable reviewers, read-only, one per check; their reports follow unedited. Not covered: task/naming-calls (on its branch), and the queue task/review-doc-fixes holds, except where a reviewer says it changed.

## What follows from it
- Record errors (parts 1 and 2: dead ids, stale clauses, refs, backlog drops and merges): fixed directly on main.
- Doc and comment errors (part 4 B-G, part 1's comment fixes, part 3's N15 into naming-calls): into task/review-doc-fixes, run after task/naming-calls merges, since both touch the same comments.
- Code findings (part 1's code-wrong items, part 3's P6-P13, N12, N13, N16, N17; part 4 A1-A3): backlog items.
- Calls for the owner: one sheet, drive-calls/2026-12-08-overarching-2.ask.json on the shelf.

## 1. Code against records

All 83 decisions and 55 learnings were read and checked against the tree at 50f3a70 by reading and searching; nothing was built or run. Every ref path exists and every `#symbol` is found in its file, and the previous review's section 1 record fixes have all landed. The findings below are new.

### Record fixes (record wrong, code right)

1. **D-H5IHV2IDAGC7ZF3S**, Why (`.work/decisions/D-H5IHV2IDAGC7ZF3S-*.md:21`) cites D-VAPE6NASTUK2KL6Y, which was deleted when D-4YGMDV6C6WHJW46H superseded it.
   - The record is wrong: the overlays under `content/sets` now carry "name only what changes".
   - Fix: repoint the citation to D-4YGM.
2. **D-RT4GMB2MWNBOLGCO**, Consequences (`:25`) still cites the deleted backlog item B-32BZUWP7VQ3M5PNZ. B-H4A3HQP4RZLBSDJG beside it is live.
   - Fix: drop the dead id.
3. **Three decisions name deleted backlog items in history prose:**
   - D-VJ4AJBXXRDPTBKNA, Context (`:16`): B-ROC5CRF2MRSSRUMF.
   - D-ZPKOLVF6FK4D3ZIK, Context (`:18`): B-WO2TYSL3V5FJNEGE.
   - D-NQZOY45L24TQMRQ7, Consequences (`:35`): B-YXHSNPXZ2VLA4RNC.
   - Fix: keep each sentence and drop the id, since these ids resolve to nothing.
4. **D-WAITJHUJJGGWCIPM** (`:51`) cites the short form "D-3HPA".
   - Fix: write the full id D-3HPAQES75JLJC2T7 so searches and the checker find it.

### Code against record (code wrong): becomes backlog

1. **D-X2RP3UPR2HQ62XAI and D-KXNRJ3JUHPPXMNEZ: a second list of models sits beside the kinds.**
   - The decision puts a kind's model in its entry, as `pack/name` (`core/src/content/actors.rs:26-48`).
   - `content/shared/assets.libsonnet:4` still has `"models": ["shambler"]`, a bare-named positional list.
   - The asset tool's release check reads only that list (`tools/assets/src/content.rs:54-70`, called at `tools/assets/src/main.rs:48`). The shipped kinds also use `skelly.bestiary/bogling` and `skelly.bestiary/gorehorn` (`content/packs/mork.bestiary.libsonnet:6,22`), which are never checked against the release.
   - The stale list also feeds the full digest (`core/src/content/assets.rs:53-55`).
   - The code is wrong: the list predates per-kind models and nothing else reads it.
   - Fix: drop `models` from `AssetsContent` and the content, and check the kinds' models (`ActorsContent::models`) against the manifest. This extends B-PNP4AKH5PAA6JZVW (one type for `assets.json`), which does not name this drift.
2. **D-4YGMDV6C6WHJW46H, Consequences: "an integer past 2^53 is carried as a string or refused" has no code.**
   - `tools/content/src/lib.rs:30-56` manifests whatever the evaluator yields; no check for it exists in `tools/content` or `content/lib`.
   - `terrain_seed` is a `u64` (`core/src/content/server.rs:101`), so a seed past 2^53 written in Jsonnet would compile to a rounded value that still loads.
   - The code is wrong: the record names the hazard and the remedy.
   - Fix: have the compiler refuse a manifested number that is not exactly representable, with a test; or carry such fields as strings.
3. **D-SC4FSQVV67QKFLLA: the workflow still runs on pull requests.**
   - The decision has CI run on pushes to main and by dispatch on a branch, "rather than opening a pull request".
   - `.github/workflows/ci.yml:7` keeps the `pull_request:` trigger, and `:10-12` key the concurrency group on the pull request number.
   - The code is wrong: it keeps a path the decision rules out.
   - Fix: remove the trigger and key the group on `github.ref`. Only the `:4` comment is in task/review-doc-fixes; the trigger is not.
4. **Three code comments say what a decision does not** (add to task/review-doc-fixes):
   - `core/src/content/mod.rs:3-4` says "a server running inside the client (single-player) reads the same files". D-B55FU43Y54ZJ5EEM made single-player a child process. This is the same error the last review found at `capi/src/lib.rs:3-4`, in a place it did not list.
   - `core/src/content/actors.rs:148-149` cites D-4LRBHAGACUTIZZP6 for "a kind's model and habitus are tuning". That decision is about blocks; D-X2RP3UPR2HQ62XAI decides this.
   - `core/src/content/server.rs:139-141` cites D-NQZOY45L24TQMRQ7 for "held from tick T plus `load_ticks`, never sooner and never later". D-EPAZAW7B2F6GAWUE decides that.

### Refs that resolve but do not carry the decision

1. **D-X2RP3UPR2HQ62XAI → `server/src/sim.rs#habitus_table`** matches only uses of a field.
   - The table is declared at `server/src/server.rs:46` and checked at `:85`.
   - The per-kind lookups the decision describes are in `sim.rs` at `:665` and `:694`.
   - Fix: ref `server/src/server.rs#habitus_table`, and name the functions around `sim.rs:665` and `:694` (I recorded them as `step_player` and `build` earlier; confirm against the file).
2. **L-3MXVEABVMDFHWFUF → `core/src/net/server.rs#Ticker`** points at the sender, not at what the learning is about.
   - The arithmetic (1200 less the header and frame, 1150 at 20-byte ids) is at `core/src/protocol.rs#MAX_DATAGRAM_BYTES` (`:57-73`).
   - The pinning test is in `core/src/net/server.rs` (`:370-398`).
   - Fix: add the `protocol.rs` ref.
3. **D-KXNRJ3JUHPPXMNEZ → `core/src/world/block.rs`, `content`** misses where the numbering now lives.
   - Since the content split, "rank among the loaded names plus one" is carried by `core/src/content/blocks.rs` (`:9-10`, `:37-38`) and the key rule by `core/src/content/mod.rs:106`; `block.rs` only restates it in its header.
   - Fix: add both refs.

### Calls for the owner

1. **D-KXNRJ3JUHPPXMNEZ against the asset pack list.**
   - The decision says "no positional list holds entries a patch could target".
   - `assets.json`'s `packs` is a positional list, and it is hashed in list order into the structural identity (`core/src/content/assets.rs:46-49`). Reordering it would refuse a save, and an overlay can only replace it whole.
   - Either side could move: the list could become a keyed or sorted set, or the decision could exempt asset pack names as "a list of names that is one value". The `assets.rs:47-48` comment already defers pack hashing to slice 5c, so this may belong there.

### Checked and holding

No finding on D-4DCU, D-LBWF, D-RST3, D-GMUQ, D-6SOY, D-U5OH, D-4CXQ, D-4LRB, D-4E4C, D-QM2K, D-2SMY, D-BAKQ, D-2A5W, D-WOOM, D-PGXH, D-FSLD, D-36K4, D-K6VW, D-AJ7X, D-CSBQ, D-2RXZ, D-H5IH (code side), D-ZNEP, D-6YBF, D-HH3N, D-SD7M. The learnings L-5VA4, L-HEC3, L-V7VX, L-DWIW, L-2F3F and L-N4C5 also still match the code.

Not individually re-verified this pass: D-6DMU, D-EPAZ (residency side), D-KFVS, D-Y44D, D-IS7L, D-F63W, D-DN5S, D-APOF, D-RD4M, D-ZPKO, D-MGVB, D-N7G7, D-CLC2, D-D2ZA, D-XWZZ, D-BRIC, and the learnings L-EOVE, L-MBYD, L-A7M3, L-DKE6, L-IR7E, L-5CVF, L-CXZS, L-YRNJ, L-G43V, L-QWDE, L-S4C7, L-F6CY. For these only the mechanical ref check was done; most were covered by the previous review and their code is little changed since 513e90f.

## 2. Records against each other

Read: all 130 backlog items, 83 decisions, 55 learnings, every open unit's STATE, shared-world PLAN.md and avatar DESIGN.md, with greps of main at 50f3a70. Nothing was built, run or edited. Items marked "not checked" were not confirmed against code.

### Contradictions / supersessions

1. **D-H5IHV2IDAGC7ZF3S cites D-VAPE6NASTUK2KL6Y**, which D-4YGMDV6C6WHJW46H superseded and which no longer exists. D-H5IH is wrong; repoint it to D-4YGM.
2. **D-F63WDL4UOI764WSK against D-ZNEPML7YU2PGJMU4.** D-F63W's Consequences say the page count "is a content value sized with the view". D-ZNEP, later, derives mesh pages from the view and content's pages per column, and the code agrees (`mesh_pages()` over `mesh_pages_per_column` in `core/src/content/client.rs`). D-F63W's clause is silently superseded; edit it and point at D-ZNEP. B-A4SZ and B-NUZC repeat the old "32,768 pages" wording.
3. **B-F44HXGHEBKEOPOSJ against D-KXNRJ3JUHPPXMNEZ and D-AJ7XTDFRVXWW5TVH.** The backlog item says "decide: ids or text in place"; D-KXNR (2026-12-07) already decided ids into local text. The backlog is wrong; rewrite it as the implementation remainder or drop it.
4. **D-DN5S2O3ILYK6OQWP and D-ZS43UVPNS5JBWJAV name backlog that does not exist.** They say unloading, occlusion culling and a page high-water budget "are backlog". Unloading is done (D-KFVSEX4SLQPSYIIH), D-ZNEP says no occlusion culling, and no such items exist. Both decisions' Consequences are stale; reword them.
5. **D-RT4GMB2MWNBOLGCO still cites B-32BZUWP7VQ3M5PNZ**, which is gone, for "terrain costs already need work"; fit closed that. The previous review flagged the item, but the cite still stands. Remove the clause.
6. **D-CBCY4M2MH23FPM7A**: "memory, bandwidth and join numbers are estimates until slices 4 to 6c measure them". 6c is closed and bandwidth is an owner-declared placeholder (D-36K4AQOLEWBYYNCE, B-2A7BOWBMRMBGMAOP). The decision is stale; reword it (see calls).
7. **D-6SOY4R5SXJMLFWWL against B-5MJ655G37MPYXPNP and B-F6MSKIKCY23PY5YI.** The decision sizes the desk cap at 24 so a tick of fresh-chunk edits stays under 8 ms (7.3 of 8). B-5MJ6 later measured 2.5 to 8.1 ms with one failure at 8.13 ms, and does not cite D-6SOY. Content still ships `desk_requests_per_tick: 24`. The decision's premise is contradicted; link the three and take the cap to the owner.
8. **D-BRIC4XEFD4VCJ7SO against avatar DESIGN §3.** D-BRIC says clips are chosen by role "never by content names"; the design has client content map role to clip. The design owes an amendment record and the avatar Harvest is still empty (also flagged last time). D-BRIC's Consequence that core's tables "must be reconciled with static allocation when the real core API is designed" is also overtaken: the tables now live in the content and session blocks (`mork_core_content_footprint`/`_load`, `mork_core_session_footprint` in `capi/src/ffi.rs`).
9. **Avatar DESIGN §0 against D-X2RP3UPR2HQ62XAI.** The design keeps the model "peer-shared, structural"; D-X2RP (the later owner call) makes habitus and model tuning. The code follows D-X2RP: `feed_structural` in `core/src/content/actors.rs` hashes only the kind keys. The design is wrong.
10. **Content block: D-VJ4AJBXXRDPTBKNA, D-2SMYAVH65PNJUJ37, B-H7WQF7SAJOMQ55JR and the shared-world STATE log (line 73) all say it is still to be built.** The code has had `mork_core_content_footprint`, `_content_load` and `_content_release` (`capi/src/ffi.rs:474/512/551`) since b32adbf, with release refused while a session with actors is open. The records are wrong, or they mean a narrower remainder (non-actor content in the block, or load with no net heap; not checked) that none of them states. D-VJ4A and B-H7WQ also cite B-ROC5CRF2MRSSRUMF, which is gone.
11. **D-ZCXI4AUT53R6AEKI**: "clients interpolate actors and never predict them". D-JVZKFAZKHJMQBQBJ makes the player an actor and D-X2RP, D-X64K and PLAN slice 8 predict it. Wording only: say "remote actors".
12. **B-BCBM5NPZW5TPH7GH against D-JVZK and B-DB445PHF25GQVI2G.** B-BCBM renames generation to incarnation while the other two still say "generational handle". When the rename lands, edit both.
13. **Dead ids cited from live records** (the records citing them are wrong; repoint or cut each):
    - Decisions: D-ZPKO cites B-WO2T; D-NQZO cites B-YXHS; D-KLDR cites D-7RVP; D-B55F cites D-GB2U; D-JVZK cites D-IIQJ; D-XWZZ cites D-LA45; D-SC4F cites D-SBD2; D-ACRG cites D-SHEK; D-RST3 cites D-UMDL.
    - Backlog: B-KXSF cites B-56SO; B-QQYO cites B-DELP, B-QDNY and B-T6EV; B-TGZE cites B-JL7I; B-YPZK cites B-NM7P; B-7YKV cites B-QT3V; B-ZD6E cites B-TNUS; B-JYU2 cites B-V6FX.
    - Units: avatar and project STATE cite B-WLWE; project STATE cites B-MUUE, B-RNOI and B-RX4R; suite-stamp STATE cites B-XZMO.
    - Fine as they are: citations that name what a record supersedes (D-4YGM of D-VAPE, D-4DCU of D-LLHS) and "was B-…" history notes.

### Backlog to drop (done/stale), with evidence

- **B-H7WQF7SAJOMQ55JR**: done by its title, per item 10. Drop it or restate the remainder. Its Why is "TODO" and it says "Slice 5b", which is closed.
- **B-VXMLRC5DXCKQLQL7**: the solidity bullet is done; `server/src/residency.rs:364` reads `self.table.solid(block)`. Still open: the walking keys (`client/src/window_main.c:238`) and the spawn (`spawn_x`/`spawn_z` in `core/src/content/server.rs:222`). Retitle it and replace `server.json`/`client.json` with `content/local/*.libsonnet`.
- **B-MNF7EVJPOPT7P4UI**: its own note says the datagram half is done by a test. Retitle it to the remote-actor table only.
- **B-AHWO3UGEHHRWSBGY**: the only remainder is a Windows run of the pin, which is B-62X67LUUJ2HQHUJN. Drop it into B-62X6.
- **B-2PRVVZVPUYUSL6TN**: `play.sh` no longer states an Xvfb size (it is in `scripts/env.sh:144`); `client-test.sh`'s `timeout 60` remains. Rewrite to the remainder; `content/client.json` no longer exists.
- **B-GE4IO7DBECSNTNTK**: still true (`of_this_build` in `core/src/announcement.rs:65` feeds each content by hand; pack names are still in the announcement). Its Why is "TODO" and its home "slice 5b" is closed; keep it and fix both.
- **Gates that have fired** (the items are still open in code; drop the "after fit/content merges" wording so they read as ready):
  - B-62M65JDQVDYBTNON: `fault()` is still in `core/src/world/block.rs:76` and `worldgen.rs:77/100`.
  - B-FJ3OAWGDSWTJT5DB: `spawn_x` and `remote_blend_per_second` are still unit-less.
  - B-BCBM: `begin_frame`, `window_frames`, `LEAST_*` and `PATH_CAPACITY` are all still there; it says `content/ui.json`, now `content/local/ui.libsonnet`.
  - B-CTMK6BEQ2XTF4SEV: "re-measure once fit is on main"; it is.
  - B-GXIFE3EKHV7Z4ABY: "measure if the view grows"; it is 14157 chunks since fit.
- **Stale notes on items that stay open**:
  - B-C3LCB4HC637CIQQK: "may be covered after green-ci". Green-ci landed and `.config/nextest.toml` has `status-level = "slow"`, so it is not covered.
  - B-ZMJ5UBTQ43G7MLIE: "smoke-tests the window only without assets". `scripts/test.sh:49-50` also runs window ui; frame and crowd are still rob1 only.
  - B-HB433MRVUFQ6KDI7: says `refusals.json`; `hello_as_version` (`core/src/net/client.rs:79`) is a client-side stand-in, not the server switch it asks for.
  - B-PNP4AKH5PAA6JZVW and B-PHJHPWMLYATUESYI: name `assets.json`/`client.json`.
  - B-NQ3YZEI32CKFWL4S: the title still promises a connection cap that its note hands to B-7YKV.
  - B-5ZGZAWETLHGSLQQG: line reference 181 is now 183.
  - B-POK4PYL5G3AJ7QF2: "walking camera may make it unneeded" is contradicted by the owner's keep.
  - B-LWMK: points at scratch logs that will not last.
  - B-QOFK: broken sentence "(8 sub-buckets per octave),.".
  - B-AHDL: "nothing judges them" is partly overtaken by suite-stamp's judge.
- **Checked and still open, do not drop**: B-CSZPY76CANM56SYU (`abandon` at `core/src/net/server.rs:259`, no caller), B-4AG34MJ4IRGINCYF (only `raw_value` in `core/Cargo.toml`), B-USS3MLIA5ORCPZGJ (`MAX_QUADS = VOLUME / 2 * 6`), B-Y4FBBL5DY2JOV4WV (`env!` in `tools/assets/tests/pin.rs:9`), B-PNP4 (`AssetContent` in `tools/assets/src/content.rs:9`), B-TGZE3NA525SGN5CY (`client/src/visit.c:255`), B-4HIJHV7WGT2HHLLC (both jobs at 15 minutes), B-6XWL (no clang-tidy in scripts), B-LKVKKCLVMZG56H7A (spawn failure still `.expect` at `core/src/workers.rs:386`; other bullets not checked).
- **Empty Notes** on B-KAEJ, B-CIRW, B-3TTM, B-H7GO, B-A4FE, B-XBJL, B-Z66S and B-QGG6: fill or drop.

### Backlog duplicates to merge

- B-5MJ655G37MPYXPNP, B-F6MSKIKCY23PY5YI and B-JSYF bullet 4: fresh-chunk edit tick cost near 8 ms. Keep B-5MJ6 and cite D-6SOY.
- B-YTLFD7BIR44M42EC and B-LCRKFUSRH743OFQ5, plus a suite-stamp Harvest line: world tests' wall-time bounds under load.
- B-AHWO into B-62X67LUUJ2HQHUJN.
- B-KW4EBVR2F5X5OMTY into B-7YKVF46JR7RUJEPJ (per-datagram allocation is already a bullet there), with B-NQ3Y's connection-cap half.
- B-PHJHPWMLYATUESYI and B-5PIZLSVGDH6XIX45: one thread budget across the client and a single-player server.
- B-GXIF, B-53SR and B-JSYF bullet 3: linear scans of the view per pump.
- The GetThreadTimes-is-coarse-on-Windows bullet is in both B-XEFJ and B-SIW5; keep one.

### Unit docs out of date

- **task/suite-stamp STATE**: phase is execute and Evidence says "Merged as 69ca542", but Next still says "CI on the review fixes; then the lead's rob1 run". Criterion 4 (a judged rob1 run) is unmet. Harvest has malformed "- [ ] - [ ] backlog:" lines, one duplicating B-YTLF. Finalize it or state what holds it.
- **Project STATE log**: against the Drive rule, no "merge n of 3 since the review" after merge 3. Identity-followups is "the fourth", and the fit/input-stream-tidy and content lines carry no count. The suite-stamp merge had no log line when the STATE was read; I did not re-grep for it. The log says "task/naming-calls under way" while that unit is in initialize with Scope and Context "TODO", Next empty and a log of only "initialized".
- **task/review-doc-fixes**: its gate "starts once fit and content are on main" has fired; Scope is still TODO. Its targets still stand: `core/src/session.rs:12` (B-O4KT), `server/tests/allocation.rs:5` (B-QT3V), `server/tests/interest.rs:1` and `core/src/replica.rs:21` (B-A5F2), `PILLARS.md:67` and `server/src/lib.rs:1` (D-GB2U).
- **task/naming-calls**: criteria name `refusals.json` and `view.json`, now `content/local/*.libsonnet`.
- **slice/avatar STATE**: Evidence says the name "body" "is back with the owner", but D-X2RP settled "habitus". Its gate "starts once slice/content is on main" has fired and Next is empty. Harvest is empty though the design owes the D-BRIC amendment, a D-X64K consequence and two backlog items. Evidence says "+3 B an actor" where the design says +4.
- **avatar DESIGN.md**:
  - §0 calls D-L5Z3's Why false; it was amended on 2026-12-08.
  - It reads `core/src/content/body.rs`, now `habitus.rs`.
  - §4 leaves eye height as an owner call. Per the earlier read the owner answered 1.708, while `content/packs/mork.body.libsonnet:16` still ships 1.6.
  - The tagged model form `{mob:…}/{doll:…}` disagrees with D-X2RP and the shipped `model: 'skelly.bestiary/shambler'`.
  - The "for the owner to judge" list is largely answered.
- **shared-world PLAN.md**:
  - It has no avatar slice and no home for B-QQYOWTSUQFIPT4P3 ("picked after avatar").
  - 5b still says it "builds the content block and its footprint".
  - Slice 9's refusal list lacks D-6YBF's line-of-sight reason.
  - 11a promises "position and kit survive a reconnect", but 11a is closed and kit is slice 10.
  - It cites dead backlog ids B-2J45, B-7527, B-E4CT, B-3TZH, B-2L4L, B-A5F2, B-MUUE and B-E22J.
- **shared-world STATE log**: records only the identity and content closings; dig, fit, datagram-ceiling, ci-budget and suite-stamp are missing.
- **CLAUDE.local.md** (check 4's, noted in passing): it says ci.yml has "check, test and windows jobs"; the file has `linux` and `windows`.

### Calls for the owner

1. **Content block**: is it done (B-H7WQ dropped, D-VJ4A and D-2SMY reworded), or is there a remainder, and which slice owns it? The same goes for B-GE4I and 5c now that 5b is closed.
2. **PLAN.md**: add the avatar slice and place B-QQYO, or keep avatar outside the plan.
3. **D-6SOY's desk cap of 24** against the measured 8.13 ms tick: keep the cap, lower it, or move the bound.
4. **D-BRIC**: accept the amendment that client content maps role to clip for the doll.
5. **D-CBCY's bandwidth clause**: reword as a placeholder until measured, or set the measurement's home.
6. **suite-stamp**: close with criterion 4 unmet, or hold for a quiet judged rob1 run.
7. **Eye height**: confirm 1.708 and where it lands (content ships 1.6).

## 3. Code against itself

Read-only; nothing built or run. Scope is `513e90f..HEAD` (fit, input-stream tidy, content, start failures, stamp scripts, ci-budget) and where it meets the old code. N1-N4 and N9 are left to task/naming-calls, apart from two new instances it should absorb (N14, N15).

The new code is homogeneous in mechanism: every set goes through one compiler, `tools/content::validate` calls core's own checks, start failures mirror the refusal pattern exactly, and the habitus has one word in Rust, C, Jsonnet and comments. The drift is in three places: who compiles content, the words the content slice introduced (pack, name/key, reach, look), and test helpers that each crate grew for itself.

### Glossary delta

| Term | Means | Collides with / synonyms |
|---|---|---|
| set | a Jsonnet file under `content/sets/` whose fields are the files of one compiled folder | "content folder" for its compiled form; a fixtures "set" (`scripts/fixtures.sh:3`) is unrelated |
| base (set) | the shipped content, `content/sets/base.jsonnet` | "shipped" (`shipped()`, `shipped=$(content_dir base)`), "the product" (`mork.deadvox.libsonnet:1`), and the overlay's `base` argument, which is any set (N16) |
| pack | a content pack `mork.*`, the namespace half of an entry key | the skelly asset pack `skelly.*` (N11) |
| key / name | key is `pack:name`; name is the part after the colon | "name" also means the whole key; "key" is also the player's keypair (N12) |
| id / number | what a peer numbers by rank among the keys | blocks have an "id", actor kinds a "number", packs an "id" that is a string (N12) |
| overlay | a set stating only what it changes over another | none |
| habitus | an actor kind's size, eyes, reach and movement (`MorkHabitus`) | consistent; `MAX_BODY_METRES` (`habitus.rs:16`) is the old word, already in B-BCBM5NPZW5TPH7GH's area |
| reach | how far an actor breaks and places, from its eyes | how far a box of chunks extends (N13) |
| kept ring | one chunk around the view that the client keeps and the server lets it follow (`reach.rs:15`) | a fifth word beside resident, held, followed and subscribed (B-UFHUBB5Q6G5HGA45) |
| look | one chunk examined by a pump (`view_looks`, `held_looks`, `mesh_looks`) | `look_from`; and "the look", the ruled new name for `view.json` (N14) |
| pump limits | work per kind per pump (`MorkPumpLimits`, `client.json` `pump`) | consistent; the sim calls its per-tick twin a `budget` (`sim.rs:576`), harmless |
| answer | the server's reply to a want (`answers_per_tick`, `answers_in_flight`) | `chunk_answers_in_flight` narrows "chunk answer" to answers that carry blocks, while the protocol's `ChunkAnswer` is any answer about a chunk (N17) |
| start failure | why the client could not start its core (`StartFailure`, `MorkStartFailure`, `start_failures.json`, Luau `startFailure`) | C wraps it as `HostFailure` (`launch.c:189`); the stage is "not-started". Typed apart, acceptable |
| step | one movement step of an actor | now also a suite step (`step`, `drawn_step`, `prepare` in `budget.sh`) |

### Findings

#### Naming

**N11. "pack" names two things, one of each called "bestiary".**
- Content packs: `content/packs/mork.*.libsonnet`, `content/packs.libsonnet`, `entry_key` ("a pack id … is a folder name", `core/src/content/mod.rs:106`).
- Asset packs: `assets.json` `packs`, `MORK_MAX_PACKS`, `MORK_PACK_NAME_BYTES`, `KindModel::pack` (`actors.rs:37`), `MorkAnnouncement.packs`.
- `mork.bestiary` (content) holds kinds drawn from `skelly.bestiary` (assets).
- `skewed.jsonnet:1`, `client-test.sh:119`, `window-ui.sh:5`, `ui-screen.sh:5` and the `structural_content` refusal text say "content packs differ" about a set that differs in an asset pack.
- Which side is wrong: neither alone. The previous review flagged this to watch at merge, and it landed unqualified.
- One way: "asset pack" and "content pack", always qualified, in comments, constants and player text.
- **Owner call** on the words, then backlog.

**N12. An entry's key is also called its name; its number is also called its id.**
- `mod.rs:106` and `pack.libsonnet:2` define the key as `pack:name` and the name as the part after the colon.
- `BlocksContent::id(name)`, `in_id_order() -> (name, _)`, `WorldContent::names()` and `RolesContent` ("names a block by its key", then `name` variables) use "name" for the whole key (`blocks.rs:31-37`, `worldgen.rs:44,121`). D-KXNRJ3JUHPPXMNEZ itself says "sorted name".
- One rule numbers both, but blocks get an "id" (`MorkBlockId`) and kinds a "number" (`actors.rs:53-70`).
- `MAX_KEY_BYTES` (`mod.rs:104`) is a public constant in a codebase where "key" is the player's keypair (`MORK_KEY_TEXT_BYTES`, `PLAYER_KEY`).
- One way: key for `pack:name`, name for the local part, one of id or number for the rank, and `MAX_ENTRY_KEY_BYTES`.
- **Backlog** (fold into B-BCBM5NPZW5TPH7GH).

**N13. "reach" is the actor's arm and the box's extent, in one constant.**
- Arm: `MorkHabitus::reach`, `MAX_REACH_METRES`.
- Box: `content/reach.rs` (`reach_chunks`, `chunks_in_reach`), `sim_reach_chunks`, `STEP_REACH_CHUNKS`, the local `reach` in `check_for_tick` (`habitus.rs:81`) and in `look_from` (`replica.rs:846`).
- `habitus.rs:23` defines `MAX_REACH_METRES = STEP_REACH_CHUNKS * CHUNK_EDGE_METRES`, both meanings in one line.
- The arm is the content-facing word and should keep it; the box takes "extent" or "span".
- **Backlog.**

**N14. "look" is taken; the ruling gives it to `view.json`.**
- fit made a look a unit of pump work (`MorkPumpLimits::{view_looks, held_looks, mesh_looks}`, `client.rs:202-207`, and in `client.json`), beside `look_from`.
- task/naming-calls is about to rename `view.json` and its types "the look".
- After that, `settings.look` and `pump.view_looks` sit in one struct with unrelated meanings, which is N3 again.
- **Owner call**, before naming-calls executes: another word for the render settings, or for the pump's unit (for example `*_visits` or `*_checked`).

**N15. A new "refused" for a failed C API call landed after the ruling.**
- `StartFailure::ConfigRefused`, `config_refused` in `start_failures.libsonnet`, Luau `"config-refused"`, `MorkStartFailure_ConfigRefused` (`start_failures.rs:16`, `types.luau:20`, `launch.c:215`).
- This is the meaning the ruling takes away from "refusal". The test name `start_failure_texts_are_held_as_refusal_texts_are` and the `MORK_TEXT_BYTES` doc (`player_text.rs:2`) follow the old word too.
- **Fix now**, by adding it to task/naming-calls' scope. It is a content key, a Luau literal and a C enum, so `MORK_API_VERSION` moves with it.

**N16. base, shipped and product are one thing; "test pack" and "test set" another.**
- The set is `base`; every script and Rust helper calls it "shipped"; `mork.deadvox.libsonnet` calls it "the product".
- `overlay.change(base, …)` uses `base` for whatever is overlaid, so `test.jsonnet` has a base that is not `base.jsonnet`.
- `mork.deadvox.libsonnet` sits in `packs/` and is named like a pack, but is the list of packs and has no id in `packs.libsonnet`.
- `tests_support::test_world` ("the test pack's world", `mod.rs:134-155`; `server/src/block.rs:126`; `capi/tests/c_api.rs:57`) loads the test set, which is the pack plus `common.libsonnet`.
- One way: name the set `shipped`, or say "base" everywhere; move the pack list out of `packs/`.
- **Backlog**, small.

**N17. "chunk answer" has two extents.**
- `capacity.answers_in_flight` is documented as "Chunk answers one client may have…" (`server.rs:192`).
- `chunk_answers_in_flight` is the subset that carries blocks (`server.rs:195`).
- The protocol's `ChunkAnswer` (against `ColumnAnswer`) is any answer about a chunk.
- The content field is the outlier (for example `whole_chunk_answers_in_flight`).
- **Backlog**, with N10's rename.

#### One way of doing one thing

**P6. Who compiles content is not one way, and `content.sh` says otherwise.**
- `scripts/content.sh:3-4` says "the suite, the build and the bundle run this first".
- `scripts/build.sh` does not run it. Only `test.sh:28`, `bundle.sh:24` and `mise-tasks/assets:5` do.
- `mise run run`, `frame`, `shot` and `bench` (build, then `play.sh`, `frames.sh` or `bench.sh` through `content_dir`) therefore fail on a fresh checkout. After a content edit they run on whatever an earlier suite run compiled, under a stamp that names the current checkout.
- The code is wrong and the comment states the intent.
- One way: `build.sh` (or the `build` task) runs `content.sh`.
- **Fix now.**

**P7. Four server-start helpers, two conventions for their content argument.**
- `env.sh:52` `server_start <log> [seconds]`: base only, one session.
- `client-test.sh:50` `start_server <name> [sessions [content folder [address]]]`.
- `window-ui.sh:31` `serve <name> <sessions> <address> [content set]`.
- `ui-screen.sh:31` starts one inline.
- The content slice made the split visible: one takes a folder, one a set name, one neither.
- One way: one helper in `env.sh` taking log, sessions, address and set name.
- **Backlog.**

**P8. Test helpers for content grew in parallel.**
- `test_world` and `test_block` are written twice, word for word (`core/src/content/mod.rs:136-156`, `server/src/block.rs:126-141`). `server/tests/support/mod.rs:53-76` and `capi/tests/c_api.rs:52-60` each add their own `content_folder`.
- Set names are bare string literals in eight places (`compiled("base")`, `compiled("test")`). `capi/src/settings.rs:421,431` bypasses any `shipped()`.
- `test-support::content::compiled` finds content under `MORK_OUT`, but assets and fixtures each read `MORK_OUT` raw with their own message (`server/tests/support/mod.rs:243`, `capi/tests/c_api.rs:753`, `core/tests/fixtures/mod.rs:16`).
- A second route, the `MORK_CONTENT` folder override, exists only for the server scenarios (`support/mod.rs:55`, `world.sh:15`).
- `tools/content/tests/overlay.rs:11` rebuilds the content path that `tests/support/mod.rs:10` already has.
- One way: `mork-test-support` owns `out()`, `assets()`, `fixtures()`, `shipped()` and `test_set()`. The typed loaders live once, exported from core behind a feature, since test-support cannot depend on core.
- **Backlog.**

**P9. The box-of-chunks rule has three owners.**
- `content/reach.rs:1-2` says it exists "so that neither side owns the rule".
- `MorkViewShape::room` (`replica.rs:443`) restates both formulas in chunks: `(2h+1)²(2v+1)`, and `(across+2)²` for the lighting ring.
- `ChunkPos::chunks_in_world_around` (`coords.rs:101`) counts the same box a third way.
- `MAX_VIEW_METRES` lives in `server.rs:44`, yet bounds the client's view, the fog, the sim, interest and `spawn_height_m` (a height, borrowing a view's bound).
- One way: `reach.rs` owns the chunk-unit functions and the bound; content converts metres and calls them; the replica calls them.
- **Backlog.**

**P10. Content validity now has four shapes, not two.**
- B-62M65JDQVDYBTNON records `validate()` against `fault()`.
- Since then: free `check_*` functions (`check_pump_limits`, `check_remote_easing`, `client.rs:168,220`; `check_player_text`), a method `check_for_tick` (`habitus.rs:77`, `actors.rs:81`), and `entry_key` and `file_name`, which validate under a noun.
- Two `repr(C)` content structs of equal standing differ: `MorkHabitus::validate()` is a method, `check_pump_limits(&MorkPumpLimits)` a free function.
- `ranged` (`habitus.rs:70`) is `between` (`mod.rs:95`) for `f32`, with the same message under another name.
- **Fix now** as a record edit: widen B-62M65JDQVDYBTNON to cover these. The code change stays backlog.

**P11. Cross-file rules have no single home, and the file list is kept by hand twice.**
- `mod.rs:3` says "one validation stands for them".
- The rule that a kind's model pack is among the assets' packs exists only in `tools/content/src/lib.rs:91`. Nothing in core, capi or the server checks it when content loads.
- `validate` there lists every `Content` type by hand, as `MorkAnnouncement::of_this_build` does. A new file can be forgotten in either, which is B-GE4IO7DBECSNTNTK's concern, now with a second list.
- `the_shipped_content_is_valid` and `every_shipped_habitus_fits…` (`mod.rs:177-195`) repeat a subset of what `content.sh` enforces on every set before any test runs.
- One way: core owns one "load and check a whole folder" function. The tool calls it, the peers call the parts they read, and the two tests go.
- **Backlog** (extend B-GE4IO7DBECSNTNTK).

**P12. Two lists say which models the game wants.**
- `assets.json` `models` is `["shambler"]` (`content/shared/assets.libsonnet`).
- The kinds draw `shambler`, `bogling` and `gorehorn` (`mork.body`, `mork.bestiary`).
- `mork-assets` checks only the first list against the release manifest (`tools/assets/src/content.rs:54`), so the models actually loaded are never checked.
- The list in `assets.json` is the stale side; the kinds are the truth. This predates `513e90f`, but the content slice made the kinds' models explicit, so the second list is now pure duplication.
- One way: derive the checked models from `actors.json` and drop the field. This lands with B-PNP4AKH5PAA6JZVW, which still stands (`AssetContent` and a hard-coded `"assets.json"` at `tools/assets/src/main.rs:17`).
- **Backlog.**

**P13. Two pack shapes, two authoring styles, two layouts for one pair of extents.**
- Product packs are `{ blocks: …, actors: … }`, keyed and merged by `pack.merged`. `mork.test.libsonnet` emits compiled files (`'blocks.json': pack.keyed(…)`) and builds its own keys by hand (`test(name)`). The test pack should take the product packs' shape and be assembled by a set.
- `content/local/*.libsonnet` and `shared/assets.libsonnet` keep JSON-quoted keys from the rename, while the packs use Jsonnet style. `client.libsonnet` mixes a `local` import with quoted keys.
- `client.json` nests `world.view.{horizontal_m, vertical_m}` (fit). `server.json` keeps flat `view_horizontal_m`, `sim_horizontal_m`, `interest_horizontal_m` and their verticals. One nested type for the three pairs would also carry P9's bound.
- **Backlog**; the server layout goes with naming-calls' "view distance" rename if the owner agrees (call 3).

#### Checked and consistent
- Start failures follow the refusal pattern end to end: a core enum with `all()`, a capi mirror with `None = 0` and a const assertion, texts indexed by code, a kebab-case Luau union, and `check_player_text` shared by both.
- Constants reach the header one way: the core carries the `MORK_` name where a `repr(C)` array needs it, and capi mirrors the literal with an assertion.
- The habitus, `Scope` (`Local` or `PeerShared`, matching `content/local` and `content/shared`) and `budget.sh`'s step vocabulary have no stray synonyms.
- No stale references to `content/*.json`, `scripts/test-content`, `content-variant`, `movement.json` or `content.rs` remain.

### For the owner's sheet

1. **N14:** "look" is already fit's unit of pump work and the verb in `look_from`. Should `view.json` still become "the look", or does one of them take another word? This needs an answer before task/naming-calls runs.
2. **N11:** the words for the two packs ("asset pack" and "content pack"?), and whether the player-facing refusal text should say which one differs.
3. **P13:** should `server.json`'s view, sim and interest extents nest as the client's `world.view` does? It is a content schema change, best made with the naming task's "view distance" rename.
4. **N16:** is the shipped set named `base` or `shipped`, and does "the product" stay as a third word?

## 4. Docs against code

Read-only; nothing built or run. I read the top-level docs, scripts, CI, mise tasks and unit docs myself. Three Fable readers covered the comments changed since 513e90f (core and `tools/content`; server and capi; client, content and `tools/assets`); I spot-checked A1, A2, A3, E1, E2, E10 and E12 and took the rest as reported. Paths are relative to `/home/agent1/devel/mork`.

The docs written with the new work (the suite stamp, content sets, the datagram ceiling) mostly match the code. The drift is in a few scripts' claims, the open units' docs, and comments the content split and the kept ring left behind.

### A. Backlog items and owner calls

1. **`scripts/content.sh:3-4`** says "the suite, the build and the bundle run this first". Backlog.
   - `scripts/build.sh` never runs it; only `test.sh:28`, `bundle.sh:24` and `mise-tasks/assets:5` do.
   - `mise run run`, `shot`, `bench` and `frame` depend on `build` and then call `content_dir base` (`play.sh:34`, `env.sh:55`). On a fresh checkout they fail; after a content edit they run the last compiled set without saying so.
   - The code is wrong: the comment states the intent of D-4YGMDV6C6WHJW46H. Fix: `build.sh` runs `content.sh`.

2. **`content/shared/assets.libsonnet:4`** lists one model, `shambler`; `tools/assets/src/content.rs:6,13` says it names "the models the game wants", each checked against the manifest. Backlog.
   - The base set draws three: `bogling` and `gorehorn` (`content/packs/mork.bestiary.libsonnet:6,22`) and `shambler`.
   - `fetch` checks only the `assets.json` list (`tools/assets/src/main.rs:48`), and the compiler checks only each kind's pack (`tools/content/src/lib.rs:91`). Two drawn models are never checked against the release, which weakens `PILLARS.md:90-92`.
   - Code and content are wrong; the list is a stale second source. Fix: check the kinds' models from `actors.json` and drop `models`.

3. **`core/src/content/server.rs:46-48`** (`MIN_OUTBOX = 4`) says "a tick sends its tick, its actors and its digests, and an edit another"; the test message at `:391` repeats it. Backlog, small.
   - `tell` (`server/src/sim.rs:896-922`) sends up to four a tick: tick, actors, digests and column digests. Its own doc at `sim.rs:889` omits column digests too.
   - Comment and constant are both wrong: a floor of 4 leaves no room for the edit it promises. Fix: name column digests in the three places and raise the floor to 5.

4. **`PILLARS.md:98-107` against `PILLARS.md:45-46`.** Owner call.
   - The lean-cycle paragraph now spells out the judgement rule: the lock, the governor, void runs.
   - The same rule is written in `AGENTS.md:20`, `scripts/test.sh:6-22`, `scripts/budget.sh:162-171` and `mise.toml:37-46`.
   - Zero drift says such lists "belong to the file that enforces them". The doc is wrong by its own pillar. Fix: PILLARS keeps the why and cues `budget.sh#budget_judge`; AGENTS keeps the command and the exit status.

5. **`CLAUDE.local.md`, the demo line.** Owner's file.
   - It runs `mork-server --listen … --data …` from the demo worktree without `--content`.
   - Since slice/content, a server in a checkout defaults to `content/`, which holds Jsonnet, and fails at load (L-5VA4VG3NYQBTN3RW).
   - The doc is wrong. Fix: run `scripts/content.sh` there and pass `--content <MORK_OUT>/content/base`.

6. **`CLAUDE.local.md`, `gh run watch --interval 60`**, against the global rule of no GitHub polling more often than every 120 s. Owner call on which holds.

7. **`AGENTS.md:23` "prune merged branches".** Owner call or lead chore.
   - Eleven merged branches are still on origin (`merge/fit`, `slice/content`, `slice/fit`, `task/ci-budget`, `task/datagram-ceiling`, `task/green-ci`, `task/green-ci-trim`, `task/identity-followups`, `task/input-stream-tidy`, `task/inputs-scenario-lost`, `task/suite-stamp`), and about 25 local ones.
   - Practice is the wrong side. The earlier C11 has grown from two branches to eleven.

### B. Plain doc errors: top-level docs and scripts

1. **`PILLARS.md:104-106`, `mise.toml:45`, `.github/workflows/ci.yml:56`** say CI "leaves out the software-drawn steps". CI runs them (`test.sh:49-50`); only its budget leaves them out (`budget.sh:101-102`). Docs wrong: write "CI's budget leaves out".
2. **`mise.toml:37`** says check is "run before every commit". Same claim as `PILLARS.md:75`, which the owner has ruled on (the hook is opt-in, CI is the gate). Fold it into that queued fix.
3. **`scripts/stamp-test.sh:3-4`** says the judgement "voids each run that does not count". An unmeasured run is left unjudged and exits 0 (`budget.sh:174-181`). Comment wrong: "voids each measured run that does not count, and leaves an unmeasured one unjudged".
4. **`mise-tasks/prerequisites.tsv:32`** gives Xvfb's reason as "renders headless screenshots". It is now also the suite's window steps (`env.sh:144`). Low.

### C. Plain doc errors: open units' docs

1. **Shared-world `PLAN.md:59`** (5b) says the slice "builds the content block and its footprint". The slice closed without it; `STATE.md:73` says so and B-H7WQF7SAJOMQ55JR is open. PLAN is wrong: move the clause to 5c or cite the item.
2. **`PLAN.md:137-138`** (11a) says "the character's position and kit survive a reconnect". `Kit` is an empty struct (`server/src/characters.rs:14-17`); items come in slice 10. PLAN is ahead of the code: say position now, the kit with slice 10.
3. **`PLAN.md:13`** still says slice 0 is "a spike under `spike/`"; the folder is deleted (D-D2ZAXHAV2YK3ZHCX). Low.
4. **`PLAN.md`** cites eight deleted backlog ids as origins (lines 19, 30, 37, 54, 80, 93, 111). Drop them or mark them as history; the dead-id scan in review-doc-fixes covers code only.
5. **Avatar `DESIGN.md:5-6`** names `core/src/content/{actors,body}.rs`. Main has `habitus.rs`. `STATE.md:45` still says the name "body" is "back with the owner"; it landed as habitus (D-X2RP3UPR2HQ62XAI).
6. **Avatar `DESIGN.md:38`** says "the single top-level `pack` cannot serve two packs". Main already names the pack per kind (`KindModel`, `core/src/content/actors.rs:33-40`). The premise is stale; the tagged doll form is still needed.
7. **Avatar `DESIGN.md:31-36,63,130-132,219-226`** still asks questions the owner answered (`STATE.md:45`): keep the doll, raise the eye height, the interim clips, pitch and action on the wire. Fold the calls in before task 1 starts.
8. **Avatar `DESIGN.md` line references have drifted**, so the last review's "current" no longer holds:
   - `table.rs:25` is now `:27`.
   - `table.rs:108` is now `:104`.
   - `table.rs:167` is now `:165`.
   - `table.rs:225` is now `:226`.
   - `compose.rs:14` is now `:15`.
   - `window_main.c:202-209` is now about `:206-215`.
   - Cue by symbol, as PILLARS asks.
9. **Avatar `STATE.md:42`** says "+3 B an actor"; `DESIGN.md:78` says +4 (34 B). `STATE.md:22` makes task 1 wait for slice/content, which has landed, and Next is empty.
10. **Suite-stamp `STATE.md:10`** (criterion 2) says a run is void when "the lock was not exclusive". The code leaves such a run unjudged, and voids one off powersave (`budget.sh:178-192`; the lead's calls A1 and A2). The criterion is wrong.
    - `STATE.md:42` (Next) still says "CI on the review fixes; then the lead's rob1 run"; both happened.
    - `STATE.md:65-67` has malformed `- [ ] - [ ]` Harvest lines.
    - The merged task is still in execute: no rob1 run has been judged yet, so PILLARS' "judged at each overarching review" has no first instance.
11. **Horde `STATE.md:9`** still says "instanced GPU skinning" against D-BRIC4XEFD4VCJ7SO's rigid bones. It was in part 2 of the last review and survived the sweep; a criterion is the owner's to change.
12. **B-2PRVVZVPUYUSL6TN and B-BCBM5NPZW5TPH7GH** name `content/client.json` and `content/ui.json`. The sources are now `content/local/*.libsonnet`. Low.

### D. Plain comment errors: core (comment wrong in each)

1. `core/src/content/mod.rs:3-4`: "a server running inside the client (single-player)". D-B55FU43Y54ZJ5EEM makes it a child process. Same stale idea as the queued C1.
2. `core/src/content/server.rs:155-157`: `max_subscriptions` is "at least one, its own". With the kept ring the least is nine.
3. `core/src/content/server.rs:436`: "257 by 257 chunks". With the ring it is 259 by 259; line 431 already counts the ring.
4. `core/src/content/client.rs:376`: "129 by 129 by 13". It is 131 by 131 by 13.
5. `core/src/content/client.rs:19-21`: `MAX_SLOTS` cites 14157 chunks, the view alone. A session holds 15925 with the ring; it still fits.
6. `core/src/content/server.rs:77`: `MAX_QUEUE_DEPTH` is bounded "for the same reason". The constant above it is now `MAX_CHARACTERS`, whose reason does not apply. State the reason.
7. `core/src/content/blocks.rs:76-77` and `tools/content/tests/identity.rs:2,47` speak of a "save" that does not exist. Add them to the queued B2.

### E. Plain comment errors: server

1. `server/src/sim.rs:1081`: "spawned together on the shipped world". `Builders::landed` loads the test set (`sim.rs:1093`, `server/src/block.rs:107-117`). Comment wrong.
2. `server/tests/scenarios/terrain.rs:38-39` and the message at `:58`: "every want past the centre's layer is refused". The server refuses by count, not by layer (`sim.rs:293-306`); the asserted 18 is right. Comment wrong.
3. `server/src/sim.rs:353-355`: overdue inputs "are replaced by it". One that carries a build keeps its place (`server/src/pilot.rs:93-101`). Comment incomplete.
4. `server/src/sim.rs:1425-1426`: seat 0 is "ahead of them in the order from seat 3". The order is 3…7, 0, 1, 2, so it comes between them. Low.
5. `server/src/pacer.rs:102`: "ten go out"; line 104 asserts eleven. Low.
6. `server/src/residency.rs:6-7` ("a tick never generates") now contradicts `sim.rs:462-465`, which says the desk's edits generate on the tick. This widens the queued F9.
7. `server/src/main.rs:140`: "cannot listen on" now also covers block table, worldgen and habitus faults (`server/src/server.rs:77-85`). This widens the queued F7.

### F. Plain comment errors: client and tools

1. `client/src/window_main.c:5-7`: "With --shot, 1 too when the visit failed or a shot did". Line 595 exits 1 on any failed shot, with or without `--shot`; `window-ui.sh` relies on that. Comment wrong.
2. `client/src/visit.h:47-48,54`: the `near_drawn` mark is "when it has drawn the near view". It fires when the near view is meshed (`visit.c:301-303`), and the headless client marks it too. Comment and field name wrong: rename to `near_meshed`.
3. `content/ui/types.luau:24-25`: "the stages where the game did not start". There is one stage now (`ui_view_model.h:28,39`).
4. `tools/assets/tests/pin.rs:1-2`: "the committed content". It reads the compiled base set from `MORK_OUT` and also compares packs (`tools/assets/src/pin.rs:95-108`).

### G. The queue held by task/review-doc-fixes: what changed

- **Moot, drop:**
  - C3: `AGENTS.md:23` now says "a review".
  - D1-D5: fixed by the records sweep.
  - D6: both units are closed.
  - D7: the item is deleted; its dangling cite is already in the task.
  - G3: `set_lines` is deleted.
  - G8: the 16 MiB sentence is now true; the shipped view is about 24 MiB of pages.
  - E21's `replica.rs:1176`: rewritten.
- **Changed:**
  - C11 has grown (A7 above).
  - F7 and F9 are wider (E6, E7 above).
  - B2 has two more sites (D7 above).
  - The four dead ids the task names are still there. `residency.rs:2` should cite B-ZD6EKICRGMLAYAMH and `allocation.rs:5` B-7YKVF46JR7RUJEPJ, which absorbed them.
- **Moved; the text is unchanged and still wrong:**

  | Finding | Now at |
  |---|---|
  | A4 | `core/src/net/server.rs:256-259` |
  | B3 | `server/src/server.rs:51-53` |
  | B4 | `capi/src/state.rs:469-470` |
  | B5 | `client/src/launch.h:52-53` |
  | E1 | `core/src/replica.rs:240` |
  | E2 | `core/src/session.rs:921-922` |
  | E4 | `core/src/protocol.rs:266-267`, `core/src/net/server.rs:86-87` |
  | E5 | `core/src/net/server.rs:220-222` |
  | E10 | `core/src/world/worldgen.rs:165` |
  | E11 | `core/src/world/light.rs:332` |
  | E12 | `core/src/movement.rs:324` |
  | E13 | `core/src/net/server.rs:98-99,139` |
  | E21 (two of its items) | `core/src/protocol.rs:107-108`, `core/src/content/habitus.rs:65` |
  | F1 | `capi/src/ffi.rs:427` |
  | F2 | `capi/src/ffi.rs:989-990` |
  | F4 | `capi/src/ffi.rs:880-882` |
  | F6 | `capi/src/state.rs:439` |
  | F8 | `server/src/residency.rs:553` |
  | F10 | `capi/src/ffi.rs:366-368` |
  | G9 | `content/ui/types.luau:56` |

- **Unmoved and still open:** the rest of B, C, E, F and G.

### Checked and holding

- `PILLARS.md:20-21` (content types, Jsonnet, `tools/content`) and `:35-36` (a mod states only what it changes: `content/lib/overlay.libsonnet` and the sets).
- Every content type denies unknown fields; there are no serde defaults.
- The stamp's header, `budget_judge`, `test.sh`'s header and `AGENTS.md:20` agree with each other and with the code on lock, governor, share and exit 3.
- The comments in `content/sets`, `content/packs` and `content/lib`, and each set's stated users.
- `tools/content`'s docs and `test-support/src/content.rs`.
- Avatar DESIGN's datagram figures: 1150 B, 37 actors at 30 B, 33 at 34 B, the assert of 31.
- No doc, script or comment names a removed `content/*.json`, `scripts/test-content*`, `content-variant` or `frame-far.sh`.
- Every record id cited in code resolves, except the eight already in the task.

