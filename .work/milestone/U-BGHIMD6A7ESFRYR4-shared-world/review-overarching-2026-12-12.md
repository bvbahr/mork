# Overarching review 42 (2026-12-12), range a2e5d67d..6b4de914

Scope:
- the counted merges task/pump-worst (f802d737, closed 5fca7fff), task/beam (996b503f, held open for the owner on drive-calls/2026-12-11-beam-measured) and task/zombie-sight (5dd55a9c, closed 6b4de914);
- review 41's records-only merge (721b4746) and its fixes, one lead commit on main (0dd56627, closed 8444fb77), not counted;
- slice/zombie's two design merges (4e54ebb4, eb1fca15), which change only `.work/`, not counted; the slice is open;
- task/footprint-touch, opened and closed records only (500b8862, 9400c83c);
- task/fog-soften's lit-cave shots and its sheet (49f54b0f, 204d153b), and AGENTS.md's pi lines (92efcbfb, be01526a, 12fd03b3);
- the drive's records around them.

The review ran through pi on `openai-codex/gpt-6-astra`, the review model the host's config names, read-only (`--tools read,grep,find,ls,report`) in a window of the host's tmux session. pi's brief carried the range as files: the log with its stats, the code diff, and the records diff less review 41's report and suite files. It also carried the last states of the four units deleted in range (zombie-sight, footprint-touch, review-41-fixes, pump-worst), both suite runs below, and PILLARS.md, AGENTS.md, the six cornerstones and review 41's report with its companions. pi read these, and the decisions, learnings, backlog items and open units' documents the range touches. Its report came back through its report tool.

The review itself is read-only. The lead's worker took check 5's two runs of 6b4de914 for it:
- the counted run on the measuring host, with its step lines (`review-overarching-2026-12-12-suite-measured.md`);
- an unmeasured suite run on the build host, held against main's CI (`review-overarching-2026-12-12-suite-times.md`).

The lead's worker checked each finding against the files. pi's first pass raised findings 1 and 2. The worker put three more candidates back to pi in the same window, and pi judged them: findings 3 and 4, and the raise of D-T5XZ. One disposition was narrowed (see "Verification" at the end).

**Findings: 0 Must, 0 Should, 4 Nit.**

## Findings

### 1. Nit — Avatar's DESIGN says the actors' structural identity hashes only the kind keys
- **Check:** 1 and 4; PILLARS Zero drift.
- **Evidence:**
  - slice/avatar `DESIGN.md:48`: "`ActorsContent::feed_structural` hashes only the kind keys, so a model is covered by the full digest and not by the structural identity (D-X2RP3UPR2HQ62XAI)".
  - `core/src/content/actors.rs#feed_structural` (`:83-95`), since task/zombie-sight, also hashes whether each kind selects sight and hunt (D-JVZKFAZKHJMQBQBJ: mechanisms are structural). The values of sight and hunt go to `feed_tunable`.
  - slice/zombie's DESIGN, "Which values are content", draws the same line correctly.
- **Wrong side:** the DESIGN's "only". Its conclusion, that a model and a habitus are tuning, still holds.
- **Disposition:** fixed directly: "`ActorsContent::feed_structural` hashes the kind keys and the mechanisms each selects, not its model or habitus, so a model is covered by the full digest and not by the structural identity (D-X2RP3UPR2HQ62XAI)."

### 2. Nit — D-IKUF still puts the threshold in the future, and its refs miss the code that now carries it
- **Check:** 1, 2 and 4.
- **Evidence:**
  - `D-IKUFEJPLYD5D3JUI:20`, Decision: "Slice 12's perception counts a voxel as seen from a threshold light level in shared content…; until then nothing depends on it". `:28`, Consequences: "Slice 12 adds the threshold to shared content, with tests that a level below it is not seen".
  - Its refs (`:8-11`) name the light, the shader and the curve only.
  - The threshold is now shared content: `core/src/content/actors.rs:23-25` (`seen_from_level`, citing D-IKUF). It feeds the range table (`core/src/content/actors/kinds.rs#SightRanges`), and perception tests it (`core/src/world/perception/tests.rs`, `lit_at_threshold_is_seen_within_scaled_range_and_below_threshold_is_never_seen`).
