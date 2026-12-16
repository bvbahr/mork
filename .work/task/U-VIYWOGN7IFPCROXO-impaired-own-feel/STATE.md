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
1. Done (Evidence, "Head-of-line blocking"): blocking is demonstrated; in the steady state on the impaired link at
   margin 0 it holds 71 % of the late inputs. The stream and the longer lead stay as the demonstrated remedy for this
   link; the permanent lead rule is the owner's. Redundant input datagrams (the study's rank 3, which revisits
   D-NQZOY45L24TQMRQ7 and D-Y44D3GMEBBFV7MLS) wait unless that lead proves insufficient or too costly.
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

**Head-of-line blocking of the input stream** (the study's "cheaper experiment", yojimbo-study 2.1). Built from
f880ed76 with a temporary trace (not committed; it adds a tracing-core subscriber and seven event probes at the points
below, and the figures are those of this build's unmeasured runs on a loaded build host). Server: quinn-proto's
`got stream frame` events (stream, offset, length) with a wall-clock stamp, kept for the client's input stream only;
a line when `Inputs::next` returns an input (with quinn's path statistics: smoothed RTT, congestion window,
congestion events, lost packets), when `carry_inputs` pushes it (and whether the ring pushed back), and when
`Sim::take_inputs` begins a tick and pops each input (with `Pilot::receive`'s verdict). Client: a line when the
input is stamped (stamp, heard clock, lead, smoothed RTT), when its 48 bytes are written to the stream (offset, with
the path statistics) and at each replay correction (metres). Same host, so one clock. The headless client runs
as in the trial: demo-horde (margin 0) and `horde-lead-trial` (margin 4), `--hold forward,turn-left --settle`,
1800 ticks after settling, pace 0.3 and 1.0, clean link and 50 ms with 2 % at each end (client seed r, server seed
100 + r), rounds 1 to 3, two runs at a time: 24 runs, none cut. What changed from the study: frames come from the
server's trace alone and the client's write times were added, to separate a delay before the write from a delay
after it. Lateness is the server's `Received::Late` verdict (`Pilot::receive`: stamp before the tick being taken; the
late counts below are the server's and reconcile with the classes). For attribution the deadline proxy is entry to
`take_inputs` on the stamped tick; the drain of the ring can still pop an input that arrives after that entry, so the
proxy is a measurement boundary, not the verdict. A blocked late input was complete by that boundary while its
contiguous stream prefix was not.

Per input, `arrived` is when the last of its 48 bytes first reached the server and `readable` when the contiguous
prefix first covered it; a hole is an interval in which bytes beyond the prefix are present, and an input is held
when `readable` is after `arrived`. Each late input falls in the first class that fits: held behind a hole (complete
by the proxy, prefix not); other (complete and in the prefix by the proxy, still late); client send (complete after
the proxy, claim to write over 5 ms); own bytes delayed (complete after the proxy, arrival more than the link's
nominal one-way delay plus 5 ms after the write: 50 ms on the impaired link, 0 on the clean one); stale clock (none of
those, and the heard clock older than that one-way delay by over 5 ms at the claim); and the rest. This tests delay,
not loss: the trace does not see which packet carried an input. Per run, whole run (the first ~40 inputs included), the
impaired link (50 ms, 2 % at each end), rounds 1 / 2 / 3:

| margin, pace | late | held behind a hole | own bytes delayed | client send | stale clock | other | holes | held | held past deadline | wait p50 / p99 ms | corr. > 1 cm | in a hole's window |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0, 0.3 | 137 / 204 / 138 | 90 / 127 / 83 | 42 / 52 / 43 | 2 / 4 / 8 | 3 / 20 / 4 | 0 / 1 / 0 | 33 / 45 / 30 | 108 / 155 / 100 | 90 / 128 / 84 | 68 / 103, 69 / 197, 68 / 106 | 69 / 103 / 75 | 68 / 97 / 71 |
| 0, 1.0 | 147 / 176 / 151 | 95 / 119 / 90 | 42 / 49 / 47 | 5 / 4 / 8 | 5 / 4 / 5 | 0 / 0 / 1 | 33 / 41 / 31 | 114 / 144 / 110 | 96 / 120 / 91 | 68 / 205, 68 / 197, 69 / 105 | 128 / 153 / 125 | 123 / 151 / 119 |
| 4, 0.3 | 5 / 4 / 3 | 0 / 0 / 0 | 4 / 3 / 3 | 1 / 1 / 0 | 0 / 0 / 0 | 0 / 0 / 0 | 31 / 43 / 31 | 107 / 146 / 109 | 0 / 0 / 0 | 69 / 128, 68 / 107, 68 / 108 | 0 / 0 / 0 | 0 / 0 / 0 |
| 4, 1.0 | 2 / 7 / 4 | 0 / 3 / 0 | 2 / 4 / 4 | 0 / 0 / 0 | 0 / 0 / 0 | 0 / 0 / 0 | 32 / 41 / 33 | 111 / 150 / 108 | 0 / 3 / 0 | 69 / 104, 68 / 188, 68 / 105 | 1 / 4 / 3 | 1 / 4 / 3 |

Clean link, whole runs: margin 0 has 32 to 37 late (client send 29 to 36, stale clock 1 to 2, other 0 to 1; steady
state 0 or 1), no hole, no held input, 0 to 2 corrections over 1 cm; margin 4 has none of any.

A hole's window is from 50 ms before it opened to 150 ms after it closed (a correction reaches the client one way
after the tick that caused it). The union of the windows, clipped to the interval from the first write to the last,
covers 15 to 16 % of it: at margin 0, 63.2 s of 393.2 s whole runs (16.1 %) and 60.8 s of 368.8 s steady state
(16.5 %). Read from the tables (steady state means inputs from the 60th, impaired link, margin 0, both paces, six
runs, unless said):

- **Blocking is demonstrated.** 594 of the 834 late inputs (71 %; 604 of 953, 63 %, over whole runs) were complete at
  the server before their stamped tick's take and readable only after it, held behind an earlier missing byte. They
  were complete a median 29.7 ms before the boundary (p10 26.5, p90 30.9, pooled over the 594). Another 221 (26.5 %)
  arrived after the deadline and more than 55 ms after their write, consistent with delayed delivery or
  retransmission; 4 were delayed before the write, 14 had unusually old heard-clock stamps under the analysis
  threshold, and 1 fell outside those categories.
- Hole durations are consistent with quinn's loss-recovery timing: p50 102 ms, p90 104, longest 237 ms, about one
  round trip. A hole holds 3.4 inputs on average (353 held behind 103 holes, pace 0.3), the held ones waiting 68 ms
  at the median and 103 to 205 ms at p99. A run's mean is 34 holes against 45 upstream packets the client's quinn
  declared lost.
- **The longer lead hides the blocking, it does not remove it.** At margin 4 the holes, the held inputs and their waits
  are the same (107 to 150 held per run, p50 68 ms), but none stays held past its deadline except 3 inputs in one run
  (a hole of 220 ms). What remains late is mostly inputs whose own bytes were delayed (2 to 4 a run). Corrections over
  1 cm fall from 69 to 153 a run to 0 to 4. Pace leaves the holes as they are; full pace turns the same late inputs
  into more corrections (125 to 153 against 69 to 103 at margin 0).
- **Corrections coincide with the holes.** 629 of the 653 corrections over 1 cm at margin 0 (96 %; 616 of 628, 98 %,
  steady state) fall in a hole's window, which covers about 16 % of the time. That is a strong temporal association,
  not proof that each correction was caused by blocking rather than by the delayed input itself.
- **Sending and congestion.** Most steady-state writes and arrivals were prompt; this trace does not isolate transport
  queuing. The claim to the write is 25 us at the median, 4.9 ms at p99 and 21 ms at most; an input arrives a median
  51.3 ms after its write on the impaired link (p95 52.2), and those later are the delayed ones (p99 187 ms). The trace
  marks the completion of the write call, not the packet's departure. No input was pushed back by the server's ring
  (input pushbacks 0 in every run). The lead is 4 ticks at 103 ms of smoothed RTT (8 at margin 4; 1 and 5 on the
  clean link). The client's quinn counted a run's mean of 41 congestion events and 45 lost packets, the server's
  downstream path 43 to 51 and 76 to 82.
- **Start-up.** Start-up also produces late inputs without imposed loss. On the clean link at margin 0, many early
  inputs spend one or two ticks (33 to 65 ms) between enqueue and completion of the stream write: 29 to 36 of the 32 to
  37 late inputs of a run, none of them with an imposed loss. On the impaired margin-0 runs the start-up accounts for
  13, 24, 27 (pace 0.3) and 22, 11, 22 (pace 1.0) of the late inputs, those before the 60th, not all of them
  attributable to the writer. Investigate command service and write delays during visit loading; the wake-up
  mechanism responsible is unknown.

Limits: the trace times the server's endpoint when quinn processes a packet, not the socket; the deadline proxy is a
boundary (above) and includes the sim's own tick lateness (p99 0.1 to 7.7 ms across runs on this loaded host, no tick
missed); the hole windows say which corrections come at a hole, not that each is one input's fold; one seed set; the
host was loaded (load 14 on 16 cores).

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
- [ ] learning: reliable ordered input delivery can hold complete, otherwise timely inputs behind a missing earlier
  byte; extra lead absorbs much of the recovery delay without removing the blocking. Cue: impaired-own-feel
  head-of-line evidence, quinn stream-frame offsets and stamped-tick takes
- [ ] backlog: consider redundant input datagrams if the owner's accepted lead is insufficient or its added
  application delay is unacceptable; revisit D-NQZOY45L24TQMRQ7 and D-Y44D3GMEBBFV7MLS
- [ ] backlog: investigate early-visit enqueue-to-write delay, reproducible without imposed loss
- [ ] process: the temporary measurement method (quinn stream-frame subscriber, probes at the client's stamp and
  write and the server's read, push and take) is a cue if another comparison needs it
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
- 2026-12-16 head-of-line measurement: 24 runs (clean and impaired, margins 0 and 4, pace 0.3 and 1.0, three rounds);
  blocking demonstrated: 71 % of the steady-state late inputs on the impaired link at margin 0 held behind a hole,
  26.5 % delayed in their own right; the longer lead absorbs the holes without removing them (Evidence)
