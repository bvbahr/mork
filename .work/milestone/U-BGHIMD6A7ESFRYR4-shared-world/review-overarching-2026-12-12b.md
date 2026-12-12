# Overarching review 43 (2026-12-12), range d1c05e30..add377e9

Scope: the three counted merges, task/zombie-hunt (6d4421be), task/fog-soften (21ac8772, closed 727c2239) and task/join-split (ac8e500d); the owner’s answers on content, limits, fog, beam and the drive; the suite-measure rule, the other changes to AGENTS.md, the tasks opened and the records around them. Read-only, from the supplied history, diffs, deleted unit, standing records and suite reports, checked against the repository. No build, run or measurement by the reviewer.

**Findings: 1 Must, 5 Should, 4 Nit.**

## Findings

### 1. Must — Mobs arrived before the server adopted the actor handle the owner required

- **Check:** 1 and 2.
- **Evidence:**
  - `D-JVZKFAZKHJMQBQBJ:21` requires fixed-capacity mechanism tables keyed by generational actor handle. `B-DB445PHF25GQVI2G:8–12` records the owner’s explicit answer of 2026-12-08: the server adopts the handle **before mobs**, retaining the slot as the wire id. The project `STATE.md:110` records the answer.
  - `server/src/actors.rs:56–72,88–97` still uses the slot and an incarnation incremented modulo the wire’s `INCARNATIONS`. `core/src/protocol.rs:999,1030` and `D-WVI7RZ4E2DOVIKAN:18–24` make that a five-bit incarnation.
  - The new `server/src/desk.rs:17–27` calls this pair `ActorHandle`. `server/src/sim.rs:531,663–697` uses it to retain a target, remove a mob and read perception. `server/src/mobs.rs:17–24,71–83` keys the brain by slot and retains a target’s slot and `u8` incarnation.
  - Slice/zombie `DESIGN.md:123` explicitly accepts the wire’s wrap for the desk. D-WVI7’s reason for accepting it on the wire was that the consequence was cosmetic. The desk now acts on the identity too.
- **Wrong side:** the implementation and slice design. Giving the wire pair a handle type does not carry out the owner’s decision to separate server identity from that pair. The limited incarnation now guards authoritative actions, not just remote presentation. No later ruling in the range supersedes the earlier one.
- **Disposition:** **backlog — “Carry out B-DB445PHF25GQVI2G for the server’s actors, hunt targets and desk handles.”** Use the existing item, now a defect on main, not a second item. Keep the wire identity separate as the owner directed.

### 2. Should — Both reworded cornerstones announce a content migration that has not landed

- **Check:** 1, 2 and 4.
- **Evidence:**
  - Commit 2a710b95 (`review-43-log.txt:187–193`), slice/ts-content `STATE.md:92` and `DESIGN.md:235–241` establish the owner’s authorization for both named decisions, words only, with the wording recommended to land with the port.
  - `D-EXHBTKQYWWCHTYMC:23` now says “content is now compiled from TypeScript”; `D-KLDRXVXUNT5YLWRL:19` says “mork’s content is compiled to JSON from TypeScript”.
  - `D-WCWESEXMPEBP7WGG:18–21` explicitly retains Jsonnet until the slice lands. `PILLARS.md:18–21`, `tools/content/Cargo.toml:13–17`, and the changes to `content/sets/glow-cave-day.jsonnet` and `test-nightfall.jsonnet` agree. The project `STATE.md:434` places the tracer’s close on the slice branch and the port at its start, not merged.
- **Wrong side:** the two present-tense statements, not either cornerstone’s substance or the code. The owner authorized rewording both. Making the move an accomplished fact before the all-at-once merge contradicts the migration decision.
- **Disposition:** **owner call — recommended: authorize the staging wording below now, rather than leave the contradiction until the port merges.** In D-EXHB replace “historical: content is now compiled from TypeScript” with “historical; content authoring moves to TypeScript under D-WCWESEXMPEBP7WGG”; in D-KLDR replace “mork’s content is compiled to JSON from TypeScript” with “mork’s move to TypeScript authoring is D-WCWESEXMPEBP7WGG’s”. Keep the new Decision’s “data compiled to JSON”, the ids, ranks and all other clauses. Both are cornerstones, so the review does not amend them.

### 3. Should — A learning still prescribes the fog behaviour the owner rejected

