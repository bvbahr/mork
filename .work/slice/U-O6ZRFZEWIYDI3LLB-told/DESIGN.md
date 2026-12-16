# told: the wire's design (step 3a)

The milestone's DESIGN.md (Replication, Expiry and ordering, Each consumer changes with the wire) holds the
contract: the classes, the covered loss trace, E_t, the per-slot watermark and the expiry horizon, the receiver's
retirement on arrival, and the consumers' changes. This page settles what it left to the slice: the parts of a tick
and their bytes, the departure record, the send schedule's invariant and the load check built on it, how a part is
identified and a told set judged complete, the overload signal, where the values live, the slot hold, and what the
timing guarantees assume. The durable why is D-PLHL4VJV6T22U665; D-X64KZJS6PXJEYSZI's actor-delta consequence is
amended to it. Revised after astra's review (adopt with changes; every finding applied).

## Values

In server content (`world.told`), D-3POLEMZNRYHNLS6C:

| Value | Default | Meaning |
|---|---|---|
| `others_every_tick` (K) | 16 | the others told every tick besides the own actor |
| `bytes_per_tick` (B) | 1536 | a client's told bytes a tick, each part charged its transport bound |
| `losses_covered` (L) | 2 | consecutive lost updates of one actor the trace covers |
| `delay_ms` | 100 | the trace's delay and reordering bound |

Derived in the engine, in `u32` with checked arithmetic (an overflow is a load refusal, not a wrap):
- N = floor(tick_hz / 2), the floor interval in ticks: 15 at 30 Hz.
- delay_ticks = ceil(delay_ms × tick_hz / 1000): 3.
- E_t = (L + 1) × N + delay_ticks: 48 (1.6 s).

**Supported configurations.** Load refuses, naming the bound:
- tick_hz below 2 (N would be 0; the agreed rule);
- E_t above 255, so every departure tick a repeat can carry is representable in the departure's age byte (below). At
  the default L and delay this admits tick rates up to 159 Hz (3 × 79 + 16 = 253; at 160 Hz, 3 × 80 + 16 = 256);
  `MAX_TICK_HZ` stays 1000 for content that sets a smaller L or delay;
- K above 29 (own and K ride part 0);
- a B whose part count, class budget or packing fails the checks under The send schedule.

**The `Welcome`'s `expiry_ticks`: a `u8`**, E_t as the server derived it. The client refuses a `Welcome` (malformed,
as for any out-of-bounds field, D-4Y4EBIKXBMFBDA77) whose `expiry_ticks` is not above N, which it derives from the
`Welcome`'s `tick_hz`: an E_t no longer than the floor interval would expire actors that are being told. The refusal
test names the bound by value.

## The parts of a tick

A tick's told traffic is 1 to P parts, P ≤ 16, each one datagram, each decodable and applicable alone: every part
carries its tick, and the tick is the version of every record in it. The sender composes the whole tick before
sending any part, so each part can name the last index.

| Part | Tag | Header | Bytes |
|---|---|---|---|
| 0 | `Actors` | tag 1, tick 8, applied seq 4, applied tick 8, refused seq 4, placement 4, held 4, part 1, told flags 1, actor count 1, departure count 1 | 37 |
| 1.. | `ActorsPart` | tag 1, tick 8, part 1, actor count 1, departure count 1 | 12 |

- **The part byte:** the low nibble is this part's index, the high nibble the tick's last index. A decoder refuses an
  index above the last, an `Actors` whose index is not 0, and an `ActorsPart` whose index is 0.
- **Part 0** carries the client's own state (acknowledgements, placement, held intent), the own actor as its first
  record and the K others after it, so header and own actor stay one sample (as today) and every every-tick obligation
  is in one datagram. It holds 30 actor records (1150 − 37 = 1113 B); later parts 31 (1150 − 12 = 1138 B).
- **Records** follow the header: the actor records (36 B, unchanged), then the departure records. A slot appears at
  most once in a tick, across all its parts. A part carries at most 255 of each (the counts are bytes).
- **The departure record**, 3 B: the slot (u16) and the departure's age in ticks (u8); the departure tick is the
  part's tick less the age. No incarnation: the watermark alone orders a departure against the slot's words
  (milestone DESIGN, Departures and their repeats). A departure says the slot is no longer told to this client, as of
  its tick, whether the actor left interest, was despawned or was shed by overload. Every send of it falls within
  E_t ≤ 255 of its tick (below), so the age is always representable.
