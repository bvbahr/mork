# told: the wire's design (step 3a)

The milestone's DESIGN.md (Replication, Expiry and ordering, Each consumer changes with the wire) holds the
contract: the classes, the covered loss trace, E_t, the per-slot watermark and the expiry horizon, the receiver's
retirement on arrival, and the consumers' changes. This page settles what it left to the slice: the parts of a tick
and their bytes, the departure record, how a part is identified and a told set judged complete, the overload signal,
where the values live, and the arithmetic that the mandatory traffic fits the configured budget. Step 4a's send rule
(`research/told-send-phase-lead.md` on the shared shelf, agreed) is how the sender schedules within it. The durable
why is D-PLHL4VJV6T22U665; D-X64KZJS6PXJEYSZI's actor-delta clause is amended to it.

## Values

In server content (`world.told`), D-3POLEMZNRYHNLS6C:

| Value | Default | Meaning |
|---|---|---|
| `others_every_tick` (K) | 16 | the others told every tick besides the own actor |
| `bytes_per_tick` (B) | 1536 | a client's told bytes a tick, transport overhead included |
| `losses_covered` (L) | 2 | consecutive lost updates of one actor the trace covers |
| `delay_ms` | 100 | the trace's delay and reordering bound |

Derived in the engine, from `tick_hz` and the above:
- N = floor(tick_hz / 2), the floor in ticks (15 at 30 Hz). Tick rates under 2 Hz are refused (the agreed rule).
- delay_ticks = ceil(delay_ms × tick_hz / 1000) (3).
- E_t = (L + 1) × N + delay_ticks (48, 1.6 s).

The client learns E_t from the `Welcome` (N it derives from `tick_hz`, which the `Welcome` already carries). Load
refuses: K above 29 (own and K ride part 0, below), a B that cannot hold the every-tick set and the departure rate at
capacity (Budget, below), and a B that would need more than 16 parts.

## The parts of a tick

A tick's told traffic is one to 16 parts, each one datagram, each decodable and applicable alone: every part carries
its tick, and the tick is the version of every record in it. The sender composes the whole tick before sending any
part, so each part can name the last index.

| Part | Tag | Header | Bytes |
|---|---|---|---|
| 0 | `Actors` | tag 1, tick 8, applied seq 4, applied tick 8, refused seq 4, placement 4, held 4, part 1, told flags 1, actor count 1, departure count 1 | 37 |
| 1.. | `ActorsPart` | tag 1, tick 8, part 1, actor count 1, departure count 1 | 12 |

- **The part byte:** the low nibble is this part's index, the high nibble the tick's last index. A decoder refuses an
  index above the last, and an `Actors` whose index is not 0 or an `ActorsPart` whose index is 0.
- **Part 0** carries the client's own state (acknowledgements, placement, held intent), and as its first records the
  own actor and then the K others told every tick, so header and own actor stay one sample (as today) and every
  every-tick obligation is in one datagram. It holds 30 actor records (1150 − 37 = 1113 B).
- **Later parts** carry floor refreshes, first tells, re-tells and departures. One holds 31 actor records
  (1150 − 12 = 1138 B).
- **Records** follow the header: the actor records (36 B, unchanged), then the departure records. A slot appears at
  most once in a tick, across all its parts.
- **The departure record**, 3 B: the slot (u16) and the departure's age in ticks (u8), so the departure tick is the
  part's tick less the age. No incarnation: the watermark alone orders a departure against the slot's words
  (milestone DESIGN, Departures and their repeats). A departure says the slot is no longer told to this client, as of
  its tick, whether the actor left interest, was despawned or was shed by overload.
- Each part is charged its encoded bytes plus the transport's per-datagram bound, T = 50 B: the 1-RTT short header at
  its longest and its tag (41, `QUIC_SHORT_HEADER_OVERHEAD_BYTES`) and the DATAGRAM frame's bound (9). So B is wire
  bytes, comparable with the 500 kbit/s steady downlink, not payload.

`MAX_ACTORS`'s floor assert of 31 (eight players and the mobs around them in one datagram) no longer bounds anything:
the told set's size is bounded by the budget and the capacity, not by one datagram. The constant becomes the records a
part carries.

## Classes and their deadlines

Every slot other than the own actor is, toward one client and in one tick, in one of these states:

| State | Obligation | Bytes a send |
|---|---|---|
| own | every tick, part 0's first record | 36 |
| K | every tick, in part 0 | 36 |
| floor | a send by its last send + N | 36 |
| departing | its first send by its departure tick + N, preferably at once; then a repeat by its last send + N; no send after its departure tick + min(E_t, 255) | 3 |
| untold | none | 0 |

