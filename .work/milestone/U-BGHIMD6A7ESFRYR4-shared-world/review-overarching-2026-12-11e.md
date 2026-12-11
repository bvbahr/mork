# Overarching review 39 (2026-12-11), range 3a8cfb16..1b5fd1c1

Scope:
- the counted merges task/first-frame (00d9ffc7), task/size-trend (f6a99a69) and task/devtools-tracer's server and core half (6d0b76bf);
- slice/perf-hud's close (497b654c), which landed after the third;
- task/review-38-fixes (b8acd1b8);
- the designs of slice/terrain-cull (with task/sector-cull opened) and slice/ts-content;
- the records around them, D-WCWESEXMPEBP7WGG (the owner's move of content to TypeScript) and D-L3PMIK2JVZ4MX2IP among them.

The review ran through pi (anthropic/claude-fable-5-2) on a brief that carried the range as files: the log, the code diff, the records diff (less review 38's report and perf-hud's per-task reviews), PILLARS.md, AGENTS.md, the six cornerstones, review 38's report and both suite runs below. pi read all of these in full, skimming only the closed units' deleted documents. It also read in full D-CBCY, D-4YGM, D-WCWE, D-TKTN, L-LV4X, B-4PXZ, B-DK4T and B-DB44, and the project Log from line 370.

The review itself is read-only. Check 5's two runs of 1b5fd1c1 were taken for it by the lead's worker:
- a suite run on the build host, unmeasured, held against main's CI (`review-overarching-2026-12-11e-suite-times.md`);
- the counted run on the measuring host (`review-overarching-2026-12-11e-suite-measured.md`).

Each finding below was checked against the files by the lead's worker; none was dropped (see "Verification" at the end).

**Findings: 0 Must, 5 Should, 5 Nit.**

## Findings

### 1. Should — The merged half of devtools-tracer changed the actor record without the decision L-LV4X asks for, and its code cites two records for rules they do not hold
- **Check:** 1.
- **Evidence:**
  - `L-LV4XWVD3MPHJB3NI:15`: "The next actor field cannot be a re-pin: it needs a decision first, among a smaller field elsewhere, a second datagram, or a lower floor."
  - The range took "a smaller field elsewhere".
    - The mode has two bits of the flags byte (`core/src/protocol.rs:993-994`, `MODE_SHIFT` 1 and `MODE_BITS` 2).
    - `INCARNATIONS` (`:999`) fell from 128 to 32.
    - The flags byte's comment cites only the learning.
  - devtools-tracer `STATE.md`, Log: "the mode-bits decision is the lead's to record at merge". The half merged as 6d0b76bf. The decision is still an unticked Harvest line, and no such decision is among the range's fourteen.
  - Two code comments cite D-WBK5 for "a mode not admitted is denied": `server/src/devtools.rs:3` and `core/src/protocol.rs:1708`. `D-WBK5FRXWG7ZVCJJW:76`'s verb list says only "a build is denied (`build::Denied`)".
  - `Message::Input`'s doc (`protocol.rs:496-500`) cites D-TKTN for the optional mode. Two mismatches:
    - `D-TKTNTXRXZDPJEZTA`'s Decision speaks of the hand only.
    - Its second bullet (a bound judged in the session's input reader) is not how a mode is judged: the sim denies it (`server/src/sim.rs#step_player`).
  - `B-DB445PHF25GQVI2G:8` rests on "an incarnation that wraps within a few bits". The wrap is now four times nearer, and the item does not say so.
- **Wrong side:** the records.
  - The code is reviewed and coherent, and the task's own Log said when the record was due.
  - The task staying open does not cover the gap: the wire is on main, and these records are main's.
- **Disposition:** fix directly.
  - Record the decision from the Harvest line. Text: "The movement mode rides in two bits of the actor's flags byte, not a byte of its own, as the actor record is at the datagram's limit (L-LV4XWVD3MPHJB3NI). The incarnation is five bits: 32 incarnations of an id told apart. The mode bits hold four modes; a fifth needs this decision again." Refs: `core/src/protocol.rs#INCARNATIONS`, `core/src/movement.rs#MorkMovementMode`. Tick the Harvest line.
  - D-WBK5 `:76` becomes: "…a join is declined; a build is denied (`build::Denied`), and so is a movement mode the server does not admit (`MorkModeAdmission`, `ServerStats::modes_denied`)."
  - D-TKTN's Consequences gain: "A movement mode travels the same way, sent only when chosen (`Message::Input`'s `mode`). The wire refuses a mode it does not name, and the sim, not the session's reader, denies one the server does not admit."
  - B-DB44 gains a note: "The wire's incarnation is five bits since task/devtools-tracer (32 of an id told apart, was 128)."

### 2. Should — The owner ruled the first-frame budget 0.5 s; the decision, the judged budget and a backlog item still say 3 s, and the item carrying the change reads as an open owner call
- **Check:** 1 and 2.
- **Evidence:**
  - Project `STATE.md:392`: "the owner answered the devtools sheet (… first frame 0.5 s with sokol's span a figure)".
  - `D-CBCY4M2MH23FPM7A:33`, edited in range: "client to its first frame within 3 s of its own work".
  - `tools/harness/trials.json:18`: `{ "kpi": "first-frame", "limit_us": 3000000, … }`.
  - B-GFEC's Drawn note, edited in range: "first frame 3 s of the client's own work".
  - `B-4PXZ2KU6M54RGPJO` is titled "Owner call: the first-frame budget's number…".
    - Its last note says the ruling is made and "What remains is the change".
    - It names "D-CBCY4M2MH23FPM7A's Consequences", but the number is in that decision's Decision.
- **Wrong side:** the records and `trials.json`, which lag the ruling.
  - Nothing fails today: 0.10 to 0.11 s passes under either number.
  - But a scenario run judges a budget the owner has replaced, and a backlog reader takes B-4PXZ for a question.
- **Disposition:**
  - Fix directly: B-4PXZ's title becomes "Apply the owner's first-frame ruling: 0.5 s on the client's own span, sokol's span a figure of its own", and its "Consequences" becomes "Decision (the Startup and join bullet)".
  - The change itself is one small unit the owner asked for, in one commit, so the decision and the budget it cites never disagree:
    - `trials.json`'s limit;
    - the sokol-span figure;
    - D-CBCY `:33`;
    - B-GFEC's note.

### 3. Should — D-WCWE states the move to TypeScript as the present; the code, PILLARS and the accepted D-4YGM say Jsonnet
- **Check:** 1 and 2; PILLARS Zero drift. Same shape as review 38's finding 1.
- **Evidence:**
  - `D-WCWESEXMPEBP7WGG`, Decision: "Mork's content is designed and built as TypeScript modules… Jsonnet is removed: its sources, its evaluator and the compile path through it." Its refs (`content`, `tools/content`, `scripts/content.sh`) hold none of this.
  - PILLARS, "Content holds the values": "the files are Jsonnet under `content/`".
  - D-4YGM, accepted and structural: "A repo tool compiles Jsonnet to JSON".
  - The range itself writes Jsonnet after the direction: `content/local/server.libsonnet`, `content/packs/mork.body.libsonnet`, `content/packs/mork.test.libsonnet`.
  - slice/ts-content is in initialize, waiting on six owner calls.
- **Wrong side:** the decision's tense. An agent matching its `read_if` ("you add or change a content set, pack or overlay") is told Jsonnet is gone, while every set is Jsonnet.
- **Disposition:** fix directly. The Decision's first two sentences become: "Mork's content moves to TypeScript modules that a build step compiles to JSON; the game, server and client alike, reads only that JSON, as before. Once slice/ts-content (U-JR35TPL2BSYVAEPD) lands, Jsonnet is removed: its sources, its evaluator and the compile path through it. Until then D-4YGMDV6C6WHJW46H holds and content is written in Jsonnet." The Consequences' "becomes" then reads true.

### 4. Should — ts-content's design puts JavaScript held to no static analysis on every content compile, and PILLARS and the owner's sheet are silent on it
- **Check:** 4 (the design against PILLARS).
- **Evidence:**
  - ts-content `DESIGN.md:144`: "The evaluator itself is plain JavaScript, typed by nothing, as `tools/fixtures/*.mjs` is today. Typing it would need `@types/node`, an npm package beyond typescript, so the evaluator is held by these tests and by tools/content's others."
  - PILLARS, Static analysis: "What each language is held to is configured, not described: Rust… C… shell…". JavaScript is not among them, and no lint in `mise-tasks`, `scripts` or CI names a `.mjs` file.
  - Section 5's "Names to update" adds TypeScript to that paragraph, not JavaScript.
  - Owner call 6 lists the departures from skelly's tooling, but not this one.
- **Wrong side:** the design, at the cheapest moment.
  - The design gives its reason, so the choice is not careless.
  - But it is a language exempted from a pillar. The decision is left in a design that is deleted at close, and the sheet does not carry it.
  - The gap is older (four `.mjs` files under `tools/fixtures`), but those only make test fixtures. `evaluate.mjs` makes every build's content and carries the purity denials.
- **Disposition:** fix directly in the design. Owner call 6 gains a line, "the evaluator stays plain JavaScript, checked by `<the step chosen>`, or stated in PILLARS as outside static analysis with the reason". The choice is the design's to recommend; the pillar must not stay silent.

### 5. Should — The counted suite run rose 6 s to 136 of 151, and nothing kept says where
- **Check:** 5; PILLARS "The cycle stays lean".
- **Evidence:**
  - `review-overarching-2026-12-11e-suite-measured.md`: 136 s, 3.5 % other CPU, powersave, lock held.
  - Earlier counted runs: 130 s (3a8cfb16), 132 s (33816538) and 131 s (3def85ec, project `STATE.md:378`). Their files hold totals only, so no step compares.
  - Known growth in range:
    - the walk scenario's flight phase, +3.0 s (`walk::a_player_stands_where_it_spawns_walks_and_is_stopped_by_a_wall`, 6.6 s against main's 3.6, in the suite-times file);
    - `measure-test.sh`'s size-trend block: `sizes.sh` calls over a git repository and tars, with the glue step at 8 s on the measuring host.
  - The margin is 15 s. Both open designs add to the suite: ts-content starts Node in each tools/content test, and terrain-cull adds a unit test and a seam walk.
