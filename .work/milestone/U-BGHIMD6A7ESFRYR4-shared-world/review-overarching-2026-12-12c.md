# Overarching review 44 (2026-12-12), range add377e9..b712a76b

Scope: the three counted merges, task/devtools-keys (dd177677), task/check-headroom (e0dd6526, closed 15fc3799) and task/roof-refetch (f6ac250b, closed b712a76b); review 43’s records merge (5d0233d0), the allocation hunter’s backlog item and the drive’s records. Read-only, from the supplied history, diffs, deleted units, standing records and suite reports, checked against the repository. No build, run or measurement by the reviewer.

**Findings: 2 Must, 3 Should, 3 Nit.**

## Findings

### 1. Must — Tool keys deliberately share bindings that the accepted key decision forbids

- **Check:** 1, 2 and 3.
- **Evidence:**
  - `D-UHPSJ722ZYLIDYK3:20–22,30` requires one table of key names and says “No two controls share a key”: every content key is checked together and against the walk’s and pointer’s held keys. `core/src/content/keys.rs:17–21` repeats the prohibition.
  - `core/src/content/client.rs:304–328,571–601,681–682` now has two validation paths. The second explicitly permits play bindings to overlap tool keys. The new test at `:950–989` accepts W, A, S, D and kit digits. The three reserved controls are listed independently at `:311–315` and `:576–580`.
  - `client/src/window_main.c:1026–1056`, `client/src/devtools_keys.c:19–56` and `client/src/devtools_keys_test.c:23–61,153–170` establish why the overlap works: the global keys precede the UI, the panel claims the tool press, and a repeat does not start the walk after closing.
  - Task/devtools-keys `STATE.md:10–11,20,55` records the owner’s requirement for a key per tool, live only while open, and the proposed overlap decision in Harvest. It does not record an amendment to D-UHPS.
- **Wrong side:** the implementation and the accepted decision disagree. The modal exception makes sense, but the owner’s request for individual keys does not by itself repeal the no-sharing rule. A reader following the decision would reject exactly the bindings the new test requires. Two lists of reserved controls also leave the exception liable to drift.
- **Disposition:** **owner call — recommended: accept the modal exception and amend D-UHPS.** Require uniqueness among simultaneously active bindings; a tool may share a walk or kit key because the panel takes its press instead, but not another tool’s, the panel’s, the debug text’s, the profile’s or Escape. Keep the existing single key-name table. Have the two validators obtain the reserved controls from one source and correct the held-key comment. Alternatively retain the blanket prohibition and remove the overlap from validation and its tests.

### 2. Must — The outbox question attributes the roof’s load to a normal desk tick

- **Check:** 1, 2 and 4.
- **Evidence:**
  - `B-AWEQFBBJFWFMBFGA:6–17` says a tick of 24 edits overflows a client’s outbox and asks whether its depth should hold that tick. The deleted roof Harvest repeats the premise (`review-44-deleted-units.md:149`).
  - `content/local/server.libsonnet:13,28` sets the outbox to 64 and the desk to 24 requests per tick. `server/tests/world.rs:817–819` starts the roof with `support::laying_desk`. `server/tests/support/mod.rs:1105–1125` doubles the desk’s cap and the batch submitted to it, not the outbox.
  - `server/src/sim.rs:621–622,761–789,1372–1379` caps requests, sends an edit to followers of its chunk and a height change to followers of its column, and counts a failed push. The roof’s chunks are outside the followed volume (`server/tests/world.rs:695–700,748–755,846–850`). `server/src/session.rs:301–305` drains the queue independently.
  - The deleted Evidence at `review-44-deleted-units.md:134,137` expressly distinguishes an aggregate drop count from proof of which messages were lost. `D-NQZOY45L24TQMRQ7:25` already chooses counted drops and digest repair when the outbox is full.