- A departure's first send may slip up to N only when the tick's bytes are full. That never happens at the shipped
  capacities (Budget), and the ghost a slip leaves is still bounded by E_t from the actor's last heard word.
- Repeats end at the departure tick + min(E_t, 255): within E_t as the milestone requires, and within the age byte.
  A departure is sent at most 1 + floor(E_t / N) times (4 at the defaults), 12 B in all.
- An actual re-tell of the slot cancels its pending departure; re-entering interest without one does not (agreed
  rule).
- At most one departure is pending per slot, so a client's departure state is one entry per slot of the capacity.
- **The server's slot reuse bound:** a slot freed at tick d is given to no new actor before d + E_t + 1. Every repeat
  of its departure is then sent before the new occupant's first word, whose tick exceeds the old occupant's last heard
  tick plus E_t, so the receiver retires the old actor on arrival. Held slots count against `capacity.actors`; a spawn
  that finds only held slots free is refused as a full table and counted apart. Step 4b states the headroom at freeze.
  Step 1's scenario spawns 128 right after despawning 32 within 136 slots, so 4b either waits E_t there or raises the
  scenario's capacity.

Overload is call 4: when the obligations above cannot be scheduled within B, the lowest-priority floor actors become
departing, counted. A shed actor's 36 B every N ticks becomes 3 B every N ticks for E_t, then nothing.

## Completeness and the overload signal

Part 0's told flags byte:
- bit 0, **untold**: the client's interest holds actors that are not in its told set: first tells waiting for bytes,
  or actors shed by overload;
- bit 1, **overloaded**: call 4 is shedding actors from this client's told set;
- the other bits are zero; a decoder refuses a set one.

The client judges its told set **complete as of its newest tick t** when it has heard every part of every tick in
(t − N, t] and no part 0 among them has the untold bit. Why that suffices: every member is sent at least once in any N
consecutive ticks (its deadline), so a whole window holds a send of every member, first tells lost before the window
included. A ghost (a lost departure) is not covered, and need not be: an extra bystander makes placement more
conservative, not less. A tick number the server skipped on an overrun (L-4TI7ELQCHX47ST43) reads as a missing part,
so the set reads incomplete for N ticks: conservative, and counted by `missed_ticks` already.

Header bytes this costs: the part byte and the flags byte in part 0 (2 B a tick) and a departure count (1 B a part).
No membership digest, omission count or acknowledged history (lightyear.md, Rejected and Do not copy). The client
keeps, per tick of the last N, which parts it heard and the flags: a static ring sized by N.