- **Wrong side:** the practice, until this review. This review's measured file keeps the steps, which closes the gap going forward.
- **Disposition:** backlog, "Read review 39's 6 s by step".
  - Take one `mise run suite-measure 3a8cfb16` and file its step lines beside review 38's, compared with this run's table.
  - If the glue step or the Rust step carries the rise, the owning unit gets a note.
  - No budget change is proposed.

### 6. Nit — B-3ODH, added in range, duplicates B-DK4T
- **Check:** 2.
- **Evidence:**
  - `B-DK4TGFGXNF4FHYD2`: "measure-test's bundle case gives bundle.sh a fixed 10 s to reach its wait" (failed at load 31).
  - `B-3ODHKTMTDUC3GSKY`: "measure-test's bundle-wait case waits through waitfor, not a fixed 10 s poll" (failed at load 17, task/size-trend).
- **Wrong side:** the newer record.
- **Disposition:** fix directly: drop B-3ODH. B-DK4T gains "Failed again at load 17 in task/size-trend. Wait on bundle.sh's wait line through waitfor, with no fixed window."

### 7. Nit — Build-host paths and a host's name in unit documents, for the third review running
- **Check:** 4; AGENTS.md Drive (what names the host lives in `CLAUDE.local.md`); reviews 37 (finding 8) and 38 (finding 9).
- **Evidence:**
  - limits `STATE.md:32` and `:51`, both edited in range, give `/scratch/agent1/mork/U-X5SCOV2KF2G6VDXU/turd1/trials` and its parent folder, the owner's desktop named by its host name.
  - ts-content `DESIGN.md:155`: "under `/scratch/agent1/mork/U-JR35TPL2BSYVAEPD-compare/{jsonnet,ts}`".
  - Out of range but the same shape: beam `STATE.md:46`, `:53` and `:65` (`gpc21:/scratch/…`).
  - terrain-cull's design does it right: "the unit's scratch folder, named after U-CK4FWCSFXCHETKT3".