- **Wrong side:** the backlog’s premise and the closing summary, not the protocol. The observation is overflow under load with the roof’s accelerated desk. It does not establish that one ordinary tick’s edits exceed the configured outbox, or that adding room for one ordinary tick would prevent the observed loss. The distinction matters to a memory-per-seat decision.
- **Disposition:** **fix directly.** Retitle B-AWEQ “Owner call: should the outbox have more headroom for late network tasks?” Replace its Why with “The roof’s laying desk takes twice the base desk’s requests per tick. Under host load its run showed outbox drops beside column repairs. The aggregate drop counter does not say which datagrams were lost or how many ticks the network task was behind. D-NQZOY45L24TQMRQ7 specifies counted drops and digest repair. Whether more room per seat is worth less repair traffic is the owner’s capacity call.” Add to the project Log: “Correction to b712a76b: the roof observed overflow with the accelerated laying desk, not proof that one base desk tick overflows the outbox.” Leave the deleted state alone.

### 3. Should — Two other clean-link tests still require lossless datagram delivery

- **Check:** 1, 3 and 5.
- **Evidence:**
  - `L-WSVEY3N6VL7LSZIF:13–22` and `server/tests/world.rs:900–917` distinguish no injected impairment from reliable delivery. `D-X64KZJS6PXJEYSZI:19` makes versioned state authoritative and events a fast path; `D-NQZOY45L24TQMRQ7:25` allows outbox loss.
  - `server/tests/world.rs:283–289` uses no impairment, then asserts every edit arrived as an applied edit at every client and no chunk was refetched. At `:1631–1634` the dig scenario asserts no refetches because “nothing was lost”; its count at `:1610–1611` includes columns.
  - Both already check actual agreement with the server, at `:141–156,211–212,1542–1558`. Both kinds of edit use `send` at `server/src/sim.rs:773–789`.
- **Wrong side:** the two remaining tests’ delivery premises. They do not gain a reliable channel from sending less traffic than the roof. This is a contradiction with the new learning, not evidence that either test has already flaked. Their state-agreement checks are still meaningful.
- **Disposition:** **backlog — “Apply the clean-link delivery rule to the world edit and dig scenarios.”** Keep the state-agreement checks and distinguish delivery figures from invariants that loss cannot break.

### 4. Should — The devtools merge lacks the counted evidence required for its non-Rust test extension

- **Check:** 4 and 5.
- **Evidence:**
  - `AGENTS.md:140–144` and `D-4DCUEZRCVRYPM5K4:32` require a counted run before merging a unit that lengthens a non-Rust suite step, with its step lines in Evidence.
  - `client/src/devtools_keys_test.c:23–211`, `client/src/mouse_test.c:47–54` and `client/src/ui_test_main.c:939–1187,1641` add work to the existing C runners. The stale-list test at `ui_test_main.c:1110–1124` renders both a press and a release at every point of a screen sweep. `scripts/test.sh:161–169` runs those runners in linux and asan.
  - Task/devtools-keys `STATE.md:41–46` gives the build host’s explicitly unmeasured suite, not a counted run or step lines. The project Log at `:438` records the merge. The supplied counted run is of b712a76b, after it.
  - Review 43’s measured table at `review-overarching-2026-12-12b-suite-measured.md:21–29` gives ui asan 2 s; `review-44-suite-measured.md:173–177` gives 3 s. The rounded totals alone do not attribute that difference to the change.
- **Wrong side:** the merge evidence. This is a substantial addition to a non-Rust runner, not just a substitution of one key for another in the window scenario. The green Rust comparison cannot account for it. The later counted review run establishes that main fits, not that the pre-merge requirement was met.
- **Disposition:** **fix directly.** Add to task/devtools-keys Evidence: “No counted pre-merge suite run is recorded for the added unit-test and ui-test work. Review 44’s subsequent counted run of main b712a76b passed at 149 s of 151; unit linux 1 s, ui linux 1 s, unit asan 3 s, ui asan 3 s, window ui 30 s. This is post-merge evidence, not the pre-merge run AGENTS.md requires.” If a counted pre-merge record exists, use its actual step lines instead.

### 5. Should — The devtools parent still describes the pre-panel bindings and a different tool-list allocation