- **Wrong side:** the decision's staging text. The server does not hunt yet, but the content and the core's perception that rest on it are on main.
- **Disposition:** fixed directly.
  - The Decision's first bullet becomes "Perception counts a voxel as seen from a threshold light level in shared content (`seen_from_level`), chosen against the shipped curve."
  - The first Consequence becomes "The threshold is in the shared actors content (slice/zombie), and core perception's tests hold that a voxel lit below it is not seen."
  - The refs gain `core/src/content/actors.rs#ActorsContent`, `core/src/content/actors/kinds.rs#SightRanges` and `core/src/world/perception.rs#perceive`.
  - The exponent clause and the never-darker consequence stand. slice/zombie's Harvest holds the value's own decision (4, the owner's), for its finalize.

### 3. Nit — Host paths and the build host's name were written into records again
- **Check:** 4; AGENTS.md Drive (what names a host lives in the host's untracked `CLAUDE.local.md`); B-XWANJNOWSNDY73G7; review 41, finding 4.
- **Evidence:**
  - task/beam `STATE.md:72`, `:78` and `:89`, Evidence: "logs gpc21:/scratch/agent1/mork/U-5DSCAMANDQYKV3QI-…", three times. The same Evidence's earlier lines (`:47-54`, `:66`) say "in the build host's scratch, named after the unit", which is the right form.
  - slice/zombie `PLAN.md:149`, task 1 step 8: the demo server's data folder by its absolute path.
  - `B-Y2USTBOURUFGQ3NX:12`: "Logs: /scratch/agent1/mork/U-PAZSVJZ3RHP6ZTM2/logs on the build host".
  - pump-worst's last state (`dev-proc dig U-PAZSVJZ3RHP6ZTM2`) has the same path in its Evidence. Its Why still names the reference machine's host, which review 41's finding 4 asked its worker to fix before the merge.
  - B-XWAN, a defect on main since review 40, is still not taken up. Its Notes say it lands with B-THWL2U7EGBVZKMYO's sweep or the owner's narrowing.
- **Wrong side:** the records. The measurements stand, and beam's own earlier lines show the locations can be given by role.
- **Disposition:** fixed directly. Beam's three cites become "in the build host's scratch, named after the unit, `-beam-runs`" (and `-<probe>.patch` and `-<probe>-runs`, `-measured-check*.out`). Zombie's step becomes "Deploy to the demo server (with the demo data folder the host's config names, AGENTS.md's Drive)…". B-Y2US's line becomes "Logs: in the build host's scratch, named after U-PAZSVJZ3RHP6ZTM2, under `logs`". B-XWAN's recurrence note now counts this range as the sixth. pump-worst's deleted history is not rewritten. No new backlog item: B-XWAN holds the check.

### 4. Nit — Two units closed with last states that misstate them
- **Check:** 4; dev-proc's initialize ("establish purpose, scope, context…") and execute (`## Next` is the cursor); review 41, finding 4.
- **Evidence:**
  - task/footprint-touch, opened from B-K5UQ3VNHAU7JN6KM by `dp new --from` (500b8862) and closed at 9400c83c. Its last state (`dev-proc dig U-RLS6PRWW5LLKIZRP`) keeps Purpose, Scope and Context as the template's TODO, and its Next is empty. Its Why, Evidence and Harvest are filled, so what it did can still be read.
  - task/zombie-sight's last state is `phase: finalize`, but its Next still says "Ready for review and CI". Its Evidence records the review, the verify and CI 48895704239 green.
  - Review 41 found no fault with pump-worst's TODO sections on main only because its branch filled them. footprint-touch's were never filled.
- **Wrong side:** the units' last records. The work, its evidence and its follow-up (B-ZN5MGU25JQQLWYBZ) are sound. The project Log records both outcomes (`STATE.md:421`, `:424-425`).
- **Disposition:** nothing to edit, since both units are deleted and history is not rewritten. A unit opened with `dp new --from` gets its Purpose, Scope and Context filled when it opens, as pump-worst's branch filled its own. Next is rewritten at finalize.

## Ranks
- **D-X2RP3UPR2HQ62XAI** (each kind's entry holds its habitus and model, both tuning) is raised to structural by this review (D-DIFJIZBEBYFBX2NZ). It is local, and several units now lean on it: the content identity (`core/src/content/actors.rs`, whose `feed_structural` cites it since zombie-sight), the server's habitus table and stepping (its refs), slice/avatar's model naming, slice/zombie's kind content, and `core/src/actors/manifest.rs`. The lead applies `importance: structural` on main, as this review's worker changes no rank.
- **D-T5XZ24HUDQ6WR2KP** (in deadvox everything is breakable by every actor, and enemies are dumb) is raised to structural by this review. It is local, and it now bounds several units: `core/src/build.rs:1-5` (every actor may break anything), D-6YBFH3WEBI7SLHEA's Why, the milestone PLAN's slice 12 (`PLAN.md:160-162`), and slice/zombie (`STATE.md:17`, `:38`; `DESIGN.md:245`; `PLAN.md:174`). Changing it would mean reconciling the build rules with the enemy design and the split between shared-world and horde. The raise keeps it to deadvox, and the lead applies it on main.
- D-UHPLHWSKSBGO7K5L, the only decision changed in range (review 41's Why fix), stays structural. D-IKUFEJPLYD5D3JUI, D-DN5S2O3ILYK6OQWP and D-JVZKFAZKHJMQBQBJ, which perception now leans on, are structural already.
- No decision was added in range. No lowering, and no cornerstone move is proposed.

## Check 5: the suite against the rule
- **Measured and counted** (the measuring host, 6b4de914): 139 s of 151, passed, 2.7 % other CPU, powersave. Against review 41's 135 s: measurement glue 8 (6), rust tests 59 (58), window without assets 15 (14), prune builds 1 (0), client linux 6 (7). Window ui is steady at 30 s. 886 Rust tests run, 9 skipped. On the measuring host the pinned tests read crowd 27.2 s of its 42.0 and viewer 16.2 of its 19.8; no earlier run records them there to compare. The step table beside review 41's, review-40-fixes' and review 40's is in `…12-suite-measured.md`.
- **Build host, unmeasured:** 105 s, passed, time not judged; 886 Rust tests run, 9 skipped.
- **Rust tests:** main's newest passing run is 257c58ac's (48893180001), after beam's merge, so its 866 hold beam's tests and the 20 added are zombie-sight's. The test-seconds read 241.8 against 202.7. The 20 added take 0.1 s together, and the rise is spread over unchanged tests (two source-hashing tests in `mork-core` at 4.6 and 3.7 s against 1.0, the roof and lossy-link scenarios) on a build host loaded by other agents, so it is the host's. Crowd 23.6 s of 42.0, viewer 11.4 of 19.8. Against review 41's run the range adds 31 tests that run (886 against 855) and one skipped.
- **Tests added, each without a server (items 1 and 4):**
  - zombie-sight: perception 15 (`core/src/world/perception/tests.rs`), line of sight 1 (`core/src/world/cone/tests.rs`, against `Beam::light_at`), actors content 3, server content 1 (the mob spawns' bounds);
  - beam: the cone light, its box and walk (`core/src/world/cone/tests.rs`, 8), the cone light's content (`core/src/content/items/tests.rs`), and the replica's beams (`core/src/replica.rs`, 2);
  - pump-worst: `actors_pump::bench` in `server/tests/world.rs` (`:1776`), `#[ignore]`, a thread-CPU measurement run by name through `scripts/world.sh`. It loads content and rigs and pumps an actor table, starts neither a server nor a client, and asserts no time.
- **Extended, not added (item 2):** beam's two drawn runs, `frame-beam` and `frame-beam-glow`, are modes of `scripts/frame-players.sh`'s eyes run (`:42-50`), dispatched by `scripts/bundle-run.sh:76`. They add no new setup, and they are measurements, not suite steps. `scripts/measure-test.sh` changed its header only (review 41's finding 6).
- **Removed:** none.
- **Tests that start a server:** none added. `server/tests/servers.txt` has no diff over the range. `night.rs` and `support/mod.rs` change only their calls of the start functions (the content by reference, the spawns passed to `Server::start`).
- **Wall time (item 4):** no new assertion. The bench's sleep paces its frames; it prints figures.
- **Item 6:**
  - pump-worst answers its question with its own idle-paced bench beside the existing crowd runs, since `scenario-world` cannot isolate the client's pump at the floor clock.
  - beam measures a fragment walk's GPU cost on the existing eyes run, which `scenario-world` cannot answer, as nothing is drawn there.
  - footprint-touch reuses the standing frame run.
  - zombie-sight claims fixed storage, not a tick time. The server half's `scenario-world` hunt phase and its allocation test are owed in slice/zombie's PLAN task 1.
- **Item 5:** review 40's finding 2 (the steps `suite-times.sh` does not show) is still the owner's call on the review-40 sheet, with B-UMIDDKZ5WYETJXU3 waiting on it.

## Still open from earlier reviews
- **Review 41:**
  - **Finding 1:** carried out. D-UHPL's Why and night's DESIGN are fixed, `sky.h`'s comment is rewrapped, and fog-soften took the lit-cave shots at `to_sky` 0.05 and 0.5 and put the call on its sheet (49f54b0f, 204d153b). The owner's look is not inferred.
  - **Finding 2:** recorded. The project Log (`STATE.md:418`) and B-JDMRHNF6XDQ5YYTL say what is owed for each tracer: the demo server's restart on the built commit, the two notes and the direction review. Recording it is not doing it. B-LZ2XI47JWYOG5NVT's clause on a tracer that changes nothing visible is still the owner's.
  - **Finding 3:** owner call 2 (branch records) is on drive-calls/2026-12-11-review-41. In this range each code branch edited only its own unit's documents (pump-worst, beam, zombie-sight), and review 41's fixes were the lead's on main.
  - **Finding 4:** not carried out. pump-worst closed with its Why still naming the reference machine's host ("On <its host name>, composing 300 actors…", `dev-proc dig U-PAZSVJZ3RHP6ZTM2`). The unit is deleted, so the line stays in history, and the host-name rule recurs as finding 3.
  - **Finding 5:** the project Log has the three "opened" lines. Every unit opened since carries its own `Work:` line first (500b8862, d71eab80, e411d620).
  - **Findings 6 to 8:** measure-test.sh's header, devtools' Risks bullet, and B-NNFF's and B-XWAN's notes are fixed. The drawn list's own check is B-4KMG5G4TFWBF2BCX.
- **Review 40, finding 2:** open, on drive-calls/2026-12-11-review-40, with B-UMID waiting on it.
- **Review 40, finding 4:** B-NRAVTN2I7WM2HZQZ, not yet run.
- **Review 35, finding 5** (no anchor pinned, no daily timer): unchanged; B-NRAV carries its cost.
- **Review 35, finding 4 (in part) and finding 7:** B-BCBM is open.
- **Review 33, finding 7:** B-THWL is open, and B-XWAN waits on it (finding 3).
- **Review 36, finding 4:** B-TTSV, B-OR5T, B-NR6T, B-EMEV and B-DK4T are still open.
- **B-O7CS** (the size trend's backfill) and **B-HYBVQ3IN6YLZISO6** (the evidence runs keep no stamp): open.

## Holding
- **The cornerstones against the range's code:**
  - **D-276Z:** perception reads poses, light and opacity in a fixed order with no wall clock. It adds no worldgen arithmetic.
  - **D-3POL and "content holds the values":** `zombie_1`'s model, speed, field, range and give-up time, the shared `seen_from_level` and `seen_range_at_threshold`, and the mob spawns are content, validated at load. No code names the game's kind.
  - **D-B55F:** perception is a pure core function. No hunt runs yet, and no client decides one.
  - **D-EXHB:** perception and the cone light are the core's. C reads beams through `mork_core_beams` and draws them.
  - **D-KLDR:** the new sim inputs are declarative data. No script runtime was added.
  - **D-PSG4:** `BodyLight` packs 729 nibbles into fixed 365 bytes. The beams' buffers and the cone jobs' headers are regions of the session block (`core/src/session.rs:562-564`). The resolved mob spawns are a capacity-sized array the block owns and counts (`server/src/block.rs:24-39`). The hunting tick's allocation test is still owed (zombie PLAN task 1).
- **One walk for two queries:** `line_of_sight_clear` walks the same `Walk` as `Beam::light_at`, tested to agree, and `OpacityBox::walk` keeps its coarse skip. Perception reads `ActorBox::voxel_light`, floods carried lights through the existing flood, and asks `Beam::light_at` for cones, so the server gains no second light model (D-DN5S).
- **What beam has not done is still its own:** the beams' actor lighting, coarse-terrain agreement, the never-darker check over beams and the review's cleanups are in beam's Harvest and Next, and slice/zombie keeps cone hunting out of scope until they land and the owner answers.
- **slice/zombie's decisions** are Harvest lines until the slice's finalize, as dev-proc's finalize records them. The code on main that rests on them cites the decisions already recorded (D-IKUF, D-JVZK, D-X2RP).
- **Evidence kept to what it shows:** pump-worst separates the floor-clock median from the worst frames' spikes (B-Y2US, B-YQYK). footprint-touch calls its reading inconclusive on cause (B-ZN5M, L-TKKHORI22NV2QY27), and its instrument did not land.
- **Refs:** the refs added in finding 2 resolve, and `dp check` passes.
- **The cadence:**
  - pump-worst (CI 48841329877) and beam (CI 48872131371) are logged as counted merges 1 and 2 since review 41's range end (`STATE.md:414`, `:417`).
  - zombie-sight's merge line at 6b4de914 (`:424`) named neither CI nor count. The next commit (9d1ddadb, `:425`) adds CI 48895704239 and "merge 3 of 3".
  - review-41-fixes, footprint-touch and slice/zombie's design merges each say they are not counted.
- **Held for the owner, not taken as approval:** beam stays open on its measured sheet, with the flashlight out of base content and the spawn kit. fog-soften and devtools-tracer stay open too.

## Not checked
- The owner's sheets, their shots, the demo server, the size trend's lines for the range's merges, and CI's step logs beyond the runs the Log names.
- The suite logs' nextest progress lines (B-LWY5EGXUKNF5F25H). The steps, the verdicts and the junit comparison were read.
- task/footprint-touch's instrument on its branch (451f785a), which did not land.
- Old refs the range did not touch, and code outside the range's paths.

## Calls for the owner
No new call from this review: its fixes are text, and the two raises are the review's own (D-DIFJ).

Already out and still open:
- **task/beam's measured sheet** (drive-calls/2026-12-11-beam-measured): how the beam is drawn. The flashlight in base content and cone hunting wait on it.
- **task/fog-soften's look and crown**, with review 41's call 1 (the lit-cave shots now taken).
- **Review 41's call 2** (whether a branch may edit records other than its own unit's), on drive-calls/2026-12-11-review-41. Recommended there: keep the rule. This range kept it.
- **Review 40's call 2** (when a non-Rust suite step's growth is judged), on drive-calls/2026-12-11-review-40.
- **B-LZ2X** (`needs: owner`): what a records-only merge owes, and whether a tracer that changes nothing visible owes the hand-off (B-JDMR).
- **The limits-set sheet**, pump-clock among its questions.
- **slice/ts-content's seven calls**, among them the cornerstone wording.
- **task/devtools-tracer's look and feel.**
- **The daily scenarios timer and the anchor** (review 35, finding 5).
- **join-split's "playable" moment** and **avatar's feel**, as before.
- **slice/zombie's hunt in play**, once its task 1 is on the demo server.

No settled call was found not to fit.

## Verification
The worker checked every finding and rank against the files after pi's run.
- **Findings 1 and 2:** held as pi filed them. Finding 2's refs were checked to name symbols that exist (`perceive`, not pi's `Viewer`, as the threshold is applied there).
- **Findings 3 and 4 and the raise of D-T5XZ:** these were the worker's candidates, which pi's first pass did not raise. They were put back to pi, which judged them against the files. pi added B-Y2US's path to finding 3.
- **Finding 4, narrowed:** pi proposed a corrective line in the project Log. The Log already records both units' outcomes (`STATE.md:421`, `:424-425`), so the finding stands in this report alone.
- **The raises:** pi's report has the review raise both decisions. The worker applies neither, as its lead keeps rank changes on main. Both are listed for the lead.
- **Review 41's finding 4:** pi took it as carried out. pump-worst's last state shows it was not, so "Still open" says so, and finding 3 cites it.
- **Check 5:** pi's figures were checked against the two suite files. The measuring host's crowd and viewer readings, which the run's log prints, were added to the counted run's file.