- **Wrong side:** the unit records.
- **Disposition:**
  - Fix directly:
    - limits `:32` and `:51` become "the owner's desktop's results, unpacked in the unit's scratch folder on the build host (`owner-desktop/trials`)";
    - ts-content `:155` becomes "under the unit's scratch folder on the build host (`compare/jsonnet`, `compare/ts`)";
    - beam's three lines likewise.
  - Backlog, "check: a unit document names no host path or host", since three hand fixes did not hold. It waits under the pull rule unless the lead counts it a defect on main.

### 8. Nit — slice/devtools' PLAN and DESIGN still read as before the owner answered, and ts-content asks again what devtools records as ruled
- **Check:** 4; PILLARS Zero drift ("replace superseded text; do not append amendments").
- **Evidence:**
  - devtools `PLAN.md:4`, "[ ] The owner's sheet answered… DESIGN.md and the criteria follow each ruling", is unticked. `STATE.md:76` logs every answer.
  - devtools `DESIGN.md:12`, `:30` and `:41` still head their sections "(the owner's call, sheet question …)". `:13`, `:35` and `:46` still say "Recommended:".
  - devtools `DESIGN.md:35` and `PLAN.md:17` name `content/sets/playtest.jsonnet`. `STATE.md:76` appends "not as DESIGN's playtest.jsonnet" rather than changing them.
  - ts-content `DESIGN.md:184` and owner call 2's second bullet ask whether devtools' playtest task waits for the port. devtools `STATE.md:76` says the owner already directed that it is written in TypeScript.
