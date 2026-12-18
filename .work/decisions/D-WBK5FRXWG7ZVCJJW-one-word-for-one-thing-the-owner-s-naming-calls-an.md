---
status: accepted
importance: structural
date: 2026-12-08
read_if:
  - you are naming a type, a function, a content key or a C API result
  - you are writing a player-facing text, a log line, a test name or a comment that says why something did not happen
  - you are choosing between refuse, reject, decline, deny, fail and error
  - you are writing about the base content set, a content pack or an asset pack, the sim's reach, a look, the view distance or its near part, held chunks or a stalled step, a doll's content or an extent
refs:
  - core/src/protocol.rs#Decline
  - core/src/protocol.rs#Refusal
  - core/src/content/declines.rs#DeclineContent
  - capi/src/state.rs#MorkDecline
  - capi/src/state.rs#MorkResult
  - capi/src/state.rs#CallError
  - core/src/content/start_failures.rs#ConfigError
  - client/src/launch.c
  - capi/src/state.rs#player_dir
  - client/src/launch.h#player_dir
  - capi/src/state.rs#MorkView
  - capi/src/settings.rs#MorkViewpoint
  - core/src/replica.rs#MorkViewDistance
  - capi/src/state.rs#MorkFootprint
  - core/src/replica.rs
  - capi/src/state.rs#MorkTrustVerdict
  - core/src/build.rs#Denied
  - content/sets/base.content.ts
  - content/packs
  - core/src/content/assets.rs#AssetsContent
  - core/src/content/server.rs#sim_reach_chunks
  - core/src/content/view.rs#ViewContent
  - core/src/build.rs#Look
  - capi/src/state.rs#MorkAim
  - capi/src/settings.rs#MorkUiLook
  - core/src/actors/rig.rs#Look
  - core/src/content/client.rs#MorkPumpLimits
  - core/src/content/server.rs#ServerWorldContent
  - core/src/content/dolls.rs#DollsContent
  - core/src/actors/rigs.rs#Figure
  - core/src/actors/compose.rs#FigureInput
  - core/src/actors/table.rs#FigureState
  - core/src/content/reach.rs#ExtentContent
  - core/src/actors/rig.rs#Extent
  - core/src/actors/raw.rs#Extent
  - core/src/content/habitus.rs#MorkHabitus
  - server/src/pilot.rs#Pilot::stall
  - server/src/stats.rs#ServerStats
  - core/src/content/shared.rs#SharedContent::payload
  - core/src/content/cache.rs#ContentCache
---

# D-WBK5FRXWG7ZVCJJW One word for one thing: the owner's naming calls and the verb for a no

## Context
The first two overarching reviews of 2026-12-08 found one thing under several words and one word over several things: the join's "refusal" beside the want's, a failed C API call and a full table, all "refused"; "identity" for the player's key and for content's and a build's; "view" for a snapshot, a camera stop, a box of chunks and a content file; "window" for the client's window and the replica's box; the memory block under three names. The owner called each on 2026-12-08 (drive-calls/2026-12-08-overarching.ask.json), the lead set the rule for the verbs, and task/naming-calls (U-VRQ5WAI6APVLYGPS) applied them to code, comments, content, scripts and PILLARS. The second and third reviews found more: the base content set under three names ("base", "shipped", "the product"), "pack" for a content pack and an asset pack, "look" over five things, and three words for the chunks the sim keeps around a player, one of which ("hold") already named a stalled step. The owner called those too (drive-calls/2026-12-08-overarching-2 and -3). The fourth review found "figure" for the actor's mob-or-doll and for the content that holds only dolls, and asked whether "extent" could keep the rig's sense beside content's; the owner called both on the overarching-4 sheet. The backlog curation of 2026-12-09 found "held" in both its senses in one file, and "view" still naming a part of the view distance ("the near view", "the far view"); the owner called both (drive-calls/2026-12-09-backlog-curation).