- **Check:** 1, 2 and 4.
- **Evidence:** `L-5GIKIV5HAOJP4F54:15` says the resolution turns the colour to the sky’s “whatever the sky light”. `D-UHPLHWSKSBGO7K5L:21,25,30–31`, slice/night `DESIGN.md:674–676` and `client/src/sky.h:69–70` now restrict it to where sky light reaches. Fog-soften’s last Harvest (`review-43-deleted-units.md:88–90`) says the learning is resolved. No learning changed in the range.
- **Wrong side:** the learning’s resolution. Its original observation and its instruction to check the shipped horizon still hold. Its explanation would send a reader back to the lit-cave result the owner narrowed.
- **Disposition:** **fix directly.** In the resolution replace “the colour now turns to the sky’s whatever the sky light” with “the colour now turns to the sky’s where sky light reaches, continuously down to no turn where none reaches”. Keep the horizon evidence and the lesson.

### 4. Should — The zombie’s parent and the horde backlog still say non-player actors never step

- **Check:** 2 and 4.
- **Evidence:**
  - `B-AKJYSKDQR6PKSYQO:5–12` says neither stepping nor replication carries non-player actors, and “Only seats step”.
  - Slice/zombie `STATE.md:40–46` says “Only seats step” and “The server has no light today”; `:65–70` has an empty Next and only design evidence. Its beam resource at `:59` is still held only for the owner’s call.
  - `server/src/sim.rs:480–547,553–615,1307` steps mobs after players and assembles their light. `server/src/actors.rs:286–303` selects actors for replication. Task/zombie-hunt `STATE.md:65–66` records the merge and the measured run’s abort; task/beam `STATE.md:40,152–153` records the owner’s answer and the probes.
- **Wrong side:** the parent’s account of main and the backlog’s premise. The horde’s tiers and replication scale are still real work; the first non-player step is not. The child’s abort is recorded correctly but has not reached the parent’s cursor.
- **Disposition:** **fix directly.** In slice/zombie replace the two obsolete context lines with “Players step first, then mobs in actor-id order; residency is still held around players only” and “The server assembles perception light from the core’s light model.” Replace the beam parenthesis with “merged; the owner chose another bounded probe round”. Set Next to “Finish task/zombie-hunt’s base-content fix and measured scenario-world run, then task 1 step 8, the demo hand-off.” In B-AKJY change the title to “Scale non-player actor stepping and replication to the horde”; replace its Why and first Note with “The zombie tracer steps and replicates mobs. The horde still needs activity tiers outside player-held ground and replication that fits the actor datagram.” Keep its datagram constraint.

### 5. Should — The night scenario copies hunt settings and its placement comment describes another setup

- **Check:** 3 and 4.
- **Evidence:**
  - `server/tests/night.rs:520,544–567` sets its own `LAST_SEEN_TOL_M` to 0.25, describes a spawn at `base_x - 2`, actually spawns at `base_x - 4`, and fixes give-up at `TICK_HZ * 2`. The phase uses those values at `:683–720`.
  - `server/src/mobs.rs:14–15,36–45` owns the arrival tolerance and the seconds-to-ticks conversion. `server/tests/allocation.rs:26,480–515,557–559` already uses the exported tolerance and reads the kind’s give-up seconds. `content/packs/mork.test.libsonnet:73` is the source of the current two seconds.
  - Slice/zombie `PLAN.md:111` and `DESIGN.md:189` say placement distances come from the range table. The night setup at `night.rs:544–567` uses fixed offsets for the initial positions; only the candle/glowstick midpoint there comes from the table.
- **Wrong side:** the test and its comment. A content change can move the actual expiry without moving what the test calls “after give-up”. The two tests already disagree on how to obtain the same quantities. The placement promise is stronger than the implementation.
- **Disposition:** **backlog — “Give the shared night hunt one source for arrival, expiry and range-dependent placement.”** Include correcting the placement comment and reconciling the PLAN/DESIGN promise with the fixture.

### 6. Should — Fog-soften’s closing cost claim does not follow from its evidence

- **Check:** 4.
- **Evidence:**
  - The deleted state’s earlier base figures, `review-43-deleted-units.md:76`, are GPU 6784 / 5491, terrain 4096 / 3439 and actors 688 / 617, p99 bucket / mean in µs.
  - The narrowed run at `:78–79` gives GPU 6720..6783 / 5333, terrain 4096..4156 / 3426 and actors 520..527 / 470.
  - Its Harvest at `:90` says GPU, terrain and actors stayed in the base’s buckets, means within 20 µs. The closing commit 727c2239 repeats that claim (`review-43-log.txt:87–91`).
