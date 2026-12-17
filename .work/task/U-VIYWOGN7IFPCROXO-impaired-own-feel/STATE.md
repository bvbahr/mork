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
The owner judged the tick first with BBR steadier on the impaired link (drive-calls/2026-12-17-demo-looks, steadier), and BBR is now measured on a constrained path (Evidence, "BBR on a constrained path"). The owner compared BBR with the tick first against the default (Cubic without the tick first); both baselines are in the table. BBR with the tick first cut the median gaps over 100 ms in all four constrained cells against both baselines, and far fewer corrections, yet it overshoots the rate (35-65 % of what it offers is tail-dropped at the 100 ms queue, 44-59 % at 250 ms), declares 1.1 to 4 times the lost packets, and where two clients saturate the limit its worst gaps are long: the medians of the runs' longest gap are 454 ms and 1233 ms (500 and 300 kbit/s, 100 ms queue) against 156-175 ms and 259-260 ms for Cubic, and the observed extremes are 1472 ms for BBR and 562 ms (tick-first Cubic) and 508 ms (default Cubic) for Cubic, with Cubic's clock instead near 10 Hz. A queue of 250 ms does not remove the long gaps (medians 778 and 323 ms, extreme 1357 ms) or the waste. The experiment does not show how two clients share the link (Evidence). Turning both on is the owner's call; the queue depth of the conditioner is a fixed choice the figures depend on, and the measured run on the reference machine is still owed. The adaptive lead stays a depth unit under told, behind the frontier.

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

