---
status: accepted
importance: structural
date: 2026-12-04
read_if:
  - you place, size or free memory the core uses, on either side of the C API
  - you add a capacity, a table or a pool to the core
  - you handle connect, disconnect, reconnect or a server change in the client
  - you load content or mods
refs:
  - capi/src/state.rs#footprint
  - capi/src/actors.rs#MorkContent
  - capi/src/ffi.rs#mork_core_content_release
  - server/tests/allocation.rs#a_content_seed_footprint_fill_and_release_each_leave_no_net_heap
  - core/src/net/conditioner.rs#ConditionedSocket
  - core/src/view_choice.rs#KeptView
---

# D-VJ4AJBXXRDPTBKNA The client lends the core three blocks, process, content and session, each sized exactly by its own footprint and frozen when filled

## Context
D-WAITJHUJJGGWCIPM had the client allocate one block at init, D-AHGQ7ATNXARUGNTS added a session block workers write into, D-PSG42SGCEEZ762OS froze pools sized as an estimate plus a margin after content loads, and loaded content was found to have no block; slices 3, 4 and 5 each defined a part (whole-picture review F1). Two facts were missing: sim content comes from the server (D-KLDRXVXUNT5YLWRL), so it can change with the server, and declared capacities make every size exact, so there is nothing to estimate.

## Decision
The core works in three blocks the client lends, each with its own footprint call and frozen when the call that fills it returns.

The process block lives from init to shutdown, is sized from host configuration and the mechanism's own bounds, and holds what the network, the workers and the API thread share, each worker's scratch included.

The content block lives for one content identity across any number of connections, is sized by the core measuring the validated packs (base and mods), and holds everything loaded content becomes: palette, rigs and clips, rules and tunables. A load may use transient heap only if all of it is freed before the load returns. Releasing a content block a session still uses is an error.

As built (slice cache, task 3): the block holds the held content record (`MorkContent`, read through `mork_core_content`): the palette and its colours, worldgen, every kind's habitus, the content identity and the client's references resolved against them (the block it places, its crowd's kind), placed first, then the kinds. `MorkConfig` carries no loaded content; the view settings' offers in it are the client's own configuration. The footprint and the load name the decline their failure is (an out `MorkDecline`, `MorkDecline_None` when it is no reason to decline the join at hand). A null asset folder holds everything but the kinds. The no-net-heap rule is held by a test of the whole load through the C API's Rust calls, seed, footprint, fill and release each measured alone (`a_content_seed_footprint_fill_and_release_each_leave_no_net_heap`). The block is filled from the content cache's entry of an identity (D-J6WNW7CWF5FMQ7CZ), never from a folder, and the held record keeps that entry's origin, the install or the server that sent it; a join is served only from content of the announced identity whose origin is the install or the announcing server (`mork_core_join`). A fetch's bytes are the join's transient scratch on the net thread, freed before Join, not part of any block. The release contract: `mork_core_content_release` is `MorkResult_BadState` while a session is open or ending, whose world reads the block; the net task reads nothing of it, so in any connection state with no session the block may go back. The block is the core's until the release succeeds or the shutdown returns.

The session block lives for one connection, is sized from the server's announcement (content identity and its per-client caps), the client's view distance within the announced cap, and the held content's counts, and holds the replica's tables, chunk slots, mesh output and live actor tables, with D-AHGQ7ATNXARUGNTS's worker slots unchanged.

The client keeps one block of its own beside these, for what drawing the actors needs: its size follows the loaded kinds and the slots of the actors' table, it is kept over a rejoin to the same load of content with the same slots, and otherwise given back, its freeze with it, before the next is made and frozen (equal content loaded anew is another load), and the session plan counts it before the join (`capi/src/plan.rs`).

Everything the core owns lives in one of the three; the Rust heap holds only named third-party exceptions (tokio, quinn), a load's transient heap and a profile capture's (D-N7PZZQLOWDUEVKMN). A size is exact from its inputs, and a capacity that depends on a measured cost is measured on the reference machine and then declared in content. The clamp survives as a check, not a sizing rule: the client holds its budget (D-CBCY4M2MH23FPM7A) over the sum of its blocks, its arenas and the UI script heap, and a session that does not fit joins at the largest view that fits and tells the player the view was shortened (owner, 2026-12-04); a block is never resized.

Releasing a session block is a request that never blocks, and never happens as a side effect of a call that can fail; the block is the client's again when the view shows the session released. A reconnect is a new session, which may reuse a large enough block; an announcement with the held content identity keeps the content block, a different one needs a new content block once the old one's sessions have ended.

## Why
Each block has its own lifetime and its own inputs, the machine, the server's content, the connection and the player's view distance, which arrive at different times; one block sized at init would need the estimate back or the whole budget reserved. Content outlives a connection, so a reconnect, the common case, keeps it, and a server change does not restart the process. The client owns the budget only if it can see every byte, and a footprint that is a layout is checked by construction where one counted beside heap use is a promise nobody checks. View distance is the one capacity a player can trade for memory, so it is a footprint input, decided before the join rather than discovered during play. Headroom in a pool that never grows is either waste or a hidden second limit. A blocking release stalls a frame, and a release inside a fallible call frees memory the core may still write.

## Consequences
The session's chunk slots grow with the cube of the view distance, so MAX_SLOTS and the mesh pages follow from the view-distance target rather than preceding it. The composer splits rigs and clips (content) from live actor tables (session), so a session's footprint is asked of the core that holds the loaded content, and a content block answers only sessions announcing its own content identity. Slice 5 builds the content block and the real announcement. The server loads content through the same core calls; its own memory is D-NQZOY45L24TQMRQ7's. The allocation test asserts no net heap growth across each fill and none in steady play. The link conditioner's slots lie outside these blocks by an accepted diagnostic exception, so the declared totals exclude them while conditioning is on (D-5GE36AMQMQJWMP4R).