- **Transport charge.** Each part is charged its encoded bytes plus T = 50 B: the 1-RTT short header at its longest
  with its tag (41, `QUIC_SHORT_HEADER_OVERHEAD_BYTES`) and the DATAGRAM frame's bound (9). This is the datagram's
  own envelope, not everything the connection sends (Budget).

`MAX_ACTORS`'s floor assert of 31 no longer bounds the told set; the constant becomes the records a part carries.

## The send schedule and its invariant

This replaces the balanced-average argument of the first draft, which did not hold on every tick (astra's Must 1:
223 departures in a tick with 16 floor members due already cost 2,006 B if departures go at once). It refines step 4a's
agreed rule (`research/told-send-phase-lead.md`) in one place: an actor's phase is a class the sender assigns at
admission, not its slot, so the sender can keep each class within its bytes. Everything else in that rule stands: the
reservations, admissions by priority with ties by slot, early refreshes ordered by age from spare bytes, at most one
send per actor per tick, re-tells cancelling departures.

**States.** Toward one client, each slot other than the own actor is in one state:

| State | Sent | Bytes a send | Charged to |
|---|---|---|---|
| K | every tick, in part 0 | 36 | the fixed reservation |
| floor | on its class's tick | 36 | its class: 36 |
| departing | on its class's tick, from the departure until its tick + E_t | 3 | its class: 3 (or a free K seat, below) |
| untold | never | 0 | nothing |

**Classes.** There are N classes. On each issued tick the sender serves one class, the next in rotation; rotation
advances per issued tick, not per tick number (Skipped periods, below). A floor or departing slot belongs to exactly
one class and is sent every time its class is served, so its sends are exactly N issued ticks apart.

**Reservations.** For the part count P (load check, below):
- H(P) = (37 + 50) + (P − 1) × (12 + 50), the headers and transport of every part;
- the fixed reservation R = H(P) + 36 × (1 + K): own and K every tick, whatever their number;
- the class budget Q = B − R.

**The invariant: every class's charge is at most Q.** Then every tick sends at most R + Q = B of mandatory bytes,
whichever class is served and whatever states its slots are in; departures deferred to their class's tick included.
Bytes left on a tick (a class under Q, K seats empty, fewer parts used) go to the optional sends: first tells sent
ahead of their class's tick, departures sent at once, early refreshes.

**Every transition keeps it.** The mandatory ones never raise a class's charge:
- floor to departing (left interest, despawned or shed): 36 to 3 in the same class.
- departing to untold, when its tick + E_t passes: 3 to 0.
- K to floor and floor to K together (a swap of priorities): the promoted member frees 36 in its class, which the
  demoted one takes. Several at once pair one to one.
- a K member departs: if a floor member is promoted to fill K, the departure takes the class it freed (3 of 36); if
  none is, K has a free seat, which carries the departure inside R until an admission needs that seat, and the
  admission then must first place the departure in a class with 3 B of room.

