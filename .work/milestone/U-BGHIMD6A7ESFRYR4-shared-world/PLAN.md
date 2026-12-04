# shared-world: slices

Each slice is shippable alone and leaves main playable at its depth. Every slice adds headless scenario tests
against the server for what it proves, and measures itself against the budgets once slice 2 sets them. The
numbers in brackets are the milestone criteria a slice proves (1 = shared world streamed, 2 = block actions,
3 = predicted movement and feel, 4 = content handshake, 5 = composed zombie, 6 = zombie perceives and chases,
7 = night and glowstick, 8 = save identity, 9 = character across reconnect, 10 = scenario tests and frame
budget on rob1).

## 1. foundation — the repo the game grows in
From B-2J4566HC3KNGT5M5. A Cargo workspace for the core and the server, the C client, and the generated header,
laid out as the stack decision says (D-EXHBTKQYWWCHTYMC, D-25NNWIRHCCKJBMSL). mise tasks (setup, build, run,
test, check, shot, bench), a pre-commit check with a time budget, CI on Linux with the Windows cross-build, the
pillars rewritten for C and Rust, and the skelly-assets pin verified by tag, manifest and pack digests.
Vertical: a server and a client that connect over QUIC and exit, and the first headless scenario test, which
drives a scripted client against a real server.
Done when: CI is green on a clean clone; the scenario test runs in the suite; `mise run check` stays in budget.

## 2. budgets — the yardstick (parallel with 1)
From B-7527E3UPP5BZY33U. The owner settles what frame rob1 must hold; we record the budgets as a decision:
client frame (CPU, GPU), server tick, memory per process and session, bandwidth per player, startup and join
time. Each budget names how it is measured, so later slices check it the same way.
Done when: the decision is recorded and the founding spikes' rob1 numbers are placed against it, showing which
known gaps (terrain cost, remesh on the main thread) must close inside this milestone.

## 3. one-world — two clients see one streamed world [1]
The server generates from the terrain seed (D-FM5HROUS7T3JWQNK) and streams seed plus edits to two clients on a
LAN, with hash checks; clients render 16³ chunks with the skylight summary (D-BRJGP6EVDI7UABQI,
D-DN5S2O3ILYK6OQWP, D-ZS43UVPNS5JBWJAV) and fly a free camera. Edits come from a server command for now. Proves
the memory phases for real (session block sized from the server's announcement) and settles the two open
boundary questions it cannot go without: core workers writing into client-owned blocks (B-PLICD25XCQC7W5OI)
and the block for loaded content (B-ROC5CRF2MRSSRUMF). Terrain cost on rob1 is checked against budget here;
if it does not fit, unloading and culling (B-32BZUWP7VQ3M5PNZ) and worker remeshing (B-H3LI5JQDJXQXSKY3) come
in now.
Done when: two clients on two machines agree on every chunk hash after server edits; frame within budget on
rob1, or the gap is sized and owned by a named slice.

## 4. handshake — content identity before play [4] (parallel with 3)
Base content compiled through the declarative pipeline into an identity; the server announces identity and
pack list on join; the client keeps a cache keyed by digest and refetches or refuses on mismatch.
Done when: scenario tests cover match, refetch and refusal, and a refusal says why.

## 5. walk — a player moves, predicted [3]
A player actor under the same rules as every actor (D-PEN2IMC2LDAPWBO2): movement in the core, predicted on the
client against voxel collision, reconciled to the server's state. A network impairment harness (latency, loss)
for tests and measurement.
Done when: two players see each other walk; under 100 ms and 2 % loss the corrections are measured and judged
by the owner in play.

## 6. build — break and place [2, 3]
Break and place as predicted actions that the server acknowledges or refuses (reach, occupancy, unloaded
chunk); every client sees the result through the same streamed edits as slice 3.
Done when: scenario tests cover acknowledge, refuse and roll back; two players building together stay in sync
under impairment.

## 7. night — darkness and the glowstick [7] (parallel with 5 and 6)
Server time drives day and night (D-ACRGUUGY43XFEXGW); the sim light model and the picture agree; night is
black without light and moonlit blue under good weather. The spawn kit comes from content and holds a
glowstick, the first held item and the first moving light.
Done when: shots at night with and without the glowstick pass the never-darker check; the glowstick is a
content entry, not code.

## 8. persist — the world and the character survive [8, 9] (after 5)
The server saves and restores with save-format, worldgen and content identity (D-D6P6OYIFXHKOTV7Z) and refuses
a mismatch with a message saying why. A client keypair identifies the player, servers trusted on first use
(D-PGXHPDFUMPM7NPDX); the character's position and kit survive a reconnect and a server restart.
Done when: scenario tests cover restore, each identity mismatch, and reconnect.

## 9. zombie — one zombie hunts [5, 6] (after 5 and 7)
The composer moves from spike to core, held to the skelly-assets fixtures (D-BRIC4XEFD4VCJ7SO, with the
allocation reconcile B-E4CTA5RAP3AJ5DP3 and the skelly pin B-3TZH7QINFNQMNZCG); the server simulates one zombie
that perceives players by sight and light and chases them with steering over the per-chunk walkability layer
(D-ZCXI4AUT53R6AEKI); clients draw it.
Done when: conformance holds; scenario tests show a lit player seen and chased, a dark one not; the owner sees
it hunt in play.

## 10. playable — two players on rob1 [10]
A two-player session on the LAN with rob1 as one client. The frame budget is measured on rob1 against slice
2's decision, and every gap is closed or backlogged; the scenario suite is reviewed against every criterion.
Done when: the owner has played it with a second player, and the numbers are recorded.

## Order
Wave A: 1 and 2. Wave B: 3 and 4. Wave C: 5, then 6; 7 alongside. Wave D: 8 and 9. Then 10.
The riskiest parts come early on purpose: the worker boundary and terrain cost in 3, prediction in 5.