- **Wrong side:** the summary. Of those means only terrain supports “within 20 µs”; the actors’ bucket also changed. The evidence still supports the narrower statement that the reported figures are inside budget. The earlier, pre-narrowing comparison cannot stand in for the narrowed run.
- **Disposition:** **fix directly.** Do not rewrite the deleted state or commit. Add to the project Log: “Correction to 727c2239: the narrowed frame run stayed inside the budgets; only terrain’s mean was within 20 µs of the cited base. The GPU and actors’ means were lower, and actors’ p99 was in a lower bucket. The comparison is in task/fog-soften’s last Evidence.”

### 7. Nit — The first two counted merge lines omit their CI runs

- **Check:** 4.
- **Evidence:** `AGENTS.md:73–77` asks each merge for its CI run and each counted merge for its count. The project `STATE.md:431–432` gives the commits and counts only. Task/zombie-hunt `STATE.md:65` gives CI 48916209041; `review-43-deleted-units.md:108` gives CI 48918367372 for the narrowing, not the earlier fog merge. The third line, project `STATE.md:434`, has both.
- **Wrong side:** the project Log, not the merge count.
- **Disposition:** **fix directly.** Replace the merge clauses with “task/zombie-hunt merged (6d4421be), CI 48916209041; merge 1 of 3 since the review at d1c05e30” and “task/fog-soften merged (21ac8772) and closed, CI 48918367372; merge 2 of 3 since the review at d1c05e30”. Retain the other news on each line.

### 8. Nit — Host paths recur, including in the closed fog record

- **Check:** 4.
- **Evidence:** `AGENTS.md:24–26,47`; task/zombie-hunt `STATE.md:28`; task/roof-refetch `STATE.md:30,34` (also `review-43-records.diff:475,479,522`); fog-soften’s deleted state `review-43-deleted-units.md:66,78,107`. The latter names the reference machine as well. `B-XWANJNOWSNDY73G7:12–17` records the preceding six recurrences.
- **Wrong side:** the records. The role and the unit or bundle name locate the evidence without embedding a host’s config.
- **Disposition:** **fix directly.** In zombie-hunt use “Logs: `$MORK_OUT/deploy/U-45X757YODQ7ARBVM-6d4421bec3/scenario-world/`.” In roof-refetch replace the absolute prefix of each log with “in the build host’s scratch, ” followed by its existing filename. Add to B-XWAN: “Review 43, finding 8: seventh recurrence, zombie-hunt, roof-refetch and fog-soften’s last state.” Leave deleted history alone.

### 9. Nit — The join’s records reintroduce “far view”, and two new backlog items have no Why

- **Check:** 2, 3 and 4.
- **Evidence:** `D-WBK5FRXWG7ZVCJJW:63` explicitly rules out “near view” and “far view”. Task/join-split `STATE.md:38,55` and `B-HKPRXIFXOVUGRAIA:11` use “far view”. B-HKPR and `B-XVMAIX377EDV64WF:8–11` have template TODOs for Why, though their Notes give the reason. `server/tests/support/world.rs:175–177,199–213` also establishes that the near part can fall into the tail.
- **Wrong side:** the records. The measured runs saw the near part first; that is not a definition of every meshing tail.
- **Disposition:** **fix directly.** In the measured account use “the rest of the view distance filling in on these runs” and “the meshing tail on these runs”. Set B-HKPR’s Why to “After every chunk is held, the player still waits for the rest of the view distance to be meshed.” Set B-XVMA’s Why to “The interest test can read the new chunk count beside the old column count and fail a correct run.” Remove the stray “notes” at the start of B-HKPR’s Note.

### 10. Nit — The crowd now has two copies of the last-player departure

- **Check:** 3.
- **Evidence:** `server/tests/support/world.rs:436–447` and `:465–473` both pop the last client, disconnect, pump to Closed, drop it and wait for its seat to be free. The first is the existing join-among phase; the second was added for `server/tests/world.rs:1006–1012`.
- **Wrong side:** the new helper and its existing caller were not reconciled. The same departure has identical ordering requirements in both phases.
- **Disposition:** **backlog — “Use Crowd::remove_last_player for the join-among departure too.”**

