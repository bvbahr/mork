# told: the wire's design (step 3a)

The milestone's DESIGN.md (Replication, Expiry and ordering, Each consumer changes with the wire) holds the
contract: the classes, the covered loss trace, E_t, the per-slot watermark and the expiry horizon, the receiver's
retirement on arrival, and the consumers' changes. This page settles what it left to the slice: the parts of a tick
and their bytes, the departure record, the send schedule's invariant, packing and the load check built on them, how a
part is identified and a told set judged complete, the overload signal, where the values live, the slot hold, and
what the timing guarantees assume. The send schedule is step 4a's rule as amended on the shelf
(`research/told-send-phase-lead.md`, revision 4); this page adds what that rule leaves to the wire. The durable why
is D-PLHL4VJV6T22U665; D-X64KZJS6PXJEYSZI's actor-delta consequence is amended to it. Revised twice after astra's
reviews (adopt with changes; every finding applied).

## Values

In server content (`world.told`), D-3POLEMZNRYHNLS6C:

| Value | Default | Meaning |
|---|---|---|
| `others_every_tick` (K) | 16 | the others told every tick besides the own actor |
| `bytes_per_tick` (B) | 1536 | a client's told bytes a tick, each part charged its transport bound |
| `losses_covered` (L) | 2 | consecutive lost updates of one actor the trace covers |
| `delay_ms` | 100 | the trace's delay and reordering bound |

Derived on the server, in `u32` with checked arithmetic (an overflow is a load refusal, not a wrap):
- N = floor(tick_hz / 2), the floor interval in issued ticks: 15 at 30 Hz.
- delay_ticks = ceil(delay_ms × tick_hz / 1000): 3.
- E_t = (L + 1) × N + delay_ticks: 48 (1.6 s).

**One rule, checked on both sides: 1 ≤ N < E_t ≤ 255.**
- The server checks it at load, after the checked derivation, and refuses content that breaks it, naming the bound.
- The `Welcome` carries E_t as a `u8`, `expiry_ticks`. The client derives N from the `Welcome`'s `tick_hz` with the same
  code and refuses a `Welcome` that breaks the rule, as malformed (D-4Y4EBIKXBMFBDA77; the refusal test names each
  bound by value). So no configuration the server accepts is refused by its clients, and none it refuses is sent.
- Why each bound: N ≥ 1 because a zero interval has no classes; E_t ≤ 255 so every departure tick a send can carry is
  representable in the departure's age byte; N < E_t is a requirement on supported configurations, so that the horizon
  outlasts a floor interval with room for at least a tick of delay or loss. (The horizon is inclusive, so E_t = N alone
  would not expire an on-time word; the strict bound is a requirement, not that.)
- What it admits: at the default L and delay, tick rates up to 159 Hz (3 × 79 + 16 = 253; at 160 Hz, 3 × 80 + 16 =
  256 is refused). With reduced L and delay, N < E_t ≤ 255 still caps a told rate at 509 Hz (N ≤ 254). `MAX_TICK_HZ`,
  1000, remains the general content ceiling, not a supported told rate.

Load also refuses K above 29 (own and K ride part 0), and a B whose reservations, packing or exhaustion condition
fail (The send schedule).

## The parts of a tick

A tick's told traffic is 1 to P parts, P ≤ 16, each one datagram, each decodable and applicable alone: every part
carries its tick, and the tick is the version of every record in it. The sender composes and packs the whole tick
before sending any part, so each part can name the last index.

| Part | Tag | Header | Bytes |
|---|---|---|---|
| 0 | `Actors` | tag 1, tick 8, applied seq 4, applied tick 8, refused seq 4, placement 4, held 4, part 1, told flags 1, stalled seq 4, climb 1, own exact offset and velocity 24, actor count 1, departure count 1 | 66 |
| 1.. | `ActorsPart` | tag 1, tick 8, part 1, actor count 1, departure count 1 | 12 |

- **The part byte:** the low nibble is this part's index, the high nibble the tick's last index. A decoder refuses an
  index above the last, an `Actors` whose index is not 0, and an `ActorsPart` whose index is 0.