**The tick first and BBR** (the owner's trial of the clock carriers, 2026-12-16). quinn 0.11.12 / quinn-proto 0.11.19
carries `BbrConfig` in the default build, marked "Experimental! Use at your own risk" and nothing needs enabling: the
server sets it per connection (`TransportConfig::congestion_controller_factory`), so it is usable as a trial.
Both changes are server content, `sending.congestion` (`cubic`, the default, or `bbr`) and `sending.tick_first`
(`false`), and the set `horde-tick-bbr` is `demo-horde` with `bbr` and `true`. For the figures below the two alone
were temporary sets (`demo-horde` with only `{sending: {tick_first: true}}` or only `{sending: {congestion: 'bbr'}}`;
not committed). These 40 runs are a diagnostic comparison, not a measured result: the suite's measuring host was
used as a quiet machine, but the runs were not taken under the reference-machine deploy and validity protocol
(D-P3OJF4OCK3VFPXCE), the trace and server were temporary, and the path was unconstrained and packetisation unseen.
They are evidence for offering the playable trial, not a judged performance claim; a permanent transport change on
performance grounds needs the reference-machine route first. Method: the headless client against a local server of the set on the quiet measuring host (load 0.4
on 4 cores; the build host's load of 47 put 40 gaps over 50 ms on a clean link, so it could not be used), one run at a
time, runs interleaved by round over the four sets; built from 06f0772e with a temporary trace (not committed: the
client's datagram arrivals by tag, tick and part, the replay's corrections over 1 cm and stalls, the settle instant,
and, every 100 ms, the server's quinn path statistics: smoothed RTT, congestion window, congestion events, lost and
sent packets). `--settle --hold forward,turn-left --pace 0.3` (and 1.0), 1800 ticks after settling (about 60 s),
the owner's link (50 ms and 2 % at each end; client seed r, server seed 100 + r), five rounds at pace 0.3, two on the
clean link, three at full pace; a gap is the time between advances of the heard clock (the newest tick of either
carrier, as before). Per run over the settled leg, rounds in order; `Cubic` is the default (`demo-horde`):

| link, pace | server | gaps > 50 ms | > 100 ms | longest gap ms | ticks lost on both carriers | late inputs | corrections > 1 cm | largest mm | replay stalls |
|---|---|---|---|---|---|---|---|---|---|
| clean, 0.3 | all four | 0 | 0 | 35-38 | 0 | 22-36 | 0 | 0 | 0 |
| impaired, 0.3 | Cubic | 36 / 50 / 48 / 36 / 47 | 2 / 3 / 0 / 0 / 5 | 105 / 104 / 72 / 100 / 104 | 33 / 43 / 40 / 33 / 37 | 133 / 180 / 144 / 172 / 148 | 55 / 86 / 61 / 82 / 66 | 35 / 500 / 26 / 500 / 501 | 0 |
| impaired, 0.3 | the tick first, Cubic | 77 / 98 / 85 / 72 / 71 | 6 / 1 / 15 / 13 / 1 | 104 / 103 / 130 / 129 / 104 | 6 / 5 / 8 / 5 / 3 | 193 / 274 / 177 / 214 / 198 | 75 / 104 / 68 / 89 / 79 | 134 / 500 / 269 / 429 / 500 | 0 |
| impaired, 0.3 | BBR | 36 / 34 / 43 / 42 / 36 | 0 / 0 / 1 / 1 / 0 | 69 / 68 / 102 / 100 / 68 | 36 / 34 / 44 / 43 / 36 | 160 / 189 / 176 / 213 / 154 | 66 / 77 / 72 / 96 / 70 | 500 / 80 / 108 / 500 / 61 | 0 |
| impaired, 0.3 | the tick first, BBR | 0 / 1 / 1 / 2 / 2 | 0 | 36 / 66 / 67 / 67 / 67 | 0 / 1 / 1 / 2 / 2 | 166 / 206 / 159 / 204 / 194 | 67 / 77 / 62 / 84 / 79 | 136 / 54 / 500 / 500 / 135 | 0 |
| impaired, full | Cubic | 43 / 48 / 45 | 3 / 6 / 6 | 102 / 104 / 104 | 36 / 33 / 29 | 143 / 142 / 229 | 114 / 112 / 195 | 477 / 886 / 502 | 0 |
| impaired, full | the tick first, Cubic | 80 / 84 / 75 | 1 / 3 / 5 | 101 / 104 / 131 | 3 / 6 / 4 | 220 / 173 / 239 | 165 / 136 / 181 | 583 / 475 / 503 | 0 |
| impaired, full | BBR | 24 / 39 / 43 | 1 / 0 / 0 | 100 / 69 / 68 | 25 / 39 / 43 | 190 / 161 / 198 | 121 / 93 / 154 | 275 / 503 / 502 | 0 |
| impaired, full | the tick first, BBR | 1 / 2 / 1 | 0 | 67 / 67 / 66 | 1 / 2 / 1 | 159 / 142 / 227 | 110 / 92 / 155 | 512 / 268 / 503 | 0 |

The server's quinn statistics over the settled leg, impaired, pace 0.3, rounds in order (smoothed RTT 103 ms in every
run, clean 0 to 1 ms): congestion window (median) Cubic 5.5 to 5.8 kB with a floor of 3.2 to 3.7 kB, the tick first
under Cubic 5.5 to 5.8 kB with a floor of 2.9 to 3.3 kB, BBR 1.9 to 2.0 MB (floor 1.06 to 1.09 MB), the tick first
under BBR 1.97 to 2.0 MB. Congestion events: Cubic 32 / 44 / 40 / 33 / 37, the tick first under Cubic 67 / 74 / 66 / 66
/ 65, BBR 36 / 34 / 44 / 43 / 37, the tick first under BBR 80 / 80 / 65 / 85 / 70; lost packets 65-76, 92-103, 67-82
and 102-122; packets sent by the server 3.4 to 3.5 k, 4.7 to 4.9 k, 3.6 k, 5.5 k, bytes sent by it 2.43 to 2.46 MB,
2.46 to 2.50, 2.68 to 2.70, 2.74 to 2.79. The conditioner has no bandwidth limit, so BBR's window is its bandwidth
estimate over an unconstrained loopback and says nothing about a constrained path.

Told stream: the ticks whose header or a part was not heard (a tick's actors are one or two datagrams, lost
independently at 2 %), 33-44 for Cubic, 36-46 for the tick first under Cubic, 34-44 for BBR and 31-41 for both: not
moved. Gaps over 100 ms between completed ticks of the told stream: 10 over the five rounds under Cubic (2 / 3 / 0 /
0 / 5), 38 for the tick first under Cubic, 2 for BBR, 1 for both. Chunk streaming through the join
(`connect-to-playable`, ms, impaired, five rounds): Cubic 5296-6580, the tick first under Cubic 5280-6824, BBR
4315-4928, both 4529-5043; clean 2.85-3.10 s for all four.

What the diagnostic figures say, none of it a judgement of feel or a measured result:
- The clock's gaps over 50 ms fall from 36-50 a minute to 0-2 only with both changes; each alone leaves them (BBR) or
  nearly double them (the tick first under Cubic). The mechanism is consistent with the figures, not proved: the early
  wake gives the transport the chance to send the tick in a packet of its own, which it need not do (the trace does
  not see packetisation), and the ticks lost on both carriers fall from 33-43 to 0-2; under Cubic the packets sent
  rose about 41 % (3.4 k to 4.8 k), congestion events roughly doubled with the window near its floor, and the
  datagrams came in bursts (gaps not due to a coincident loss 67-93 for the tick first under Cubic against 3-10 for
  Cubic). quinn-proto 0.11.19's BBR also has loss recovery that can shrink its window; on this unconstrained link it
  kept a much larger observed window (about 2 MB against 5.5-5.8 kB), which is not shown to be the cause. The remaining
  longest gaps are 66-67 ms, one tick missed.
- Late inputs, corrections over 1 cm and their largest did not improve. Median late inputs per run, Cubic / early Tick
  / BBR / both: 148 / 198 / 176 / 194 at pace 0.3 (five rounds) and 143 / 220 / 190 / 159 at full pace (three rounds);
  every variant's median is above Cubic's, early Tick alone most. The samples are too small to establish a cause or to
  say the rise is more than chance, and the upstream path is not the server's controller. Cause 1 (the input stream's
  holes) is not touched, as expected.
