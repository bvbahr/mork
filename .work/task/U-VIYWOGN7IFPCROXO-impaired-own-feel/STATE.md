---
phase: execute
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - claude
created: 2026-12-16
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
This branch merges as is: the content margin, default 0, plus the `horde-lead-trial` set. D-3DHMLFXBHQKGS7FD stays as
it is, the lead derived. After it, in this order:
1. Measure input-stream head-of-line blocking directly: quinn-proto's `got stream frame` trace of the server's input
   stream, the holes and the inputs held behind them, correlated with lateness and corrections. On the clean and
   impaired links, margins 0 and 4, full pace included. This is the "check further" the owner chose, and the study's
   corrected first idea (shelf yojimbo-study/yojimbo-study.md).
2. A playable trial of early Tick plus server-side BBR, compared with Cubic (the branch
   `task/impaired-own-feel-clock-carriers` holds the early Tick).
3. The owner's remark that movement looks jagged while walking, which may be the own-pose corrections rather than the
   camera, is evidence for 1.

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
camera eye. In the baseline trace the clock carriers always shared their losses; sending the Tick early reduced that,
and the remaining gaps followed the congestion control (below).

**Mouse-look** uses local facing even when an input is skipped (`client/src/walk.c#walk_step`;
`client/src/window_main.c#place_camera`; D-HR6SQVUPUB32GVK5). Scripted turning in place showed no positional
corrections; it did not measure mouse-to-frame response. Positional corrections while turning and walking are a
candidate explanation for the owner's report. Before prediction the player saw the server's delayed pose rather than
a previously shown prediction being corrected; whether that accounts for the perceived change needs the owner's
replay.

The proposal and its review: astra reviewed the diagnosis on 2026-12-16 and corrected it to the text above.

**The trial lead** is `input_lead_margin_ticks` in `client.json` (`content/local/client.ts`, 0 by default): ticks added
to `lead_ticks` before the server's allowance cuts it. The set `horde-lead-trial` is `demo-horde` with 4. Headless
client against a local server of `demo-horde`, the owner's link (50 ms and 2 % at each end, seeds `r1`/`r2` for round
r), 1800 ticks (about 58 s after settling), pace 0.3 turning left; three rounds, runs interleaved with the clock-gap
runs below, so the host's load was shared. Server stop counter for late inputs; corrections by the replay's counters:

| client | round | inputs late | corrections > 1 cm | largest |
|---|---|---|---|---|
| margin 0 | 1 / 2 / 3 | 139 / 145 / 161 | 63 / 68 / 72 | 55 / 80 / 474 mm |
| margin 4 | 1 / 2 / 3 | 16 / 4 / 5 | 8 / 0 / 1 | 117 / 4 / 11 mm |

Margin 4 reduced late inputs from 139–161 to 4–16 and corrections over 1 cm from 63–72 to 0–8; the residual
attributable to loss is unknown without a matching loss-free run at margin 4 (the clean runs above, 31–36 late, were at
margin 0). At margin 0 the default reproduces `lead_ticks` bit for bit (tests above); behaviour at margin 4 on a clean
link was not measured.

**Do the clock carriers share a packet?** The baseline trace is consistent with shared packets but does not establish packetisation. The sim queues the `Tick`
datagram first in each client's outbox and the actors datagrams after it in one pass, and the session task sends them
in one synchronous loop, so quinn is likely to have coalesced them into one UDP packet, which the link conditioner and
a real link lose whole; the trace shows the outcome, not the packetisation. A client trace of every datagram's arrival
(not committed) over seven runs on the owner's link (the first, then the three rounds at each margin), ticks after
settling: the `Tick` lost 32, 36, 34, 48, 27, 41 and 45 times, the actors header lost exactly as often, and every loss
of one carrier was a loss of both. In the first run the two arrived within 110 us of each other for all 1707 ticks.
Gaps over 50 ms between advances of the heard clock (the newest tick of either carrier), per run of about 58 s: 39–59;
of those, 27–47 were a tick lost on both carriers and 6–13 other (a delivery that came in bursts).