- **Check:** 1, 2 and 4.
- **Evidence:**
  - Slice/devtools `STATE.md:45,49,77` still says F12 is unbound and the tool list is sized by a capacity in client content, although it records the new key task. Its `DESIGN.md:5–6,14,17–19,52,66` describes the earlier input gate, a tool entry and view model without a key, immediate navigation focus, F12 unbound and the same content-sized list.
  - `content/local/client.libsonnet:23–26,59–63` binds F12 and F. `core/src/content/client.rs:519,546–558,571–601` owns the maximum and requires the key. `capi/src/settings.rs:44–47,70–75,228–240` exposes the fixed bound and key fields.
  - `client/src/ui_view_model.h:37–51`, `client/src/ui_host.c:44` and `client/src/ui_window.h:28,43` show fixed arrays in the view model and separate live input state. `client/src/ui_input.c:19–26,39–51` holds events from both play and ImGui while the open panel’s matching list is unavailable. `client/src/ui_window.c:572–583` disables the stale list and arbitrates the asks.
- **Wrong side:** the parent’s present-tense account and extension instructions. A modder following the entry description omits a required field. A developer following the memory description would look for a content capacity that does not size this table. Opening captures play immediately, but does not deliver navigation to an old list.
- **Disposition:** **fix directly.** Replace the unbound-F12 claims with “The base binds `controls.devtools_key` to F12; the other global bindings are checked at load.” Add “its key” after “its words” in the entry and view-model descriptions. Replace the first-key focus promise with “The live panel holds play input immediately; navigation reaches Dear ImGui only on a list built for the live panel state. A stale list is inert.” Replace the content-capacity clauses with “The view model holds a fixed tool array bounded by `MORK_MAX_DEVTOOLS`; content supplies the entries and their order.” Keep the proposed later modes distinct from the base’s current flight tool.

### 6. Nit — The roof’s supporting comment, inventory and learning reference still point at the old judgement

- **Check:** 1, 2 and 4.
- **Evidence:** `server/tests/support/mod.rs:1105–1111` still says the roof asserts that columns are not fetched again. Slice/test-shape `DESIGN.md:187` assigns the delivery counts **K**. `L-WSVEY3N6VL7LSZIF:7–8` points at the lossy test; `server/tests/world.rs:900–917,930–936` puts the changed judgement in the clean branch alone.
- **Wrong side:** the comment, the inventory’s disposition and the learning’s second reference. The reason for limiting the laying desk can remain historical without promising an assertion the suite no longer makes.
- **Disposition:** **fix directly.** Replace “(the roof asserts it does not)” with “(the clean roof now reports those repairs)”. In the inventory replace “counts **K**” with “delivery counts reported, not judged; applied deltas no greater than edits **K** (task/roof-refetch)”. Replace the learning’s second ref with `server/tests/world.rs#lay_and_lift`.

### 7. Nit — The earlier tracer hand-off records still say the demo restart is owed

- **Check:** 2 and 4.
- **Evidence:** `B-JDMRHNF6XDQ5YYTL:8–11` says neither tracer is in play and the server still runs its 2026-12-10 build. Task/devtools-tracer `STATE.md:54` waits for the restart. The project `STATE.md:418,438` records the earlier checkout holding both tracers and subsequently records devtools-keys on the demo server at d5d52d5a. Task/devtools-keys `STATE.md:20,39` records the owner’s earlier trial and the newer build in play.
- **Wrong side:** the backlog’s current status and the tracer’s cursor. The restart is recorded; the owner’s judgement of the revised keys, the milestone notes and the direction reviews are different obligations. Neither an earlier trial nor a restart approves the revised interaction.
- **Disposition:** **fix directly.** In B-JDMR replace the passage beginning “none is done” with “the project Log now records the demo server on d5d52d5a. The milestone notes and direction reviews remain owed under the standing rule.” In devtools-tracer Next replace “once the lead restarts it on a build that holds the merge” with “now on the build recorded in the project Log; the revised key interaction is awaiting play in task/devtools-keys”. Keep B-LZ2X’s invisible-tracer clause open.

