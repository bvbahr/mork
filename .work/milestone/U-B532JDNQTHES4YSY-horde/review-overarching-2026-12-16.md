# Overarching review 58 — `f85d70e5..969c9675`

**0 Must · 5 Should · 3 Nit**

All six cornerstone decisions were read in full. The told implementation preserves the principal allocation and determinism contracts: the sender's working storage is sized at startup, the client tables belong to the session block, and ranking, scheduling and slot reuse have deterministic ordering. The allocation test exercises multipart sends. I found no new cornerstone violation in the reviewed paths.

## Findings

### 1. Should — Item 4 — The drive has outrun its review cadence and merge ledger

**Files:** `AGENTS.md` (Drive, cadence); `.work/project/U-BG2G5L2AFA3Y5FQD-mork/STATE.md:567–586`; `review58-log.txt`.

**Wrong side:** The drive and its records. Review 57's report was followed by considerably more than three counted code merges before this review. The log records, among others, S7b, playtest, play-crowd-zero, noclip, S8 and the subsequent horde increments without the required running count or main CI run IDs. The build-speed entry explicitly acknowledges the missing count. This is the same evidence boundary review 57 had already found incomplete.

**Fix:** Reconstruct the counted merges since `f85d70e5`, recording each main CI run and count, explicitly marking evidence that cannot be recovered. Check the corresponding size lines, including build-speed's recorded shelf failure. Start the next count at this review's tip and hold the next review at three counted merges.

### 2. Should — Item 1 — The server's actor identity contract still describes the wire identity

**Files:** `.work/decisions/D-SRAKWAAKX66M42PW-*.md:23–26`, `D-4OTYUR435IV4DNRU-*.md:21`, `D-REOPG6HUGDUPRJMU-*.md:22`, `D-WVI7RZ4E2DOVIKAN-*.md:27–33`; `server/src/actors.rs:65–112`, `server/src/sim.rs:737–760,863–889`, `server/src/mobs.rs:349–418`, `server/src/desk.rs:76–78`.

**Wrong side:** The decisions. They still describe desk removal, target-light caching and perception verdict identity in terms of the wrapping incarnation. The server now uses the full `ActorHandle { id, generation }` for those operations. The five-bit incarnation is a projection for the wire, not the server's stale-handle guard. The old account of a client confusing a recycled slot also omits the expiry hold and retirement now enforced by told.

**Fix:** Amend the three server decisions to name the full generation and reference `ActorHandle`. Amend the wire decision's reuse explanation to distinguish the five-bit projection from server identity and describe the hold and client retirement under D-PLHL4VJV6T22U665. Remove the obsolete prospective references to B-DB445PHF25GQVI2G, which told absorbed.

### 3. Should — Item 2 — Two incompatible actor-datagram rules remain current

**Files:** `.work/learnings/L-LV4XWVD3MPHJB3NI-*.md`; `.work/decisions/D-NTKW5HHXYHUXCDWG-*.md:22–32`, `D-PLHL4VJV6T22U665-*.md:37–38`; `.work/slice/U-O6ZRFZEWIYDI3LLB-told/STATE.md:97`; `core/src/protocol.rs:162–209,2438–2448`.

**Wrong side:** The old learning and replay decision. The learning still says another actor byte necessarily breaks the build at the former single-datagram floor. The replay decision still requires a separate decision on that basis. Multipart replication has landed; part zero has its own capacity and the later parts theirs. The header carrying the pilot's held intent and placement generation is specifically part zero's. The told Harvest already identifies the amendment but leaves it unchecked after its stated trigger.

**Fix:** Replace the learning's obsolete floor rule with the multipart capacity and budget constraint, preserving the historical observation as history. Amend D-NTKW5HHXYHUXCDWG to name part zero and refer future field changes to D-PLHL4VJV6T22U665 and the current protocol bounds. Complete the corresponding Harvest entry.

### 4. Should — Item 1 — The carried-light decision does not state the new capacity exception

**Files:** `.work/decisions/D-KVS3DS6QHWFJRKUP-*.md:18–24`, `D-SQ2DTK2XMIEMFHXM-*.md:14–20`, `D-PLHL4VJV6T22U665-*.md`; `.work/slice/U-O6ZRFZEWIYDI3LLB-told/PLAN.md:46–49`; `core/src/replica/lights.rs:1–7,384–409`; `capi/src/state.rs:2162–2184`; `capi/src/lights.rs:14,39–40`.

**Wrong side:** The durable records. The carried-light decision says to budget slots for the actors the server reports, and the unlit decision describes a slot per lit actor. The implemented and explicitly planned rule is narrower: the nearest eligible actors hold the bounded slots, independently of drawing; farther actors take the slotless fallback. A nearer non-carrier can occupy a slot ahead of a farther carrier. The source cites the told-wire decision for this fallback, but that decision does not specify it.

**Fix:** Record the planned nearest-to-eye selection, own-actor precedence, deterministic tie-break and slotless fallback in D-KVS3DS6QHWFJRKUP. Qualify D-SQ2DTK2XMIEMFHXM's context accordingly. Point the implementation at the decision that actually states the rule. Keep the distinction between an ineligible actor and an eligible actor outside the slot bound.

### 5. Should — Item 3 — The actor statistics call a tick a datagram