**Sending the Tick early** as the tick begins, before its work (`announce_tick`, branch
`task/impaired-own-feel-clock-carriers`; the test there fixes the queue order, not the transport's packetisation),
substantially reduced losses of both carriers: 0–9 a run against 32–48. Per run, owner's link, three rounds each:

| server | congestion control | gaps > 50 ms | of them a tick lost on both carriers |
|---|---|---|---|
| before | quinn's default (Cubic) | 43 / 39 / 59 (m0), 40 / 50 / 56 (m4) | 34 / 33 / 47, 27 / 41 / 44 |
| the Tick sent first | Cubic | 35 / 56 / 46 (m0), 20 / 39 / 59 (m4) | 0 / 9 / 4, 4 / 1 / 3 |
| before | BBR (probe, not committed) | 34 / 30 / 37 | 34 / 30 / 37 |
| the Tick sent first | BBR (probe) | 0 / 6 / 2; 2 / 2 / 0 | 0 / 4 / 2; 2 / 2 / 0 |

Over the six Cubic runs of each, gaps from losing both fell from 226 to 21, and the totals went from 287 to 255 with
the runs overlapping: no consistent improvement in the total. The other gaps rose from 6–13 to 16–56 a run. A
hypothesis, not tested beyond the BBR rows: with more packets there are more loss events, each cuts Cubic's congestion
window, and quinn holds datagrams back against it (a latency-only link showed no gap in either server, 0 in 4 runs).
BBR alone left 30–37 gaps; only the combined probe (Tick sent first, BBR) consistently gave 0–6, on this workload and
these 3 rounds. Neither change is a settled rule (no decision names the congestion control), so a transport change is
for the owner. Corrections, late inputs and their maxima did not move with the carriers in these runs, only with the
lead margin. These are intervals of the heard clock, not rendered frames or mouse-to-frame response.

**The suite's measured run.** The set `horde-lead-trial` adds a set to the content and actor fixtures step
(`scripts/test.sh`), so AGENTS.md "Adding a test" item 5 asks for one counted `mise run suite-measure` before the merge,
with its step lines here. The lead took it from the build host on the measuring host at 0cd5eafc (quiet host, 2.2 %
other CPU): exit 0, "the suite took 121 s of its 151 s budget (measured)". Step lines, in seconds: content and actor
fixtures 29, unpack assets 2, build harness 0, build rust tests 114, build linux 35, build asan 11, build ui analyzer
0, measurement glue 9, prune builds 0, wall check 1, server ledger 0, rust tests 72, rust doc tests 1, client linux
7, unit linux 1, ui analyze 0, ui linux 1, window without assets 6, window ui 6, window play 5, client asan 6, unit
asan 4, ui asan 2.

Against the records: no measured run of main with a "content and actor fixtures" line is held in `.work` (a search of
it for that step name finds no figure), so the step's 29 s has no baseline to be compared with and no difference can be
stated. The records hold only whole-suite figures: 119–122 s on CI and 97 s on a loaded build host (test-shape PLAN),
100 s unmeasured (crowd-draw). The set adds one more content build and validation to that step; its share of the 29 s
is not known without a measured run of main for the step.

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
- [ ] decision: when the owner settles a permanent input-lead rule, D-3DHMLFXBHQKGS7FD changes to name the rule and
  `input_lead_margin_ticks` as its knob, or the margin leaves content for a derived rule; the trial lives in
  `client.json` and the set `horde-lead-trial`
- [ ] decision: the server's congestion control (quinn's default Cubic) and the Tick's early send, decided together:
  only both together consistently gave 0–6 clock gaps on the owner's link (see the evidence); no decision names either
- [ ] decision: the lead stays derived, margin 0 by default, until the measurements decide
- [ ] backlog: redundant inputs on datagrams, conditional on the head-of-line trace of the input stream (Next, 1)
- [ ] learning: early Tick announcement reduced coincident losses; under Cubic, other gaps increased. Additional
  packets and congestion-window effects are hypotheses.

## Log
- 2026-12-16 initialized
- 2026-12-16 phase initialize → execute
- 2026-12-16 reproduced without a person; two causes named, both needing a settled rule changed: proposals A and B
  for the owner, held for the ruling and the replay
- 2026-12-16 owner (sheet 2026-12-16-impaired-own-feel): lead-remedy = trial-longer-lead; clock-gaps = now
- 2026-12-16 trial lead built: client.json input_lead_margin_ticks (default 0), set horde-lead-trial at 4
- 2026-12-16 clock carriers measured: early Tick announcement reduced coincident losses; under Cubic, other gaps
  increased. Additional packets and congestion-window effects are hypotheses. Only early Tick announcement combined
  with BBR consistently yielded 0–6 gaps per run. Trial lead measured at margin 0 and 4
- 2026-12-16 review r1 fixes: evidence worded as observations
- 2026-12-16 the lead took a passing measured suite run at 0cd5eafc (121 s of 151 s); step lines in Evidence
- 2026-12-16 owner (sheet 2026-12-16-lead-trial): trial-feel = better and acceptable; "perhaps we'll revisit later -
  it's not perfect, but then again, the state leading to it being like that isn't the normal, i hope (i.e. my internet
  connection should be more stable)"
- 2026-12-16 owner (sheet 2026-12-16-lead-trial): trial-look = smooth in both; "when walking, the jaggedness from the
  movmenet makes it feel like the camera is jagged too, but looking closer, likely not the camera itself"
- 2026-12-16 owner (sheet 2026-12-16-lead-trial): lead-rule = keep today's default (margin 0) while we check the trial
  further
- 2026-12-16 owner (sheet 2026-12-16-lead-trial): clock-carriers = build a separate playable trial of early Tick plus
  BBR
