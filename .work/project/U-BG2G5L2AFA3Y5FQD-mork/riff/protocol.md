# mork: network protocol riff

Status: riff, 2026-12-04. Rulings so far are marked **settled**; everything else is a proposal.

## Principle

Versioned state is the truth; events are the fast path and the presentation. Every event carries the version
it moves its subject to, and a client that sees a gap discards and refetches state. Persistence stores
state, never an operation log: No Man's Sky's replayed terrain-edit log grew until it had to be capped.

## Channels, by kind of data

| Data | Model | Delivery |
|---|---|---|
| Terrain chunks | Version + hash at subscribe; delta from generated terrain only on cache miss; versioned edit events while subscribed | Reliable, one stream per chunk (no head-of-line blocking across chunks) |
| Actors (zombies, players, items) | Snapshot deltas against the client's acked baseline; interest set + priority accumulator; quantised | Unreliable datagrams |
| Happenings (sounds, hits, refusals) | Filtered view of the sim's per-step event list | Reliable, ordered |
| Private state (inventory, character) | Whole state on join, then versioned deltas | Reliable |
| Client → server | Tick-stamped input stream, with redundant recent inputs; intents with sequence numbers, acked or refused with a reason | Inputs unreliable, intents reliable |

Transport: QUIC (quinn) inside the Rust shared core; the C client sees messages in and intents out.

## Terrain

- **Cubic chunks** (settled: verticality matters, with basements, tall buildings and mountains). Interest is a
  3D volume, not a column stack. The open risk: skylight across cubic chunks is the known hard problem
  (the Cubic Chunks mod for Minecraft fought it, and skylight was skelly's biggest rendering sink). Decide
  the lighting model alongside the chunk model.
- An untouched chunk is generated on the client and checked against the hash the server sent, so worldgen's
  cross-platform exactness is checked on every chunk load.
- **Bounded client cache** (settled), keyed by world, chunk and version; versions are only comparable within
  one evaluated-content identity. Evict least-recently-used by bytes.
- Block intents carry a sequence number that the server acks or refuses, so a refused prediction always rolls back
  (Minecraft's ghost blocks, fixed in 1.19).

## Actors and rates

- **Sim at 30 Hz** (settled as the starting point).
- Snapshot rate is **per entity, not global**: a priority accumulator decides who goes in each packet. Near
  and interacting actors go every tick or every second tick; distant shamblers every 4–8 ticks. Snapshots
  stay on tick boundaries (30/15/7.5 Hz). The client interpolates with a buffer of a few snapshots.
- Rough size: about 12 bytes per actor (id, position quantised relative to the chunk, yaw, animation
  state). With 300 actors in view all sent at 15 Hz that is about 54 KB/s before deltas, and deltas cut
  most of it (shambling actors change slowly). Bandwidth is not the bottleneck for hundreds of actors.
- The bottleneck on the reference machine (11th-gen i7 with Iris Xe, "turd1") is the client: posing and
  drawing hundreds of skinned actors. Plan for instanced GPU skinning per kind (td1), composer LOD (distant
  actors re-pose at a lower rate), and a budget measured on turd1 from the first slice.
- **Prediction scope: needs a spike and measurement** (settled as open).

## Static allocation (TigerBeetle style)

Allocate everything at startup, sized from declared capacities, and never resize. Steady-state ticks never
allocate.

- Why it fits: every bound becomes a declared capacity (max players, chunks per interest volume, actors,
  events per step) rather than an emergent one. There is no out-of-memory or fragmentation mid-session.
  Latency is predictable. It extends skelly's "bound every run" and td1's step that never allocates.
- Where it strains: the content size is known only after mods load, so the phases are init → load content →
  size pools → freeze. Loaded terrain scales with players × interest volume, a fixed slot pool derived
  from max players. Third-party Rust crates (quinn, rapier) allocate internally.
- **Sizing (settled):** each pool is estimate × (1 + N%), clamped to a set share of the system's total
  memory. Running out of a pool is a game-visible refusal, never a resize: the spawner refuses, or the
  interest volume shrinks.
- Enforcement: in tests, a global allocator in the Rust core that counts or panics after freeze, asserting
  zero allocations across N ticks. Arenas plus pools in the C client. Third-party allocators are named,
  measured exceptions behind a boundary.
- The reference machine's integrated GPU shares system RAM, so the client's pool sizes also come from
  turd1's budget.
