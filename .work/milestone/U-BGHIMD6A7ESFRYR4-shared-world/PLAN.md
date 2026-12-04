# shared-world: slices

Each slice is shippable alone. From slice 4 on, main is a game two players can play, and every later slice
deepens it. Every slice adds headless scenario tests against the server for what it proves, and measures itself
against the budgets once task 2 sets them. Brackets name the milestone criteria a slice proves (1 shared world
streamed, 2 block actions, 3 predicted movement and feel, 4 handshake, 5 composed zombie, 6 zombie perceives
and chases, 7 night and glowstick, 8 save identity, 9 character across reconnect, 10 scenario tests and frame
budget on rob1, 11 content holds the values).

## Wave A — foundations and the riskiest unknown

### 0. workers — spike: core workers writing into client-owned blocks
B-PLICD25XCQC7W5OI, as a spike under `spike/`. Chunk and mesh output lands in client-owned slots from the core's
workers, with per-slot state, variable-size output and cancellation on disconnect. It runs first because
streaming and meshing in slices 3 and 4 are built on its answer.
Done when: the pattern is recorded as a decision, with its costs on rob1.

### 1. foundation — the repo the game grows in
From B-2J4566HC3KNGT5M5. A Cargo workspace for the core and the server, the C client and the generated header,
laid out as the stack decisions say (D-EXHBTKQYWWCHTYMC, D-25NNWIRHCCKJBMSL). mise tasks (setup, build, run,
test, check, shot, bench), a pre-commit check with a time budget, CI on Linux with the Windows cross-build, the
pillars rewritten for C and Rust, the skelly-assets pin verified by tag, manifest and pack digests. The
instruments every later slice needs from its first test: a link conditioner (latency, loss) in the core's
transport, server tick and bandwidth counters, and a client crash log.
Vertical: a server and a client that connect over QUIC and exit, and the first headless scenario test, which
drives a scripted client against a real server, also under loss.
Done when: CI is green on a clean clone; the scenario test runs in the suite; `mise run check` stays in budget.

### 2. budgets — decision task
From B-7527E3UPP5BZY33U. The owner settles what frame rob1 must hold; the budgets are recorded as a decision:
client frame (CPU, GPU), server tick, memory per process and session, bandwidth per player, startup and join.
Each names how it is measured, with slice 1's counters.
Done when: the decision is recorded and the founding spikes' rob1 numbers are placed against it.

### 3. composer — actors posed in the real core [5]
The composer moves from spike to core, held to the skelly-assets fixtures (D-BRIC4XEFD4VCJ7SO), with the
allocation reconcile (B-E4CTA5RAP3AJ5DP3) and the skelly pin (B-3TZH7QINFNQMNZCG). Clients draw posed
humanoids. Starts once slice 1 lands; independent of the world.
Done when: conformance holds in CI; a client draws composed humanoids within budget on rob1.

## Wave B — the first playable

### 4. world — the server streams one world [1] (after 0 and 1)
Headless. The server generates from the terrain seed (D-FM5HROUS7T3JWQNK, D-BRJGP6EVDI7UABQI) and streams seed
plus edits to clients, with hash checks and refetch after a gap (D-X64KZJS6PXJEYSZI). Edits are stored as the
save will hold them: an edited chunk whole, versioned (D-XKHGXTMKAA3T5NQO), so slice 11 only serialises. Until
slice 5's announcement lands, the session block is sized from a stub announcement.
Done when: scripted clients agree on every chunk hash after edits, also under loss.

### 5. handshake — content identity and version before play [4, 11] (parallel with 4)
The server announces build id, protocol version, content identity and pack list on join; a client refuses
version skew with a message, and keeps a cache keyed by digest that it refetches or refuses on mismatch.
Builds the content block and its footprint (D-VJ4AJBXXRDPTBKNA). Base content compiled through the declarative
pipeline holds every value the milestone needs: block palette, spawn kit, glowstick, the zombie's kind and its
perception values. The announcement message lands first, so slice 4 can drop its stub.
Done when: scenario tests cover match, skew, refetch and refusal with reasons; a new block added in content
needs no code change.

### 6. play — two players walk and dig together [1, 2] (after 3 and 4)
Clients render the streamed terrain with the skylight summary (D-DN5S2O3ILYK6OQWP, D-ZS43UVPNS5JBWJAV). Players
are posed actors under the same rules as every actor (D-PEN2IMC2LDAPWBO2); movement against voxel collision and
break and place are simulated by the server, not yet predicted; every client sees every edit.
Done when: the owner and a second player walk and dig together on the LAN. This is the first playable.

## Wave C — deepen what is playable

### 7. fit — terrain fits rob1 (after 6)
Unloading and culling (B-32BZUWP7VQ3M5PNZ) and remeshing on workers (B-H3LI5JQDJXQXSKY3), against task 2's
frame budget. rob1's camera pass is 6.4 ms today, so this is expected, not conditional.
Done when: terrain holds its share of the frame budget on rob1 in the views the scenario suite flies.

### 8. predict-walk [3] (after 6)
Own movement predicted on the client against voxel collision and reconciled to the server.
Done when: under 100 ms and 2 % loss the corrections are measured, and the owner judges the feel in play.

### 9. predict-build [2, 3] (after 8)
Break and place as predicted actions that the server acknowledges or refuses (reach, occupancy, unloaded
chunk), with rollback.
Done when: scenario tests cover acknowledge, refuse and roll back; two players building under impairment stay
in sync.

### 10. night — darkness, then the glowstick [7]
Darkness first, parallel with 7 to 9: server time drives day and night (D-ACRGUUGY43XFEXGW); night is black
without light and moonlit blue under open sky; the sim light model and the picture agree. Then the glowstick,
after 5 and 6: the spawn kit from content holds it, the first held item and the first moving light.
Done when: night shots with and without the glowstick pass the never-darker check; the glowstick is content.

## Wave D — persistence and the hunt

### 11. persist [8, 9] (after 4, 5 and 10)
The server saves and restores with save-format, worldgen and content identity (D-D6P6OYIFXHKOTV7Z) and refuses a
mismatch with a message saying why. A client keypair identifies the player, servers trusted on first use
(D-PGXHPDFUMPM7NPDX), which is when the crypto provider is revisited (D-2ALCNHCOIESHETD5); the character's
position and kit survive a reconnect and a server restart.
Done when: scenario tests cover restore, each identity mismatch, and reconnect.

### 12. zombie — one zombie hunts [6] (after 3, 6 and 10)
The server simulates one zombie that perceives players by sight and light, from content values, and chases
them by steering and collision only: enemies are dumb (D-T5XZ24HUDQ6WR2KP), and the per-chunk walkability
layer of D-ZCXI4AUT53R6AEKI belongs to horde, whose criterion is pathing through 3D space.
Done when: scenario tests show a lit player seen and chased and a dark one not; the owner sees it hunt in play.

## 13. playable — two players on rob1 [10]
A two-player session on the LAN with rob1 as one client. The frame budget is measured on rob1 against task 2's
decision, every gap is closed or backlogged, and the scenario suite is reviewed against every criterion.
Done when: the owner has played it with a second player, and the numbers are recorded.

## Not in this milestone
Single-player as an in-process server (D-GB2UEMPM6DXPL7LQ, B-5PIZLSVGDH6XIX45): the purpose is two players, and
nothing here blocks it later. Weather: night is judged under open sky.
