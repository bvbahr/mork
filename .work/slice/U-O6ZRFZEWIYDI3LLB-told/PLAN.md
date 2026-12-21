# Plan

Each step is one commit with its tests, taken in order unless it says otherwise. The milestone's DESIGN.md holds
the why, and its PLAN.md slice 1 the source of these steps. Tests follow AGENTS.md's Adding a test: module tests
first, then phases of the shared world scenario; no step adds a server of its own, except step 5's horde test, whose
clients need the demo set's client files (its reason is in `server/tests/servers.txt`).

Every measured claim is a bare `mise run deploy U-O6ZRFZEWIYDI3LLB <run>` on the reference machine, and its
figures go in Evidence.

**Owner calls answered** (2026-12-15, `drive-calls/2026-12-15-horde-and-backlog.ask.json`): call 2 is zombie-only,
and call 4 is the default (K 16, the lowest-priority actors leave the told set as counted departures, E_t 48 ticks).
Nothing waits on the owner; every step after 3a builds on it.

## Steps

**1. Measure first, on today's sender.** The unchanged-sender baseline; the post-wire figures are step 6's.
- [x] 1a. **The hunt, extended.** The lead amends D-CBCY4M2MH23FPM7A to 500 kbit/s steady down on main as this
  step starts (B-2A7BOWBMRMBGMAOP; owner, 2026-12-13, link-1m), and notes there that the edit-burst limit stays with
  B-2A7BOWBMRMBGMAOP's burst criteria, not here. The scenario's `capacity.actors` rises to 136 (128 hunters and
  eight players). After `stand8`, the desk spawns 32 hunters within the 16 m reach of the crowd while the players
  walk, despawns them, then spawns 128 the same way and despawns them at the end; runtime spawns keep
  `world.mobs` out of the earlier phases and the control. The phase reports tick CPU p99 and p95, active hunters
  and stalled mobs, world-light floods apart from light computations that reused the cached world light, and actors
  in interest against actors told a tick.
- [x] 1b. **Eight full-view clients.** A phase of eight concurrent clients at the full 128/48 m view, standing,
  reports the busiest connection's steady downlink after settling. The crowd's reduced-view figure stays as the
  control.
- Evidence: one `scenario-world` run after 1a and 1b, its figures above in Evidence.

**2. Handle.**
- [x] 2a. **The generational handle** (B-DB445PHF25GQVI2G). The server keys actors, hunt targets, desk handles and
  wander streams by a generational handle; the wire keeps the slot as its id. Evidence: module tests that a stale
  handle reaches no new occupant of its slot (desk, hunt target) and that wander streams differ across a slot's
  occupants past 32 spawns; zero allocation in steady ticks held. No measured run: the record and the sender are
  unchanged.

**3. Consumers, design first.**
- [x] 3a. **The wire's design** (call 4 answered: the lowest-priority actors leave the told set). This slice's DESIGN.md settles parts of a tick, the class
  guarantees, the loss trace with E_t derived from it, departures carrying their own tick, per-slot ordering with
  the expiry horizon, and the server's slot reuse bound. After review, the lead records it as a decision on main.
- [x] 3b. **Receive path.** `core/src/net/client.rs` accepts every part of a tick, not only a newer tick.
- [x] 3c. **Frame actors and placement.** (Also exposes the completeness judgement in the test view, which 3d left
  to it; if the judgement waits for 4c's watermarks, 4c exposes it.) `FrameActors` and the placement judgement (`core/src/predict/view.rs#crowded`)
  treat each bystander by its own age and stay conservative on an incomplete or overloaded told set.
- [x] 3d. **Test view.** `told_actors` exposes the told set with each actor's age.
- [x] 3e. **Replica lights.** Light membership follows the told set, not the frame, and persists across parts and
  silent ticks; a light is withdrawn on departure, expiry or replacement; slot assignment is bounded (the nearest to
  the eye hold the slots, the rest take the slotless fallback, never a panic); slots are sized apart from
  `MAX_ACTORS`, within the ABI's 64-bit mask or with the ABI changed; carried lights keep their put-away rule.
- Evidence for 3b to 3e: each consumer's regression tests (separated parts, a missing part, silent ticks at the
  floor, slot pressure, a carried light put away and taken out across parts), while the server still sends one part.