- **Part 0** carries the client's own state (acknowledgements, placement, held intent), the own actor as its first
  record and the K others after it, so header and own actor stay one sample (as today) and every every-tick record is
  in one datagram. Its body holds 1,150 − 66 = 1,084 B; a later part's 1,150 − 12 = 1,138 B.
- **Records** follow the header: within each part, the actor records (36 B, unchanged) first, then the departure
  records. A slot appears at most once in a tick, across all its parts. A part carries at most 255 of each (the counts
  are bytes).
- **The departure record**, 3 B: the slot (u16) and the departure's age in ticks (u8); the departure tick is the
  part's tick less the age. No incarnation: the watermark alone orders a departure against the slot's words
  (milestone DESIGN, Departures and their repeats). A departure says the slot is no longer told to this client, as of
  its tick, whether the actor left interest, was despawned or was shed by overload. Every send of it falls within
  E_t ≤ 255 of its tick, so the age is always representable.
- **Transport charge.** Each part is charged its encoded bytes plus T = 50 B: the 1-RTT short header at its longest
  with its tag (41, `QUIC_SHORT_HEADER_OVERHEAD_BYTES`) and the DATAGRAM frame's bound (9). This is the datagram's
  own envelope, not everything the connection sends (Budget).

`MAX_ACTORS`'s floor assert of 31 no longer bounds the told set; the constant becomes the records a part carries.

## The send schedule

The amended send-phase rule settles the classes, the deadlines, the turns, the order of equally eligible sends and
that spare bytes cause no eager refreshes. This section gives what the wire needs from it: the states and their
charges, the invariant, every transition that keeps it, admission, shedding, packing and the load check.

**States.** Toward one client, each slot other than the own actor is in one state:

| State | Sent | Bytes a send | Charged to |
|---|---|---|---|
| K | every tick, in part 0 | 36 | its K seat in R |
| floor | on its class's turn | 36 | its class: 36 |
| departing | on its class's turn, from the departure to its tick + E_t; also once in the tick it arises, if the packed tick has room | 3 | its class: 3 |
| untold | never | 0 | nothing |

**Classes.** N classes; each issued tick serves the next in rotation. Every floor and departing slot has a class,
assigned when it enters that state and kept while it stays (the rule); a departure's turns follow its class from its
first.

**Reservations.** For the part count P (Packing):
- H(P) = (66 + 50) + (P − 1) × (12 + 50), the headers and transport of every part;
- R = H(P) + 36 × (1 + K): own and K seats every tick, charged in full whether a seat is filled or vacant;
- the class budget Q = B − R.

**The invariant: every class's charge is at most Q, and K is the told set's highest priorities.** The first gives
mandatory bytes of at most R + Q = B on any tick, whichever class is served, and Packing shows they fit P parts. The
second holds because every tick's plan settles K as the told set's top; it means a vacant K seat implies no floor
member (one would have been promoted), so while a seat is vacant every class holds only departures.

**Each tick's changes are one plan, applied whole.** The sender builds the plan against the tick's starting state and
applies it after its last candidate, before packing; no transfer between classes is applied provisionally, so a
member whose K membership a later step of the plan reverses never moves.
1. **Leavers:** told members that left interest or were despawned become departures.
2. **The final K:** the K highest priorities among the told members that stay and the candidates accepted so far.
   The members entering K from the floor are the actual promotions; the members leaving K are the outgoing ones
   (departures and demotions).
3. **Pairing:** actual promotions pair with outgoing members in priority order, the highest with the highest,
   deterministically. An outgoing member takes its partner's class: a demotion 36 for 36, a departure 3 in the 36
   freed. A floor member that does not end in K is not a promotion: it keeps its class and deadline.
4. **Candidates**, in descending priority with ties by ascending slot: each re-derives steps 2 and 3 with itself
   added, and is accepted into the plan only under the admission check below; otherwise the plan stays as it was.

