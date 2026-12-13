# shared-world: slices

Each slice is shippable alone. From slice 6c on, main is a game two players can play, and every later slice
deepens it. Every slice adds headless scenario tests against the server for what it proves, and measures itself
against the budgets once task 2 sets them. Brackets name the milestone criteria a slice proves (1 shared world
streamed, 2 block actions, 3 predicted movement and feel, 4 handshake, 5 composed zombie, 6 zombie perceives
and chases, 7 night and glowstick, 8 save identity, 9 character across reconnect, 10 scenario tests and frame
budget on the reference machine, 11 content holds the values).

**Frontier order** (owner, 2026-12-09, the tandem sheet): the remaining slices are taken as 10 night, 12 zombie,
11b persist, then 8 predict-walk and 9 predict-build, then 13 playable; wave and number below are names, not the
order. Each is built first as a tracer (AGENTS.md's Drive: narrow scope, full quality); its "Done when" is
unchanged and closes it. The glowstick needs 5a and 5b, not 5c.

## Wave A — foundations and the riskiest unknown

### 0. workers — spike: core workers writing into client-owned blocks
A spike, answered by D-AHGQ7ATNXARUGNTS. Chunk and mesh output lands in client-owned slots from the core's
workers, with per-slot state, variable-size output and cancellation on disconnect. It runs first because
streaming and meshing in slices 3 and 4 are built on its answer.
Done when: the pattern is recorded as a decision, with its costs on the reference machine.

### 1. foundation — the repo the game grows in
A Cargo workspace for the core and the server, the C client and the generated header,
laid out as the stack decisions say (D-EXHBTKQYWWCHTYMC, D-25NNWIRHCCKJBMSL). mise tasks (setup, build, run,
test, check, shot, bench), a pre-commit check with a time budget, CI on Linux with the Windows cross-build, the
pillars rewritten for C and Rust, the skelly-assets pin verified by tag, manifest and asset-pack digests. The
instruments every later slice needs from its first test: a link conditioner (latency, loss) in the core's
transport, server tick and bandwidth counters, and a client crash log.
Vertical: a server and a client that connect over QUIC and exit, and the first headless scenario test, which
drives a scripted client against a real server, also under loss.
Done when: CI is green on a clean clone; the scenario test runs in the suite; `mise run check` stays in budget.

### 2. budgets — decision task
The owner settles what frame the reference machine must hold; the budgets are recorded as a decision:
client frame (CPU, GPU), server tick, memory per process and session, bandwidth per player, startup and join.
Each names how it is measured, with slice 1's counters.
Done when: the decision is recorded and the founding spikes' numbers on the reference machine are placed against it.

### 3. composer — actors posed in the real core [5]
The composer moves from spike to core, held to the skelly-assets fixtures (D-BRIC4XEFD4VCJ7SO), with the
allocation reconcile and the skelly pin. Clients draw posed
humanoids. Starts once slice 1 lands; independent of the world.
Done when: conformance holds in CI; a client draws composed humanoids within budget on the reference machine.

## Wave B — the first playable

### 4. world — the server streams one world [1] (after 0 and 1)
Headless. The server generates from the terrain seed (D-FM5HROUS7T3JWQNK, D-BRJGP6EVDI7UABQI) and streams seed
plus edits to clients, with hash checks and refetch after a gap (D-X64KZJS6PXJEYSZI). Edits are stored as the
save holds them: an edited chunk whole, versioned (D-XKHGXTMKAA3T5NQO). Until
slice 5's announcement lands, the session block is sized from a stub announcement.
Done when: scripted clients agree on every chunk hash after edits, also under loss.

The owner split slices 5, 6 and 11 so each part is judged and budgeted on its own (2026-12-04).

### 5a. handshake — identity and version before play [4] (parallel with 4)
The server announces build id, protocol digest, worldgen version and both content identities (D-2SMYAVH65PNJUJ37)
on join; protocol or worldgen skew declines the join with a message (differing content is fetched in 5c, where a
missing installed asset pack declines during the content stage). Decline reasons
reach the player through the view. The announcement lands first, so the world drops its stub.
Done when: scenario tests cover match, each skew and decline with reasons.

### 5b. content — the pipeline and base content [11] (after 5a)
Closed with the content block (D-VJ4AJBXXRDPTBKNA) holding the actor kinds, its footprint, load and release; the rest
of the peer-shared content and identity by construction went to 5c (owner, 2026-12-08). Base content compiled through the declarative
pipeline (D-AMIDXHPWYNKEHYTE) holds the block palette (D-KXNRJ3JUHPPXMNEZ, D-4LRBHAGACUTIZZP6), worldgen's role
table and shape numbers (D-QM2KRIGLVLWDQP7E, D-4E4CXEBLW34HYYGO) and the actor kinds. The spawn kit and the
glowstick enter content in slice 10 and the zombie's perception values in slice 12, each with its reader (owner,
2026-12-07).
Done when: a new block added in content needs no code change; tuning a value keeps the structural identity.