- **Wrong side:** devtools' PLAN and DESIGN, and ts-content's call 2, second bullet.
- **Disposition:** fix directly.
  - Tick `PLAN.md:4`.
  - The three DESIGN headings lose their parentheses, and each "Recommended:" becomes "Chosen (the owner, drive-calls/2026-12-11-devtools):".
  - In both files, `playtest.jsonnet` becomes "the playtest set, `content/sets/playtest.content.ts`, written after slice/ts-content's port". `STATE.md:76` loses its last clause.
  - ts-content's call 2 keeps only the port's timing. Section 6 says "written after the port (the owner, 2026-12-11)". This is the lead's to apply to the sheet's record too, so the owner is not asked again.

### 9. Nit — slice/avatar still points its startup gap at B-PYQW, dropped in range, and the per-file parse attribution it held was dropped with it
- **Check:** 2.
- **Evidence:**
  - avatar `STATE.md:58`: "Existing startup/per-file attribution gap owned by doll-mesh and B-PYQWHCN7EXOY4HQR".
  - avatar `PLAN.md:7`: "startup gap remains in B-PYQWHCN7EXOY4HQR".
  - B-PYQW was dropped at d222d3e1 ("the wake is out of the first-frame budget"). Its last note held doll-load's "remaining motions-file parse-time attribution", which no record carries now.
  - task/first-frame's split timed content's seed, footprint and load as marks of their own, 24.0 to 25.0 ms (the records diff, first-frame `STATE.md`).
- **Wrong side:** avatar's records, and the drop, which carried one note nowhere.
- **Disposition:**
  - Fix directly: both lines become "the startup gap closed with task/first-frame: content's load is its own launch marks, and the GPU's wake is in no budget (D-CBCY4M2MH23FPM7A)".
  - If the per-file parse attribution is still wanted, it needs a backlog item of its own; else avatar's line says it was dropped.

### 10. Nit — What a `.work/`-only merge owes is written for the count alone
- **Check:** 4; AGENTS.md Drive, cadence and integrate.
- **Evidence:**
  - Cadence: "each merge logs its CI run on the project unit… so a line missing either reads as incomplete".
  - Project `STATE.md:384`, `:389` and `:396` (the devtools, terrain-cull and ts-content designs) say "merged (records)" and give no run.
  - Integrate: "at the merge commit… `mise run sizes` records its bundle's sizes", with no exemption.
  - `B-O7CSWEY2JLO2SPXX` lists f34d5ee5 as owing a size line. That commit changes only `.work/` and is not a merge.
- **Wrong side:** the rule is short a clause in two places. The practice is sensible for the CI run, and undecided for the sizes.
- **Disposition:** owner call 1.