## Ranks

- **D-4CXQJOFPTWSCCYRH** is raised to structural by this review. A local player-stepping rule now binds player movement, mob stepping and the shared world’s stall evidence. `server/src/sim.rs:512–515,966–993` uses the same residency gate for both; slice/zombie `DESIGN.md:46` and `STATE.md:87` explicitly widen it. The rank change does not replace the slice’s Harvest of that widening.
- **D-EPAZAW7B2F6GAWUE** is raised to structural. Its publication rule now carries not only generated chunks and the server’s overrun accounting (`D-CBCY4M2MH23FPM7A:40`) but also the column tops on which perception depends: `server/src/residency.rs:358–395,843–901`, slice/zombie `DESIGN.md:88–90`.
- **D-WVI7RZ4E2DOVIKAN** is raised to structural. The devtools movement mode, the existing remote actor identity, the new server-side use of that identity and the planned chase stance all depend on the same actor-record layout (`D-WVI7:18–29`, slice/zombie `PLAN.md:164`, finding 1). The raise does not endorse using the wire’s wrap as server identity.
- **D-POPK6KKQKG2YHS3Z** is raised to structural. The even level curve now informs the shared sight-range rule as well as night’s terrain and actor lighting and the fog’s use of the curve (`D-POPK:20–26`, slice/zombie `DESIGN.md:57`, `client/src/sky.h:69–70`).
- D-4DCU and D-UHPL are structural already. D-WCWE, D-CBCY, D-XZPK, D-JVZK, D-PEN2, D-IKUF, D-DN5S, D-X2RP and D-T5XZ retain structural rank. D-ZCXI’s navigation layers beyond local steering remain horde work; this range does not implement them.
- No new decision was added. No lowering or cornerstone rank move. These raises are the review’s under D-DIFJIZBEBYFBX2NZ; the lead applies them on main.

## Check 5: the suite against the rule

- **Measured and counted**, add377e9: **150 s of 151**, passed, exclusive lock, 2.3% other CPU, powersave. Review 42 was 139 s. The Rust step is 68 s against 59; measurement glue 10 against 8; client linux and client asan each 7 against 6; wall check 0 against 1; window ui 29 against 30. Window without assets stays at 15. The remaining counted steps are unchanged in the supplied tables.
- **CI**, ac8e500d, run 48924876647: passed, check 58 s of 60; whole suite 153 s, not the measuring host’s judgement. Rust tests 909 against main’s 907; 265.2 test-seconds against the five-run median 205.5. Crowd 30.6 of 42.0, viewer 13.6 of 19.8. Both hold their targets. The viewer is over the comparison’s median threshold.
- **Where the comparison grew:** the existing steady-allocation test reads 26.8 s against 11.4; crowd 30.6 against 26.1; viewer 13.6 against 10.6. The renamed night test reads 18.3 against 18.2 and crowd’s hunt phase 2.1 against 2.1. Main’s newest comparison run already includes zombie-hunt. The two added Opening tests read 0.0 s each. The figures do not establish a cause for the whole difference.
- **Range total:** 23 more running Rust tests than review 42’s 886. The diff accounts for 21 in zombie-hunt and two in join-split; no test removed. The night name change is not an additional test.

**Items 1 and 2 — each addition:**

| Location | Added | Judgement |
|---|---:|---|
| `capi/src/remotes/tests.rs:431` | 1 | Mob figure and moving gait from a told actor, in the remote module, no running server. |
| `server/src/actors.rs:623` | 1 | The exhaustive spawn-search fixture and its last open place, in the actor module. |
| `server/src/desk.rs:376` | 1 | Perception read consumes a queue place and counts against the cap, with a desk, not a server. |
| `server/src/residency.rs:812,843` | 2 | Edited column tops and exact publication tick, using the residency rig. |
| `server/src/sim.rs:2023,2073,2128` | 3 | Unavailable light inputs, edits and the vertical edge, using the sim directly. |
| `server/src/sim.rs:2280–2498` | 9 | Nearest/tie/switch, last seen and give-up, despawn/reuse, reacquisition, stopping, residency stall, light reuse, determinism and counters. All direct sim tests. |
| `server/src/sim.rs:2574,2611,2634,2818` | 4 | Spawn errors and capacity, removal, verdicts and the prearranged desk batch. No live server. |
| `server/tests/world.rs:2026,2040` | 2 | Synthetic Opening milestones in both orders, no server or scripted client. Moved out of the multiply included support module so they run once, f0502fba. |