### 5c. cache — content cache [4] (after 5b)
A client keeps a cache keyed by digest that it refetches or refuses on mismatch, each server's content apart
(D-J6WNW7CWF5FMQ7CZ); asset packs come with the install, a missing one declining the join (owner, 2026-12-09:
own-install). The content block's remainder comes here (owner, 2026-12-08): the other peer-shared
content moves into the block (B-H7WQF7SAJOMQ55JR), and shared content is identified and checked by construction
(B-GE4IO7DBECSNTNTK). The asset packs become a sorted set, hashed in sorted order (D-KXNRJ3JUHPPXMNEZ), and their
names, their archives' digests and the manifest's digest are hashed into the full digest, the structural identity
holding none of them: their contents are identified by the archives' digests.
Done when: scenario tests cover refetch and refusal; every peer-shared file lives in the content block and feeds the
identity through one load; reordering the asset packs changes no identity.

### 6a. terrain — streamed terrain drawn on the reference machine [1] (after 4)
Clients draw the streamed terrain (D-ZS43UVPNS5JBWJAV), lit and meshed per chunk on workers from its resident
neighbours (D-F63WDL4UOI764WSK), skylight from the seed's column tops, block light from content keyed by today's
block names until 5b takes them over. The world draws to a 720p target. Split from one slice when its reading
showed the light data, interest and full view each depend on work not yet done.
Done when: the wanted volume is drawn, no main-thread system passes 3 ms while chunks arrive, and the reference machine reports
terrain's GPU time from the viewpoints the scenario suite flies.

### 6a2. interest — the view follows the camera (after 6a and reshape)
Interest follows the camera with an un-want message and server unsubscription; the replica
recycles chunk and mesh slots by distance under a fixed high-water, its tables in the session block
(B-YPZKNWQ6F4WOIWVI holds the worker scratch still outside).
Done when: a view walking a straight line holds its footprint, with no allocation after freeze.

### 6a3. sky — the skylight summary has an authority (after reshape)
The server keeps versioned column heights and replicates summaries and deltas (D-DN5S2O3ILYK6OQWP); the replica
relights what they change.
Done when: a scenario test shows a roof built above the held volume darkening the client.

### 6b. walk — actors, input and server movement [1] (after 3 and 4)
Players are posed actors under the same rules as every actor (D-PEN2IMC2LDAPWBO2). Movement is a tick-stepped
core function of state, input and chunks, simulated by the server, not yet predicted, so slice 8 only adds
prediction. On the reshaped server (D-NQZOY45L24TQMRQ7).
Done when: scenario tests walk scripted players against voxel collision; two players see each other move.

### 6c. dig — break and place; the first playable [1, 2] (after 6a and 6b)
Break and place simulated by the server; every client sees every edit.
Done when: the owner and a second player walk and dig together on the LAN. This is the first playable.

## Wave C — deepen what is playable

### 7. fit — the whole view distance fits the reference machine (after 6a and 6a2)
The view reaches 128 m horizontally and 48 m vertically (D-CBCY4M2MH23FPM7A): coarse far meshes without cracks,
runs of a page drawn only when a face may point at the eye (D-ZNEPML7YU2PGJMU4), and slots and mesh pages derived
from the view. At full detail the view is about three times the spike's measured 6.4 ms, so this slice is where
terrain meets 7 ms.
Done when: the whole view distance holds the terrain budget on the reference machine from the viewpoints the scenario suite flies.

### ui. ui-host — the script UI host and its first screen (after 5a)
The Luau host (D-XWZZ4ZLC54CTEBWR) enters the real client with one screen: connect, decline and the trust
prompt, with the allowlist trimmed to what that screen uses. The base UI is a mod from here
on, so no C screen is written to be thrown away (owner, 2026-12-04).
Done when: the screen shows every decline reason 5a and 11a produce, and the adversarial checks hold in the client.