**4. Sender and remotes.**
- [x] 4a. **Sender**, and the content values K and B alone (the receive half, `world.told`'s L and delay and
  E_t came with 3b, and the hold with 4b). A static per-seat priority table over `capacity.actors` (nearness, in front of the eye,
  hunting this player); the byte budget a tick from content; parts of a tick; the own actor and K others every tick,
  every other told actor within 0.5 s; departures repeated with their own tick until re-told or E_t ends; overload
  by the owner's policy (call 4), counted. Refreshes are spread by class, not by slot (task/told-send-phase, a slot
  phase rejected): the sender serves one of N classes an issued tick, N the ticks of half a second at the content's
  tick rate, and an actor joining the floor takes the least-charged class that fits and keeps it for its stay, since
  slots sharing a residue could overload one tick while a class assigned at admission holds every tick to its byte
  limit. Evidence: module tests of each class guarantee and of overload, and a scenario
  test of the wire.
- [x] 4b. **Slot hold-back.** The actor table holds a freed slot back from reuse for more than E_t ticks, its
  headroom stated in the footprint. Evidence: a module test of the hold; the footprint at freeze.
- [x] 4c. **Remote table.** The remote table moves into the session block, sized from the actor capacity the
  announcement carries and indexed by id, with the per-slot watermarks beside it (B-YPZKNWQ6F4WOIWVI's remote half).
  Remotes keep a silent actor until E_t in server ticks, then expire it and raise its watermark to the horizon; an
  arrival past the held actor's last tick plus E_t retires it and its light before incarnations are compared.
  Evidence: the counting-allocator test, and the expiry and ordering module tests of the slice's criterion under the
  scripted trace.
- [x] 4d. **Teleports snap** (B-NOR756USZ5J22677). A remote that teleports goes there at once, as the own actor's
  step lag ends. Evidence: a remotes module test.

**5. Demo, before the scale gate.**
- [x] A content set with a 48-zombie horde within the sim's 16 m reach of the spawn, deployed on the clean and
  impaired demo servers at the merged commit, with the client manual updated. Evidence: two clients following it
  count every zombie told; the servers' stop counters; the owner's play. Then the tracer note beside the milestone
  and the direction review (AGENTS.md, after a tracer merges).

**6. Scale gate.**
- [x] 6a. (Downlink held; R128's tick failed in the concentrated layout and moved to slice 5, below.) `scenario-world` gains R128, concentrated (all 120 mobs within 16 m of player A) and spread (placed through
  A's interest; how evenly is not judged, owner 2026-12-17, drive-calls/2026-12-17-r128-spread, spread-coverage =
  load-only), with eight full-view clients. Run: `scenario-world`. Evidence: the busiest client's steady
  downlink at most 500 kbit/s, tick CPU p99 at most 8 ms, the horde figure added to `world.steady`. The
  concentrated layout stands every mob where it can move: its own chunk and every neighbour held, on suitable
  ground, within vertical interest too; both layouts report active and stalled mobs apart, so a cheap tick cannot
  mean frozen mobs, and the spread layout proves the wire, not full simulation, until tiers (owner,
  drive-calls/2026-12-16-after-told-tracer, r128-reach = yes).
- [x] 6b. The frame scenario gains D128 told by the server (126 zombie_1 and two players' dolls, call 2) by day,
  extending an existing frame run. Evidence: that run holds the frame and the actors' share, with all 128
  verified drawn, not only told (owner, same sheet, d128-drawn = yes).
- If the tick fails before tiers, or the frame before crowd-draw, the slice closes on the tracer, the wire and the
  figures, and the failed gate moves by name: R128's tick to slice 5, and the D128 server-told frame to a rerun after
  slice 2 merges, at the latest in slice 8.

## Verification
Each criterion in STATE.md is shown by the evidence its steps name: the tracer by step 5, the wire by 4a, expiry and
ordering by 4b and 4c, consumers by 3b to 3e, identity by 2a, remotes by 4c and 4d, the scale gate by step 6.
