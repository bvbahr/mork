# Overarching review 25 (2026-12-10)

Range 694ac49c..7f13c00d (pi, deb15): task/day, the two leads' mains reconciled, task/measure-contract scrapped, task/trial-rungs' players fix, task/locomotion-shots. Five findings, all fixed directly in the commit that adds this report: night's state and task 7 judge against the confirmed budgets; D-ACRGUUGY43XFEXGW refs the game clock and is structural; B-CIRWSNYZCCMJIJB7 narrowed to the two-windowed-client check; B-VRP67MFGP7V6DLPL narrowed to lit cave fog, needs the owner; D-4Y4EBIKXBMFBDA77 drops its copied schema list. The findings as pi gave them:

### 1. Night’s remaining measurement plan still treats confirmed budgets as deferred
**Kind:** records-vs-records  
**Disposition:** Direct fix.

**Sides:**
- `.work/slice/U-UPRHFJO5K7EPJW3G-night/STATE.md:31–32` says the reference machine’s budgets remain open.
- `.work/slice/U-UPRHFJO5K7EPJW3G-night/PLAN.md:180–184` tells task 7 to report, not accept, its numbers and refers to a pending budget call.
- Against `.work/decisions/D-CBCY4M2MH23FPM7A-performance-budgets-on-the-reference-machine-60-fp.md:20–25` and night’s own `PLAN.md:15–17`, which say the owner confirmed the budgets and valid measured runs are judged against them.

The slice records are wrong. Review 24’s ruling was applied to the plan’s introduction and design, but not to the state’s constraints or task 7’s actual instructions. This is an incomplete application of the settled answer, not a new budget question.

**Fix:** Replace the remaining deferral language with judgement against the confirmed budgets. Retain the requirement to record gaps or propose changes to the owner; do not make reporting alone stand in for meeting the applicable criteria.

### 2. The game-time decision’s only implementation reference misses the new game clock
**Kind:** code-vs-records  
**Disposition:** Direct fix.

**Sides:**
- `.work/decisions/D-ACRGUUGY43XFEXGW-game-time-runs-exactly-while-a-server-runs-and-nev.md:1–9,20–24` remains local-ranked and references only `server/src/sim.rs`.
- `core/src/world/day.rs:118–133` implements the game-time factor and tick-to-game-time conversion.
- `capi/src/state.rs:1234–1249` derives the client’s sky from that clock.

The record’s indexing and importance now lag the implementation. The sim reference locates the scheduling input, not the game-time rule that day/night now implements. The decision also governs clocks, future long actions and save continuation across units, rather than one local mechanism.

**Fix:** Retain the sim reference where useful, add references to `Day::game_ms` and the content-owned factor, and rank the decision `structural`. The decision’s behaviour need not change.

### 3. The two-client backlog still asks for the walker script that just landed
**Kind:** docs-vs-code  
**Disposition:** Direct fix.

**Sides:**
- `.work/backlog/B-CIRWSNYZCCMJIJB7-commit-a-two-client-scenario-script.md:12–14` says a moving scripted walker remains to be built and that `doll-close.sh` should retire afterwards.
- `scripts/walkers.sh:18–39` seats moving players and shoots them from a windowed watcher.
- `.github/workflows/ci.yml:107–118` runs that script in Scenarios.
- `.work/task/U-HHY4JEQIQJ7DFSUV-locomotion/STATE.md:45–48` records the delivered shots and retirement of doll-close.

The backlog is wrong. It duplicates delivered work and points to a locomotion Next that now waits only for the owner’s gait judgement.

**Fix:** Replace the overlapping walker notes with the delivered evidence and leave the genuinely outstanding two-windowed-client check. Distinguish the pending visual acceptance from the already implemented shot mechanism.

### 4. The cave-fog backlog describes behaviour the new shader no longer has
**Kind:** docs-vs-code  
**Disposition:** Direct fix; retain any remaining visual question for the owner.

**Sides:**
- `.work/backlog/B-VRP67MFGP7V6DLPL-darken-fog-in-caves.md:8–11` says fog fades to sky colour everywhere, making dark cave walls glow.
- `client/src/sky.h:32–44` explicitly keeps unlit fog black.
- `client/src/terrain.c:164–165` uses that shared fade function.

The backlog’s blanket description is stale. Task/day fixed the zero-light case; lit cave surfaces still fade toward sky colour, so the broader aesthetic question is not necessarily finished.

**Fix:** Record the unlit case as implemented and narrow the item to whether *lit* cave fog should depend on sky exposure. Keep that residual look judgement with the owner rather than closing the entire item or scheduling the black-fog fix again.

### 5. The protocol-identity decision’s copied schema list already excludes `time.json`
**Kind:** code-vs-records  
**Disposition:** Direct fix.

**Sides:**
- `.work/decisions/D-4Y4EBIKXBMFBDA77-the-wire-s-identity-is-a-digest-of-the-source-that.md:23` enumerates the shared schemas as `actors,assets,blocks,dolls,worldgen` and says the source test holds the list to exactly these.
- `core/src/protocol.rs:68–85` includes `content/time.rs` in `PROTOCOL_SOURCES`.
- `PILLARS.md:35–39` requires lists to live in their enforcing code rather than copied prose.

The code is correct; the record’s copied enumeration is wrong after task/day. Its general rule—include every shared schema—still holds.

**Fix:** Remove the concrete file enumeration and retain the rule, the `PROTOCOL_SOURCES` reference and the test cue. Adding `time` to the prose would only defer the same drift until `items.json` lands.