- **Shared scenarios extended:** `server/tests/night.rs:292–362,519–728` keeps the glowstick assertions and adds the five hunt phases to the same watcher and carrier. `server/tests/allocation.rs:540–598,609` puts the hunt lifecycle inside the existing steady allocation run. `server/tests/world.rs:944–947,997–1035,1129–1186` extends crowd and the measured world with hunt, the eight-player standing baseline and desk shapes. The extra light player is part of the existing scenario, not another test. The trial log fixtures were updated for the existing reader.
- **Item 3 — ledger:** `server/tests/servers.txt:9,29` is a rename under the pre-existing heading, not a request for a new independent server. Its reason holds: the glowstick scenario already has the two players, nightfall content, lamp and hand changes the hunt needs. The hunt uses that setup, including removing the lamp. No new exception or reason is owed.
- **Item 4:** no new wall-speed assertion. The waits have hang guards or are pacing; the hunt checks simulation ticks. The Opening tests compare milestone order and continuity, not elapsed speed.
- **Item 5:** the owner’s review-40 answer is applied in `AGENTS.md:142–144` and `D-4DCUEZRCVRYPM5K4:32`. These merges add Rust tests and extend Rust scenarios, not another non-Rust suite step. The shader substitutes the existing blend input. The supplied step times alone do not establish an unrecorded non-Rust extension. B-UMID remains separate work to show the step lines.
- **Item 6:** zombie-hunt and join-split use the standing `scenario-world`; fog-soften uses the frame and lit-cave runs for a question that an undrawn world cannot answer. The zombie measurement aborted on the base set; neither its tick claim nor join-split’s final confirmation is established by the suite.

## Still open from earlier reviews

- **Review 42, findings 1 and 2:** carried out. Avatar `DESIGN.md:48` includes the selected mechanisms. D-IKUF’s refs at `:12–14` and its consequence at `:31` include the shared threshold and perception. Both review-42 rank raises are on main.
- **Review 42, finding 3:** the cited edits stand, including zombie `PLAN.md:149`, B-Y2US `:12` and B-XWAN’s recurrence note. The underlying problem recurs as finding 8.
- **Review 42, finding 4:** the two deleted records remain historical. The same cursor problem recurs: fog-soften’s final Next still asks for the shots, review and close (`review-43-deleted-units.md:60`), though its Log records all three at `:106–109`. The four newly opened task records in the range diff still have template Scope and Context sections (`review-43-records.diff:465–469,589–593,639–643,773–777`); they are not four more deleted units.
- **Review 41, finding 1:** the owner has now answered the lit-cave and horizon calls. The narrowed shader and night DESIGN landed; the learning is finding 3 here. The crown was explicitly separated into B-I3YO.
- **Review 41, finding 2:** B-JDMR still records the hand-offs for sector-cull and devtools-tracer. B-LZ2X’s invisible-tracer clause is still the owner’s.
- **Review 41, finding 3:** answered, keep-rule, d033d67b and project `STATE.md:430`. The range’s code branches edit their own unit records; the lead’s commits carry the other records.
- **Review 41, findings 4–8:** pump-worst’s deleted history is unchanged; the opened-unit Log corrections, measurement header and other record fixes stand. B-4KMG’s drawn-list check remains open.
- **Review 40, finding 2:** the owner call is settled and applied. B-UMID `:8–11` explicitly wants the comparison whatever the answer; it is still open, no longer awaiting that answer.
- **Review 40, finding 4, and review 35, finding 5:** B-NRAV remains open. No successful main scenarios run, anchor or daily timer is established by this range.
- **Review 35, findings 4 in part and 7:** B-BCBM remains open.
- **Review 33, finding 7:** B-THWL remains open and B-XWAN waits on it or narrowing of the rule.
- **Review 36, finding 4:** B-TTSV was promoted to task/roof-refetch, not fixed. B-OR5T, B-NR6T, B-EMEV and B-DK4T remain open.
- **B-O7CS** (size backfill) and **B-HYBV** (evidence-run stamps) remain open.

## Holding