- No replay stall in any run; the clean link shows no gap and no correction. Its late inputs (22-36 pooled over the
  four variants, two rounds each) cannot show that the variants cost nothing there.
- Cost: the tick first raises the packets sent (3.4 k to 4.8 k a run under Cubic, 3.6 k to 5.5 k under BBR; fewer
  than one more a tick, the packetisation unseen) and 1.5 to 3 % more bytes (2.44 to 2.48 MB under Cubic, 2.69 to 2.77 MB under BBR); BBR alone sends 10 % more
  bytes than Cubic (2.69 against 2.44 MB), the cause not examined.
- Chunk streaming: BBR joined the playable state about 1.3 s sooner at the median (4.6 s against 5.9 s; ranges
  4.3-4.9 and 5.3-6.6 s) on the impaired link, the same on the clean one. That is chunk streaming with no bandwidth
  limit and no other traffic; behaviour on a constrained or shared path is unmeasured, and how BBR's loss recovery
  behaves there is not known.

**The suite's measured run** (Adding a test, item 5: the set `horde-tick-bbr` adds a content build and validation to
the content and actor fixtures step). `mise run suite-measure` at 64d078a7, the branch's commit and not the merged main (969a461d, whose
suite has no `integrate log` step and a different `integrate` step), on the measuring host (3.3 % other CPU over
10 s, powersave governor): exit 0, "the suite took 146 s of its 151 s budget (measured)". Step lines, in seconds:
content and actor fixtures 18, unpack assets 1, build harness 0, build rust tests 67, build linux 29, build asan 10,
build ui analyzer 0, measurement glue 8, prune builds 2, wall check 0, integrate log 1, integrate 21, server ledger 0,
rust tests 74, rust doc tests 1, client linux 7, unit linux 1, ui analyze 0, ui linux 1, window without assets 6,
window ui 7, window play 4, client asan 7, unit asan 3, ui asan 3. No measured run of main's fixtures step is held, as
before, so the set's share of the 18 s is not known; the earlier lead run (121 s at 0cd5eafc) had no integrate steps
(22 s here), which accounts for most of the difference in the total.
- owner, drive-calls/2026-12-17-demo-looks clock-carriers-look = steadier: on the impaired link, zombies, other players and the shown clock move more steadily on horde-tick-bbr (:7779) than on demo-horde (:7778), at a28e0e9e

