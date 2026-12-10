# Overarching review 26 (2026-12-10), range 63594f01..3d209102

Run by pi (openai/gpt-6-astra:medium) on main at 3d209102; findings below as it gave them, then what the lead did with each.

## Dispositions
1. action.sh's own seating: backlog B-FAVMUAPB7MRZ6YTC.
2. The one-byte age in avatar's DESIGN and B-2A7BOWBMRMBGMAOP: fixed; DESIGN points at LastBuild, ACTOR_BYTES, MAX_ACTORS and D-N6QU5CUSP5XM562R; the bandwidth item names the measured rates and keeps the target open.
3. B-NCJNIN7BS6XSXR2M duplicated B-LCRKFUSRH743OFQ5: folded into it and dropped; task/action's citation repointed.
4. B-CIRWSNYZCCMJIJB7's walker notes replaced by what was delivered; avatar's context names locomotion and action as held for the owner; its last-build Harvest line ticked, D-X64KZJS6PXJEYSZI's Consequences cite D-N6QU5CUSP5XM562R.
5. task/action's Evidence links CI run 48484090323's shots and the bandwidth logs on the dert shelf.

## Findings

### 1. Action evidence duplicates the shared player-seating mechanism
**Kind:** code-vs-code  
**Disposition:** Backlog item.

**Sides:** `scripts/action.sh:17–25,35–38` implements its own player list, seating wrapper, lifetime and final liveness check. `scripts/frames.sh:129–147` already provides these through `frames_seat` and `frames_seats_held`; `scripts/pitch.sh:16–18,25` and `scripts/walkers.sh:19–21,39` use them.

The action script is the divergent side. It sources `frames.sh` but duplicates its mechanism, including a separate 4,500-tick lifetime instead of the shared watched-player lifetime. Changes to evidence-player lifecycle now require two implementations to remain consistent.

**Fix:** Make `action_player` a naming-only wrapper around `frames_seat`, remove `action_players` and its private tick count, and use `frames_seats_held` after shooting. Keep the action-specific build arguments in `action.sh`.

### 2. Live actor-wire guidance still describes the rejected one-byte age
**Kind:** docs-vs-code  
**Disposition:** Direct fix.

**Sides:**
- `.work/slice/U-LZQRHTQUBT7L3MAF-avatar/DESIGN.md:117–121` specifies a one-byte age, a 34-byte actor record and capacity for 33 actors.
- `core/src/protocol.rs:138–146,369–379` implements a two-byte age, a 35-byte record and capacity for 32 actors.
- `.work/backlog/B-2A7BOWBMRMBGMAOP-set-the-per-player-downlink-budget-from-a-stated-t.md:8` repeats the 34-byte estimate, says fit is the only bandwidth measurement, and says nothing asserts the budget.
- `server/tests/world.rs:890,1763–1769,1828–1829` contains walking-rate enforcement and the new in-view standing/building measurement and assertions; `.work/task/U-7QX7E6VCSGZ6VZAZ-action/STATE.md:50–57` records its measured result and the subsequent byte-width correction.

The prose is wrong. The implementation deliberately widened the age to avoid truncating supported clips, but the parent design still instructs the next avatar task from the superseded layout. The bandwidth backlog also understates the evidence and enforcement already present.

**Fix:** Replace the obsolete wire arithmetic with references to `LastBuild`, `ACTOR_BYTES`, `MAX_ACTORS` and D-N6QU5CUSP5XM562R. Update the bandwidth backlog to acknowledge the existing measurements and scenario assertions, retaining its genuinely open question: choosing a target connection and enforcing that target under the future actor load.

### 3. The new shared-host world-test backlog duplicates an existing item
**Kind:** records-vs-records  
**Disposition:** Direct fix.

**Sides:**
- `.work/backlog/B-NCJNIN7BS6XSXR2M-world-tests-asserting-the-sim-waited-for-loads-fai.md:5–12` opens work for load-overrun, missed-tick and view-opening assertions that fail under shared-host load and pass alone.
- `.work/backlog/B-LCRKFUSRH743OFQ5-make-the-world-test-s-tick-bound-independent-of-th.md:7–19` already owns those bounds, including the same join-among-seven test, `STEP_LIMIT`, generation-thread deadlines and the distinction between completed CPU-clock work and remaining wall-time work.

The new item is redundant, not a separate defect. Maintaining both splits observations and remediation options for the same tests; the older item additionally carries the relevant owner rulings and completed work.

**Fix:** Fold the new host observations and task/action reproduction into B-LCRKFUSRH743OFQ5, retire B-NCJNIN7BS6XSXR2M, and repoint task/action’s evidence citation. Preserve the existing decisions about which counters remain required.

### 4. Review 25’s walker cleanup was appended rather than applied, and avatar’s current state still lags
**Kind:** records-vs-records  
**Disposition:** Direct fix.

**Sides:**
- `.work/backlog/B-CIRWSNYZCCMJIJB7-commit-a-two-client-scenario-script.md:12–13` still asks for the scripted walker and future retirement of `doll-close`; line 15 says both are delivered.
- `.work/slice/U-LZQRHTQUBT7L3MAF-avatar/STATE.md:27,67` still describes walking shots and action as remaining implementation work and leaves the last-build decision unharvested.
- `.work/task/U-HHY4JEQIQJ7DFSUV-locomotion/STATE.md:28,45–48` records delivered walking shots and waits only for owner judgement.
- `.work/task/U-7QX7E6VCSGZ6VZAZ-action/STATE.md:39,72,75–77` records the action merge and D-N6QU5CUSP5XM562R.

The backlog and parent state are wrong. Review 25 explicitly required replacing the overlapping walker notes; the added completion note leaves the original instructions live. The parent’s current context and Harvest similarly fail to distinguish delivered mechanisms from pending visual acceptance.

**Fix:** Replace the obsolete walker notes with the delivered evidence and retain only the two-windowed-client check. Update avatar’s context to identify locomotion/action as implemented but awaiting their owner judgements, and mark its last-build decision harvested through D-N6QU5CUSP5XM562R. Do not mark visual acceptance complete.

### 5. Action’s owner-review evidence remains in pre-CI, host-local form
**Kind:** docs-vs-code  
**Disposition:** Direct fix.

**Sides:**
- `.work/task/U-7QX7E6VCSGZ6VZAZ-action/STATE.md:46–53` provides `$MORK_BUILD` paths for shots and measurement logs and says CI’s artifact “will carry” the shots; line 72 already records completed green CI and the merge.
- `.github/workflows/ci.yml:117–129` runs `action.sh` and retains its shots.
- `AGENTS.md:41` requires dert links for evidence and a fetched copy of CI shots cited in the unit.

The evidence record is incomplete. The task is now held for the owner’s visual judgement, but its Evidence still points at another checkout’s environment-dependent paths and describes the CI evidence as future work.

**Fix:** Fetch the completed run’s shots with `scripts/ci-shots.sh`, link the fetched action shots and measurement logs through dert, and replace the prospective artifact statement with the actual run and evidence links. Keep the existing distinction between measured two-byte-record bandwidth and the three-byte estimate.