### 8. Nit — Review 43’s host-path fix was only partly applied, and the paths recur

- **Check:** 4.
- **Evidence:** `AGENTS.md:24–26,62`; `B-XWANJNOWSNDY73G7:15–18`; task/zombie-hunt `STATE.md:28`; task/devtools-keys `STATE.md:39,43,45–46`; `review-44-deleted-units.md:122,126,134,137`. Review 43’s direct-fix commit fe7c2613 changed the recurrence note, not either task’s paths (`review-44-log.txt`, fe7c2613 file list).
- **Wrong side:** the records. The zombie path remains unchanged, the roof closed with its original absolute paths and additional ones, and the new key Evidence embeds a build-folder identity and host paths despite naming the shelf in Next.
- **Disposition:** **fix directly.** In zombie-hunt use “Logs: `$MORK_OUT/deploy/U-45X757YODQ7ARBVM-6d4421bec3/scenario-world/`.” In devtools-keys replace the shot prefixes with “on the shelf in `devtools-keys/`” and the log prefix with “in the build host’s scratch, ”, retaining the filenames and the denied set’s subfolder. Add to B-XWAN: “Review 44, finding 8: the seventh recurrence’s zombie and roof path edits were not applied; eighth recurrence in devtools-keys and the roof’s closing Evidence.” Leave deleted history alone.

## Ranks

- **D-6SOY4R5SXJMLFWWL is raised to structural.** The desk cap now binds more than the original edit-cost decision. `server/src/sim.rs:621–622` applies it to the shared desk; `server/src/desk.rs:202,376–398` covers perception under that cap; `server/tests/support/mod.rs:1082–1083,1105–1125` derives the laying desk and its batch from it; `server/tests/world.rs:649,685,1122–1124` uses it for the edit share, full tick and measured desk. The limits slice’s `STATE.md:65` also relies on it. Finding 2 illustrates the cost of treating these as unrelated limits.
- **D-BICKFKUA46XDTJ2L is raised to structural.** The recorded-mode and shell-opening contract is shared by the scripts, mise tasks and hooks, enforced centrally by `scripts/lint-shell.sh:1–52` and `scripts/check.sh:17`. The new fan-out depends on exactly that contract and `scripts/env.sh:204–223` for cleanup. Changing the shell or its failure semantics would now require coordinated work across those units, not a local lint adjustment.
- **D-RUITRHNFD63Y27BG is raised to structural.** The one release caller now carries the client variants, server, bundled world test and bundled harness (`scripts/build.sh:127–153`); the suite builds its variants through it (`scripts/test.sh:81–83`), while the checkout harness and content compiler run in the dev profile (`scripts/env.sh:119–126`, `scripts/content.sh:15`). D-4DCU and D-SW75 explicitly depend on this separation. It is no longer a local build-time fix.
- D-UHPS, D-XWZZ, D-3UEH, D-NQZO, D-X64K, D-XZPK, D-4DCU, D-WBK5, D-25NN and D-TKTN retain structural rank. D-UHPS’s scope is finding 1, not a rank change.
- Review 43’s four raises, D-4CXQ, D-EPAZ, D-WVI7 and D-POPK, are present. Their cited symbols still exist: `server/src/residency.rs:386,479`, `core/src/content/habitus.rs:9`, `core/src/protocol.rs:999`, `core/src/movement.rs:36`, `client/src/sky.h:57`, `client/src/terrain.c:154` and `core/src/content/view.rs:84`.
- No lowering or cornerstone move. The raises are the review’s under D-DIFJIZBEBYFBX2NZ; the lead applies them on main.

## Check 5: the suite against the rule