### 8. predict-walk [3] (after 6)
Own movement predicted on the client against voxel collision and reconciled to the server.
Done when: under 100 ms and 2 % loss the corrections are measured, and the owner judges the feel in play.

### 9. predict-build [2, 3] (after 8)
Break and place as predicted actions that the server acknowledges or denies (reach, occupancy, unloaded
chunk, and a break or placing out of the eye's sight, D-6YBFH3WEBI7SLHEA), with rollback.
Done when: scenario tests cover acknowledge, deny and roll back; two players building under impairment stay
in sync.

### 10. night — darkness, then the glowstick [7]
Darkness first, parallel with 7 to 9: server time drives day and night (D-ACRGUUGY43XFEXGW); night is black
without light and moonlit blue under open sky; the sim light model and the picture agree. Then the glowstick,
after 5a, 5b and 6 (owner, 2026-12-09: not 5c): the spawn kit from content holds it, the first held item and the first moving light. The
shadow-casting flashlight (D-ZS43UVPNS5JBWJAV) lands here, with the other held light.
Done when: night shots with and without the glowstick pass the never-darker check; the glowstick is content.

## Wave D — persistence and the hunt

### 11a. identity — the same player comes back [9] (after 6b)
A stable server key, a client keypair that identifies the player, servers trusted on first use
(D-PGXHPDFUMPM7NPDX), which is when the crypto provider is revisited (D-2ALCNHCOIESHETD5); the core's prompt
path and the pin store come here, and the base UI mod's screen gains its trust states (first use, changed key,
refused). The character's position survives a reconnect; its kit does once slice 10 gives it items.
Done when: scenario tests cover reconnect, a changed server key and a refused trust, the last driven through the
screen, with shots.

### 11b. persist — the world survives a restart [8] (after 5b, 10 and 11a)
The server saves and restores with save-format, worldgen and structural content identity (D-D6P6OYIFXHKOTV7Z,
D-2SMYAVH65PNJUJ37), validating and restoring before serving and refusing a mismatch with a message saying why. It
publishes one bounded checkpoint image—edited chunks, characters, live mobs and game time—periodically and on stop,
enforcing the confirmed-cut deadline so a crash loses at most the last minute (D-NBS3LU6YPYZ5Y76P).
Done when: scenario tests cover restore, each identity mismatch, a crash mid-flush and a restart.

### 12. zombie — one zombie hunts [6] (after 3, 6 and 10)
The server simulates one zombie that perceives players by sight and light, from content values, and chases
them by steering and collision only: enemies are dumb (D-T5XZ24HUDQ6WR2KP), and the per-chunk walkability
layer of D-ZCXI4AUT53R6AEKI belongs to horde, whose criterion is pathing through 3D space.
Done when: scenario tests show a lit player seen and chased and a dark one not; the owner sees it hunt in play.

### avatar — players drawn as the doll (after 6b and 5b)
Players are drawn as skelly-assets' player doll (D-L5Z3CAXLHO5IQNRE), animated from the server's movement and builds,
the same on every client, and each sees their own body in first person; its tasks are slice/avatar's
(U-LZQRHTQUBT7L3MAF). It closes on the interim jump and place motions (owner, 2026-12-08).
Done when: slice/avatar's criteria hold, eight animated players within budget on the reference machine among them. Primitives and a
standing crowd shot are not animation evidence.

### largest-view — a session that does not fit joins at the largest view distance that fits (after avatar)
The announcement carries the server's per-client caps, the session footprint is sized from the held content block and
an announced view distance, and a client whose memory cannot hold the server's view distance asks for the largest that
fits and tells the player, instead of being declined or running out of memory (B-QQYOWTSUQFIPT4P3; D-VJ4AJBXXRDPTBKNA,
D-CBCY4M2MH23FPM7A).
Done when: a scenario test joins a client with too small a budget at a smaller view distance, and the player is told.

## 13. playable — two players on the reference machine [10]
A two-player session on the LAN with the reference machine as one client. The frame budget is measured there against task 2's
decision, every gap is closed or backlogged, and the scenario suite is reviewed against every criterion.
Done when: the owner has played it with a second player, and the numbers are recorded.

## Not in this milestone
Single-player, a child-process server on loopback (D-B55FU43Y54ZJ5EEM, B-5PIZLSVGDH6XIX45), built in
survival-loop: the purpose is two players, and nothing here blocks it later. Weather: night is judged under open sky.
