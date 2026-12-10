---
status: accepted
importance: structural
date: 2026-12-04
read_if:
  - you add work to the server's tick, a server thread or a queue between server threads
  - you add a client message the sim acts on, or server output a client receives
  - you add a capacity, a table or a pool to the server
refs:
  - core/src/ring.rs#Ring
  - core/src/workers.rs#Pool
  - core/src/content/server.rs#ServerContent
  - server/src/pacer.rs#Pacer
  - server/src/block.rs#Shared
---

# D-NQZOY45L24TQMRQ7 The server's sim runs on its own thread at a fixed tick, fed and drained through fixed per-client queues, in one server block sized at start and frozen

## Context
The world slice's server ran its tick as a tokio task on the network runtime, sent every datagram under the lock that joins, subscriptions and stats reads also took, so all of them waited on the slowest send, allocated per client per tick, generated through spawn_blocking and kept peers and subscriptions in growing maps. Static allocation, workers and tick-ordered input were decided for the client only (D-PSG42SGCEEZ762OS, D-VJ4AJBXXRDPTBKNA, D-AHGQ7ATNXARUGNTS), and slice 6 puts movement, collision and edits into this loop (review F2). The tick has 8 ms at 30 Hz (D-CBCY4M2MH23FPM7A), the sim is deterministic within a build (D-276Z5EFVMZJ73CIW), and game time follows wall time exactly (D-ACRGUUGY43XFEXGW).

## Decision
The sim is one OS thread of mork's own, stepping at the content's tick rate against a monotonic deadline, and the only owner of authoritative state: the edited-chunk store, the chunks resident for simulation, actors, and client slots with their subscriptions and want queues. The network runtime accepts and handshakes connections, decodes client messages into fixed records for the sim, drains each client's outbox to quinn and paces chunk answers. A fixed generation pool on D-AHGQ7ATNXARUGNTS's pattern generates, hashes and encodes chunks into fixed answer slots and the chunk buffers they borrow (D-6DMUI2ZACVTNRVOB), and encodes edited chunks from a copy the sim makes. Nothing off the sim thread touches sim state.

Every queue is fixed at start. Inputs travel on a stream of their own, so wants held back on the control stream never delay them. A client's input ring, when full, stops the reading of its input stream so QUIC pushes back on that client alone. A client's outbox, when full, drops that client's datagram output for the tick, counted, since digests repair a lost hint (D-X64KZJS6PXJEYSZI); an input needing a reliable reply is taken only when the reply has room. Each client has a fixed number of answer slots, freed when the answer is on the wire, so generation never runs ahead of a client's link.

Everything that changes sim state is an input applied at a tick boundary: wants, intents, movement, edits, joins and leaves. The sim drains every ring at the start of a tick and applies inputs by client slot, starting at a slot that rotates with the tick, then by each client's sequence; arrival order across clients never reaches the sim. An input names the tick it was made for; overdue ones fold into the newest as D-WOOMKLKSYA4SIZUH decides, and one beyond the content's lead window is refused. A join takes a free slot at a boundary or is declined with a reason.

The sim writes each client's output into its outbox and wakes the client's task without waiting; it never touches a connection, and stats are counters published atomically. The tick number is the wall-clock period since start; an overrun period is not simulated but counted as a budget failure.

The server's memory is one block sized at start from the server content's declared capacities (player capacity, per-client subscription cap, ring and outbox depths, answers in flight, edited-chunk capacity, sim radius, actor capacity) and frozen when start returns, its total stated. It holds the server's shared content as one payload, read at start through the one load (D-FTP7PMJWZJPWGMXM), which every `ContentWant` is answered with by sharing, never copying. A full table rejects; it never grows. Tokio's and quinn's heap is the only allocation outside it, a named exception bounded from content rather than frozen. The counting-allocator tests assert, across steady ticks with clients moving, wanting and editing within their caps: no allocation on the sim or generation threads, none across a join and leave that reuse a slot, the fetch stage's free on the thread that does it, and a block whose footprint equals its declared capacities. The network runtime's live bytes are a figure, not an assertion, because no event orders quinn's frees: a join's endpoint alone holds a receive buffer of 3,014,656 bytes with GRO, 47,104 without. They are asserted until slice/test-shape's step 4b, printed from then, a `world` figure from its step 5, and compared run to run from its step 6 (D-XZPKTZAKR3B25SHE).

## Why
The sim needs a cadence it owns: a multi-millisecond step on a tokio worker delays I/O and takes its timing from a scheduler determinism cannot rest on. Owned queues instead of a shared lock make a slow client cost only itself. Ordering at boundaries by slot and sequence makes the sim a function of its inputs, which determinism and prediction need, and rotating the first slot keeps the order from always favouring one player. Each full policy follows from what the queue carries: superseded state can be dropped, reliable traffic is held back only as far as its own client, and answer slots tie generation to the wire. Keeping subscriptions in the sim orders each admission with that tick's edits, so a client is never told of a version older than its subscription. Keeping quinn off the sim and generation threads makes their allocation check exact by thread.

## Consequences
The world server is reshaped before slice 6b, and its content gains the capacities above, sized for 8 players at a 128 m view distance (D-CBCY4M2MH23FPM7A). The edited-chunk capacity is the world's edit limit until persistence pages chunks to disk. Single-player's thread count and memory come from here. The ticker-lock problem is resolved by it.