- **Measured and counted**, b712a76b: **149 s of 151**, passed, exclusive lock, 3.0% other CPU, powersave. Review 43 was 150 s. Rust remains 68 s. Measurement glue 9 against 10, prune builds 0 against 1, wall check 1 against 0, client linux 6 against 7, window ui 30 against 29, window play 4 against 5 and ui asan 3 against 2. The remaining counted steps are unchanged in the supplied tables.
- **CI**, f6ac250b, run 48930590087: passed, check **32 s of 60**, whole suite 134 s, not the measuring host’s judgement. Rust 910 tests against main’s 910, 234.3 test-seconds against the five-run median 239.7. Crowd 25.8 of 42.0 against 27.9; viewer 8.7 of 19.8 against 10.6. Both hold their targets. Neither exceeds the comparison’s median threshold.
- **Roof:** the clean test reads 7.4 s against 7.4; lossy 8.1 against 8.3. On the measuring host they read 7.7 and 8.2 respectively. The delivery change is not a new test. The allocation hunter’s existing test reads 26.4 against 26.5 on CI; that pass does not settle B-EF7R.
- **Range total:** one more running Rust test than review 43’s 909. The last merge’s comparison already has that test on main. No Rust test removed.

**Items 1 and 2 — additions and changed judgements:**

| Location | Change | Judgement |
|---|---|---|
| `core/src/content/client.rs:904–947` | Existing bounded-tool test now supplies keys, including distinct keys for duplicate-mechanism and invalid-id cases. | Correct layer, existing module fixture, no server. |
| `core/src/content/client.rs:950–989` | One new Rust test for key names, reserved keys, duplicates and overlap. | Correct layer, no server. Its overlap expectation needs finding 1’s ruling. |
| `client/src/devtools_keys_test.c:23–211` | New module checks for admission, overlap, rapid open/close, repeats, leaving the world, queue order, arbitration and overflow. | Existing unit runner, no display or server; tests the mechanism first. |
| `client/src/mouse_test.c:47–54` | Fresh and repeated pointer-release key, other key. | Existing module checks, no server. |
| `client/src/ui_test_main.c:327–333` | Each toggle must carry its own exact key and words. | Stronger existing check; swapped labels no longer pass. |
| `client/src/ui_test_main.c:907–1187,1641` | New input-gate test with rendered Luau screens, stale controls, persistent HUD and focus transitions. | Existing headless UI runner, no server. Its non-Rust work is finding 4. |
| `scripts/window-ui.sh:93–119,159–183` | Granted and denied visits use F instead of Down/Space; the shot names and checks follow those presses. | Reuses the existing visits, no additional server or scripted client. The headless navigation test remains at `ui_test_main.c:887–905`. |
| `server/tests/world.rs:900–917` | Three clean-roof delivery figures; applied deltas bounded above by edits instead of equality and zero refetches. | Correct change of judgement under D-XZPK. The shared roof phase still checks state, meshes and light. The other clean scenarios are finding 3. |

- **Item 3 — ledger:** `server/tests/servers.txt` unchanged. The two roof entries at `:98–99` and the measured scenario at `:105` already cover the changed phase. Its separate worlds still need the laying desk, followed volume and link conditions. No new independent setup or reason is owed. The measured ledger reports 94 listed tests, four with a reason.
- **Item 4:** no new wall-speed assertion. The key tests use event order and frames. The roof retains the settle guard and state predicates (`world.rs:793–813`), not a delivery deadline or rerun allowance.
- **Item 5:** the counted review run fits. The devtools pre-merge evidence is finding 4. The window script substitutes shorter key sequences; the new headless work is separate. Check-headroom changes a check step, not a counted suite step.
- **Item 6:** no new game-performance claim requiring a larger measured scenario. The roof reports in the existing shared phase (`world.rs:1041–1046`); CI check headroom is a development-cycle claim, not a game budget. The two fault plants and two CI check runs are recorded in `review-44-deleted-units.md:47–56`.

## Still open from earlier reviews