**Transitions with guaranteed room**, which need no check:
- floor to departing: 36 to 3 in its class.
- departing to untold, once its tick + E_t passes: 3 to 0.
- an outgoing member paired with a promotion: 36 for 36, or 3 in the 36 freed.
- an unmatched departure from K in a plan without candidates. Without candidates, outgoing members outnumber
  promotions only when the floor runs out, so the floor is empty: every class holds only departures and the
  least-charged one is at most 3 × floor((C − 1) / N) ≤ Q − 36 (the load condition under The K guarantee). The
  departure raises that class's charge by 3, ties to the lower index. (No departure waits for a class or moves later,
  so no parked state on a seat is needed.)

**The admission check** covers every change a candidate brings to the plan: its first tell or re-tell, and the
outgoing members the re-derived pairing leaves unmatched. When a candidate enters the final K, the lowest member Y of
the previous final K leaves it: if Y was a K member at the tick's start it is demoted; if Y was an actual promotion it
stays on the floor in its own class, and the outgoing member paired with it is unmatched. Each change needs room:
- **the candidate into a vacant K seat** (fewer than K are told): none; the seat's bytes are reserved in R.
- **the candidate into the floor** (it does not enter the final K): 36 B in a class.
- **an unmatched demotion**: 36 B in a class, keeping its deadline (its last actual send plus N).
- **an unmatched departure**: 3 B in a class.

**Placement** is recomputed from the tick's starting charges for every candidate and every shedding prefix, never
adjusted from an earlier attempt: the charges of what the plan keeps in place (floor members that stay, paired
outgoing members, sheds of starting floor members) are applied first, then the records of 36 B that need a class in
descending priority, then the departures that need one in ascending slot, each in the least-charged class with room,
ties to the lower index. If one cannot be placed, the shedding search runs. A re-tell of a departing slot frees that
departure's 3 B in its class before placing. The candidate is accepted only if all of
its changes fit both the resulting reservations (every class at most Q) and the actual packed tick (this tick's
mandatory records, the candidates already accepted and this first tell, packed within P parts and B). Nothing is
changed before that, not even the cancellation of the slot's departure repeats that a re-tell would make.

**Defer, never shed, for want of bytes today.** If the reservations fit but the packed tick does not (this tick's
class is full, or the parts are), the admission waits for a later tick, unchanged; nothing is shed and no departure
is cancelled. A re-tell so deferred leaves the slot's departure repeats running until the actual re-tell.

**Shedding (call 4) is a bounded search over the globally lowest priorities**, run only when the reservations cannot
place a candidate's changes, never for want of bytes today:
1. Order the plan's floor members of lower priority than the candidate by ascending priority, ties by descending slot.
   They are the starting floor members that stay on the floor and the starting K members the plan demotes, placed or
   not.
2. Shed them one at a time in that order, each a counted departure, and after each recompute the placement from the
   tick's starting charges with the prefix shed. A shed starting floor member keeps its class, at 3 B instead of 36. A
   shed starting K member becomes an outgoing departure, paired with a promotion or unmatched like any other, and
   placed by the same rules. No 36 B is ever subtracted for a record that was never placed.
3. Stop at the first prefix with which every change places: the prefix and the candidate are accepted together, after
   the same packed-tick check (if the tick cannot take them, defer, shedding nothing).
4. **Exhaustion:** if the whole order is shed and the changes still do not place, nothing changes: the candidate stays
   untold, counted, and the untold bit stays set.
The search visits each floor member at most once per candidate. The shed are always the lowest priorities below the
candidate, whichever class the room is found in, as call 4 asks.

**The K guarantee: the K highest priorities in interest are told every tick.** A candidate among them outranks every
floor member, a provisionally promoted Y and every demotion included, so its search may shed the whole floor. Then
every class holds only departures, and every change left to place is a departure of 3 B. Departures pending are at
most C − 1 (one per slot, C the physical capacity), so whenever one is placed the least-charged class holds at most
3 × floor((C − 1) / N), and it fits there. **Load refuses a configuration with 3 × floor((C − 1) / N) > Q − 36**: then a K
candidate's search is never exhausted, and it is accepted the tick it arises (its record and a demotion's are
mandatory bytes, so the packed tick takes them by Packing; a departure's send in the tick it arises is optional and
never blocks). At the defaults that is 3 × floor((C − 1) / 15) ≤ 710, any C up to 3,555; it is what refuses astra's
Q = 36 example. Exhaustion remains possible for floor candidates; that is call 4's outcome, and they wait untold.