- **D-276Z:** players precede mobs, mobs and target candidates are visited in actor-id order, ties retain the first equal candidate, and the column loads use the deterministic publication path (`server/src/sim.rs:480–615`, `server/src/residency.rs:358–395`). No new worldgen arithmetic or wall-clock input to the hunt.
- **D-3POL:** the server’s mechanism is a mob, sight and hunt, not a zombie-specific engine type. Kind values remain content. The measured fixture’s `mork.test:hunter` assumption (`server/tests/support/world.rs:532`, `server/tests/world.rs:1085`) is the already recorded base-content failure, not a new finding or a completed fix.
- **D-B55F:** the server decides perception and pursuit; the client renders replicated actor state. The desk’s read returns the completed tick’s verdict. No second client simulation.
- **D-EXHB and D-KLDR:** both named edits have specific authorization in 2a710b95 and the slice’s owner Log. Neither changes the peer languages, introduces an evaluator in a peer, changes JSON/CEL or Luau, or permits pushed code. The timing of their claims is finding 2.
- **D-PSG4:** the mobs, light cache, verdicts, perception scratch and residency are included in `server/src/sim.rs:430–445` and the block sum at `server/src/block.rs:167`. The existing allocation scenario now exercises a hunting mob. Fixed storage does not resolve finding 1’s identity contract.
- **Hunt:** D-PEN2, D-JVZK, D-IKUF and D-DN5S carry the common movement and perception constraints. `server/src/sim.rs:512–547,966–993` uses the same residency check and `step` as players. The trial’s `toward` (`server/tests/world.rs:1423–1434`) steers a scripted player with proportional slowing and optional jump, unlike the hunter’s stop-at-reach and last-seen behaviour; it is not a second movement simulation. Slice/zombie `STATE.md:78–95` holds the new shared decisions for finalize. D-T5XZ and D-ZCXI’s later pathing is explicitly staged outside this tracer.
- **Fog:** D-UHPL carries the amended mechanism and its owner answer. The shader, content tunable and night DESIGN agree. The free-standing crown is a separate distance-ramp question.
- **Join:** D-CBCY `:33–34` already defines wall time from connect to every wanted chunk held. `client/src/visit.c:330–334`, `server/tests/support/world.rs:171–235,243–283` and `tools/harness/src/trial/logs.rs:197–207` agree. `all_drawn` at `support/world.rs:143–169` is still a collective wait for meshes; it is not a second definition of the joined player’s measured endpoint. `open` still pumps through the tail. The owner’s held call does not move the budget.
- **Backlog:** B-HKPR, B-I3YO and B-JQX2 are distinct deferred work; B-XVMA’s observation is supported by `server/src/stats.rs:361–363,475–476` and `server/tests/interest.rs:129–136`. B-MXZF records the owner’s shelf-store choice and remains implementation work, not a pending owner decision.
- **Cadence:** the three merge commits and their order match the project Log. The records and direct lead commits do not constitute an extra counted merge. The third counted merge is the correct review trigger.
- **Owner answers:** the limits-set choices are recorded in slice/limits `STATE.md:90–94`; the actors’ frame settlement remains runs to take. Beam’s bounded probe round is authorized, not a verdict on its result. The content tracer is deliberately on the single port branch, not a separately merged tracer.

## Not checked

- No build, test, deploy, measurement, git command or inspection of the running demo server.
- No owner judgement of shots, feel or play, and no independent reading of the external sheets beyond the supplied records of the answers.
- No verification of the off-main base-content fix, beam probes, TypeScript port, roof-refetch fix or other branch work.
- No audit of the size shelf, the daily service, raw CI logs or measurement logs beyond the supplied suite and unit evidence.
- No general bug hunt, performance pass, or audit of unrelated old decision refs.

## Calls for the owner

- **Recommended: authorize the two staging corrections in finding 2 now.** Alternatively leave the already authorized wording in place until the port merges. The former keeps both cornerstones consistent with D-WCWE and main without changing either decision’s substance.
- **Already open, B-LZ2X:** keep the existing recommendation that records-only merges log “(records)” and owe neither CI nor a size line; settle the invisible-tracer hand-off clause separately. The earlier hand-offs remain owed under the standing rule meanwhile.
- **Still the owner’s:** the daily scenarios timer and anchor; devtools-tracer’s look and feel, avatar’s feel and zombie pursuit in play when available. No approval inferred.

The server-handle requirement is already an owner decision, not a new scope call. The fog, crown, branch-records, non-Rust suite-growth, join endpoint, limits-set, beam-probe and seven ts-content questions have answers in this range.