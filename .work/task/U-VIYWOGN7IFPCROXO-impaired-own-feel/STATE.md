---
phase: execute
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - claude
created: 2026-12-16
awaiting: owner
success_criteria:
  - 'The cause is found and named: mouse-look and the own walk, each on its own path, at the owner''s link.'
  - On that link, the owner judges mouse-look smooth and the own walk acceptable.
---

# task/impaired-own-feel

## Purpose
Find and fix why the own walk and mouse-look feel jagged on the owner's impaired link (50 ms and 20 permille at each end), found in the horde tracer's play.

## Scope
In: reproducing the owner's impaired link without a person, naming each cause of the jagged own walk and mouse-look
with its figure, and fixing what the settled rules allow.
Out: changing a settled rule (the input lead, the correction snap, overdue folding, the input transport): those go to
the owner as proposals (Next).

## Context & constraints
The input lead (D-3DHMLFXBHQKGS7FD), overdue folding (D-WOOMKLKSYA4SIZUH), the replay's restart (D-NTKW5HHXYHUXCDWG),
the step ease (D-BWD3ZZNLOFHRNKOO), the local facing (D-HR6SQVUPUB32GVK5) and inputs on a stream of their own
(D-NQZOY45L24TQMRQ7, D-Y44D3GMEBBFV7MLS) stand.

### Origin
Promoted from backlog: B-FPSR2JNWHGAVWK66 Own walk and mouse-look feel jagged on the impaired link

### Why
The owner played the horde demo (8ebe72a6) on the impaired server (50 ms and 20 permille at each end). The own avatar's movement and the mouse-look were "very jagged/laggy": the latency really shows on those inputs. Mouse-look in particular should not wait on the link at all. Every multiplayer feature is judged through this feel, so a cause should be found before more play is judged at the owner's link.

### Done-when
- The cause is found and named: mouse-look and the own walk, each on its own path, at the owner's link.
- On that link, the owner judges mouse-look smooth and the own walk acceptable.

### Notes
- Server stop counters from the same session: `inputs: late 466` on the impaired server against 3 on the clean one; `pressure: want pushbacks 181` against 86.
- The owner's earlier stepping-ease report said it did not feel like this before the prediction additions.
- What to check first: whether the shown pose falls back to the server's pose (the `walk` count on F3), and whether yaw goes with it. Also whether late inputs fold (D-WOOMKLKSYA4SIZUH) and lose the steps they held.
- Read first: D-3DHMLFXBHQKGS7FD, D-WOOMKLKSYA4SIZUH, D-NTKW5HHXYHUXCDWG.
- Sheet: drive-calls/2026-12-16-horde-play, question horde-placement, the owner's comment.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Held for the owner's ruling on the input lead and replay in play. No production code has changed. The upstream-loss
remedy proposed changes a settled rule; the downstream clock-delivery question remains open. Sheet:
drive-calls/2026-12-16-impaired-own-feel.

- **A, recommended: trial a longer input lead** (four extra ticks at rtt-100, as the experiment) in play before
  choosing a permanent lead rule; it changes D-3DHMLFXBHQKGS7FD. Doubling as a general rule is not what the
  experiment tested.
- **B: inputs as redundant datagrams**, the lead kept; changes D-NQZOY45L24TQMRQ7 and D-Y44D3GMEBBFV7MLS. Not measured.
- **C: keep today's lead while measuring a narrower allowance** across clean, delayed and lossy links.
- **Missed clock updates:** investigate separately: whether the Tick message and the actors header, the two carriers
  of the server tick, are lost together.
- **The owner's replay** on the impaired server judges the feel (success criterion 2), steps on the sheet.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
**Reproduction.** The headless client against a local server, built from 696204e5 with a temporary trace of every
pose shown (each pose with its time and the replay counts; not committed), 1800 ticks (about 57 s after settling) per
run. The scripted player walks a circle (`--hold forward,turn-left --pace 0.3 --settle`), which turns the facing on
every input as a mouse does. Runs: clean; 50 ms at each end only; 2 % loss upstream only; 2 % loss downstream only;
the owner's link (50 ms and 2 % at each end). Base content, then the same on demo-horde. Per run:

| link | upstream datagrams lost | inputs late (server) | corrections > 1 cm | > 5 cm | largest | eye held > 50 ms |
|---|---|---|---|---|---|---|
| clean | 0 | 36 | 0 | 0 | 0 | 0 |
| 50 ms each end | 0 | 33 | 0 | 0 | 0 | 0 |
| 2 % downstream only | 0 | 9 | 0 | 0 | 0 | 33 |
| 2 % upstream only | 66 | 185 | 68 | 1 | 54 mm | 0 |
| the owner's link | 52 | 182 | 80 | 0 | 29 mm | 35 |
| demo-horde, clean | 0 | 34 | 0 | 0 | 0 | 0 |
| demo-horde, the owner's link | 53 | 178 | 86 | 2 | 500 mm | 38 |
| the owner's link, full pace | 52 | 179 | 147 | 51 | 1.0 m | 36 |