**BBR on a constrained path** (2026-12-17; diagnostic, not a measured result: on the measuring host, one run at a
time, each under the host's measurement lock, but not under the reference-machine deploy and validity protocol
(D-P3OJF4OCK3VFPXCE), with the temporary trace of the runs above rebuilt from 4518aee7 (not committed), and its
one-minute load at each start 0.1 to 1.3, the runs' own tail among it).
*The limit.* `mork-server --link-rate-kbit N` (`LinkConditions::with_rate_kbit`): a serialized transmitter sending N
kbit/s with a bounded backlog of 100 ms of that rate, at least 6000 bytes (6250 bytes, 100 ms, at 500; 6000 bytes, 160
ms, at 300), or `--link-queue-ms` of it; a datagram the full queue
refuses is dropped and counted (`datagrams_tail_dropped`, in the stop line's "dropped N (M by the rate limit)"). The
limit is on the server's whole sending path, so a second client shares it: two clients at 500 kbit/s split it, which
is a stricter case than one other flow on a client's own link. The 2 % loss and 50 ms stay on, as on the impaired link.
*The runs.* Client A is the gap tables' workload (a circle at pace 0.3, 1800 ticks after settling, the owner's link
50 ms and 2 % at each end, seeds 1-5 by round, rounds interleaved over the cells). "Alone": A only. "With B": a second
headless client joins when A has settled and walks straight ahead at full pace, so its join and the terrain it walks
into stream on the same limited link (the harness runs two clients as plain processes; no new harness). The client's
visit timeout was raised from 30 to 240 s for these runs, as Cubic's join at 300 kbit/s takes about 40 s: under the
normal 30 s timeout those joins fail, so they are not successful joins by the product's own rule (BBR's 25 s at 300
passes it). Three server sets: default (`demo-horde`, Cubic), the tick first with Cubic (`demo-horde` with
`sending.tick_first` true, temporary, not committed) and `horde-tick-bbr` (the tick first and BBR). Default Cubic and
BBR were interleaved round by round in one batch; tick-first Cubic ran later as a separate batch (the same host and
scripts), so its comparison with the others carries any change of the host between them. Five cells per
arm (no limit; 500 and 300 kbit/s, each alone and with B), five runs per cell: 75 runs. Commands, per run, rate N and round r (omit `--link-rate-kbit` for no limit):
`mork-server --listen 127.0.0.1:P --content SET --data D --secret-seed 7 --link-latency-ms 50 --link-loss-permille 20
--link-seed r1 --link-rate-kbit N`, then `client --content SET --player D/a --cache D/ac --ticks 1800 --latency-ms 50
--loss-permille 20 --seed r2 --hold forward,turn-left --pace 0.3 --settle 127.0.0.1:P` and, for "with B", when A prints
its settle, `client ... --player D/b --ticks 3000 --seed r3 --hold forward --pace 1.0 --settle 127.0.0.1:P` (killed
when A ends). Columns as the gap tables: the heard clock's gaps over 50 and 100 ms and the longest, ticks lost on both
carriers, corrections over 1 cm, over A's settled leg; late inputs are the server's stop counter, for both clients in
"with B"; "tail" is tail-dropped over tail-dropped plus sent (the datagrams that reached the queue, so excluding the
2 % random drops made before it), over the whole run and both clients when B is present; "lost" is an absolute count
of the packets the server's quinn declared lost on A's connection over A's settled leg. These are different
populations and periods: the packet count is not a loss rate, and a ratio of two arms' counts is not a ratio of
loss rates (the arms send different numbers of packets). "join" is A's connect-to-playable. Median (range) of five:

| limit, A | arm | gaps > 50 | > 100 | longest ms | both lost | corr. > 1 cm | late | tail % | lost | join s |
|---|---|---|---|---|---|---|---|---|---|---|
| none, alone | default Cubic | 51 (41-58) | 4 (3-10) | 103 (103-234) | 39 (30-42) | 71 (68-75) | 153 | 0 | 60 | 6.9 |
| none, alone | tick first, Cubic | 70 (52-79) | 2 (0-6) | 104 (98-131) | 3 (2-5) | 73 (68-89) | 177 | 0 | 88 | 6.9 |
| none, alone | tick first, BBR | 1 (0-2) | 0 | 67 (41-67) | 1 (0-2) | 74 (68-93) | 183 | 0 | 94 | 4.5 |
| 500, alone | default Cubic | 99 (95-102) | 3 (1-5) | 119 (100-120) | 38 (33-42) | 95 (79-135) | 509 | 0.8 | 44 | 17.5 |
| 500, alone | tick first, Cubic | 108 (87-141) | 2 (1-6) | 119 (118-120) | 4 (1-8) | 83 (67-113) | 461 | 0.5 | 82 | 17.8 |
| 500, alone | tick first, BBR | 63 (21-82) | 0 (0-2) | 94 (67-119) | 3 (0-4) | 69 (45-82) | 188 | 35 | 94 | 14.2 |
| 300, alone | default Cubic | 87 (71-118) | 1 (0-5) | 128 (96-129) | 33 (29-36) | 362 (304-412) | 1851 | 1.2 | 49 | 40.3 |
| 300, alone | tick first, Cubic | 148 (114-189) | 2 (1-4) | 128 (103-130) | 2 (1-7) | 332 (315-338) | 1340 | 1 | 80 | 40.5 |
| 300, alone | tick first, BBR | 88 (47-108) | 0 | 94 (67-97) | 1 (1-4) | 75 (66-87) | 419 | 42 | 99 | 26.6 |
| 500, with B | default Cubic | 319 (282-345) | 93 (65-116) | 156 (153-178) | 49 (36-50) | 628 (545-818) | 2601 | 3.4 | 101 | 18.1 |
| 500, with B | tick first, Cubic | 348 (305-379) | 82 (57-146) | 175 (160-178) | 22 (15-25) | 779 (488-872) | 2421 | 3 | 127 | 18.2 |
| 500, with B | tick first, BBR | 190 (158-230) | 37 (4-44) | 454 (150-492) | 75 (7-114) | 150 (102-169) | 861 | 49 | 222 | 13.4 |
| 300, with B | default Cubic | 338 (304-353) | 273 (201-325) | 260 (255-508) | 397 (287-594) | 1578 (1450-1671) | 3040 | 7 | 167 | 40.7 |
| 300, with B | tick first, Cubic | 344 (338-375) | 311 (246-316) | 259 (254-562) | 482 (390-525) | 1539 (1510-1565) | 3087 | 7.2 | 179 | 41.0 |
| 300, with B | tick first, BBR | 429 (363-460) | 80 (57-112) | 1233 (624-1472) | 120 (41-202) | 323 (306-340) | 1267 | 65 | 380 | 24.6 |

Queue of 250 ms (`--link-queue-ms 250`; 15 625 bytes at 500, 9375 at 300), with B only, five rounds per arm (30 runs;
the three arms interleaved in one batch, the host as above):