**Files:** `server/src/stats.rs:170–175,488–501,804–829`; `server/src/sim.rs:1519–1540`; `server/tests/support/world.rs:840–875`; `server/tests/allocation.rs:604–609`.

**Wrong side:** The counter names and accompanying prose. `actors_datagrams` advances once per client told a tick, whereas `actors_parts` advances by the number of datagrams made for that tick. The allocation test consequently describes multiple parts of a datagram, and the world report divides parts by “datagrams” to produce datagrams. The arithmetic is appropriate for client-tick averages; its names describe a different unit.

**Fix:** Rename `actors_datagrams` and its underlying accumulator to `actors_client_ticks` or an equally explicit client-tick name. Carry that name through the two consumers, assertions and comments. Keep `actors_parts` as the datagram count and preserve the existing averages and externally reported measurement keys.

### 6. Nit — Item 4 — The horde and told documents present the baseline as current code

**Files:** `.work/milestone/U-B532JDNQTHES4YSY-horde/DESIGN.md:7–32`, `STATE.md:59`; `.work/slice/U-O6ZRFZEWIYDI3LLB-told/STATE.md:21,44,57,68`; `server/src/actors.rs:65–112,403–493`; `capi/src/{told,remotes}.rs`; `core/src/replica/lights.rs`.

**Wrong side:** The open documents. “What exists”, “Already true” and “Today” still describe `Interest::select`, one whole snapshot, `FrameActors`, frame-driven light withdrawal and a heap `Vec` of remotes. These are useful descriptions of the starting point but no longer describe the checkout. The milestone also describes the server table as keyed by the five-bit incarnation.

**Fix:** Mark the original inventory explicitly as the pre-told baseline, and replace current-state statements with references to `Interest::rank`, `Sender::plan`, `Told`, the session-block `Remotes` and `Replica::light_told`. Preserve dated baseline evidence.

### 7. Nit — Item 2 — Worker-scratch backlog still claims the remote table is outstanding

**Files:** `.work/backlog/B-YPZKNWQ6F4WOIWVI-*.md:5–14`; `capi/src/remotes.rs:159–189`; `core/src/workers.rs:309–337`.

**Wrong side:** The backlog title and rationale. The final note assigns the remote half to told, but the title and rationale still say the table is outside the block. The remote table now comes from the session arena. Worker scratch remains outstanding.

**Fix:** Narrow the title and rationale to worker scratch, retaining a historical note that told 4c completed the remote-table half. Keep the worker allocation work open.

### 8. Nit — Item 4 — Devtools still asks for an answered rejoin ruling

**Files:** `.work/slice/U-EX6NCONVBB2LK22F-devtools/STATE.md:58`; `.work/decisions/D-O6BDOCIVQ4Z5N5CU-*.md:24`; `server/src/actors.rs:343–364`; `server/src/sim.rs:1052`.

**Wrong side:** The devtools Next list. It still presents B-W362CNPYXLJNOCTV as an owner call. The owner ruled on rejoining inside blocks, and `rejoin_state` implements the ruling. This is distinct from judging the feel of leaving noclip during play.

**Fix:** Remove the rejoin question from Next and reference the implemented decision. Retain the pending in-session noclip play judgement and criterion 2's shots.

## Decisions raised to structural

The following are report-level raises under D-DIFJIZBEBYFBX2NZ; the review was read-only, so their front matter remains to be updated.

- **D-O6BDOCIVQ4Z5N5CU** — character persistence, devtools grants, noclip and rejoin placement now depend on the same entry-state contract. Add refs to `server/src/actors.rs#rejoin_state` and `server/src/sim.rs#admit`.
- **D-4OTYUR435IV4DNRU** — the target-light cache now underpins zombie perception, the shared hunt's counted invariant and horde's flood/reuse measurements.
- **D-REOPG6HUGDUPRJMU** — the completed-tick perception verdict is a shared contract of the server desk, night scenarios, allocation scenarios and horde's capacity accounting.
- **D-2W3D3VATSZJSG4YY** — the held target now governs the server's chase state, remote stance and told's hunting priority. Add `server/src/sim.rs#tell` and `capi/src/remotes.rs` to its refs.

No cornerstone move or lowering proposed.

## Suite times and `servers.txt`

The supplied run has **1,467 tests, +1**, taking **325.4 test-seconds against 334.7**, down 9.3. All three pinned tests are within target. `world::viewer` is above 1.2× its historical median (13.8 s against 10.4 s), principally in join, but below its 19.8 s target. The added remote-teleport module test takes 0.1 s and starts no server. These are Rust test times, not a counted judgement of the whole suite's 151 s budget.

Both ledger changes are justified extensions of existing scenarios:

- **`scenarios::cache::a_fetching_client_holds_a_connection_but_no_seat_and_a_stranger_at_a_full_server_fetches_nothing` — holds.** The different-content server, staged fetch and two occupied seats are necessary to distinguish a fetch overtaken by seating from a stranger declined before announcement. The ordinary shared world cannot supply that setup.
- **`scenarios::handshake::a_full_server_takes_back_a_player_whose_link_died_declines_a_stranger_at_its_hello_and_gives_a_freed_seat_again` — holds.** Two seats, one join in flight and the deliberately extended idle timeout isolate takeover from timeout and distinguish connection capacity from seat capacity. The shared world does not provide those conditions.

No new independent server scenario was added by either change. No item 5 finding.