- **Review 43, finding 1:** recorded against existing B-DB445PHF25GQVI2G as a defect on main, not fixed. `server/src/actors.rs:72` still wraps by `INCARNATIONS`. The owner’s earlier server-handle decision stands.
- **Finding 2:** the staging wording of D-EXHB and D-KLDR is still with the owner, project `STATE.md:436–437`. Neither cornerstone changed. Main still authors the changed client content in Jsonnet.
- **Finding 3:** carried out. `L-5GIKIV5HAOJP4F54:15` now narrows the turn to where sky light reaches.
- **Finding 4:** carried out in substance. Slice/zombie `STATE.md:42,46,59,63` corrects stepping, lighting, the beam answer and the remaining work. The cursor is in “What remains” rather than Next, consistent with the parent’s open-child template. B-AKJY’s title and Why now distinguish the tracer from horde scale.
- **Finding 5:** recorded in B-7LO7ZD3YLI2XX7DA, not fixed. `server/tests/night.rs:520,547,556` still has its own tolerance and conflicting placement comment. B-EF7R65X3PEWMLXYO is a distinct observed allocation-test failure, cross-linked both ways. `server/tests/allocation.rs:475–485,557–559` already reads the shared arrival constant and kind’s expiry; the cause of the miss remains unproved.
- **Findings 6 and 7:** carried out. The fog correction is in project `STATE.md:435`; the first two preceding merge lines at `:431–432` now include their CI runs and counts.
- **Finding 8:** partial. B-XWAN records the seventh recurrence, but the requested path edits did not land. Finding 8 here covers the remaining and new occurrences.
- **Finding 9:** carried out. Task/join-split `STATE.md:38,55` qualifies the meshing tail; B-HKPR and B-XVMA have their Whys and B-HKPR’s stray prefix is gone.
- **Finding 10:** recorded in B-ZNKXW4GGOTHXLIS5, not fixed. The two departures remain at `server/tests/support/world.rs:437–447,466–473`.
- **Review 42, findings 1–3:** the previous corrections and rank raises stand; the host-path recurrence continues. **Finding 4:** the two newly deleted tasks have filled Scope and Context sections and no outstanding Next in their final states. The older deleted records remain historical.
- **Review 41, finding 1:** the fog learning correction completes that part; B-I3YO’s crown remains separate. **Finding 2:** the demo restart is now recorded; B-JDMR’s other obligations remain, and B-LZ2X’s invisible-tracer clause is still the owner’s. **Finding 3:** keep-rule stands. **Findings 4–8:** the earlier direct corrections stand; B-4KMG remains open.
- **Review 40, finding 2:** the non-Rust rule is settled; B-UMID’s automatic step comparison remains open. **Review 40, finding 4 and review 35, finding 5:** B-NRAV remains open. No successful main scenarios run, anchor or enabled daily timer is established by this range.
- **Review 35, findings 4 in part and 7:** B-BCBM remains open. **Review 33, finding 7:** B-THWL remains open and B-XWAN waits on it or narrowing of the rule.
- **Review 36, finding 4:** B-TTSV’s roof flake is addressed by f6ac250b and closed at b712a76b. The deleted Evidence records two sets of 20 passes beside the suite, including a run reporting drops and repairs. B-OR5T, B-NR6T, B-EMEV and B-DK4T remain open.
- **B-O7CS** (size backfill) and **B-HYBV** (evidence-run stamps) remain open.

## Holding