The ones that raise a charge are admissions, optional and made only where they fit:
- a first tell or re-tell (re-tell cancels the slot's departure, freeing its 3) joins the class of lowest charge, ties
  to the lowest index, and only if that class has 36 B of room;
- an admission straight into K demotes a K member, which needs the same room.

**Admission order and overload (call 4).** Candidates are admitted in descending priority, ties by ascending slot.
When the highest-priority candidate does not fit and a told floor member has lower priority, the lowest-priority
floor members are shed, lowest first, each counted, until a class has room for the candidate; a shed member becomes
departing in its class. While any is shed, part 0's overloaded bit is set. So the actors that leave are always the
lowest-priority ones, as call 4 says.

**Where shedding cannot happen.** A class always has room for an admission when the lowest class charge is at most
Q − 36. Every slot but the own one and K charges at most 36, so with physical capacity C (every slot of the table,
held ones included) the lowest charge is at most floor(36 × (C − 1 − K) / N). Shedding is impossible when that is at
most Q − 36. Load reports this shed-free capacity beside capacity.actors.

**Load check.**
1. P is the least count whose parts hold the most the reservations allow, B − H(P), at the worst packing: a part
   closes with up to 35 B unused (a record that did not fit), and holds at most 255 departures. Refused above 16.
2. Q ≥ 36: a class holds at least one floor member. Refused otherwise.
3. Departures in one tick are at most C − 1 (one pending per slot): they must fit P parts at 255 a part beside own and
   K, or P is raised.
4. The shed-free capacity is reported; a capacity.actors above it is allowed (call 4 handles it) and logged.

## Budget

Constants: an actor record 36 B, a departure 3 B, part 0's header 37, a later part's 12, T = 50 a datagram.
At 30 Hz, 500 kbit/s is 500,000 / 8 / 30 = 2,083 B a tick.

**The other datagrams a client is sent a tick** (content: `digests_per_tick` 8, `column_digests_per_tick` 2;
`BUILD_OUTCOME_RING` 8), each with its T:
- `Tick`: 9 + 50 = 59.
- `Digests`: 2 + 8 × 24 = 194, + 50 = 244.
- `ColumnDigests`, only after an edit changed heights: 2 + 2 × 20 = 42, + 50 = 92.
- `Builds`, only while building: 2 + 8 × 9 = 74, + 50 = 124.
- Standing: 59 + 244 = 303 B a tick. Worst, building beside edited columns: 519.

So B ≤ 2,083 − 519 = 1,564, and B = 1,536.

**The reservations at the defaults** (K 16, N 15, B 1,536):
- P: one part holds 1,113 B, short of B − H(1) = 1,449. Two parts hold (1,113 − 35) + (1,138 − 35) = 2,181 at the
  worst packing, over B − H(2) = 1,387. So P = 2.
- H(2) = 87 + 62 = 149. R = 149 + 36 × 17 = 761. Q = 1,536 − 761 = **775 B a class**: 21 floor members (756 B), or
  any mix of 36 and 3 B charges up to 775.
- Every tick: at most 761 + 775 = **1,536 B**, by the invariant, departures included.
- Departures: part 0 holds (1,113 − 612) / 3 = 167 beside own and K, part 1 up to 255: 422 a tick, over C − 1 for any
  C up to 423.

**Capacities.**

| | Formula | Defaults |
|---|---|---|
| Shed-free physical capacity | the largest C with floor(36 × (C − 1 − K) / N) ≤ Q − 36 | C − 17 ≤ 308: **C ≤ 325** |
| Stable, departure-free told set | 1 + K + N × floor(Q / 36), with classes full and balanced and no departures pending | 1 + 16 + 15 × 21 = **332** |

332 is the most a client can be told at once, not an overload threshold: departures pending take class bytes, and
an unbalanced class can refuse an admission below it. What guarantees no shedding is the physical capacity: a table of
at most 325 slots, held ones included, never sheds a told actor at the defaults, whatever the churn.

**At the scenarios' and targets' capacities**, all at or under 325, so no shedding:

| Capacity C (physical) | Where | Floor members at full fill | Their class charge, balanced | Sent a tick, full fill |
|---|---|---|---|---|
| 16 | `content/local/server.ts` | 0 (all 15 others in K) | 0 | 37 + 16 × 36 + 50 = 663 (one part) |
| 136 | R128 (scenario) | 119 | 8 × 36 = 288 | 37 + 25 × 36 + 50 = 987 (one part) |
| 256 + headroom ≤ 325 | R256, D256 (256 live) | 239 | 16 × 36 = 576 | (37 + 30 × 36) + (12 + 3 × 36) + 100 = 1,337 |

**The datagram envelope.** Charged as above, the datagrams a client is sent come to at most (1,536 + 519) × 240 =
**493.2 kbit/s**, 441.4 standing. That is a model of the datagrams' own bytes, not a bound on the connection: quinn's
transmit counter (`core/src/net/server.rs#Meter`) also counts acknowledgement and other control frames, padding and
stream traffic. Within 500 kbit/s that leaves 6.8 kbit/s for them. The proof is the measured gate, the busiest of
eight full-view clients at step 6, not this arithmetic. The model is conservative where it can be checked: it reads
today's full8 phase (eight told, a 34 B header) as 59 + (34 + 8 × 36 + 50) + 244 = 675 B a tick, 162 kbit/s, where
step 1 measured 153 (STATE Evidence).

## The slot hold

A slot freed at tick d is given to no new actor before d + E_t + 1 (49 ticks at the defaults). Every send of its
departure is then over before the new occupant's first word, whose tick exceeds the old occupant's last heard tick
plus E_t, so the receiver retires the old actor on arrival.

- **Physical against live capacity.** Held slots are table slots: capacity.actors counts them, and the sender's
  departure state (one per slot), the client's watermarks and the shed-free bound are all sized by it. D256 and R256
  are 256 *live* actors; their tables are 256 plus headroom, at most 325 to stay shed-free.
- **A spawn that finds only held slots free** is refused with a reason of its own (held, not full), counted apart. A
  caller that must place an actor retries it on later ticks; the earliest hold ends within E_t + 1 ticks, so the retry
  is bounded.
- **The world scenario** (`server/tests/support/world.rs#raise_horde`) spawns one hunter at a time and despawns an
  unfit one at once, and the 128-hunter horde follows the 32-hunter one's dispersal; both leave held slots behind while
  it is still spawning. `raise_horde` retries a held refusal (it panics on any refusal but no-place today), and its
  scenario's capacity gains headroom for the unfit despawns it expects, so the retries are few; the retries are
  reported with the phase. Step 4b sets both.

## Completeness and the overload signal

Part 0's told flags byte:
- bit 0, **untold**: the client's interest holds actors that are not in its told set: candidates not yet admitted, or
  actors shed;
- bit 1, **overloaded**: call 4 has shed actors from this client's told set that are still in interest;
- the other bits are zero; a decoder refuses a set one.

The client judges its told set **complete as of its newest tick t** only when all of these hold:
1. it has heard every part of every tick in (t − N, t];
2. no part 0 among them has the untold bit or the overloaded bit (overload is rejected explicitly, though it implies
   untold);
3. no slot is unresolved (below);
4. every told actor's kind is one the client knows (today's guard, `capi/src/state.rs#Bystanders`).