**Packing.** The sender packs a tick in this order, and encodes each part's actors before its departures:
1. part 0: the own actor, then the K members;
2. departures, in ascending slot order, into parts from 0 up, each part taking as many as fit both its 255 count and
   its remaining bytes;
3. the remaining actor records (this class's floor members, first tells), into parts from 0 up, whole records only,
   as many as each part's remaining bytes take.

The load check runs this packer over every feasible mandatory count pair, the actor records a and departures d of a
tick: k ≤ K members, f floor members and d departures in the served class with 36f + 3d ≤ Q, so a = 1 + k + f. It
starts at P = 1, and while some pair needs more than P parts it raises P, recomputes H(P), R and Q, which shrink the
feasible pairs, and checks again; past 16 parts it refuses. Admissions and the optional sends (a first tell, a
departure's send in the tick it arises) are checked against the actual packing of their tick, never against this
bound.

**At the defaults the bound is proved, not only checked.** P = 1 cannot hold the own actor, K and a full class
(R(1) = 116 + 612 = 728, Q(1) = 808, which allows 22 floor records: 66 + 36 × 39 = 1,470 > 1,150). At P = 2:
H = 178, R = 790, Q = 746. Part 0 has at least 1,084 − 612 = 472 B after own and K, so it takes min(d, 157)
departures; d ≤ floor(746 / 3) = 248, so part 1 takes at most 91, under its 255. What is left for floor records is at
least (472 + 1,138) − 3d bytes over two parts, of which at most 35 per part is lost to whole records, so f records fit
whenever 36f + 3d ≤ 1,610 − 70 = 1,540. Since 36f + 3d ≤ Q = 746, two parts always hold a mandatory tick, with 794 B
to spare, and its bytes are at most R + Q = 1,536.

**Where shedding cannot happen** (a sufficient bound, not the tightest). An admission always finds room when the
least-charged class is at most Q − 36.
- With K full: every slot but own and K charges a class at most 36, so the least charge is at most
  floor(36 × (C − 1 − K) / N). At the defaults floor(36 × 296 / 15) = 710 ≤ 710 and floor(36 × 297 / 15) = 712, so
  C ≤ 313 suffices.
- With vacant K seats: no slot is floor (a floor member would be promoted), so classes hold only departures, the
  least-charged at most 3 × floor((C − 1) / N) ≤ Q − 36, the condition load already holds for the K guarantee. This
  covers C = 16, where C − 1 − K is negative.
So a table of at most 313 slots, held ones included, never sheds a told actor at the defaults, whatever the churn.

## Budget

Constants: an actor record 36 B, a departure 3 B, part 0's header 66, a later part's 12, T = 50 a datagram.
At 30 Hz, 500 kbit/s is 500,000 / 8 / 30 = 2,083 B a tick.

**The other datagrams a client is sent a tick** (content: `digests_per_tick` 8, `column_digests_per_tick` 2;
`BUILD_OUTCOME_RING` 8), each with its T:
- `Tick`: 9 + 50 = 59.
- `Digests`: 2 + 8 × 24 = 194, + 50 = 244.
- `ColumnDigests`, only after an edit changed heights: 2 + 2 × 20 = 42, + 50 = 92.
- `Builds`, only while building: 2 + 8 × 9 = 74, + 50 = 124.
- Standing: 59 + 244 = 303 B a tick. Worst, building beside edited columns: 519.

So B ≤ 2,083 − 519 = 1,564, and B = 1,536: P = 2, H = 178, R = 790, Q = 746 (Packing), at most 1,536 B every tick.

**Capacities.**

| | Formula | Defaults |
|---|---|---|
| Shed-free physical capacity (sufficient) | K full: the largest C with floor(36 × (C − 1 − K) / N) ≤ Q − 36; vacant seats: the exhaustion condition | **C ≤ 313** |
| Stable, departure-free told set | 1 + K + N × floor(Q / 36), with classes full and balanced and no departures pending | 1 + 16 + 15 × 20 = **317** |
| K never exhausted (load refuses past it) | 3 × floor((C − 1) / N) ≤ Q − 36 | C ≤ 3,555 |

317 is the most a client can be told at once, not an overload threshold: departures pending take class bytes, and an
unbalanced class can refuse an admission below it.

**At the scenarios' and targets' capacities**, all at or under 313, so no shedding:

| Capacity C (physical) | Where | Floor members at full fill | Their class charge, balanced | Sent a tick, full fill |
|---|---|---|---|---|
| 16 | `content/local/server.ts` | 0 (all 15 others in K) | 0 | 66 + 16 × 36 + 50 = 692 (one part) |
| 152 (8 players + 128 hunters + 16 held slots) | R128 (scenario): 128 live actors | 111 (128 − 1 − 16) | 8 × 36 = 288 in the six classes of 8; 7 × 36 = 252 in the other nine | 66 + 25 × 36 + 50 = 1,016 (one part), 980 from a class of 7 |
| 256 live plus at most 57 headroom ≤ 313 | R256, D256 (256 live) | 239 | 16 × 36 = 576 | (66 + 30 × 36) + (12 + 3 × 36) + 100 = 1,366 |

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
  are 256 *live* actors; their tables are 256 plus headroom, at most 313 to stay shed-free.
- **A spawn that finds only held slots free** is refused with a reason of its own (held, not full), counted apart. A
  caller that must place an actor retries it on later ticks. E_t + 1 ticks bounds the time to the earliest release,
  not success: competing spawns may take that slot first.
- **The world scenario** (`server/tests/support/world.rs#raise_horde`) spawns one hunter at a time and despawns an
  unfit one at once, and the 128-hunter horde follows the 32-hunter one's dispersal; both leave held slots behind while
  it is still spawning. `raise_horde` retries a held refusal (it panics on any refusal but no-place today), and its
  scenario's capacity gains headroom for the unfit despawns it expects, so the retries are few; the retries are
  reported with the phase. Step 4b sets both.

## Completeness and the overload signal

Part 0's told flags byte:
- bit 0, **untold**: the client's interest holds actors that are not in its told set: candidates not yet admitted
  (deferred or exhausted), or actors shed;
- bit 1, **overloaded**: call 4 has shed actors from this client's told set that are still in interest;
- the other bits are zero; a decoder refuses a set one.

The client judges its told set **complete as of its newest tick t** only when all of these hold:
1. it has heard every part of every tick in (t − N, t];
2. no part 0 among them has the untold bit or the overloaded bit (overload is rejected explicitly, though it implies
   untold);
3. t − N is at or above the client's unresolved horizon (below);
4. every told actor's kind is one the client knows (today's guard, `capi/src/state.rs#Bystanders`).

Why 1 suffices for members heard: every member is sent on its class's turn, once in every N issued ticks, so a whole
window holds a send of each, first tells lost earlier included. A ghost (a lost departure) is not covered and need not
be: an extra bystander makes placement more conservative.

**A word an expiry horizon drops leaves the told set unresolved.** The case, its phases pinned:
- an actor last heard at tick 1 departs at 2, into a class whose turns fall at 2, 17, 32 and 47;
- the departure's sends at 2, 17 and 32 are all lost (beyond L, which is how a ghost arises);
- it is re-told at 47, which cancels the repeat due at 47, into a class whose turns fall at 48 and 63 (the rule's one
  early refresh; the variant at 49 and 64);
- tick 50 arrives before the delayed parts of 47 and 48 (or 49), each within the trace's delay;
- at 50 the client expires the ghost (1 + 48 < 50) and raises the slot's watermark to the horizon, 49; the words of 47
  and 48 (or 49) then arrive and are dropped, as they must be, since a word at or below the horizon cannot be told
  from a stale one.

With the newest tick still 50, every part of ticks 36 to 50 has been heard with no untold bit, and no departure
repeat falls in that window to be lost apart from the case; yet a told actor is missing.

**The client keeps one conservative maximum, not per-slot state.** A word dropped because it is at or below a
watermark that expiry raised, and above the slot's last applied tick, raises the client's unresolved horizon to that
watermark (it never lowers). The told set reads incomplete while t − N is below it, even after the slot itself has
recovered; nothing clears it early. One `u64` beside the watermarks, and no per-slot bookkeeping to get wrong. A word
dropped under a watermark an update or departure raised (ordinary reordering) does not raise it.

**Recovery.** The re-told actor is held on the first received applicable update stamped above the horizon; absent
further losses, a send above the horizon occurs within N issued ticks of the horizon. In the case above that is its
class's turn at 63 (or 64). In the tick-48 variant the actor is held again at 63, yet the set still reads incomplete
(63 − 15 = 48 < 49); in both it reads complete from t = 64 (64 − 15 = 49), if every part of 50 to 64 was heard.

**The milestone's no-expiry guarantee, stated for a stay.** A told stay is an uninterrupted run of a slot in the told
set, from its first tell or re-tell to its departure. Within the covered trace and with no skipped periods, the client
never expires an actor during a stay of which it has heard a word: the stay's words are at most N issued ticks apart,
at most L in a row are lost, each arrives within the delay bound, so the next is heard within (L + 1) × N +
delay_ticks = E_t of the last. The guarantee is per stay, not across a departure: in the case above the first stay's
ghost expires correctly, and the second stay is held from its first word above the horizon.

**What the signal costs:** the part byte and the flags byte in part 0 (2 B a tick) and a departure count (1 B a part).
No membership digest, omission count or acknowledged history (lightyear.md, Rejected and Do not copy). The client
keeps, for each of the last N ticks, which parts it heard and the flags, a static ring sized by N, and the one
unresolved horizon.

## Skipped periods

A tick that overruns makes the server skip periods (`server/src/sim.rs#Clock::end`): their tick numbers are never
issued, and nothing is sent for them. The timing guarantees are stated in issued ticks, and the covered trace
assumes none are skipped:
- **Excluded from the guarantee.** A skip of s periods adds s tick numbers to every actor's gap between sends (the
  class rotation advances per issued tick, so a class keeps its place rather than waiting a whole interval). The
  client's clock, the newest tick heard, jumps by s, so the margin E_t holds beyond the trace's (L + 1) × N and delay
  bound shrinks by s; an actor that also loses L updates may then be expired and pop. Skipped periods are judged at
  none on the reference machine (`missed_ticks`, D-CBCY4M2MH23FPM7A's consequences), and a pop is counted.
- **Completeness** reads incomplete for N ticks after a skip: the skipped numbers have no parts. Conservative.

## Self-contained refreshes with expiry

Every actor record is the actor's whole state as of the part's tick, never a delta: it applies alone, whatever was
lost before it, against no baseline. The client acknowledges no server tick for actors. Silence is not "unchanged":
an actor unheard past E_t is expired (milestone DESIGN, Expiry). This is what D-X64KZJS6PXJEYSZI's actor-delta
consequence now says.

## Placement on a lossy link: the window rule, (a)

3c builds the completeness judgement above. It is sound and meets the criterion as written, and it is conservative:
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
  departure's tick less its age; `expiry_ticks` in the `Welcome` and the shared 1 ≤ N < E_t ≤ 255 check.
- 3c and 3d: the four-part completeness judgement replaces `frame_full`; the unresolved horizon; the test view exposes
  the told set, each actor's age and the judgement. 3d exposed the set and the ages; the judgement is exposed with
  the judgement itself, in 3c (or 4c, where the unresolved horizon and the watermarks it reads are built).
- 3e: lights follow the told set across parts.
- 4a: the states and charges, classes and the rotation per issued tick, the reservations, the invariant and its
  transitions, the tick's plan with its final K and pairing, the all-or-nothing admission check, deferral, the global
  shedding search and its exhaustion,
  the packer, the load checks, the flags, counted sheds, exhaustions and held refusals.
- 4b: the hold, the held refusal, `raise_horde`'s retry and headroom.
- 4c: E_t from the `Welcome`; the window ring and the unresolved horizon beside the watermarks.

## Tests this design adds

Beside the milestone's list and the send-phase rule's Evidence (its cohort tests, the balanced bound for initially
empty classes with equal-cost admissions whatever the slot residues, deterministic pairing of simultaneous swaps, no
eager refreshes from spare bytes):
- **Expiry drop and recovery:** the script above, phases pinned (departure turns 2, 17, 32, then 47 cancelled by the
  re-tell; the re-tell's turns 48 and 63, variant 49 and 64): the ghost expires at 50; after the drops, with the
  newest tick 50, the window 36 to 50 is whole and still reads incomplete; in the tick-48 variant the actor is held
  again at 63 while the set reads incomplete; both variants read complete at 64.
- **A continuous stay is never expired:** words every N issued ticks with L lost in a row and the delay bound.
- **The invariant under every transition at a full class:** a swap, simultaneous swaps paired deterministically, a K
  member departing with and without a promotion, re-tells, sheds; every class at most Q after each.
- **A provisional promotion reversed:** a floor member due this tick is promoted in the plan when a K member departs,
  then displaced from the final K by a higher candidate the same tick: it keeps its class, is sent on its turn this
  tick (its gap at most N), and the unmatched departure is placed in a class with room, shedding if it must.
- **A K member departing with no floor:** its departure takes the least-charged class at once and is served from that
  class's first turn; with classes loaded to the load bound, that class still has room.
- **A vacant K seat:** a candidate takes it with no class charge, beside classes at Q.
- **All or nothing:** an admission that fits the reservations but not the packed tick changes nothing, its slot's
  departure included.
- **A deferred re-tell with all its repeats still active:** the repeats go on until the actual re-tell.
- **Exhaustion:** a floor candidate whose search sheds its whole order and still finds no room (the classes full of
  members that outrank it) stays untold, counted, with nothing shed; a K candidate at the load bound is accepted, its
  unmatched change placed after its search; a configuration past the bound is refused at load.
- **Shedding takes the globally lowest:** at Q = 746, class A holds 20 floor members and 8 departures (744), class B
  20 floor members (720), every other class is full of members that outrank the candidate, and the three lowest
  priorities are in A, B and A in that order. The search sheds the lowest (A, 711: no room) and then the second (B,
  687: room) and stops; the candidate goes to B. Both sheds and the admission are accepted together, or, failing the
  packed-tick check, none.
- **Shedding an unplaced demotion:** N = 2, K = 3, Q = 48, C = 7 (load passes: 3 × 3 = 9 ≤ 12), three starting K
  members and an empty floor, and three candidates that outrank all three. The first two candidates each place a
  demotion, one per class (36 and 36). The third recomputes: the two higher demotions fill both classes and the lowest
  cannot be placed, so the search sheds it, the lowest of the order, as a departure of 3 B, never subtracting a 36 B
  it never had. All three candidates enter K, the lowest former K member departs, and the classes charge 39 and 36.
- **Packing:** every feasible count pair at the defaults fits two parts; a configuration whose pairs need more raises
  P and recomputes H, R and Q; past 16 parts it is refused; actors precede departures in each part.
- **Per-tick bytes:** never over B, with 223 departures arising in one tick beside a full class.
- **Validation:** a departure's age at E_t = 255; L = 0 and delay 0 (E_t = N) refused at load and, sent anyway, in a
  `Welcome` by the client; 159 Hz admitted and 160 Hz refused at the defaults.
- **Holds:** a held spawn refused apart and retried.

## Records

- D-PLHL4VJV6T22U665 (accepted, structural): why the told wire is shaped so, with refs.
- D-X64KZJS6PXJEYSZI, amended in place: only its actor-delta consequence, now a short rationale and a ref to
  D-PLHL4VJV6T22U665; the decision and the intents sentence stand.
- Once 4a lands, L-LV4XWVD3MPHJB3NI and D-NTKW5HHXYHUXCDWG's "the datagram has no slack" stop binding (harvested).