- **D-276Z:** no new sim or worldgen arithmetic, ordering or wall-clock input. The changed roof judgement reads counters after the existing settle events; the client’s keyboard queue does not enter the sim.
- **D-3POL:** the input mechanism is generic across listed tools. The base binding and words are content (`content/local/client.libsonnet:59–63`), and the label is formatted in `content/ui/base.luau:109–116`. No game-specific engine mechanism was added.
- **D-B55F:** a key produces the same tool ask as a rendered control, not a local grant or a second movement simulation (`client/src/devtools_keys.c:43–54,71–74`, `client/src/window_main.c:934–935,979`). The outstanding-transition issue is explicitly in task/devtools-keys Harvest, not a completed fix.
- **D-EXHB:** the content validation remains Rust’s; `capi/src/settings.rs:70–75,228–240,250–271` exports the bounded name and numeric code. C routes platform events and draws the UI. No new callback, unchecked incoming flag or second content parser.
- **D-KLDR and D-XWZZ:** `content/ui/types.luau:28–39`, `client/src/ui_script.c:204–217` and the base script agree on the key field. The script receives data, not a new authority or host function. Stale-list interactivity is a client host decision, captured for Harvest at task/devtools-keys `STATE.md:56`. The earlier TypeScript wording issue remains separate.
- **D-PSG4:** tool names, the list, mode admissions and pending asks have fixed storage (`client/src/devtools_keys.h:16–28`, `client/src/ui_view_model.h:37–51`). Queue overflow preserves earlier presses and is exercised at `devtools_keys_test.c:197–210`. No new growable runtime pool. The parent’s description of where the bound comes from is finding 5.
- **Shell:** D-BICK carries the file selection and lint contract. `scripts/lint-shell.sh:33–52,54–71` keeps the recorded-mode checks, source following and per-file result, printing reports in file order. `scripts/vendor.sh:39–50` also fans out per core, through `xargs -P`; it produces separate objects rather than ordered diagnostics. The difference in collection is justified. The change needs no separate decision for scheduling the same lint. B-LBW5 and B-3OA7 address distinct remaining serial steps (`scripts/lint-c.sh:42`, `scripts/check.sh:12–17`), neither claiming a measured saving.
- **Roof:** D-XZPK, D-NQZO and D-X64K carry the new judgement. `core/src/replica.rs:1271–1284,2020–2033` distinguishes applying a delta from repairing a gap. `server/src/sim.rs:1372–1379` counts failed pushes, not successful delivery. The learning’s central warning holds. The existing burst and steady budgets remain in `tools/harness/trials.json:38,42`; the new delivery figures are not those budgets.
- **Naming:** the changed join descriptions follow D-WBK5’s near-part and view-distance terminology. The devtools path keeps tool, mechanism, movement mode and denial distinct. The `--ui-clicks` alphanumeric syntax is a scripted event input, not a second table for loading content bindings.
- **Cadence:** project `STATE.md:438–440` has the three correct counts since add377e9, commits and CI runs. The third triggers this review. The review-43 records merge at `:437` correctly carries no count; it has no CI run, the unresolved B-LZ2X question, not another counted merge. No direct lead commit in the supplied range adds a fourth merge.
- **Unit ownership:** both deleted states name slice/test-shape as parent (`review-44-deleted-units.md:16,95`). The check-headroom closure is logged on the project, but the task was not a direct child of the project. Both closing Harvest sections account for performance and identify the remaining work.

## Not checked

- No build, test, deploy, measurement, git command or inspection of the running demo server.
- No independent verification of CI artifacts, external owner sheets, raw delivery logs, shelf contents, size records or the daily service. The supplied suite and deleted-unit evidence are the basis for the figures.
- No owner judgement of shots, feel or play. No inference that the revised keys, flight or pursuit are approved.
- No verification of off-main work, including the TypeScript port, zombie base-content fix or beam probes.
- No general bug hunt, performance pass, redesign or audit of unrelated historical decision references.

## Calls for the owner

- **Recommended: accept the modal binding exception in finding 1.** Keep uniqueness wherever bindings can act together; permit tool/play overlap only behind the live panel gate. Alternatively enforce D-UHPS’s existing blanket rule.
- **Recommended: retain the current counted-drop and digest-repair policy and capacity for now, B-AWEQ.** The accelerated roof establishes overflow under load, not a shortfall for a base desk tick. Consider more room per seat only against evidence of the repair traffic it would avoid. Correct finding 2’s premise before presenting the choice.
- **Already open, review 43 finding 2:** authorize the two staging corrections now rather than have D-EXHB and D-KLDR describe TypeScript authoring as already merged. No change to either cornerstone’s substance.
- **Already open, B-LZ2X:** keep the recommendation that records-only merges log “(records)” and owe neither CI nor a size line. Settle the invisible-tracer hand-off clause separately; the remaining hand-offs stand meanwhile.
- **Still the owner’s:** the daily scenarios timer and anchor, devtools-tracer and the revised keys’ look and feel, avatar’s feel and zombie pursuit in play when available. No approval inferred.

The server’s generational actor handle remains an existing owner decision, not a new scope call. The shell scheduling and clean-roof test judgement require no new owner decision.