Why 1 suffices for members heard: every member is sent once in every N issued ticks (its class), so a whole window
holds a send of each, first tells lost earlier included. A ghost (a lost departure) is not covered and need not be: an
extra bystander makes placement more conservative.

**An update an expiry horizon rejected leaves the slot unresolved** (astra's Must 2). The case, within the covered
trace: an actor last heard at tick 1 departs at 2; the departure and its repeats are all lost; it is re-told at 47,
which cancels its repeats; tick 50 arrives before the delayed tick-47 part (3 ticks late, within the trace's delay).
At 50 the client expires the ghost (1 + 48 < 50) and raises the slot's watermark to the horizon, 49; the tick-47
re-tell then arrives and is dropped, as it must be, since a word below the horizon cannot be told from a stale one.
Every part of ticks 36 to 50 may be heard and no untold bit set, yet a told actor is missing. So:
- a word dropped because it is at or below a watermark that *expiry* raised, and above the slot's last applied tick,
  marks the slot unresolved up to that horizon;
- the slot is resolved by a newer applicable word or departure for it, or once a whole window lies above the horizon
  (t − N ≥ the horizon), since then the actor's class has been served after it;
- the client keeps one "unresolved until" tick, the highest such horizon, and judges incomplete while t − N is below it.
  A word dropped under a watermark an update or departure raised (ordinary reordering) does not mark anything.

**The milestone's no-expiry guarantee is kept.** That guarantee is that no actor the client holds and that is still
told within the trace is expired. In the case above, what expired is the ghost of the actor's first stay, correctly,
48 ticks after its last word. Its second stay is not yet held when its first word is dropped: the drop costs it its
first word, like one lost update, and it is held from its class's next send, at most N later, which is above the
horizon. A module test scripts exactly this order and checks both: the ghost expires at 50, the re-told actor is held
by its next class send, and the told set reads incomplete from the drop until it is resolved.

**What the signal costs:** the part byte and the flags byte in part 0 (2 B a tick) and a departure count (1 B a part).
No membership digest, omission count or acknowledged history (lightyear.md, Rejected and Do not copy). The client
keeps, for each of the last N ticks, which parts it heard and the flags, a static ring sized by N, and the one
unresolved tick.

## Skipped periods

A tick that overruns makes the server skip periods (`server/src/sim.rs#Clock::end`): their tick numbers are never
issued, and nothing is sent for them. The timing guarantees are stated in issued ticks, and the covered trace
assumes none are skipped:
- **Excluded from the guarantee.** A skip of s periods adds s tick numbers to every actor's gap between sends (the
  class rotation advances per issued tick, so a class keeps its place rather than waiting a whole interval). The
  client's clock, the newest tick heard, jumps by s, so the margin E_t holds beyond the trace's (L + 1) × N, the delay
  bound, shrinks by s; an actor that also loses L updates may then be expired and pop. Skipped periods are judged at
  none on the reference machine (`missed_ticks`, D-CBCY4M2MH23FPM7A's consequences), and a pop is counted.
- **Completeness** reads incomplete for N ticks after a skip: the skipped numbers have no parts. Conservative.

## Self-contained refreshes with expiry

Every actor record is the actor's whole state as of the part's tick, never a delta: it applies alone, whatever was
lost before it, against no baseline. The client acknowledges no server tick for actors. Silence is not "unchanged":
an actor unheard past E_t is expired (milestone DESIGN, Expiry). This is what D-X64KZJS6PXJEYSZI's actor-delta
consequence now says.

## Placement on a lossy link: the window rule, (a)

3c builds the corrected window rule above. It is sound and meets the criterion as written, and it is conservative:
on a lossy link, while a crowd is told, the window is often not whole. At 2% independent loss and a fixed part count,
a window of 15 ticks is whole with probability 0.98^15 = 0.74 at one part a tick (R128) and 0.98^30 = 0.55 at two
(R256). Those are probabilities of a complete window, not the share of placement attempts withheld, which also depends
on when players place; the impaired demo (step 5) counts what is withheld. Today's guard fires when 31 or more are
told (`expected >= MAX_ACTORS`), on an incomplete frame and on an unknown kind.

**A later option, (b), not offered now:** part 0 could say whether every actor near the player is among own and K,
so that placement needs only the newest part 0. As first written it was not sound: it ignored the own actor's
displacement between the sampled and the predicted pose, the eye-to-feet offset, the voxel's extent, the bystander's
box and discontinuous movement, while `core/src/build.rs` tests reach from the eyes to the nearest point of the voxel
and occupancy against a grown actor box. It may come back only with:
- a proved geometric envelope for the actual placement, covering the sample's age and every motion bound;
- a conservative fallback whenever those bounds fail (a teleport, a mode change, an age past the bound);
- the owner's approval to narrow "conservative on incomplete told sets" to the actors that could reach the placement.

## What each later step takes from here

- 3b: two tags and the part byte; every part of a tick accepted; the watermark compares the part's tick, and a
  departure's tick less its age; `expiry_ticks` in the `Welcome` and its refusal.
- 3c and 3d: the four-part completeness judgement replaces `frame_full`; the unresolved tick; the test view exposes
  the told set, each actor's age and the judgement.
- 3e: lights follow the told set across parts.
- 4a: states, classes and the rotation per issued tick, the reservations, the invariant and its transitions,
  admissions and shedding, the flags, the load check, counted sheds and held refusals.
- 4b: the hold, the held refusal, `raise_horde`'s retry and headroom.
- 4c: E_t from the `Welcome`; the window ring and the unresolved tick beside the watermarks.

**Tests this design adds** to the milestone's list: the expiry-horizon drop above (ordering, completeness and the
re-told actor held by its next send); the invariant held under a script of every transition at a full class
(promotions, demotions, a K member departing with and without a promotion, re-tells, sheds); the per-tick bytes never
over B with 223 departures in one tick beside a full class; a departure's age at E_t = 255; a `Welcome` whose
`expiry_ticks` is not above N refused; a held spawn refused apart and retried.

## Records

- D-PLHL4VJV6T22U665 (proposed, structural): why the told wire is shaped so, with refs. The lead accepts it at merge.
- D-X64KZJS6PXJEYSZI, amended in place: only its actor-delta consequence, now a short rationale and a ref to
  D-PLHL4VJV6T22U665; the decision and the intents sentence stand.
- Once 4a lands, L-LV4XWVD3MPHJB3NI and D-NTKW5HHXYHUXCDWG's "the datagram has no slack" stop binding (harvested).
