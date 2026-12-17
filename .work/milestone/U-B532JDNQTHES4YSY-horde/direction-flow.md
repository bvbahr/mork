### 1. Next frontier — 1d is right, with two course changes.

- `flow/PLAN.md:133–140` — The hearing course assumes a usable route to P when sight is lost. A cold route takes about 390 ticks against 150 ticks of memory — even the deaf control may forget before reaching P — stage sight until route adoption at the shipped budget, identically for both controls. Keep the arrival clock at the first heard tick and include rerouting to S.
- `flow/PLAN.md:154–165` — The waking course assumes a brief noise trail leaves enough time to route through a wall — a newly woken hunter can forget before its first route exists — use a previously warmed graph with no route held by the wandering mob, or a sustained audible approach that allows adoption before the final noise. Retain the last-heard arrival bound, the separate single-noise forgetting test and the unchanged memory clock. Describe the demonstrated conditions in the manual.

### 2. Prerequisites — No additional rung prerequisite; retain two named follow-ups.

- `flow/STATE.md:264–277` — Early sight loss or a brief sound on cold terrain can leave the hunter steering into an obstacle until it forgets — credible staged play does not establish general pursuit — name cold-start pursuit separately; leave any change to memory or budget to the owner.
- `flow/STATE.md:232–256` — Hunt32 and hunt128 exceed 8 ms; first-route latency at scale and intermittent residency stalls remain unexplained — the horde cannot yet be claimed playable at scale — retain the existing scale follow-up for slice 5, distinguishing route-less steering from unstepped mobs. Neither blocks hearing.

### 3. Tracer note — All four requested topics are present; the play result and scale qualifications need updating.

- `horde/tracer-flow.md:3,9,15` — Play is still pending — readers would treat an answered frontier gate as blocked — record `doorway-play = credible` on both links, without claiming general lost-sight pursuit.
- `horde/tracer-flow.md:7` — The reported 7 and 13 ms are navigation p99, not peaks — understates the worst observed cost — label them p99; maxima were approximately 8.1 and 15.0 ms.
- `horde/tracer-flow.md:7–13` — Missing distinction between unmeasured first-route latency at scale, route-less steering and residency stalls — readers could mistake the steering percentage for latency or blame navigation for frozen mobs — name all three separately.
- `horde/tracer-flow.md:15` — The direction review is promised but its answered calls are absent — leaves downstream dependencies ambiguous — record the dispositions below.

### 4. Ladder and Next — Rungs 1–3 and flow’s cursor are stale; rungs 4–6 stand.

- `horde/PLAN.md:32,49,102,138` — R128 spread proof remains pending — blocks told on a retired requirement — apply `r128-spread = load-only`: place 120 zombies without proving spread; keep R128 and D128 open and preserve R256’s separate spread requirement.
- `horde/PLAN.md:33` — Announced capacity still awaits a ruling — blocks crowd-draw step 7 unnecessarily — apply `drawn-capacity = a-refuse`: decline announcements above 256 and match shipped defaults; retain the moved gate.
- `horde/PLAN.md:34` — Navigation still awaits play — stalls the frontier — mark 1c credible on both links and 1d next; stairs, replanning, pack and ladder remain open.
- `flow/STATE.md:94–96,278`; `flow/PLAN.md:101` — Next, Evidence and the checklist still leave 1c open — duplicates an already passed gate — close 1c and advance to revised 1d.
- `impaired-own-feel/STATE.md:48` — BBR still awaits the owner — leaves transport defaults unsettled for subsequent measurements — apply `bbr-default = bbr-now`, BBR with tick first; this is independent of 1d.

**Sheet disposition:** `drive-calls/2026-12-17-review-63` also answered `conditioner-footprint = exception` and `ci-timing = raise`; neither gates hearing. `drive-calls/2026-12-17-drawn-capacity` gates crowd-draw, not flow. No supplied answer reopens the body choice or extends memory.

Start 1d with these changes: stage route readiness for re-acquisition and waking, preserve the perception-based clocks and controls, and keep cold-start pursuit and scale as named follow-ups.