Consumers (steps 3b to 3e) read this signal: placement withholds a predicted placement while the set is not complete
(today's `frame_full`), and the test view exposes the told set, each actor's age, and the judgement.

## Self-contained refreshes with expiry

Every actor record is the actor's whole state as of the part's tick, never a delta: it applies alone, whatever was
lost before it, against no baseline. The client acknowledges no server tick for actors. Silence is not "unchanged":
an actor unheard past E_t is expired (milestone DESIGN, Expiry). This is what D-X64KZJS6PXJEYSZI's actor-delta
clause did not say, and what it now says: a delta against an acknowledged baseline makes silence mean "unchanged",
which an expiry contract cannot have, and needs per-client, per-actor acknowledged history (space-station-14.md).

## Budget: the mandatory traffic fits

Constants: an actor record A = 36 B, a departure 3 B, part 0's header 37, a later part's 12, T = 50 a datagram.
At 30 Hz the 500 kbit/s steady downlink is 500,000 / 8 / 30 = 2,083 B a tick.

**Everything else a client is sent a tick** (content: `digests_per_tick` 8, `column_digests_per_tick` 2;
`BUILD_OUTCOME_RING` 8), each datagram with its T:
- `Tick`: 9 + 50 = 59.
- `Digests`: 2 + 8 × 24 = 194, + 50 = 244.
- `ColumnDigests`, only after an edit changed heights: 2 + 2 × 20 = 42, + 50 = 92.
- `Builds`, only while building: 2 + 8 × 9 = 74, + 50 = 124.
- Standing: 59 + 244 = 303 B (72.7 kbit/s). Worst, building beside edited columns: 519 B (124.6 kbit/s).

The model is conservative: today's full8 phase (eight told a tick, a 34 B header) reads 59 + (34 + 8 × 36 + 50) + 244
= 675 B a tick, 162 kbit/s, where step 1 measured 153 (Evidence). So B ≤ 2,083 − 519 = 1,564; B = 1,536 leaves
28 B a tick.

**Mandatory traffic.** Every tick: part 0's 37 + 50 and own + K = 17 × 36 = 612, so 699 when one part suffices.
Floor: F = C − 1 − K members at capacity C, ceil(F / N) sends a tick once phased (the agreed rule spreads cohorts and
admits only while the schedule stays feasible). Departures: 3 B each, at most one pending per slot.

| Capacity C | Where | Floor F | Floor sends a tick | Records | Parts | Bytes a tick | Within 1,536 |
|---|---|---|---|---|---|---|---|
| 16 | `content/local/server.ts` | 0 (all 15 others in K) | 0 | 16 | 1 | 37 + 576 + 50 = 663 | yes |
| 136 | R128 (scenario) | 119 | 8 | 25 | 1 | 37 + 900 + 50 = 987 | yes |
| 256 | R256 and D256 targets | 239 | 16 | 33 | 2 | (37 + 30 × 36) + (12 + 3 × 36) + 2 × 50 = 1,337 | yes |

**The worst tick at C = 256, with no spreading at all.** Own and K take 612. The other 239 slots are each floor or
departing; the costliest split of 3 × D + 36 × ceil(F / 15) over D + F ≤ 239 is F = 1, D = 238: 36 + 714 = 750
(all departing gives 717; all floor 576). Payload 1,362 with headers 37 + 12 in two parts (part 0 holds 18 records and
155 departures, 1,150 B; part 1 the other 83, 261 B), plus 2 × 50: **1,511 ≤ 1,536**. So at the shipped capacities
the mandatory set fits every tick even when every deadline and every departure coincides, and a departure's first send
never slips.

**Where overload begins.** Two parts leave 1,536 − (37 + 12 + 100) − 612 = 775 B for floor sends: 21 records a tick
(756 B), so F ≤ 21 × 15 = 315. An interest of up to 1 + 16 + 315 = **332 actors** is told whole; past it call 4
sheds. 256, the milestone's target, fits whether concentrated or spread (bytes do not depend on where actors stand).
The milestone's estimate of about 400 assumed 100 kbit/s for everything else and no transport overhead; the figure
here is the conservative one.

**The steady downlink is bounded by construction.** The sender never exceeds B, so a client's steady downlink is at
most (1,536 + 519) × 30 × 8 = **493.2 kbit/s**, 441.4 standing, whatever the crowd; edits are bursts, held apart
(D-CBCY4M2MH23FPM7A). R128 at full fill reads (987 + 303) × 240 = 309.6 kbit/s standing, R256 393.6: step 6 measures.

**Load-time check** (4a): refuse a B below part 0's 87 + 36 × (1 + K) + 3 × ceil((C − 1 − K) / N), plus 62 for each
further part that needs, the state call 4 can always reach: own and K every tick, every other slot departing and
spread over its interval. 87 + 612 + 3 × 16 = 747 at C = 256, in one part.

## Open for the owner: how often placement is withheld on a lossy link

The completeness window is sound, but on a lossy link it reads incomplete often once a crowd is told, and each such
tick withholds a predicted placement (the block then shows a round trip later). At 2% independent loss, a window of
15 ticks is whole with probability 0.98^15 = 0.74 at one part a tick (R128) and 0.98^30 = 0.55 at two (R256): a
quarter to nearly half of placements in a crowd wait for the server. Today they wait only with more than 31 told.

A sound alternative costs one more flag bit and a content radius r: part 0 says whether every actor in the interest
within r of the own actor is among own and K. Placement then needs only the newest part 0, and r covering the build
reach plus the fastest kind's travel over the frame's age; it waits on about 2% of ticks at 2% loss, and whenever
more than K actors stand within r. It narrows the criterion's "conservative on incomplete told sets" to the actors
that could reach the placement. The window stays for the test view and the counters either way.

Until the owner answers, 3c builds the window rule, which meets the criterion as written.

## What each later step takes from here

- 3b: two tags, the part byte, accepting every part of a tick; the per-slot watermark compares the part's tick, and a
  departure's tick less its age.
- 3c and 3d: the completeness window and the flags replace `frame_full`.
- 3e: lights follow the told set across parts (no change from the milestone).
- 4a: classes, deadlines, the budget charged with T, part 0's layout, the flags, the load-time check, counted sheds.
- 4b: the reuse bound above.
- 4c: E_t from the `Welcome`; the window ring beside the watermarks.

## Records

- D-PLHL4VJV6T22U665 (proposed, structural): the told wire's why. The lead accepts it at merge.
- D-X64KZJS6PXJEYSZI, amended in place: its actor-delta consequence now says self-contained records with expiry. It is
  structural, not a cornerstone; its decision (versioned state is truth, events are hints) stands, and the told wire
  keeps it: a record's version is its part's tick, a departure is the slot's state with its own tick.
- Once 4a lands, L-LV4XWVD3MPHJB3NI and D-NTKW5HHXYHUXCDWG's "the datagram has no slack" stop binding: a field more
  on the actor record costs budget, not the datagram's floor (harvested).
