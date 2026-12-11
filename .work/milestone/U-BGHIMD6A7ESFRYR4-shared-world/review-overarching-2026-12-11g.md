# Overarching review 41 (2026-12-11), range 4248e14e..a2e5d67d

Scope:
- the counted merges task/pump-live (5cae3d3d, closed 68b8a784), task/no-display-refused (2d0e00a3, closed b0b23ddd) and task/fog-soften (e32d8f00, held open for the owner's look at a2e5d67d);
- task/review-40-fixes (27f5bf89, closed 340eabfa), not counted;
- review 40's report and its records-only merge (fb260653, 4bcf57aa);
- task/pump-worst opened (e63ff43a); its work is on a branch outside the range;
- the drive's records around them.

The review ran through pi on `openai-codex/gpt-6-astra`, the review model the host's config names. An earlier attempt on the Anthropic model was refused by its provider, and the owner has since named gpt-6-astra as the host's review model. pi's brief carried the range as files: the log with its stats, the code diff, and the records diff less review 40's report and suite files. It also carried the last states of the three units deleted in range (review-40-fixes, pump-live, no-display-refused), both suite runs below, PILLARS.md, AGENTS.md, the six cornerstones and review 40's report with its companions. pi read these, and the decisions, learnings, backlog items and open units' documents the range touches.

The review itself is read-only. The lead's worker took check 5's two runs of a2e5d67d for it:
- the counted run on the measuring host, with its step lines (`review-overarching-2026-12-11g-suite-measured.md`);
- an unmeasured suite run on the build host, held against main's CI (`review-overarching-2026-12-11g-suite-times.md`).

The lead's worker checked each finding against the files. One was lowered and two were narrowed (see "Verification" at the end).

**Findings: 0 Must, 3 Should, 5 Nit.**

## Findings

### 1. Should — D-UHPL's Why still promises a lit cave fades into the dark, and the owner's look shows no lit place in the fog's last stretch
- **Check:** 1, 2 and 4; PILLARS Zero drift.
- **Evidence:**
  - `D-UHPLHWSKSBGO7K5L:25`, Why: "A cave lit by blocks or a glow then fades into the dark around it, not into a haze of the sky underground".
  - The same record's amended Decision (`:21`) and Consequences (`:31`): over the fog's last stretch the colour turns to the sky's "whatever the sky light… A lit place no sky light reaches turns toward the sky there too".
  - `client/src/sky.h#SKY_GLSL`: `skyward` depends on the distance and the light level only (`min(level, 1.0)`), not on the sky light.
  - slice/night `DESIGN.md:673-676`: "far cave walls fade into the dark by day as by night; over the fog's last stretch… it turns to the sky's colour whatever the sky light".
  - `content/sets/glow-cave-day.jsonnet:4-6` pins its share to 5 %, as the base half "would… haze [the lit walls] to the sky".
  - fog-soften `STATE.md`, Evidence: the cave shot changed "not at all". The horizon and marked shots show partly sheltered terrain, not a lit place with no sky light.
  - `client/src/sky.h:16`: one comment line of 149 columns, in a block wrapped near 105.
- **Wrong side:** the decision's Why and the evidence, not the code. The owner picked "blend to the sky regardless of sky light" (B-RSW4's option), which the code does. But the Why no longer gives the reason for the half it now carries, and no shot shows the owner the case the soften reverses: a glow- or block-lit place in the last stretch now hazes toward the sky by day, which is what cave-fog's "darken" removed.
- **Disposition:**
  - Fix directly: D-UHPL's first Why bullet becomes "Short of the fog's last stretch, a cave lit by blocks or a glow fades into the dark around it, not into a haze of the sky underground, the darkness the game rests on (D-DN5S2O3ILYK6OQWP); over that stretch the view's edge is hidden instead, even where a lit place has no sky light (the owner, 2026-12-11, soften)."
  - Fix directly: night DESIGN's item becomes "**Fog in caves**: settled by task/cave-fog and task/fog-soften (D-UHPLHWSKSBGO7K5L). Short of the fog's last stretch (`view.json`'s `fog.to_sky`), fog fades a lit place toward the sky only as far as sky light reaches it, so cave walls fade into the dark by day as by night; over that stretch it turns every lit place to the sky's colour, so the view's end melts into the sky. Unlit places stay black."
  - Fix directly: rewrap `sky.h:16`'s comment.
  - Owner call 1, on the existing fog-soften sheet beside its look and crown questions.

### 2. Should — What the two tracers owed after merging is still not on record
- **Check:** 4; AGENTS.md Drive, "after a tracer merges"; review 40, finding 12.
- **Evidence:**
  - Project `STATE.md:397` (sector-cull) and `:402` (devtools-tracer's client half): no demo server, no note beside the milestone and no direction review. Nothing after them through `:410` adds one.
  - The milestone folder holds `tracer-night.md` and no note for either tracer.
  - devtools `PLAN.md:5`: "- [ ] Task 1, the tracer, merged and on the demo server for the owner's play".
  - devtools-tracer `STATE.md:54`, Next: "…in play on the demo server once the lead merges". The project Log records the merge at `:402`.
  - review-40-fixes' Scope, Out: "finding 12's per-tracer log lines (demo server, note, direction review): the lead's".
- **Wrong side:** the records. This shows that nothing was recorded, not that nothing was done. Whether a tracer that changes nothing visible owes the steps is B-LZ2X's open owner clause. Until the owner answers, the rule stands.
- **Disposition:** the lead logs, for each tracer, the demo server's commit (with the client manual), the note and the direction review, or says each is still owed. devtools-tracer's Next drops "once the lead merges": "The client half is merged; the owner judges in play on the demo server…". A backlog item only if the lead cannot do this at the next merge: "the tracer hand-offs of task/sector-cull and devtools-tracer's client half".

### 3. Should — Branches edited records other than their own unit's, though AGENTS.md keeps those on main
- **Check:** 4; AGENTS.md "Where unit records are edited".
- **Evidence:**
  - AGENTS.md: "Everything else under `.work/` (decisions, learnings, the backlog, other units) is edited on main by the lead, from what the branch's agent reports: two branches editing one record grow two copies of it that drift apart (owner, 2026-12-08)".
  - fog-soften `STATE.md:28` says so itself: "Records other than this unit's are the lead's to edit on main (AGENTS.md)".
  - ab501ed3, on fog-soften's branch before its merge, changes D-UHPLHWSKSBGO7K5L, L-5GIKIV5HAOJP4F54 and slice/night's `DESIGN.md`. Its Harvest says "amended on this branch".
  - 994f4275, on no-display-refused's branch, changes D-NBONQOCRU2UWE2FN.
  - 5eb6d128, on pump-live's branch, changes B-3FGUTOQCAHMLI2S6.
  - c1a6f82c and 612ecc3c, on review-40-fixes' branch, change six backlog items, two decisions, the project Log, and devtools' DESIGN and PLAN, limits and devtools-tracer.
- **Wrong side:** the practice, in four of the range's four code merges. No record drifted this time, as no two branches touched the same record. But the rule is the owner's, and the fog-soften task wrote it down and broke it in the same unit.
- **Disposition:** owner call 2. The records stand; landed history is not rewritten.

### 4. Nit — The reference machine's host name is in an open unit again, and B-XWAN, now called a defect on main, is not taken up
- **Check:** 4; PILLARS (one reference machine, named only in its decision); review 33, finding 7 (B-THWL); review 40, finding 9.
- **Evidence:**
  - task/pump-worst `STATE.md:31` (Why, copied from B-3FGU by `dp new --from`): "On <the reference machine's host name>, composing 300 actors…". The same line stands on its branch's tip (e83a2d35), whose Purpose, Scope and Context are filled.
  - `B-XWANJNOWSNDY73G7:12-13`: "Waits under the pull rule unless the lead counts it a defect on main" and "count it a defect on main". No unit has taken it up.
- **Wrong side:** the record, and a check the backlog item says is due. pump-worst's TODO sections on main are not a finding: the branch edits its own unit's documents, and they are filled there.
- **Disposition:** fix on pump-worst's branch, by its worker: "On the reference machine, composing…". B-XWAN, finding 8.

### 5. Nit — Three units were opened with only the project's trailer and no Log line
- **Check:** 4; dev-proc's "Every commit" (a `Work:` line per unit advanced, most specific first).
- **Evidence:** e63ff43a (pump-worst), 873f6b7a (no-display-refused) and 88cc3781 (fog-soften) each carry only `Work: U-BG2G5L2AFA3Y5FQD`, so `dp dig` on each unit starts after its opening. The project Log has no "opened" line for the three. It has one for review-40-fixes (`:407`), as it had for cull-judged (`:400`).
- **Wrong side:** the commits and the Log.
- **Disposition:** fix directly. The project Log gains "2026-12-11 drive: task/pump-worst (U-PAZSVJZ3RHP6ZTM2), task/no-display-refused (U-6GBLWRJZDHPDC7ZO) and task/fog-soften (U-E3FTVRSC4XTMNAUQ) opened (e63ff43a, 873f6b7a, 88cc3781)". From now on, an opening commit carries the new unit's `Work:` line first.

### 6. Nit — measure-test.sh's header claims two proofs the script does not make
- **Check:** 3 and 4.
- **Evidence:**
  - `scripts/measure-test.sh:10-11`, among what it "proves": "every drawn run hands the gate its render path, and bundle-run.sh's drawn list names every run that draws".
  - `scripts/budget.sh` (the gate's comment): the runs that keep no stamp "are refused with no display there too…; with no stamp, no verdict checks what drew them". B-HYBVQ3IN6YLZISO6 carries that gap.
  - no-display-refused's last state, Evidence: "Not added: the review's optional check that every run whose script draws is in `--drawn`". The script's bundled cases try `frame`, `shot` and `pitch` only.
- **Wrong side:** the header.
- **Disposition:** fix directly: "…and every stamped drawn run hands the gate its render path; a bundled run that draws, from bundle-run.sh's drawn list, is refused with no display before it waits (the list itself is not checked against the scripts)…".

### 7. Nit — devtools' DESIGN still lists as a risk that the clicks option cannot press keys
- **Check:** 4; PILLARS Zero drift.
- **Evidence:** devtools `DESIGN.md:63`: "…and the shots must press keys, which the clicks option (`Options.ui_clicks`) does not yet do." `scripts/window-ui.sh:98` and `:164` press `key:devtools`, `key:down`, `key:space` and `key:escape`. The Problem section's "today" is the design's starting point, so it stands.
- **Wrong side:** the DESIGN's Risks bullet.
- **Disposition:** fix directly: "Keyboard navigation in Dear ImGui moves focus in a way the scripted UI shots must wait for; the clicks option presses keys (task/devtools-tracer), and when its key-timing learning is harvested it is written against L-NAOHFXKG7EB6FDVD's three-frame lag (L-VQUQGAEQS4P3WFES)."

### 8. Nit — Two backlog items had a note appended where their text needed replacing
- **Check:** 2; PILLARS Zero drift ("Replace superseded text; do not append amendments to it").
- **Evidence:**
  - `B-NNFFWHQAEXZUY52L:8` still says "both open designs, ts-content and terrain-cull, add to the suite next, inside a 15 s margin". terrain-cull has closed, and the margin was −15 s at review 40 and is +16 s now. Review 40's finding 11 disposition asked for the appended note, so this slip is partly review 40's.
  - `B-XWANJNOWSNDY73G7:12-13`: "Waits under the pull rule unless the lead counts it a defect on main" beside "count it a defect on main".
- **Wrong side:** the records.
- **Disposition:** fix directly.
  - B-NNFF's clause becomes "terrain-cull has since closed and ts-content's design adds to the suite next." Its last note becomes "Counted runs since: 166 s at 4248e14e (review 40), 139 s at ccf5885f (task/review-40-fixes) and 135 s at a2e5d67d (review 41), each step table beside its report or task. Read 3a8cfb16's steps against them."
  - B-XWAN's two scheduling notes become one: "A defect on main (overarching review 40): pump-worst's Why (review 41, finding 4) is the fifth recurrence."

## Ranks
- Every decision changed in range carries `importance: structural`, and each fits:
  - **D-UHPLHWSKSBGO7K5L** (amended): terrain and actor fog, night's look and the light check's boundary.
  - **D-NBONQOCRU2UWE2FN** (Consequences): the display contract of the scripts, deploy and the harness's verdict.
  - **D-3HPAQES75JLJC2T7** and **D-UHPSJ722ZYLIDYK3** (review 40's text fixes only).
  - **D-KFVSEX4SLQPSYIIH** and **D-ZNEPML7YU2PGJMU4** (raised by review 40, the raise in place).
- No decision was added in range. Nothing local gained new leaners, so no raise. No cornerstone move is proposed.

## Check 5: the suite against the rule
- **Measured and counted** (the measuring host, a2e5d67d): 135 s of 151, passed, 3.0 % other CPU, powersave. Window ui 30 s, against 56 at review 40, 29 after review-40-fixes and 30 at review 39. Rust tests 58, window without assets 14, glue 6, client linux 7, unit asan 3. The step table beside review 40's, review-40-fixes' and review 39's is in `…11g-suite-measured.md`. Review 40's Must is confirmed fixed at main's tip.
- **Build host, unmeasured:** 93 s, passed, time not judged; 855 Rust tests run, 8 skipped.
- **Rust tests:** 855 against 855 in main's newest passing run (88cc3781, after pump-live's merge); 208.9 test-seconds against 212.8. Crowd 21.1 s of its 42.0 target, viewer 8.4 of 19.8. The two lossy-link tests read 12.7 and 8.7 s, against 6.8 and 5.7 on CI. They are unchanged in range and the build host was loaded, as review 40 found of review 39's readings. The walk scenario stays at 6.6 s. Against review 40's run the range adds one test that runs (855 against 854).
- **Tests added, each without a server (items 1 and 4):**
  - `core/tests/actor_table.rs`: `a_pump_rows_every_live_actor_by_kind_in_slot_order_on_a_full_and_a_sparse_table`, which pins the pump's rows on full, sparse, refilled and full-again tables.
  - `pump_cost`, `#[ignore]`, a thread-CPU measurement run by name. It prints figures and asserts no time, and its build-host readings are unjudged by its own words.
- **Extended, not added (item 2):**
  - `core/src/content/view.rs`'s validation test takes `fog.to_sky`'s bounds (valid, zero, over one, NaN).
  - `scripts/measure-test.sh` takes the refusals with no display: unbundled, bundled through stand-ins, and deployed. None of them starts a server or a client.
  - `scripts/window-ui.sh`: the two devtools visits ride the `trusted` and `forget` visits. This removes a server start, a client start and a join each, with every assertion and key shot kept. The denied phase shares the `changed` server, whose earlier clients are refused before they load content (L-U66MKZ6KWRNXYS3O). This answers review 40's finding 1, as item 2 asks.
- **Removed:** window-ui.sh's own `devtools` and `devtools-denied` visits; their checks now ride the two visits above. No Rust test was removed.
- **Tests that start a server:** none added. `servers.txt` and `tools/harness/tests` are unchanged. The evidence scripts (pitch, walkers, action, first-person) gain a refusal before they start anything, not a run.
- **Wall time (item 4):** no new assertion.
- **Item 6:**
  - pump-live's claim is a build-host figure, and it says it is judged nowhere.
  - fog-soften argues its cost from the shader change and takes one frame run on each side on the reference machine as a sanity check, the smallest existing drawn run. `scenario-world` draws nothing.
  - no-display-refused has no performance surface, and says why.
- **Item 5:** review 40's finding 2 (the steps `suite-times.sh` does not show) is still the owner's call 2 on the review-40 sheet, with B-UMIDDKZ5WYETJXU3 waiting on it.

## Still open from earlier reviews
- **Review 40:**
  - **Finding 1:** carried out. Both devtools phases ride existing visits; counted at 139 s (ccf5885f) and now 135 s.
  - **Finding 2:** open. Owner call 2 is on drive-calls/2026-12-11-review-40, and B-UMID waits on it.
  - **Finding 3:** limits' Evidence and Harvest carry the sector-cull note. Whether the limits-set sheet does was not checked.
  - **Finding 4:** B-NRAVTN2I7WM2HZQZ, not yet run.
  - **Finding 5:** the three Log lines name roles and drop noclip.
  - **Finding 6:** moot, as pump-live had closed with its sections filled. The shape recurs on pump-worst's main copy, which is by design (finding 4).
  - **Finding 7:** DESIGN, PLAN and window-ui.sh's header are fixed. The key-timing learning is still an unticked Harvest line of the tracer's, now naming what to reconcile.
  - **Finding 8:** D-UHPS names `ControlsContent::validate_keys`.
  - **Finding 9:** the tracer's links are by path, and B-XWAN has its note. Limits' folder name was left to the lead (`STATE.md:51`) and still names the owner's desktop by host. Finding 4 is a new occurrence.
  - **Finding 10:** B-CUJ5HCVDR4HV5HKL, open.
  - **Finding 11:** B-NN2I and D-3HPA are fixed. B-NNFF had its note appended (finding 8).
  - **Finding 12:** cull-judged's line says records only, not counted, and B-LZ2X has the tracer clause. The per-tracer lines are still missing (finding 2).
  - **Owner call 1 (the budget):** the overrun is fixed within 151 s. Whether the owner answered was not checked.
- **Review 35, finding 5** (no anchor pinned, no daily timer): unchanged; B-NRAV carries its cost.
- **Review 35, finding 4 (in part) and finding 7:** B-BCBM is open.
- **Review 33, finding 7:** B-THWL is open. The reference machine's name stands in older decisions and learnings, and in pump-worst (finding 4).
- **Review 36, finding 4:** B-TTSV, B-OR5T, B-NR6T, B-EMEV and B-DK4T are all still open.
- **B-O7CS** (the size trend's backfill): open.
- **B-HYBVQ3IN6YLZISO6** (new in range): the evidence runs that draw keep no stamp, so no verdict checks their renderer.

## Holding
- **The cornerstones against the range's code:**
  - **D-276Z:** fog is the client's picture; no sim or worldgen arithmetic moved.
  - **D-3POL and "content holds the values":** `fog.to_sky` is content, bounded at load (`FogContent`, (0, 1]); the base set says 0.5 and an evidence set pins its own.
  - **D-B55F:** no authority path changed; window ui still asserts the server's grant and denial.
  - **D-EXHB and PILLARS' C API:** validation is the core's; the value crosses in `MorkViewSettings.fog_to_sky`; C draws.
  - **D-KLDR:** no new UI path; the panel tested is the existing Luau screen.
  - **D-PSG4:** pump-live's live list, a second index, was dropped. fog adds a scalar to existing uniforms.
- **One fog for both passes:** terrain and actors take one `Fog` from one `fog_of`, and `fade` computes the fogged share itself, so the distance arithmetic the two shaders each held is now in one place. Fog stays outside the never-darker check: `lit_checked` comes before `fade`, and unlit stays black.
- **The display refusal is one check:** `budget_run_display` asks bundle-run.sh's `drawn` list; `budget_run_measures` asks `measurements` first, so evidence added to `drawn` is not made a measurement. bundle-run.sh, scenarios.sh and trial.sh refuse before they wait. D-NBON's Consequences say the same.
- **Refs:** the new refs (`core/src/content/view.rs#FogContent`, `scripts/budget.sh#budget_run_display`, `core/tests/actor_table.rs#pump_cost`, `core/src/actors/table.rs#pump`) resolve. `dp check` passes.
- **L-3BRX's citation of B-3FGUTOQCAHMLI2S6** was raised by the worker and dropped by the review: an id stays the item's after `dp new --from`, pump-worst names it as its origin, and `dp dig` finds it.
- **The cadence:**
  - pump-live (CI 48825900448), no-display-refused (CI 48834742889) and fog-soften (CI 48838851125) are logged as merges 1, 2 and 3 of 3 since review 40's range end.
  - review-40-fixes (CI 48836724701) says it is not counted.
  - review 40's own merge says records only.
- **Held for the owner, not taken as approval:** fog-soften stays open, awaiting the owner, with its look on a sheet. devtools-tracer stays open too.

## Not checked
- The owner's sheets (fog-soften, review-40, limits-set and the rest), their shots, the demo server, the size trend's lines for the range's merges, and CI's step logs beyond the runs the Log names.
- pump-worst's branch beyond its STATE's Why and opening sections.
- `suite-measured.log`'s nextest progress line (1.4 MB on one line, B-LWY5EGXUKNF5F25H). The steps and the verdict around it were read.
- Old refs the range did not touch, and code outside the range's paths.

## Calls for the owner
1. **Fog's last stretch also turns a lit place with no sky light toward the sky. Judge that case before the look closes?** It goes on the existing fog-soften sheet, beside "look" and "crown".
   - **Recommended:** before the look closes, show one shot of a glow-lit cave wall inside the base set's last stretch (glow-cave-day at its scale with `to_sky` 0.5, beside its pinned 0.05). The owner then sees by day what cave-fog's "darken" had removed. No change to the mechanism unless the shot is unwanted.
   - Alternative: accept the consequence from this note without a shot. It is what "regardless of sky light" says.
   - Alternative: narrow the soften to places with some sky light, leaving lit caves dark to the end. That changes fog-soften's scope and the decision's new bullet.
2. **Records other than a unit's own were edited on its branch in all four code merges. Keep AGENTS.md's rule as written, or allow it?**
   - **Recommended: keep the rule.** A branch reports the record changes in its STATE, and the lead makes them on main after the merge in one commit, as the rule says. The cost is one small lead commit per merge, and it keeps one copy of each record whatever runs in parallel.
   - Alternative: let a branch edit a shared record that no other open branch touches, with the lead checking for others at the merge. This is cheaper, and true of all four merges here, but the check is by hand, and with several branches in flight it is likely to be missed.
   - Alternative: exempt only the lead's own branches (review fixes), whose work is records. This covers review-40-fixes but not the three unit branches.

Already out and still open:
- **Review 40's call 2** (when a non-Rust suite step's growth is judged), on drive-calls/2026-12-11-review-40. Recommended there: one counted run before the merge of a unit that adds or lengthens such a step. Review 40's call 1, on the budget, needs no change now that the run is back within it.
- **B-LZ2X** (`needs: owner`): what a records-only merge owes, and whether a tracer that changes nothing visible owes the demo server, the note and the direction review (finding 2).
- **The limits-set sheet**, its view question carrying review 40's finding 3 note.
- **slice/ts-content's seven calls**, among them the cornerstone wording.
- **task/devtools-tracer's look and feel.**
- **task/fog-soften's look and crown** (call 1 joins them).
- **task/beam's sheet.**
- **The daily scenarios timer and the anchor** (review 35, finding 5).
- **join-split's "playable" moment** and **avatar's feel**, as before.

No settled call was found not to fit.

## Verification
The worker checked every finding against the files after pi's run. Three were changed:
- **Finding 4:** pi filed pump-worst's TODO Purpose, Scope and Context and its empty Next as a Should. On its branch's tip they are filled, and a branch edits its own unit's documents (AGENTS.md), so only the host name stands, as a Nit.
- **Finding 1:** pi also asked for `sky.h:49-50` to be qualified. That comment already puts the last stretch after the darkening, so only the rewrap of `:16` is kept.
- **Finding 7:** pi asked for the DESIGN's Problem section to be reframed too. A design's Problem states where it started, so only the stale Risks bullet is kept.

Two of pi's check 5 figures were not in the inputs and were left out: per-test times on the measuring host, and a count of the ledger's entries.