| limit, A | arm | gaps > 50 | > 100 | longest ms | both lost | corr. > 1 cm | late | tail % | lost | join s |
|---|---|---|---|---|---|---|---|---|---|---|
| 500, with B, 250 ms | default Cubic | 235 (215-264) | 109 (102-173) | 252 (226-272) | 27 (21-47) | 1185 (825-1425) | 2872 | 1.3 | 55 | 16.0 |
| 500, with B, 250 ms | tick first, Cubic | 263 (230-299) | 131 (125-155) | 266 (220-276) | 18 (7-68) | 1160 (1105-1410) | 2826 | 0.9 | 66 | 15.7 |
| 500, with B, 250 ms | tick first, BBR | 192 (127-206) | 33 (5-45) | 778 (284-1357) | 45 (25-151) | 245 (114-348) | 1025 | 43.6 | 209 | 14.8 |
| 300, with B, 250 ms | default Cubic | 269 (259-295) | 239 (223-257) | 297 (265-342) | 499 (421-677) | 1584 (1553-1603) | 3051 | 4.4 | 108 | 38.5 |
| 300, with B, 250 ms | tick first, Cubic | 281 (251-340) | 226 (216-292) | 293 (290-689) | 474 (392-903) | 1585 (1522-1613) | 3096 | 4.1 | 106 | 39.7 |
| 300, with B, 250 ms | tick first, BBR | 366 (343-442) | 94 (59-99) | 323 (196-875) | 49 (24-139) | 359 (330-433) | 1124 | 58.9 | 212 | 24.8 |

With the deeper queue BBR still has fewer gaps over 100 ms (33 against 109-131 at 500, 94 against 226-239 at 300) and
far fewer corrections, and its longest gap is shorter at 300 (median 323 ms, against 1233) and longer at 500 (778 ms,
extreme 1357 ms, against 454); the tail-drop share stays 44-59 % (Cubic 1-4 %), and its lost packets 2 to 4 times
those of Cubic at 500 and twice at 300. So the waste does not depend on the shallow queue, and the long freezes shift
rather than go away: they are not a 100 ms artefact. The Cubic arms' extreme gaps are 689 ms (tick first, 300).

Late inputs rise with a limit for every arm and fall under BBR (the upstream path is not limited; the server's late
count follows the downlink that stamps the lead). Largest correction: 500 mm in most runs at every cell, 0.6 to 1.2 m in
the Cubic arms at 300 and with B; BBR's largest 500 to 1176 mm. No replay stall in any run. Average sent rate over a
run (server link counters, whole run, limit 500 / 300): alone 250-270 / 244-253 kbit/s in every arm, with B 450 / 283
kbit/s; the limit is held (never above it), and with B it is 90 and 94 % used by all three arms. The unlimited rows
also reproduce the earlier unconstrained figures (default 41-58 gaps over 50 ms against 36-50; the tick
first and BBR 0-2), with the tick first under Cubic lower than before (52-79 against 71-98).
What was observed of the second client, not a measure of sharing: B starts when A has settled and is killed when A's
leg ends, so the two overlap only partly, and the server's rate over a run includes A's solo join. B became playable at
500 kbit/s after about 44 s under Cubic (42-45) and 25 s (18-30) under BBR (100 ms queue; 250 ms queue: 41 s for both
Cubic arms, 28 s (17-36) for BBR). At 300 kbit/s B never became playable in A's leg in any of the five runs of any
arm (with the 250 ms queue, in all but one of the Cubic runs, which joined at 87 s). A's received rate over the whole
run is not B's share either. The earlier statement that no arm starves the other client is withdrawn: it would need
both clients' bytes and playable state sampled over the same interval, which the runs do not hold.

**Verdict.** The owner's play compared BBR with the tick first against the default (Cubic without the tick first);
the table also has Cubic with the tick first, and the verdict reads both baselines (default / tick-first Cubic):
- *Fewer gaps over 100 ms in all four constrained cells.* Medians 0 against 3 / 2 (500, alone), 0 against 1 / 2 (300,
  alone), 37 against 93 / 82 (500, with B), 80 against 273 / 311 (300, with B); corrections over 1 cm 69 against 95 /
  83, 75 against 362 / 332, 150 against 628 / 779, 323 against 1578 / 1539. Gaps over 50 ms are fewer in two cells
  (63 against 99 / 108, 190 against 319 / 348), level with the default at 300 alone (88 against 87 / 148) and more at
  300 with B (429 against 338 / 344). Joins finish sooner (14 against 18 s at 500, 27 against 40 s at 300, alone).