The 33–36 late inputs come on the clean and latency-only links alike, so not from loss. No run left the replay for the
server's pose while on open ground (fallbacks 0, stalls 0); the `walk` count is not the cause here. The trace records
calls that update the pose (`CoreApi::show`, on rebasing and extending alike), not rendered frames, and the headless
client pumps every 1 ms, so it says nothing of frame cadence; a correction counted at a rebase is not necessarily a
separate visible snap.

**Cause 1, the walk:** loss of upstream packets carrying reliable input-stream data can hold later inputs behind the
missing bytes (D-NQZOY45L24TQMRQ7). The server continues the held intent and folds inputs when they arrive
(D-WOOMKLKSYA4SIZUH); the replay uses the same due rule (`applied_at` in `server/src/pilot.rs#apply_due` and
`core/src/predict.rs#advance`) but initially assumes the inputs will be available at their stamps. A new
authoritative base can therefore correct a pose already shown. Changing facing while moving makes this disagreement
frequent. The runs show a strong association between upstream loss, late arrivals and corrections, not one correction
per late input or a fixed number of late inputs per lost datagram. Figures: late inputs 33–36 without upstream loss,
178–191 with it, for 52–66 upstream datagrams lost; corrections over 1 cm only with upstream loss (68–93 a minute at
pace 0.3; 147, 51 of them over 5 cm and the largest 1.0 m, at full pace).

Experiment (lead raised by k ticks, the owner's link, pace 0.3): k 0: 191 late, 91 corrections over 1 cm, largest
500 mm; k 3: 43, 3, 500 mm; k 4: 1, 0, under 1 mm; k 5: 4, 0, under 1 mm; demo-horde k 4: 7, 1, 11 mm. Adding four
ticks to the existing lead greatly reduced late arrivals and corrections on the tested link at pace 0.3. This equals
doubling when the unclipped existing lead is four ticks; the trace did not record the actual lead or smoothed RTT.
The sweep did not test the proposed general rule, full pace with the longer lead, or its effect on clean links. One
demo-horde run still had an 11 mm correction.

**Cause 2, moving-pose cadence:** downstream loss coincided with 33–38 intervals over 50 ms between changes of the
recorded pose per run, versus none without downstream loss; lead + 4 left them as they were (33). If neither the Tick
message nor the actors header advances the heard clock in time, no new stamp is made; with a steady lead, the next
clock can advance the pose by two steps. The trace records calls that update the pose, not rendered frames or the
camera eye. Independent delivery of the clock carriers remains to be checked.

**Mouse-look** uses local facing even when an input is skipped (`client/src/walk.c#walk_step`;
`client/src/window_main.c#place_camera`; D-HR6SQVUPUB32GVK5). Scripted turning in place showed no positional
corrections; it did not measure mouse-to-frame response. Positional corrections while turning and walking are a
candidate explanation for the owner's report. Before prediction the player saw the server's delayed pose rather than
a previously shown prediction being corrected; whether that accounts for the perceived change needs the owner's
replay.

The proposal and its review: astra reviewed the diagnosis on 2026-12-16 and corrected it to the text above.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] learning: on a reliable ordered input stream, upstream loss holds later inputs behind the missing bytes past a
  one-round-trip lead, and a facing that changes every input makes the resulting folds show as corrections
- [ ] backlog: the predicted-walk route turns the facing only at leg changes; a leg that turns it every tick, as a
  mouse does, is what shows fold corrections (the measure for Proposal A)
- [ ] backlog: the headless client's visit never looks from the player (`visit_look_from` is the windowed client's
  alone), so a scripted walk that leaves the spawn's chunks stalls on every base in the server's pose (1300–1700
  stalls a minute in a shaft some 40 m below the spawn, clean and impaired alike), which spoils a headless walk's figures
- [ ] backlog: B-2SFODPHMAM4DUM7V may share this mechanism. Keep it open until the key-change case itself shows no
  visible correction under its specified impairment. Compare repeated clean and impaired runs of the existing route
  with a continuously turning leg, recording actual RTT and lead, late arrivals, correction counts and maxima, replay
  work and fallbacks. Include full pace and the original key changes. The owner's judgement remains the acceptance
  test for feel.

## Log
- 2026-12-16 initialized
- 2026-12-16 phase initialize → execute
- 2026-12-16 reproduced without a person; two causes named, both needing a settled rule changed: proposals A and B
  for the owner, held for the ruling and the replay