## Ranks
- **Raised to structural by this review:**
  - **D-TKTNTXRXZDPJEZTA.** task/hand made it, and three units now lean on its one input shape:
    - the mode travels by it (`Message::Input`, `pilot.rs`, the C API's nullable `mode`);
    - slice/devtools' design rests noclip's mode on it.
  - **D-UHPSJ722ZYLIDYK3** (changed in range). Three sets of keys rest on its one load-time clash check:
    - the kit keys (night);
    - F3 and F9 (perf-hud, its Consequences rewritten in range);
    - `controls.devtools_key` (devtools' design).
- **Stay as they are:**
  - **D-IQJ6MADYRW2U22CP, D-VAAD24RDEIIVB3Y6:** structural from birth, which fits.
    - The text, the profile and the summaries share the rows.
    - test-support and the client share mork-heap, and B-HFQL builds on it.
  - **D-WCWESEXMPEBP7WGG:** structural, which fits. Its clash with two cornerstones' wording is the owner's (see Calls).
  - **D-CBCY4M2MH23FPM7A, D-V5L3RY3OGNJDL3DT, D-WBK5FRXWG7ZVCJJW:** already structural.
  - **D-KYQJMLQT7PWN4AUQ, D-L3PMIK2JVZ4MX2IP:** local. AGENTS.md's integrate bullet cites D-KYQJ, but each is one mechanism of one unit, and overturning it edits that bullet and one script.
  - **D-ECQHIVSISCPWTPCY:** local, unchanged in substance.
  - **The ten other perf-hud decisions** (D-3VDU, D-57S2, D-5QPE, D-A3HB, D-I5GS, D-LW2O, D-NCJS, D-PIAE, D-XVWX, D-ZLBC): local, each one mechanism of the slice. D-57S2 is the one to watch: B-XOH6 and D-ZLBC already cite it.
- No cornerstone move is proposed by this review.

## Check 5: the suite against the rule
- **Times.**
  - Measured and counted: 136 s of 151 (finding 5). The steps are in `…11e-suite-measured.md`: Rust tests 59 s, window ui 30, window without assets 14, glue 8.
  - Build host, unmeasured: 84 s, passed.
  - 849 tests against main's 838; 209.8 test-seconds against main's 205.5.
  - crowd 21.5 s of its 42.0 target; viewer 8.3 s of 19.8.
  - `walk::a_player_stands_where_it_spawns_walks_and_is_stopped_by_a_wall` rose from 3.6 to 6.6 s. That is the flight phase's ticks at the sim's real rate (about 80 at 30 Hz), so it holds on any host.
  - The two lossy-link tests read 11.3 s against 6.7, and 6.9 against 5.1. The range changed neither (one `MoveInput` literal in `world.rs`), so this is the loaded build host. Review 37 closed them near 5.5 s; they are worth a look on the next quiet run.
- **The file's baseline is not review 38's.** Main's newest CI run already holds first-frame and size-trend, so "added 11" is devtools-tracer alone. The range added 19 tests (830 to 849) and removed none.
- **Tests added, all in their own module and with no server (item 1):**
  - `tools/harness/src/trial/logs.rs`: `the_first_frame_is_the_clients_own_span_with_the_gpus_wake_left_out`.
  - `tools/harness/src/scenarios/mod.rs`: `a_first_frame_holds_however_long_the_gpu_takes_to_wake`.
  - `tools/harness/src/sizes.rs`, six tests: the ELF debug read, a bundle's line, a results line, a bundle that is no commit's, once per key, megabytes. They write files under the test's work folder.
  - `core/src/movement.rs`, four flier tests; `the_same_steps_give_the_same_state` was extended to a flier.
  - `core/src/protocol.rs`, three wire tests.
  - `core/src/content/actors/tests.rs` and `core/src/content/server.rs`, one each.
  - `server/src/devtools.rs` and `server/src/pilot.rs`, one each.
  - Extended rather than joined:
    - `capi/src/remotes/tests.rs`'s step-lag helper;
    - `capi/tests/c_api.rs`'s C-checks test;
    - `core/src/content/mod.rs`'s habitus bounds;
    - `server/src/characters.rs`'s re-entry test.
- **Tests that start a server:** none new. Flight's grant and denial extend two listed walk scenarios, which is item 2:
  - `fly_under_a_ceiling_and_land` is a phase of the wall test;
  - the same-inputs test runs under `DevtoolsGrant::Nobody`.
- **Shell.** `measure-test.sh` gains the size-trend block, on a shelf of its own (a git repository with no origin) and with `MORK_SIZES_STORE` set, so no call reaches `dert shelf`. It starts no server.
- **Wall time.** No new assertion on it (item 4).
- **Ledger.** `server/tests/servers.txt` gained no entry: its diff over the range is empty. The suite's ledger step reads 94 listed, 4 with a reason.
- **Item 6.**
  - first-frame's claim rests on three `scenarios` runs at 3b6baa8a and on tests over that run's recorded marks.
  - size-trend's cost is hand-timed on the build host and marked so.
  - devtools-tracer's `perf:` line says nothing was measured and names the gap; the task is open.

## Still open from earlier reviews
- **Review 38:** findings 1 to 10 and owner call 1 are carried out, confirmed in the files:
  - Finding 1: D-KYQJ's Consequences and refs; AGENTS.md's integrate bullet.
  - Finding 2: L-VCVF's title, queue bullet and last line; L-O4XV; B-6XLF's note; limits' Plan names B-PHRG.
  - Finding 3: project `STATE.md:381` has its run, the cadence bullet gives the line's form, and B-PVB2 is gone.
  - Finding 4: the counted run is filed, and this review carried its own.
  - Finding 5: devtools' Context names the five records.
  - Findings 6 and 7: B-TFJJ, B-NDUF and D-ECQH; `frames.sh`'s header and D-V5L3's Decision.
  - Finding 8: now a note on B-BCBM, which is itself still open.
  - Findings 9 and 10: perf-hud's record (since deleted) and limits' Evidence. Finding 9's shape recurs as finding 7.
- **Reviews 37 and 38 on first-frame:** D-CBCY's "wake started at launch" clause is replaced. The number is finding 2.
- **Review 35, finding 5** (no anchor pinned, no daily timer): no change in range; project `STATE.md:346` is the last word. It now matters more:
  - terrain-cull's design makes main's daily run its last confirmation;
  - its STATE counts a breach against the daily cap;
  - neither exists until the timer is enabled and an anchor pinned.
- **Review 35, finding 4 (in part) and finding 7:** unchanged; B-BCBM is open.
- **Review 33, finding 7:** B-THWL is open. Edits in range kept "rob1" in B-GFEC's title and L-QJRS's title. D-CBCY's new sentence uses "the reference machine" beside its older "rob1" lines.
- **Review 36, finding 4:** B-TTSV, B-OR5T, B-NR6T, B-EMEV and B-DK4T are all still open; B-DK4T gained a duplicate (finding 6).

## Holding
- **Flight against the cornerstones:**
  - **D-276Z:**
    - `movement.rs`'s fly branch is plain f32 through the existing `approach` and `wanted_velocity`, in a fixed axis order, with no clock.
    - The mode is part of `ActorState`, and the determinism test steps a flier.
  - **D-B55F:**
    - The client only asks (`Message::Input`'s `mode`).
    - `sim.rs#step_player` admits or denies, and counts each denial (`modes_denied`).
    - The welcome gives each mode's admission with its reason.
    - A character re-enters walking.
  - **D-EXHB and PILLARS' C API contract:**
    - The mode steps once, in the core.
    - `mork_core_send_input` takes `descend` as a byte and `mode` as a nullable `u32`, each a `BadArgument` when wrong, tested from C's side in `c_api.rs`.
    - `MORK_MOVEMENT_MODES` is held to the core's by a const assert.
  - **D-PSG4:** nothing new allocates.
    - The mode is in a `Copy` state, and the admissions are a fixed array.
    - The count is one atomic.
    - Both allocation tests ran in the suite.
  - **D-3POL:**
    - The engine's words are `Walk`, `Fly`, `MorkFlight` and `descend`.
    - Which kinds fly is content (`flight` in `mork.body.libsonnet`), as is who is granted (`devtools.grant`).
  - **To watch (not a finding):** which modes are a developer tool's is code (`server/src/devtools.rs#admission`). The design's noclip and admins tasks are where to keep that general.
- **Content holds the values:**
  - Flight's speeds are content, bounded at load.
  - An unknown key or grant is refused.
  - The habitus's identity hashes the flight.
- **devtools' design matches the half built:**
  - an unknown mode fails decode;
  - a mode not admitted is denied, and the client keeps its connection;
  - the welcome carries the admissions;
  - the mode is in the snapshot.
- **first-frame:**
  - `Kpi::FirstFrame` reads `own_first_frame`, and the whole span stays a reported figure.
  - D-CBCY's ref resolves.
  - `scenarios.sh`, `env.sh#gpu_power` and `window_main.c`'s comments say what the code does.
- **size-trend:**
  - D-KYQJ's and D-L3PM's refs resolve.
  - One writer appends under a lock.
  - The key is a bundle by commit, and a results archive by commit, host and trials.
  - Lines are read by ancestry and the first of a key, said alike in `sizes.rs`, `sizes.sh` and AGENTS.md.
  - The store's two ways of being found are B-MXZF, the owner's.
- **perf-hud's twelve decisions:** every ref symbol resolves.
- **L-HG74:** `client/src/terrain.c#list_seen` exists, and sector-cull's plan lists the records whose refs will move.
- **terrain-cull's design:**
  - every table is sized from the session spec (D-PSG4);
  - the grouping is in the core;
  - `SECTOR_CHUNKS` is argued as a limit of the mechanism;
  - the seam test extends a listed scenario;
  - "sector" is in D-WBK5.
- **ts-content against D-KLDR and PILLARS' content sections:**
  - What reaches the sim stays compiled JSON, validated by the core in Rust, and no evaluator runs in a peer.
  - Generated JSON stays uncommitted.
  - An overlay still states only what it changes.
  - Hand-written schema types are rejected.
  - The cornerstones' Jsonnet wording goes to the owner as its call 5.
- **The Log:** each code merge in range carries its CI run, and the counted ones their count (`:387`, `:390`, `:393`). perf-hud landed as "merge 4", one past due, and says so (`:395`). The count restarts at this review.
- **Backlog removals are right:** B-CTMK (now slice/terrain-cull), B-PVB2, and B-PYQW (apart from finding 9).

## Not checked
- CI's runs themselves, the sheets and the dert shelf.
- Whether the merges after f6a99a69 have lines in the size trend.
- task/review-38-fixes' final STATE, made and deleted in range, and so its `perf:` line.
- The closed units' final documents, beyond what the diff's deletions and closing commits quote.
- beam, join-split, night, avatar and test-shape beyond the lines cited; the milestone's PLAN.
- Whether `client/src/walk.c`'s wait for a grounded player meets a flier. That is the client half's.
- `scripts/suite-times.sh` and `.config/test-targets.txt` beyond their output.
- D-6QHJ, D-PEN2 and the decisions not named above.

## Calls for the owner
1. **What does a merge that changes only `.work/` owe, besides no count?**
   - **Recommended: nothing more.**
     - It dispatches no CI run, and its line says "(records)" where the run would stand.
     - It records no sizes, as its code and content are its parent's.
     - The cadence and integrate bullets each gain the clause, and B-O7CS drops f34d5ee5.
     - This matches the three design merges in range and the daily run's existing skip.
   - The alternative is that it owes a CI run and a size line like any merge. That costs a run and a bundle build for a diff neither reads.

Already out and still open:
- **slice/ts-content's six calls** (drive-calls/2026-12-11-ts-content):
  - On call 5, this review agrees the wording must move with the port. D-KLDR's "Jsonnet compiled to JSON for data" and D-EXHB's "native jrsonnet" would contradict the code the day the port lands, and D-WCWE already contradicts them in words. The change is to wording only: nothing in the design moves a cornerstone's substance.
  - Call 2's second half is already answered (finding 8).
  - Call 6 should carry finding 4's line.
- **B-MXZF** (`needs: owner`): one way to find a store on the shelf.
- **task/beam's sheet** (drive-calls/2026-12-11-beam-measured).
- **join-split's "playable" moment** and **avatar's feel**, as before.

No longer the owner's:
- the limits trials, which have run and are held, and now wait on the reference machine's rerun;
- terrain-cull, which is ruled and scoped;
- the first-frame number, which is ruled; finding 2 applies it.

No settled call was found not to fit.

## Verification
Every finding was checked against the files after pi's run. None was dropped. Four were adjusted:
- **Finding 1:** the mode bits' constants are cited. The D-WBK5 cite in `protocol.rs:1708` was added beside `devtools.rs:3`.
- **Finding 4:** reworded. The design does give its reason (`@types/node`, `DESIGN.md:144`), so the gap is that a pillar exemption lives only in a design deleted at close, and is not on the sheet.
- **Finding 7:** beam's three lines join the fix.
- **Finding 9:** B-PYQW's dropped note (motions-file parse-time attribution, read at d222d3e1^) is added.

pi's own preamble said "nothing built or run". That is true of the review, but not of check 5's inputs, which the worker ran; the scope paragraph says so.