- *Longer worst gaps when the link saturates.* With B the median of the runs' longest gap is 454 ms at 500 (Cubic 156 /
  175) and 1233 ms at 300 (Cubic 260 / 259), and the observed extremes are 1472 ms for BBR (300) against 508 ms
  (default Cubic) and 562 ms (tick-first Cubic); BBR's 500 ms range is 150-492. Cubic's clock instead advances at
  about 10 Hz at 300 (gaps over 100 ms for 273 / 311 of the leg's intervals). Alone it is not worse (94 against 119 /
  119 and 128 / 128). With the 250 ms queue the same shape holds (778 ms median, 1357 ms extreme at 500; 323 ms median,
  875 ms at 300). So BBR has fewer bad gaps and a few much longer ones where two clients saturate the limit.
- *It overshoots the rate.* 35 % (500, alone), 42 % (300, alone), 49 % and 65 % (with B) of the datagrams BBR offers
  are dropped by the queue, against 0.5 to 7 % for Cubic; it holds the same delivered rate (the limit), so the offer
  above it is waste, and its congestion window's median ranges from 12 kB to 1.8 MB between runs (Cubic 6 kB), far
  above the 7 kB a 500 kbit/s path of 110 ms holds. A 250 ms queue does not cure it (44 % and 59 % tail-dropped, with B).
- *More packets declared lost.* Over A's leg: 94 against 82 (500, alone), 99 against 80, 222 against 127, 380 against
  179 under BBR against tick-first Cubic (1.1 to 2.1 times), 94 against 88 with no limit; 209 against 55 / 66 and 212
  against 108 / 106 at 250 ms. These are packet counts of arms that send different numbers of packets, not loss rates.
  Ticks lost on both carriers are 75 and 120 with B against 22 and 482 for tick-first Cubic (49 and 397 default; at 300
  the clock starving rather than losing).
- *The second client's share is not established* (above), and the queue's depth is a choice: 100 ms and 250 ms were
  run, with the long gaps and the waste at both; no per-client limit and no joint sampling of both clients.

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
- [ ] learning: on the owner's link Cubic's window sits at 3 to 6 kB; the tick sent first (about 41 % more packets
  under Cubic) roughly doubled its congestion events (33-44 to 65-74) and the heard clock's gaps over 50 ms (36-50 to
  71-98); with BBR, which kept a much larger observed window on this unconstrained link, the same change leaves 0-2.
  The early wake offers separate packets, which the transport need not make. Cue: impaired-own-feel, the tick first
  and BBR
- [ ] decision: the server's `sending` content (`congestion`, `tick_first`) is default off; whether the base turns both
  on waits for the owner's play of `horde-tick-bbr` (steadier) and for BBR on a constrained path (measured: steadier in
  the typical gap, longer worst gaps when two clients saturate the limit, more loss; the owner decides)
- [x] backlog: measure BBR against Cubic on a path with a bandwidth limit and other traffic, with chunk bursts: done
  (Evidence, "BBR on a constrained path")
- [x] backlog: a deeper queue (250 ms): run with B at 500 and 300 kbit/s, 30 runs; BBR's long gaps and waste remain
  (Evidence)
- [ ] backlog: two clients' progress over the same interval (bytes and playable state of each, sampled together) is
  unmeasured; and, if the owner wants it, one limit per client rather than one on the server's whole sending path
- [ ] backlog: late inputs at the server rise 3 to 12 times under a downlink limit with Cubic (153 unlimited, 509 at
  500, 1851 at 300 alone) and much less under BBR (188, 419); the lead follows a stale heard clock, so the adaptive
  lead depth unit should be run on a limited link too
- [ ] learning: the link conditioner's rate limit applies to the server's whole send path, so a second client shares
  it; one client's own link with other flows is not what it models. Cue: impaired-own-feel, BBR on a constrained path
- [ ] backlog: study rank 6 (an `ActorsPart` advancing the heard clock) is not trialled; the tick first already leaves
  0-2 gaps