## Decision
A thing has one word, and a word names one thing, in code, comments, docs, content and records alike. The owner's calls (2026-12-08):
- A join the server or the client turns down is declined (`protocol::Decline`, `MorkDecline`, `DeclineContent`, the UI's "declined" stage).
- A C API call that does not succeed returns an error: a `MorkResult` other than `Ok` to the C caller, carried inside the capi crate as a `CallError` with the core's words for it. `StartFailure::ConfigError` is a start whose config the core gave an error for when sizing the process block (`mork_core_footprint`); an error from init is classified apart by the client (`client/src/launch.c#key_failure`, over the typed start failures of `core/src/content/start_failures.rs`).
- The player's key and known servers are kept in the player's folder (`MorkConfig::player_dir`, the client's `--player`); what a player is known by is the player's key. "Identity" stays for content's and a build's identity.
- "View" stays for the C API's borrowed snapshot (`MorkView`) and the UI's view model. A named camera stop is a viewpoint (`MorkViewpoint`). The box of chunks a client sees is the view distance (`MorkViewDistance`); where a sentence treats it as a box, it says "within the view distance". The part of it meshed voxel by voxel is the near part of the view distance (`near_chunks`, `near_meshed`), against the whole view distance; never "near view" or "far view" (owner, 2026-12-09).
- The chunks the sim keeps around each player are the sim's reach (`ServerWorldContent::sim_reach_chunks`). A step that waits for its chunks is stalled, and so is its player (`Pilot::stall`, `steps_stalled`); a build whose tick comes during the stall does not wait: it is dropped and counted as stalled (`builds_stalled`); "held" is the chunks (owner, 2026-12-09). The other things "held" once named take plain words of their own (the lead, task/stalled-names): a seat is taken (`seats_taken`), a want or input that finds its ring full is pushed back, a want with no answer slot yet is deferred, and a peer whose flow-control window stopped blocks the server.
- The content set mork ships is the base set, as its file is named (`content/sets/base.content.ts`): "base" everywhere, never "shipped" or "the product". "The product" names only a real game, as skelly uses it (Deadvox: what is not published on GitHub).
- "Pack" is always qualified: a content pack (`content/packs`, `mork.*`) or an asset pack (`AssetsContent`, `skelly.*`), in code, comments and player text; a join declined for content says which of the two differs.
- `view.json` keeps its name and its types. "Look" keeps its other meanings: a build's aim (`build::Look`, `MorkAim::look`), the UI's look (`MorkUiLook`) and the rig's look (`rig::Look`). The pump's per-pump unit of work, which was a look, is a check.
- The block the core is initialised in is the process block, beside the session and content blocks (`MorkFootprint`); the voxel keeps "block". A cube of chunks the terrain's live pages are grouped in for culling is a sector, never a block (the lead, slice/terrain-cull, 2026-12-11).
- What the client holds of the world is its held volume, not a window (`core/src/replica.rs`); "window" is the client's window, the input lead, stream and pacing windows, a block role and the UI node.
- No `bool` crosses the C API (D-4SQBHPR4NLSROU5T).
- The per-kind content that holds only dolls is the dolls content (`dolls.json`, `DollsContent`, each kind's `DollContent`). "Figure" stays the actor's figure, a mob or a doll (`rigs::Figure`, `FigureInput`).
- "Extent" keeps two senses, in disjoint modules (the overarching-4 sheet): the rig's `Extent`, a bone's box for the ground fit (`rig::Extent`, `raw::Extent`, core/src/actors), and content's `ExtentContent`, how far the view distance, the sim's reach or interest goes in metres (core/src/content). No file uses both; a module that comes to need both renames one first.

The content a client runs, by slice/cache's design (the lead, 2026-12-10): the payload is the one load's bytes of the shared content, the same in a folder, on the wire and in the cache (`SharedContent::payload`); the content cache keeps payloads, each a cache entry (`ContentCache`); the content stage is the join's step between Announce and Join where the client holds the announced content (`AwaitingContent`). A join the content stage ends is declined; a cache entry or a payload that does not verify, or is past its bound, is refused, as malformed input.

The verb for a no (the lead, 2026-12-08): "refuse" is kept for malformed or out-of-bounds input, the server's answer to a want (`protocol::Refusal`) and trust refused (`MorkTrustVerdict::Refused`). A C API call that does not succeed returns an error; a table that fills is full and rejects; an allocation fails; a join is declined; a build is denied (`build::Denied`), and so is a movement mode the server does not admit (`MorkModeAdmission`, `ServerStats::modes_denied`).

## Why
Readers and agents act on words. Two words for one thing read as two things, one word for two lets a fix land on the wrong one, and agents copy the names they find, so a split spreads with every change that touches it. Each call keeps a word where its sense is plain and gives the other meaning a word of its own: "identity" already meant what content and a build are, so the player's key took its folder's owner; "window" already meant the client's window, so the replica's box took what it is, a held volume.
The verbs say who said no and why, so a log line, a test name or a result tells its reader where to look: bad input or a want turned down (refused), a limit reached (rejects), memory (fails), the join's gate (declined), the build rules (denied), the C API's contract (an error). When "refused" covered all of them, a reader could not tell a full table from a malformed message.
A rename that lives only in the task that made it is lost when the task closes: `StartFailure::ConfigRefused` landed after the ruling and before any record carried it (the second review's N15).
The later calls keep the word the code or a command line already uses and move the one with less weight. The set is named on every command line and in every mod by its file, so "base" wins over "shipped"; "the product" means a published game, which the base set is not, so a reader would take it for one. A content pack and an asset pack meet in one entry (mork.bestiary draws from skelly.bestiary), so an unqualified "pack" sent a player told "content packs differ" to the wrong one. "Look" already named the aim in the public header, the UI's styling and the rig's look-at, so `view.json` keeps its name and the pump's unit, the least fitting use, gives the word up. "Reach" was already the sim's box in code (`sim_reach_chunks`), while "hold" was then a stalled step. Once the client's chunks became its held volume, the two senses of "held" met in one file (server/src/stats.rs, server/src/sim.rs, server/tests/world.rs: a step is held until its chunks are held), so the lighter use moved: the stall is two counters, one function and a printed line, the chunks are the replica, the residency, the sim, the tests and `Denied::NotHeld`. "The near view" put "view" on a part of the view distance; the near part of the view distance says what it is with no new noun, and the client's flag already read `near_meshed`. "View distance" reads oddly only where it is a box, which a preposition fixes without a new noun. "Figure" was the actor's mob-or-doll in the composer and the C API before the doll's content took the word, so the content takes what it holds, dolls. "Extent" is left two-sensed because its two senses never meet in one file: a reader of either module sees one meaning, and a rename would move a settled word for no reader's gain.

## Consequences
A new name, content key, C API result or player-facing text is checked against these words before it lands; a name that reintroduces an old word is a defect, not a choice. The calls of sheets 2, 3 and 4 are in the code (task/naming-calls): "base" for the set, every pack qualified, the pump's `*_checks` (`MorkPumpLimits`), the sim's reach, the server's view distance, sim's reach and interest nested as `ExtentContent` as the client's view distance is (`ServerWorldContent`, B-TGJ3WLXDKC3CF33B), and `dolls.json`. The file and folder names under content/packs keep "pack": their content/ parent qualifies them. "Reach" also stays the actor's arm (`MorkHabitus::reach`); the other boxes of chunks called reach are B-AIOMJ7QD6BYJOW3U's. The near part of the view distance is marked `connect-to-near-meshed` (client/src/visit.c, task/near-view-rename); the stall's rename, called 2026-12-09, is in the code (task/stalled-names). Still open: the smaller names that need no call (B-BCBM5NPZW5TPH7GH). Each is added here when it is called.