- [ ] backlog: median late inputs per run were higher in the three trial variants than under Cubic, 198 / 176 / 194
  against 148 at pace 0.3 and 220 / 190 / 159 against 143 at full pace (early Tick, BBR, both); too few rounds to
  establish a cause
- [ ] backlog: BBR alone sent 10 % more bytes than Cubic over a run on the impaired link; unexamined
- [ ] process: the temporary trace of the measured run (datagram arrivals, replay corrections and stalls, the server's
  quinn path statistics every 100 ms) found the clock gaps and the congestion figures; the headless client prints no
  heard-clock gap or correction size itself, so a repeat rebuilds the trace
- perf: compared (diagnostically, not a measured result) the downlink cost of the tick first (about 41 % more packets under Cubic, 1.5 to 3 % more bytes) and
  BBR's effect on the join's chunk streaming (faster); then BBR on a constrained path (500 and 300 kbit/s, alone and
  sharing it with a second client, 75 diagnostic runs, and a 250 ms queue with the second client, 30 runs); not done: a limit per client, a loaded server,
  many clients (an 8-seat server raises its packets to each); the gaps are backlog above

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
- 2026-12-16 tick-and-BBR trial built: server.json `sending` (congestion cubic|bbr, tick_first; both default off), set
  horde-tick-bbr
- 2026-12-16 tick-and-BBR compared, diagnostic and not a measured result (40 headless runs, quiet host): the heard clock's gaps over 50 ms fall from 36-50 to
  0-2 a minute only with both changes; the tick first alone nearly doubles them under Cubic; corrections do not
  improve and median late inputs are higher in every variant (pace 0.3: 148 Cubic, 198, 176, 194; full pace: 143, 220,
  190, 159), too few rounds for a cause (Evidence)
- 2026-12-16 review r1 (astra) fixes: late-input claims, packet wording, the sim test observes the early wake
- 2026-12-16 the trial took a passing measured suite run at 64d078a7 (146 s of 151 s, the branch commit's, not main's); step lines in Evidence
- 2026-12-16 review 61 fixes: the early announcement's test now checks the lane's wake notification (before it checked
  queue order only), the announcement comment says the carriers may share a packet, the 40 runs are labelled
  diagnostic, and the 146 s suite figure is the branch commit 64d078a7's
- 2026-12-16 the owner answered drive-calls/2026-12-16-lead-rule: adaptive (try adapting the extra lead to the link; today's default kept until it holds)
- 2026-12-17 the link conditioner can limit bandwidth: `--link-rate-kbit N` on the server (`LinkConditions::with_rate_kbit`), a transmitter of N kbit/s in front of a queue of 100 ms of the rate (at least 6000 bytes) that drops a datagram the full queue refuses and counts it (`datagrams_tail_dropped`)
- 2026-12-17 BBR measured on the constrained path (500 and 300 kbit/s, alone and with a second client, 75 diagnostic runs on the measuring host): fewer gaps over 100 ms in all four constrained cells against default Cubic and against Cubic with the tick first, far fewer corrections, longer worst gaps (median 1.2 s, observed 1.47 s, against 0.26 s median and 0.56 s observed for Cubic) when two clients saturate the limit, 35-65 % of its offer tail-dropped, 1.1-2.1 times the lost packets; the owner decides whether the base turns both on (Evidence)
- 2026-12-17 review fixes: the conditioner's delayed datagrams sit in payload slots made at start and returned after sending (no allocation per datagram), the rate arithmetic is u128 and rounds up, `--link-queue-ms` sets the queue depth; 30 more diagnostic runs with a 250 ms queue (with B, 500 and 300 kbit/s, three arms) show BBR's long gaps and its waste do not depend on the 100 ms queue; the sharing claim is withdrawn
- 2026-12-17 a dropped conditioned socket ends its delivery task once the wire drains, freeing the inner socket and the slots (a retry opens a fresh endpoint each time; before, each kept 6 MiB and a socket until the runtime ended); tested over 50 sockets by weak references
